//! Decode one bounded system LZMS stream at a time. Only the fixed manifest
//! below can supply a filename. Verify each length and CRC before staging.
use std::{
    fs, io,
    os::windows::{fs::MetadataExt, process::CommandExt},
    path::PathBuf,
    process::Command,
    ptr::null_mut,
};
use windows_sys::Win32::Storage::Compression::*;
use windows_sys::{
    Win32::{
        Foundation::*,
        System::{Com::*, LibraryLoader::*, Threading::*},
        UI::Shell::*,
    },
    core::w,
};

#[path = "files.rs"]
mod files;
use files::FILES;
pub fn payload() -> Option<&'static [u8]> {
    unsafe {
        let res = FindResourceW(null_mut(), 102usize as _, 10usize as _);
        if res.is_null() {
            return None;
        }
        let size = SizeofResource(null_mut(), res) as usize;
        let ptr = LockResource(LoadResource(null_mut(), res));
        if size == 0 || ptr.is_null() {
            return None;
        }
        Some(std::slice::from_raw_parts(ptr.cast(), size))
    }
}
fn bad() -> io::Error {
    io::Error::from(io::ErrorKind::InvalidData)
}
pub fn unpack(
    payload: &[u8],
    mut write: impl FnMut(&str, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    let mut bytes = payload.strip_prefix(b"RTPK1").ok_or_else(bad)?;
    for &name in FILES {
        let entry = bytes.strip_prefix(name.as_bytes()).ok_or_else(bad)?;
        let header = entry.get(..12).ok_or_else(bad)?;
        let number = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        let size = number(0) as usize;
        let end = 12 + number(4) as usize;
        if !(1..=64 << 20).contains(&size) {
            return Err(bad());
        }
        let encoded = entry.get(12..end).ok_or_else(bad)?;
        let mut decoded = vec![0u8; size];
        unsafe {
            let mut h = null_mut();
            let mut n = 0;
            if CreateDecompressor(COMPRESS_ALGORITHM_LZMS, std::ptr::null(), &mut h) == 0 {
                return Err(io::Error::last_os_error());
            }
            let ok = Decompress(
                h,
                encoded.as_ptr().cast(),
                encoded.len(),
                decoded.as_mut_ptr().cast(),
                size,
                &mut n,
            );
            CloseDecompressor(h);
            if ok == 0 || n != size || crc32fast::hash(&decoded) != number(8) {
                return Err(bad());
            }
        }
        write(name, &decoded)?;
        bytes = &entry[end..];
    }
    if !bytes.is_empty() {
        return Err(bad());
    }
    Ok(())
}
pub fn root() -> io::Result<PathBuf> {
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(&FOLDERID_ProgramFiles, 0, null_mut(), &mut p) < 0 {
            return Err(bad());
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1
        }
        let path = String::from_utf16(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p.cast());
        Ok(PathBuf::from(path.map_err(|_| bad())?).join("Rustype"))
    }
}
pub fn install() -> io::Result<()> {
    use std::io::Write;
    if unsafe { IsUserAnAdmin() } == 0 {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    struct Guard(HANDLE);
    impl Drop for Guard {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
    let guard = Guard(unsafe { CreateMutexW(std::ptr::null(), 0, w!("Local\\Rustype.Setup.1")) });
    if guard.0.is_null() || unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let root = root()?;
    fs::create_dir_all(&root)?;
    if fs::symlink_metadata(&root)?.file_attributes() & 0x400 != 0 {
        return Err(bad());
    }
    let stage = root.join(format!("setup-{}", std::process::id()));
    fs::create_dir(&stage)?;
    let result = (|| {
        unpack(payload().ok_or_else(bad)?, |name, bytes| {
            fs::File::create_new(stage.join(name))?.write_all(bytes)
        })?;
        let mut system = [0u16; 32768];
        let n = unsafe {
            windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW(
                system.as_mut_ptr(),
                system.len() as _,
            )
        } as usize;
        if n == 0 || n >= system.len() {
            return Err(bad());
        }
        let ps = PathBuf::from(String::from_utf16(&system[..n]).map_err(|_| bad())?)
            .join(r"WindowsPowerShell\v1.0");
        let status = Command::new(ps.join("powershell.exe"))
            .current_dir(&stage)
            .env("PSModulePath", ps.join("Modules"))
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-File",
            ])
            .arg(stage.join("Setup.ps1"))
            .creation_flags(CREATE_NO_WINDOW)
            .status()?;
        if !status.success() {
            return Err(io::Error::other("Windows registration failed."));
        }
        Ok(())
    })();
    for name in FILES {
        let _ = fs::remove_file(stage.join(name));
    }
    let _ = fs::remove_dir(stage);
    result
}
pub fn elevate() -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    let exe: Vec<_> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    unsafe {
        if IsUserAnAdmin() != 0 {
            return install();
        }
        let mut req: SHELLEXECUTEINFOW = std::mem::zeroed();
        req.cbSize = std::mem::size_of_val(&req) as _;
        req.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        req.lpVerb = w!("runas");
        req.lpFile = exe.as_ptr();
        req.lpParameters = w!("--quiet");
        if ShellExecuteExW(&mut req) == 0 {
            return Err(io::Error::last_os_error());
        }
        let mut status = 1;
        WaitForSingleObject(req.hProcess, INFINITE);
        GetExitCodeProcess(req.hProcess, &mut status);
        CloseHandle(req.hProcess);
        if status != 0 {
            return Err(bad());
        }
    }
    Ok(())
}
#[test]
fn rejects_invalid_archive() {
    for n in [0, 4, 30, 300] {
        assert!(unpack(&vec![0; n], |_, _| panic!()).is_err())
    }
}
