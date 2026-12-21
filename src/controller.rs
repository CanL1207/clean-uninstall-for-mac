//! Main-thread state machine. Worker results carry generations so an earlier
//! scan can never overwrite a newly selected app or authorize its removal.
use crate::{
    catalog::{self, App, Dirs, Size},
    mac,
    operation::{self, Job, Outcome, Preview, Record, SystemTrash},
    shell::{Delegate, post},
};
use objc2::{DefinedClass, rc::autoreleasepool};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

#[derive(Deserialize)]
#[serde(tag = "cmd", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Ready,
    Refresh,
    Choose,
    Status,
    Select { epoch: u64, index: usize },
    FindResidue { name: String, id: String },
    Rescan { ticket: u64 },
    Reveal { ticket: u64, index: Option<usize> },
    QuitApp { ticket: u64 },
    Remove { ticket: u64, items: Vec<usize> },
    Stop,
    Records,
    ClearRecords,
    Privacy,
    Recover { at: u64 },
    ScanRecord { at: u64 },
    ShowRecord { at: u64, index: usize },
}

pub struct Model {
    dirs: Dirs,
    added: Vec<PathBuf>,
    apps: Arc<Vec<App>>,
    sizes: HashMap<usize, Size>,
    history: Vec<Record>,
    preferred: Option<PathBuf>,
    epoch: u64,
    ticket: u64,
    preview: Option<Arc<Preview>>,
    catalog_cancel: Arc<AtomicBool>,
    scan_cancel: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}
impl Default for Model {
    fn default() -> Self {
        let dirs = mac::directories();
        let history = operation::load_log(&dirs);
        Self {
            dirs,
            history,
            added: vec![],
            apps: Arc::default(),
            sizes: HashMap::new(),
            preferred: None,
            epoch: 0,
            ticket: 0,
            preview: None,
            catalog_cancel: Arc::default(),
            scan_cancel: Arc::default(),
            stop: Arc::default(),
        }
    }
}
impl Model {
    fn invalidate(&mut self) {
        self.ticket += 1;
        self.preview = None;
        self.scan_cancel.store(true, Ordering::Release);
        self.scan_cancel = Arc::default();
    }
    fn old(&self, at: u64) -> Option<Record> {
        self.history.iter().find(|r| r.at == at).cloned()
    }
}
fn worker(job: impl FnOnce() + Send + 'static) {
    thread::spawn(move || autoreleasepool(move |_| job()));
}
fn activity(apps: &[App]) -> Vec<usize> {
    let active = mac::running_paths();
    apps.iter()
        .enumerate()
        .filter_map(|(i, app)| {
            active
                .iter()
                .any(|path| path.starts_with(&app.path))
                .then_some(i)
        })
        .collect()
}
fn item_json(app: &App) -> Value {
    json!({"path":app.path,"name":app.name,"version":app.version,"id":app.id,"created":app.created,"installed":app.installed,"lookup":app.by_name(),"aliases":app.aliases})
}
fn record_json(record: &Record) -> Value {
    json!({"at":record.at,"app":item_json(&record.app),"rows":record.rows,
        "restore":record.can_restore(),"rescan":record.can_rescan(),"stopped":record.stopped})
}
fn preview_json(ticket: u64, p: &Preview) -> Value {
    json!({"ticket":ticket,"app":item_json(&p.app),"size":p.size,"report":p.report})
}
fn readable(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB", "PB"];
    let mut n = bytes as f64;
    let mut idx = 0;
    while n >= 1000. && idx + 1 < units.len() {
        n /= 1000.;
        idx += 1
    }
    let digits = if idx == 0 || n >= 100. {
        0
    } else if idx > 2 {
        2
    } else {
        1
    };
    let formatted = format!("{n:.digits$}");
    let number = if digits == 0 {
        &formatted
    } else {
        formatted.trim_end_matches('0').trim_end_matches('.')
    };
    format!("{number} {}", units[idx])
}

