//! Windows-owned state. Only register the fixed loader paths and the installing user's task.
use crate::installer::{checked, version_dir};
use rustype_desktop::{check, folder, profile, release::VERSION, require, system, wide};
use std::{
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    ptr::{null, null_mut},
};
use windows::{
    Win32::{
        System::{Com::*, TaskScheduler::*, Variant::VARIANT},
        UI::Shell::{IShellLinkW, ShellLink},
    },
    core::{BSTR, Interface, PCWSTR},
};
use windows_sys::Win32::{
    Foundation::*,
    Security::{Authorization::ConvertSidToStringSidW, *},
    System::{
        Registry::*, SystemInformation::GetSystemTimeAsFileTime, Threading::*,
        Time::FileTimeToSystemTime,
    },
    UI::Shell::FOLDERID_CommonPrograms,
};

const CLSID: &str = r"SOFTWARE\Classes\CLSID\{128F0DD7-BEC5-4AC0-8916-7E66D4ADA36C}\InprocServer32";
const REMOVE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Rustype";
fn status(result: u32) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(result as _))
    }
}
pub fn registered(root: &Path, arch: &str) -> io::Result<Option<PathBuf>> {
    let flags = if arch == "x86" {
        RRF_SUBKEY_WOW6432KEY
    } else {
        RRF_SUBKEY_WOW6464KEY
    };
    let mut data = [0u16; 2048];
    let mut size = size_of_val(&data) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            wide(CLSID).as_ptr(),
            null(),
            RRF_RT_REG_SZ | flags,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut size,
        )
    };
    if result == ERROR_FILE_NOT_FOUND || result == ERROR_PATH_NOT_FOUND {
        return Ok(None);
    }
    status(result)?;
    let path = PathBuf::from(
        String::from_utf16(&data[..(size as usize / 2).saturating_sub(1)])
            .map_err(io::Error::other)?,
    );
    let parent = path.parent().ok_or(io::ErrorKind::InvalidData)?;
    require(
        parent.parent() == Some(root)
            && version_dir(parent)
            && path.file_name() == Some(format!("Rustype-{arch}.dll").as_ref()),
        "Unexpected registration location",
    )?;
    checked(parent)?;
    checked(&path)?;
    Ok(Some(path))
}
pub fn register(arch: &str, dll: &Path, remove: bool) -> io::Result<()> {
    let mut sys = system()?;
    if arch == "x86" {
        sys.set_file_name("SysWOW64")
    }
    let mut proc = Command::new(sys.join("regsvr32.exe"));
    proc.creation_flags(CREATE_NO_WINDOW).arg("/s");
    if remove {
        proc.arg("/u");
    }
    require(
        proc.arg(dll).status()?.success(),
        "Loader registration failed",
    )
}
fn shortcut() -> io::Result<PathBuf> {
    Ok(folder(&FOLDERID_CommonPrograms)?.join("Rustype Settings.lnk"))
}
fn link(root: &Path, program: &str) -> io::Result<()> {
    let file = shortcut()?;
    checked(&file)?;
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(PCWSTR(wide(program).as_ptr()))?;
        link.SetWorkingDirectory(PCWSTR(wide(&root.to_string_lossy()).as_ptr()))?;
        link.SetDescription(PCWSTR(
            wide("Adjust Rustype appearance, typing and updates").as_ptr(),
        ))?;
        link.cast::<IPersistFile>()?
            .Save(PCWSTR(wide(&file.to_string_lossy()).as_ptr()), true)?;
    }
    Ok(())
}
fn sid() -> io::Result<String> {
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
fn first_run() -> io::Result<String> {
    let mut t = SYSTEMTIME::default();
    unsafe {
        let mut file = FILETIME::default();
        GetSystemTimeAsFileTime(&mut file);
        let time =
            ((file.dwHighDateTime as u64) << 32 | file.dwLowDateTime as u64) + 900 * 10_000_000;
        file.dwHighDateTime = (time >> 32) as u32;
        file.dwLowDateTime = time as u32;
        check(FileTimeToSystemTime(&file, &mut t))?;
    }
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    ))
}
fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn task(root: &Path, program: &str, remove: bool) -> io::Result<()> {
    let user = sid()?;
    let name = BSTR::from(format!("Rustype Updates {user}"));
    let empty = VARIANT::default();
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        service.Connect(&empty, &empty, &empty, &empty)?;
        let tasks = service.GetFolder(&BSTR::from("\\"))?;
        let mode = match tasks.GetTask(&name) {
            Ok(task) => {
                let action: IExecAction = task.Definition()?.Actions()?.get_Item(1)?.cast()?;
                let mut path = BSTR::new();
                action.Path(&mut path)?;
                require(
                    path.to_string().eq_ignore_ascii_case(program),
                    "Update task name already in use",
                )?;
                if remove {
                    tasks.DeleteTask(&name, 0)?;
                    return Ok(());
                }
                TASK_UPDATE
            }
            Err(e) if e.code().0 as u32 == 0x80070002 => {
                if remove {
                    return Ok(());
                }
                TASK_CREATE
            }
            Err(e) => return Err(e.into()),
        };
        let start = first_run()?;
        let path = xml(program);
        let cwd = xml(&root.to_string_lossy());
        let definition = format!(
            r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
<RegistrationInfo><Description>Check for signed Rustype updates every 15 minutes when automatic updates are enabled.</Description></RegistrationInfo>
<Triggers><TimeTrigger><Repetition><Interval>PT15M</Interval></Repetition><StartBoundary>{start}</StartBoundary></TimeTrigger></Triggers>
<Principals><Principal id="User"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>HighestAvailable</RunLevel></Principal></Principals>
<Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><StartWhenAvailable>true</StartWhenAvailable><ExecutionTimeLimit>PT12M</ExecutionTimeLimit></Settings>
<Actions Context="User"><Exec><Command>{path}</Command><Arguments>--automatic</Arguments><WorkingDirectory>{cwd}</WorkingDirectory></Exec></Actions>
</Task>"#
        );
        tasks.RegisterTask(
            &name,
            &BSTR::from(definition),
            mode.0,
            &VARIANT::from(BSTR::from(user)),
            &empty,
            TASK_LOGON_INTERACTIVE_TOKEN,
            &empty,
        )?;
    }
    Ok(())
}
pub fn desktop(root: &Path, remove: bool) -> io::Result<()> {
    struct Apt;
    impl Drop for Apt {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let _apt = Apt;
    let target = root.join("RustypeSettings.exe");
    let program = target.to_string_lossy();
    let key = wide(REMOVE);
    if remove {
        let path = shortcut()?;
        if checked(&path)? {
            fs::remove_file(path)?
        }
        unsafe {
            RegDeleteKeyValueW(
                HKEY_CURRENT_USER,
                wide(profile::PATH).as_ptr(),
                wide("Daily").as_ptr(),
            );
            let result = RegDeleteKeyW(HKEY_LOCAL_MACHINE, key.as_ptr());
            if result != ERROR_FILE_NOT_FOUND {
                status(result)?
            }
        }
    } else {
        link(root, &program)?;
        let uninstall = format!("\"{program}\" --uninstall");
        for (name, text) in [
            ("DisplayName", "Rustype"),
            ("DisplayVersion", VERSION),
            ("Publisher", "Rustype"),
            ("DisplayIcon", &program),
            ("InstallLocation", &root.to_string_lossy()),
            ("UninstallString", &uninstall),
        ] {
            let value = wide(text);
            status(unsafe {
                RegSetKeyValueW(
                    HKEY_LOCAL_MACHINE,
                    key.as_ptr(),
                    wide(name).as_ptr(),
                    REG_SZ,
                    value.as_ptr().cast(),
                    (value.len() * 2) as _,
                )
            })?;
        }
        for name in ["NoModify", "NoRepair"] {
            status(unsafe {
                RegSetKeyValueW(
                    HKEY_LOCAL_MACHINE,
                    key.as_ptr(),
                    wide(name).as_ptr(),
                    REG_DWORD,
                    (&1u32 as *const u32).cast(),
                    4,
                )
            })?;
        }
    }
    if let Err(err) = task(root, &program, remove) {
        eprintln!("Windows could not change the update task: {err}")
    }
    Ok(())
}
