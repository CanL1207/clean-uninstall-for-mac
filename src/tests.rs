//! All fixtures, including the explicit native integration test, are disposable.
use crate::{
    catalog::{self, App, Dirs},
    mac,
    operation::{self, Job, Preview, Recycler, SystemTrash},
    scan,
};
use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
};
static NEXT: AtomicUsize = AtomicUsize::new(0);
const ID: &str = "org.cleanuninstall.TestSlate";
struct Fixture {
    root: PathBuf,
    dirs: Dirs,
    app: PathBuf,
    bucket: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let root = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "clean-uninstall-fixture-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let dirs = Dirs {
            home: root.join("User"),
            system: root.join("Machine"),
            volatile: vec![root.join("Temp")],
        };
        let app = dirs.system.join(format!(
            "Applications/TestSlate-{}-{}.app",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let bucket = root.join("Bin");
        fs::create_dir(&bucket).unwrap();
        fs::create_dir_all(dirs.home.join("Library/Application Support")).unwrap();
        make_app(&app, ID, "Slate");
        Self {
            root,
            dirs,
            app,
            bucket,
        }
    }
    fn data(&self, path: &str) -> PathBuf {
        let path = self.dirs.home.join("Library").join(path);
        write(&path, b"sample");
        path
    }
    fn preview(&self) -> Preview {
        let apps = catalog::discover(&self.dirs, &[]);
        let app = apps.iter().find(|a| a.path == self.app).unwrap().clone();
        Preview::make(&self.dirs, app, &apps, None, None, &AtomicBool::new(false)).unwrap()
    }
    fn run(&self, p: &Preview, selected: &[usize]) -> Result<operation::Outcome, String> {
        Job {
            dirs: &self.dirs,
            added: &[],
            trash: self,
            stop: &AtomicBool::new(false),
        }
        .execute(p, selected, |_, _, _| {})
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        if self
            .root
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("clean-uninstall-fixture-")
        {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
}
impl Recycler for Fixture {
    fn recycle(&self, path: &Path) -> Result<Option<PathBuf>, String> {
        assert!(path.starts_with(&self.root));
        let to = self
            .bucket
            .join(NEXT.fetch_add(1, Ordering::Relaxed).to_string());
        fs::rename(path, &to).map_err(|e| e.to_string())?;
        Ok(Some(to))
    }
    fn running(&self, _: &App) -> bool {
        false
    }
    fn put_back(&self, path: &Path, original: &Path) -> Result<(), String> {
        assert!(path.starts_with(&self.bucket) && original.starts_with(&self.root));
        fs::rename(path, original).map_err(|e| e.to_string())
    }
}
fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}
fn make_app(path: &Path, id: &str, name: &str) {
    let mut d = plist::Dictionary::new();
    for (key, value) in [
        ("CFBundleIdentifier", id),
        ("CFBundleName", name),
        ("CFBundleVersion", "4.2"),
        ("CFBundleExecutable", "Slate"),
        ("CFBundlePackageType", "APPL"),
    ] {
        d.insert(key.to_string(), value.into());
    }
    write(
        &path.join("Contents/MacOS/Slate"),
        b"test data, never launched",
    );
    plist::Value::Dictionary(d)
        .to_file_binary(path.join("Contents/Info.plist"))
        .unwrap();
}
#[test]
fn discovers_nested_apps_and_protects_os_helpers_links_and_self() {
    let f = Fixture::new();
    make_app(
        &f.app.join("Contents/Helpers/Nested.app"),
        "org.slate.nested",
        "Nested",
    );
    let root = f.dirs.home.join("Applications");
    make_app(&root.join("Category/Name.app"), "io.paper.notes", "笔记");
    make_app(&root.join("Finder.app"), "com.apple.finder", "System");
    make_app(&root.join("Tool.app"), catalog::OWN_ID, "Copy");
    symlink(&f.app, root.join("Link.app")).unwrap();
    assert_eq!(catalog::discover(&f.dirs, &[]).len(), 2);
    assert!(App::load(&root.join("Link.app")).is_err());
    assert!(App::load(&root.join("Finder.app")).is_err());
    assert!(App::load(&f.app.join("Contents/Helpers/Nested.app")).is_err());
}
#[test]
fn checks_non_app_invalid_names_and_missing_executable() {
    let f = Fixture::new();
    assert!(App::load(&f.root).is_err());
    for id in ["../../x", "org..malware", "org.foo/bar", "-", "a.b"] {
        assert!(!catalog::identifier(id));
    }
    for n in [
        "../../x",
        "Cache",
        "a/b",
        "..",
        "Google",
        "com.apple.system",
        "Applications",
    ] {
        assert!(!catalog::safe_name(n));
    }
    fs::rename(
        f.app.join("Contents/MacOS/Slate"),
        f.app.join("Contents/MacOS/Lost"),
    )
    .unwrap();
    assert!(App::load(&f.app).is_err());
}
#[test]
fn precise_identifiers_diagnostics_and_group_rules() {
    let f = Fixture::new();
    for rel in [
        "Caches/org.cleanuninstall.TestSlate",
        "Preferences/org.cleanuninstall.TestSlate.plist",
        "HTTPStorages/org.cleanuninstall.TestSlate.binarycookies",
        "Saved Application State/org.cleanuninstall.TestSlate.savedState",
        "Preferences/ByHost/org.cleanuninstall.TestSlate.12345678-1234-6789-abcd-123456789012.plist",
        "Cookies/org.cleanuninstall.TestSlate.binarycookies",
    ] {
        f.data(rel);
    }
    for rel in [
        "Caches/Slate",
        "Containers/org.cleanuninstall.TestSlate",
        "Logs/DiagnosticReports/Slate-2026-10-10.ips",
        "Group Containers/group.org.cleanuninstall.TestSlate",
        "Application Support/Slate",
        "Application Scripts/org.cleanuninstall.TestSlate",
        "Preferences/org.cleanuninstall.TestSlate.helper.plist",
    ] {
        f.data(rel);
    }
    for rel in [
        "Caches/SlateBackup",
        "Caches/Slates",
        "Caches/org.cleanuninstall.TestSlate2",
        "Preferences/org.cleanuninstall.TestSlate.OtherApp.plist",
        "Logs/Slate unrelated.log",
        "Containers/Slate",
        "Logs/Slate-other.ips",
        "Caches/com.apple.Slate",
        "Preferences/SlatePlus.plist",
    ] {
        f.data(rel);
    }
    write(&f.dirs.volatile[0].join(ID), b"temporary");
    let p = f.preview();
    assert_eq!(p.report.hits.len(), 14, "{:?}", p.report.hits);
    assert_eq!(p.report.hits.iter().filter(|h| h.review).count(), 7);
    assert!(p.report.hits.iter().all(|h| h.size.bytes > 0));
}
#[test]
fn app_groups_still_used_by_another_application_are_locked() {
    let f = Fixture::new();
    f.data("Group Containers/SAMPL3TEAM.Office");
    let mut p = f.preview();
    let mut other = p.app.clone();
    make_app(
        &f.dirs.home.join("Applications/Other.app"),
        "com.example.other",
        "Other",
    );
    other.identity = App::load(&f.dirs.home.join("Applications/Other.app"))
        .unwrap()
        .identity;
    other.id = "com.example.other".into();
    other.path = f.dirs.home.join("Applications/Other.app");
    other.groups.insert("sampl3team.office".into());
    p.hints.groups = other.groups.clone();
    let r = scan::scan(
        &f.dirs,
        &p.app,
        &p.hints,
        &[other],
        &AtomicBool::new(false),
        true,
    );
    assert_eq!(r.hits.len(), 1);
    assert!(r.hits[0].locked);
}
#[test]
fn shared_name_and_duplicate_bundle_protected() {
    let f = Fixture::new();
    f.data(&format!("Caches/{ID}"));
    make_app(
        &f.dirs.home.join("Applications/Slate Copy.app"),
        ID,
        "Slate",
    );
    let p = f.preview();
    assert!(p.report.hits[0].locked);
    assert!(f.run(&p, &[0]).is_err());
    assert!(f.app.exists());
    assert!(f.run(&p, &[]).is_ok());
    assert!(f.dirs.home.join("Library/Caches").join(ID).exists());
}
#[test]
fn symlink_candidates_and_symlink_roots_are_skipped() {
    let f = Fixture::new();
    let outside = f.root.join("Important");
    write(&outside.join(ID), b"keep");
    let cache = f.dirs.home.join("Library/Caches");
    symlink(&outside, &cache).unwrap();
    symlink(
        &outside,
        f.dirs.home.join("Library/Application Support/Slate"),
    )
    .unwrap();
    let p = f.preview();
    assert!(p.report.hits.is_empty());
    assert!(!p.report.warnings.is_empty());
    assert_eq!(fs::read(outside.join(ID)).unwrap(), b"keep");
}
#[test]
fn name_match_never_selected_by_default_and_ambiguous_file_is_retained() {
    let f = Fixture::new();
    let unknown = f.data("Application Support/Slate");
    let good = f.data(&format!("Preferences/{ID}.plist"));
    let p = f.preview();
    let selected = p.report.hits.iter().position(|h| !h.review).unwrap();
    let out = f.run(&p, &[selected]).unwrap();
    assert!(unknown.exists());
    assert!(!good.exists());
    assert!(!f.app.exists());
    assert_eq!(out.remaining.report.hits.len(), 1);
    assert_eq!(out.record.rows.len(), 2);
}
#[test]
fn support_nested_ids_and_launch_target() {
    let f = Fixture::new();
    make_app(
        &f.app.join("Contents/PlugIns/Panel.appex"),
        &format!("{ID}.panel"),
        "Panel",
    );
    f.data(&format!("Caches/{ID}.panel"));
    let agent = f.data("LaunchAgents/io.unrelated.label.plist");
    let mut d = plist::Dictionary::new();
    d.insert(
        "Program".into(),
        f.app
            .join("Contents/MacOS/Slate")
            .to_string_lossy()
            .to_string()
            .into(),
    );
    plist::Value::Dictionary(d).to_file_xml(agent).unwrap();
    let p = f.preview();
    assert_eq!(p.report.hits.len(), 2);
    assert!(
        p.report
            .hits
            .iter()
            .any(|h| h.category == scan::Category::Login && h.review)
    );
}
#[test]
fn swapped_app_aborts_without_cleaning() {
    let f = Fixture::new();
    let data = f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    fs::rename(&f.app, f.root.join("original.app")).unwrap();
    make_app(&f.app, ID, "Slate");
    assert!(f.run(&p, &[0]).is_err());
    assert!(data.exists() && f.app.exists());
}
#[test]
fn replacement_and_new_files_are_reported_without_being_moved() {
    let f = Fixture::new();
    let data = f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    fs::rename(&data, f.root.join("original")).unwrap();
    write(&data, b"replacement");
    let later = f.data(&format!("Preferences/{ID}.plist"));
    let out = f.run(&p, &[0]).unwrap();
    assert_eq!(out.remaining.report.hits.len(), 2);
    assert!(out.record.rows[1].error.is_some());
    assert!(later.exists() && data.exists() && !f.app.exists());
}
#[test]
fn no_escape_through_replaced_parent_or_changed_symlink() {
    let f = Fixture::new();
    let cache = f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    let dir = cache.parent().unwrap();
    let other = f.root.join("Other");
    fs::rename(dir, &other).unwrap();
    symlink(&other, dir).unwrap();
    let out = f.run(&p, &[0]).unwrap();
    assert!(out.record.rows[1].error.is_some());
    assert!(other.join(ID).exists());
}
#[test]
fn reject_forged_indices_and_stopped_job() {
    let f = Fixture::new();
    f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    for items in [&[1234567][..], &[0, 0]] {
        assert!(f.run(&p, items).is_err());
    }
    let stopped = AtomicBool::new(true);
    let job = Job {
        dirs: &f.dirs,
        added: &[],
        trash: &f,
        stop: &stopped,
    };
    assert!(job.execute(&p, &[0], |_, _, _| {}).is_err());
    assert!(f.app.exists());
}
#[test]
fn refusal_or_running_app_never_cleans_files() {
    struct Denied(bool);
    impl Recycler for Denied {
        fn running(&self, _: &App) -> bool {
            self.0
        }
        fn recycle(&self, path: &Path) -> Result<Option<PathBuf>, String> {
            assert!(!self.0 && path.extension().unwrap() == "app");
            Err("无权限".into())
        }
        fn put_back(&self, _: &Path, _: &Path) -> Result<(), String> {
            unreachable!()
        }
    }
    let f = Fixture::new();
    let data = f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    for running in [false, true] {
        let job = Job {
            dirs: &f.dirs,
            added: &[],
            trash: &Denied(running),
            stop: &AtomicBool::new(false),
        };
        assert!(job.execute(&p, &[0], |_, _, _| {}).is_err());
    }
    assert!(f.app.exists() && data.exists());
}
#[test]
fn can_stop_between_bundle_and_cleanup_then_resume() {
    let f = Fixture::new();
    let data = f.data(&format!("Caches/{ID}"));
    let p = f.preview();
    let stop = AtomicBool::new(false);
    let job = Job {
        dirs: &f.dirs,
        added: &[],
        trash: &f,
        stop: &stop,
    };
    let out = job
        .execute(&p, &[0], |_, done, _| {
            if done == 1 {
                stop.store(true, Ordering::Release)
            }
        })
        .unwrap();
    assert!(out.record.stopped && data.exists() && !f.app.exists());
    assert!(out.remaining.report.hits[0].review);
    let later = f.run(&out.remaining, &[0]).unwrap();
    assert!(!data.exists() && later.remaining.report.hits.is_empty());
}
#[test]
fn restore_is_session_only_and_does_not_overwrite() {
    let f = Fixture::new();
    let data = f.data(&format!("Caches/{ID}"));
    let mut log = f.run(&f.preview(), &[0]).unwrap().record;
    assert!(log.can_restore());
    assert!(log.can_rescan());
    operation::save_log(&f.dirs, &[log.clone()]).unwrap();
    let loaded = operation::load_log(&f.dirs);
    assert_eq!(loaded.len(), 1);
    assert!(!loaded[0].can_restore());
    assert_eq!(
        fs::metadata(f.dirs.journal_dir().join("history.json"))
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );
    write(&data, b"new data");
    let errors = log.restore(&f);
    assert_eq!(errors.len(), 1);
    assert_eq!(fs::read(data).unwrap(), b"new data");
    assert!(f.app.exists());
}
#[test]
fn measures_hardlinks_once_and_ignores_symlinks() {
    let f = Fixture::new();
    let a = f.data("Caches/File1");
    fs::hard_link(&a, a.with_file_name("File2")).unwrap();
    symlink(&f.root, a.with_file_name("Loop")).unwrap();
    let current = catalog::measure(a.parent().unwrap(), &AtomicBool::new(false), 100);
    assert_eq!(current.bytes, 6);
    assert!(!current.partial);
    assert!(catalog::measure(a.parent().unwrap(), &AtomicBool::new(false), 1).partial);
}

#[test]
#[ignore = "Requires a live Finder Trash. Only creates, recycles and restores its own disposable files."]
fn native_trash_and_put_back() {
    objc2::rc::autoreleasepool(|_| {
        let f = Fixture::new();
        let path = f.data(&format!("Preferences/{ID}.plist"));
        let p = f.preview();
        let mut out = Job {
            dirs: &f.dirs,
            added: &[],
            trash: &SystemTrash,
            stop: &AtomicBool::new(false),
        }
        .execute(&p, &[0], |_, _, _| {})
        .unwrap();
        let moved = out.record.rows.iter().filter(|r| r.moved()).count();
        let destinations: Vec<_> = out
            .record
            .rows
            .iter()
            .filter_map(|r| r.destination.clone())
            .collect();
        let absent = !path.exists() && !f.app.exists();
        let errors = out.record.restore(&SystemTrash);
        assert!(errors.is_empty(), "{errors:?}");
        assert_eq!(moved, 2, "{:?}", out.record);
        assert!(absent && f.app.exists() && path.exists());
        assert_eq!(destinations.len(), 2);
        assert!(destinations.iter().all(|d| !d.exists()));
    });
}

#[test]
fn no_app_path_entitlement_failure_is_safe() {
    let f = Fixture::new();
    assert!(mac::group_names(&f.app).is_empty());
}

#[test]
fn short_cjk_names_and_localized_aliases_are_exact_and_opt_in() {
    let f = Fixture::new();
    make_app(&f.app, ID, "星图");
    let localization = f.app.join("Contents/Resources/en.lproj/InfoPlist.strings");
    write(&localization, br#""CFBundleDisplayName" = "StarMap";"#);
    f.data("Application Support/星图");
    f.data("Application Support/星图备份");
    f.data("Application Support/StarMap");
    f.data("Application Support/StarMap Service");
    let p = f.preview();
    assert_eq!(p.report.hits.len(), 2);
    assert!(p.report.hits.iter().all(|h| h.review && !h.locked));
}

#[test]
fn repeated_identity_is_required_after_manual_review() {
    let f = Fixture::new();
    let f1 = f.data("Application Support/Slate");
    let out = f.run(&f.preview(), &[]).unwrap();
    let d = f.dirs.home.join("Applications/Slate2.app");
    make_app(&d, ID, "Slate");
    assert!(f.run(&out.remaining, &[0]).unwrap().record.stopped);
    assert!(f1.exists() && d.exists());
}

#[test]
fn read_only_catalog_summary() {
    objc2::rc::autoreleasepool(|_| {
        if std::env::var_os("CLEAN_TEST_CATALOG").is_none() {
            return;
        }
        let dirs = mac::directories();
        let apps = catalog::discover(&dirs, &[]);
        let cjk = apps
            .iter()
            .filter(|a| a.name.chars().count() == 2 && !a.name.is_ascii())
            .count();
        let mut hits = 0;
        for app in apps
            .iter()
            .filter(|a| a.name.chars().count() == 2 && !a.name.is_ascii())
        {
            let hints = scan::Hints::collect(app);
            let r = scan::scan(&dirs, app, &hints, &apps, &AtomicBool::new(false), false);
            hits += r
                .hits
                .iter()
                .filter(|h| h.category == scan::Category::Support && h.review)
                .count();
        }
        let mut suites = 0;
        let mut manifests = 0;
        let mut components = 0;
        for app in &apps {
            let r = crate::receipts::Receipt::inspect(app);
            if r.suite {
                suites += 1;
            }
            if !r.ids.is_empty() {
                manifests += 1;
            }
            components += r.candidates.len();
        }
        println!(
            "Applications {}. Short names {cjk}. Opt-in support folders {hits}. {manifests} package matches, {suites} shared installer entries, {components} component references.",
            apps.len()
        );
    });
}

#[test]
fn declared_helper_is_detected_but_never_preselected() {
    let f = Fixture::new();
    let info = f.app.join("Contents/Info.plist");
    let mut d = catalog::plist_dict(&info).unwrap();
    let mut helpers = plist::Dictionary::new();
    helpers.insert("io.vendor.Shim".into(), "some requirement".into());
    d.insert(
        "SMPrivilegedExecutables".into(),
        plist::Value::Dictionary(helpers),
    );
    plist::Value::Dictionary(d).to_file_binary(&info).unwrap();
    write(
        &f.dirs
            .system
            .join("Library/PrivilegedHelperTools/io.vendor.Shim"),
        b"d",
    );
    write(
        &f.dirs
            .system
            .join("Library/LaunchDaemons/io.vendor.Shim.plist"),
        b"d",
    );
    let p = f.preview();
    assert_eq!(p.report.hits.len(), 2);
    assert!(
        p.report
            .hits
            .iter()
            .all(|r| r.system && r.review && !r.locked)
    );
}

#[test]
fn previous_uninstall_search_is_narrow_and_opt_in() {
    let f = Fixture::new();
    let cache = f.data("Caches/Oak Journal");
    let support = f.data("Application Support/Oak Journal");
    let other = f.data("Caches/Oak Journal Backup");
    let prefs = f.data("Preferences/io.sample.oak.plist");
    let daemon = f
        .dirs
        .system
        .join("Library/LaunchDaemons/Oak Journal.plist");
    write(&daemon, b"do not match system items by name");
    let app = App::previous("Oak Journal.app", "").unwrap();
    let p = Preview::make(
        &f.dirs,
        app,
        &[],
        Some(Default::default()),
        None,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(p.app.by_name() && p.report.hits.len() == 2);
    assert!(p.report.hits.iter().all(|h| h.review && !h.system));
    assert!(p.selection(&[]).is_err());
    let out = f.run(&p, &[0, 1]).unwrap();
    assert!(other.exists() && daemon.exists() && prefs.exists() && f.app.exists());
    assert!(!cache.exists() && !support.exists());
    assert!(out.record.can_rescan());
    let app = App::previous("", "io.sample.oak").unwrap();
    let q = Preview::make(
        &f.dirs,
        app,
        &[],
        Some(Default::default()),
        None,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert_eq!(q.report.hits.len(), 1);
    assert!(q.report.hits[0].review && q.report.hits[0].path == prefs);
}
#[test]
fn previous_lookup_cannot_target_protected_names_or_an_installed_app() {
    let f = Fixture::new();
    for (s, id) in [
        ("", ""),
        ("..", ""),
        ("X", ""),
        ("a/b", ""),
        ("", "../org.a"),
        ("", "com.apple.finder"),
        ("", "app.cleanuninstall.mac"),
        ("Apple", ""),
    ] {
        assert!(App::previous(s, id).is_err());
    }
    let apps = catalog::discover(&f.dirs, &[]);
    for a in [
        App::previous("Slate", "").unwrap(),
        App::previous("", ID).unwrap(),
    ] {
        assert!(a.has_duplicate(&apps));
        assert!(
            Preview::make(
                &f.dirs,
                a,
                &apps,
                Some(Default::default()),
                None,
                &AtomicBool::new(false)
            )
            .is_err()
        );
    }
}

#[test]
fn js_requests_can_only_choose_rust_owned_rows() {
    use crate::controller::Action;
    let cmd = r#"{"cmd":"remove","ticket":2,"items":[1,4]}"#;
    assert!(serde_json::from_str::<Action>(cmd).is_ok());
    for cmd in [
        r#"{"cmd":"remove","ticket":2,"items":["/Library"]}"#,
        r#"{"cmd":"remove","ticket":2,"items":[0],"path":"/Library"}"#,
        r#"{"cmd":"reveal","path":"/Users"}"#,
        r#"{"cmd":"select","epoch":1,"index":-1}"#,
        r#"{"cmd":"exec","command":"other"}"#,
    ] {
        assert!(serde_json::from_str::<Action>(cmd).is_err());
    }
}