impl Delegate {
    pub fn act(&self, action: Action) {
        let iv = self.ivars();
        if iv.modal.get() {
            return;
        }
        if iv.busy.get() && !matches!(action, Action::Stop | Action::Ready) {
            return;
        }
        match action {
            Action::Ready => {
                iv.ready.set(true);
                if iv.busy.get() {
                    self.progress("文件操作进行中", 0, 1, true);
                } else {
                    self.refresh();
                }
            }
            Action::Refresh => self.refresh(),
            Action::Status => self.status(),
            Action::Choose => {
                if let Some(path) = self.choose() {
                    self.import(path);
                }
            }
            Action::Select { epoch, index } => {
                let pair = {
                    let m = iv.model.borrow();
                    if epoch != m.epoch {
                        return;
                    }
                    m.apps
                        .get(index)
                        .map(|a| (a.clone(), m.sizes.get(&index).copied()))
                };
                if let Some((app, size)) = pair {
                    self.inspect(app, None, size);
                }
            }
            Action::FindResidue { name, id } => {
                let request = App::previous(&name, &id).and_then(|app| {
                    if app.has_duplicate(&iv.model.borrow().apps) {
                        return Err("应用仍在安装列表中。请先选择左侧应用，或刷新列表。".into());
                    }
                    if mac::active(&app) {
                        return Err("此应用仍在运行，请退出后再检查。".into());
                    }
                    Ok(app)
                });
                match request {
                    Err(e) => self.emit(json!({"type":"lookupError","message":e})),
                    Ok(app) => self.inspect(app, Some(Default::default()), None),
                }
            }
            Action::Rescan { ticket } => {
                if let Some(p) = self.current(ticket) {
                    self.inspect(p.app.clone(), Some(p.hints.clone()), None);
                }
            }
            Action::Reveal { ticket, index } => {
                if let Some(p) = self.current(ticket) {
                    let path = if let Some(i) = index {
                        p.report.hits.get(i).map(|h| h.path.as_path())
                    } else {
                        p.app.installed.then_some(p.app.path.as_path())
                    };
                    if !path.is_some_and(mac::reveal) {
                        self.toast("项目已移动或无法在访达中显示。");
                    }
                }
            }
            Action::QuitApp { ticket } => {
                if let Some(p) = self.current(ticket) {
                    if mac::request_quit(&p.app) {
                        self.toast("已请求正常退出。请在应用中处理未保存的内容。");
                    } else {
                        self.toast("请先退出应用及其相关辅助进程。");
                    }
                    self.status();
                }
            }
            Action::Remove { ticket, items } => {
                if let Some(preview) = self.current(ticket) {
                    self.begin(preview, items);
                }
            }
            Action::Stop => {
                iv.model.borrow().stop.store(true, Ordering::Release);
                self.toast("将在当前项目处理完毕后停止。");
            }
            Action::Records => self.records(),
            Action::ClearRecords => {
                if self.confirm(
                    "清空卸载记录？",
                    "仅清空本机记录。废纸篓中的项目会保留，清空记录后无法再从本窗口撤销。",
                    "清空记录",
                    true,
                ) {
                    let mut model = iv.model.borrow_mut();
                    if operation::save_log(&model.dirs, &[]).is_ok() {
                        model.history.clear();
                    } else {
                        self.toast("记录无法写入，尚未清空。");
                    }
                    drop(model);
                    self.records();
                }
            }
            Action::ShowRecord { at, index } => {
                let m = iv.model.borrow();
                let path = m
                    .history
                    .iter()
                    .find(|r| r.at == at)
                    .and_then(|r| r.rows.get(index))
                    .and_then(|r| {
                        if r.restored || r.error.is_some() {
                            Some(&r.source)
                        } else {
                            r.destination.as_ref()
                        }
                    });
                if !path.is_some_and(|p| p.is_absolute() && mac::reveal(p)) {
                    self.toast("未找到该项目，它可能已被移走或清空。");
                }
            }
            Action::Recover { at } => self.recover(at),
            Action::ScanRecord { at } => {
                let record = iv.model.borrow().old(at);
                if let Some(r) = record.filter(|r| r.can_rescan()) {
                    if r.app.by_name() {
                        self.act(Action::FindResidue {
                            name: r.app.aliases.first().cloned().unwrap_or_default(),
                            id: r.app.id,
                        });
                    } else {
                        self.inspect(r.app, Some(r.hints), None);
                    }
                } else {
                    self.toast("应用路径已重新出现，或当前记录不可用于复查。");
                }
            }
            Action::Privacy => {
                if !mac::privacy_settings() {
                    self.toast("请在系统设置的“隐私与安全性”中打开“完全磁盘访问权限”。");
                }
            }
        }
    }
    fn current(&self, ticket: u64) -> Option<Arc<Preview>> {
        let model = self.ivars().model.borrow();
        if model.ticket != ticket || model.preview.is_none() {
            self.toast("预览已更新，请重新选择应用。");
            return None;
        }
        model.preview.clone()
    }
    pub fn import(&self, path: PathBuf) {
        if self.ivars().busy.get() || self.ivars().modal.get() {
            return;
        }
        if let Err(e) = App::load(&path) {
            self.toast(e);
            return;
        }
        {
            let mut model = self.ivars().model.borrow_mut();
            model.preferred = Some(path.clone());
            if !model.added.contains(&path) {
                model.added.push(path);
            }
        }
        if self.ivars().ready.get() {
            self.refresh();
        }
    }
    fn status(&self) {
        let m = self.ivars().model.borrow();
        self.emit(json!({"type":"status","epoch":m.epoch,"active":activity(&m.apps)}));
    }
    fn refresh(&self) {
        let (dirs, added, epoch, cancel) = {
            let mut m = self.ivars().model.borrow_mut();
            m.epoch += 1;
            m.invalidate();
            m.sizes.clear();
            m.catalog_cancel.store(true, Ordering::Release);
            m.catalog_cancel = Arc::default();
            (
                m.dirs.clone(),
                m.added.clone(),
                m.epoch,
                m.catalog_cancel.clone(),
            )
        };
        self.emit(json!({"type":"loading","epoch":epoch}));
        worker(move || {
            let apps = Arc::new(catalog::discover(&dirs, &added));
            if cancel.load(Ordering::Acquire) {
                return;
            }
            let source = apps.clone();
            post(move |d| d.set_catalog(source, epoch));
            let paths = apps.clone();
            let stop = cancel.clone();
            worker(move || {
                for (i, app) in paths.iter().enumerate() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    if let Some(icon) = mac::icon(&app.path) {
                        post(move |d| {
                            if d.ivars().model.borrow().epoch == epoch {
                                d.emit(json!({"type":"icon","index":i,"icon":icon,"epoch":epoch}));
                            }
                        });
                    }
                }
            });
            // Limit I/O parallelism so a large SDK does not block interactive scans.
            for lane in 0..2 {
                let stop = cancel.clone();
                let group = apps.clone();
                worker(move || {
                    for i in (lane..group.len()).step_by(2) {
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        let size = catalog::measure(&group[i].path, &stop, 450_000);
                        if stop.load(Ordering::Relaxed) {
                            break;
                        }
                        post(move |d| {
                            let mut m = d.ivars().model.borrow_mut();
                            if epoch != m.epoch {
                                return;
                            }
                            m.sizes.insert(i, size);
                            d.emit(json!({"type":"size","epoch":epoch,"index":i,"size":size}));
                        });
                    }
                });
            }
        });
    }
    fn set_catalog(&self, apps: Arc<Vec<App>>, epoch: u64) {
        let mut m = self.ivars().model.borrow_mut();
        if epoch != m.epoch {
            return;
        }
        m.apps = apps;
        let preferred = m
            .preferred
            .take()
            .and_then(|p| m.apps.iter().position(|a| a.path == p));
        let list = m.apps.iter().map(item_json).collect::<Vec<Value>>();
        self.emit(
            json!({"type":"catalog","epoch":epoch,"apps":list,"active":activity(&m.apps),
            "preferred":preferred,"home":m.dirs.home,"history":m.history.len()}),
        );
    }
    fn inspect(&self, app: App, hints: Option<crate::scan::Hints>, size: Option<Size>) {
        let (dirs, added, apps, ticket, stop) = {
            let mut m = self.ivars().model.borrow_mut();
            m.invalidate();
            (
                m.dirs.clone(),
                m.added.clone(),
                m.apps.clone(),
                m.ticket,
                m.scan_cancel.clone(),
            )
        };
        self.emit(json!({"type":"scanning","ticket":ticket,"app":item_json(&app)}));
        worker(move || {
            let apps = if app.installed {
                apps
            } else {
                Arc::new(catalog::discover(&dirs, &added))
            };
            let result = Preview::make(&dirs, app, &apps, hints, size, &stop);
            if stop.load(Ordering::Relaxed) {
                return;
            }
            post(move |d| {
                let mut m = d.ivars().model.borrow_mut();
                if ticket != m.ticket {
                    return;
                }
                match result {
                    Ok(p) => {
                        let payload = preview_json(ticket, &p);
                        m.preview = Some(Arc::new(p));
                        d.emit(json!({"type":"preview","data":payload}));
                    }
                    Err(e) => d.emit(json!({"type":"failure","message":e,"scan":true})),
                }
            });
        });
    }
    fn begin(&self, p: Arc<Preview>, indices: Vec<usize>) {
        let (bytes, manual) = match p.selection(&indices) {
            Ok(v) => v,
            Err(e) => {
                self.toast(e);
                return;
            }
        };
        if mac::active(&p.app) {
            self.status();
            self.toast("请先退出应用及其辅助进程，然后重试。");
            return;
        }
        let name = &p.app.name;
        let title = if p.app.installed {
            format!("要卸载“{name}”吗？")
        } else {
            format!("要清理“{name}”的残留吗？")
        };
        let what = if p.app.installed && indices.is_empty() {
            "仅应用本体".into()
        } else if p.app.installed {
            format!("应用本体和 {} 项关联文件", indices.len())
        } else {
            format!("{} 项关联文件", indices.len())
        };
        let incomplete = p.size.partial || indices.iter().any(|&i| p.report.hits[i].size.partial);
        let estimate = if incomplete {
            "已统计的大小至少为"
        } else {
            "合计约"
        };
        let mut body = format!(
            "{what}将移入废纸篓，{estimate} {}。清空废纸篓后才会释放空间。",
            readable(bytes)
        );
        if manual > 0 {
            body.push_str(&format!(
                "\n\n其中 {manual} 项需手动确认，可能含用户数据或共享文件。请确认已核对这些路径。"
            ));
        }
        if p.app.installed {
            body.push_str(&format!("\n\n{}", p.app.path.display()));
        }
        if !self.confirm(&title, &body, "移入废纸篓", true) {
            return;
        }
        let (dirs, added, stop) = {
            let mut m = self.ivars().model.borrow_mut();
            m.stop = Arc::default();
            (m.dirs.clone(), m.added.clone(), m.stop.clone())
        };
        self.ivars().busy.set(true);
        self.progress("正在核对应用和文件", 0, indices.len() + 1, true);
        worker(move || {
            let job = Job {
                dirs: &dirs,
                added: &added,
                stop: &stop,
                trash: &SystemTrash,
            };
            let outcome = job.execute(&p, &indices, |step, n, total| {
                let step = step.to_owned();
                post(move |d| d.progress(&step, n, total, true));
            });
            post(move |d| d.finish(outcome));
        });
    }
    fn progress(&self, text: &str, done: usize, total: usize, cancel: bool) {
        self.emit(json!({"type":"progress","text":text,"done":done,"total":total,"cancel":cancel}));
    }
    fn finish(&self, outcome: Result<Outcome, String>) {
        self.ivars().busy.set(false);
        match outcome {
            Err(e) => self.emit(json!({"type":"failure","message":e,"scan":false})),
            Ok(out) => {
                let mut m = self.ivars().model.borrow_mut();
                m.invalidate();
                let data = preview_json(m.ticket, &out.remaining);
                m.preview = Some(Arc::new(out.remaining));
                let record = record_json(&out.record);
                m.history.insert(0, out.record);
                m.history.truncate(40);
                let saved = operation::save_log(&m.dirs, &m.history).is_ok();
                self.emit(json!({"type":"result","data":data,"record":record,"saved":saved,"history":m.history.len()}));
            }
        }
    }
    fn records(&self) {
        let mut m = self.ivars().model.borrow_mut();
        m.invalidate();
        let history = m.history.iter().map(record_json).collect::<Vec<Value>>();
        self.emit(json!({"type":"records","records":history}));
    }
    fn recover(&self, at: u64) {
        let record = self.ivars().model.borrow().old(at);
        let Some(mut r) = record.filter(|r| r.can_restore()) else {
            self.toast("请在访达的废纸篓中放回原项目。");
            return;
        };
        if mac::active(&r.app) {
            self.toast("请先退出同名应用再撤销。");
            return;
        }
        if !self.confirm(
            &format!("放回“{}”的项目？", r.app.name),
            "仅放回本次操作中身份未变的项目。原位置已有同名文件时会跳过，不会覆盖。",
            "放回",
            false,
        ) {
            return;
        }
        self.ivars().busy.set(true);
        self.progress("正从废纸篓放回项目", 0, 1, false);
        worker(move || {
            let errors = r.restore(&SystemTrash);
            post(move |d| {
                d.ivars().busy.set(false);
                let mut m = d.ivars().model.borrow_mut();
                if let Some(old) = m.history.iter_mut().find(|o| o.at == at) {
                    *old = r;
                }
                let saved = operation::save_log(&m.dirs, &m.history).is_ok();
                drop(m);
                d.emit(json!({"type":"restored","errors":errors,"saved":saved}));
                d.refresh();
            });
        });
    }
}
