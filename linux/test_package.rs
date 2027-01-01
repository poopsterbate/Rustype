//! End-to-end test for disposable CI containers, including runtime-only images.
use std::{env, fs, io, path::Path, process::Command, thread, time::Duration};

fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("{cmd:?} returned {status}")));
    }
    Ok(())
}

fn signed_upgrade() -> io::Result<()> {
    let temp = Command::new("mktemp")
        .args(["-d", "/tmp/rustype.XXXXXXXX"])
        .output()?;
    assert!(temp.status.success());
    let temp = String::from_utf8(temp.stdout).map_err(io::Error::other)?;
    let work = Path::new(temp.trim_end());
    assert_eq!(work.parent(), Some(Path::new("/tmp")));
    let verify = work.join("verify");
    let test = run(Command::new("install")
        .args(["-m700", "dist/verify-linux"])
        .arg(&verify))
    .and_then(|_| {
        run(Command::new(verify).env("RUSTYPE_FIXTURE", work).args([
            "--ignored",
            "--exact",
            "test_update::signed_upgrade",
            "--nocapture",
        ]))
    });
    fs::remove_dir_all(work)?;
    test
}

fn handoff(lib: &Path, engine: &Path, home: &Path) -> io::Result<()> {
    // Give dlopen two distinct images and switch versions mid-composition.
    let current = lib.join("current");
    let original = lib.join("original");
    let old = lib.join("engine-0.0.1.so");
    fs::copy(&current, &original)?;
    fs::copy(engine, &old)?;
    fs::write(&current, "0.0.1\n")?;
    let mut probe = Command::new("runuser")
        .current_dir(home)
        .args([
            "-u",
            "rustypetest",
            "--",
            "env",
            "XDG_RUNTIME_DIR=/home/rustypetest/run",
            "G_DEBUG=fatal-criticals",
            "dbus-run-session",
            "--",
            "xvfb-run",
            "-a",
            "./verify-ibus",
        ])
        .spawn()?;
    let marker = home.join("composing");
    for _ in 0..200 {
        if marker.exists() || probe.try_wait()?.is_some() {
            break;
        }
        thread::sleep(Duration::from_millis(200));
    }
    let composing = marker.exists();
    fs::rename(original, current)?;
    if !composing {
        let _ = probe.kill();
    }
    let status = probe.wait()?;
    fs::remove_file(old)?;
    assert!(
        composing && status.success(),
        "IBus handoff failed ({status})"
    );
    Ok(())
}

fn main() -> io::Result<()> {
    assert_eq!(env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(Command::new("id").arg("-u").output()?.stdout, b"0\n");
    signed_upgrade()?;
    run(Command::new("rustype-ibus").arg("--version"))?;
    let lib = Path::new("/usr/lib/rustype");
    let version = fs::read_to_string(lib.join("current"))?;
    let engine = lib.join(format!("engine-{}.so", version.trim()));
    run(Command::new("ldd").arg(&engine))?;
    let home = Path::new("/home/rustypetest");
    run(Command::new("useradd").args(["--create-home", "rustypetest"]))?;
    run(Command::new("install")
        .args(["-m755", "dist/verify-ibus"])
        .arg(home))?;
    run(Command::new("install")
        .args(["-d", "-m700", "-o", "rustypetest", "-g", "rustypetest"])
        .arg(home.join("run")))?;
    handoff(lib, &engine, home)?;
    run(Command::new("dpkg").args(["-r", "rustype-ibus"]))?;
    for path in [
        "/usr/bin/rustype-ibus",
        "/usr/share/ibus/component/rustype.xml",
        "/lib/systemd/system/rustype-update.timer",
    ] {
        assert!(!Path::new(path).try_exists()?, "Left behind {path}");
    }
    assert!(fs::metadata(home.join(".local/share/rustype/choices.sqlite3"))?.len() > 0);
    println!("Removal preserved the user's personal dictionary");
    Ok(())
}
