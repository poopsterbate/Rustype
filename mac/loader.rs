use crate::{
    abi::*,
    cocoa::*,
    policy::{APP, INPUT, typing_id, version},
    queue,
};
use std::{
    fs,
    os::unix::fs::MetadataExt,
    path::Path,
    sync::{
        Arc, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
};
#[link(name = "CoreServices", kind = "framework")]
unsafe extern "C" {
    fn FSEventStreamCreate(
        allocator: Ptr,
        callback: extern "C" fn(Ptr, Ptr, usize, Ptr, *const u32, *const u64),
        context: Ptr,
        paths: Id,
        since: u64,
        latency: f64,
        flags: u32,
    ) -> Ptr;
    fn FSEventStreamSetDispatchQueue(stream: Ptr, queue: Ptr);
    fn FSEventStreamStart(stream: Ptr) -> bool;
}
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    fn SecStaticCodeCreateWithPath(path: Id, flags: u32, out: *mut Ptr) -> i32;
    fn SecStaticCodeCheckValidity(code: Ptr, flags: u32, requirement: Ptr) -> i32;
    fn CFRelease(code: Ptr);
}
static BUNDLE: OnceLock<String> = OnceLock::new();
fn base() -> &'static str {
    BUNDLE.get().unwrap()
}
fn info_value(key: &str) -> Option<String> {
    plist(&format!("{}/Contents/Info.plist", base()), key)
}
fn disk() -> Option<String> {
    if info_value("CFBundleIdentifier")? != INPUT {
        return None;
    }
    info_value("CFBundleShortVersionString").filter(|s| version(s).is_some())
}
fn protected(path: &str) -> bool {
    if base() != APP {
        return true;
    }
    Path::new(path)
        .ancestors()
        .take_while(|p| p.parent().is_some())
        .all(|p| {
            fs::symlink_metadata(p).is_ok_and(|m| {
                m.uid() == 0
                    && !m.is_symlink()
                    && m.mode() & 2 == 0
                    && (m.mode() & 16 == 0 || matches!(m.gid(), 0 | 80))
            })
        })
}
fn valid() -> bool {
    let mut code = null_mut();
    unsafe {
        if SecStaticCodeCreateWithPath(file_url(base()), 0, &mut code) != 0 {
            return false;
        }
        let result = SecStaticCodeCheckValidity(code, 8 | 16, null_mut());
        CFRelease(code);
        result == 0
    }
}
fn typing() -> Option<&'static AnyClass> {
    let id = info_value("RustypeTypingVersion")?;
    if !typing_id(&id) {
        return None;
    }
    let name = CString::new(format!("RTBehavior_{id}")).ok()?;
    if AnyClass::get(&name).is_none() {
        let path = format!("{}/Contents/Frameworks/RustypeTyping-{id}.dylib", base());
        // The runtime retains registered classes indefinitely. Never unload a typing image.
        std::mem::forget(Library::open(&path)?);
    }
    let class = AnyClass::get(&name)?;
    let protocol = objc2::runtime::AnyProtocol::get(c"RTTypingV1")?;
    class.conforms_to(protocol).then_some(class)
}
struct Library(Ptr);
impl Library {
    fn open(path: &str) -> Option<Self> {
        if !protected(path) {
            return None;
        }
        let path = CString::new(path).ok()?;
        let h = unsafe { libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL | 0x100) };
        (!h.is_null()).then_some(()).map(|_| Self(h))
    }
    unsafe fn symbol<T: Copy>(&self, name: &CStr) -> Option<T> {
        let p = unsafe { libc::dlsym(self.0, name.as_ptr()) };
        if p.is_null() {
            None
        } else {
            Some(unsafe { std::mem::transmute_copy(&p) })
        }
    }
}
impl Drop for Library {
    fn drop(&mut self) {
        unsafe {
            libc::dlclose(self.0);
        }
    }
}
type Translate = unsafe extern "C" fn(Ptr, u32) -> *const c_char;
pub struct Module {
    pub version: String,
    pub behavior: &'static AnyClass,
    api: *const Api,
    map: Ptr,
    pub translation: Option<Translate>,
    pub meanings: Option<Translate>,
    pub translate_words: Option<unsafe extern "C" fn(Ptr, bool)>,
    _library: Library,
}
// Immutable function table and read-only mapping. Each session has one
// exclusive owner and crosses queues only at creation and destruction.
unsafe impl Send for Module {}
unsafe impl Sync for Module {}
impl Module {
    pub fn api(&self) -> &Api {
        unsafe { &*self.api }
    }
    fn load(v: String, update: bool) -> Option<Arc<Self>> {
        let data = format!("{}/Contents/Resources/Rustype.dat", base());
        if !protected(&data) || (update && !valid()) {
            return None;
        }
        let lib = Library::open(&format!(
            "{}/Contents/Frameworks/RustypeEngine-{v}.dylib",
            base()
        ))?;
        unsafe {
            let entry: unsafe extern "C" fn() -> *const Api = lib.symbol(c"RustypeEngineV1")?;
            let api = entry();
            if api.is_null() || api.cast::<u32>().read() as usize != size_of::<Api>() {
                return None;
            }
            // Validate all V1 pointers before forming a Rust reference.
            for i in 1..size_of::<Api>() / size_of::<usize>() {
                if api.cast::<usize>().add(i).read() == 0 {
                    return None;
                }
            }
            if CStr::from_ptr((*api).version).to_bytes() != v.as_bytes() {
                return None;
            }
            let behavior = typing()?;
            let map = ((*api).map)(CString::new(data).ok()?.as_ptr());
            if map.is_null() {
                return None;
            }
            let module = Arc::new(Self {
                api,
                version: v,
                behavior,
                map,
                translation: lib.symbol(c"rt_translation"),
                meanings: lib.symbol(c"rt_meanings"),
                translate_words: lib.symbol(c"rt_translate_words"),
                _library: lib,
            });
            (disk()? == module.version).then_some(module)
        }
    }
}
impl Drop for Module {
    fn drop(&mut self) {
        unsafe { (self.api().unmap)(self.map) }
    }
}
pub struct Session {
    pub module: Arc<Module>,
    pub raw: Ptr,
}
unsafe impl Send for Session {}
impl Session {
    pub fn new(module: Arc<Module>) -> Option<Self> {
        let raw = unsafe { (module.api().create)() };
        if raw.is_null() {
            None
        } else {
            Some(Self { module, raw })
        }
    }
    pub fn learning(&self) -> bool {
        unsafe { (self.module.api().learning)(self.raw) }
    }
    pub fn idle(&self) -> bool {
        unsafe { (self.module.api().idle)(self.raw) }
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        let owner = self.module.clone();
        let p = self.raw as usize;
        queue::background(0, move || unsafe { (owner.api().release)(p as Ptr) });
    }
}
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
fn check(seq: u64, attempt: u32) {
    if SEQUENCE.load(Ordering::Relaxed) != seq {
        return;
    }
    let v = disk();
    if v.as_deref()
        .and_then(version)
        .is_some_and(|v| v <= *LOADED.lock().unwrap())
    {
        return;
    }
    if let Some(probe) = v
        .and_then(|s| Module::load(s, true))
        .and_then(Session::new)
        .filter(Session::learning)
    {
        let next = probe.module.clone();
        *LOADED.lock().unwrap() = version(&next.version).unwrap();
        queue::main_thread(move || crate::live::publish(next));
    } else if attempt < 4 {
        queue::background(250 << attempt, move || check(seq, attempt + 1))
    }
}
static LOADED: std::sync::Mutex<[u32; 3]> = std::sync::Mutex::new([0; 3]);
extern "C" fn changed(_: Ptr, _: Ptr, _: usize, _: Ptr, _: *const u32, _: *const u64) {
    let seq = SEQUENCE.fetch_add(1, Ordering::Relaxed) + 1;
    queue::background(180, move || check(seq, 0))
}
pub fn start(watch: bool) -> Option<()> {
    let path = text(obj!(bundle(), bundlePath));
    // Resolve the per-account link once, then load only from the protected
    // installation. Keep the system path checks for every live update.
    if watch
        && Path::new(&path) != Path::new(APP)
        && fs::canonicalize(&path).ok()?.as_path() != Path::new(APP)
    {
        return None;
    }
    BUNDLE.set(if watch { APP.to_owned() } else { path }).ok()?;
    let active = Module::load(disk()?, false)?;
    *LOADED.lock().unwrap() = version(&active.version)?;
    crate::live::publish(active);
    if watch {
        unsafe {
            let stream = FSEventStreamCreate(
                null_mut(),
                changed,
                null_mut(),
                array(&[ns("/Library/Application Support/Rustype")]),
                u64::MAX,
                0.15,
                0,
            );
            if !stream.is_null() {
                FSEventStreamSetDispatchQueue(stream, queue::worker());
                if !FSEventStreamStart(stream) {
                    eprintln!("Rustype could not watch for engine updates")
                }
            }
        }
        queue::background(0, || check(0, 0))
    }
    Some(())
}
