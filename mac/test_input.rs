//! Exercise the installed input method on the AppKit main thread. This test
//! changes the disposable runner's keyboard list, never a developer's.
#[cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
mod keyboards;
#[cfg(target_os = "macos")]
#[allow(unused_imports)]
mod policy;

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--installed") {
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        assert_eq!(
            std::env::var("RUNNER_ENVIRONMENT").as_deref(),
            Ok("github-hosted")
        );
        if let Some(phase) = std::env::args().nth(2) {
            if matches!(phase.as_str(), "add" | "discover") {
                assert!(
                    std::process::Command::new(
                        "/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings"
                    )
                    .arg("--prepare-input")
                    .status()
                    .unwrap()
                    .success()
                );
            }
            cocoa::autoreleasepool(|_| verify(&phase));
        } else {
            for cycle in 1..=2 {
                if cycle == 2 {
                    // A same-version reinstall may still have a running host.
                    assert!(
                        std::process::Command::new("/usr/bin/sudo")
                            .args(["/usr/sbin/installer", "-pkg"])
                            .arg(
                                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                                    .join("../dist/Rustype.pkg")
                            )
                            .args(["-target", "/"])
                            .status()
                            .unwrap()
                            .success()
                    );
                }
                for phase in ["add", "check", "removed"] {
                    let status = std::process::Command::new(std::env::current_exe().unwrap())
                        .args(["--installed", phase])
                        .status()
                        .unwrap();
                    assert!(status.success(), "cycle {cycle}, {phase}");
                    if phase == "add" {
                        // Exercise the packaged Settings verification path too.
                        // A missing entry would leave a retry dialog open.
                        check_settings("--check-repair");
                        check_settings("--post-update");
                        println!("Already enabled keyboard stayed silent after update.");
                    }
                }
                println!(
                    "Input menu cycle {cycle} passed: enabled once, selected, nihao + Space → 你好, removed."
                );
            }
        }
    }
}

#[cfg(target_os = "macos")]
fn check_settings(mode: &str) {
    let mut settings = std::process::Command::new("/usr/bin/open")
        .args([
            "-n",
            "-W",
            "/Applications/Rustype Settings.app",
            "--args",
            mode,
        ])
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if let Some(status) = settings.try_wait().unwrap() {
            assert!(status.success(), "Settings failed in {mode}");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    }
    panic!("Settings did not exit silently in {mode}");
}

