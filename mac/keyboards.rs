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
    fn CFPreferencesAppSynchronize(domain: Id) -> bool;
    fn CFPreferencesAppValueIsForced(key: Id, domain: Id) -> bool;
    fn CFPreferencesCopyAppValue(key: Id, domain: Id) -> Id;
    fn CFPreferencesSetAppValue(key: Id, value: Id, domain: Id);
    static kTISNotifyEnabledKeyboardInputSourcesChanged: Id;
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

// Recent macOS releases return noErr from TISEnableInputSource while only
// opening System Settings. After the user confirms, update the per-account
// third-party list. Never touch AppleEnabledInputSources or the selected layout.
fn add_input_method() -> bool {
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
    let bundle = obj!(class!(NSBundle),bundleWithURL:file_url(APP));
    if bundle.is_null() || text(obj!(bundle, bundleIdentifier)) != INPUT {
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
    // A directory scan may have already registered the link as a keyboard.
    // Registering it again as an application can invalidate that record.
    if discovered() {
        return true;
    }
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
    items(list.0).into_iter().filter_map(eligible).collect()
}
pub fn change(id: &str, restore: bool) -> bool {
    if !restore && !selected() {
        return false;
    }
    let list = sources(Some(id));
    for item in items(list.0) {
        if !eligible(item).is_some_and(|(key, _)| key == id) {
            continue;
        }
        unsafe {
            if flag(item, kTISPropertyInputSourceIsEnabled) == restore {
                return true;
            }
            return (if restore {
                TISEnableInputSource(item)
            } else {
                TISDisableInputSource(item)
            }) == 0;
        }
    }
    false
}
