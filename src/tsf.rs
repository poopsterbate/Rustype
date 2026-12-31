//! Apartment-threaded Windows Text Services Framework adapter. Pre-edit
//! stays in the candidate window until a selection or a switch to literal input.
//! English corrections verify the typed prefix before replacing it.
#![allow(non_snake_case, unsafe_op_in_unsafe_fn)]
use crate::{
    abi::*,
    engine::{Action, Commit, Engine},
    english::Word,
    popup::{self, Popup},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    mem::ManuallyDrop,
    ptr::null_mut,
    rc::{Rc, Weak},
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::{E_FAIL, RECT},
        System::Com::CoTaskMemFree,
        UI::TextServices::*,
    },
    core::*,
};
use windows_sys::Win32::{
    Foundation::RECT as Anchor,
    UI::{Controls::EM_GETPASSWORDCHAR, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

fn pressed(key: u16) -> bool {
    unsafe { GetKeyState(i32::from(key)) < 0 }
}

fn key_action(vk: u16, active: bool, shift: bool, caps: bool) -> Option<Action> {
    use Action::*;
    Some(match vk {
        0x41..=0x5a => Letter(if shift ^ caps {
            vk as u8 as char
        } else {
            (vk as u8).to_ascii_lowercase() as char
        }),
        0x31 if shift => Punct('！'),
        0x39 if shift => Punct('（'),
        0x30 if shift => Punct('）'),
        VK_OEM_COMMA => Punct(if shift { '《' } else { '，' }),
        VK_OEM_PERIOD => Punct(if shift { '》' } else { '。' }),
        VK_OEM_1 => Punct(if shift { '：' } else { '；' }),
        VK_OEM_2 if shift => Punct('？'),
        VK_OEM_4 => Punct('【'),
        VK_OEM_6 => Punct('】'),
        VK_OEM_5 => Punct('、'),
        _ if !active => return None,
        VK_OEM_7 if !shift => Separator,
        VK_ESCAPE => Cancel,
        VK_RETURN | VK_SPACE => Accept,
        VK_BACK => Back,
        VK_TAB => Singles,
        VK_LEFT => Left,
        VK_RIGHT => Right,
        VK_PRIOR | VK_UP | VK_OEM_MINUS => Previous,
        VK_NEXT | VK_DOWN | VK_OEM_PLUS => Next,
        0x31..=0x35 if !shift => Choose((vk - 0x31) as usize),
        _ => return None,
    })
}

unsafe fn disabled(ctx: &ITfContext) -> bool {
    if let Ok(status) = ctx.GetStatus()
        && status.dwDynamicFlags & TF_SD_READONLY != 0
    {
        return true;
    }
    if let Ok(mgr) = ctx.cast::<ITfCompartmentMgr>() {
        for id in [
            GUID_COMPARTMENT_KEYBOARD_DISABLED,
            GUID_COMPARTMENT_EMPTYCONTEXT,
        ] {
            if let Ok(v) = mgr.GetCompartment(&id).and_then(|c| c.GetValue())
                && i32::try_from(&v).unwrap_or(0) != 0
            {
                return true;
            }
        }
    }
    let wnd = GetFocus();
    if !wnd.is_null() {
        let mut buf = [0u16; 64];
        let n = GetClassNameW(wnd, buf.as_mut_ptr(), 64);
        let edit = buf[..n as usize]
            .windows(4)
            .any(|s| s.iter().zip(b"edit").all(|(&c, &b)| c | 32 == b as u16));
        if edit
            && (GetWindowLongW(wnd, GWL_STYLE) & ES_PASSWORD != 0
                || SendMessageW(wnd, EM_GETPASSWORDCHAR, 0, 0) != 0)
        {
            return true;
        }
    }
    false
}

unsafe fn protected(ctx: &ITfContext, ec: u32, range: &ITfRange) -> Result<bool> {
    let value = ctx
        .GetAppProperty(&GUID_PROP_INPUTSCOPE)?
        .GetValue(ec, range)?;
    let scopes = IUnknown::try_from(&value)?.cast::<ITfInputScope>()?;
    let (mut ptr, mut n) = (null_mut(), 0);
    scopes.GetInputScopes(&mut ptr, &mut n)?;
    if ptr.is_null() {
        return Ok(false);
    }
    let private = std::slice::from_raw_parts(ptr, n as usize)
        .iter()
        .copied()
        .any(private_scope);
    CoTaskMemFree(Some(ptr.cast()));
    Ok(private)
}

fn private_scope(scope: InputScope) -> bool {
    matches!(
        scope,
        IS_PASSWORD
            | IS_PRIVATE
            | IS_LOGINNAME
            | IS_EMAIL_USERNAME
            | IS_EMAIL_SMTPEMAILADDRESS
            | IS_EMAILNAME_OR_ADDRESS
            | IS_NUMERIC_PIN
            | IS_NUMERIC_PASSWORD
            | IS_ALPHANUMERIC_PIN
            | IS_ALPHANUMERIC_PIN_SET
    )
}

#[derive(Default)]
struct Inspection {
    allowed: Cell<bool>,
    need_caret: bool,
    caret: Cell<Option<Anchor>>,
}

#[implement(ITfEditSession)]
struct Inspect {
    ctx: ITfContext,
    out: Rc<Inspection>,
    _lease: Rc<()>,
}
impl ITfEditSession_Impl for Inspect_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        unsafe {
            let mut sel = [TF_SELECTION::default()];
            self.ctx
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut 0)?;
            let range = ManuallyDrop::take(&mut sel[0].range).ok_or(E_FAIL)?;
            if protected(&self.ctx, ec, &range).unwrap_or(false) {
                return Ok(());
            }
            self.out.allowed.set(true);
            if !self.out.need_caret {
                return Ok(());
            }
            let mut r = RECT::default();
            self.ctx
                .GetActiveView()?
                .GetTextExt(ec, &range, &mut r, &mut BOOL(0))?;
            if r.bottom > r.top {
                self.out.caret.set(Some(Anchor {
                    left: r.left,
                    right: r.right,
                    top: r.top,
                    bottom: r.bottom,
                }))
            }
            Ok(())
        }
    }
}

