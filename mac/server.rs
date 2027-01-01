#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
#[cfg(target_os = "macos")]
mod abi;
#[cfg(target_os = "macos")]
mod live;
#[cfg(target_os = "macos")]
mod loader;
#[cfg(target_os = "macos")]
mod policy;
#[cfg(target_os = "macos")]
mod queue;
#[cfg(target_os = "macos")]
fn main() {
    std::process::exit(cocoa::autoreleasepool(|_| controller::run()))
}
#[cfg(target_os = "macos")]
mod controller {
    use super::{cocoa::*, live, loader};
    #[link(name = "InputMethodKit", kind = "framework")]
    unsafe extern "C" {}
    extern "C-unwind" fn init(o: Id, sel: Sel, server: Id, delegate: Id, client: Id) -> Id {
        let me: Id = unsafe {
            o.send_super_message(class!(IMKInputController), sel, (server, delegate, client))
        };
        if me.is_null() {
            return NIL;
        }
        let session = live::create(me, true);
        if session.is_null() {
            release(me);
            return NIL;
        }
        let held = Hold::default();
        held.set(session);
        release(session);
        unsafe { attach(me, held) };
        me
    }
    extern "C-unwind" fn dealloc(o: Id, _: Sel) {
        unsafe { destroy::<Hold>(o, class!(IMKInputController)) }
    }
    fn slot(o: Id) -> Id {
        unsafe { state::<Hold>(o) }.map_or(NIL, Hold::get)
    }
    fn typing(o: Id) -> Id {
        let s = slot(o);
        if s.is_null() { NIL } else { live::typing(s) }
    }
    extern "C-unwind" fn activate(o: Id, cmd: Sel, s: Id) {
        unsafe { o.send_super_message::<_, ()>(class!(IMKInputController), cmd, (s,)) }
        if !typing(o).is_null() {
            set!(typing(o),activateServer:s)
        }
    }
    extern "C-unwind" fn deactivate(o: Id, cmd: Sel, s: Id) {
        if !typing(o).is_null() {
            set!(typing(o),deactivateServer:s)
        }
        unsafe { o.send_super_message::<_, ()>(class!(IMKInputController), cmd, (s,)) }
    }
    extern "C-unwind" fn close(o: Id, cmd: Sel) {
        if !typing(o).is_null() {
            set!(typing(o), inputControllerWillClose)
        }
        unsafe { o.send_super_message::<_, ()>(class!(IMKInputController), cmd, ()) }
    }
    extern "C-unwind" fn commit(o: Id, _: Sel, s: Id) {
        if !typing(o).is_null() {
            set!(typing(o),commitComposition:s)
        }
    }
    extern "C-unwind" fn events(o: Id, _: Sel, s: Id) -> usize {
        if typing(o).is_null() {
            0
        } else {
            send!(usize,typing(o),recognizedEvents:s)
        }
    }
    extern "C-unwind" fn event(o: Id, _: Sel, e: Id, c: Id) -> Bool {
        let input = slot(o);
        if input.is_null() {
            return NO;
        }
        send!(Bool,live::for_event(input),handleEvent:e,client:c)
    }
    extern "C-unwind" fn show(o: Id, _: Sel, s: Id) {
        if !typing(o).is_null() {
            set!(typing(o),showPreferences:s)
        }
    }
    extern "C-unwind" fn menu(o: Id, _: Sel) -> Id {
        if typing(o).is_null() {
            NIL
        } else {
            obj!(typing(o), menu)
        }
    }
    fn register() {
        live::register();
        let mut b = build(c"RustypeController", class!(IMKInputController));
        method!(b,initWithServer:Id,delegate:Id,client:Id=>init);
        method!(b, dealloc, dealloc);
        method!(b,activateServer:Id=>activate);
        method!(b,deactivateServer:Id=>deactivate);
        method!(b, inputControllerWillClose, close);
        method!(b,commitComposition:Id=>commit);
        method!(b,recognizedEvents:Id=>events);
        method!(b,handleEvent:Id,client:Id=>event);
        method!(b,showPreferences:Id=>show);
        method!(b, menu, menu);
        b.register();
    }
    pub fn run() -> i32 {
        let arg = std::env::args().nth(1).unwrap_or_default();
        register();
        if loader::start(arg != "--test").is_none() {
            return 10;
        }
        if arg == "--test" {
            let s = auto(live::create(NIL, false));
            if s.is_null() {
                return 1;
            }
            return send!(i32,live::active().behavior,verify:s);
        }
        if arg == "--test-update" {
            return update_test();
        }
        let app = application();
        let server = new!(IMKServer,initWithName:ns(&info("InputMethodConnectionName")),bundleIdentifier:obj!(bundle(),bundleIdentifier));
        if server.is_null() {
            return 1;
        }
        set!(app, run);
        0
    }
    fn key(s: Id, k: u8) -> Option<(String, String)> {
        let mut t: *const c_char = null();
        let mut r: *const c_char = null();
        if !yes!(s,key:k as u32,text:&mut t as *mut _,replace:&mut r as *mut _) {
            return None;
        }
        let string = |p: *const c_char| {
            if p.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
            }
        };
        let pair = (string(t), string(r));
        if !t.is_null() {
            set!(s,finish:YES)
        }
        Some(pair)
    }
    fn update_test() -> i32 {
        let [cn, en, idle] = std::array::from_fn(|_| auto(live::create(NIL, true)));
        if [cn, en, idle].iter().any(|o| o.is_null()) {
            return 11;
        }
        set!(live::typing(cn),activateServer:NIL);
        set!(live::typing(idle),activateServer:NIL);
        let class = |o| unsafe { &*live::typing(o) }.class();
        let original = class(cn);
        let old = live::generation(cn);
        set!(en,configure:YES,completions:YES,emoji:YES,manual:YES);
        let enter = |o, word: &[u8], english: bool| {
            word.iter()
                .all(|&k| key(o, k).is_some_and(|(t, _)| t.is_empty() != english))
        };
        if !enter(cn, b"nih", false) || !enter(en, b"numb", true) {
            return 12;
        }
        println!("WAITING for package");
        use std::io::Write;
        let _ = std::io::stdout().flush();
        let end = now() + 55.;
        while live::generation(idle) == old && now() < end {
            spin(0.04)
        }
        if live::generation(idle) == old
            || live::generation(cn) != old
            || live::generation(en) != old
        {
            return 14;
        }
        while class(idle) == original && now() < end {
            spin(0.04)
        }
        if class(idle) == original
            || !yes!(live::typing(idle), isActive)
            || class(cn) != original
            || class(en) != original
        {
            return 43;
        }
        set!(cn, beginEdit);
        if !key(cn, b' ').is_some_and(|(t, _)| t == "你好") {
            return 15;
        }
        set!(cn, endEdit);
        if live::generation(cn) != live::generation(idle) || live::generation(en) != old {
            return 16;
        }
        set!(en, beginEdit);
        if !enter(en, b"ar", true) || key(en, b'\t') != Some(("number".into(), "numbar".into())) {
            return 18;
        }
        set!(en, endEdit);
        if live::generation(en) != live::generation(idle) || !enter(en, b"n", true) {
            return 19;
        }
        if !enter(cn, b"sjb", false) || !key(cn, b' ').is_some_and(|(s, _)| s == "神经病") {
            return 21;
        }
        if class(en) != original || class(cn) != original {
            return 44;
        }
        set!(en, reset);
        spin(1.4);
        live::for_event(cn);
        spin(1.);
        if class(cn) != original || class(en) != class(idle) {
            return 45;
        }
        while class(cn) == original && now() < end {
            spin(0.04)
        }
        if class(cn) != class(idle)
            || !yes!(live::typing(cn), isActive)
            || yes!(live::typing(en), isActive)
        {
            return 46;
        }
        if !enter(en, b"n", true) {
            return 47;
        }
        println!(
            "Typing UI reloaded automatically after idle, preserving active and suspended input sessions."
        );
        println!(
            "Live engine {old} -> {} passed in PID {}, including Pinyin, spelling and manual English.",
            live::generation(idle),
            std::process::id()
        );
        0
    }
}
