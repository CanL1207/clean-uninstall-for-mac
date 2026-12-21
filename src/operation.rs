//! A preview is the authority for one confirmed operation. The UI only sends
//! numbered rows. It cannot nominate a filesystem path or pre-authorize new hits.
use crate::{
    catalog::{self, App, Dirs, FileId, Size, plain},
    mac,
    scan::{self, Hints, Report},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::{self, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone)]
pub struct Preview {
    pub app: App,
    pub size: Size,
    pub hints: Hints,
    pub report: Report,
}
impl Preview {
    pub fn make(
        dirs: &Dirs,
        app: App,
        apps: &[App],
        old_hints: Option<Hints>,
        size: Option<Size>,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let hints = if app.installed {
            if !app.same_bundle() {
                return Err("应用程序包已更改，请刷新列表后再试。".into());
            }
            Hints::collect(&app)
        } else {
            if (!app.by_name() && app.path.try_exists().unwrap_or(true)) || app.has_duplicate(apps)
            {
                return Err("检测到安装副本，请在应用列表中选择当前版本。".into());
            }
            old_hints.ok_or("缺少卸载时的应用信息。")?
        };
        let size = if app.installed {
            size.unwrap_or_else(|| catalog::measure(&app.path, cancel, 450_000))
        } else {
            Size::default()
        };
        let mut report = scan::scan(dirs, &app, &hints, apps, cancel, true);
        if !app.installed {
            for h in &mut report.hits {
                h.review = true;
            }
        }
        Ok(Self {
            app,
            size,
            hints,
            report,
        })
    }

