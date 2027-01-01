//! Linked into each engine image. A fixture can use the same engine archive
//! with a different immutable version tag.
#![no_std]
mod abi;
use abi::*;
use core::ffi::c_char;
unsafe extern "C" {
    fn rt_map(p: *const c_char) -> Ptr;
    fn rt_unmap(p: Ptr);
    fn rt_create() -> Ptr;
    fn rt_free(s: Ptr);
    fn rt_idle(s: Ptr) -> bool;
    fn rt_learning(s: Ptr) -> bool;
    fn rt_reset(s: Ptr);
    fn rt_config(s: Ptr, a: bool, w: bool, e: bool, m: bool);
    fn rt_packs(s: Ptr, generation: u32, enabled: extern "C" fn(*const c_char) -> bool);
    fn rt_key(s: Ptr, k: u32, text: *mut *const c_char, replace: *mut *const c_char) -> bool;
    fn rt_finish(s: Ptr, ok: bool);
    fn rt_view(s: Ptr, page: *mut Page);
    fn CFStringCreateWithCString(alloc: Ptr, text: *const c_char, encoding: u32) -> Ptr;
    fn CFPreferencesGetAppIntegerValue(key: Ptr, app: Ptr, valid: *mut u8) -> isize;
    fn CFRelease(obj: Ptr);
}
fn preference(name: *const c_char) -> isize {
    unsafe {
        let string = |p| CFStringCreateWithCString(core::ptr::null_mut(), p, 0x08000100);
        let key = string(name);
        if key.is_null() {
            return 0;
        }
        let domain = string(c"io.github.poopsterbate.Rustype".as_ptr());
        let value = CFPreferencesGetAppIntegerValue(key, domain, core::ptr::null_mut());
        CFRelease(key);
        CFRelease(domain);
        value
    }
}
extern "C" fn enabled(name: *const c_char) -> bool {
    preference(name) == 1
}
extern "C" fn configure(s: Ptr, a: bool, w: bool, e: bool, m: bool) {
    unsafe {
        rt_packs(s, preference(c"PackGeneration".as_ptr()) as u32, enabled);
        rt_config(s, a, w, e, m);
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn RustypeEngineV1() -> *const Api {
    static API: Api = Api {
        size: size_of::<Api>() as _,
        version: concat!(env!("RT_VERSION"), "\0").as_ptr().cast(),
        map: rt_map,
        unmap: rt_unmap,
        create: rt_create,
        release: rt_free,
        idle: rt_idle,
        learning: rt_learning,
        reset: rt_reset,
        config: configure,
        key: rt_key,
        finish: rt_finish,
        view: rt_view,
    };
    &API
}
