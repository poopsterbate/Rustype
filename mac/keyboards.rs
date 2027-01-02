//! Only the foreground Settings process may select or change a keyboard.
use crate::{
    cocoa::*,
    policy::{APP, INPUT, other_pinyin},
};
use std::collections::BTreeMap;
use std::{
    fs, io,
    os::unix::fs::symlink,
    path::{Path, PathBuf},
};
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn LSRegisterURL(url: Id, update: bool) -> i32;
}
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyInputSourceCategory: Id;
    static kTISCategoryKeyboardInputSource: Id;
    static kTISPropertyInputSourceID: Id;
    static kTISPropertyBundleID: Id;
    static kTISPropertyInputSourceIsEnabled: Id;
    static kTISPropertyInputSourceIsSelectCapable: Id;
    static kTISPropertyInputSourceIsEnableCapable: Id;
    static kTISPropertyLocalizedName: Id;
    static kTISPropertyInputSourceLanguages: Id;
    fn TISGetInputSourceProperty(item: Id, key: Id) -> Id;
    fn TISCreateInputSourceList(filter: Id, all: bool) -> Id;
    fn TISCopyCurrentKeyboardInputSource() -> Id;
    fn TISCopyCurrentASCIICapableKeyboardLayoutInputSource() -> Id;
    fn TISRegisterInputSource(url: Id) -> i32;
    fn TISEnableInputSource(item: Id) -> i32;
    fn TISDisableInputSource(item: Id) -> i32;
    fn TISSelectInputSource(item: Id) -> i32;
    fn CFRelease(obj: Id);
}
#[cfg(test)]
#[allow(dead_code)]
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn CFPreferencesAppSynchronize(domain: Id) -> bool;
    fn CFPreferencesAppValueIsForced(key: Id, domain: Id) -> bool;
    fn CFPreferencesCopyAppValue(key: Id, domain: Id) -> Id;
    fn CFPreferencesSetAppValue(key: Id, value: Id, domain: Id);
    static kTISNotifyEnabledKeyboardInputSourcesChanged: Id;
    static kTISPropertyIconImageURL: Id;
}
struct SourceList(Id);
impl Drop for SourceList {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) }
        }
    }
}
fn sources(id: Option<&str>) -> SourceList {
    unsafe {
        let filter = dict(&[
            (
                kTISPropertyInputSourceCategory,
                kTISCategoryKeyboardInputSource,
            ),
            (kTISPropertyInputSourceID, id.map_or(NIL, ns)),
        ]);
        SourceList(TISCreateInputSourceList(filter, id.is_some()))
    }
}
#[cfg(test)]
#[allow(dead_code)]
pub fn ids() -> Vec<String> {
    let list = sources(None);
    items(list.0)
        .into_iter()
        .map(|s| unsafe { text(TISGetInputSourceProperty(s, kTISPropertyInputSourceID)) })
        .collect()
}
pub fn current() -> (String, String) {
    unsafe {
        let value = SourceList(TISCopyCurrentKeyboardInputSource());
        if value.0.is_null() {
            return Default::default();
        }
        (
            text(TISGetInputSourceProperty(
                value.0,
                kTISPropertyInputSourceID,
            )),
            text(TISGetInputSourceProperty(value.0, kTISPropertyBundleID)),
        )
    }
}
pub fn selected() -> bool {
    let (id, bundle) = current();
    id == INPUT && bundle == INPUT
}
pub fn can_reload() -> bool {
    let (id, bundle) = current();
    !id.is_empty() && !id.starts_with(INPUT) && bundle != INPUT
}
fn flag(item: Id, key: Id) -> bool {
    let p = unsafe { TISGetInputSourceProperty(item, key) };
    !p.is_null() && yes!(p, boolValue)
}
fn ours(item: Id) -> bool {
    unsafe {
        text(TISGetInputSourceProperty(item, kTISPropertyInputSourceID)) == INPUT
            && text(TISGetInputSourceProperty(item, kTISPropertyBundleID)) == INPUT
    }
}

// Always re-query TIS after a change. The list owns the returned objects.
pub fn enabled() -> bool {
    let list = sources(None);
    items(list.0).into_iter().any(ours)
}