    pub fn selection(&self, indices: &[usize]) -> Result<(u64, usize), String> {
        if !self.app.installed && indices.is_empty() {
            return Err("请选择要清理的项目。".into());
        }
        let mut seen = HashSet::new();
        let mut bytes = self.size.bytes;
        let mut review = 0;
        for &i in indices {
            let Some(hit) = self.report.hits.get(i) else {
                return Err("清单已更新，请重新选择。".into());
            };
            if !seen.insert(i) || hit.locked {
                return Err("所选项目受保护或重复。".into());
            }
            bytes = bytes.saturating_add(hit.size.bytes);
            review += usize::from(hit.review);
        }
        Ok((bytes, review))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Record {
    pub at: u64,
    pub app: App,
    pub hints: Hints,
    pub rows: Vec<Row>,
    pub uninstalled: bool,
    pub stopped: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Row {
    pub source: PathBuf,
    pub destination: Option<PathBuf>,
    pub bytes: u64,
    pub error: Option<String>,
    pub restored: bool,
    // Only records created by this live process can authorize a restore.
    #[serde(skip)]
    undo: Option<(FileId, FileId)>,
}
impl Row {
    pub fn moved(&self) -> bool {
        self.error.is_none() && !self.restored
    }
    fn error(path: &Path, message: impl Into<String>) -> Self {
        Self {
            source: path.into(),
            destination: None,
            bytes: 0,
            error: Some(message.into()),
            restored: false,
            undo: None,
        }
    }
    fn move_to(trash: &impl Recycler, path: &Path, bytes: u64, parent: FileId) -> Self {
        let Some(original) = FileId::get(path) else {
            return Self::error(path, "文件已改变，未操作。");
        };
        match trash.recycle(path) {
            Err(e) => Self::error(path, e),
            Ok(destination) => {
                let undo = destination.as_ref().and_then(|dest| {
                    let current = FileId::get(dest)?;
                    (current == original && plain(dest)).then_some((current, parent))
                });
                Self {
                    source: path.into(),
                    destination,
                    bytes,
                    error: None,
                    restored: false,
                    undo,
                }
            }
        }
    }
}
impl Record {
    pub fn can_restore(&self) -> bool {
        self.rows.iter().any(|r| r.moved() && r.undo.is_some())
    }
    pub fn can_rescan(&self) -> bool {
        if self.app.by_name() {
            let name = self
                .app
                .aliases
                .first()
                .map(String::as_str)
                .unwrap_or_default();
            return self.uninstalled && App::previous(name, &self.app.id).is_ok();
        }
        self.uninstalled
            && !self.app.installed
            && !self.app.path.try_exists().unwrap_or(true)
            && self.app.path.is_absolute()
            && self
                .app
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("app"))
            && (self.app.id.is_empty() || catalog::identifier(&self.app.id))
            && !catalog::protected_id(&self.app.id)
    }
    pub fn restore(&mut self, recycler: &impl Recycler) -> Vec<String> {
        let mut errors = Vec::new();
        // Restore the app last so it cannot start with half-restored state.
        for row in self.rows.iter_mut().rev().filter(|r| r.moved()) {
            let result = (|| {
                let (id, parent) = row.undo.ok_or("需要在访达中手动放回此项目。")?;
                let dest = row.destination.as_ref().ok_or("找不到废纸篓中的项目。")?;
                if !plain(dest) || FileId::get(dest) != Some(id) {
                    return Err("废纸篓中的项目已更改或被清空。".to_owned());
                }
                let old_parent = row.source.parent().ok_or("原路径不可用。")?;
                if !plain(old_parent) || FileId::get(old_parent) != Some(parent) {
                    return Err("原目录已更改。".into());
                }
                if !matches!(fs::symlink_metadata(&row.source),Err(e) if e.kind()==io::ErrorKind::NotFound)
                {
                    return Err("原路径已被占用或无法访问，未覆盖。".into());
                }
                recycler.put_back(dest, &row.source)
            })();
            match result {
                Ok(()) => {
                    row.restored = true;
                    row.undo = None;
                    if row.source == self.app.path {
                        self.uninstalled = false;
                    }
                }
                Err(e) => errors.push(format!("{}  {e}", row.source.display())),
            }
        }
        errors
    }
}

pub trait Recycler {
    fn recycle(&self, path: &Path) -> Result<Option<PathBuf>, String>;
    fn running(&self, app: &App) -> bool;
    fn put_back(&self, path: &Path, original: &Path) -> Result<(), String>;
}
pub struct SystemTrash;
impl Recycler for SystemTrash {
    fn recycle(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        mac::trash(path)
    }
    fn running(&self, app: &App) -> bool {
        mac::active(app)
    }
    fn put_back(&self, path: &Path, original: &Path) -> Result<(), String> {
        mac::restore(path, original)
    }
}

#[derive(Debug)]
pub struct Outcome {
    pub record: Record,
    pub remaining: Preview,
}

pub struct Job<'a, R: Recycler> {
    pub dirs: &'a Dirs,
    pub added: &'a [PathBuf],
    pub trash: &'a R,
    pub stop: &'a AtomicBool,
}

fn gone(path: &Path) -> bool {
    matches!(fs::symlink_metadata(path),Err(e) if e.kind()==io::ErrorKind::NotFound)
}

impl<R: Recycler> Job<'_, R> {
    pub fn execute(
        &self,
        preview: &Preview,
        selected: &[usize],
        notify: impl Fn(&str, usize, usize),
    ) -> Result<Outcome, String> {
        preview.selection(selected)?;
        let mut app = preview.app.clone();
        let hints = preview.hints.clone();
        let total = selected.len() + usize::from(app.installed);
        let mut record = Record {
            app: app.clone(),
            hints: hints.clone(),
            at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis() as u64,
            rows: Vec::new(),
            uninstalled: !app.installed,
            stopped: false,
        };
        if self.stop.load(Ordering::Acquire) {
            return Err("操作已取消，未移动任何文件。".into());
        }
        if self.trash.running(&app) {
            return Err("应用或其辅助进程仍在运行，请退出后重试。".into());
        }
        if app.installed {
            notify("正在将应用移入废纸篓", 0, total);
            if !app.same_bundle() {
                return Err("应用在确认后发生了变化，未移动任何文件。请刷新后再试。".into());
            }
            let parent = app
                .path
                .parent()
                .and_then(FileId::get)
                .ok_or("应用所在文件夹不可用。")?;
            let row = Row::move_to(self.trash, &app.path, preview.size.bytes, parent);
            if let Some(err) = row.error {
                return Err(format!("未能移走应用，关联文件均已保留。{err}"));
            }
            record.rows.push(row);
            app.installed = false;
            record.uninstalled = true;
            record.app.installed = false;
        } else if !app.by_name() && !gone(&app.path) {
            return Err("应用已重新安装或原路径无法访问，已停止。".into());
        }

        // A successful bundle move is a hard prerequisite. Re-enumerate after
        // uninstall, then intersect the new candidates with the reviewed identities.
        notify("正在复查卸载后的残留", record.rows.len(), total);
        let catalog = catalog::discover(self.dirs, self.added);
        let never = AtomicBool::new(false);
        let post = scan::scan(self.dirs, &app, &hints, &catalog, &never, false);
        for &idx in selected {
            if self.stop.load(Ordering::Acquire) {
                record.stopped = true;
                break;
            }
            let approved = &preview.report.hits[idx];
            notify("正在清理已确认的残留", record.rows.len(), total);
            let path = &approved.path;
            let now = post.hits.iter().find(|h| h.path == *path);
            if (!app.by_name() && !gone(&app.path))
                || app.has_duplicate(&catalog)
                || self.trash.running(&app)
            {
                record.rows.push(Row::error(
                    path,
                    "发现安装副本或仍在运行的进程，已停止后续清理。",
                ));
                record.stopped = true;
                break;
            }
            let Some(current) = now.filter(|h| h.same_target(approved) && h.unchanged()) else {
                if !gone(path) {
                    record
                        .rows
                        .push(Row::error(path, "项目身份、权限或归属已改变，未操作。"));
                }
                continue;
            };
            record.rows.push(Row::move_to(
                self.trash,
                path,
                approved.size.bytes,
                current.parent,
            ));
        }
        notify("正在核对清理结果", record.rows.len(), total);
        let mut report = scan::scan(self.dirs, &app, &hints, &catalog, &never, true);
        for hit in &mut report.hits {
            hit.review = true;
        }
        let remaining = Preview {
            app,
            hints,
            size: Size::default(),
            report,
        };
        Ok(Outcome { record, remaining })
    }
}

