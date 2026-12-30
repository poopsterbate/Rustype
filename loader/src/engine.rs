//! Only load a matching architecture and ABI from the installation tree.
//! No registry lookup, PATH search or user-writable update configuration.
use crate::abi::*;
use std::{
    ffi::OsString,
    fs,
    io::Read,
    mem,
    os::windows::{
        ffi::{OsStrExt, OsStringExt},
        fs::MetadataExt,
    },
    path::{Path, PathBuf},
    ptr::{NonNull, null_mut},
};
use windows_sys::Win32::{
    Foundation::{FreeLibrary, HMODULE},
    Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT,
    System::LibraryLoader::*,
};

#[cfg(target_pointer_width = "64")]
const ENGINE: &str = "RustypeEngine-x64.dll";
#[cfg(target_pointer_width = "32")]
const ENGINE: &str = "RustypeEngine-x86.dll";

pub fn directory() -> Option<PathBuf> {
    let mut path = vec![0u16; 32768];
    let module = crate::module();
    if module.is_null() {
        return None;
    }
    let len = unsafe { GetModuleFileNameW(module, path.as_mut_ptr(), path.len() as u32) } as usize;
    if len == 0 || len >= path.len() {
        return None;
    }
    let file = PathBuf::from(OsString::from_wide(&path[..len]));
    let root = file.parent()?.parent()?;
    let channel = root.join("channel-v1");
    (root.is_absolute() && plain(root) && plain(&channel)).then_some(channel)
}
pub fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn plain(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|m| m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0)
}
fn valid(s: &str) -> bool {
    s.len() == 17 && s.starts_with('v') && s[1..].bytes().all(|x| x.is_ascii_hexdigit())
}
pub fn releases(dir: &Path) -> Option<Vec<String>> {
    let mut text = String::new();
    let file = dir.join("current.txt");
    if !plain(&file) {
        return None;
    }
    fs::File::open(file)
        .ok()?
        .take(128)
        .read_to_string(&mut text)
        .ok()?;
    let names: Vec<_> = text.lines().map(str::to_owned).collect();
    ((1..=2).contains(&names.len()) && names.iter().all(|n| valid(n))).then_some(names)
}

struct Library(HMODULE);
impl Drop for Library {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                FreeLibrary(self.0);
            }
        }
    }
}
struct Module {
    library: Library,
    api: NonNull<Api>,
}
impl Module {
    fn api(&self) -> &Api {
        unsafe { self.api.as_ref() }
    }
    fn load(dir: &Path, release: &str) -> Option<Self> {
        if !valid(release) {
            return None;
        }
        let folder = dir.parent()?.join(release);
        let file = folder.join(ENGINE);
        if !file.is_absolute() || !plain(&folder) || !plain(&file) {
            return None;
        }
        unsafe {
            let raw = LoadLibraryExW(
                wide(&file).as_ptr(),
                null_mut(),
                LOAD_LIBRARY_SEARCH_SYSTEM32,
            );
            if raw.is_null() {
                return None;
            }
            let library = Library(raw);
            let export = GetProcAddress(raw, EXPORT.as_ptr())?;
            let entry: Entry = mem::transmute(export);
            let api = NonNull::new(entry().cast_mut())?;
            if (*api.as_ptr()).version != ABI_V1
                || (*api.as_ptr()).size as usize != size_of::<Api>()
            {
                return None;
            }
            Some(Self { library, api })
        }
    }
}

pub struct Prepared {
    pub release: String,
    module: Option<Module>,
    warm: Handle,
}
// SAFETY: the V1 prepare contract transfers ownership of one Send-only
// engine. COM apartments and UI handles are created later by attach().
unsafe impl Send for Prepared {}

impl Prepared {
    pub fn load(dir: &Path, release: String) -> Option<Self> {
        let module = Module::load(dir, &release)?;
        let warm = unsafe { (module.api().prepare)() };
        if warm.is_null() {
            return None;
        }
        Some(Self {
            release,
            module: Some(module),
            warm,
        })
    }
    pub fn attach(mut self, tid: u32, updating: bool) -> Option<Active> {
        let module = self.module.take()?;
        let state = unsafe { (module.api().attach)(self.warm, tid, updating.into()) };
        if state.is_null() {
            return None;
        }
        Some(Active {
            release: mem::take(&mut self.release),
            module,
            state,
        })
    }
}
impl Drop for Prepared {
    fn drop(&mut self) {
        if let Some(m) = &self.module {
            unsafe {
                (m.api().discard)(self.warm);
            }
        }
    }
}

pub struct Active {
    pub release: String,
    module: Module,
    state: Handle,
}
impl Active {
    pub fn send(&self, op: u32, context: Handle, key: usize) -> i32 {
        unsafe { (self.module.api().event)(self.state, op, context, key) }
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        if unsafe { (self.module.api().close)(self.state) } == 0 {
            // A Windows-owned asynchronous callback still references this
            // image. Keep its module reference until process exit.
            self.module.library.0 = null_mut();
        }
    }
}

#[test]
fn reject_paths_in_marker() {
    assert!(valid("v0123456789ABCDEF"));
    for bad in [
        "",
        "v0123456789ABCDEG",
        "v0123456789ABCDE/",
        "..\\v123456789ABCD",
        "v0123456789ABCDEF.dll",
    ] {
        assert!(!valid(bad));
    }
}
