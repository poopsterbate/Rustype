//! Only the foreground Settings process may select or change a keyboard.
use crate::{
    cocoa::*,
    policy::{APP, INPUT, other_pinyin},
};
use std::collections::BTreeMap;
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
    fn TISRegisterInputSource(url: Id) -> i32;
    fn TISEnableInputSource(item: Id) -> i32;
    fn TISDisableInputSource(item: Id) -> i32;
    fn TISSelectInputSource(item: Id) -> i32;
    fn CFRelease(obj: Id);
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
fn current() -> (String, String) {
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
pub fn select() -> bool {
    if selected() {
        return true;
    }
    if items(sources(Some(INPUT)).0).is_empty() {
        let url = file_url(APP);
        let bundle = obj!(class!(NSBundle),bundleWithURL:url);
        if bundle.is_null() || text(obj!(bundle, bundleIdentifier)) != INPUT {
            return false;
        }
        unsafe {
            TISRegisterInputSource(url);
        }
    }
    unsafe {
        let list = sources(Some(INPUT));
        for item in items(list.0) {
            if text(TISGetInputSourceProperty(item, kTISPropertyBundleID)) != INPUT {
                continue;
            }
            if !flag(item, kTISPropertyInputSourceIsEnabled) && TISEnableInputSource(item) != 0 {
                continue;
            }
            if TISSelectInputSource(item) == 0 {
                return selected();
            }
        }
    }
    false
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
