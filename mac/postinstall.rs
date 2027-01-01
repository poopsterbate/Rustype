//! Installer passes the target volume as its third argument.
use std::{
    env, fs, io,
    os::unix::fs::MetadataExt,
    process::{Command, Stdio},
};

const LAUNCHCTL: &str = "/bin/launchctl";
const LABEL: &str = "io.github.poopsterbate.Rustype.Updater";

fn main() -> io::Result<()> {
    if !env::args_os().nth(3).is_some_and(|volume| volume == "/") {
        return Ok(());
    }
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
    // Offer Settings only on an interactive first install, in the user's session.
    if env::var_os("COMMAND_LINE_INSTALL").is_none_or(|v| v.is_empty()) {
        let uid = fs::metadata("/dev/console")?.uid();
        if uid >= 501 {
            let _ = Command::new(LAUNCHCTL)
                .arg("asuser")
                .arg(uid.to_string())
                .args(["/usr/bin/sudo", "-H", "-u"])
                .arg(format!("#{uid}"))
                .args([
                    "/usr/bin/open",
                    "/Applications/Rustype Settings.app",
                    "--args",
                    "--first-install",
                ])
                .status();
        }
    }
    Ok(())
}