// Seed the disposable test account for the AppKit typing test without UI.
// The shipped Settings app always uses the native macOS permission request.
#[cfg(test)]
#[allow(dead_code)]
fn add_input_method() -> bool {
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    let domain = ns("com.apple.inputsources");
    let key = ns("AppleEnabledThirdPartyInputSources");
    if unsafe { CFPreferencesAppValueIsForced(key, domain) || !CFPreferencesAppSynchronize(domain) }
    {
        return false;
    }
    let existing = SourceList(unsafe { CFPreferencesCopyAppValue(key, domain) });
    if !existing.0.is_null() && !yes!(existing.0,isKindOfClass:class!(NSArray)) {
        return false;
    }
    let mut entries = items(existing.0);
    let bundle = ns("Bundle ID");
    for &entry in &entries {
        if !yes!(entry,isKindOfClass:class!(NSDictionary)) {
            return false;
        }
        let id = obj!(entry,objectForKey:bundle);
        if !id.is_null() && yes!(id,isEqual:ns(INPUT)) {
            return true;
        }
    }
    entries.push(dict(&[
        (bundle, ns(INPUT)),
        (ns("InputSourceKind"), ns("Keyboard Input Method")),
    ]));
    unsafe {
        CFPreferencesSetAppValue(key, array(&entries), domain);
        if !CFPreferencesAppSynchronize(domain) {
            return false;
        }
    }
    let changed = unsafe { kTISNotifyEnabledKeyboardInputSourcesChanged };
    let center = obj!(class!(NSDistributedNotificationCenter), defaultCenter);
    set!(center,postNotificationName:changed,object:NIL,userInfo:NIL,deliverImmediately:YES);
    true
}

// Discovery includes disabled keyboards. Only a selectable source with both
// identifiers matching the installed IME is a useful candidate for Add.
pub fn discovered() -> bool {
    let list = SourceList(unsafe { TISCreateInputSourceList(NIL, true) });
    items(list.0).into_iter().any(|item| {
        ours(item)
            && flag(item, unsafe { kTISPropertyInputSourceIsSelectCapable })
            && flag(item, unsafe { kTISPropertyInputSourceIsEnableCapable })
    })
}

// The source picker can omit a system-wide IME even when TIS lists it.
// Keep the updater's protected bundle as the sole copy. Never overwrite a
// user's own app, directory or link, even if its target no longer exists.
fn user_entry() -> Option<PathBuf> {
    let home = std::env::home_dir()?;
    (home.is_absolute() && home != Path::new("/"))
        .then(|| home.join("Library/Input Methods/Rustype.app"))
}
fn ensure_link(entry: &Path) -> io::Result<()> {
    let dir = entry.parent().ok_or(io::ErrorKind::InvalidInput)?;
    if !dir.exists() {
        fs::create_dir(dir)?;
    }
    if !fs::symlink_metadata(dir)?.is_dir() {
        return Err(io::ErrorKind::NotADirectory.into());
    }
    match symlink(APP, entry) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && links_to_ime(entry) => Ok(()),
        result => result,
    }
}
fn links_to_ime(entry: &Path) -> bool {
    fs::read_link(entry).is_ok_and(|target| target == Path::new(APP))
}
fn remove_link(entry: &Path) -> io::Result<()> {
    if entry
        .parent()
        .is_some_and(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()))
        && links_to_ime(entry)
    {
        fs::remove_file(entry)?;
    }
    Ok(())
}
pub fn remove_user_entry() {
    if let Some(entry) = user_entry()
        && let Err(err) = remove_link(&entry)
    {
        eprintln!("Rustype: could not remove input method link: {err}");
    }
}

pub fn ensure_user_entry() -> Option<PathBuf> {
    // NSBundle caches the first URL it sees. Opening the backing app here
    // can make TIS discard the user's Input Methods URL even with noErr.
    if plist(&format!("{APP}/Contents/Info.plist"), "CFBundleIdentifier").as_deref() != Some(INPUT)
    {
        return None;
    }
    let entry = user_entry()?;
    if let Err(err) = ensure_link(&entry) {
        eprintln!("Rustype: could not create input method link: {err}");
        return None;
    }
    Some(entry)
}

pub fn register() -> bool {
    let Some(entry) = ensure_user_entry() else {
        return false;
    };
    let Some(path) = entry.to_str() else {
        return false;
    };
    // Launch Services expects the actual bundle, while Text Input Sources
    // needs the entry in this user's Input Methods directory.
    let url = obj!(class!(NSURL),fileURLWithPath:ns(path),isDirectory:YES);
    let ls = unsafe { LSRegisterURL(file_url(APP), true) };
    if ls != 0 {
        eprintln!("Rustype: LSRegisterURL returned {ls}");
    }
    let status = unsafe { TISRegisterInputSource(url) };
    if status != 0 {
        eprintln!("Rustype: TISRegisterInputSource returned {status}");
    }
    // A zero status can still leave this client with a stale list. Do not
    // create a preference entry for a keyboard we cannot actually resolve.
    discovered() || fresh_input_check("--input-discovered")
}

pub fn fresh_input_check(arg: &str) -> bool {
    std::process::Command::new("/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings")
        .arg(arg)
        .status()
        .is_ok_and(|s| s.success())
}

