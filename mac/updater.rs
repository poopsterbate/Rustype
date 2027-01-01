#[cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
#[cfg(target_os = "macos")]
mod policy;
#[cfg(target_os = "macos")]
mod release;
#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
fn main() {
    use std::{path::Path, process::Command};
    const VERSION: &str = env!("RT_VERSION");
    let enabled = || {
        !Path::new(release::PAUSE).exists()
            && cocoa::plist(
                &format!("{}/Contents/Info.plist", policy::APP),
                "CFBundleShortVersionString",
            )
            .as_deref()
                == Some(VERSION)
            && Path::new("/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings")
                .is_file()
    };
    if unsafe { libc::geteuid() } != 0 {
        return;
    }
    let status = cocoa::autoreleasepool(|_| {
        if !enabled() {
            return 0;
        }
        let next = match release::check(
            "/Library/Application Support/Rustype/publisher.der",
            VERSION,
        ) {
            Ok(Some(v)) => v,
            Ok(None) => return 0,
            Err(_) => return 1,
        };
        if std::env::args_os().len() > 1 {
            return 0;
        }
        let Ok(package) = release::download(&next, &Default::default(), true) else {
            return 1;
        };
        if !enabled() {
            return 0;
        }
        Command::new("/usr/sbin/installer")
            .arg("-pkg")
            .arg(&package.0)
            .args(["-target", "/"])
            .status()
            .ok()
            .and_then(|s| s.code())
            .unwrap_or(1)
    });
    std::process::exit(status)
}
