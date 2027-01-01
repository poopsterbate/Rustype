//! Installer passes the target volume as its third argument.
mod install_mode;
use std::{
    env, fs, io,
    os::unix::fs::MetadataExt,
    process::{Command, Stdio},
};

const LAUNCHCTL: &str = "/bin/launchctl";
const LABEL: &str = "io.github.poopsterbate.Rustype.Updater";

fn ensure_updater() -> io::Result<()> {
    // A loaded updater may itself be waiting for Installer to complete.
    if Command::new(LAUNCHCTL)
        .arg("print")
        .arg(format!("system/{LABEL}"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success()
    {
        return Ok(());
    }
    if !Command::new(LAUNCHCTL)
        .args(["bootstrap", "system"])
        .arg(format!("/Library/LaunchDaemons/{LABEL}.plist"))
        .status()?
        .success()
    {
        return Err(io::Error::other("Could not register the Rustype updater"));
    }
    Ok(())
}

fn open_settings(update: bool) -> io::Result<()> {
    let uid = fs::metadata("/dev/console")?.uid();
    if uid < 501 {
        return Ok(());
    }
    // -n delivers the argument even if an older Settings is still running.
    if !Command::new(LAUNCHCTL)
        .arg("asuser")
        .arg(uid.to_string())
        .args(["/usr/bin/sudo", "-H", "-u"])
        .arg(format!("#{uid}"))
        .args([
            "/usr/bin/open",
            if update { "-gn" } else { "-n" },
            "/Applications/Rustype Settings.app",
            "--args",
            if update {
                "--post-update"
            } else {
                "--post-install"
            },
        ])
        .status()?
        .success()
    {
        return Err(io::Error::other("Could not open Rustype Settings"));
    }
    Ok(())
}

fn main() -> io::Result<()> {
    if !env::args_os().nth(3).is_some_and(|volume| volume == "/") {
        return Ok(());
    }
    ensure_updater()?;
    let cli = env::var_os("COMMAND_LINE_INSTALL").is_some_and(|v| !v.is_empty() && v != "0");
    let update = cli
        && [env::args_os().nth(1), env::var_os("PACKAGE_PATH")]
            .into_iter()
            .flatten()
            .any(|p| install_mode::scheduled(std::path::Path::new(&p)));
    eprintln!("Rustype probe cli={cli} update={update} package={:?} path={:?}",env::args_os().nth(1),env::var_os("PACKAGE_PATH")); if (!cli || update)
        && let Err(e) = open_settings(update)
    {
        eprintln!("Rustype: {e}. Open Quick setup in Rustype Settings to retry.");
    }
    Ok(())
}