#[cfg(test)]
#[allow(dead_code)]
pub fn enable() -> bool {
    if enabled() {
        return true;
    }
    if !register() {
        return false;
    }
    let info = obj!(class!(NSProcessInfo), processInfo);
    let version = send!(
        objc2_foundation::NSOperatingSystemVersion,
        info,
        operatingSystemVersion
    );
    if version.majorVersion >= 15 {
        return add_input_method();
    }
    request_approval();
    enabled()
}

// Make the native request once, even if the item's IsEnabled property
// disagrees with the enabled list. macOS may present a consent dialog or
// open Keyboard Settings. Neither outcome is proof of enablement.
pub fn request_approval() -> bool {
    if enabled() {
        return true;
    }
    if !register() {
        return false;
    }
    let list = sources(Some(INPUT));
    let Some(source) = items(list.0).into_iter().find(|&item| ours(item)) else {
        return false;
    };
    unsafe { TISEnableInputSource(source) == 0 }
}
pub fn select() -> bool {
    let list = sources(None);
    selected()
        || items(list.0)
            .into_iter()
            .any(|item| ours(item) && unsafe { TISSelectInputSource(item) == 0 } && selected())
}

pub fn switch_away() -> bool {
    if !selected() {
        return can_reload();
    }
    let layout = SourceList(unsafe { TISCopyCurrentASCIICapableKeyboardLayoutInputSource() });
    !layout.0.is_null()
        && flag(layout.0, unsafe { kTISPropertyInputSourceIsEnabled })
        && unsafe { TISSelectInputSource(layout.0) == 0 }
        && can_reload()
}

pub fn disable() -> bool {
    if !can_reload() {
        return false;
    }
    let list = sources(None);
    if list.0.is_null() {
        return false;
    }
    for item in items(list.0).into_iter().filter(|&item| ours(item)) {
        if unsafe { TISDisableInputSource(item) } != 0 {
            return false;
        }
    }
    let remaining = sources(None);
    !remaining.0.is_null() && !items(remaining.0).into_iter().any(ours) && can_reload()
}
fn eligible(item: Id) -> Option<(String, String)> {
    unsafe {
        if !flag(item, kTISPropertyInputSourceIsSelectCapable)
            || !flag(item, kTISPropertyInputSourceIsEnableCapable)
        {
            return None;
        }
        let id = text(TISGetInputSourceProperty(item, kTISPropertyInputSourceID));
        let name = text(TISGetInputSourceProperty(item, kTISPropertyLocalizedName));
        let zh = items(TISGetInputSourceProperty(
            item,
            kTISPropertyInputSourceLanguages,
        ))
        .into_iter()
        .any(|o| matches!(text(o).as_str(), "zh-Hans" | "zh-CN"));
        other_pinyin(&id, &name, zh).then_some((id, name))
    }
}
pub fn others() -> BTreeMap<String, String> {
    let list = sources(None);
    items(list.0)
        .into_iter()
        .filter_map(eligible)
        .filter(|(id, _)| id != PINYIN)
        .collect()
}
pub const PINYIN: &str = "com.apple.inputmethod.SCIM.ITABC";
const SCIM: &str = "com.apple.inputmethod.SCIM";
// Distinguish query results from a normal or failed application exit.
const ABSENT: i32 = 20;
const PRESENT: i32 = 21;
const ONLY_MODE: i32 = 22;

fn identifier(item: Id) -> String {
    unsafe { text(TISGetInputSourceProperty(item, kTISPropertyInputSourceID)) }
}
fn apple_chinese(item: Id) -> bool {
    unsafe { text(TISGetInputSourceProperty(item, kTISPropertyBundleID)) == SCIM }
}

