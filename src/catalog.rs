//! Bundle discovery and identity. Neither aliases nor symbolic links are followed.
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::UNIX_EPOCH,
};

pub const PRODUCT: &str = "clean uninstall for mac";
pub const OWN_ID: &str = "app.cleanuninstall.mac";

#[derive(Clone, Debug)]
pub struct Dirs {
    pub home: PathBuf,
    pub system: PathBuf,
    pub volatile: Vec<PathBuf>,
}
impl Dirs {
    pub fn app_roots(&self) -> [PathBuf; 2] {
        [
            self.system.join("Applications"),
            self.home.join("Applications"),
        ]
    }
    pub fn journal_dir(&self) -> PathBuf {
        self.home.join("Library/Application Support").join(OWN_ID)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileId {
    dev: u64,
    ino: u64,
    birth: u128,
}
impl FileId {
    pub fn new(metadata: &Metadata) -> Self {
        Self {
            dev: metadata.dev(),
            ino: metadata.ino(),
            birth: metadata
                .created()
                .ok()
                .and_then(|d| d.duration_since(UNIX_EPOCH).ok())
                .map(|x| x.as_nanos())
                .unwrap_or_default(),
        }
    }
    pub fn get(path: &Path) -> Option<Self> {
        let meta = fs::symlink_metadata(path).ok()?;
        (meta.is_file() || meta.is_dir()).then(|| Self::new(&meta))
    }
}

/// A path is acceptable only if every existing component is an actual directory
/// (or the final regular file). Never canonicalize a link into a move target.
pub fn plain(path: &Path) -> bool {
    if !path.is_absolute() || path.to_str().is_none() {
        return false;
    }
    let mut part = PathBuf::from("/");
    for component in path.components() {
        match component {
            Component::RootDir => continue,
            Component::Normal(name) => part.push(name),
            _ => return false,
        }
        let Ok(meta) = fs::symlink_metadata(&part) else {
            return false;
        };
        if !(meta.is_dir() || (part == path && meta.is_file())) {
            return false;
        }
    }
    true
}

pub fn read_limited(path: &Path, max: u64) -> io::Result<Vec<u8>> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file() || meta.len() > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let f: File = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)?;
    if !f.metadata()?.is_file() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut data = Vec::new();
    f.take(max + 1).read_to_end(&mut data)?;
    if data.len() as u64 > max {
        return Err(io::ErrorKind::InvalidData.into());
    }
    Ok(data)
}

pub fn plist_dict(path: &Path) -> Option<plist::Dictionary> {
    let data = read_limited(path, 8 * 1024 * 1024).ok()?;
    let doc = plist::Value::from_reader(std::io::Cursor::new(data)).ok()?;
    doc.into_dictionary()
}
pub fn getstr<'a>(d: &'a plist::Dictionary, key: &str) -> Option<&'a str> {
    d.get(key)?
        .as_string()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}
