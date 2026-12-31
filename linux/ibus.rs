use super::{abi::*, ffi::*, input::*, settings::*};
use crate::{
    engine::{Engine, PAGE, View},
    packs::languages,
};
use std::{
    ffi::{CStr, CString, c_char},
    ptr::null_mut,
};

struct State {
    engine: Obj,
    input: Input,
    prefs: Settings,
    converter: Obj,
    focused: bool,
    preedit: bool,
    table: bool,
    aux: bool,
    selection: usize,
    meaning: usize,
    delay: u32,
    lookup: u32,
    idle: u32,
}

fn text(s: &str) -> Obj {
    let c = CString::new(s).unwrap_or_default();
    unsafe { ibus_text_new_from_string(c.as_ptr()) }
}
fn cancel(id: &mut u32) {
    if *id != 0 {
        unsafe {
            g_source_remove(*id);
        }
        *id = 0;
    }
}

impl State {
    fn stop_timers(&mut self) {
        cancel(&mut self.delay);
        cancel(&mut self.lookup);
        cancel(&mut self.idle);
    }
    fn configure(&mut self) {
        self.prefs.apply(&mut self.input);
        if self.prefs.0[TRAD] != 0 && self.converter.is_null() {
            let handle = unsafe { opencc_open(c"/usr/share/opencc/s2t.json".as_ptr()) };
            if handle as isize != -1 {
                self.converter = handle;
            }
        } else if self.prefs.0[TRAD] == 0 && !self.converter.is_null() {
            unsafe {
                opencc_close(self.converter);
            }
            self.converter = null_mut();
        }
    }
    fn display(&self, value: &str) -> Obj {
        if self.converter.is_null() || value.is_ascii() {
            return text(value);
        }
        // Only convert the displayed string. Keys, ranking and history stay
        // in dictionary form so both scripts use the same personalization.
        let c = CString::new(value).unwrap_or_default();
        unsafe {
            let converted = opencc_convert_utf8(self.converter, c.as_ptr(), value.len());
            if converted.is_null() {
                return text(value);
            }
            let result = ibus_text_new_from_string(converted);
            opencc_convert_utf8_free(converted);
            result
        }
    }
    fn menu(&self) {
        let list = unsafe { ibus_prop_list_new() };
        let zh = self.prefs.chinese();
        let add = |name: &str, label: &str, on: bool| {
            let key = CString::new(name).unwrap();
            unsafe {
                let prop = ibus_property_new(
                    key.as_ptr(),
                    1,
                    self.display(label),
                    c"".as_ptr(),
                    text(""),
                    1,
                    1,
                    on as i32,
                    null_mut(),
                );
                ibus_prop_list_append(list, prop);
            }
        };
        add(
            "English",
            if zh { "英文输入" } else { "English input" },
            self.input.manual,
        );
        for (field, en, cn) in [
            (TRAD, "Traditional Chinese", "繁体中文"),
            (AUTO, "Automatic English", "自动识别英文"),
            (SUGGEST, "English suggestions", "英文候选"),
            (EMOJI, "Emoji", "表情符号"),
            (TRANSLATE, "Translate on pause", "停顿显示释义"),
            (NOTIFY, "Show language on switch", "切换时显示语言"),
        ] {
            add(
                &field.to_string(),
                if zh { cn } else { en },
                self.prefs.0[field] != 0,
            );
        }
        for (index, p) in languages::installed().iter().enumerate() {
            add(
                &(PACK + index).to_string(),
                p.name,
                self.prefs.0[PACK + index] != 0,
            );
        }
        unsafe {
            ibus_engine_register_properties(self.engine, list);
        }
    }
    fn auxiliary(&mut self, s: &str) {
        if !s.is_empty() {
            unsafe {
                ibus_engine_update_auxiliary_text(self.engine, self.display(s), 1);
            }
        } else if self.aux {
            unsafe {
                ibus_engine_hide_auxiliary_text(self.engine);
            }
        }
        self.aux = !s.is_empty();
    }
    fn candidates(&mut self, view: Option<&View>) {
        if let Some(v) = view.filter(|v| !v.items.is_empty()) {
            unsafe {
                let t = ibus_lookup_table_new(PAGE as u32, 0, 1, 0);
                ibus_lookup_table_set_orientation(t, 0);
                for item in &v.items {
                    ibus_lookup_table_append_candidate(t, self.display(item));
                }
                ibus_lookup_table_set_cursor_pos(t, v.selected as u32);
                ibus_engine_update_lookup_table(self.engine, t, 1);
            }
            self.table = true;
        } else if self.table {
            unsafe {
                ibus_engine_hide_lookup_table(self.engine);
            }
            self.table = false;
        }
    }
    fn paint(&mut self, notice: bool) {
        self.stop_timers();
        let v = self.input.view();
        let latin = self.input.latin();
        if v.is_some() || self.preedit {
            let reading = v.as_ref().map_or("", |v| v.reading.as_str());
            unsafe {
                ibus_engine_update_preedit_text_with_mode(
                    self.engine,
                    self.display(reading),
                    reading.chars().count() as u32,
                    v.is_some() as i32,
                    latin as i32,
                );
            }
            self.preedit = v.is_some();
        }
        self.meaning = 0;
        self.selection = v.as_ref().map_or(0, |v| v.selected);
        let ptr = std::ptr::from_mut(self).cast();
        let wait = self.prefs.0[DELAY] as u32;
        let delayed = wait != 0 && v.as_ref().is_some_and(|v| v.english && !v.items.is_empty());
        if delayed {
            self.candidates(None);
            self.delay = unsafe { g_timeout_add(wait, show_candidates, ptr) };
        } else {
            self.candidates(v.as_ref());
        }
        if let Some(view) = v {
            let mut hint = if view.english {
                String::new()
            } else {
                view.hint.trim().to_owned()
            };
            if view.pages > 1 {
                hint.push_str(&format!("   {}/{}", view.page + 1, view.pages));
            }
            self.auxiliary(hint.trim());
            if self.prefs.0[TRANSLATE] != 0 {
                self.lookup =
                    unsafe { g_timeout_add(self.prefs.0[PAUSE].max(1) as u32, translate, ptr) };
            }
            if latin && !self.input.manual && self.prefs.0[IDLE] > 0 {
                self.idle =
                    unsafe { g_timeout_add(self.prefs.0[IDLE] as u32 * 1000, finish_word, ptr) };
            }
        } else if notice && self.prefs.0[NOTIFY] != 0 {
            self.auxiliary(if self.input.manual {
                "English"
            } else {
                "中文"
            });
            self.lookup = unsafe { g_timeout_add(700, hide, ptr) };
        } else {
            self.auxiliary("");
        }
    }
    fn definition(&mut self) -> bool {
        let Some(meanings) = self.input.engine.translations(self.selection) else {
            return false;
        };
        if meanings.is_empty() {
            return false;
        }
        self.meaning %= meanings.len();
        let mut line = meanings[self.meaning].clone();
        if meanings.len() > 1 {
            line.push_str(&format!("   {}/{}", self.meaning + 1, meanings.len()));
        }
        self.auxiliary(&line);
        true
    }
    fn handle(&mut self, event: Event) -> i32 {
        if let Some(commit) = event.commit {
            // IBus accepts a floating IBusText and sends CommitText to the active context.
            unsafe {
                ibus_engine_commit_text(self.engine, self.display(&commit.text));
            }
            self.input.engine.learn(&commit);
        }
        if event.mode_changed {
            self.menu();
        }
        if event.redraw {
            self.paint(event.mode_changed);
        }
        event.handled as i32
    }
    fn clear(&mut self) {
        self.input.reset();
        self.paint(false);
    }
}

