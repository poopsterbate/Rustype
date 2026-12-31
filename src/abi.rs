//! The loader and each installed engine can use different Rust compilers.
//! V1 only passes C function pointers, opaque handles and borrowed Windows
//! interfaces. Rust allocations are always freed by their originating DLL.
use std::ffi::c_void;

pub type Handle = *mut c_void;
pub const ABI_V1: u32 = 0x5254_0001;
pub const EXPORT: &[u8] = b"RustypeEngineV1\0";
pub type Entry = unsafe extern "system" fn() -> *const Api;
pub const TEST_DOWN: u32 = 1;
pub const DOWN: u32 = 2;
pub const TEST_UP: u32 = 3;
pub const UP: u32 = 4;
pub const RESET: u32 = 5;
pub const IDLE: u32 = 6;
// Optional V1 extension. Older engines ignore BIND. The only data sent
// back is the current language bit or a request to refresh the icon.
pub const BIND: u32 = 7;
pub const MODE_CHANGED: u32 = 0x8000 + 12;
pub const REFRESH_ICON: usize = 2;

#[repr(C)]
pub struct Api {
    pub version: u32,
    pub size: u32,
    // Preparation may run on a Windows thread-pool thread. Ownership
    // transfers exactly once to either discard() or attach().
    pub prepare: unsafe extern "system" fn() -> Handle,
    pub discard: unsafe extern "system" fn(Handle),
    pub attach: unsafe extern "system" fn(Handle, u32, i32) -> Handle,
    // All calls after attach are on the owning text service's apartment.
    pub event: unsafe extern "system" fn(Handle, u32, Handle, usize) -> i32,
    // Returns zero when Windows still owns callbacks into this module.
    pub close: unsafe extern "system" fn(Handle) -> i32,
}
