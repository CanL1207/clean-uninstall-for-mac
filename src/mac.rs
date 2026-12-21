//! Small, local bridges to macOS. No shell is used to delete or run applications.
use crate::catalog::{self, App, Dirs};
use base64::prelude::*;
use objc2::{
    AnyThread,
    rc::{Retained, autoreleasepool},
    runtime::AnyObject,
};
use objc2_app_kit::{
    NSBitmapImageFileType, NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace,
    NSGraphicsContext, NSImage, NSRunningApplication, NSWorkspace,
};
use objc2_foundation::{
    NSArray, NSDictionary, NSFileManager, NSHomeDirectory, NSPoint, NSPropertyListFormat,
    NSPropertyListSerialization, NSRect, NSSize, NSString, NSURL,
};
use std::{
    ffi::{CStr, c_void},
    path::{Path, PathBuf},
    ptr,
};

fn user_dir(code: libc::c_int) -> Option<PathBuf> {
    let mut bytes = vec![0i8; libc::PATH_MAX as usize];
    // SAFETY: confstr receives a writable PATH_MAX buffer; reject truncation.
    let len = unsafe { libc::confstr(code, bytes.as_mut_ptr(), bytes.len()) };
    if len < 2 || len > bytes.len() {
        return None;
    }
    let text = unsafe { CStr::from_ptr(bytes.as_ptr()) }.to_str().ok()?;
    let path = Path::new(text).canonicalize().ok()?;
    (path.starts_with("/private/var/folders") && path.components().count() >= 7).then_some(path)
}

pub fn directories() -> Dirs {
    let home = PathBuf::from(NSHomeDirectory().to_string());
    let volatile = [
        libc::_CS_DARWIN_USER_TEMP_DIR,
        libc::_CS_DARWIN_USER_CACHE_DIR,
    ]
    .into_iter()
    .filter_map(user_dir)
    .collect();
    Dirs {
        home,
        system: "/".into(),
        volatile,
    }
}

#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecStaticCodeCreateWithPath(
        url: *const NSURL,
        flags: u32,
        object: *mut *const c_void,
    ) -> i32;
    fn SecCodeCopySigningInformation(
        code: *const c_void,
        flags: u32,
        info: *mut *const c_void,
    ) -> i32;
    static kSecCodeInfoEntitlementsDict: *const c_void;
}
#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDictionaryGetValue(dict: *const c_void, key: *const c_void) -> *const c_void;
    fn CFRelease(obj: *const c_void);
}
struct OwnedCF(*const c_void);
impl Drop for OwnedCF {
    fn drop(&mut self) {
        unsafe { CFRelease(self.0) }
    }
}

/// Return only the App Group IDs that are declared in the bundle's entitlements.
/// Security.framework reports both XML and DER entitlements on recent macOS.
pub fn app_groups(path: &Path) -> Option<plist::Dictionary> {
    let url = NSURL::from_file_path(path)?;
    // SAFETY: NSURL and CFURL are toll-free bridged. Both Create/Copy
    // references stay alive through serialization and are released by OwnedCF.
    let data = unsafe {
        let mut code = ptr::null();
        if SecStaticCodeCreateWithPath(&*url, 0, &mut code) != 0 || code.is_null() {
            return None;
        }
        let code = OwnedCF(code);
        let mut info = ptr::null();
        const SIGNING_INFO: u32 = 1 << 1;
        if SecCodeCopySigningInformation(code.0, SIGNING_INFO, &mut info) != 0 || info.is_null() {
            return None;
        }
        let info = OwnedCF(info);
        let value = CFDictionaryGetValue(info.0, kSecCodeInfoEntitlementsDict)
            .cast::<AnyObject>()
            .as_ref()?;
        NSPropertyListSerialization::dataWithPropertyList_format_options_error(
            value,
            NSPropertyListFormat::BinaryFormat_v1_0,
            0,
        )
        .ok()?
    };
    if data.len() > 1024 * 1024 {
        return None;
    }
    plist::Value::from_reader(std::io::Cursor::new(data.to_vec()))
        .ok()?
        .into_dictionary()
}

pub fn reveal(path: &Path) -> bool {
    if !path.try_exists().unwrap_or(false) {
        return false;
    }
    if let Some(url) = NSURL::from_file_path(path) {
        NSWorkspace::sharedWorkspace()
            .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
        true
    } else {
        false
    }
}
pub fn privacy_settings() -> bool {
    let Some(url) = NSURL::URLWithString(&NSString::from_str(
        "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles",
    )) else {
        return false;
    };
    NSWorkspace::sharedWorkspace().openURL(&url)
}

