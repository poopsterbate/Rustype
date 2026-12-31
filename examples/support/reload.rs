//! No writes to the installed channel. Exercise the two real engine builds
//! with an isolated, hidden Windows text store in a single COM apartment.
use super::*;
use std::{
    ffi::c_void,
    fs,
    os::windows::ffi::OsStrExt,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use windows::core::{HRESULT, Interface};
use windows_sys::Win32::Foundation::{FreeLibrary, HMODULE};

const A: &str = "v1111111111111111";
const B: &str = "v2222222222222222";
const BAD: &str = "v3333333333333333";
const ARCH: &str = if usize::BITS == 64 { "x64" } else { "x86" };
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn engine(root: &Path, version: &str) -> PathBuf {
    root.join(version).join(format!("RustypeEngine-{ARCH}.dll"))
}

// The external installer publishes the real release while this test stays
// alive. This path only reads the channel and uses the installed COM loader.
pub(super) unsafe fn installed(keys: &Keys, edit: HWND) -> Result<()> {
    use std::io::Write;
    let root = PathBuf::from(
        std::env::var_os("ProgramW6432")
            .or_else(|| std::env::var_os("ProgramFiles"))
            .unwrap(),
    )
    .join("Rustype");
    let current = || {
        let body = fs::read_to_string(root.join("channel-v1/current.txt")).unwrap();
        let release = body.lines().next().unwrap();
        assert!(
            release.len() == 17
                && release.starts_with('v')
                && release[1..].bytes().all(|b| b.is_ascii_hexdigit())
        );
        release.to_owned()
    };
    let loaded =
        |release: &str| !GetModuleHandleW(wide(&engine(&root, release)).as_ptr()).is_null();
    let old = current();
    assert!(loaded(&old));
    let base = read(edit).to_ascii_lowercase();
    // A setup wizard can stay open longer than the English timeout.
    let partial = if usize::BITS == 64 { "NIH" } else { "NIHA" };
    for k in partial.bytes() {
        press(keys, k)?;
    }
    println!("READY {ARCH} {} {partial} {old}", std::process::id());
    std::io::stdout().flush().unwrap();
    let start = Instant::now();
    let new = loop {
        let name = current();
        if name != old && loaded(&name) {
            break name;
        }
        assert!(
            start.elapsed() < Duration::from_secs(70),
            "no engine update"
        );
        pump();
    };
    for _ in 0..30 {
        pump();
    }
    assert!(loaded(&old) && popup_visible(), "interrupted active word");
    press(keys, b' ')?;
    let before = Instant::now();
    let mut max_dispatch = Duration::ZERO;
    while loaded(&old) {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            let instant = Instant::now();
            DispatchMessageW(&msg);
            if msg.message == WM_TIMER {
                max_dispatch = max_dispatch.max(instant.elapsed());
            }
        }
        assert!(
            before.elapsed() < Duration::from_secs(5),
            "old engine still loaded"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(loaded(&new));
    let delay = before.elapsed();
    let mut times = vec![];
    // The phrase was taught to the previous build, before it knew how
    // to index initials. Try the shortcut before reusing the full code.
    for k in b"CJ CHUANGJIE HELLO WORLD NIHAO MEIGUO2SJB SHENJINBING " {
        times.push(press(keys, *k)?);
    }
    let boundary = "你好";
    assert_eq!(
        read(edit).to_ascii_lowercase(),
        format!("{base}{boundary}创界创界hello world 你好🇺🇸神经病神经病")
    );
    println!(
        "UPDATED {ARCH} PID {} {old} -> {new} after {delay:?} idle, max timer dispatch {max_dispatch:?}, first key {:?}, exact mixed text and history passed",
        std::process::id(),
        times[0]
    );
    Ok(())
}
pub(super) struct Fixture {
    root: PathBuf,
    loader: HMODULE,
}

impl Fixture {
    pub(super) unsafe fn stage(root: &Path) -> Self {
        let project = Path::new(env!("CARGO_MANIFEST_DIR"));
        // Allow the same harness to compare two local release folders.
        let dist = std::env::args_os()
            .skip_while(|arg| arg != "--dist")
            .nth(1)
            .map(PathBuf::from)
            .unwrap_or_else(|| project.join("dist"));
        let name = format!("Rustype-{ARCH}.dll");
        let loader = root.join("host").join(&name);
        for d in ["host", "channel-v1", A, B, BAD] {
            fs::create_dir(root.join(d)).unwrap();
        }
        fs::copy(dist.join(&name), &loader).unwrap();
        fs::copy(dist.join("Rustype.dat"), root.join(A).join("Rustype.dat")).unwrap();
        fs::copy(
            dist.join(format!("RustypeEngine-{ARCH}.dll")),
            engine(root, A),
        )
        .unwrap();
        let debug = if usize::BITS == 64 {
            "target/debug"
        } else {
            "target/i686-pc-windows-msvc/debug"
        };
        fs::copy(project.join(debug).join("rustype.dll"), engine(root, B)).unwrap();
        // A valid Windows module of the right architecture, missing the engine API.
        fs::copy(&loader, engine(root, BAD)).unwrap();
        let module = LoadLibraryExW(
            wide(&loader).as_ptr(),
            null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        assert!(!module.is_null());
        let fixture = Self {
            root: root.to_owned(),
            loader: module,
        };
        fixture.publish(&format!("{BAD}\n{A}"));
        fixture
    }
    fn publish(&self, body: &str) {
        let channel = self.root.join("channel-v1");
        let tmp = channel.join("pending.tmp");
        fs::write(&tmp, body).unwrap();
        fs::rename(tmp, channel.join("current.txt")).unwrap();
    }
    pub(super) unsafe fn create(&self) -> Result<ITfTextInputProcessor> {
        type Factory =
            unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
        let export = GetProcAddress(self.loader, c"DllGetClassObject".as_ptr().cast()).unwrap();
        let get: Factory = std::mem::transmute(export);
        let mut p = null_mut();
        get(&CLSID, &IClassFactory::IID, &mut p).ok()?;
        IClassFactory::from_raw(p).CreateInstance(None)
    }
    unsafe fn loaded(&self, release: &str) -> bool {
        !GetModuleHandleW(wide(&engine(&self.root, release)).as_ptr()).is_null()
    }
    unsafe fn until(&self, release: &str, loaded: bool) {
        let start = Instant::now();
        while self.loaded(release) != loaded {
            assert!(
                start.elapsed() < Duration::from_secs(5),
                "timeout waiting for {release}, expected loaded={loaded}"
            );
            pump();
        }
    }
    pub(super) unsafe fn uninstall(&self, keys: &Keys) -> Result<()> {
        // Model a cached TSF service that Windows did not deactivate.
        press(keys, b'N')?;
        assert!(self.loaded(A) && popup_visible());
        fs::remove_file(self.root.join("channel-v1/current.txt")).unwrap();
        self.until(A, false);
        assert!(!popup_visible());
        assert!(
            !keys
                .TestKeyDown(WPARAM(b'N' as usize), LPARAM(1))?
                .as_bool()
        );
        println!("Uninstall closed the pending candidate and released the keyboard");
        Ok(())
    }
    pub(super) unsafe fn exercise(&self, keys: &Keys, edit: HWND) -> Result<()> {
        assert!(self.loaded(A) && !self.loaded(B) && !self.loaded(BAD));
        println!("Fallback to last good engine passed");
        let base = read(edit);
        for k in b"NIH" {
            press(keys, *k)?;
        }
        self.publish(B);
        self.until(B, true);
        for _ in 0..29 {
            pump();
        }
        assert!(
            self.loaded(A) && popup_visible(),
            "engine switched during Pinyin"
        );
        press(keys, b' ')?;
        self.until(A, false);
        assert_eq!(read(edit), format!("{base}你好"));
        for k in b"CHUANGJIE " {
            press(keys, *k)?;
        }
        assert_eq!(read(edit), format!("{base}你好创界"));
        println!("Live Pinyin update and learned phrase continuity passed");
        for k in b"HELL" {
            press(keys, *k)?;
        }
        self.publish(A);
        self.until(A, true);
        for _ in 0..29 {
            pump();
        }
        assert!(
            self.loaded(B) && !popup_visible(),
            "engine switched during English"
        );
        for k in b"O " {
            press(keys, *k)?;
        }
        self.until(B, false);
        assert!(read(edit).to_ascii_lowercase().ends_with("你好创界hello "));
        println!("Reverse update across an English word passed");
        self.publish(BAD);
        for _ in 0..24 {
            pump();
        }
        assert!(self.loaded(A) && !self.loaded(BAD));
        for k in b"MEIGUO2" {
            press(keys, *k)?;
        }
        assert!(read(edit).ends_with("🇺🇸"));
        println!("Incompatible update rejected without losing input");
        // Race an update with real, consecutive TSF calls.
        self.publish(B);
        let start = Instant::now();
        for _ in 0..5 {
            for k in b"HELLO WORLD NIHAO " {
                dispatch(keys, *k)?;
            }
        }
        let elapsed = start.elapsed();
        self.until(A, false);
        assert!(
            read(edit)
                .to_ascii_lowercase()
                .ends_with(&"hello world 你好".repeat(5))
        );
        println!("90 keys while staging in {elapsed:?}, no drops or duplicates");
        self.publish(A);
        self.until(B, false);
        assert!(self.loaded(A));
        // A held key can still have an outstanding KeyUp after its word
        // has committed. Do not switch until that event is delivered.
        for k in b"SHI" {
            press(keys, *k)?;
        }
        let space = WPARAM(b' ' as usize);
        assert!(keys.TestKeyDown(space, LPARAM(1))?.as_bool());
        assert!(keys.KeyDown(space, LPARAM(1))?.as_bool());
        self.publish(B);
        self.until(B, true);
        for _ in 0..28 {
            pump();
        }
        assert!(self.loaded(A));
        let up = LPARAM(0xc0000001u32 as isize);
        assert!(keys.TestKeyUp(space, up)?.as_bool());
        assert!(keys.KeyUp(space, up)?.as_bool());
        self.until(A, false);
        println!("Update waited for an outstanding key-up");
        self.publish(A);
        self.until(B, false);
        println!("Repeated updates passed inside PID {}", std::process::id());
        Ok(())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        unsafe {
            let export = GetProcAddress(self.loader, c"DllCanUnloadNow".as_ptr().cast()).unwrap();
            let can: unsafe extern "system" fn() -> HRESULT = std::mem::transmute(export);
            if can().0 == 0 {
                FreeLibrary(self.loader);
            }
        }
        for d in [A, B, BAD] {
            let _ = fs::remove_file(engine(&self.root, d));
            let _ = fs::remove_dir(self.root.join(d));
        }
        let _ = fs::remove_file(self.root.join("host").join(format!("Rustype-{ARCH}.dll")));
        let _ = fs::remove_file(self.root.join("channel-v1/current.txt"));
        for d in ["host", "channel-v1"] {
            let _ = fs::remove_dir(self.root.join(d));
        }
    }
}
