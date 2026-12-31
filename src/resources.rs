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
    // A named allocation keeps the dictionary in a single file-backed
    // segment even when the accessor is inlined across Rust codegen units.
    static DATA: [u8; super::LENGTH] = *include_bytes!(concat!(env!("OUT_DIR"), "/Rustype.dat"));
    #[derive(Default, Clone)]
    pub struct Resources {}
    impl Resources {
        pub(super) fn bytes(&self) -> &[u8] {
            &DATA
        }
    }
}
pub use storage::Resources;
impl Resources {
    pub fn ready(&self) -> bool {
        self.bytes().len() == LENGTH && self.bytes()[..8] == BUILD.to_le_bytes()
    }
    pub fn symbols(&self) -> &[u8] {
        self.bytes().get(8..DIRECTORY).unwrap_or_default()
    }
    pub fn dictionary(&self) -> (&[u8], &[u8]) {
        let data = self.bytes();
        (
            data.get(DIRECTORY..WORDS).unwrap_or(&[]),
            data.get(WORDS..SHORTCUTS).unwrap_or(&[]),
        )
    }
    pub fn shortcuts(&self) -> &[u8] {
        self.bytes().get(SHORTCUTS..CONTEXT).unwrap_or(&[])
    }
    pub fn context(&self) -> &[u8] {
        self.bytes().get(CONTEXT..ICONS).unwrap_or(&[])
    }
    #[cfg(any(windows, test))]
    pub fn icons(&self) -> &[u8] {
        #[cfg(all(
            test,
            any(
                all(target_os = "macos", feature = "shared-data"),
                all(target_os = "linux", feature = "ibus")
            )
        ))]
        {
            include_bytes!("../data/emoji.pngs")
        }
        #[cfg(not(all(
            test,
            any(
                all(target_os = "macos", feature = "shared-data"),
                all(target_os = "linux", feature = "ibus")
            )
        )))]
        {
            self.bytes().get(ICONS..REFERENCES).unwrap_or(&[])
        }
    }
    // The first key is the candidate text. Only decode the sound tokens
    // for matching words, checking the actual spelling for polyphones.
    pub(crate) fn reference(&self, word: &str, code: &str) -> Option<String> {
        let mut first = None;
        self.lookup(word, code, HINT_INDEX, HINT_RECORDS, |reading, _| {
            first = Some(reading);
            false
        });
        first
    }
    // Entries sharing a headword are adjacent. Pronunciation hints on the
    // typing path stop at the first match. Only a paused lookup walks the rest.
    pub(crate) fn visit<'a>(
        &'a self,
        word: &str,
        code: &str,
        take: impl FnMut(String, &'a str) -> bool,
    ) -> Option<()> {
        self.lookup(word, code, GLOSSARY_INDEX, DEFINITIONS, take)
    }
    fn lookup<'a>(
        &'a self,
        word: &str,
        code: &str,
        index: usize,
        records: usize,
        mut take: impl FnMut(String, &'a str) -> bool,
    ) -> Option<()> {
        let data = self.bytes();
        let offsets = data.get(index..records)?;
        let at = |i: usize| {
            records + u32::from_le_bytes(offsets[4 * i..4 * i + 4].try_into().unwrap()) as usize
        };
        let record = |i: usize| data.get(at(i)..at(i + 1));
        let count = offsets.len() / 4 - 1;
        let (mut lo, mut hi) = (0, count);
        while lo < hi {
            let i = (lo + hi) / 2;
            let line = record(i)?;
            if line[..line.iter().position(|&b| b == 0)?] < *word.as_bytes() {
                lo = i + 1
            } else {
                hi = i
            }
        }
        'reading: for i in lo..count {
            let Some(line) = record(i)?
                .strip_prefix(word.as_bytes())
                .and_then(|s| s.strip_prefix(&[0]))
            else {
                break;
            };
            let (&n, tail) = line.split_first()?;
            let (tokens, meaning) = tail.split_at_checked(n as usize * 2)?;
            let mut remaining = code.as_bytes();
            let mut tones = String::with_capacity(7 * n as usize);
            for token in tokens.as_chunks::<2>().0 {
                let pos = REFERENCES + u16::from_le_bytes(*token) as usize;
                let entry = data.get(pos..HINT_INDEX)?;
                let (plain, rest) = entry[2..].split_at_checked(entry[0] as usize)?;
                if !code.is_empty() {
                    let Some(rest) = remaining.strip_prefix(plain) else {
                        continue 'reading;
                    };
                    remaining = rest;
                }
                if !tones.is_empty() {
                    tones.push(' ');
                }
                tones.push_str(std::str::from_utf8(rest.get(..entry[1] as usize)?).ok()?);
            }
            if remaining.is_empty() && !take(tones, std::str::from_utf8(meaning).ok()?) {
                break;
            }
        }
        Some(())
    }
}

#[test]
fn compact_glossary_matches_source() {
    let resources = Resources::default();
    let mut rows = include_str!("../data/glossary.tsv").lines().peekable();
    while let Some(row) = rows.peek() {
        let (key, _) = row.split_once('\t').unwrap();
        let word = if key.is_ascii() {
            key
        } else {
            key.trim_end_matches(|c: char| c.is_ascii())
        };
        let code = &key[word.len()..];
        let mut count = 0;
        resources
            .visit(word, code, |reading, meaning| {
                let record = rows.next().unwrap();
                assert_eq!(record, format!("{key}\t{reading}\t{meaning}"));
                count += 1;
                true
            })
            .unwrap();
        assert!(count > 0 && count <= 5, "{key}");
    }
}
