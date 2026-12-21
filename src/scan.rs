//! Evidence-based matching. Paths come exclusively from fixed system locations.
//! A name hit by itself is never enough for automatic selection.
use crate::catalog::{
    self, App, Dirs, FileId, Size, getstr, identifier, plain, plist_dict, protected_id, safe_name,
};
use crate::mac::normalized_key;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeSet, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Support,
    Preferences,
    Cache,
    State,
    Container,
    Logs,
    Login,
    Helpers,
    Extensions,
    Shared,
}
use Category::*;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hints {
    pub components: BTreeSet<String>,
    pub groups: BTreeSet<String>,
    #[serde(default)]
    pub linked: BTreeSet<String>,
    #[serde(default)]
    pub receipt: crate::receipts::Receipt,
}
impl Hints {
    /// Capture identifiers of embedded components before the .app disappears.
    pub fn collect(app: &App) -> Self {
        let mut result = Self::default();
        if !app.installed || !app.same_bundle() {
            return result;
        }
        result.receipt = crate::receipts::Receipt::inspect(app);
        if app.id.is_empty() {
            return result;
        }
        result.linked = app.helpers.clone();
        let main = app.id.to_ascii_lowercase();
        for relative in [
            "PlugIns",
            "XPCServices",
            "Library/LoginItems",
            "Library/LaunchAgents",
            "Library/LaunchDaemons",
            "Frameworks",
            "Library/SystemExtensions",
            "Library/QuickLook",
            "Helpers",
        ] {
            let dir = app.path.join("Contents").join(relative);
            if !plain(&dir) {
                continue;
            }
            let Ok(entries) = fs::read_dir(&dir) else {
                continue;
            };
            for entry in entries.flatten().take(256) {
                let path = entry.path();
                let (info, key) = match path.extension().and_then(|s| s.to_str()) {
                    Some("app" | "appex" | "xpc" | "systemextension" | "qlgenerator") => {
                        (path.join("Contents/Info.plist"), "CFBundleIdentifier")
                    }
                    Some("plist") if relative.starts_with("Library/Launch") => (path, "Label"),
                    _ => continue,
                };
                if !plain(&info) {
                    continue;
                }
                if let Some(d) = plist_dict(&info)
                    && let Some(sub) = getstr(&d, key)
                    && identifier(sub)
                    && !protected_id(sub)
                {
                    if valid_component(&main, sub) {
                        result.components.insert(sub.to_ascii_lowercase());
                    } else {
                        result.linked.insert(sub.to_ascii_lowercase());
                    }
                }
            }
        }
        result.groups = app.groups.clone();
        result
    }
}

