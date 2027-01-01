//! Exercise the installed universal engine's public V1 boundary from a separate
//! process. Run only in the disposable macOS installation job.
use std::{
    env,
    ffi::{CStr, CString, c_char, c_void},
    fs,
    path::PathBuf,
    ptr,
};

type Handle = *mut c_void;
#[repr(C)]
struct Api {
    size: u32,
    version: *const c_char,
    map: unsafe extern "C" fn(*const c_char) -> Handle,
    unmap: unsafe extern "C" fn(Handle),
    create: unsafe extern "C" fn() -> Handle,
    release: unsafe extern "C" fn(Handle),
    idle: unsafe extern "C" fn(Handle) -> bool,
    learning: unsafe extern "C" fn(Handle) -> bool,
    reset: unsafe extern "C" fn(Handle),
    config: unsafe extern "C" fn(Handle, bool, bool, bool, bool),
    key: unsafe extern "C" fn(Handle, u32, *mut *const c_char, *mut *const c_char) -> bool,
    finish: unsafe extern "C" fn(Handle, bool),
    view: unsafe extern "C" fn(Handle, Handle),
}
unsafe extern "C" {
    fn dlopen(path: *const c_char, mode: i32) -> Handle;
    fn dlsym(lib: Handle, key: *const c_char) -> Handle;
}
fn main() {
    assert_eq!(
        env::var("RUNNER_ENVIRONMENT").as_deref(),
        Ok("github-hosted")
    );
    let root = PathBuf::from(env::var_os("HOME").unwrap());
    assert!(root.ends_with("transfer-test"));
    fs::create_dir(&root).unwrap();
    let bundle = "/Library/Application Support/Rustype/Rustype.app/Contents";
    let version = env::args().nth(1).unwrap();
    let binary =
        CString::new(format!("{bundle}/Frameworks/RustypeEngine-{version}.dylib")).unwrap();
    let data = CString::new(format!("{bundle}/Resources/Rustype.dat")).unwrap();
    let path = |name: &str| CString::new(root.join(name).to_str().unwrap()).unwrap();
    let words = path("词库.rtwords");
    let prefs = path("输入.rtprefs");
    let sample = "Rustype words 1\nnihao\t你好\t36\t3\t2\t1\n";
    let mut values = vec![2, 0x123456, 110, 1, 0, 1, 1, 0, 1, 3, 0, 700, 1, 3];
    let plugins = root.join("Library/Application Support/Rustype/Languages");
    fs::create_dir_all(&plugins).unwrap();
    fs::write(
        plugins.join("xx.rtlang"),
        "Rustype language 1\txx\tExample\nL\tçÇ\tc\nG\tfrancais\tfrançais\t法语\tfǎ yǔ\nW\tfrancais\tfrançais\n",
    )
    .unwrap();
    values.push(1);
    let originals = values.clone();
    fs::write(root.join("词库.rtwords"), sample).unwrap();
    unsafe {
        let lib = dlopen(binary.as_ptr(), 2);
        assert!(!lib.is_null());
        let symbol = |name: &CStr| {
            let p = dlsym(lib, name.as_ptr());
            assert!(!p.is_null());
            p
        };
        let transfer: unsafe extern "C" fn(*const c_char, u32, *mut i32, usize) -> i32 =
            std::mem::transmute(symbol(c"rt_transfer"));
        for (mode, name) in [
            (1, &words),
            (1, &words),
            (0, &words),
            (2, &prefs),
            (3, &prefs),
        ] {
            if mode == 3 {
                values.fill(0)
            }
            assert_eq!(
                transfer(name.as_ptr(), mode, values.as_mut_ptr(), values.len()),
                1
            );
        }
        assert_eq!(
            fs::read_to_string(root.join("词库.rtwords")).unwrap(),
            sample
        );
        assert_eq!(values, originals);
        println!("Native backup and preferences round trip passed.");
        let entry: unsafe extern "C" fn() -> *const Api =
            std::mem::transmute(symbol(c"RustypeEngineV1"));
        let meanings: unsafe extern "C" fn(Handle, u32) -> *const c_char =
            std::mem::transmute(symbol(c"rt_meanings"));
        let api = &*entry();
        assert_eq!(api.size as usize, size_of::<Api>());
        let map = (api.map)(data.as_ptr());
        assert!(!map.is_null());
        let session = (api.create)();
        assert!(!session.is_null());
        (api.config)(session, true, true, true, false);
        let send = |c: char| {
            let (mut text, mut replace) = (ptr::null(), ptr::null());
            assert!((api.key)(session, c as u32, &mut text, &mut replace));
            if text.is_null() {
                return String::new();
            }
            let s = CStr::from_ptr(text).to_str().unwrap().to_string();
            (api.finish)(session, true);
            s
        };
        for c in "nihao".chars() {
            assert!(send(c).is_empty())
        }
        let lines = meanings(session, 0);
        assert!(!lines.is_null());
        let text = CStr::from_ptr(lines).to_str().unwrap();
        assert!(text.contains("hello"), "{text}");
        assert_eq!(send(' '), "你好");
        (api.config)(session, true, true, true, true);
        for (word, expected) in [("numbar", "number"), ("francais", "français")] {
            for c in word.chars() {
                send(c);
            }
            assert_eq!(send('\t'), expected);
        }
        (api.release)(session);
        (api.unmap)(map);
        println!("Installed macOS engine passed simultaneous Chinese and English.");
    }
}