/// Use the system Trash API, including the actual destination selected on collision.
/// Never substitute unlink, rm, or an administrator shell on an error.
pub fn trash(path: &Path) -> Result<Option<PathBuf>, String> {
    let url = NSURL::from_file_path(path).ok_or("文件路径无效")?;
    let id = catalog::FileId::get(path).ok_or("项目已移动或无权访问。")?;
    let mut destination = None;
    match NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, Some(&mut destination))
    {
        Ok(()) => Ok(destination.and_then(|url| url.to_file_path())),
        Err(e)
            if e.domain().to_string() == "NSCocoaErrorDomain"
                && e.code() == objc2_foundation::NSFileWriteNoPermissionError
                && (path.starts_with("/Applications") || path.starts_with("/Library")) =>
        {
            workspace_trash(path.to_owned(), id)
        }
        Err(e) => Err(format!(
            "{}（{} {}）",
            e.localizedDescription(),
            e.domain(),
            e.code()
        )),
    }
}

/// Only the system's file operation may offer an authorization prompt.
/// Dispatch to the main queue and leave the worker waiting for the response.
/// No password, command string or privilege is ever passed to this process.
fn workspace_trash(path: PathBuf, id: catalog::FileId) -> Result<Option<PathBuf>, String> {
    use block2::RcBlock;
    use objc2_foundation::{NSError, NSThread};
    use std::ptr::NonNull;
    if NSThread::isMainThread_class() {
        return Err("需要在访达中处理此受限项目。".into());
    }
    let (tx, rx) = std::sync::mpsc::channel();
    dispatch2::DispatchQueue::main().exec_async(move || {
        if !catalog::plain(&path) || catalog::FileId::get(&path) != Some(id) {
            let _ = tx.send(Err("项目已更改，已停止。".into()));
            return;
        }
        let Some(url) = NSURL::from_file_path(&path) else {
            let _ = tx.send(Err("项目路径无效。".into()));
            return;
        };
        let urls = NSArray::from_slice(&[&*url]);
        let completion = RcBlock::new(
            move |map: NonNull<NSDictionary<NSURL, NSURL>>, error: *mut NSError| {
                // SAFETY: AppKit guarantees the mapping during the completion call.
                let result = if let Some(dest) = unsafe { map.as_ref() }.allValues().firstObject() {
                    Ok(dest.to_file_path())
                } else if let Some(error) = unsafe { error.as_ref() } {
                    Err(error.localizedDescription().to_string())
                } else {
                    Err("系统未能移动此项目，原位置已保留。".into())
                };
                let _ = tx.send(result);
            },
        );
        NSWorkspace::sharedWorkspace().recycleURLs_completionHandler(&urls, Some(&completion));
    });
    rx.recv()
        .map_err(|_| "系统文件操作被中断，请在访达中检查。".to_string())?
}

fn running() -> Retained<NSArray<NSRunningApplication>> {
    NSWorkspace::sharedWorkspace().runningApplications()
}
fn main_path(process: &NSRunningApplication) -> Option<PathBuf> {
    process
        .bundleURL()
        .and_then(|url| url.to_file_path())
        .or_else(|| process.executableURL().and_then(|url| url.to_file_path()))
}

pub fn running_paths() -> Vec<PathBuf> {
    running()
        .iter()
        .filter(|process| !process.isTerminated())
        .filter_map(|p| main_path(&p))
        .collect()
}

pub fn active(app: &App) -> bool {
    running().iter().any(|p| {
        !p.isTerminated()
            && ((!app.by_name() && main_path(&p).is_some_and(|path| path.starts_with(&app.path)))
                || (app.by_name()
                    && p.localizedName().is_some_and(|name| {
                        app.aliases
                            .iter()
                            .any(|alias| normalized_key(alias) == normalized_key(&name.to_string()))
                    }))
                || (!app.installed
                    && !app.id.is_empty()
                    && p.bundleIdentifier()
                        .is_some_and(|id| id.to_string().eq_ignore_ascii_case(&app.id))))
    })
}

/// Ask only the chosen main application to quit. Never force a termination.
pub fn request_quit(app: &App) -> bool {
    if !app.installed || !app.same_bundle() {
        return false;
    }
    let mut sent = false;
    for process in running().iter() {
        if !process.isTerminated() && main_path(&process).as_deref() == Some(app.path.as_path()) {
            sent |= process.terminate();
        }
    }
    sent
}

