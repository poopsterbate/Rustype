//! Run only from the administrator-owned extraction directory or the installed helper.
//! Keep content-addressed loader and engine pairs separate from replaceable desktop files.
use crate::registration::*;
use rustype_desktop::{check, crypto::digest, require, root, tip, wide};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    ptr::null,
};
use windows_sys::Win32::{
    Storage::FileSystem::*, System::Com::CoCreateGuid, UI::Shell::IsUserAnAdmin,
};
const ARCHES: [&str; 2] = ["x86", "x64"];
const LOADERS: &[&str] = &["Rustype-x64.dll", "Rustype-x86.dll", "Rustype.ico"];
const ENGINES: &[&str] = &[
    "RustypeEngine-x64.dll",
    "RustypeEngine-x86.dll",
    "Rustype.dat",
    "LICENSE",
    "NOTICE.txt",
    "PRIVACY.md",
    "ENGLISH.md",
    "CC-BY-SA-4.0.txt",
    "EMOJI.md",
    "UNICODE-LICENSE.txt",
    "TWEMOJI-LICENSE.txt",
];
const MAINT: &str = "RustypeMaintenance.exe";
const SETTINGS: &str = "RustypeSettings.exe";

pub fn checked(path: &Path) -> io::Result<bool> {
    match path.symlink_metadata() {
        Ok(m) => {
            require(
                m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0,
                "Unexpected reparse point",
            )?;
            Ok(true)
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}
fn directory(p: &Path) -> io::Result<()> {
    if !checked(p)? {
        fs::create_dir(p)?
    }
    require(p.is_dir(), "Expected a directory")
}
fn label(path: &Path) -> &str {
    path.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
}
fn tagged(s: &str, kind: char) -> bool {
    s.strip_prefix(kind)
        .is_some_and(|v| v.len() == 16 && v.bytes().all(|c| c.is_ascii_hexdigit()))
}
pub fn version_dir(p: &Path) -> bool {
    tagged(label(p), 'h') || tagged(label(p), 'v')
}
fn uid() -> io::Result<String> {
    let mut guid = windows_sys::core::GUID::default();
    require(
        unsafe { CoCreateGuid(&mut guid) } >= 0,
        "GUID generation failed",
    )?;
    Ok(format!(
        "{:08x}{:04x}{:04x}{:016x}",
        guid.data1,
        guid.data2,
        guid.data3,
        u64::from_be_bytes(guid.data4)
    ))
}
fn hash(path: &Path) -> io::Result<String> {
    checked(path)?;
    digest(File::open(path)?)
}
fn build(source: &Path, kind: char, prefix: &str) -> io::Result<String> {
    let short =
        |arch: &str| hash(&source.join(format!("{prefix}-{arch}.dll"))).map(|s| s[..8].to_string());
    Ok(format!("{kind}{}{}", short("x64")?, short("x86")?))
}
fn copy(src: &Path, dest: &Path, name: &str, replace: bool) -> io::Result<()> {
    let source = src.join(name);
    let target = dest.join(name);
    let expected = hash(&source)?;
    let exists = checked(&target)?;
    if exists {
        if hash(&target)? == expected {
            return Ok(());
        }
        require(replace, "Installed content does not match this release")?;
    }
    let tmp = dest.join(format!("{}.tmp", uid()?));
    let old = dest.join(format!("{}.old", uid()?));
    let result = (|| {
        let mut file = File::create_new(&tmp)?;
        io::copy(&mut File::open(&source)?, &mut file)?;
        file.sync_all()?;
        drop(file);
        require(hash(&tmp)? == expected, "File verification failed")?;
        if exists {
            fs::rename(&target, &old)?
        }
        if let Err(e) = fs::rename(&tmp, &target) {
            if exists {
                fs::rename(old, target)?
            }
            return Err(e);
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}
fn marker(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = format!("{}.tmp", uid()?);
    let file = dir.join(&name);
    let result = (|| {
        let mut temp = File::create_new(&file)?;
        temp.write_all(bytes)?;
        temp.sync_all()?;
        drop(temp);
        commit_marker(dir, &name)
    })();
    let _ = fs::remove_file(file);
    result
}
fn next_marker(current: &str, next: &str) -> String {
    match current.lines().next() {
        Some(last) if tagged(last, 'v') && last != next => format!("{next}\r\n{last}"),
        _ => next.to_string(),
    }
}
fn retire(root: &Path, path: &Path) -> io::Result<()> {
    if !checked(path)? {
        return Ok(());
    }
    if fs::remove_file(path).is_ok() {
        return Ok(());
    }
    let old = root.join(format!("retired-{}.old", uid()?));
    fs::rename(path, &old)?;
    unsafe {
        check(MoveFileExW(
            wide(&old.to_string_lossy()).as_ptr(),
            null(),
            MOVEFILE_DELAY_UNTIL_REBOOT,
        ))
    }
}
fn cleanup(root: &Path, keep: &str, previous: &[Option<PathBuf>], remove: bool) -> io::Result<()> {
    for item in fs::read_dir(root)? {
        let path = item?.path();
        let name = label(&path);
        if name
            .strip_suffix(".old")
            .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
            && path.is_file()
        {
            let _ = retire(root, &path);
            continue;
        }
        if !version_dir(&path)
            || keep.lines().any(|k| k == name)
            || !checked(&path)?
            || !path.is_dir()
        {
            continue;
        }
        if remove {
            for file in LOADERS.iter().chain(ENGINES) {
                retire(root, &path.join(file))?
            }
        } else {
            if !name.starts_with('v') || previous.iter().flatten().any(|p| p.starts_with(&path)) {
                continue;
            }
            // Keep directories with unrecognized files or in-use modules intact.
            let files = fs::read_dir(&path)?
                .map(|e| Ok(e?.path()))
                .collect::<io::Result<Vec<_>>>()?;
            if files.iter().any(|f| {
                (!ENGINES.contains(&label(f)) && !LOADERS.contains(&label(f)))
                    || !matches!(checked(f), Ok(true))
                    || !f.is_file()
            }) {
                continue;
            }
            let prefix = if path.join(LOADERS[0]).exists() {
                "Rustype"
            } else {
                "RustypeEngine"
            };
            if build(&path, 'v', prefix).as_deref().ok() != Some(name) {
                continue;
            }
            if files.iter().any(|f| {
                OpenOptions::new()
                    .read(true)
                    .write(true)
                    .share_mode(0)
                    .open(f)
                    .is_err()
            }) {
                continue;
            }
            for f in files {
                fs::remove_file(f)?
            }
        }
        let _ = fs::remove_dir(path);
    }
    Ok(())
}
pub fn run(remove: bool) -> io::Result<()> {
    require(
        unsafe { IsUserAnAdmin() } != 0,
        "An administrator is required",
    )?;
    let root = root()?;
    let channel = root.join("channel-v1");
    let current = channel.join("current.txt");
    let exe = std::env::current_exe()?;
    let source = exe.parent().ok_or(io::ErrorKind::InvalidInput)?;
    let stage = source.parent() == Some(&root)
        && label(source)
            .strip_prefix("setup-")
            .is_some_and(|pid| pid.parse::<u32>().is_ok());
    require(
        label(&exe) == MAINT && if remove { source == root } else { stage },
        "Unexpected setup location",
    )?;
    for p in [&root, &channel, &current, source] {
        checked(p)?;
    }
    let previous = [registered(&root, "x86")?, registered(&root, "x64")?];
    if remove {
        let _ = tip::detach();
        if previous.iter().any(Option::is_some) {
            let _ = tip::rustype(true);
        }
        for (i, arch) in ARCHES.iter().enumerate() {
            if let Some(path) = &previous[i] {
                register(arch, path, true)?
            }
        }
        desktop(&root, true)?;
        for path in [root.join(SETTINGS), root.join("Setup.ps1"), current] {
            retire(&root, &path)?
        }
        let _ = fs::remove_dir(channel);
        cleanup(&root, "", &[], true)?;
        retire(&root, &exe)?;
        let _ = fs::remove_dir(root);
        return Ok(());
    }
    let loader = root.join(build(source, 'h', "Rustype")?);
    let engine = build(source, 'v', "RustypeEngine")?;
    for (dir, files) in [(&loader, LOADERS), (&root.join(&engine), ENGINES)] {
        directory(dir)?;
        for file in files {
            copy(source, dir, file, false)?
        }
    }
    directory(&channel)?;
    let old = if current.exists() {
        fs::read_to_string(&current)?
    } else {
        String::new()
    };
    let changed = old.lines().next() != Some(engine.as_str());
    let next = if changed {
        next_marker(&old, &engine)
    } else {
        old.clone()
    };
    if changed {
        marker(&channel, next.as_bytes())?
    }
    let mut attempted = Vec::new();
    let result = (|| {
        for (i, arch) in ARCHES.iter().enumerate() {
            let dll = loader.join(format!("Rustype-{arch}.dll"));
            if previous[i].as_ref() == Some(&dll) {
                continue;
            }
            attempted.push((i, dll.clone()));
            register(arch, &dll, false)?;
            require(
                registered(&root, arch)? == Some(dll),
                "Missing loader registration",
            )?;
        }
        if !attempted.is_empty() {
            require(tip::rustype(false), "Could not enable Rustype")?
        }
        for file in [MAINT, SETTINGS] {
            copy(source, &root, file, true)?
        }
        desktop(&root, false)
    })();
    if let Err(e) = result {
        if changed {
            if old.is_empty() {
                let _ = fs::remove_file(&current);
            } else {
                let _ = marker(&channel, old.as_bytes());
            }
        }
        for (i, dll) in attempted {
            let _ = register(
                ARCHES[i],
                previous[i].as_ref().unwrap_or(&dll),
                previous[i].is_none(),
            );
        }
        return Err(e);
    }
    let _ = retire(&root, &root.join("Setup.ps1"));
    let _ = cleanup(&root, &next, &previous, false);
    Ok(())
}
#[test]
fn marker_history() {
    let new = "v1234567812345678";
    let old = "v0123456789ABCDEF";
    for invalid in ["", "v123", "h1234567812345678", "../v1234567812345678"] {
        assert_eq!(next_marker(invalid, new), new)
    }
    assert_eq!(
        next_marker(&format!("{old}\r\nvAAAAAAAAAAAAAAAA"), new),
        format!("{new}\r\n{old}")
    );
}
fn commit_marker(channel: &std::path::Path, name: &str) -> io::Result<()> {
    let src = wide(&channel.join(name).to_string_lossy());
    let dest = wide(&channel.join("current.txt").to_string_lossy());
    unsafe {
        check(MoveFileExW(
            src.as_ptr(),
            dest.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        ))
    }
}
#[test]
fn marker_replacement() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("rustype-marker-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let destination = dir.join("current.txt");
    for contents in [
        "v1234567812345678",
        "v89ABCDEF89ABCDEF\r\nv1234567812345678",
    ] {
        fs::write(dir.join("test.tmp"), contents).unwrap();
        commit_marker(&dir, "test.tmp").unwrap();
        assert!(!dir.join("test.tmp").exists());
        assert_eq!(fs::read_to_string(&destination).unwrap(), contents);
    }
    fs::remove_file(destination).unwrap();
    fs::remove_dir(dir).unwrap();
}