#[implement(ITfEditSession)]
struct Write {
    ctx: ITfContext,
    commit: Rc<Commit>,
    session: Weak<Session>,
    generation: u64,
    _lease: Rc<()>,
}
impl ITfEditSession_Impl for Write_Impl {
    fn DoEditSession(&self, ec: u32) -> Result<()> {
        let Some(session) = self.session.upgrade() else {
            return Err(E_FAIL.into());
        };
        if session.generation.get() != self.generation {
            return Err(E_FAIL.into());
        }
        let result = unsafe { self.insert(ec) };
        if session.generation.get() == self.generation {
            session.pending.set(session.pending.get().saturating_sub(1));
            if result.is_ok() {
                session.engine().borrow_mut().learn(&self.commit);
            }
        }
        result
    }
}
impl Write {
    unsafe fn insert(&self, ec: u32) -> Result<()> {
        let text: Vec<u16> = self.commit.text.encode_utf16().collect();
        let range = if let Some(prefix) = &self.commit.replace {
            // English letters are already in the document. Do not replace a
            // selection or unrelated text if the user moved the caret.
            let mut sel = [TF_SELECTION::default()];
            self.ctx
                .GetSelection(ec, TF_DEFAULT_SELECTION, &mut sel, &mut 0)?;
            let range = ManuallyDrop::take(&mut sel[0].range).ok_or(E_FAIL)?;
            if !range.IsEmpty(ec)?.as_bool()
                || disabled(&self.ctx)
                || protected(&self.ctx, ec, &range).unwrap_or(false)
            {
                return Err(E_FAIL.into());
            }
            let mut shifted = 0;
            let count = prefix.encode_utf16().count() as i32;
            range.ShiftStart(ec, -count, &mut shifted, std::ptr::null())?;
            if shifted != -count {
                return Err(E_FAIL.into());
            }
            let mut buf = vec![0u16; count as usize];
            let mut got = 0;
            range.GetText(ec, 0, &mut buf, &mut got)?;
            if got as usize != buf.len() || !prefix.encode_utf16().eq(buf) {
                return Err(E_FAIL.into());
            }
            range.SetText(ec, 0, &text)?;
            range
        } else {
            let writer = self.ctx.cast::<ITfInsertAtSelection>()?;
            writer.InsertTextAtSelection(ec, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?
        };
        // Text is already committed even if the host positions the caret itself.
        if range.Collapse(ec, TF_ANCHOR_END).is_ok() {
            let mut sel = TF_SELECTION {
                range: ManuallyDrop::new(Some(range)),
                style: TF_SELECTIONSTYLE {
                    ase: TF_AE_NONE,
                    fInterimChar: BOOL(0),
                },
            };
            let _ = self.ctx.SetSelection(ec, std::slice::from_ref(&sel));
            ManuallyDrop::drop(&mut sel.range);
        }
        Ok(())
    }
}

struct TestedKey {
    context: ITfContext,
    action: Action,
    caret: Option<Anchor>,
}

fn standard_key(key: u16) -> u16 {
    match key {
        VK_LSHIFT | VK_RSHIFT => VK_SHIFT,
        VK_LCONTROL | VK_RCONTROL => VK_CONTROL,
        VK_LMENU | VK_RMENU => VK_MENU,
        _ => key,
    }
}
fn modified(key: u16) -> bool {
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
        .into_iter()
        .any(|k| k != key && pressed(k))
}
fn modifier(key: u16) -> bool {
    matches!(key, VK_SHIFT | VK_CONTROL | VK_MENU | VK_LWIN | VK_RWIN)
}

#[derive(Default)]
struct Session {
    last_english: Cell<bool>,
    manual_english: Cell<bool>,
    switch_held: Cell<Option<u16>>,
    switch_alone: Cell<bool>,
    lease: Rc<()>,
    tid: Cell<u32>,
    state: OnceCell<RefCell<Engine>>,
    popup: OnceCell<Popup>,
    english_deadline: Cell<Option<Instant>>,
    timeout: Cell<Duration>,
    current: RefCell<Option<ITfContext>>,
    anchor: Cell<Option<Anchor>>,
    tested: RefCell<Option<TestedKey>>,
    pending: Cell<usize>,
    generation: Cell<u64>,
    eaten: RefCell<std::collections::HashSet<usize>>,
}
impl Session {
    fn notify_mode(&self) {
        let Some(popup) = self.popup.get() else {
            return;
        };
        let english = self.manual_english.get()
            || self
                .state
                .get()
                .is_some_and(|e| e.borrow().english.is_some());
        if self.last_english.replace(english) != english {
            popup.set_language(english);
        }
    }
    fn popup(self: &Rc<Self>) -> &Popup {
        self.popup.get_or_init(|| {
            let lease = self.lease.clone();
            let weak = Rc::downgrade(self);
            let timer = weak.clone();
            let suggestions = weak.clone();
            let hover = weak.clone();
            Popup::new(
                move |index| {
                    let s = hover.upgrade()?;
                    let ctx = s.current.borrow().clone()?;
                    if unsafe { disabled(&ctx) } {
                        return None;
                    }
                    s.engine().try_borrow().ok()?.translations(index)
                },
                move |action| {
                    let _keep_loaded = &lease;
                    if let Some(s) = weak.upgrade() {
                        if s.expire_english() {
                            return;
                        }
                        let ctx = s.current.borrow().clone();
                        if let Some(c) = ctx
                            && !unsafe { disabled(&c) }
                        {
                            s.handle(&c, action);
                            s.notify_mode();
                        }
                    }
                },
                move || {
                    if let Some(s) = timer.upgrade()
                        && !s.expire_english()
                        && let Some(deadline) = s.english_deadline.get()
                    {
                        // Active typing only moves a timestamp. Rearm the window
                        // timer here instead of making a system call for each key.
                        let left = deadline.saturating_duration_since(Instant::now());
                        s.popup().timer(1 + left.as_millis() as u32);
                    }
                },
                move || {
                    let Some(s) = suggestions.upgrade() else {
                        return;
                    };
                    if s.expire_english() {
                        return;
                    }
                    let ctx = s.current.borrow().clone();
                    if ctx.as_ref().is_none_or(|c| unsafe { disabled(c) }) {
                        return;
                    }
                    let Some(anchor) = s.anchor.get() else { return };
                    let Ok(engine) = s.engine().try_borrow() else {
                        return;
                    };
                    if engine.delay_suggestions() {
                        let view = engine.view();
                        drop(engine);
                        s.popup().reveal(view, anchor);
                    } else if s.popup().preferences().pause_ms() > 0
                        && engine.quiet_word().is_some()
                        && let Some(info) = engine.translations(0)
                    {
                        drop(engine);
                        s.popup().definition(info, anchor);
                    }
                },
            )
        })
    }
    fn engine(&self) -> &RefCell<Engine> {
        self.state.get_or_init(|| RefCell::new(Engine::local()))
    }
    fn reset(&self) {
        self.switch_held.set(None);
        self.switch_alone.set(false);
        self.generation.set(self.generation.get().wrapping_add(1));
        self.pending.set(0);
        self.eaten.borrow_mut().clear();
        self.clear_word();
        let old = self.current.take();
        drop(old);
    }
    fn clear_word(&self) {
        self.stop_timer();
        self.anchor.set(None);
        self.tested.take();
        if let Some(e) = self.state.get() {
            e.borrow_mut().reset();
        }
        if let Some(p) = self.popup.get() {
            p.hide()
        }
    }
    fn stop_timer(&self) {
        if self.english_deadline.take().is_some()
            && let Some(p) = self.popup.get()
        {
            p.timer(0);
        }
    }
    fn expire_english(&self) -> bool {
        if self
            .english_deadline
            .get()
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            // English is already committed. Never invalidate a queued TSF edit.
            self.clear_word();
            self.notify_mode();
            return true;
        }
        false
    }
    fn action(&self, ctx: &ITfContext, key: u16) -> Option<Action> {
        let manual = self.manual_english.get();
        // Some text stores delay window messages while busy.
        self.expire_english();
        if self.current.borrow().as_ref().is_some_and(|cur| cur != ctx) {
            self.reset();
        }
        let english = self.state.get().and_then(|e| {
            e.borrow()
                .english
                .as_ref()
                .map(|w| (w.tracking(), w.visible(), w.symbol.is_some()))
        });
        if pressed(VK_CONTROL)
            && pressed(VK_SHIFT)
            && !pressed(VK_MENU)
            && !pressed(VK_LWIN)
            && !pressed(VK_RWIN)
            && self.state.get().is_some_and(|e| e.borrow().editable())
            && !unsafe { disabled(ctx) }
        {
            use crate::engine::Preference::*;
            return Some(Action::Customize(match key {
                0x50 => Pin,
                0x44 => Demote,
                0x46 => Forget,
                _ => return None,
            }));
        }
        if pressed(VK_CONTROL) || pressed(VK_MENU) || pressed(VK_LWIN) || pressed(VK_RWIN) {
            if english.is_some() {
                self.clear_word();
            }
            return None;
        }
        let active = self.state.get().is_some_and(|e| e.borrow().active());
        let shift = pressed(VK_SHIFT);
        let normal = || {
            key_action(key, active, shift, unsafe {
                GetKeyState(i32::from(VK_CAPITAL)) & 1 != 0
            })
        };
        let action = if let Some((tracking, visible, numbered)) = english {
            if self.english_deadline.get().is_some()
                && matches!(key,
                0x41..=0x5a | 0x30..=0x39 | VK_NUMPAD0..=VK_NUMPAD9 | VK_OEM_7 | VK_BACK | VK_TAB | VK_SPACE)
            {
                self.english_deadline
                    .set(Some(Instant::now() + self.timeout.get()));
            }
            match key {
                // TestKeyDown can run repeatedly. Do not end the word until
                // the actual Space edit has been accepted by the text store.
                VK_SPACE => Action::Accept,
                0x31..=0x32 if numbered && !shift => Action::Choose((key - 0x31) as usize),
                VK_TAB if visible && !shift => Action::Choose(0),
                VK_ESCAPE if visible => Action::Cancel,
                VK_OEM_COMMA | VK_OEM_PERIOD | VK_OEM_1 | VK_OEM_2 | 0x31
                    if tracking
                        && self
                            .popup
                            .get()
                            .is_some_and(|p| p.preferences().completions)
                        && matches!(
                            (key, shift),
                            (VK_OEM_COMMA | VK_OEM_PERIOD, false)
                                | (VK_OEM_1, _)
                                | (VK_OEM_2 | 0x31, true)
                        ) =>
                {
                    Action::Punct(match (key, shift) {
                        (VK_OEM_COMMA, _) => ',',
                        (VK_OEM_PERIOD, _) => '.',
                        (VK_OEM_1, false) => ';',
                        (VK_OEM_1, true) => ':',
                        (VK_OEM_2, _) => '?',
                        _ => '!',
                    })
                }
                0x41..=0x5a if tracking || self.pending.get() > 0 => normal()?,
                0x41..=0x5a | VK_SHIFT | VK_LSHIFT | VK_RSHIFT | VK_CAPITAL | VK_PROCESSKEY => {
                    return None;
                }
                0x30..=0x39 | VK_NUMPAD0..=VK_NUMPAD9 | VK_OEM_7 | VK_BACK => {
                    // Leave ordinary numeric suffixes and editing to Windows.
                    self.dismiss_english();
                    return None;
                }
                _ => {
                    self.clear_word();
                    return None;
                }
            }
        } else if manual {
            if !(0x41..=0x5a).contains(&key)
                || !self.popup.get().is_some_and(|p| {
                    p.preferences().completions
                        || p.preferences().emoji
                        || p.preferences().pause_ms() > 0
                })
            {
                return None;
            }
            normal()?
        } else {
            normal()?
        };
        if unsafe { disabled(ctx) } {
            self.reset();
            return None;
        }
        Some(action)
    }
    // A modifier down must still reach the editor. Only a clean tap on its
    // own is a language switch. Do not toggle in speculative TestKey calls.
    fn switch_event(self: &Rc<Self>, ctx: &ITfContext, op: u32, code: u16) -> Option<bool> {
        let key = standard_key(code);
        let up = matches!(op, TEST_UP | UP);
        if let Some(held) = self.switch_held.get() {
            if held != key {
                if key != VK_PROCESSKEY {
                    self.switch_alone.set(false);
                }
                return None;
            }
            if !up {
                return Some(!modifier(key));
            }
            if !self.switch_alone.get() && modifier(key) {
                self.switch_held.set(None);
                return Some(false);
            }
            if op == TEST_UP {
                return Some(true);
            }
            self.switch_held.set(None);
            if self.switch_alone.replace(false) && !modified(key) && !unsafe { disabled(ctx) } {
                return Some(self.toggle_language(ctx));
            }
            return Some(true);
        }
        if up
            || key == VK_PROCESSKEY
            || key != self.popup().preferences().switch_key
            || modified(key)
        {
            return None;
        }
        if !modifier(key) {
            if unsafe { disabled(ctx) } || self.inspect(ctx, Action::Literal).is_none() {
                return None;
            }
            if op == TEST_DOWN {
                return Some(true);
            }
        }
        self.switch_held.set(Some(key));
        self.switch_alone.set(true);
        Some(!modifier(key))
    }
    fn toggle_language(self: &Rc<Self>, ctx: &ITfContext) -> bool {
        self.expire_english();
        if unsafe { disabled(ctx) } {
            return false;
        }
        let Some(test) = self.inspect(ctx, Action::Literal) else {
            return false;
        };
        let anchor = test
            .caret
            .or(self.anchor.get())
            .unwrap_or_else(popup::caret);
        let to_english = !self.manual_english.get() && self.engine().borrow().english.is_none();
        if self.engine().borrow().active() {
            if self
                .current
                .borrow()
                .as_ref()
                .is_some_and(|current| current != ctx)
            {
                return false;
            }
            self.tested.replace(Some(test));
            if !self.handle(ctx, Action::Literal) {
                return false;
            }
        }
        self.clear_word();
        self.manual_english.set(to_english);
        self.popup().language(to_english, anchor);
        self.notify_mode();
        true
    }
    fn dismiss_english(&self) {
        self.engine().borrow_mut().english = Some(Word::default());
        self.anchor.set(None);
        if let Some(p) = self.popup.get() {
            p.hide()
        }
    }
    fn inspect(&self, ctx: &ITfContext, action: Action) -> Option<TestedKey> {
        let out = Rc::new(Inspection {
            need_caret: self.anchor.get().is_none(),
            ..Inspection::default()
        });
        let inspect: ITfEditSession = Inspect {
            ctx: ctx.clone(),
            out: out.clone(),
            _lease: self.lease.clone(),
        }
        .into();
        unsafe {
            let _ = ctx.RequestEditSession(self.tid.get(), &inspect, TF_ES_READ | TF_ES_SYNC);
        }
        if !out.allowed.get() {
            self.reset();
            return None;
        }
        Some(TestedKey {
            context: ctx.clone(),
            action,
            caret: out.caret.get(),
        })
    }
    fn handle(self: &Rc<Self>, ctx: &ITfContext, action: Action) -> bool {
        if self.current.borrow().as_ref().is_some_and(|cur| cur != ctx) {
            self.reset()
        }
        if action == Action::Cancel {
            if self.engine().borrow().english.is_some() {
                self.dismiss_english();
            } else {
                self.clear_word();
            }
            return true;
        }
        let checked = self
            .tested
            .take()
            .filter(|t| t.action == action && t.context == *ctx)
            .or_else(|| self.inspect(ctx, action));
        let Some(checked) = checked else { return false };
        self.current.replace(Some(ctx.clone()));
        if action == Action::Choose(0)
            && self
                .engine()
                .borrow()
                .english
                .as_ref()
                .is_some_and(|w| w.symbol.is_some())
        {
            // The literal first option is already present in the editor.
            self.clear_word();
            return true;
        }
        let prefs = self.popup().preferences();
        let commit = {
            let mut engine = self.engine().borrow_mut();
            if !engine.active() && engine.english.is_none() {
                engine.pinyin_only = !self.manual_english.get() && !prefs.auto_english;
                engine.manual_english = self.manual_english.get();
                engine.traditional = prefs.traditional;
                engine.packs = prefs.packs;
                engine.hide_completions = !prefs.completions;
                engine.hide_emoji = !prefs.emoji;
                engine.translate_words = prefs.pause_ms() > 0;
                self.timeout.set(if self.manual_english.get() {
                    Duration::ZERO
                } else {
                    Duration::from_secs(prefs.seconds.into())
                });
            }
            if self.manual_english.get()
                && engine.english.is_none()
                && let Action::Letter(ch) = action
            {
                Some(Commit::plain(ch.to_string(), true))
            } else {
                engine.handle(action)
            }
        };
        if let Some(commit) = commit {
            let commit = Rc::new(commit);
            let generation = self.generation.get();
            let task: ITfEditSession = Write {
                ctx: ctx.clone(),
                commit: commit.clone(),
                session: Rc::downgrade(self),
                generation,
                _lease: self.lease.clone(),
            }
            .into();
            // Let TSF grant a synchronous lock when possible. If it deferred
            // the prior edit, queue later edits behind it in the same context.
            let pending = self.pending.get();
            let schedule = if pending == 0 {
                TF_ES_ASYNCDONTCARE
            } else {
                TF_ES_ASYNC
            };
            self.pending.set(pending + 1);
            let status = unsafe {
                ctx.RequestEditSession(self.tid.get(), &task, TF_ES_READWRITE | schedule)
            };
            if self.generation.get() != generation {
                return status.is_ok_and(|hr| hr.is_ok());
            }
            if !status.is_ok_and(|hr| hr.is_ok()) {
                self.pending.set(pending);
                self.clear_word();
                return false;
            }
            self.engine().borrow_mut().advance(&commit);
            if self.engine().borrow().english.is_none() {
                self.stop_timer();
            } else if !self.timeout.get().is_zero() && self.english_deadline.get().is_none() {
                self.english_deadline
                    .set(Some(Instant::now() + self.timeout.get()));
                self.popup().timer(self.timeout.get().as_millis() as u32);
            }
        }
        let (delay, definition) = {
            let engine = self.engine().borrow();
            if engine.delay_suggestions() {
                (prefs.suggestion_delay_ms, false)
            } else if prefs.pause_ms() > 0 && engine.quiet_word().is_some() {
                (prefs.pause_ms(), true)
            } else {
                (0, false)
            }
        };
        if delay != 0 {
            if self.anchor.get().is_none() {
                self.anchor
                    .set(Some(checked.caret.unwrap_or_else(popup::caret)));
            }
            self.popup().defer_suggestion(delay, definition);
            return true;
        }
        let view = {
            let engine = self.engine().borrow();
            (engine.active() || engine.english.as_ref().is_some_and(Word::visible))
                .then(|| engine.view())
        };
        if let Some(view) = view {
            let popup = self.popup();
            let anchor = self
                .anchor
                .get()
                .unwrap_or_else(|| checked.caret.unwrap_or_else(popup::caret));
            self.anchor.set(Some(anchor));
            popup.show(view, anchor);
        } else {
            self.anchor.set(None);
            if let Some(p) = self.popup.get() {
                p.finish_word()
            }
        }
        true
    }
}