// State is boxed from attach to detach. All IBus signals and one-shot GLib
// sources for this object are dispatched on the same thread, without running
// nested main loops. Detach disconnects every callback before freeing State.
unsafe fn state<'a>(p: Obj) -> &'a mut State {
    unsafe { &mut *p.cast::<State>() }
}
extern "C" fn translate(p: Obj) -> i32 {
    let s = unsafe { state(p) };
    s.lookup = 0;
    s.definition();
    0
}
extern "C" fn hide(p: Obj) -> i32 {
    let s = unsafe { state(p) };
    s.lookup = 0;
    s.auxiliary("");
    0
}
extern "C" fn show_candidates(p: Obj) -> i32 {
    let s = unsafe { state(p) };
    s.delay = 0;
    s.candidates(s.input.view().as_ref());
    0
}
extern "C" fn finish_word(p: Obj) -> i32 {
    let s = unsafe { state(p) };
    s.idle = 0;
    let event = s.input.flush_latin();
    s.handle(event);
    0
}
extern "C" fn key(_: Obj, key: u32, _: u32, mods: u32, p: Obj) -> i32 {
    let s = unsafe { state(p) };
    if key == 0xffbf && mods & (RELEASE | 0xfc) == 0 && s.preedit && !s.input.protected {
        if s.lookup == 0 {
            s.meaning += 1;
        }
        cancel(&mut s.lookup);
        return s.definition() as i32;
    }
    let event = s.input.key(key, mods);
    s.handle(event)
}
extern "C" fn candidate(_: Obj, idx: u32, button: u32, _: u32, p: Obj) {
    let s = unsafe { state(p) };
    if button == 1 && s.table {
        let event = s.input.choose(idx as usize);
        s.handle(event);
    }
}
extern "C" fn focus(_: Obj, p: Obj) {
    let s = unsafe { state(p) };
    s.focused = true;
    s.prefs = Settings::read();
    s.configure();
    s.menu();
}
extern "C" fn reset(_: Obj, p: Obj) {
    unsafe { state(p) }.clear();
}
extern "C" fn blur(_: Obj, p: Obj) {
    let s = unsafe { state(p) };
    s.focused = false;
    s.clear();
}
extern "C" fn content(_: Obj, purpose: u32, hints: u32, p: Obj) {
    let s = unsafe { state(p) };
    s.input.content_type(purpose, hints);
    if s.input.protected {
        s.paint(false);
    }
}
extern "C" fn property(_: Obj, name: *const c_char, _: u32, p: Obj) {
    let s = unsafe { state(p) };
    if name.is_null() || s.input.protected {
        return;
    }
    let Ok(k) = unsafe { CStr::from_ptr(name) }.to_str() else {
        return;
    };
    if k == "English" {
        let e = s.input.toggle();
        s.handle(e);
    } else if let Ok(index) = k.parse::<usize>()
        && (matches!(index, TRAD | AUTO | SUGGEST | EMOJI | TRANSLATE | NOTIFY) || index >= PACK)
        && let Some(value) = s.prefs.0.get_mut(index)
    {
        *value ^= 1;
        s.configure();
        if s.prefs.save().is_err() {
            eprintln!("Unable to store Rustype preferences");
        }
        s.menu();
        s.paint(false);
    }
}
extern "C" fn prev(o: Obj, p: Obj) {
    key(o, PREVIOUS, 0, 0, p);
}
extern "C" fn next(o: Obj, p: Obj) {
    key(o, NEXT, 0, 0, p);
}
extern "C" fn up(o: Obj, p: Obj) {
    key(o, LEFT, 0, 0, p);
}
extern "C" fn down(o: Obj, p: Obj) {
    key(o, RIGHT, 0, 0, p);
}

