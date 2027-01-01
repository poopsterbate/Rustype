//! Restricted operations used by Setup.ps1. No caller-supplied directories
//! or reusable installation paths are accepted for deferred deletion.
use rustype_desktop::{check, require, root, tip, wide};
use std::{io, ptr::null};
use windows_sys::Win32::Storage::FileSystem::*;

fn guid(s: &str, prefix: &str, suffix: &str) -> bool {
    s.strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(suffix))
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}
pub fn run(args: &[&str]) -> io::Result<()> {
    match args {
        ["--detach"] => tip::detach().map_err(io::Error::other),
        ["--enable-tip"] | ["--disable-tip"] => require(
            tip::rustype(args[0] == "--disable-tip"),
            "Could not change input profile",
        ),
        ["--commit-marker", name] if guid(name, "", ".tmp") => {
            commit_marker(&root()?.join("channel-v1"), name)
        }
        ["--retire", name] if guid(name, "retired-", ".old") => {
            let file = wide(&root()?.join(name).to_string_lossy());
            unsafe {
                check(MoveFileExW(
                    file.as_ptr(),
                    null(),
                    MOVEFILE_DELAY_UNTIL_REBOOT,
                ))
            }
        }
        _ => Err(io::ErrorKind::InvalidInput.into()),
    }
}
#[test]
fn only_temporary_files() {
    assert!(guid(
        "retired-12345678123456781234567812345678.old",
        "retired-",
        ".old"
    ));
    for bad in [
        "current.txt",
        "../12345678123456781234567812345678.tmp",
        "retired-RustypeSetup.exe.old",
    ] {
        assert!(!guid(bad, "", ".tmp") && !guid(bad, "retired-", ".old"))
    }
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
