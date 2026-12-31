//! A session belongs to one IMK controller. Native code copies the UTF-8
//! strings before its next call. Learning requires a confirmed insertion.
use crate::engine::{Action, Commit, Engine};
use std::ffi::{CString, c_char};

#[derive(Default)]
pub struct Session {
    translation: CString,
    manual: bool,
    engine: Engine,
    strings: Vec<CString>,
    pending: Option<Commit>,
}
#[repr(C)]
#[derive(Default)]
pub struct Page {
    reading: *const c_char,
    hint: *const c_char,
    items: [*const c_char; 5],
    count: u32,
    selected: u32,
    page: u32,
    pages: u32,
    english: u32,
    unnumbered: u32,
}
impl Session {
    fn string(&mut self, s: &str) -> *const c_char {
        let owned = CString::new(s).unwrap_or_default();
        let p = owned.as_ptr();
        self.strings.push(owned);
        p
    }
    fn action(&mut self, k: u32) -> Option<Action> {
        use Action::*;
        // Candidate clicks in an unnumbered English row. Ordinary digits
        // remain literal input in the host editor.
        if (0xe001..=0xe003).contains(&k) {
            return Some(Choose((k - 0xe001) as usize));
        }
        if (0xe010..=0xe012).contains(&k) {
            use crate::engine::Preference::*;
            return self
                .engine
                .editable()
                .then_some(Customize([Pin, Demote, Forget][(k - 0xe010) as usize]));
        }
        let c = char::from_u32(k)?;
        let foreign = self.engine.packs.iter().any(|p| p.accepts(c));
        if let Some(w) = &self.engine.english {
            return match c {
                ' ' => Some(Accept),
                '\t' if w.visible() => Some(Choose(0)),
                '1' | '2' if w.symbol.is_some() => Some(Choose(k as usize - 49)),
                '\u{1b}' if w.visible() => Some(Cancel),
                _ if w.tracking() && (c.is_ascii_alphabetic() || foreign) => Some(Letter(c)),
                ',' | '.' | '!' | '?' | ':' | ';'
                    if w.tracking() && !self.engine.hide_completions =>
                {
                    Some(Punct(c))
                }
                'a'..='z' | 'A'..='Z' => None,
                '0'..='9' | '\'' | '\u{7f}' | '\u{8}' => {
                    self.engine.english = Some(Default::default());
                    None
                }
                _ => {
                    self.engine.reset();
                    None
                }
            };
        }
        if self.manual {
            return ((c.is_ascii_alphabetic() || foreign)
                && (self.engine.translate_words
                    || !self.engine.hide_emoji
                    || !self.engine.hide_completions))
                .then_some(Letter(c));
        }
        Some(match c {
            '\u{e000}' if self.engine.active() => Literal,
            'a'..='z' | 'A'..='Z' => Letter(c),
            ',' => Punct('，'),
            '.' => Punct('。'),
            '?' => Punct('？'),
            '!' => Punct('！'),
            ';' => Punct('；'),
            ':' => Punct('：'),
            '(' => Punct('（'),
            ')' => Punct('）'),
            '[' => Punct('【'),
            ']' => Punct('】'),
            '<' => Punct('《'),
            '>' => Punct('》'),
            '\\' => Punct('、'),
            _ if !self.engine.active() => return None,
            '1'..='5' => Choose(k as usize - 49),
            '\t' => Singles,
            ' ' | '\r' | '\n' | '\u{3}' => Accept,
            '\u{1b}' => Cancel,
            '\u{7f}' | '\u{8}' => Back,
            '\'' => Separator,
            '-' | '\u{f700}' | '\u{f72c}' => Previous,
            '=' | '\u{f701}' | '\u{f72d}' => Next,
            '\u{f702}' => Left,
            '\u{f703}' => Right,
            _ => return None,
        })
    }
}
#[cfg(all(target_os = "macos", feature = "shared-data", not(test)))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_map(path: *const c_char) -> *mut crate::resources::Resources {
    use std::os::unix::ffi::OsStrExt;
    let bytes = unsafe { std::ffi::CStr::from_ptr(path) }.to_bytes();
    let path = std::path::Path::new(std::ffi::OsStr::from_bytes(bytes));
    crate::resources::Resources::pin(path)
        .map(Box::new)
        .map_or(std::ptr::null_mut(), Box::into_raw)
}
#[cfg(all(target_os = "macos", feature = "shared-data", not(test)))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_unmap(map: *mut crate::resources::Resources) {
    drop(unsafe { Box::from_raw(map) })
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_learning(s: &Session) -> bool {
    s.engine.history.is_some()
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_idle(s: &Session) -> bool {
    s.pending.is_none() && !s.engine.active() && s.engine.english.is_none()
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_create() -> *mut Session {
    let s = Session {
        engine: Engine::local(),
        ..Default::default()
    };
    if !s.engine.resources.ready() {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(s))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_free(s: *mut Session) {
    if !s.is_null() {
        drop(unsafe { Box::from_raw(s) })
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_reset(s: &mut Session) {
    s.pending = None;
    s.engine.reset();
    s.strings.clear();
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_packs(s: &mut Session, enabled: extern "C" fn(*const c_char) -> bool) {
    s.engine.packs = crate::packs::Active::read(|key| {
        let name = CString::new(key).unwrap();
        enabled(name.as_ptr())
    });
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_config(
    s: &mut Session,
    english: bool,
    completions: bool,
    emoji: bool,
    manual: bool,
) {
    s.manual = manual;
    s.engine.manual_english = manual;
    s.engine.pinyin_only = !english && !manual;
    s.engine.hide_completions = !completions;
    s.engine.hide_emoji = !emoji;
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_key(
    s: &mut Session,
    k: u32,
    text: &mut *const c_char,
    replace: &mut *const c_char,
) -> bool {
    s.strings.clear();
    *text = std::ptr::null();
    *replace = std::ptr::null();
    let Some(action) = s.action(k) else {
        return false;
    };
    if action == Action::Cancel
        || (action == Action::Choose(0)
            && s.engine
                .english
                .as_ref()
                .is_some_and(|w| w.symbol.is_some()))
    {
        rt_reset(s);
        return true;
    }
    let commit = if s.manual
        && s.engine.english.is_none()
        && let Action::Letter(ch) = action
    {
        Some(Commit::plain(ch.to_string(), true))
    } else {
        s.engine.handle(action)
    };
    if let Some(commit) = commit {
        *text = s.string(&commit.text);
        if let Some(prefix) = commit.replace.as_deref() {
            *replace = s.string(prefix);
        }
        s.pending = Some(commit);
    }
    true
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_finish(s: &mut Session, ok: bool) {
    if let Some(commit) = s.pending.take() {
        if ok {
            s.engine.advance(&commit);
            s.engine.learn(&commit);
        } else {
            s.engine.reset();
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn rt_view(s: &mut Session, page: &mut Page) {
    s.strings.clear();
    *page = Page::default();
    page.english = s.engine.english.is_some() as u32;
    if !s.engine.active() && !s.engine.english.as_ref().is_some_and(|w| w.visible()) {
        return;
    }
    let view = s.engine.view();
    page.reading = s.string(&view.reading);
    page.hint = s.string(&view.hint);
    for (slot, item) in page.items.iter_mut().zip(&view.items) {
        *slot = s.string(item);
        page.count += 1;
    }
    page.selected = view.selected as u32;
    page.page = view.page as u32;
    page.pages = view.pages as u32;
    page.unnumbered = view.english as u32;
}
// Optional symbol. Keep the V1 page layout intact for live upgrades.
#[unsafe(no_mangle)]
pub extern "C" fn rt_translate_words(s: &mut Session, enabled: bool) {
    s.engine.translate_words = enabled;
}
// Optional entry point for hosts with definition paging. Older hosts
// continue to receive only the first definition via rt_translation.
#[unsafe(no_mangle)]
pub extern "C" fn rt_meanings(s: &mut Session, index: u32) -> *const c_char {
    let Some(pages) = s.engine.translations(index as usize) else {
        return std::ptr::null();
    };
    s.translation = CString::new(pages.join("\n")).unwrap_or_default();
    s.translation.as_ptr()
}

#[unsafe(no_mangle)]
pub extern "C" fn rt_translation(s: &mut Session, index: u32) -> *const c_char {
    let Some(text) = s.engine.translation(index as usize) else {
        return std::ptr::null();
    };
    s.translation = CString::new(text).unwrap_or_default();
    s.translation.as_ptr()
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;
    fn send(s: &mut Session, keys: &str) -> String {
        let mut result = String::new();
        for c in keys.chars() {
            let (mut text, mut replace) = (std::ptr::null(), std::ptr::null());
            assert!(rt_key(s, c as u32, &mut text, &mut replace));
            if !text.is_null() {
                if !replace.is_null() {
                    let prefix = unsafe { CStr::from_ptr(replace) }.to_str().unwrap();
                    result = result.strip_suffix(prefix).unwrap().into();
                }
                result.push_str(unsafe { CStr::from_ptr(text) }.to_str().unwrap());
                rt_finish(s, true);
            }
        }
        result
    }
    #[test]
    fn switchable_turkish_pack() {
        let mut s = Session::default();
        s.engine.packs = crate::packs::Active::read(|key| key == "Pack.tr");
        rt_config(&mut s, true, true, true, false);
        assert_eq!(send(&mut s, "nihao"), "");
        assert!(s.engine.translation(0).unwrap().contains("merhaba"));
        assert_eq!(send(&mut s, " "), "你好");
        assert_eq!(send(&mut s, "merhaba "), "merhaba ");
        rt_config(&mut s, true, true, true, true);
        assert_eq!(send(&mut s, "tesekkurler\t"), "teşekkürler");
        assert_eq!(send(&mut s, "numbar\t"), "number");
        assert_eq!(send(&mut s, "icon"), "icon");
        assert!(!s.engine.english.as_ref().unwrap().visible());
        rt_reset(&mut s);
        assert_eq!(send(&mut s, "Dünya"), "Dünya");
        assert!(s.engine.translation(0).unwrap().contains("世界"));
        rt_reset(&mut s);
        s.engine.packs = Default::default();
        rt_config(&mut s, true, true, true, false);
        assert_eq!(send(&mut s, "nihao"), "");
        assert!(!s.engine.translation(0).unwrap().contains("merhaba"));
    }
    #[test]
    fn translation_without_suggestions() {
        let mut s = Session::default();
        let mut page = Page::default();
        rt_config(&mut s, true, false, false, true);
        rt_translate_words(&mut s, true);
        assert_eq!(send(&mut s, "icon"), "icon");
        rt_view(&mut s, &mut page);
        assert_eq!((page.english, page.count), (1, 0));
        let text = rt_translation(&mut s, 0);
        assert!(!text.is_null());
        assert_eq!(
            unsafe { CStr::from_ptr(text) }.to_str().unwrap(),
            "图标   ·   tú biāo"
        );
        let pages = rt_meanings(&mut s, 0);
        assert!(!pages.is_null());
        let meanings = unsafe { CStr::from_ptr(pages) }
            .to_str()
            .unwrap()
            .lines()
            .collect::<Vec<_>>();
        assert_eq!(meanings.len(), 3);
        assert_eq!(meanings[1], "偶像   ·   ǒu xiàng");
        assert_eq!(send(&mut s, " "), " ");
        assert!(rt_meanings(&mut s, 0).is_null());
        assert!(rt_translation(&mut s, 0).is_null());
    }
    #[test]
    fn native_bridge() {
        let mut s = Session::default();
        let mut page = Page::default();
        assert_eq!(send(&mut s, "nih"), "");
        assert!(!rt_idle(&s));
        rt_view(&mut s, &mut page);
        assert_eq!(
            unsafe { CStr::from_ptr(page.items[0]) }.to_str().unwrap(),
            "你好"
        );
        assert_eq!(
            send(&mut s, " hello world USA2meiguo2"),
            "你好hello world 🇺🇸🇺🇸"
        );
        assert_eq!(send(&mut s, "shi\u{1b}nihao "), "你好");
        assert_eq!(
            send(&mut s, "hello,nihao wenti bushi "),
            "hello,你好问题不是"
        );
        assert_eq!(send(&mut s, "sjb shenjinbing nhm "), "神经病神经病你好吗");
        assert!(rt_idle(&s));
        rt_config(&mut s, false, false, false, false);
        assert_eq!(send(&mut s, "hellnih "), "hell你好");
        rt_config(&mut s, false, true, false, true);
        assert_eq!(send(&mut s, "nihao "), "nihao ");
        assert_eq!(send(&mut s, "teh\t"), "the");
        assert_eq!(send(&mut s, "hello,world\t"), "hello, world");
        assert_eq!(send(&mut s, "hello.there\t"), "hello. There");
        assert_eq!(send(&mut s, "recieve\t"), "receive");
        assert_eq!(send(&mut s, "numbe\t"), "number");
        assert_eq!(send(&mut s, "numbar\t"), "number");
        assert_eq!(send(&mut s, "numbar\u{e001}"), "number");
        assert_eq!(send(&mut s, "unmber\t"), "number");
        assert_eq!(send(&mut s, "numbar "), "numbar ");
        assert_eq!(send(&mut s, "dont\t"), "don't");
        assert_eq!(send(&mut s, "teh "), "teh ");
    }
}