extern "C" fn attach(engine: Obj, flags: u32) -> Obj {
    let mut input = Input::default();
    input.engine = Engine::local();
    if !input.engine.resources.ready() {
        return null_mut();
    }
    input.manual = flags & MANUAL != 0;
    input.protected = flags & PRIVATE != 0;
    let mut s = Box::new(State {
        engine,
        input,
        prefs: Settings::read(),
        converter: null_mut(),
        focused: flags & FOCUSED != 0,
        preedit: false,
        table: false,
        aux: false,
        selection: 0,
        meaning: 0,
        delay: 0,
        lookup: 0,
        idle: 0,
    });
    s.configure();
    if s.focused {
        s.menu();
    }
    let p = Box::into_raw(s).cast();
    connect!(engine, c"process-key-event", key, p);
    connect!(engine, c"focus-in", focus, p);
    connect!(engine, c"enable", focus, p);
    connect!(engine, c"focus-out", blur, p);
    connect!(engine, c"disable", blur, p);
    connect!(engine, c"reset", reset, p);
    connect!(engine, c"set-content-type", content, p);
    connect!(engine, c"candidate-clicked", candidate, p);
    connect!(engine, c"property-activate", property, p);
    connect!(engine, c"page-up", prev, p);
    connect!(engine, c"page-down", next, p);
    connect!(engine, c"cursor-up", up, p);
    connect!(engine, c"cursor-down", down, p);
    p
}
extern "C" fn flags(ptr: Obj) -> u32 {
    let s = unsafe { state(ptr) };
    ((s.input.manual as u32) * MANUAL)
        | ((s.input.protected as u32) * PRIVATE)
        | (((s.input.busy() || s.aux) as u32) * BUSY)
        | ((s.focused as u32) * FOCUSED)
}
extern "C" fn detach(ptr: Obj) {
    let mut s = unsafe { Box::from_raw(ptr.cast::<State>()) };
    s.stop_timers();
    unsafe {
        // G_SIGNAL_MATCH_DATA
        g_signal_handlers_disconnect_matched(s.engine, 1 << 4, 0, 0, null_mut(), null_mut(), ptr);
        if !s.converter.is_null() {
            opencc_close(s.converter);
        }
    }
}
#[unsafe(no_mangle)]
pub static rustype_ibus_v1: Api = Api {
    abi: 1,
    size: size_of::<Api>(),
    cli: super::cli,
    attach,
    flags,
    detach,
};
