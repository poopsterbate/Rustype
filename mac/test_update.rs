//! Verify migration in a single IMK process during a real package install on a disposable runner.
use super::*;
use std::time::Duration;
pub fn verify(work: &Path, ime: &Path) -> io::Result<()> {
    for (name, value) in [
        ("GITHUB_ACTIONS", "true"),
        ("RUNNER_ENVIRONMENT", "github-hosted"),
    ] {
        assert_eq!(env::var(name).as_deref(), Ok(value));
    }
    let target = Path::new("/Library/Application Support/Rustype/Rustype.app");
    assert!(!target.exists() && !Path::new("/Applications/Rustype Settings.app").exists());
    let fixture = work.join("fixture/Rustype.app");
    run!("ditto", ime, &fixture);
    let frameworks = fixture.join("Contents/Frameworks");
    let plist = fixture.join("Contents/Info.plist");
    let ui = output!("plutil", "-extract", "RustypeTypingVersion", "raw", &plist);
    let old = "000000000000000000000001";
    for (key, value) in [
        ("CFBundleVersion", "0.0.1"),
        ("CFBundleShortVersionString", "0.0.1"),
        ("RustypeTypingVersion", old),
    ] {
        run!("plutil", "-replace", key, "-string", value, &plist);
    }
    for (kind, from, to, source) in [
        ("Typing", ui.as_str(), old, "fixture-typing.dylib"),
        ("Engine", version(), "0.0.1", "fixture.dylib"),
    ] {
        let name = |v: &str| frameworks.join(format!("Rustype{kind}-{v}.dylib"));
        fs::rename(work.join(source), name(to))?;
        fs::remove_file(name(from))?;
        run!("codesign", "--force", "--sign", "-", name(to));
    }
    run!("codesign", "--force", "--sign", "-", &fixture);
    // Older packages put the IME in the global input directory. Leaving
    // both copies can make Launch Services select the previous bundle.
    let legacy = Path::new("/Library/Input Methods/Rustype.app");
    assert!(!legacy.try_exists()?);
    run!("sudo", "ditto", &fixture, legacy);
    run!("sudo", "chown", "-R", "root:wheel", legacy);
    run!("sudo", "ditto", fixture, target);
    run!("sudo", "chown", "-R", "root:wheel", target);
    let log = work.join("live.log");
    let mut process = Command::new(target.join("Contents/MacOS/Rustype"))
        .arg("--test-update")
        .env("HOME", work.join("live-home"))
        .stdout(fs::File::create(&log)?)
        .spawn()?;
    let pid = process.id();
    for _ in 0..100 {
        if process.try_wait()?.is_some() || fs::read_to_string(&log)?.contains("WAITING") {
            break;
        }
        std::thread::sleep(Duration::from_millis(100))
    }
    assert!(
        fs::read_to_string(&log)?.contains("WAITING"),
        "Fixture failed: {}",
        fs::read_to_string(&log)?
    );
    run!(
        "sudo",
        "/usr/sbin/installer",
        "-pkg",
        env::current_dir()?.join("dist/Rustype.pkg"),
        "-target",
        "/"
    );
    let status = process.wait()?;
    assert!(!legacy.try_exists()?, "duplicate system-wide input method");
    let text = fs::read_to_string(log)?;
    println!("{text}");
    assert!(status.success(), "{status}");
    assert!(
        text.contains(&format!("0.0.1 -> {} passed in PID {pid}", version()))
            && text.contains("Typing UI reloaded automatically after idle")
    );
    run!("codesign", "--verify", "--strict", "--deep", target);
    assert!(
        output!(
            "sudo",
            "launchctl",
            "print",
            "system/io.github.poopsterbate.Rustype.Updater"
        )
        .contains("Updater")
    );
    let helper = Path::new("/Library/Application Support/Rustype");
    for file in ["Updater", "publisher.der"] {
        assert_eq!(output!("stat", "-f", "%u", helper.join(file)), "0")
    }
    run!("sudo", helper.join("Updater"), "--check-only");
    println!("Scheduled Mac updater registered and verified the live signed feed.");
    let check = work.join("check-transfer");
    run!(
        "rustc",
        "--edition",
        "2024",
        "tests/support/mac_transfer.rs",
        "-o",
        &check
    );
    run!(
        "defaults",
        "write",
        "io.github.poopsterbate.Rustype",
        "Pack.xx",
        "-int",
        "1"
    );
    let mut transfer = cmd!(check, version());
    transfer.env("HOME", work.join("transfer-test"));
    let result = execute(transfer);
    run!(
        "defaults",
        "delete",
        "io.github.poopsterbate.Rustype",
        "Pack.xx"
    );
    result
}
