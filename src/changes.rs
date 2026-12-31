//! A change signal only. No query, selection or other text crosses processes.
//! This is a hint for the in-memory cache. SQLite remains authoritative.
#[cfg(windows)]
mod platform {
    use std::sync::atomic::{AtomicU32, Ordering};
    use windows_sys::{
        Win32::{Foundation::*, System::Memory::*},
        core::w,
    };

    pub struct Signal(MEMORY_MAPPED_VIEW_ADDRESS, u32, HANDLE);
    // The view lives until Drop and is accessed only through AtomicU32.
    unsafe impl Send for Signal {}
    impl Signal {
        pub fn open() -> Option<Self> {
            unsafe {
                let file = CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    std::ptr::null(),
                    PAGE_READWRITE,
                    0,
                    4,
                    w!("Local\\Rustype.Ranking.v1"),
                );
                if file.is_null() {
                    return None;
                }
                let view = MapViewOfFile(file, FILE_MAP_WRITE, 0, 0, 4);
                if view.Value.is_null() {
                    CloseHandle(file);
                    return None;
                }
                // Keep the mapping named while other applications join.
                let mut signal = Self(view, 0, file);
                signal.1 = signal.counter().load(Ordering::Acquire);
                Some(signal)
            }
        }
        fn counter(&self) -> &AtomicU32 {
            // The OS supplies a page-aligned four-byte, read/write mapping.
            unsafe { AtomicU32::from_ptr(self.0.Value.cast()) }
        }
        pub fn changed(&mut self) -> Option<bool> {
            let current = self.counter().load(Ordering::Acquire);
            Some(std::mem::replace(&mut self.1, current) != current)
        }
        pub fn publish(&mut self) -> bool {
            let previous = self.counter().fetch_add(1, Ordering::AcqRel);
            std::mem::replace(&mut self.1, previous.wrapping_add(1)) != previous
        }
    }
    impl Drop for Signal {
        fn drop(&mut self) {
            unsafe {
                UnmapViewOfFile(self.0);
                CloseHandle(self.2);
            }
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::ffi::{CString, c_char};
    unsafe extern "C" {
        fn getuid() -> u32;
        fn notify_register_check(name: *const c_char, token: *mut i32) -> u32;
        fn notify_post(name: *const c_char) -> u32;
        fn notify_check(token: i32, changed: *mut i32) -> u32;
        fn notify_cancel(token: i32) -> u32;
    }
    use std::sync::atomic::{AtomicU32, Ordering};
    // Darwin can deliver a notification after the next local keystroke.
    static LOCAL: AtomicU32 = AtomicU32::new(0);
    pub struct Signal(i32, CString, u32);
    impl Signal {
        pub fn open() -> Option<Self> {
            let name = CString::new(format!(
                "user.uid.{}.io.github.poopsterbate.Rustype.ranking",
                unsafe { getuid() }
            ))
            .ok()?;
            let mut token = 0;
            if unsafe { notify_register_check(name.as_ptr(), &mut token) } != 0 {
                return None;
            }
            let mut signal = Self(token, name, LOCAL.load(Ordering::Acquire));
            signal.changed()?;
            Some(signal)
        }
        pub fn changed(&mut self) -> Option<bool> {
            let mut changed = 0;
            let current = LOCAL.load(Ordering::Acquire);
            let local = std::mem::replace(&mut self.2, current) != current;
            (unsafe { notify_check(self.0, &mut changed) } == 0).then_some(local || changed != 0)
        }
        pub fn publish(&mut self) -> bool {
            LOCAL.fetch_add(1, Ordering::Release);
            unsafe {
                notify_post(self.1.as_ptr());
            }
            true
        }
    }
    impl Drop for Signal {
        fn drop(&mut self) {
            unsafe {
                notify_cancel(self.0);
            }
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod platform {
    pub struct Signal;
    impl Signal {
        pub fn open() -> Option<Self> {
            None
        }
        pub fn changed(&mut self) -> Option<bool> {
            None
        }
        pub fn publish(&mut self) -> bool {
            true
        }
    }
}
pub(crate) use platform::Signal;
