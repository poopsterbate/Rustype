//! Immutable V1 boundary shared with already-running Rustype installations.
#![allow(dead_code)]
use core::ffi::{c_char, c_void};
pub type Ptr = *mut c_void;
#[repr(C)]
#[derive(Default)]
pub struct Page {
    pub reading: *const c_char,
    pub hint: *const c_char,
    pub items: [*const c_char; 5],
    pub count: u32,
    pub selected: u32,
    pub page: u32,
    pub pages: u32,
    pub english: u32,
    pub unnumbered: u32,
}
#[repr(C)]
pub struct Api {
    pub size: u32,
    pub version: *const c_char,
    pub map: unsafe extern "C" fn(*const c_char) -> Ptr,
    pub unmap: unsafe extern "C" fn(Ptr),
    pub create: unsafe extern "C" fn() -> Ptr,
    pub release: unsafe extern "C" fn(Ptr),
    pub idle: unsafe extern "C" fn(Ptr) -> bool,
    pub learning: unsafe extern "C" fn(Ptr) -> bool,
    pub reset: unsafe extern "C" fn(Ptr),
    pub config: unsafe extern "C" fn(Ptr, bool, bool, bool, bool),
    pub key: unsafe extern "C" fn(Ptr, u32, *mut *const c_char, *mut *const c_char) -> bool,
    pub finish: unsafe extern "C" fn(Ptr, bool),
    pub view: unsafe extern "C" fn(Ptr, *mut Page),
}
// This table is constant for the lifetime of one dlopen handle.
unsafe impl Sync for Api {}
