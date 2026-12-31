//! A dormant Windows wait, no polling thread and no file operations in
//! key handlers. Only the version marker's directory is monitored.
use crate::engine::{self, Prepared};
use std::{
    ffi::c_void,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::Mutex,
};
use windows_sys::Win32::{
    Foundation::{HANDLE, HWND, INVALID_HANDLE_VALUE},
    Storage::FileSystem::*,
    System::Threading::*,
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const READY: u32 = WM_APP + 41;
#[derive(Default)]
struct Slot {
    stopping: bool,
    current: String,
    wanted: String,
    ready: Option<Prepared>,
}
struct Shared {
    dir: PathBuf,
    signal: usize,
    destination: usize,
    slot: Mutex<Slot>,
}

impl Shared {
    fn refresh(&self) {
        let version = engine::releases(&self.dir)
            .and_then(|v| v.into_iter().next())
            .unwrap_or_default();
        // Updates replace current.txt by atomic rename. Only a confirmed
        // deletion means uninstall. Ignore unreadable or malformed updates.
        let removed =
            version.is_empty() && matches!(self.dir.join("current.txt").try_exists(), Ok(false));
        let discarded = {
            let mut slot = self.slot.lock().unwrap();
            slot.wanted.clone_from(&version);
            if slot.stopping || slot.ready.as_ref().is_some_and(|r| r.release == version) {
                return;
            }
            let old = slot.ready.take();
            if removed {
                slot.stopping = true;
                drop(slot);
                unsafe {
                    PostMessageW(self.destination as HWND, READY, 0, 0);
                }
                return;
            }
            if version.is_empty() || slot.current == version {
                drop(slot);
                return;
            }
            old
        };
        drop(discarded);
        // Never hold the handoff lock while mapping a DLL, accessing the
        // dictionary or opening the local personalization database.
        let Some(next) = Prepared::load(&self.dir, version) else {
            return;
        };
        // A newer installer might have published while this version was
        // warming up. The change handle will already be signalled again.
        if engine::releases(&self.dir)
            .and_then(|v| v.into_iter().next())
            .as_ref()
            != Some(&next.release)
        {
            return;
        }
        let mut slot = self.slot.lock().unwrap();
        if !slot.stopping {
            slot.ready = Some(next);
            unsafe {
                PostMessageW(self.destination as HWND, READY, 0, 0);
            }
        }
    }
}
unsafe extern "system" fn changed(
    _: PTP_CALLBACK_INSTANCE,
    ctx: *mut c_void,
    wait: PTP_WAIT,
    _: u32,
) {
    let shared = &*ctx.cast::<Shared>();
    let signal = shared.signal as HANDLE;
    // Reset the signal before reading. A second rename during preparation
    // will remain signalled until we arm the wait again.
    let ok = FindNextChangeNotification(signal);
    shared.refresh();
    let slot = shared.slot.lock().unwrap();
    if ok != 0 && !slot.stopping {
        SetThreadpoolWait(wait, signal, null());
    }
}
pub struct Watch {
    shared: Box<Shared>,
    wait: PTP_WAIT,
}
impl Watch {
    pub fn new(dir: &Path, destination: HWND) -> Option<Self> {
        unsafe {
            let signal = FindFirstChangeNotificationW(
                engine::wide(dir).as_ptr(),
                0,
                FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE,
            );
            if signal == INVALID_HANDLE_VALUE {
                return None;
            }
            let mut shared = Box::new(Shared {
                signal: signal as usize,
                destination: destination as usize,
                dir: dir.to_owned(),
                slot: Mutex::default(),
            });
            let wait =
                CreateThreadpoolWait(Some(changed), (&mut *shared as *mut Shared).cast(), null());
            if wait == 0 {
                FindCloseChangeNotification(signal);
                return None;
            }
            Some(Self { shared, wait })
        }
    }
    pub fn arm(&self, release: &str) {
        self.shared.slot.lock().unwrap().current = release.to_owned();
        unsafe {
            SetThreadpoolWait(self.wait, self.shared.signal as HANDLE, null());
        }
    }
    pub fn take(&self) -> Option<Prepared> {
        self.shared.slot.lock().unwrap().ready.take()
    }
    pub fn removed(&self) -> bool {
        self.shared.slot.lock().unwrap().stopping
    }
    pub fn activate_if_current(&self, release: &str) -> bool {
        let mut slot = self.shared.slot.lock().unwrap();
        if slot.stopping || slot.wanted != release || slot.current == release {
            return false;
        }
        slot.current = release.to_owned();
        true
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        unsafe {
            {
                let mut slot = self.shared.slot.lock().unwrap();
                slot.stopping = true;
                SetThreadpoolWait(self.wait, null_mut(), null());
            }
            WaitForThreadpoolWaitCallbacks(self.wait, 1);
            CloseThreadpoolWait(self.wait);
            FindCloseChangeNotification(self.shared.signal as HANDLE);
        }
    }
}
