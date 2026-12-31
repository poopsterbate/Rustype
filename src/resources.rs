//! Immutable dictionary and artwork shared across processes. Tests and
//! standalone Rust consumers can still use a single self-contained binary.
include!(concat!(env!("OUT_DIR"), "/layout.rs"));

#[cfg(all(any(windows, target_os = "macos"), feature = "shared-data", not(test)))]
mod storage {
    use memmap2::Mmap;
    use std::sync::{Arc, Mutex, Weak};
    #[cfg(windows)]
    use std::{
        fs::OpenOptions,
        os::windows::{ffi::OsStringExt, fs::OpenOptionsExt},
        path::PathBuf,
    };
    #[cfg(windows)]
    use windows_sys::Win32::{
        Storage::FileSystem::FILE_SHARE_READ, System::LibraryLoader::GetModuleFileNameW,
    };

    #[derive(Clone)]
    pub struct Resources(Option<Arc<Mmap>>);

    #[cfg(windows)]
    fn file() -> Option<std::fs::File> {
        let mut path = [0u16; 32768];
        let n = unsafe {
            GetModuleFileNameW(crate::popup::module(), path.as_mut_ptr(), path.len() as u32)
        } as usize;
        if n == 0 || n == path.len() {
            return None;
        }
        let mut path = PathBuf::from(std::ffi::OsString::from_wide(&path[..n]));
        path.set_file_name("Rustype.dat");
        OpenOptions::new()
            .read(true)
            .share_mode(FILE_SHARE_READ)
            .open(path)
            .ok()
    }
    fn open(file: std::fs::File) -> Option<Mmap> {
        if file.metadata().ok()?.len() != super::LENGTH as u64 {
            return None;
        }
        // SAFETY: version folders are administrator-owned and immutable.
        // The installer always stages a new directory, never changes a live map.
        let map = unsafe { Mmap::map(&file).ok()? };
        (map[..8] == super::BUILD.to_le_bytes()).then_some(map)
    }
    static CACHE: Mutex<Weak<Mmap>> = Mutex::new(Weak::new());
    #[cfg(target_os = "macos")]
    impl Resources {
        // Pin the map for this dylib's lifetime. The installer can replace the
        // app bundle while an old controller is still composing a word.
        pub fn pin(path: &std::path::Path) -> Option<Self> {
            let map = Arc::new(open(std::fs::File::open(path).ok()?)?);
            let mut shared = CACHE.lock().unwrap_or_else(|e| e.into_inner());
            *shared = Arc::downgrade(&map);
            Some(Self(Some(map)))
        }
    }
    impl Default for Resources {
        fn default() -> Self {
            #[cfg(target_os = "macos")]
            return Self(CACHE.lock().unwrap_or_else(|e| e.into_inner()).upgrade());
            #[cfg(windows)]
            {
                let mut shared = CACHE.lock().unwrap_or_else(|e| e.into_inner());
                Self(shared.upgrade().or_else(|| {
                    let map = Arc::new(open(file()?)?);
                    *shared = Arc::downgrade(&map);
                    Some(map)
                }))
            }
        }
    }
    impl Resources {
        pub(super) fn bytes(&self) -> &[u8] {
            self.0.as_deref().map_or(&[], |m| &m[..])
        }
    }
}
#[cfg(not(all(any(windows, target_os = "macos"), feature = "shared-data", not(test))))]
mod storage {
    #[derive(Default, Clone)]
    pub struct Resources {}
    impl Resources {
        pub(super) fn bytes(&self) -> &[u8] {
            include_bytes!(concat!(env!("OUT_DIR"), "/Rustype.dat"))
        }
    }
}
pub use storage::Resources;
impl Resources {
    pub fn ready(&self) -> bool {
        self.bytes().len() == LENGTH && self.bytes()[..8] == BUILD.to_le_bytes()
    }
    pub fn dictionary(&self) -> (&[u8], &[u8]) {
        let data = self.bytes();
        (
            data.get(8..WORDS).unwrap_or(&[]),
            data.get(WORDS..SHORTCUTS).unwrap_or(&[]),
        )
    }
    pub fn shortcuts(&self) -> &[u8] {
        self.bytes().get(SHORTCUTS..ICONS).unwrap_or(&[])
    }
    pub fn icons(&self) -> &[u8] {
        self.bytes().get(ICONS..REFERENCES).unwrap_or(&[])
    }
    // Offsets point into the same read-only mapping as the main dictionary.
    // Compare bytes directly so unrelated definitions are never decoded.
    pub(crate) fn reference(&self, key: &str) -> Option<(&str, &str)> {
        let data = self.bytes();
        let offsets = data.get(REFERENCES..DEFINITIONS)?;
        let at = |i: usize| {
            DEFINITIONS + u32::from_le_bytes(offsets[4 * i..4 * i + 4].try_into().unwrap()) as usize
        };
        let (mut lo, mut hi) = (0, offsets.len() / 4 - 1);
        while lo < hi {
            let i = (lo + hi) / 2;
            let line = data.get(at(i)..at(i + 1).checked_sub(1)?)?;
            let n = line.iter().position(|&b| b == b'\t')?;
            match line[..n].cmp(key.as_bytes()) {
                std::cmp::Ordering::Less => lo = i + 1,
                std::cmp::Ordering::Greater => hi = i,
                std::cmp::Ordering::Equal => {
                    return std::str::from_utf8(&line[n + 1..]).ok()?.split_once('\t');
                }
            }
        }
        None
    }
}