// Only the boxed Engine crosses threads. All COM objects, Rc values and
// candidate windows are created and destroyed on the TSF apartment.
unsafe extern "system" fn prepare() -> Handle {
    fn require_send<T: Send>() {}
    require_send::<Engine>();
    let _ = crate::dictionary::possible("nihao", 0);
    let engine = Engine::local();
    if !engine.resources.ready() {
        return null_mut();
    }
    Box::into_raw(Box::new(engine)).cast()
}
unsafe extern "system" fn discard(raw: Handle) {
    drop(Box::from_raw(raw.cast::<Engine>()));
}
unsafe extern "system" fn attach(prepared: Handle, tid: u32, updating: i32) -> Handle {
    let session = Rc::new(Session::default());
    session.tid.set(tid);
    let engine = *Box::from_raw(prepared.cast::<Engine>());
    let _ = session.state.set(RefCell::new(engine));
    if updating != 0 {
        session.popup();
    }
    Box::into_raw(Box::new(session)).cast()
}
unsafe extern "system" fn event(raw: Handle, op: u32, ctx: Handle, key: usize) -> i32 {
    let session = &*raw.cast::<Rc<Session>>();
    if op == BIND {
        // TSF may retain the COM item past deactivation. Keep this engine
        // mapped until the last callback is gone, without retaining a session.
        let lease = session.lease.clone();
        let weak = Rc::downgrade(session);
        session.popup().bind(move || {
            let _guard = &lease;
            if let Some(s) = weak.upgrade()
                && let Ok(thread) = crate::mode_button::thread()
                && let Ok(ctx) = unsafe { thread.GetFocus().and_then(|doc| doc.GetTop()) }
            {
                s.toggle_language(&ctx);
            }
        });
        return 1;
    }
    let c = ITfContext::from_raw_borrowed(&ctx);
    if key < 256
        && matches!(op, TEST_DOWN | DOWN | TEST_UP | UP)
        && let Some(context) = c
        && let Some(eat) = session.switch_event(context, op, key as u16)
    {
        return eat.into();
    }
    let handled = match op {
        TEST_DOWN => {
            session.tested.take();
            let test = c.and_then(|ctx| {
                let action = session.action(ctx, key as u16)?;
                session.inspect(ctx, action)
            });
            let eat = test.is_some();
            session.tested.replace(test);
            eat
        }
        DOWN => {
            let used = c.is_some_and(|ctx| {
                session
                    .action(ctx, key as u16)
                    .is_some_and(|a| session.handle(ctx, a))
            });
            if key < 256 {
                if used {
                    session.eaten.borrow_mut().insert(key);
                } else {
                    session.eaten.borrow_mut().remove(&key);
                }
            }
            used
        }
        TEST_UP => key < 256 && session.eaten.borrow().contains(&key),
        UP => key < 256 && session.eaten.borrow_mut().remove(&key),
        RESET => {
            session.reset();
            false
        }
        IDLE => {
            session.expire_english();
            let e = session.engine().borrow();
            !e.active()
                && session.switch_held.get().is_none()
                && e.english.is_none()
                && session.pending.get() == 0
                && session.tested.borrow().is_none()
                && session.eaten.borrow().is_empty()
                && Rc::strong_count(session) == 1
        }
        _ => false,
    };
    if op != IDLE {
        session.notify_mode();
    }
    handled.into()
}
unsafe extern "system" fn close(raw: Handle) -> i32 {
    let session = Box::from_raw(raw.cast::<Rc<Session>>());
    let lease = session.lease.clone();
    session.reset();
    drop(session);
    // A deferred edit or reentrant popup can outlive deactivation. In that
    // case, retain the DLL reference instead of unloading executable code.
    (Rc::strong_count(&lease) == 1).into()
}
static API: Api = Api {
    version: ABI_V1,
    size: std::mem::size_of::<Api>() as u32,
    prepare,
    discard,
    attach,
    event,
    close,
};