pub fn png(image: &NSImage, width: isize, height: isize) -> Option<Vec<u8>> {
    if !(1..=6000).contains(&width) || !(1..=5000).contains(&height) {
        return None;
    }
    // SAFETY: null planes request AppKit-managed storage, with 8-bit RGBA.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),ptr::null_mut(),width,height,8,4,true,false,NSDeviceRGBColorSpace,0,0)?
    };
    let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&context));
    image.drawInRect_fromRect_operation_fraction(
        NSRect::new(NSPoint::ZERO, NSSize::new(width as f64, height as f64)),
        NSRect::ZERO,
        NSCompositingOperation::SourceOver,
        1.0,
    );
    NSGraphicsContext::restoreGraphicsState_class();
    let data = unsafe {
        bitmap
            .representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())?
    };
    Some(data.to_vec())
}

pub fn icon(path: &Path) -> Option<String> {
    autoreleasepool(|_| {
        if !catalog::plain(path) {
            return None;
        }
        let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path.to_str()?));
        Some(BASE64_STANDARD.encode(png(&image, 160, 160)?))
    })
}

pub fn group_names(path: &Path) -> std::collections::BTreeSet<String> {
    use catalog::{getstr, identifier, protected_id};
    let mut result = std::collections::BTreeSet::new();
    if let Some(d) = app_groups(path)
        && let Some(groups) = d
            .get("com.apple.security.application-groups")
            .and_then(|v| v.as_array())
    {
        let team = getstr(&d, "com.apple.developer.team-identifier").unwrap_or_default();
        for group in groups.iter().filter_map(|v| v.as_string()).take(128) {
            if identifier(group)
                && !protected_id(group)
                && (group.starts_with("group.")
                    || (!team.is_empty() && group.starts_with(&format!("{team}."))))
                && !group.to_lowercase().contains("com.apple.")
            {
                result.insert(group.to_ascii_lowercase());
            }
        }
    }

    result
}

pub fn restore(path: &Path, original: &Path) -> Result<(), String> {
    let src = NSURL::from_file_path(path).ok_or("无效的废纸篓路径。")?;
    let dst = NSURL::from_file_path(original).ok_or("无效的原始路径。")?;
    // FileManager rejects an existing destination instead of replacing it.
    NSFileManager::defaultManager()
        .moveItemAtURL_toURL_error(&src, &dst)
        .map_err(|e| e.localizedDescription().to_string())
}

/// InfoPlist.strings may be a binary plist, UTF-16 or OpenStep strings table.
/// The system parser understands all three without loading any bundle code.
pub fn localized_names(bundle: &Path) -> Vec<String> {
    use objc2_foundation::NSData;
    let resources = bundle.join("Contents/Resources");
    let mut names = Vec::new();
    if !catalog::plain(&resources) {
        return names;
    }
    for locale in ["zh-Hans", "zh_CN", "zh", "zh-Hant", "en", "English", "Base"] {
        let file = resources.join(format!("{locale}.lproj/InfoPlist.strings"));
        if !file.exists() || !catalog::plain(&file) {
            continue;
        }
        let Ok(raw) = catalog::read_limited(&file, 1024 * 1024) else {
            continue;
        };
        // SAFETY: immutable property list, no output format pointer required.
        let Ok(plist) = (unsafe {
            NSPropertyListSerialization::propertyListWithData_options_format_error(
                &NSData::with_bytes(&raw),
                objc2_foundation::NSPropertyListMutabilityOptions(0),
                ptr::null_mut(),
            )
        }) else {
            continue;
        };
        let Ok(dict) = plist.downcast::<NSDictionary<AnyObject, AnyObject>>() else {
            continue;
        };
        for key in ["CFBundleDisplayName", "CFBundleName"] {
            if let Some(value) = dict.objectForKey(&NSString::from_str(key))
                && let Ok(text) = value.downcast::<NSString>()
            {
                let name = text.to_string();
                if catalog::safe_name(name.trim()) {
                    names.push(name.trim().to_string());
                }
            }
        }
    }
    names
}

pub fn normalized_key(text: &str) -> String {
    if text.is_ascii() {
        return text.to_ascii_lowercase();
    }
    NSString::from_str(text)
        .precomposedStringWithCanonicalMapping()
        .to_string()
        .to_lowercase()
}