#[cfg(target_os = "macos")]
fn verify(phase: &str) {
    use cocoa::*;
    // NSEvent expects an opaque CGEventRef, not an Objective-C object.
    #[repr(C)]
    struct CGEvent {
        _opaque: [u8; 0],
    }
    unsafe impl objc2::encode::RefEncode for CGEvent {
        const ENCODING_REF: objc2::encode::Encoding =
            objc2::encode::Encoding::Pointer(&objc2::encode::Encoding::Struct("__CGEvent", &[]));
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(source: Id, key: u16, down: bool) -> *mut CGEvent;
        fn CFRelease(value: Id);
    }
    let app = application();
    let _ = yes!(app,setActivationPolicy:0isize);
    let window = new!(NSWindow,initWithContentRect:rect(0.,0.,480.,200.),styleMask:1usize,backing:2usize,defer:NO);
    let field = new!(NSTextView,initWithFrame:rect(0.,0.,480.,200.));
    set!(window,setContentView:field);
    let pump = |seconds| {
        let stop = until(seconds);
        while num!(stop, timeIntervalSinceNow) > 0. {
            let event = obj!(app,nextEventMatchingMask:usize::MAX,untilDate:stop,inMode:ns("kCFRunLoopDefaultMode"),dequeue:YES);
            if !event.is_null() {
                set!(app,sendEvent:event);
            }
            set!(app, updateWindows);
        }
    };
    set!(app, finishLaunching);
    set!(app,activateIgnoringOtherApps:YES);
    pump(0.8);
    set!(window,makeKeyAndOrderFront:NIL);
    assert!(yes!(window,makeFirstResponder:field));
    set!(app,activateIgnoringOtherApps:YES);
    pump(1.);
    let file = std::path::PathBuf::from(std::env::var_os("RUNNER_TEMP").unwrap()).join("input-ids");
    if phase == "add" || phase == "discover" {
        assert!(!keyboards::enabled());
        let before = std::iter::once(keyboards::current().0)
            .chain(keyboards::ids())
            .collect::<Vec<_>>();
        std::fs::write(file, before.join("\n")).unwrap();
        assert!(
            keyboards::register(),
            "registration did not resolve Rustype"
        );
        let link = std::env::home_dir()
            .unwrap()
            .join("Library/Input Methods/Rustype.app");
        assert_eq!(
            std::fs::read_link(&link).unwrap(),
            std::path::Path::new(policy::APP)
        );
        assert!(keyboards::register(), "repeated registration failed");
        assert!(
            std::process::Command::new(
                "/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings"
            )
            .arg("--input-discovered")
            .status()
            .unwrap()
            .success(),
            "fresh client could not discover the disabled keyboard"
        );
        assert!(!keyboards::enabled(), "registration enabled the keyboard");
        assert_eq!(before[0], keyboards::current().0);
        if phase == "discover" {
            // Leave Add to the real System Settings window on a disposable Mac.
            return;
        }
        assert!(keyboards::enable());
        return;
    }
    let before = std::fs::read_to_string(file).unwrap();
    let mut previous = before.lines();
    let original = previous.next().unwrap();
    let ids = keyboards::ids();
    assert!(
        previous
            .into_iter()
            .all(|id| ids.iter().any(|current| current == id))
    );
    if phase == "check" {
        assert!(
            std::process::Command::new(
                "/Applications/Rustype Settings.app/Contents/MacOS/Rustype Settings"
            )
            .arg("--input-enabled")
            .status()
            .unwrap()
            .success()
        );
        for _ in 0..25 {
            pump(0.2);
            if keyboards::enabled() {
                break;
            }
        }
        assert!(keyboards::enabled(), "missing after registration");
        assert!(keyboards::enable());
        assert_eq!(original, keyboards::current().0);
        assert_eq!(ids.iter().filter(|id| *id == policy::INPUT).count(), 1);
        let hosts = obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns(policy::INPUT));
        assert!(
            !items(hosts).is_empty(),
            "Settings did not launch the input server"
        );
        assert!(keyboards::select());
        pump(3.);
        assert!(keyboards::selected());
        // Deliver hardware-key-backed events only to our own NSTextView.
        // NSEvent.keyEvent with synthetic characters skips input methods.
        set!(field,setString:ns(""));
        for key in [45, 34, 4, 0, 31, 49] {
            let event = unsafe { CGEventCreateKeyboardEvent(NIL, key, true) };
            assert!(!event.is_null());
            set!(app,sendEvent:obj!(class!(NSEvent),eventWithCGEvent:event));
            unsafe { CFRelease(event.cast()) }
            pump(0.2);
        }
        pump(1.);
        assert_eq!(text(obj!(field, string)), "你好");
        assert!(!yes!(field, hasMarkedText));
        keyboards::verify_apple_pinyin();
        assert!(keyboards::switch_away());
        assert!(keyboards::disable());
        pump(0.5);
        assert!(!keyboards::enabled());
    } else {
        assert!(
            !keyboards::enabled(),
            "still enabled in fresh process after removal"
        );
        keyboards::remove_user_entry();
        let link = std::env::home_dir()
            .unwrap()
            .join("Library/Input Methods/Rustype.app");
        assert!(!link.is_symlink());
        assert!(std::path::Path::new(policy::APP).is_dir());
        // A pre-existing link, even a dangling one, belongs to the user.
        let other = link.with_file_name("Unrelated.app");
        std::os::unix::fs::symlink(&other, &link).unwrap();
        assert!(keyboards::ensure_user_entry().is_none());
        keyboards::remove_user_entry();
        assert_eq!(std::fs::read_link(&link).unwrap(), other);
        std::fs::remove_file(link).unwrap();
    }
    let settings = obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns("com.apple.systempreferences"));
    assert!(
        items(settings).is_empty(),
        "System Settings opened unexpectedly"
    );
}
