//! Small, persistent IBus factory. The dictionary and all typing logic are in
//! the replaceable module. GIO wakes the main loop only on package changes.
use crate::abi::*;
use std::{
    ffi::{CStr, CString, c_char},
    process::ExitCode,
    ptr::null_mut,
    sync::atomic::{AtomicU32, Ordering},
};

#[link(name = "gobject-2.0")]
unsafe extern "C" {
    fn g_object_unref(object: Obj);
}
#[link(name = "dl")]
unsafe extern "C" {
    fn dlerror() -> *const c_char;
    fn dlopen(file: *const c_char, flags: i32) -> Obj;
    fn dlsym(handle: Obj, symbol: *const c_char) -> Obj;
    fn dlclose(handle: Obj) -> i32;
}
#[link(name = "ibus-1.0")]
unsafe extern "C" {
    fn ibus_init();
    fn ibus_bus_new() -> Obj;
    fn ibus_bus_is_connected(bus: Obj) -> i32;
    fn ibus_bus_get_connection(bus: Obj) -> Obj;
    fn ibus_bus_request_name(bus: Obj, name: *const c_char, flags: u32) -> u32;
    fn ibus_factory_new(connection: Obj) -> Obj;
    fn ibus_engine_new(name: *const c_char, path: *const c_char, connection: Obj) -> Obj;
    fn ibus_main();
    fn ibus_quit();
}
#[link(name = "gio-2.0")]
unsafe extern "C" {
    fn g_file_new_for_path(path: *const c_char) -> Obj;
    fn g_file_monitor_file(file: Obj, flags: i32, cancel: Obj, error: Obj) -> Obj;
    fn g_file_monitor_cancel(monitor: Obj) -> i32;
}

const MARKER: &str = "/usr/lib/rustype/current";
fn version() -> Option<String> {
    let version = std::fs::read_to_string(MARKER).ok()?;
    let v = version.trim();
    let mut parts = v.split('.');
    for _ in 0..3 {
        parts.next()?.parse::<u32>().ok()?;
    }
    (parts.next().is_none() && v.len() <= 32).then(|| v.to_owned())
}
struct Module {
    lib: Obj,
    api: *const Api,
    version: String,
}
impl Module {
    fn load(version: String) -> Option<Self> {
        let path = CString::new(format!("/usr/lib/rustype/engine-{version}.so")).ok()?;
        // Only load a system-installed module by its absolute, versioned name.
        unsafe {
            let lib = dlopen(path.as_ptr(), 2); // RTLD_NOW | RTLD_LOCAL
            if lib.is_null() {
                let error = dlerror();
                if !error.is_null() {
                    eprintln!(
                        "Rustype module load failed: {}",
                        CStr::from_ptr(error).to_string_lossy()
                    );
                }
                return None;
            }
            let module = Self {
                lib,
                api: dlsym(lib, c"rustype_ibus_v1".as_ptr()).cast(),
                version,
            };
            if module.api.is_null()
                || (*module.api).abi != 1
                || (*module.api).size != size_of::<Api>()
            {
                return None;
            }
            Some(module)
        }
    }
    fn api(&self) -> &Api {
        // This reference cannot outlive the dlopen handle.
        unsafe { &*self.api }
    }
}
impl Drop for Module {
    fn drop(&mut self) {
        unsafe {
            dlclose(self.lib);
        }
    }
}

