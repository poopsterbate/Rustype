//! Only the original desktop process shows prompts and may offer Explorer
//! restart. Elevation is limited to the installed registration script.
use super::*;
use rustype_desktop::{elevate, root, system};
use windows_sys::Win32::System::{RemoteDesktop::ProcessIdToSessionId, RestartManager::*};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Removal {
    Confirm,
    Complete,
    Failed,
}

pub(super) fn uninstall() -> Result<String, ()> {
    let script = root().map_err(|_| ())?.join("Setup.ps1");
    let powershell = system()
        .map_err(|_| ())?
        .join(r"WindowsPowerShell\v1.0\powershell.exe");
    let args = format!(
        r#"-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File "{}" -Uninstall"#,
        script.display()
    );
    elevate(&powershell, &args).map_err(|_| ())?;
    Ok(String::new())
}

fn safe(
    target: RM_UNIQUE_PROCESS,
    session: u32,
    app: &RM_PROCESS_INFO,
    count: u32,
    reboot: u32,
) -> bool {
    count == 1
        && reboot == 0
        && app.ApplicationType == RmExplorer
        && app.bRestartable != 0
        && app.TSSessionId == session
        && app.Process.dwProcessId == target.dwProcessId
        && app.Process.ProcessStartTime.dwLowDateTime == target.ProcessStartTime.dwLowDateTime
        && app.Process.ProcessStartTime.dwHighDateTime == target.ProcessStartTime.dwHighDateTime
}
fn owner(hwnd: HWND) -> u32 {
    let mut pid = 0;
    if !hwnd.is_null() {
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
    }
    pid
}
fn desktop() -> u32 {
    owner(unsafe { GetShellWindow() })
}
fn taskbar() -> u32 {
    owner(unsafe { FindWindowW(w!("Shell_TrayWnd"), null()) })
}
fn ready(previous: u32, seconds: u64) -> bool {
    let start = std::time::Instant::now();
    while start.elapsed().as_secs() < seconds {
        let pid = desktop();
        if pid != 0 && pid != previous && pid == taskbar() {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    false
}
struct Session(u32);
impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            RmEndSession(self.0);
        }
    }
}
struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}
fn restart_registered(pid: u32, expected: &std::path::Path) -> bool {
    unsafe {
        let mut session = 0;
        let mut other = 0;
        if ProcessIdToSessionId(GetCurrentProcessId(), &mut session) == 0
            || session == 0
            || ProcessIdToSessionId(pid, &mut other) == 0
            || session != other
        {
            return false;
        }
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if handle.is_null() {
            return false;
        }
        let _process = Process(handle);
        let mut path = [0; 32768];
        let mut n = path.len() as u32;
        let mut target = RM_UNIQUE_PROCESS {
            dwProcessId: pid,
            ..Default::default()
        };
        if QueryFullProcessImageNameW(handle, 0, path.as_mut_ptr(), &mut n) == 0
            || !String::from_utf16_lossy(&path[..n as usize])
                .eq_ignore_ascii_case(&expected.to_string_lossy())
            || GetProcessTimes(
                handle,
                &mut target.ProcessStartTime,
                &mut zeroed(),
                &mut zeroed(),
                &mut zeroed(),
            ) == 0
        {
            return false;
        }
        let mut id = 0;
        if RmStartSession(&mut id, 0, [0; 33].as_mut_ptr()) != 0 {
            return false;
        }
        let _session = Session(id);
        let mut app = RM_PROCESS_INFO::default();
        let mut count = 1;
        let mut reboot = 0;
        if RmRegisterResources(id, 0, null(), 1, &target, 0, null()) != 0
            || RmGetList(id, &mut 0, &mut count, &mut app, &mut reboot) != 0
            || !safe(target, session, &app, count, reboot)
            || WaitForSingleObject(handle, 0) != WAIT_TIMEOUT
            || SendMessageTimeoutW(
                GetShellWindow(),
                WM_NULL,
                0,
                0,
                SMTO_ABORTIFHUNG,
                1500,
                null_mut(),
            ) == 0
            || desktop() != pid
            || taskbar() != pid
        {
            return false;
        }
        // Never force termination. Even a partial shutdown needs RmRestart.
        RmShutdown(id, RmShutdownOnlyRegistered as u32, None);
        RmRestart(id, 0, None);
        true
    }
}
pub(super) fn restart() -> Result<String, ()> {
    let pid = desktop();
    if pid == 0 || pid != taskbar() {
        return Err(());
    }
    let system = system().map_err(|_| ())?;
    let windows = system.parent().ok_or(())?;
    let path = windows.join("explorer.exe");
    if !restart_registered(pid, &path) {
        return Err(());
    }
    if ready(pid, 5) {
        return Ok(String::new());
    }
    if desktop() == 0
        && taskbar() == 0
        && (unsafe { IsUserAnAdmin() } == 0
            || machine(
                r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
                "EnableLUA",
                1,
            ) == 0)
    {
        // Restore a missing desktop only. Never open an extra folder window.
        Command::new(path)
            .current_dir(windows)
            .spawn()
            .map_err(|_| ())?;
    }
    ready(pid, 7).then(String::new).ok_or(())
}
#[test]
fn only_one_matching_shell() {
    let target = RM_UNIQUE_PROCESS {
        dwProcessId: 123,
        ProcessStartTime: FILETIME {
            dwLowDateTime: 10,
            dwHighDateTime: 3,
        },
    };
    let mut app = RM_PROCESS_INFO {
        Process: target,
        ApplicationType: RmExplorer,
        TSSessionId: 1,
        bRestartable: 1,
        ..Default::default()
    };
    assert!(safe(target, 1, &app, 1, 0));
    assert!(!safe(target, 2, &app, 1, 0));
    assert!(!safe(target, 1, &app, 2, 0));
    assert!(!safe(target, 1, &app, 1, 1));
    app.Process.ProcessStartTime.dwLowDateTime += 1;
    assert!(!safe(target, 1, &app, 1, 0));
    app.Process = target;
    app.ApplicationType = RmMainWindow;
    assert!(!safe(target, 1, &app, 1, 0));
    app.ApplicationType = RmExplorer;
    app.bRestartable = 0;
    assert!(!safe(target, 1, &app, 1, 0));
}
