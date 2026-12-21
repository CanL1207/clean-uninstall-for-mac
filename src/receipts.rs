//! Optional package receipts. A BOM describes what was once installed, not
//! who owns every file today. No receipt can authorize a removal on its own.
use crate::catalog::{self, App};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    io::Read,
    path::{Component, Path, PathBuf},
    process::{Command, Stdio},
};

#[derive(Default, Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub ids: BTreeSet<String>,
    pub candidates: BTreeSet<PathBuf>,
    pub suite: bool,
    pub incomplete: bool,
}
fn query(op: &str, target: &OsStr, limit: u64) -> Option<Vec<u8>> {
    let mut process = Command::new("/usr/sbin/pkgutil")
        .arg(op)
        .arg(target)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut output = Vec::new();
    let read = process
        .stdout
        .take()?
        .take(limit + 1)
        .read_to_end(&mut output);
    if read.is_err() || output.len() as u64 > limit {
        let _ = process.kill();
        let _ = process.wait();
        return None;
    }
    process.wait().ok()?.success().then_some(output)
}
fn eligible_receipt_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 180
        && !id.starts_with('-')
        && !catalog::protected_id(id)
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn parse_owners(text: &str) -> BTreeSet<String> {
    text.lines()
        .filter_map(|line| line.strip_prefix("pkgid: "))
        .filter(|id| eligible_receipt_id(id))
        .map(str::to_string)
        .collect()
}
fn receipt_ids(path: &Path) -> Option<BTreeSet<String>> {
    // On some macOS releases --file-info-plist succeeds with empty stdout even
    // for recorded files. Keep the parser restricted to the stable pkgid field.
    let bytes = query("--file-info", path.as_os_str(), 512 * 1024)?;
    Some(parse_owners(std::str::from_utf8(&bytes).ok()?))
}
fn prefix(id: &str) -> Option<PathBuf> {
    let bytes = query("--pkg-info-plist", OsStr::new(id), 512 * 1024)?;
    let d = plist::Value::from_reader_xml(bytes.as_slice())
        .ok()?
        .into_dictionary()?;
    if catalog::getstr(&d, "volume") != Some("/") || catalog::getstr(&d, "pkgid") != Some(id) {
        return None;
    }
    let prefix = Path::new("/").join(catalog::getstr(&d, "install-location").unwrap_or(""));
    (!prefix
        .components()
        .any(|c| matches!(c, Component::ParentDir)))
    .then_some(prefix)
}

/// Only individual system components in already-scanned directories count as
/// receipt candidates. A BOM cannot nominate a custom cleanup root.
fn component(path: &Path) -> bool {
    const ROOTS: &[&str] = &[
        "/Library/PrivilegedHelperTools",
        "/Library/LaunchDaemons",
        "/Library/LaunchAgents",
        "/Library/PreferencePanes",
        "/Library/Internet Plug-Ins",
        "/Library/QuickLook",
        "/Library/Audio/Plug-Ins/Components",
        "/Library/Audio/Plug-Ins/VST",
        "/Library/Audio/Plug-Ins/VST3",
        "/Library/Screen Savers",
        "/Library/Services",
        "/Library/Frameworks",
    ];
    let Some(parent) = path.parent().and_then(|p| p.to_str()) else {
        return false;
    };
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    ROOTS.contains(&parent)
        && catalog::safe_name(name)
        && !name.to_lowercase().contains("com.apple.")
}

impl Receipt {
    fn read_manifest(&mut self, app: &Path, root: &Path, files: &str) {
        let mut included = false;
        let mut other = false;
        let mut components = BTreeSet::new();
        for raw in files.lines() {
            let relative = Path::new(raw);
            if raw.starts_with("._")
                || raw.contains("/._")
                || raw.chars().any(char::is_control)
                || raw.len() > 4096
                || relative.is_absolute()
                || relative
                    .components()
                    .any(|c| matches!(c, Component::ParentDir))
            {
                continue;
            }
            let p = root.join(relative);
            if p.starts_with(app) {
                included = true;
                continue;
            }
            if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
                && p.starts_with("/Applications")
            {
                other = true;
            }
            if component(&p) && components.len() < 256 {
                components.insert(p);
            }
        }
        if included {
            self.suite |= other;
            self.candidates.extend(components);
        } else {
            self.incomplete = true;
        }
    }
    pub fn inspect(app: &App) -> Self {
        let mut out = Self::default();
        if !app.installed || !app.path.starts_with("/Applications") || !app.same_bundle() {
            return out;
        }
        let Some(ids) = receipt_ids(&app.path) else {
            return out;
        };
        if ids.len() > 6 {
            out.incomplete = true;
        }
        for id in ids.into_iter().take(6) {
            let Some(prefix) = prefix(&id) else {
                out.incomplete = true;
                continue;
            };
            out.ids.insert(id.clone());
            let Some(files) = query("--files", OsStr::new(&id), 12 * 1024 * 1024)
                .and_then(|bytes| String::from_utf8(bytes).ok())
            else {
                out.incomplete = true;
                continue;
            };
            out.read_manifest(&app.path, &prefix, &files);
        }
        out
    }

    pub fn protect(&self, path: &Path) -> bool {
        if self.suite || self.incomplete {
            return true;
        }
        // The receipt must also still name this exact file at review time.
        let Some(records) = receipt_ids(path) else {
            return true;
        };
        records.is_empty() || records.iter().any(|id| !self.ids.contains(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_multi_owner_parser() {
        let owners = parse_owners(
            "volume: /\npath: /Applications/A.app\n\npkgid: One.2\nuid: 0\npkgid: org.two.b\npkgid: --files\npkgid: ../not\npkgid: org.two.b\n",
        );
        assert_eq!(owners, BTreeSet::from(["One.2".into(), "org.two.b".into()]));
    }
    #[test]
    fn bom_is_bounded_to_known_roots_and_detects_an_app_suite() {
        let mut receipt = Receipt::default();
        receipt.read_manifest(Path::new("/Applications/One.app"),Path::new("/"),
            "Applications/One.app\nApplications/One.app/Contents/Helpers/Tool.app\nApplications/Two.app\nLibrary/LaunchAgents/io.acme.worker.plist\nLibrary/PrivilegedHelperTools/org.company.agent\nLibrary/LaunchAgents/com.apple.some.plist\nLibrary/LaunchAgents/../../Users/test\n/Library/LaunchAgents/x.plist\nLibrary/Frameworks/A.framework/Versions\nUsers/test/Documents/data\nLibrary/Application Support/Other");
        assert!(receipt.suite);
        assert_eq!(receipt.candidates.len(), 2);
        assert!(receipt.candidates.contains(Path::new(
            "/Library/PrivilegedHelperTools/org.company.agent"
        )));
        assert!(receipt.protect(Path::new("/Library/LaunchAgents/io.acme.worker.plist")));
    }
    #[test]
    fn ignores_a_mismatched_receipt_and_unsafe_names() {
        let mut receipt = Receipt::default();
        receipt.read_manifest(
            Path::new("/Applications/One.app"),
            Path::new("/"),
            "Applications/Two.app\nLibrary/LaunchAgents/b.plist\n",
        );
        assert!(receipt.candidates.is_empty() && receipt.incomplete);
        for id in ["----", "com.apple.pkg.launchd", "abc/def", "a\nb"] {
            assert!(!eligible_receipt_id(id));
        }
    }
}
