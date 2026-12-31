//! The hidden message window belongs to the editor's TSF thread. An
//! update posts one message, then waits for low-priority idle time.
use crate::{
    abi::*,
    engine::{self, Active, Prepared},
    server::Lifetime,
    watch::{READY, Watch},
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    ptr::{null, null_mut},
    rc::Rc,
};
use windows::{Win32::Foundation::E_FAIL, core::Result};
use windows_sys::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

const SWITCH: usize = 1;
const QUIET_MS: u32 = 160;

pub struct Runtime {
    tid: u32,
    active: RefCell<Option<Rc<Active>>>,
    deferred: RefCell<Option<Active>>,
    window: Cell<HWND>,
    class: OnceCell<Vec<u16>>,
    watch: OnceCell<Watch>,
    typed: Cell<bool>,
    switching: Cell<bool>,
    _live: Lifetime,
}
impl Runtime {
    pub fn start(tid: u32) -> Result<Rc<Self>> {
        let dir = engine::directory().ok_or(E_FAIL)?;
        let runtime = Rc::new(Self {
            tid,
            active: RefCell::default(),
            deferred: RefCell::default(),
            window: Cell::new(null_mut()),
            class: OnceCell::new(),
            watch: OnceCell::new(),
            typed: Cell::new(false),
            switching: Cell::new(false),
            _live: Lifetime::new(),
        });
        // Create the change notification before reading the pointer so a
        // simultaneous installation cannot slip between read and subscribe.
        if let Some(hwnd) = unsafe { runtime.message_window() }
            && let Some(watch) = Watch::new(&dir, hwnd)
        {
            let _ = runtime.watch.set(watch);
        }
        let initial = engine::releases(&dir)
            .ok_or(E_FAIL)?
            .into_iter()
            .find_map(|version| Prepared::load(&dir, version)?.attach(tid, false))
            .ok_or(E_FAIL)?;
        if let Some(watch) = runtime.watch.get() {
            watch.arm(&initial.release);
        }
        initial.send(BIND, null_mut(), runtime.window.get() as usize);
        runtime.active.replace(Some(Rc::new(initial)));
        Ok(runtime)
    }
    unsafe fn message_window(self: &Rc<Self>) -> Option<HWND> {
        let class: Vec<_> = format!("Rustype.Loader.{:p}\0", Rc::as_ptr(self))
            .encode_utf16()
            .collect();
        let wc = WNDCLASSW {
            hInstance: crate::module(),
            lpfnWndProc: Some(window_proc),
            lpszClassName: class.as_ptr(),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return None;
        }
        let _ = self.class.set(class);
        let hwnd = CreateWindowExW(
            0,
            wc.lpszClassName,
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            wc.hInstance,
            null(),
        );
        if hwnd.is_null() {
            return None;
        }
        self.window.set(hwnd);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, Rc::as_ptr(self) as _);
        Some(hwnd)
    }
    pub fn forward(&self, op: u32, ctx: Handle, key: usize) -> i32 {
        // No lock, clock, filesystem access, allocation or update check.
        self.typed.set(true);
        let active = self.active.borrow().clone();
        active.map_or(0, |engine| engine.send(op, ctx, key))
    }
    unsafe fn idle(&self, hwnd: HWND) {
        if self.switching.get() {
            return;
        }
        let Some(watch) = self.watch.get() else {
            return;
        };
        if watch.removed() {
            // TSF can keep a cached service in a different desktop or app.
            // Close on the owning UI thread and pass all further keys through.
            KillTimer(hwnd, SWITCH);
            self.switching.set(true);
            let active = self.active.take();
            let deferred = self.deferred.take();
            drop((active, deferred));
            return;
        }
        if self.typed.replace(false) {
            return;
        }
        {
            let active = self.active.borrow();
            let Some(old) = active.as_ref() else { return };
            if Rc::strong_count(old) != 1 || old.send(IDLE, null_mut(), 0) == 0 {
                return;
            }
        }
        KillTimer(hwnd, SWITCH);
        self.switching.set(true);
        let deferred = self.deferred.take();
        let candidate = match watch.take() {
            Some(prepared) => prepared.attach(self.tid, true),
            None => deferred,
        };
        if let Some(next) = candidate {
            // Window creation can pump nested messages. Check again before
            // relinquishing the previous engine, including any pending edit.
            if self.typed.get() {
                self.deferred.replace(Some(next));
                SetTimer(hwnd, SWITCH, QUIET_MS, None);
            } else if watch.activate_if_current(&next.release) {
                next.send(BIND, null_mut(), hwnd as usize);
                let previous = self.active.replace(Some(Rc::new(next)));
                drop(previous);
            }
        }
        self.switching.set(false);
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            let hwnd = self.window.get();
            if !hwnd.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                KillTimer(hwnd, SWITCH);
                drop(self.watch.take());
                DestroyWindow(hwnd);
            }
            if let Some(class) = self.class.get() {
                UnregisterClassW(class.as_ptr(), crate::module());
            }
        }
    }
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let raw = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Runtime;
    if raw.is_null() || (msg != READY && (msg != WM_TIMER || wp != SWITCH)) {
        return DefWindowProcW(hwnd, msg, wp, lp);
    }
    Rc::increment_strong_count(raw);
    let runtime = Rc::from_raw(raw);
    if msg == READY {
        runtime.typed.set(false);
        SetTimer(hwnd, SWITCH, QUIET_MS, None);
    } else {
        runtime.idle(hwnd);
    }
    0
}