fn valid_component(main: &str, id: &str) -> bool {
    !main.is_empty()
        && identifier(id)
        && id.to_ascii_lowercase().starts_with(&format!("{main}."))
        && !protected_id(id)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hit {
    pub path: PathBuf,
    pub category: Category,
    pub reason: String,
    pub review: bool,
    pub locked: bool,
    pub identity: FileId,
    pub parent: FileId,
    pub size: Size,
    pub system: bool,
}
impl Hit {
    pub fn same_target(&self, checked: &Hit) -> bool {
        self.path == checked.path
            && self.identity == checked.identity
            && self.parent == checked.parent
            && !self.locked
            && !checked.locked
            && (!self.review || checked.review)
            && self.category == checked.category
    }
    pub fn unchanged(&self) -> bool {
        plain(&self.path)
            && FileId::get(&self.path) == Some(self.identity)
            && self.path.parent().and_then(FileId::get) == Some(self.parent)
    }
}

#[derive(Default, Clone, Debug, Serialize)]
pub struct Report {
    pub hits: Vec<Hit>,
    pub warnings: Vec<String>,
    pub locations: usize,
}

#[derive(Clone)]
struct Root {
    path: PathBuf,
    category: Category,
    system: bool,
    vendor: Option<String>,
}

fn locations(dirs: &Dirs, app: &App) -> Vec<Root> {
    let mut out = Vec::new();
    for (base, system) in [
        (dirs.home.join("Library"), false),
        (dirs.system.join("Library"), true),
    ] {
        for (name, category) in [
            ("Application Support", Support),
            ("Application Support/CrashReporter", Logs),
            ("Preferences", Preferences),
            ("Preferences/ByHost", Preferences),
            ("Caches", Cache),
            ("Logs", Logs),
            ("Logs/DiagnosticReports", Logs),
            ("LaunchAgents", Login),
            ("PreferencePanes", Extensions),
            ("QuickLook", Extensions),
            ("Internet Plug-Ins", Extensions),
            ("Screen Savers", Extensions),
            ("Services", Extensions),
            ("Input Methods", Extensions),
            ("Audio/Plug-Ins/Components", Extensions),
            ("Audio/Plug-Ins/VST", Extensions),
            ("Audio/Plug-Ins/VST3", Extensions),
        ] {
            out.push(Root {
                path: base.join(name),
                category,
                system,
                vendor: None,
            });
        }
        if !system {
            for (name, category) in [
                ("Saved Application State", State),
                ("Application Scripts", Container),
                ("Containers", Container),
                ("Group Containers", Shared),
                ("HTTPStorages", Cache),
                ("WebKit", Cache),
                ("Cookies", State),
                (
                    "Application Support/com.apple.sharedfilelist/com.apple.LSSharedFileList.ApplicationRecentDocuments",
                    State,
                ),
                (
                    "Application Support/com.apple.sharedfilelist/com.apple.LSSharedFileList.ApplicationRecentDocuments/ByHost",
                    State,
                ),
                ("SyncedPreferences", Preferences),
                ("Autosave Information", State),
                ("CrashReporter", Logs),
                ("Application Support/DiagnosticReports", Logs),
                ("LaunchDaemons", Login),
                ("Application Support/CEF", Cache),
                (
                    "Application Support/Chromium/NativeMessagingHosts",
                    Extensions,
                ),
                (
                    "Application Support/Google/Chrome/NativeMessagingHosts",
                    Extensions,
                ),
                (
                    "Application Support/Mozilla/NativeMessagingHosts",
                    Extensions,
                ),
                ("BackgroundItems", Login),
                ("Application Support/Code/User/globalStorage", Extensions),
            ] {
                out.push(Root {
                    path: base.join(name),
                    category,
                    system,
                    vendor: None,
                });
            }
        } else {
            for (name, category) in [
                ("LaunchDaemons", Login),
                ("PrivilegedHelperTools", Helpers),
                ("StartupItems", Login),
                ("Frameworks", Extensions),
                ("Application Support/CrashReportViewer", Logs),
            ] {
                out.push(Root {
                    path: base.join(name),
                    category,
                    system,
                    vendor: None,
                });
            }
        }
        // Some vendors put a product one level below a vendor directory, e.g. Google/Chrome.
        // Never select the vendor directory based on a bundle prefix.
        let vendor = app
            .id
            .split('.')
            .nth(1)
            .filter(|_| app.id.split('.').count() >= 3);
        if let Some(vendor) = vendor
            && vendor.len() >= 3
            && !matches!(
                vendor.to_lowercase().as_str(),
                "apple" | "shared" | "common" | "system" | "library"
            )
        {
            for (dir, cat) in [
                ("Application Support", Support),
                ("Caches", Cache),
                ("Logs", Logs),
                ("Preferences", Preferences),
            ] {
                let parent = base.join(dir);
                if !plain(&parent) {
                    continue;
                }
                if let Ok(entries) = fs::read_dir(&parent) {
                    for entry in entries
                        .flatten()
                        .filter(|e| e.file_name().eq_ignore_ascii_case(vendor))
                    {
                        if app.aliases.iter().any(|n| n.eq_ignore_ascii_case(vendor)) {
                            continue;
                        }
                        out.push(Root {
                            path: entry.path(),
                            category: cat,
                            system,
                            vendor: Some(vendor.to_owned()),
                        });
                    }
                }
            }
        }
    }
    for path in &dirs.volatile {
        out.push(Root {
            path: path.clone(),
            category: Cache,
            system: false,
            vendor: None,
        });
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Why {
    Bundle,
    Component,
    Name,
    Family,
    Launch,
    Group,
    Log,
    Receipt,
    Linked,
}

struct Matcher<'a> {
    app: &'a App,
    hints: &'a Hints,
    main: String,
    names: Vec<String>,
    others: HashSet<String>,
    duplicates: bool,
}
impl<'a> Matcher<'a> {
    fn new(app: &'a App, hints: &'a Hints, all: &[App]) -> Self {
        let mut others = HashSet::new();
        for other in all
            .iter()
            .filter(|a| a.installed && a.identity != app.identity)
        {
            others.insert(other.id.to_lowercase());
            others.extend(other.aliases.iter().map(|n| normalized_key(n)));
            others.extend(other.groups.iter().cloned());
            others.extend(other.helpers.iter().cloned());
        }
        others.remove("");
        Self {
            app,
            hints,
            main: app.id.to_ascii_lowercase(),
            names: app
                .aliases
                .iter()
                .filter(|s| safe_name(s))
                .map(|s| normalized_key(s))
                .collect(),
            others,
            duplicates: app.has_duplicate(all),
        }
    }
    fn matches(&self, name: &str, root: &Root) -> Option<Why> {
        let cat = root.category;
        if name.starts_with('.')
            || protected_id(name)
            || name.chars().any(char::is_control)
            || name.ends_with(".app")
        {
            return None;
        }
        let key = base_name(name, cat);
        if matches!(cat, Shared | Container) && self.hints.groups.contains(key) {
            return Some(Why::Group);
        }
        if cat == Shared
            && !self.main.is_empty()
            && (key == format!("group.{}", self.main)
                || key
                    .strip_suffix(&format!(".{}", self.main))
                    .is_some_and(|team| {
                        team.len() == 10 && team.bytes().all(|c| c.is_ascii_alphanumeric())
                    }))
        {
            return Some(Why::Group);
        }
        if !self.main.is_empty() {
            if key == self.main || name == self.main {
                return Some(Why::Bundle);
            }
            if self.hints.components.contains(key) && valid_component(&self.main, key) {
                return Some(Why::Component);
            }
            if self.hints.linked.contains(key) && identifier(key) && !protected_id(key) {
                return Some(Why::Linked);
            }
            if let Some(tail) = key
                .strip_prefix(&self.main)
                .and_then(|s| s.strip_prefix('.'))
                && matches!(
                    tail,
                    "helper"
                        | "updater"
                        | "launcher"
                        | "agent"
                        | "daemon"
                        | "loginitem"
                        | "shipit"
                        | "sparkle"
                        | "sparkle.updater"
                        | "launchagent"
                        | "launchdaemon"
                        | "privilegedhelper"
                        | "update"
                        | "helper.renderer"
                        | "crashpad"
                        | "sandbox"
                        | "helper.gpu"
                        | "xpc"
                        | "updaterdaemon"
                )
            {
                return Some(Why::Family);
            }
            if cat == Preferences
                && key
                    .strip_prefix(&self.main)
                    .and_then(|s| s.strip_prefix('.'))
                    .is_some_and(uuid)
            {
                return Some(Why::Bundle);
            }
            if cat == Logs && diagnostic_name(&self.main, name) {
                return Some(Why::Log);
            }
        }
        if matches!(cat, Shared | Container) {
            return None;
        }
        for alias in &self.names {
            if key == alias || name == alias {
                return Some(Why::Name);
            }
            if cat == Logs && diagnostic_name(alias, name) {
                return Some(Why::Log);
            }
            if let Some(vendor) = root.vendor.as_deref()
                && let Some(product) = alias.strip_prefix(&format!("{} ", vendor.to_lowercase()))
                && product.len() >= 3
                && key == product
                && safe_name(product)
            {
                return Some(Why::Name);
            }
        }
        None
    }

    fn classify(&self, root: &Root, path: &Path, name: &str) -> Option<(Why, bool)> {
        let mut why = self.matches(name, root);
        let mut conflict =
            self.others.contains(base_name(name, root.category)) || self.others.contains(name);
        if root.system && self.hints.receipt.candidates.contains(path) {
            conflict |= self.hints.receipt.protect(path);
            if why.is_none() {
                why = Some(Why::Receipt);
            }
        }
        if root.category == Login
            && name.ends_with(".plist")
            && let Some(d) = plist_dict(path)
        {
            let program = getstr(&d, "Program")
                .or_else(|| d.get("ProgramArguments")?.as_array()?.first()?.as_string());
            if let Some(program) = program {
                let p = Path::new(program);
                if !self.app.by_name()
                    && p.starts_with(&self.app.path)
                    && !p
                        .components()
                        .any(|c| matches!(c, std::path::Component::ParentDir))
                {
                    why = Some(Why::Launch);
                } else if p
                    .ancestors()
                    .any(|a| a.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")))
                {
                    conflict = true;
                }
            }
            if why.is_none()
                && let Some(label) = getstr(&d, "Label")
            {
                why = self
                    .matches(&label.to_lowercase(), root)
                    .map(|_| Why::Family);
            }
        }
        Some((why?, conflict))
    }
}

fn diagnostic_name(base: &str, name: &str) -> bool {
    let Some(suffix) = name.strip_prefix(base) else {
        return false;
    };
    let Some(tail) = suffix.strip_prefix(['-', '_', '.']) else {
        return false;
    };
    let is_dated = tail
        .as_bytes()
        .get(..4)
        .is_some_and(|v| v.iter().all(u8::is_ascii_digit));
    (is_dated
        && [
            ".log", ".ips", ".crash", ".diag", ".hang", ".spin", ".log.gz",
        ]
        .iter()
        .any(|e| tail.ends_with(e)))
        || (tail.ends_with(".plist") && uuid(&tail[..tail.len() - 6]))
}
fn uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
}
fn base_name(name: &str, category: Category) -> &str {
    let suffixes: &[&str] = match category {
        Preferences | Login => &[".plist.lockfile", ".plist", ".lockfile"],
        Logs => &[".log", ".log.gz", ".ips", ".crash", ".plist"],
        Cache | Support => &[
            ".binarycookies",
            ".cache",
            ".sqlite-wal",
            ".sqlite-shm",
            ".sqlite",
            ".db-wal",
            ".db-shm",
            ".db",
            ".plist",
            ".savedstate",
        ],
        State => &[
            ".savedstate",
            ".binarycookies",
            ".sfl2",
            ".sfl3",
            ".sfl4",
            ".sfl",
            ".plist",
        ],
        Extensions => &[
            ".prefpane",
            ".qlgenerator",
            ".plugin",
            ".saver",
            ".service",
            ".framework",
            ".vst3",
            ".vst",
            ".component",
            ".json",
        ],
        _ => &[],
    };
    suffixes
        .iter()
        .find_map(|s| name.strip_suffix(s))
        .unwrap_or(name)
}

pub fn scan(
    dirs: &Dirs,
    app: &App,
    hints: &Hints,
    catalog: &[App],
    cancel: &AtomicBool,
    with_sizes: bool,
) -> Report {
    let matcher = Matcher::new(app, hints, catalog);
    let mut result = Report::default();
    let mut seen = HashSet::new();
    let journal = dirs.journal_dir();
    if hints.receipt.suite {
        result
            .warnings
            .push("同一安装包还包含其他应用，已保护收据中可能共用的组件。".into());
    }
    if hints.receipt.incomplete {
        result
            .warnings
            .push("安装包清单未能完整读取，请核对厂商的卸载说明。".into());
    }
    if matcher.duplicates {
        result
            .warnings
            .push("另一个安装副本使用相同的应用标识，已保护关联文件。".into());
    }
    if app.id.is_empty() {
        result
            .warnings
            .push("此应用缺少有效标识，仅列出名称匹配的候选项。".into());
    }
    for root in locations(dirs, app) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if app.by_name()
            && app.id.is_empty()
            && (root.system
                || !matches!(root.category, Support | Cache | Preferences | Logs | State))
        {
            continue;
        }
        result.locations += 1;
        let warn = |e: &std::io::Error| format!("未能检查 {}  ({})", root.path.display(), e);
        match fs::symlink_metadata(&root.path) {
            Ok(meta) if meta.is_dir() && plain(&root.path) => {}
            Ok(meta) if meta.is_symlink() => {
                result
                    .warnings
                    .push(format!("已跳过链接 {}", root.path.display()));
                continue;
            }
            Ok(_) => continue,
            Err(e) => {
                if e.kind() != std::io::ErrorKind::NotFound {
                    result.warnings.push(warn(&e));
                }
                continue;
            }
        }
        let Some(parent) = FileId::get(&root.path) else {
            continue;
        };
        let entries = match fs::read_dir(&root.path) {
            Ok(es) => es,
            Err(e) => {
                result.warnings.push(warn(&e));
                continue;
            }
        };
        for entry in entries {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let entry = match entry {
                Ok(e) => e,
                Err(e) => {
                    result.warnings.push(warn(&e));
                    continue;
                }
            };
            let path = entry.path();
            let Some(name) = path
                .file_name()
                .and_then(|n| n.to_str())
                .map(normalized_key)
            else {
                continue;
            };
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_file() && !file_type.is_dir() {
                continue;
            }
            if name.starts_with('.')
                || protected_id(&name)
                || (!app.by_name() && path.starts_with(&app.path))
                || app.path.starts_with(&path)
                || journal.starts_with(&path)
                || path.starts_with(&journal)
                || name.ends_with(".app")
                || name.chars().any(char::is_control)
            {
                continue;
            }
            let Some((why, conflict)) = matcher.classify(&root, &path, &name) else {
                continue;
            };
            if app.by_name() && root.system && !matches!(why, Why::Bundle) {
                continue;
            }
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(identity) = FileId::get(&path) else {
                result
                    .warnings
                    .push(format!("无权读取或项目已改变  {}", path.display()));
                continue;
            };
            let locked = matcher.duplicates
                || conflict
                || catalog
                    .iter()
                    .any(|a| a.installed && a.path.starts_with(&path));
            let review = locked
                || root.system
                || root.vendor.is_some()
                || !matches!(why, Why::Bundle | Why::Component)
                || matches!(
                    root.category,
                    Support | Container | Shared | Extensions | Helpers | Login
                )
                || root.path.ends_with("Autosave Information");
            let reason = if locked {
                "可能仍被其他应用或副本使用"
            } else if root.vendor.is_some() {
                "厂商目录内的同名项目"
            } else {
                match why {
                    Why::Bundle => match root.category {
                        Container | Support => "应用标识匹配，可能包含用户数据",
                        Shared => "可能被多个应用共用",
                        _ => "应用标识精确匹配",
                    },
                    Why::Receipt => "安装收据列出的系统组件，请核实归属",
                    Why::Linked => "应用声明的辅助工具或内嵌组件，请核实归属",
                    Why::Component => "应用包内的附属组件标识匹配",
                    Why::Name => "名称相同，请核实归属",
                    Why::Family => "辅助组件标识相关，请核实归属",
                    Why::Launch => "启动项直接指向此应用",
                    Why::Group => "应用组可能由多个应用共用",
                    Why::Log => "名称和诊断文件格式匹配",
                }
            };
            let size = if with_sizes {
                catalog::measure(&path, cancel, 150_000)
            } else {
                Size::default()
            };
            result.hits.push(Hit {
                path,
                category: root.category,
                reason: reason.into(),
                review,
                locked,
                identity,
                parent,
                size,
                system: root.system,
            });
        }
    }
    // A shared parent must never carry an unchecked child into the Trash.
    let paths = result
        .hits
        .iter()
        .map(|h| h.path.clone())
        .collect::<Vec<_>>();
    for hit in &mut result.hits {
        if paths
            .iter()
            .any(|p| p != &hit.path && p.starts_with(&hit.path))
        {
            hit.locked = true;
            hit.review = true;
            hit.reason = "包含独立列出的子项，已保护父目录".into();
        }
    }
    result.hits.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| a.path.cmp(&b.path))
    });
    result.warnings.sort();
    result.warnings.dedup();
    result
}
