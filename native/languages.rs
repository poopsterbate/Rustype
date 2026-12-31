//! Flat, bounded, UTF-8 data packs. Never load a library, run a script or
//! accept a path, executable, URL or preference key from a downloaded file.
#![allow(dead_code)]
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
    sync::{Mutex, OnceLock},
};
pub const MAX: usize = 32;
const LIMIT: usize = 2 * 1024 * 1024;
#[cfg(target_os = "linux")]
pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            home.is_absolute().then(|| home.join(".local/share"))
        })
        .map(|base| base.join("rustype"))
}
#[cfg(target_os = "linux")]
pub fn folder() -> Option<PathBuf> {
    Some(data_dir()?.join("languages"))
}
#[cfg(not(target_os = "linux"))]
pub fn folder() -> Option<PathBuf> {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    #[cfg(not(windows))]
    let base = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support");
    base.is_absolute().then(|| base.join("Rustype/Languages"))
}
fn valid_id(id: &str) -> bool {
    id.len() == 2 && !matches!(id, "en" | "zh") && id.bytes().all(|b| b.is_ascii_lowercase())
}
fn index(id: &str) -> usize {
    usize::from(id.as_bytes()[0] - b'a') * 26 + usize::from(id.as_bytes()[1] - b'a')
}
#[derive(Debug, Clone, Copy)]
pub struct Info {
    pub id: &'static str,
    pub name: &'static str,
    pub ordinal: usize,
}
impl Info {
    pub fn key(self) -> String {
        format!("Pack.{}", self.id)
    }
    pub fn mode(self) -> i32 {
        4 + self.ordinal as i32
    }
    pub fn data(self) -> Option<String> {
        let s = load(self.id)?;
        let (id, name) = header(&s)?;
        (id == self.id && name == self.name).then_some(s)
    }
}
fn load(id: &str) -> Option<String> {
    let file = folder()?.join(format!("{id}.rtlang"));
    if !fs::symlink_metadata(&file).ok()?.is_file() {
        return None;
    }
    let mut s = String::new();
    fs::File::open(file)
        .ok()?
        .take(LIMIT as u64 + 1)
        .read_to_string(&mut s)
        .ok()?;
    (s.len() <= LIMIT).then_some(s)
}
fn clean(s: &str, max: usize) -> bool {
    !s.is_empty()
        && s.len() <= max
        && !s
            .chars()
            .any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}
pub fn header(s: &str) -> Option<(&str, &str)> {
    let (id, name) = s
        .lines()
        .next()?
        .strip_prefix("Rustype language 1\t")?
        .split_once('\t')?;
    (valid_id(id)
        && clean(name, 60)
        && name.chars().count() <= 20
        && name
            .chars()
            .all(|c| c.is_alphabetic() || matches!(c, ' ' | '-')))
    .then_some((id, name))
}
fn discover() -> Vec<Info> {
    let mut list = Vec::new();
    let Some(dir) = folder().and_then(|p| fs::read_dir(p).ok()) else {
        return list;
    };
    static NAMES: [OnceLock<(String, String)>; 676] = [const { OnceLock::new() }; 676];
    for entry in dir.flatten() {
        let file = entry.file_name();
        let Some(id) = file
            .to_str()
            .and_then(|s| s.strip_suffix(".rtlang"))
            .filter(|s| valid_id(s))
        else {
            continue;
        };
        let Some(s) = load(id) else { continue };
        let Some((code, name)) = header(&s) else {
            continue;
        };
        if id != code {
            continue;
        }
        let ordinal = index(id);
        let (id, name) = NAMES[ordinal].get_or_init(|| (id.to_owned(), name.to_owned()));
        list.push(Info { id, name, ordinal });
        if list.len() == MAX {
            break;
        }
    }
    list.sort_unstable_by_key(|p| p.ordinal);
    list
}
static LIST: Mutex<Option<Vec<Info>>> = Mutex::new(None);
pub fn installed() -> Vec<Info> {
    LIST.lock().unwrap().get_or_insert_with(discover).clone()
}
pub fn refresh() {
    *LIST.lock().unwrap() = None;
}
pub struct Data {
    pub letters: Vec<(char, char, char)>,
    pub words: String,
    pub offsets: [usize; 677],
    pub glossary: String,
}
pub fn parse(s: &str) -> Option<Data> {
    header(s)?;
    if s.len() > LIMIT {
        return None;
    }
    let mut words = String::new();
    let mut letters = Vec::new();
    let mut glossary = String::new();
    let mut offsets = [0; 677];
    let mut next = 0;
    let (mut entries, mut meanings, mut labels) = (0, 0, 0);
    for line in s.lines().skip(1) {
        if line.len() > 2048 {
            return None;
        }
        let (tag, body) = line.split_once('\t')?;
        match tag {
            "L" => {
                let (pair, fold) = body.split_once('\t')?;
                let mut cs = pair.chars();
                let (a, b) = (cs.next()?, cs.next()?);
                if cs.next().is_some()
                    || !a.is_alphabetic()
                    || !b.is_alphabetic()
                    || fold.len() != 1
                    || !fold.as_bytes()[0].is_ascii_lowercase()
                    || letters.len() >= 96
                {
                    return None;
                }
                letters.push((a, b, fold.as_bytes()[0] as char));
            }
            "U" => {
                let (key, value) = body.split_once('\t')?;
                labels += 1;
                if labels > 1500 || !clean(key, 800) || !clean(value, 1200) {
                    return None;
                }
            }
            "W" | "G" => {
                let (key, tail) = body.split_once('\t')?;
                let word = tail.split('\t').next()?;
                if !(2..=32).contains(&key.len())
                    || !key.bytes().all(|b| b.is_ascii_lowercase())
                    || word.chars().count() != key.len()
                    || !word.chars().all(char::is_alphabetic)
                {
                    return None;
                }
                if tag == "G" {
                    let (zh, reading) = tail.split_once('\t')?.1.split_once('\t')?;
                    meanings += 1;
                    if meanings > 5000
                        || zh.is_empty()
                        || zh.chars().count() > 16
                        || !zh.chars().all(|c| matches!(c, '㐀'..='鿿'))
                        || !clean(reading, 128)
                        || !reading.chars().all(|c| c.is_alphabetic() || c == ' ')
                    {
                        return None;
                    }
                    glossary.push_str(body);
                    glossary.push('\n');
                } else {
                    let bucket = index(&key[..2]);
                    if tail != word || bucket + 1 < next {
                        return None;
                    }
                    while next <= bucket {
                        offsets[next] = words.len();
                        next += 1
                    }
                    words.push_str(body);
                    words.push('\n');
                    entries += 1;
                }
            }
            _ => return None,
        }
    }
    offsets[next..].fill(words.len());
    (entries > 0).then_some(Data {
        letters,
        words,
        offsets,
        glossary,
    })
}

