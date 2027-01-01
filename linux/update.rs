//! System timer only. The installed binary has a fixed source and public key.
#[path = "../src/signed.rs"]
mod signed;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

const PACKAGE: &str = "Rustype-Linux.deb";
const META: &str = "RustypeLinux.update";
fn require(ok: bool, message: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(message.to_owned()))
    }
}
fn run(command: &mut Command) -> io::Result<String> {
    let out = command.output()?;
    require(
        out.status.success(),
        &format!(
            "{:?} failed: {}",
            command.get_program(),
            String::from_utf8_lossy(&out.stderr)
        ),
    )?;
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_owned())
}
struct Stage(PathBuf);
impl Drop for Stage {
    fn drop(&mut self) {
        for file in [PACKAGE, META, "sig", "header", "encoded"] {
            let _ = fs::remove_file(self.0.join(file));
        }
        let _ = fs::remove_dir(&self.0);
    }
}
impl Stage {
    fn download(&self, name: &str, limit: usize) -> io::Result<PathBuf> {
        let to = self.0.join(name);
        #[cfg(not(test))]
        run(Command::new("/usr/bin/curl")
            .args([
                "-q",
                "--fail",
                "--silent",
                "--show-error",
                "--location",
                "--proto",
                "=https",
                "--proto-redir",
                "=https",
                "--max-time",
                "150",
                "--max-filesize",
                &limit.to_string(),
                "--output",
            ])
            .arg(&to)
            .arg(format!(
                "https://github.com/poopsterbate/Rustype/releases/latest/download/{name}"
            )))?;
        #[cfg(test)]
        fs::copy(fixture().join(name), &to)?;
        require(
            fs::metadata(&to)?.len() <= limit as u64,
            "File exceeds signed size limit",
        )?;
        Ok(to)
    }
    fn verify(&self, pin: &Path, header: &[u8], sig: &str) -> io::Result<()> {
        fs::write(self.0.join("header"), header)?;
        fs::write(self.0.join("encoded"), sig)?;
        run(Command::new("/usr/bin/openssl")
            .current_dir(&self.0)
            .args(["base64", "-d", "-A", "-in", "encoded", "-out", "sig"]))?;
        run(Command::new("/usr/bin/openssl")
            .current_dir(&self.0)
            .args(["dgst", "-sha256", "-verify"])
            .arg(pin)
            .args(["-signature", "sig", "header"]))?;
        Ok(())
    }
}
fn update(pin: &Path) -> io::Result<()> {
    let stage = Stage(
        run(Command::new("/usr/bin/mktemp").args(["-d", "/var/tmp/rustype.XXXXXXXXXX"]))?.into(),
    );
    let meta = fs::read(stage.download(META, 1024)?)?;
    let release = signed::Release::parse("Rustype-Linux-amd64-1", &meta, |header, sig| {
        stage.verify(pin, header, sig).is_ok()
    })
    .ok_or_else(|| io::Error::other("Invalid signed Linux release"))?;
    let query = || {
        run(Command::new("/usr/bin/dpkg-query").args([
            "-W",
            "-f=${Status} ${Version}",
            "rustype-ibus",
        ]))
    };
    let installed = query()?;
    let old = installed
        .strip_prefix("install ok installed ")
        .ok_or_else(|| io::Error::other("Rustype is not installed"))?;
    let v = &release.version;
    match Command::new("/usr/bin/dpkg")
        .args(["--compare-versions", v, "gt", old])
        .status()?
        .code()
    {
        Some(1) => return Ok(()),
        Some(0) => {}
        _ => return Err(io::Error::other("Invalid version")),
    }
    let file = stage.download(PACKAGE, release.size)?;
    let digest = run(Command::new("/usr/bin/sha256sum").arg(&file))?;
    require(
        fs::metadata(&file)?.len() == release.size as u64
            && digest
                .split_whitespace()
                .next()
                .is_some_and(|hash| hash.eq_ignore_ascii_case(&release.hash)),
        "Installer mismatch",
    )?;
    for (field, expected) in [
        ("Package", "rustype-ibus"),
        ("Architecture", "amd64"),
        ("Version", v.as_str()),
    ] {
        require(
            run(Command::new("/usr/bin/dpkg-deb")
                .arg("-f")
                .arg(&file)
                .arg(field))?
                == expected,
            "Wrong package identity",
        )?
    }
    require(
        query()? == installed,
        "Installation changed during download",
    )?;
    run(Command::new("/usr/bin/dpkg")
        .args(["--skip-same-version", "--refuse-downgrade", "--install"])
        .arg(file))?;
    Ok(())
}
fn main() -> io::Result<()> {
    update(Path::new("/usr/lib/rustype/publisher.pem"))
}
#[cfg(test)]
fn fixture() -> PathBuf {
    std::env::var_os("RUSTYPE_FIXTURE")
        .expect("CI fixture")
        .into()
}
#[test]
#[ignore = "runs on a disposable dpkg installation"]
fn signed_upgrade() -> io::Result<()> {
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    update(&fixture().join("test.pem"))
}