struct Host {
    engine: Obj,
    module: Module,
    state: Obj,
    monitor: Obj,
    timer: u32,
}
impl Drop for Host {
    fn drop(&mut self) {
        unsafe {
            if self.timer != 0 {
                g_source_remove(self.timer);
            }
            if !self.monitor.is_null() {
                g_file_monitor_cancel(self.monitor);
                g_object_unref(self.monitor);
            }
        }
        (self.module.api().detach)(self.state);
    }
}
extern "C" fn destroy(_: Obj, ptr: Obj) {
    // The IBusObject destroy signal is emitted once on its main thread.
    unsafe {
        drop(Box::from_raw(ptr.cast::<Host>()));
    }
}
extern "C" fn reload(ptr: Obj) -> i32 {
    let host = unsafe { &mut *ptr.cast::<Host>() };
    let flags = (host.module.api().flags)(host.state);
    if flags & BUSY != 0 {
        return 1;
    }
    host.timer = 0;
    let Some(v) = version() else { return 0 };
    if v == host.module.version {
        return 0;
    }
    let Some(next) = Module::load(v) else {
        return 0;
    };
    // No nested main loops. Detach the old session and its callbacks before
    // allowing dlclose. A failed attachment leaves the previous engine intact.
    let state = (next.api().attach)(host.engine, flags & (MANUAL | PRIVATE | FOCUSED));
    if !state.is_null() {
        (host.module.api().detach)(host.state);
        host.module = next;
        host.state = state;
        eprintln!("Rustype engine {} active", host.module.version);
    }
    0
}
extern "C" fn changed(_: Obj, _: Obj, _: Obj, _: i32, ptr: Obj) {
    let host = unsafe { &mut *ptr.cast::<Host>() };
    unsafe {
        if host.timer != 0 {
            g_source_remove(host.timer);
        }
        host.timer = g_timeout_add(1000, reload, ptr);
    }
}
extern "C" fn create(_: Obj, name: *const c_char, connection: Obj) -> Obj {
    static SERIAL: AtomicU32 = AtomicU32::new(0);
    if name.is_null() || unsafe { CStr::from_ptr(name) } != c"rustype" {
        return null_mut();
    }
    let Some(module) = version().and_then(Module::load) else {
        return null_mut();
    };
    let path = CString::new(format!(
        "/org/freedesktop/IBus/Engine/Rustype/{}",
        SERIAL.fetch_add(1, Ordering::Relaxed)
    ))
    .unwrap();
    let engine = unsafe { ibus_engine_new(name, path.as_ptr(), connection) };
    if engine.is_null() {
        return null_mut();
    }
    let state = (module.api().attach)(engine, 0);
    if state.is_null() {
        unsafe { g_object_unref(engine) };
        return null_mut();
    }
    let path = CString::new(MARKER).unwrap();
    let monitor = unsafe {
        let file = g_file_new_for_path(path.as_ptr());
        let result = g_file_monitor_file(file, 0, null_mut(), null_mut());
        g_object_unref(file);
        result
    };
    let host = Box::into_raw(Box::new(Host {
        engine,
        module,
        state,
        monitor,
        timer: 0,
    }))
    .cast();
    connect!(engine, c"destroy", destroy, host);
    if !monitor.is_null() {
        connect!(monitor, c"changed", changed, host);
        // Close the read/subscribe race with an installation in progress.
        if version().as_deref() != Some(unsafe { &*host.cast::<Host>() }.module.version.as_str()) {
            changed(monitor, null_mut(), null_mut(), 0, host);
        }
    }
    engine
}
extern "C" fn quit(_: Obj, _: Obj) {
    unsafe {
        ibus_quit();
    }
}
pub fn run() -> ExitCode {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--ibus")) {
        let Some(module) = version().and_then(Module::load) else {
            eprintln!("Rustype engine unavailable. Reinstall the Linux package.");
            return ExitCode::FAILURE;
        };
        return ExitCode::from((module.api().cli)() as u8);
    }
    unsafe {
        ibus_init();
    }
    let bus = unsafe { ibus_bus_new() };
    if bus.is_null() || unsafe { ibus_bus_is_connected(bus) } == 0 {
        eprintln!("Start IBus in your desktop session before selecting Rustype.");
        return ExitCode::FAILURE;
    }
    let connection = unsafe { ibus_bus_get_connection(bus) };
    let factory = unsafe { ibus_factory_new(connection) };
    connect!(bus, c"disconnected", quit, null_mut());
    connect!(factory, c"create-engine", create, connection);
    unsafe {
        if ibus_bus_request_name(bus, c"org.freedesktop.IBus.Rustype".as_ptr(), 0) != 1 {
            return ExitCode::FAILURE;
        }
        ibus_main();
        g_object_unref(factory);
        g_object_unref(bus);
    }
    ExitCode::SUCCESS
}
