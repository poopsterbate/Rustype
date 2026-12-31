//! Native desktop controller. AppKit and IMK retain ownership of event objects,
//! delegate lifetimes and drawing. No second event loop or embedded webview.
#![allow(dead_code)]
#[path = "../native/pages.rs"]
mod pages;
use pages::Kind;
use std::ffi::{CStr, CString, c_char, c_void};

#[repr(C)]
pub struct Control {
    key: *const c_char,
    label: *const c_char,
    hint: *const c_char,
    values: *const c_char,
    kind: i32,
    y: i32,
    minimum: i32,
    maximum: i32,
    step: i32,
}
type Draw = extern "C" fn(*mut c_void, *const Control);

#[unsafe(no_mangle)]
pub extern "C" fn rt_panel(
    page: i32,
    quick: bool,
    multi: bool,
    hover: i32,
    pause: bool,
    owner: *mut c_void,
    draw: Option<Draw>,
) -> i32 {
    let mut y = if quick { 95 } else { 79 };
    pages::rows(page, quick, multi, hover, pause, |r| {
        let (kind, min, max, step) = match r.kind {
            Kind::Select(_) => (0, 0, 0, 0),
            Kind::Switch => (1, 0, 0, 0),
            Kind::Step(a, b, c) => (2, a, b, c),
            Kind::Color => (3, 0, 0, 0),
            Kind::Sample => (4, 0, 0, 0),
            Kind::Shortcut => (5, 0, 0, 0),
            Kind::Info => (6, 0, 0, 0),
        };
        if let Some(draw) = draw {
            let key = CString::new(if r.key.len() == 2 {
                format!("Pack.{}", r.key)
            } else {
                r.key.into()
            })
            .unwrap();
            let label = CString::new(r.label).unwrap();
            let hint = CString::new(r.hint).unwrap();
            let values = CString::new(if let Kind::Select(options) = r.kind {
                options.join("\t")
            } else {
                String::new()
            })
            .unwrap();
            // The callback is synchronous and copies all strings into native controls.
            draw(
                owner,
                &Control {
                    key: key.as_ptr(),
                    label: label.as_ptr(),
                    hint: hint.as_ptr(),
                    values: values.as_ptr(),
                    kind,
                    y,
                    minimum: min,
                    maximum: max,
                    step,
                },
            );
        }
        y += match r.kind {
            Kind::Sample => 130,
            Kind::Info => 90,
            _ if page == 0 => 76,
            _ => 64,
        };
    });
    y + 24
}

#[cfg(settings)]
unsafe extern "C" {
    fn rt_settings(first_install: bool, test: bool) -> i32;
}
#[cfg(server)]
unsafe extern "C" {
    fn rt_start_server(watch: bool) -> bool;
    fn rt_verify_typing() -> i32;
    fn rt_verify_update() -> i32;
    fn rt_run_server() -> i32;
}

#[cfg(any(settings, server))]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn main(argc: i32, argv: *const *const c_char) -> i32 {
    let arg = if argc == 2 {
        unsafe { CStr::from_ptr(*argv.add(1)).to_bytes() }
    } else {
        &[]
    };
    #[cfg(settings)]
    unsafe {
        rt_settings(arg == b"--first-install", arg == b"--test")
    }
    #[cfg(server)]
    unsafe {
        let test = arg == b"--test";
        if !rt_start_server(!test) {
            return 10;
        }
        match arg {
            b"--test" => rt_verify_typing(),
            b"--test-update" => rt_verify_update(),
            _ => rt_run_server(),
        }
    }
}
// Only the foreground Settings bundle can fetch a user-selected repository.
#[cfg(settings)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_pack_fetch(repo: *const c_char) -> *mut c_char {
    let Ok(repo) = unsafe { CStr::from_ptr(repo) }.to_str() else {
        return std::ptr::null_mut();
    };
    pages::languages::download(repo)
        .ok()
        .and_then(|s| CString::new(s).ok())
        .map_or(std::ptr::null_mut(), CString::into_raw)
}
#[cfg(settings)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_pack_finish(data: *mut c_char, save: bool) -> bool {
    let data = unsafe { CString::from_raw(data) };
    save && data
        .to_str()
        .is_ok_and(|s| pages::languages::install(s).is_ok())
}
#[cfg(settings)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn rt_pack_remove(code: *const c_char) -> bool {
    unsafe { CStr::from_ptr(code) }
        .to_str()
        .is_ok_and(|id| pages::languages::remove(id).is_ok())
}
