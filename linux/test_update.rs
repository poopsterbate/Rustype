//! Run only in the disposable CI container. The real updater has no fixture controls.
use super::*;
use std::io::Write;
#[test]
#[ignore = "changes packages on a disposable dpkg installation"]
fn signed_upgrade() -> io::Result<()> {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(run(Command::new("id").arg("-u"))?, "0");
    let dir = fixture();
    let file = dir.join(PACKAGE);
    let manifest = dir.join(META);
    let installed = || {
        fs::read_to_string("/usr/lib/rustype/current")
            .unwrap()
            .trim()
            .to_owned()
    };
    let original = Path::new("dist").join(PACKAGE);
    fs::copy(&original, &file)?;
    let version = run(Command::new("dpkg-deb").arg("-f").arg(&file).arg("Version"))?;
    let old = dir.join("old");
    run(Command::new("dpkg-deb")
        .arg("--raw-extract")
        .arg(&file)
        .arg(&old))?;
    let control = old.join("DEBIAN/control");
    fs::write(
        &control,
        fs::read_to_string(&control)?.replace(&format!("Version: {version}\n"), "Version: 0.0.1\n"),
    )?;
    let lib = old.join("usr/lib/rustype");
    fs::rename(
        lib.join(format!("engine-{version}.so")),
        lib.join("engine-0.0.1.so"),
    )?;
    fs::write(lib.join("current"), "0.0.1\n")?;
    run(Command::new("dpkg-deb")
        .current_dir(&dir)
        .args(["--build", "-Znone", "old", "old.deb"]))?;
    run(Command::new("dpkg").arg("-i").arg(dir.join("old.deb")))?;
    assert_eq!(installed(), "0.0.1");
    let crypto = |args: &[&str]| run(Command::new("openssl").current_dir(&dir).args(args));
    crypto(&[
        "genpkey",
        "-algorithm",
        "RSA",
        "-pkeyopt",
        "rsa_keygen_bits:3072",
        "-out",
        "test.key",
    ])?;
    crypto(&["pkey", "-in", "test.key", "-pubout", "-out", "test.pem"])?;
    let digest = run(Command::new("sha256sum").arg(&file))?[..64].to_ascii_uppercase();
    let header = format!(
        "Rustype-Linux-amd64-1\n{version}\n{}\n{digest}\n",
        file.metadata()?.len()
    );
    fs::write(dir.join("header"), &header)?;
    crypto(&[
        "dgst", "-sha256", "-sign", "test.key", "-out", "test.sig", "header",
    ])?;
    let sig = crypto(&["base64", "-A", "-in", "test.sig"])?;
    let valid = format!("{header}{sig}\n");
    let check = || update(&dir.join("test.pem"));
    fs::write(
        &manifest,
        valid.replacen(&version, &format!("9{version}"), 1),
    )?;
    assert!(check().is_err(), "Accepted modified metadata");
    fs::write(&manifest, valid)?;
    fs::OpenOptions::new()
        .write(true)
        .open(&file)?
        .write_all(b"X")?;
    assert!(check().is_err(), "Accepted modified installer");
    assert_eq!(installed(), "0.0.1");
    fs::copy(&original, &file)?;
    check()?;
    assert_eq!(installed(), version);
    assert_eq!(
        run(Command::new("dpkg-query").args(["-W", "-f=${Version}", "rustype-ibus"]))?,
        version
    );
    fs::remove_file(file)?;
    check()?;
    println!("Signed update, changed manifest, changed package and equal version checks passed");
    Ok(())
}
