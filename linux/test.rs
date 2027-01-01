//! Disposable IBus client. Run as an unprivileged test user under dbus-run-session.
#[allow(dead_code)]
mod abi;
use abi::{Obj, connect, g_signal_connect_data};
use std::{
    cell::RefCell,
    ffi::{CStr, c_char},
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    process::Command,
    ptr::null_mut,
    thread,
    time::{Duration, Instant},
};
#[link(name = "ibus-1.0")]
unsafe extern "C" {
    fn ibus_init();
    fn ibus_bus_new() -> Obj;
    fn ibus_bus_is_connected(bus: Obj) -> i32;
    fn ibus_bus_list_engines(bus: Obj) -> *const List;
    fn ibus_bus_create_input_context(bus: Obj, name: *const c_char) -> Obj;
    fn ibus_bus_exit(bus: Obj, restart: i32) -> i32;
    fn ibus_engine_desc_get_name(engine: Obj) -> *const c_char;
    fn ibus_text_get_text(text: Obj) -> *const c_char;
    fn ibus_lookup_table_get_number_of_candidates(table: Obj) -> u32;
    fn ibus_lookup_table_get_candidate(table: Obj, index: u32) -> Obj;
    fn ibus_input_context_set_capabilities(ctx: Obj, caps: u32);
    fn ibus_input_context_focus_in(ctx: Obj);
    fn ibus_input_context_focus_out(ctx: Obj);
    fn ibus_input_context_set_engine(ctx: Obj, name: *const c_char);
    fn ibus_input_context_get_engine(ctx: Obj) -> Obj;
    fn ibus_input_context_process_key_event(ctx: Obj, key: u32, code: u32, mods: u32) -> i32;
    fn ibus_input_context_set_content_type(ctx: Obj, purpose: u32, hints: u32);
    fn ibus_input_context_property_activate(ctx: Obj, name: *const c_char, state: u32);
    fn ibus_proxy_destroy(proxy: Obj);
}
#[repr(C)]
struct List {
    data: Obj,
    next: *const List,
    prev: *const List,
}
#[link(name = "glib-2.0")]
unsafe extern "C" {
    fn g_main_context_iteration(context: Obj, block: i32) -> i32;
}
#[link(name = "sqlite3")]
unsafe extern "C" {
    fn sqlite3_open_v2(name: *const c_char, out: *mut Obj, flags: i32, vfs: *const c_char) -> i32;
    fn sqlite3_prepare_v2(
        db: Obj,
        sql: *const c_char,
        n: i32,
        out: *mut Obj,
        tail: *mut *const c_char,
    ) -> i32;
    fn sqlite3_step(stmt: Obj) -> i32;
    fn sqlite3_column_int(stmt: Obj, col: i32) -> i32;
    fn sqlite3_finalize(stmt: Obj) -> i32;
    fn sqlite3_close(db: Obj) -> i32;
}
thread_local! {
    static TEXT:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
    static FIRST:RefCell<String>=const{RefCell::new(String::new())};
    static AUX:RefCell<Vec<String>>=const{RefCell::new(Vec::new())};
}
fn string(text: Obj) -> String {
    unsafe {
        CStr::from_ptr(ibus_text_get_text(text))
            .to_str()
            .unwrap()
            .into()
    }
}
extern "C" fn commit(_: Obj, t: Obj, _: Obj) {
    TEXT.with_borrow_mut(|v| v.push(string(t)))
}
extern "C" fn page(_: Obj, table: Obj, visible: i32, _: Obj) {
    if visible != 0 && unsafe { ibus_lookup_table_get_number_of_candidates(table) } > 0 {
        FIRST.replace(string(unsafe { ibus_lookup_table_get_candidate(table, 0) }));
    }
}
extern "C" fn auxiliary(_: Obj, t: Obj, visible: i32, _: Obj) {
    if visible != 0 {
        AUX.with_borrow_mut(|v| v.push(string(t)))
    }
}
fn pump(ms: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(ms) {
        while unsafe { g_main_context_iteration(null_mut(), 0) } != 0 {}
        thread::sleep(Duration::from_millis(5));
    }
}
fn learned(expected: i32) {
    unsafe {
        let mut db = null_mut();
        let mut stmt = null_mut();
        assert_eq!(
            sqlite3_open_v2(
                c".local/share/rustype/choices.sqlite3".as_ptr(),
                &mut db,
                1,
                std::ptr::null()
            ),
            0
        );
        assert_eq!(
            sqlite3_prepare_v2(
                db,
                c"SELECT uses FROM choices WHERE code='nihao' AND written='你好'".as_ptr(),
                -1,
                &mut stmt,
                null_mut()
            ),
            0
        );
        assert_eq!(sqlite3_step(stmt), 100);
        assert_eq!(sqlite3_column_int(stmt, 0), expected);
        sqlite3_finalize(stmt);
        sqlite3_close(db);
    }
    println!("Verified {expected} learned greeting(s)");
}
fn rustype(desc: Obj) -> bool {
    !desc.is_null() && unsafe { CStr::from_ptr(ibus_engine_desc_get_name(desc)) == c"rustype" }
}
fn main() {
    assert_eq!(std::env::var("HOME").unwrap(), "/home/rustypetest");
    unsafe { ibus_init() }
    assert!(
        Command::new("ibus-daemon")
            .args([
                "--daemonize",
                "--replace",
                "--cache=none",
                "--panel=disable",
                "--config=disable",
                "--emoji-extension=disable"
            ])
            .status()
            .unwrap()
            .success()
    );
    pump(800);
    let bus = unsafe { ibus_bus_new() };
    assert!(!bus.is_null() && unsafe { ibus_bus_is_connected(bus) } != 0);
    let mut engines = unsafe { ibus_bus_list_engines(bus) };
    while !engines.is_null() && !rustype(unsafe { (*engines).data }) {
        engines = unsafe { (*engines).next }
    }
    assert!(!engines.is_null());
    let ctx = unsafe { ibus_bus_create_input_context(bus, c"rustype-test".as_ptr()) };
    assert!(!ctx.is_null());
    connect!(ctx, c"commit-text", commit, null_mut());
    connect!(ctx, c"update-lookup-table", page, null_mut());
    connect!(ctx, c"update-auxiliary-text", auxiliary, null_mut());
    unsafe {
        ibus_input_context_set_capabilities(ctx, 31);
        ibus_input_context_focus_in(ctx)
    }
    pump(150);
    unsafe { ibus_input_context_set_engine(ctx, c"rustype".as_ptr()) }
    pump(800);
    assert!(rustype(unsafe { ibus_input_context_get_engine(ctx) }));
    let key = |k, mods| unsafe { ibus_input_context_process_key_event(ctx, k, 0, mods) != 0 };
    let send = |s: &str| {
        for ch in s.chars() {
            assert!(key(ch as u32, 0), "{ch}")
        }
        pump(150)
    };
    let texts = || TEXT.with_borrow(Clone::clone);
    send("nih");
    assert_eq!(FIRST.with_borrow(Clone::clone), "你好");
    let uid = fs::metadata("/proc/self").unwrap().uid();
    let proc = fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            p.metadata().is_ok_and(|m| m.uid() == uid)
                && fs::read_to_string(p.join("comm"))
                    .is_ok_and(|name| name.trim() == "rustype-ibus")
        })
        .expect("Rustype did not start");
    let mapped = || {
        fs::read_to_string(proc.join("maps"))
            .unwrap()
            .lines()
            .filter(|l| l.contains("/usr/lib/rustype/engine-"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(mapped().contains("engine-0.0.1.so"));
    fs::write("composing", "").unwrap();
    pump(2400);
    assert!(mapped().contains("engine-0.0.1.so"));
    send("ao ");
    assert_eq!(texts(), ["你好"]);
    learned(1);
    pump(2000);
    assert!(!mapped().is_empty() && !mapped().contains("engine-0.0.1.so"));
    println!("Engine switched after composition in {}", proc.display());
    send("nihao");
    pump(800);
    assert!(AUX.with_borrow(|v| v.iter().any(|s| s.contains("hello") && s.contains("nǐ"))));
    send("1");
    learned(2);
    send("hello nihao ");
    learned(3);
    assert_eq!(texts().concat(), "你好你好hello 你好");
    let shift = || {
        key(0xffe1, 0);
        key(0xffe1, 1 << 30);
    };
    shift();
    send("numbar");
    assert_eq!(FIRST.with_borrow(Clone::clone), "number");
    assert!(key(0xff09, 0));
    pump(150);
    assert_eq!(texts().last().unwrap(), "number");
    shift();
    pump(150);
    unsafe { ibus_input_context_property_activate(ctx, c"4".as_ptr(), 1) }
    pump(150);
    send("zhongguo ");
    assert_eq!(texts().last().unwrap(), "中國");
    let before = texts();
    for (purpose, hints) in [(8, 0), (9, 0), (0, 1 << 11)] {
        unsafe { ibus_input_context_set_content_type(ctx, purpose, hints) }
        pump(150);
        assert!(!"nihao 123".chars().any(|c| key(c as u32, 0)));
        assert_eq!(texts(), before);
    }
    unsafe { ibus_input_context_set_content_type(ctx, 0, 0) }
    pump(150);
    send("nihao ");
    assert_eq!(texts().last().unwrap(), "你好");
    learned(4);
    for (file, kind) in [("test.rtwords", "words"), ("test.rtprefs", "settings")] {
        for action in ["export", "import"] {
            assert!(
                Command::new("rustype-ibus")
                    .arg(format!("--{action}-{kind}"))
                    .arg(file)
                    .status()
                    .unwrap()
                    .success()
            );
            assert_eq!(Path::new(file).metadata().unwrap().mode() & 0o077, 0)
        }
    }
    assert!(fs::read_to_string("test.rtwords").unwrap().contains("你好"));
    learned(4);
    println!("IBus typing, translation, script, private fields and backups passed");
    unsafe {
        ibus_input_context_focus_out(ctx);
        ibus_proxy_destroy(ctx);
    }
    pump(150);
    unsafe {
        ibus_bus_exit(bus, 0);
    }
}