#[unsafe(no_mangle)]
extern "system" fn RustypeEngineV1() -> *const Api {
    &API
}

#[test]
fn casing_shortcuts_and_private_fields() {
    assert_eq!(
        key_action(0x41, false, true, false),
        Some(Action::Letter('A'))
    );
    assert_eq!(
        key_action(0x41, false, true, true),
        Some(Action::Letter('a'))
    );
    assert_eq!(key_action(VK_SHIFT, true, false, false), None);
    assert_eq!(
        key_action(VK_RETURN, true, false, false),
        Some(Action::Accept)
    );
    assert_eq!(key_action(VK_SPACE, false, false, false), None);
    assert_eq!(
        key_action(VK_OEM_PERIOD, false, false, false),
        Some(Action::Punct('。'))
    );
    assert_eq!(
        key_action(0x32, true, false, false),
        Some(Action::Choose(1))
    );
    for scope in [
        IS_PASSWORD,
        IS_PRIVATE,
        IS_LOGINNAME,
        IS_NUMERIC_PIN,
        IS_ALPHANUMERIC_PIN_SET,
        IS_NUMERIC_PASSWORD,
    ] {
        assert!(private_scope(scope))
    }
    for scope in [IS_CHAT, IS_DEFAULT, IS_TEXT] {
        assert!(!private_scope(scope))
    }
}
