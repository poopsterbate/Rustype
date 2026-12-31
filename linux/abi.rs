//! Boundary between the long-running IBus factory and a versioned module.
//! Only opaque pointers and scalar values cross the boundary.
use std::ffi::{c_char, c_void};
pub type Obj = *mut c_void;
pub const MANUAL: u32 = 1;
pub const PRIVATE: u32 = 2;
pub const BUSY: u32 = 4;
pub const FOCUSED: u32 = 8;

#[repr(C)]
pub struct Api {
    pub abi: u32,
    pub size: usize,
    pub cli: extern "C" fn() -> i32,
    pub attach: extern "C" fn(Obj, u32) -> Obj,
    pub flags: extern "C" fn(Obj) -> u32,
    pub detach: extern "C" fn(Obj),
}

#[link(name = "glib-2.0")]
unsafe extern "C" {
    pub fn g_timeout_add(ms: u32, callback: extern "C" fn(Obj) -> i32, data: Obj) -> u32;
    pub fn g_source_remove(id: u32) -> i32;
}
#[link(name = "gobject-2.0")]
unsafe extern "C" {
    pub fn g_signal_connect_data(
        instance: Obj,
        name: *const c_char,
        function: *const c_void,
        data: Obj,
        destroy: Obj,
        flags: i32,
    ) -> usize;
}
// GLib erases signal function types. Each use below matches the named signal's
// C signature and ties the data pointer to the lifetime of its owner.
macro_rules! connect {
    ($obj:expr, $name:expr, $function:expr, $data:expr) => {
        unsafe {
            g_signal_connect_data(
                $obj,
                $name.as_ptr(),
                $function as *const std::ffi::c_void,
                $data,
                std::ptr::null_mut(),
                0,
            )
        }
    };
}
pub(crate) use connect;
