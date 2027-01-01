//! Run only on a fresh, disposable Windows CI host.
use super::{Probe, SETUP};
use rustype_desktop::{crypto::digest, current_user_sid, folder, require, root};
use std::{env, fs, io, path::Path, ptr::null_mut};
use windows::{
    Win32::System::{Com::*, TaskScheduler::*, Variant::VARIANT},
    core::{BSTR, Interface},
};
use windows_sys::{
    Win32::{
        Foundation::ERROR_FILE_NOT_FOUND, System::Registry::*, UI::Shell::FOLDERID_CommonPrograms,
    },
    core::w,
};

fn check_uninstall(settings: Option<&Path>) -> io::Result<()> {
    let key = w!("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Rustype");
    let mut handle = null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, key, 0, KEY_READ, &mut handle) };
    if status == ERROR_FILE_NOT_FOUND && settings.is_none() {
        return Ok(());
    }
    if status != 0 {
        return Err(io::Error::from_raw_os_error(status as _));
    }
    let mut text = [0u16; 2048];
    let mut bytes = size_of_val(&text) as u32;
    let result = unsafe {
        let result = RegGetValueW(
            handle,
            std::ptr::null(),
            w!("UninstallString"),
            RRF_RT_REG_SZ,
            null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        );
        RegCloseKey(handle);
        result
    };
    let settings = settings.ok_or_else(|| io::Error::other("Unexpected uninstall key"))?;
    let expected = format!("\"{}\" --uninstall", settings.display());
    require(
        result == 0 && text.starts_with(&rustype_desktop::wide(&expected)),
        "Wrong uninstall action",
    )
}

fn check_task(tasks: &ITaskFolder, name: &BSTR, settings: Option<&Path>) -> io::Result<()> {
    unsafe {
        let task = match tasks.GetTask(name) {
            Err(e) if settings.is_none() && e.code().0 as u32 == 0x80070002 => return Ok(()),
            other => other?,
        };
        let settings = settings.ok_or_else(|| io::Error::other("Unexpected update task"))?;
        let def = task.Definition()?;
        let action: IExecAction = def.Actions()?.get_Item(1)?.cast()?;
        let mut path = BSTR::new();
        let mut args = BSTR::new();
        let mut interval = BSTR::new();
        action.Path(&mut path)?;
        action.Arguments(&mut args)?;
        def.Triggers()?
            .get_Item(1)?
            .Repetition()?
            .Interval(&mut interval)?;
        require(
            Path::new(&path.to_string()) == settings
                && args.to_string() == "--automatic"
                && interval.to_string() == "PT15M",
            "Update task mismatch",
        )
    }
}

pub fn run() -> io::Result<()> {
    require(
        env::var("GITHUB_ACTIONS").as_deref() == Ok("true")
            && env::var("RUSTYPE_TEST_RUNNER").as_deref() == Ok("github-hosted"),
        "This test requires a disposable GitHub-hosted runner",
    )?;
    let root = root()?;
    let shortcut = folder(&FOLDERID_CommonPrograms)?.join("Rustype Settings.lnk");
    require(
        !root.try_exists()? && !shortcut.try_exists()?,
        "Expected a fresh runner",
    )?;
    let marker = root.join("channel-v1/current.txt");
    let settings = root.join("RustypeSettings.exe");
    let helper = root.join("RustypeMaintenance.exe");
    let task = BSTR::from(format!("Rustype Updates {}", current_user_sid()?));
    let tasks = unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let empty = VARIANT::default();
        service.Connect(&empty, &empty, &empty, &empty)?;
        service.GetFolder(&BSTR::from("\\"))?
    };
    check_task(&tasks, &task, None)?;
    check_uninstall(None)?;
    for _ in 0..2 {
        Probe::start(SETUP, "--quiet")?.wait(90)?;
        let history = fs::read_to_string(&marker)?;
        let current = history.lines().next().unwrap_or_default();
        require(
            current.len() == 17
                && current.starts_with('v')
                && current[1..]
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()),
            "Bad engine marker",
        )?;
        require(shortcut.is_file(), "Missing shortcut")?;
        check_uninstall(Some(&settings))?;
        check_task(&tasks, &task, Some(&settings))?;
        for arch in ["x86", "x64"] {
            let dll = format!("RustypeEngine-{arch}.dll");
            let src = fs::File::open(Path::new("dist").join(&dll))?;
            let dst = fs::File::open(root.join(current).join(&dll))?;
            require(digest(src)? == digest(dst)?, "Installed engine mismatch")?;
        }
    }
    Probe::start(&helper, "--remove")?.wait(90)?;
    for path in [shortcut, marker, settings, helper] {
        if path.try_exists()? {
            return Err(io::Error::other(format!(
                "Unexpected leftover {}",
                path.display()
            )));
        }
    }
    check_uninstall(None)?;
    check_task(&tasks, &task, None)?;
    println!("Native installation, reinstall, scheduler and removal passed.");
    Ok(())
}
