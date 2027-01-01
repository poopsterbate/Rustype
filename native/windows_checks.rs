//! Verify packaged binaries. Only the guarded CI test installs the keyboard.
#[path = "windows_install_test.rs"]
pub mod install_test;
use rustype_desktop::{
    check,
    crypto::digest,
    release::{VERSION, file_version, version},
    require,
};
use std::{
    collections::HashSet,
    fs, io,
    os::windows::io::AsRawHandle,
    process::{Child, Command},
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::System::ProcessStatus::*;
#[path = "files.rs"]
mod files;
const SETTINGS: &str = "dist/RustypeSettings.exe";
const SETUP: &str = "dist/RustypeSetup.exe";
const HELPER: &str = "dist/RustypeMaintenance.exe";
struct Probe(Child);
impl Drop for Probe {
    fn drop(&mut self) {
        if let Ok(None) = self.0.try_wait() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}
impl Probe {
    fn start(exe: impl AsRef<std::ffi::OsStr>, argument: &str) -> io::Result<Self> {
        Ok(Self(Command::new(exe).arg(argument).spawn()?))
    }
    fn wait(mut self, seconds: u64) -> io::Result<()> {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(seconds) {
            if let Some(status) = self.0.try_wait()? {
                return require(status.success(), "Native UI probe failed");
            }
            thread::sleep(Duration::from_millis(30))
        }
        Err(io::ErrorKind::TimedOut.into())
    }
}
pub fn preview() -> io::Result<()> {
    let dest = std::env::current_dir()?.join("artifacts/native-previews");
    fs::create_dir_all(&dest)?;
    for exe in [SETUP, SETTINGS] {
        Probe(Command::new(exe).arg("--preview").arg(&dest).spawn()?).wait(60)?;
    }
    println!("Previews saved in {}", dest.display());
    Ok(())
}

pub fn installed(expected: &str) -> io::Result<()> {
    use rustype_desktop::release::{OFFICIAL, Release};
    let root = rustype_desktop::root()?;
    let helper = root.join("RustypeMaintenance.exe");
    let has_helper = helper.try_exists()?;
    let settings = root.join("RustypeSettings.exe");
    let installed = file_version(if has_helper { &helper } else { &settings })?;
    let available = version(expected)? > installed;
    let setup = fs::canonicalize(SETUP)?;
    if installed >= [1, 5, 0] {
        let out = Command::new(helper)
            .arg("--verify-published")
            .arg(setup)
            .output()?;
        require(
            out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == expected,
            "Installed verifier did not confirm the expected release",
        )?;
    } else {
        // Legacy helpers expose only the available version. Validate the actual
        // installer with the current verifier instead of loading a CLR assembly.
        if has_helper {
            let out = Command::new(helper).arg("--check").output()?;
            let answer = if available { expected } else { "" };
            require(
                out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == answer,
                "Unexpected legacy update check result",
            )?;
        } else {
            println!("No maintenance helper. Only the current verifier can check this release.");
        }
        let next = Release::check(OFFICIAL, include_str!("../desktop/publisher.xml"))?;
        require(next.name() == expected, "Unexpected published version")?;
        next.validate(&fs::File::open(setup)?)?;
    }
    let [major, minor, patch] = installed;
    println!(
        "Installed {major}.{minor}.{patch}, published {expected}, update available = {available}. No install requested."
    );
    Ok(())
}

pub fn instances() -> io::Result<()> {
    let mut first = Probe::start(SETTINGS, "--probe")?;
    thread::sleep(Duration::from_millis(950));
    require(first.0.try_wait()?.is_none(), "Settings did not start")?;
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    unsafe {
        check(GetProcessMemoryInfo(
            first.0.as_raw_handle(),
            (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            size_of_val(&m) as _,
        ))?;
    }
    println!(
        "After drawing 42 pages, hidden Settings uses {} private bytes and {} resident bytes.",
        m.PrivateUsage, m.WorkingSetSize
    );
    for arg in ["--probe-second", "--probe-updates", "--probe-end"] {
        Probe::start(SETTINGS, arg)?.wait(6)?
    }
    first.wait(6)?;
    println!("Single-instance and update navigation passed.");
    Ok(())
}
pub fn package() -> io::Result<()> {
    let table = fs::read_to_string("locales/ui.tsv")?;
    let mut keys = HashSet::new();
    for line in table.lines() {
        let row: Vec<_> = line.split('\t').collect();
        require(
            row.len() == 3 && !row.contains(&"") && keys.insert(row[0].to_lowercase()),
            "Invalid translation row",
        )?;
    }
    let result = Command::new(HELPER).arg("--test").output()?;
    require(
        result.status.success()
            && String::from_utf8_lossy(&result.stdout).trim() == digest(table.as_bytes())?,
        "Helper or translation mismatch",
    )?;
    for (exe, description) in [
        (HELPER, "Rustype Maintenance"),
        (SETTINGS, "Rustype Settings"),
        (SETUP, "Rustype Setup"),
    ] {
        require(
            file_version(exe.as_ref())? == version(VERSION)?,
            "Desktop version mismatch",
        )?;
        let data = fs::read(exe)?;
        let start = u32::from_le_bytes(data[60..64].try_into().unwrap()) as usize;
        require(
            data[start..start + 6] == *b"PE\0\0\x64\x86"
                && data[start + 24 + 112 + 14 * 8..][..8] == [0; 8],
            "Expected native x64 host",
        )?;
        let title: Vec<_> = description
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        require(
            data.windows(title.len()).any(|s| s == title),
            "Missing product description",
        )?;
        if exe != HELPER {
            Probe::start(exe, "--check")?.wait(30)?
        }
    }
    Probe::start(SETUP, "--check-package")?.wait(30)?;
    println!(
        "Native x64 hosts, {} payload files and {} translation rows passed.",
        files::FILES.len(),
        keys.len()
    );
    Ok(())
}
