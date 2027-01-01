//! Compiled separately as dpkg's postinst and prerm executables.
use std::{env, io, path::Path, process::Command};

fn actions(
    postinst: bool,
    action: &str,
    previous: bool,
    systemd: bool,
) -> &'static [&'static [&'static str]] {
    if !systemd {
        return &[];
    }
    match (postinst, action, previous) {
        (true, "configure", false) => &[
            &["daemon-reload"],
            &["enable", "--now", "rustype-update.timer"],
        ],
        (true, "configure", true) => &[&["daemon-reload"]],
        (false, "remove", _) => &[&["disable", "--now", "rustype-update.timer"]],
        _ => &[],
    }
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let action = args.next().ok_or(io::ErrorKind::InvalidInput)?;
    let previous = args.next().is_some_and(|v| !v.is_empty());
    for args in actions(
        cfg!(postinst),
        action.to_str().unwrap_or(""),
        previous,
        Path::new("/run/systemd/system").is_dir(),
    ) {
        if !Command::new("systemctl").args(*args).status()?.success() {
            return Err(io::Error::other(format!("systemctl {args:?} failed")));
        }
    }
    Ok(())
}

#[test]
fn timer_follows_package_lifecycle() {
    assert_eq!(
        actions(true, "configure", false, true)[1],
        ["enable", "--now", "rustype-update.timer"]
    );
    // Respect users who disabled the timer before upgrading.
    assert_eq!(
        actions(true, "configure", true, true),
        &[&["daemon-reload"]]
    );
    assert_eq!(
        actions(false, "remove", false, true)[0],
        ["disable", "--now", "rustype-update.timer"]
    );
    assert!(actions(true, "configure", false, false).is_empty());
    assert!(actions(false, "upgrade", true, true).is_empty());
    assert!(actions(true, "abort-upgrade", true, true).is_empty());
}
