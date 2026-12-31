//! Stable in-process TSF adapter. No dictionary, SQLite, or rendering code.
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "../../src/abi.rs"]
mod abi;
mod engine;
mod indicator;
mod runtime;
mod server;
mod tsf;
mod watch;

use windows_sys::Win32::{Foundation::HINSTANCE, System::LibraryLoader::*};

fn module() -> HINSTANCE {
    let mut h = std::ptr::null_mut();
    unsafe {
        GetModuleHandleExW(
            GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
            module as *const () as *const u16,
            &mut h,
        );
    }
    h
}
