#![cfg(windows)]
pub mod crypto;
pub mod profile;
pub mod release;
pub mod tip;
mod transport;

use std::{io, path::PathBuf, ptr::null_mut};
use windows_sys::Win32::{
    System::{Com::CoTaskMemFree, SystemInformation::GetSystemDirectoryW},
    UI::Shell::*,
};

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn require(ok: bool, message: &'static str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, message))
    }
}
pub fn folder(id: &windows_sys::core::GUID) -> io::Result<PathBuf> {
    unsafe {
        let mut p = null_mut();
        if SHGetKnownFolderPath(id, 0, null_mut(), &mut p) < 0 {
            return Err(io::ErrorKind::NotFound.into());
        }
        let mut n = 0;
        while *p.add(n) != 0 {
            n += 1
        }
        let name = String::from_utf16(std::slice::from_raw_parts(p, n));
        CoTaskMemFree(p.cast());
        Ok(PathBuf::from(name.map_err(io::Error::other)?))
    }
}
pub fn root() -> io::Result<PathBuf> {
    Ok(folder(&FOLDERID_ProgramFiles)?.join("Rustype"))
}
pub fn system() -> io::Result<PathBuf> {
    let mut buf = [0; 32768];
    let n = unsafe { GetSystemDirectoryW(buf.as_mut_ptr(), buf.len() as _) } as usize;
    require(
        n > 0 && n < buf.len(),
        "Windows system directory unavailable",
    )?;
    Ok(String::from_utf16(&buf[..n])
        .map_err(io::Error::other)?
        .into())
}

pub fn elevate(path: &std::path::Path, args: &str) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::{
        Win32::{Foundation::CloseHandle, System::Threading::*},
        core::w,
    };
    let exe: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    let dir: Vec<_> = system()?.as_os_str().encode_wide().chain([0]).collect();
    let params = wide(args);
    unsafe {
        let mut req: SHELLEXECUTEINFOW = std::mem::zeroed();
        req.cbSize = size_of_val(&req) as _;
        req.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
        req.lpVerb = w!("runas");
        req.lpFile = exe.as_ptr();
        req.lpParameters = params.as_ptr();
        req.lpDirectory = dir.as_ptr();
        check(ShellExecuteExW(&mut req))?;
        let mut status = 1;
        WaitForSingleObject(req.hProcess, INFINITE);
        GetExitCodeProcess(req.hProcess, &mut status);
        CloseHandle(req.hProcess);
        require(
            status == 0,
            "Setup did not finish. Check Windows permissions and try again.",
        )
    }
}

pub fn current_user_sid() -> io::Result<String> {
    use windows::core::PCWSTR;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, LocalFree},
        Security::{Authorization::ConvertSidToStringSidW, *},
        System::Threading::{GetCurrentProcess, OpenProcessToken},
    };
    unsafe {
        let mut token = null_mut();
        check(OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_QUERY,
            &mut token,
        ))?;
        let mut buf = [0usize; 128];
        let result = check(GetTokenInformation(
            token,
            TokenUser,
            buf.as_mut_ptr().cast(),
            size_of_val(&buf) as _,
            &mut 0,
        ));
        CloseHandle(token);
        result?;
        let mut p = null_mut();
        check(ConvertSidToStringSidW(
            (*buf.as_ptr().cast::<TOKEN_USER>()).User.Sid,
            &mut p,
        ))?;
        let text = PCWSTR(p).to_string();
        LocalFree(p.cast());
        text.map_err(io::Error::other)
    }
}