const MAX_FILE: u64 = 6 * 1024 * 1024;
pub fn load_log(dirs: &Dirs) -> Vec<Record> {
    let path = dirs.journal_dir().join("history.json");
    if !plain(&path)
        || !fs::symlink_metadata(&path).is_ok_and(|m| m.uid() == unsafe { libc::geteuid() })
    {
        return vec![];
    }
    let mut records: Vec<Record> = catalog::read_limited(&path, MAX_FILE)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default();
    records.truncate(40);
    records
}
pub fn save_log(dirs: &Dirs, records: &[Record]) -> io::Result<()> {
    let folder = dirs.journal_dir();
    let parent = folder.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !plain(parent) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    match fs::create_dir(&folder) {
        Ok(()) => fs::set_permissions(&folder, fs::Permissions::from_mode(0o700))?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e),
    }
    if !plain(&folder) || fs::symlink_metadata(&folder)?.uid() != unsafe { libc::geteuid() } {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    let mut count = records.len().min(40);
    let data = loop {
        let json = serde_json::to_vec(&records[..count])?;
        if json.len() as u64 <= MAX_FILE {
            break json;
        }
        if count <= 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        count -= 1;
    };
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let tmp = folder.join(format!(".history-{unique}-{}.tmp", std::process::id()));
    let mut f = OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&tmp)?;
    f.write_all(&data)?;
    f.sync_all()?;
    fs::rename(tmp, folder.join("history.json"))
}