pub fn repository(url: &str) -> Option<String> {
    let s = url.trim().trim_end_matches('/');
    let full = s.strip_prefix("https://github.com/").unwrap_or(s);
    let (owner, repo) = full.strip_suffix(".git").unwrap_or(full).split_once('/')?;
    if owner.is_empty()
        || owner.len() > 39
        || repo.is_empty()
        || repo.len() > 100
        || matches!(repo, "." | "..")
        || !owner
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        || !repo
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        return None;
    }
    Some(format!(
        "https://github.com/{owner}/{repo}/releases/latest/download/Rustype.rtlang"
    ))
}
fn invalid() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

pub fn download(repo: &str) -> io::Result<String> {
    use std::process::{Command, Stdio};
    let url = repository(repo).ok_or_else(invalid)?;
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut path = [0u16; 32768];
        let n = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                path.as_mut_ptr(),
                path.len() as _,
            )
        } as usize;
        if n == 0 || n >= path.len() {
            return Err(invalid());
        }
        let mut c = Command::new(
            PathBuf::from(String::from_utf16(&path[..n]).map_err(|_| invalid())?).join("curl.exe"),
        );
        c.creation_flags(0x08000000);
        c
    };
    #[cfg(not(windows))]
    let mut cmd = Command::new("/usr/bin/curl");
    let mut child = cmd
        .args([
            "--disable",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--fail",
            "--silent",
            "--location",
            "--max-redirs",
            "4",
            "--max-time",
            "30",
            "--max-filesize",
            &LIMIT.to_string(),
            &url,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let result = child
        .stdout
        .take()
        .unwrap()
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes);
    if !child.wait()?.success() || result? > LIMIT {
        return Err(invalid());
    }
    let s = String::from_utf8(bytes).map_err(|_| invalid())?;
    parse(&s).ok_or_else(invalid)?;
    Ok(s)
}
pub fn install(s: &str) -> io::Result<String> {
    let (id, _) = header(s).ok_or_else(invalid)?;
    if installed().len() >= MAX || parse(s).is_none() {
        return Err(invalid());
    }
    let dir = folder().ok_or_else(invalid)?;
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{id}.rtlang"));
    let mut file = fs::File::create_new(&path)?;
    if let Err(e) = file.write_all(s.as_bytes()).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(e);
    }
    refresh();
    Ok(id.to_owned())
}
pub fn remove(id: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(invalid());
    }
    fs::remove_file(folder().ok_or_else(invalid)?.join(format!("{id}.rtlang")))?;
    refresh();
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restricted_urls_and_data_only() {
        assert_eq!(
            repository("https://github.com/example/dict.git/"),
            repository("example/dict")
        );
        for s in [
            "http://github.com/a/b",
            "https://other.com/a/b",
            "a/..",
            "a/b/c",
            "a/b?x=1",
            "a/b#test",
            "a/b;c",
        ] {
            assert!(repository(s).is_none());
        }
        let sample = "Rustype language 1\txx\tExample\nW\tcafe\tcafé\n";
        assert!(parse(sample).is_some());
        for line in ["run\tapp", "U\tx\tbad\0", "W\taa\taa", "W\ta\tA", "L\tx\ta"] {
            assert!(parse(&format!("{sample}{line}")).is_none())
        }
        assert!(parse(&sample.replace("xx", "..")).is_none());
    }
}
/// Run as a separate test process with a throwaway profile.
#[cfg(test)]
#[test]
fn repository_round_trip() {
    let Ok(repo) = std::env::var("RUSTYPE_TEST_REPOSITORY") else {
        return;
    };
    let root = folder().unwrap();
    assert!(
        root.ancestors()
            .any(|p| p.ends_with("rustype-test-profile"))
    );
    assert!(installed().is_empty());
    let data = download(&repo).expect("download and validate latest stable pack");
    let id = install(&data).unwrap();
    assert!(install(&data).is_err());
    let packs = installed();
    assert_eq!(packs.len(), 1);
    assert_eq!(packs[0].data().unwrap(), data);
    assert_eq!(packs[0].id, id);
    assert!(remove("../").is_err());
    remove(&id).unwrap();
    assert!(installed().is_empty());
}