pub fn identifier(id: &str) -> bool {
    id.len() >= 5
        && id.len() <= 200
        && id.contains('.')
        && id.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
        })
}
pub fn protected_id(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    lower == "com.apple"
        || lower.starts_with("com.apple.")
        || lower == OWN_ID
        || lower.starts_with(&format!("{OWN_ID}."))
}
pub fn safe_name(s: &str) -> bool {
    // Two-character CJK names are common. Exact matching keeps them useful
    // without widening a one-character search to unrelated directories.
    let min = if s.is_ascii() { 2 } else { 1 };
    (min..=128).contains(&s.chars().count())
        && !s.starts_with('.')
        && !s.contains(['/', '\\', ':'])
        && !s.chars().any(char::is_control)
        && clean_text(s) == s
        && !matches!(
            s.to_ascii_lowercase().as_str(),
            "electron"
                | "java"
                | "python"
                | "python3"
                | "node"
                | "ruby"
                | "app"
                | "helper"
                | "launcher"
                | "install"
                | "uninstall"
                | "uninstaller"
                | "updater"
                | "update"
                | "run"
                | "bin"
                | "main"
                | "open"
                | "卸载"
                | "卸载程序"
                | "安装"
                | "缓存"
                | "系统"
                | "公共"
                | "通用"
                | "数据"
                | "应用程序"
                | "资源库"
                | "用户"
                | "工具"
                | "common"
                | "shared"
                | "apple"
                | "system"
                | "library"
                | "applications"
                | "application support"
                | "adobe"
                | "google"
                | "microsoft"
                | "mozilla"
                | "preferences"
                | "users"
                | "containers"
                | "data"
                | "documents"
                | "downloads"
                | "desktop"
                | "group containers"
                | "logs"
                | "caches"
                | "cache"
                | "services"
                | "launchagents"
                | "launchdaemons"
                | "fonts"
                | "plugins"
                | "resources"
                | "support"
                | "temp"
                | "updates"
                | "helpers"
                | "crashreporter"
                | "diagnosticreports"
                | "byhost"
                | "webkit"
                | "cookies"
                | "httpstorages"
                | "saved application state"
                | "privilegedhelpertools"
                | "application scripts"
                | "quicklook"
                | "security"
                | "frameworks"
                | "extensions"
                | "mobile documents"
                | "keychains"
                | "icloud"
                | "cloudstorage"
                | "clean uninstall for mac"
        )
        && !protected_id(s)
}
pub fn clean_text(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        .take(150)
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct App {
    pub path: PathBuf,
    pub name: String,
    pub id: String,
    pub version: String,
    pub created: u64,
    pub aliases: Vec<String>,
    pub identity: FileId,
    pub info_identity: FileId,
    pub installed: bool,
    #[serde(skip)]
    pub groups: BTreeSet<String>,
    #[serde(skip)]
    pub helpers: BTreeSet<String>,
}

fn app_ext(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
}

fn valid_executable(app: &Path, exec: &str) -> bool {
    let path = app.join("Contents/MacOS").join(exec);
    // A few apps use links into their own versioned framework.
    path.canonicalize()
        .is_ok_and(|real| real.starts_with(app) && real.is_file())
}

impl App {
    /// Pathless searches can only create opt-in residue rows, never a bundle move.
    pub fn previous(name: &str, id: &str) -> Result<Self, String> {
        let name = name.trim().strip_suffix(".app").unwrap_or(name.trim());
        let id = id.trim();
        if !id.is_empty() && (!identifier(id) || protected_id(id)) {
            return Err("请输入有效的第三方应用标识，例如 org.example.Sketchbook。".into());
        }
        if !name.is_empty() && (!safe_name(name) || name.chars().count() < 2) {
            return Err(
                "请输入至少两个字符的具体应用名称，不要使用目录、通用名称或文件路径。".into(),
            );
        }
        if name.is_empty() && id.is_empty() {
            return Err("请填写应用名称或应用标识。".into());
        }
        Ok(Self {
            path: PathBuf::new(),
            name: if name.is_empty() {
                id.into()
            } else {
                name.into()
            },
            id: id.into(),
            version: String::new(),
            created: 0,
            aliases: if name.is_empty() {
                vec![]
            } else {
                vec![name.into()]
            },
            identity: FileId::default(),
            info_identity: FileId::default(),
            installed: false,
            groups: BTreeSet::new(),
            helpers: BTreeSet::new(),
        })
    }
    pub fn by_name(&self) -> bool {
        !self.installed && self.path.as_os_str().is_empty()
    }

    /// Manually added bundles go through exactly the same checks as discovered bundles.
    pub fn load(path: &Path) -> Result<Self, String> {
        let denied = [
            "/System",
            "/Library/Apple",
            "/usr",
            "/bin",
            "/sbin",
            "/private/etc",
            "/dev",
            "/Library/SystemExtensions",
            "/Library/Extensions",
        ];
        if !app_ext(path)
            || !plain(path)
            || path.to_string_lossy().chars().any(|c| {
                c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')
            })
            || path.ancestors().skip(1).any(app_ext)
            || path
                .components()
                .filter_map(|c| c.as_os_str().to_str())
                .any(|c| {
                    matches!(
                        c,
                        ".Trash" | ".Trashes" | "AppTranslocation" | ".Snapshots" | ".TimeMachine"
                    )
                })
            || denied.iter().any(|p| path.starts_with(p))
            || path.starts_with("/Volumes")
                && path
                    .components()
                    .nth(3)
                    .is_some_and(|s| s.as_os_str() == "System")
        {
            return Err(
                "请选取真实的 .app 应用。系统目录、链接、废纸篓和应用内组件受保护。".into(),
            );
        }
        let meta = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        if !meta.is_dir() {
            return Err("这不是应用程序包。".into());
        }
        let info = path.join("Contents/Info.plist");
        if !plain(&info) {
            return Err("无法读取应用的 Info.plist。".into());
        }
        let d = plist_dict(&info).ok_or("应用信息无法解析。")?;
        if getstr(&d, "CFBundlePackageType").is_some_and(|v| v != "APPL") {
            return Err("所选项目不是 macOS 应用程序。".into());
        }
        let id = getstr(&d, "CFBundleIdentifier").unwrap_or_default();
        if protected_id(id) || std::env::current_exe().is_ok_and(|exe| exe.starts_with(path)) {
            return Err("为保护系统和卸载工具自身，无法选择此应用。".into());
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let display = getstr(&d, "CFBundleDisplayName")
            .or_else(|| getstr(&d, "CFBundleName"))
            .unwrap_or(stem);
        let name = clean_text(display);
        let exec = getstr(&d, "CFBundleExecutable").ok_or("应用缺少可执行文件名称。")?;
        if exec.contains('/') || matches!(exec, "." | "..") || !valid_executable(path, exec) {
            return Err("应用程序包不完整，缺少主程序。".into());
        }
        let mut aliases = BTreeSet::new();
        for s in [
            stem,
            display,
            getstr(&d, "CFBundleName").unwrap_or_default(),
            exec,
        ] {
            if safe_name(s) {
                aliases.insert(s.to_owned());
            }
        }
        aliases.extend(crate::mac::localized_names(path));
        let helpers = d
            .get("SMPrivilegedExecutables")
            .and_then(|v| v.as_dictionary())
            .into_iter()
            .flat_map(|d| d.iter().take(128))
            .filter(|(name, _)| identifier(name) && !protected_id(name))
            .map(|(name, _)| name.to_ascii_lowercase())
            .collect();
        Ok(Self {
            name: if name.is_empty() {
                stem.to_owned()
            } else {
                name
            },
            id: if identifier(id) {
                id.to_owned()
            } else {
                String::new()
            },
            version: clean_text(
                getstr(&d, "CFBundleShortVersionString")
                    .or_else(|| getstr(&d, "CFBundleVersion"))
                    .unwrap_or("—"),
            ),
            created: meta
                .created()
                .ok()
                .and_then(|d| d.duration_since(UNIX_EPOCH).ok())
                .map(|d| d.as_secs())
                .unwrap_or_default(),
            identity: FileId::new(&meta),
            info_identity: FileId::get(&info).ok_or("应用信息已改变。")?,
            aliases: aliases.into_iter().collect(),
            path: path.to_owned(),
            installed: true,
            groups: BTreeSet::new(),
            helpers,
        })
    }
    pub fn same_bundle(&self) -> bool {
        Self::load(&self.path).is_ok_and(|other| {
            other.identity == self.identity
                && other.info_identity == self.info_identity
                && other.id == self.id
                && other.aliases == self.aliases
                && other.helpers == self.helpers
                && other.version == self.version
        })
    }
    pub fn has_duplicate(&self, catalog: &[App]) -> bool {
        catalog.iter().any(|other| {
            other.installed
                && (!self.installed || other.identity != self.identity)
                && ((!self.id.is_empty() && other.id.eq_ignore_ascii_case(&self.id))
                    || other.path == self.path
                    || (self.by_name()
                        && self.aliases.iter().any(|s| {
                            other.aliases.iter().any(|n| {
                                crate::mac::normalized_key(s) == crate::mac::normalized_key(n)
                            })
                        })))
        })
    }
}

pub fn discover(dirs: &Dirs, added: &[PathBuf]) -> Vec<App> {
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let mut insert = |path: &Path| {
        if let Ok(mut app) = App::load(path)
            && seen.insert((app.identity.dev, app.identity.ino))
        {
            app.groups = crate::mac::group_names(&app.path);
            found.push(app);
        }
    };
    for path in added {
        insert(path);
    }
    let mut stack = dirs
        .app_roots()
        .into_iter()
        .filter(|p| plain(p))
        .map(|p| (p, 0))
        .collect::<Vec<_>>();
    while let Some((dir, depth)) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            if !entry.file_type().is_ok_and(|f| f.is_dir())
                || entry.file_name().to_string_lossy().starts_with('.')
            {
                continue;
            }
            let path = entry.path();
            if app_ext(&path) {
                insert(&path);
            } else if depth < 4
                && !matches!(
                    path.extension().and_then(|s| s.to_str()),
                    Some(
                        "bundle"
                            | "framework"
                            | "pkg"
                            | "kext"
                            | "plugin"
                            | "appex"
                            | "xpc"
                            | "localizedbundle"
                            | "photoslibrary"
                    )
                )
            {
                stack.push((path, depth + 1));
            }
        }
    }
    found.sort_by_cached_key(|a| a.name.to_lowercase());
    found
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Size {
    pub bytes: u64,
    pub partial: bool,
}
/// Logical size, single filesystem, hard links counted once. No reading of file contents.
pub fn measure(path: &Path, cancelled: &AtomicBool, budget: usize) -> Size {
    let mut size = Size::default();
    let mut pending = vec![path.to_path_buf()];
    let mut hardlinks = HashSet::new();
    let mut remaining = budget;
    let Some(device) = fs::symlink_metadata(path).ok().map(|m| m.dev()) else {
        return Size {
            bytes: 0,
            partial: true,
        };
    };
    while let Some(entry) = pending.pop() {
        if remaining == 0 || cancelled.load(Ordering::Relaxed) {
            size.partial = true;
            break;
        }
        remaining -= 1;
        let Ok(meta) = fs::symlink_metadata(&entry) else {
            size.partial = true;
            continue;
        };
        if meta.dev() != device {
            size.partial = true;
            continue;
        }
        if meta.is_dir() {
            if let Ok(children) = fs::read_dir(&entry) {
                for child in children {
                    if pending.len() >= remaining || cancelled.load(Ordering::Relaxed) {
                        size.partial = true;
                        break;
                    }
                    if let Ok(child) = child {
                        pending.push(child.path());
                    } else {
                        size.partial = true;
                    }
                }
            } else {
                size.partial = true;
            }
        } else if meta.is_file() && (meta.nlink() < 2 || hardlinks.insert(meta.ino())) {
            size.bytes = size.bytes.saturating_add(meta.len());
        }
    }
    size
}