// After disabling SCIM, the requesting process can still see its old modes.
// Query the enabled list in an independent client before AND after a change.
pub fn keyboard_state(id: &str) -> Option<i32> {
    let list = sources(None);
    let active = items(list.0);
    if id.is_empty() || active.is_empty() {
        return None;
    }
    if !active.iter().any(|&s| identifier(s) == id) {
        return Some(ABSENT);
    }
    if id == PINYIN
        && active
            .iter()
            .any(|&s| identifier(s) == SCIM && apple_chinese(s))
        && !active.iter().any(|&s| {
            let key = identifier(s);
            key != SCIM
                && key != PINYIN
                && (apple_chinese(s) || key.starts_with("com.apple.inputmethod.SCIM."))
        })
    {
        return Some(ONLY_MODE);
    }
    Some(PRESENT)
}
fn fresh_state(id: &str) -> Option<i32> {
    let code = std::process::Command::new(
        "/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings",
    )
    .args(["--keyboard-state", id])
    .status()
    .ok()?
    .code()?;
    matches!(code, ABSENT | PRESENT | ONLY_MODE).then_some(code)
}
fn set_enabled(item: Id, restore: bool) -> bool {
    unsafe {
        (if restore {
            TISEnableInputSource(item)
        } else {
            TISDisableInputSource(item)
        }) == 0
    }
}
pub fn apple_pinyin_missing() -> bool {
    fresh_state(PINYIN) == Some(ABSENT)
}
pub fn apple_pinyin_present() -> bool {
    matches!(fresh_state(PINYIN), Some(PRESENT | ONLY_MODE))
}
// Uninstall only restores the native input method after administrator
// approval and file removal. At that point the Settings executable is gone,
// so query TIS here instead of launching another copy of Settings.
pub fn restore_after_uninstall() -> bool {
    for id in [SCIM, PINYIN] {
        let list = sources(Some(id));
        let Some(item) = items(list.0)
            .into_iter()
            .find(|&s| identifier(s) == id && apple_chinese(s))
        else {
            return false;
        };
        if !set_enabled(item, true) || !matches!(keyboard_state(id), Some(PRESENT | ONLY_MODE)) {
            return false;
        }
    }
    true
}
pub fn change(id: &str, restore: bool) -> bool {
    if !restore && !selected() {
        return false;
    }
    let list = sources(Some(id));
    let Some(item) = items(list.0)
        .into_iter()
        .find(|&s| eligible(s).is_some_and(|(key, _)| key == id))
    else {
        return false;
    };
    let Some(before) = fresh_state(id) else {
        return false;
    };
    if (before != ABSENT) == restore {
        return true;
    }
    // macOS ignores disabling the last mode. Only touch Apple's SCIM parent
    // when both clients agree no sibling (Wubi, Shuangpin, etc.) is enabled.
    if id == PINYIN && apple_chinese(item) && (restore || before == ONLY_MODE) {
        let parents = sources(Some(SCIM));
        let Some(parent) = items(parents.0)
            .into_iter()
            .find(|&s| identifier(s) == SCIM && apple_chinese(s))
        else {
            return false;
        };
        if !restore {
            if keyboard_state(id) != Some(ONLY_MODE) || !set_enabled(parent, false) {
                return false;
            }
            return fresh_state(id) == Some(ABSENT);
        }
        match fresh_state(SCIM) {
            None => return false,
            Some(ABSENT) if !set_enabled(parent, true) => return false,
            _ => {}
        }
        if matches!(fresh_state(id), Some(PRESENT | ONLY_MODE)) {
            return true;
        }
    }
    set_enabled(item, restore) && fresh_state(id).is_some_and(|state| (state != ABSENT) == restore)
}

#[cfg(test)]
#[allow(dead_code)]
pub fn verify_apple_pinyin() {
    assert_eq!(
        std::env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    const WUBI: &str = "com.apple.inputmethod.SCIM.WBX";
    assert!(selected());
    let source = SourceList(unsafe { TISCopyCurrentKeyboardInputSource() });
    assert!(!source.0.is_null());
    let icon = unsafe { TISGetInputSourceProperty(source.0, kTISPropertyIconImageURL) };
    assert!(!icon.is_null());
    assert_eq!(text(obj!(icon, lastPathComponent)), "RustypeColor.tiff");
    assert_eq!(fresh_state(SCIM), Some(ABSENT));
    assert!(apple_pinyin_missing());
    assert!(change(PINYIN, true), "add Apple Pinyin");
    assert!(apple_pinyin_present());
    assert!(!others().contains_key(PINYIN));
    assert!(!apple_pinyin_missing());
    assert_eq!(fresh_state(PINYIN), Some(ONLY_MODE));
    assert!(change(PINYIN, false), "remove sole Apple Pinyin");
    assert_eq!(fresh_state(PINYIN), Some(ABSENT));
    assert!(change(PINYIN, true), "restore sole Apple Pinyin");
    assert_eq!(fresh_state(PINYIN), Some(ONLY_MODE));
    let modes = sources(Some(WUBI));
    let wubi = items(modes.0)
        .into_iter()
        .find(|&s| identifier(s) == WUBI)
        .unwrap();
    assert!(set_enabled(wubi, true));
    assert_eq!(fresh_state(PINYIN), Some(PRESENT));
    assert!(change(PINYIN, false), "remove Pinyin alongside Wubi");
    assert_eq!(fresh_state(WUBI), Some(PRESENT));
    assert!(change(PINYIN, true));
    assert_eq!(fresh_state(WUBI), Some(PRESENT));
    assert!(set_enabled(wubi, false));
    assert!(change(PINYIN, false));
    assert!(restore_after_uninstall());
    assert_eq!(fresh_state(PINYIN), Some(ONLY_MODE));
    assert!(change(PINYIN, false));
    assert!(selected());
    println!("Apple Pinyin removal, restore alongside Wubi and uninstall restoration passed.");
}
