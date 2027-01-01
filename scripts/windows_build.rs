//! Build x86/x64 TSF pairs, keep the stable loader, then embed a verified payload.
use rustype_tools::{dictionary, version};
use sha2::{Digest, Sha256};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process::Command,
};
fn run(cmd: &mut Command) -> io::Result<()> {
    let status = cmd.status()?;
    if !status.success() {
        return Err(io::Error::other(format!("{cmd:?} failed: {status}")));
    }
    Ok(())
}
#[cfg(windows)]
fn resource_compiler() -> io::Result<PathBuf> {
    use std::{ffi::OsString, os::windows::ffi::OsStringExt, ptr::null_mut};
    use windows_sys::{Win32::System::Registry::*, core::w};

    let mut data = vec![0u16; 32768];
    let mut bytes = (data.len() * 2) as u32;
    let result = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\Microsoft\\Windows Kits\\Installed Roots"),
            w!("KitsRoot10"),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            null_mut(),
            data.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if result != 0 {
        return Err(io::Error::from_raw_os_error(result as i32));
    }
    let len = data
        .iter()
        .position(|&c| c == 0)
        .ok_or(io::ErrorKind::InvalidData)?;
    let kits = PathBuf::from(OsString::from_wide(&data[..len]));
    if !kits.is_absolute() {
        return Err(io::ErrorKind::InvalidData.into());
    }
    newest_compiler(&kits.join("bin"))
}

#[cfg(any(windows, test))]
fn newest_compiler(bin: &Path) -> io::Result<PathBuf> {
    let mut candidates = Vec::new();
    for entry in fs::read_dir(bin)? {
        let entry = entry?;
        let compiler = entry.path().join("x64/rc.exe");
        if let Ok(version) = entry
            .file_name()
            .to_string_lossy()
            .split('.')
            .map(str::parse::<u32>)
            .collect::<Result<Vec<_>, _>>()
            && compiler.is_file()
        {
            candidates.push((version, compiler));
        }
    }
    candidates
        .into_iter()
        .max()
        .map(|(_, path)| path)
        .ok_or_else(|| io::Error::other("Install Windows SDK resource tools or pass --rc <path>"))
}

#[cfg(not(windows))]
fn resource_compiler() -> io::Result<PathBuf> {
    Err(io::Error::other(
        "Windows packaging requires the Windows SDK",
    ))
}

#[test]
fn newest_installed_sdk_with_resource_tools() {
    let dir = env::temp_dir().join(format!("rustype-sdk-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    for version in ["10.0.9999.0", "10.0.10000.0", "x86"] {
        let bin = dir.join(version).join("x64");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("rc.exe"), []).unwrap();
    }
    fs::create_dir(dir.join("10.0.20000.0")).unwrap();
    assert_eq!(
        newest_compiler(&dir).unwrap(),
        dir.join("10.0.10000.0/x64/rc.exe")
    );
    fs::remove_dir_all(dir).unwrap();
}

struct Build {
    rc: PathBuf,
    source: String,
    version: String,
    dir: PathBuf,
    flags: String,
}
impl Build {
    fn cargo(&self, verb: &str) -> Command {
        let mut cmd = Command::new("cargo");
        cmd.env("CARGO_ENCODED_RUSTFLAGS", &self.flags)
            .env_remove("RUSTYPE_ICON_RES")
            .env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s")
            .env("RUSTYPE_FEED", &self.source)
            .env("RUSTYPE_VERSION", &self.version)
            .args([
                verb,
                "--release",
                "--locked",
                "--config",
                "profile.release.package.rustype.opt-level=3",
                "--config",
                "profile.release.package.rustype-loader.opt-level=3",
            ]);
        cmd
    }
    fn utility(&self, name: &str, args: &[&str]) -> io::Result<()> {
        run(self
            .cargo("run")
            .args(["--quiet", "-p", "rustype-desktop", "--bin", name, "--"])
            .args(args))
    }
    fn resource(&self, name: &str, script: &str) -> io::Result<PathBuf> {
        let dest = self.dir.join(format!("{name}.res"));
        let file = self.dir.join(format!("{name}.rc"));
        fs::write(&file, script)?;
        run(Command::new(&self.rc)
            .args([
                "/nologo",
                "/i",
                "dist",
                "/i",
                "desktop",
                "/i",
                "artifacts/pack",
                "/fo",
            ])
            .arg(&dest)
            .arg(&file))?;
        Ok(dest)
    }
    fn engines(&self, loader: bool) -> io::Result<()> {
        let dist = Path::new("dist");
        let loader = loader
            || [
                "Rustype-x86.dll",
                "Rustype-x64.dll",
                "RustypeEngine-x64.dll",
            ]
            .iter()
            .any(|f| !dist.join(f).is_file());
        if loader || !dist.join("Rustype.ico").is_file() {
            run(self.cargo("run").args([
                "--quiet",
                "-p",
                "rustype",
                "--features",
                "shared-data",
                "--example",
                "artwork",
                "--",
                "dist",
            ]))?;
        }
        let icon = if loader {
            Some(self.resource("Rustype", "101 ICON \"Rustype.ico\"\n")?)
        } else {
            None
        };
        for (arch, folder) in [
            ("x64", "target/release"),
            ("x86", "target/i686-pc-windows-msvc/release"),
        ] {
            let bin = Path::new(folder);
            let mut cmd = self.cargo("build");
            cmd.args([
                "--features",
                "rustype/shared-data",
                "--message-format",
                "json-render-diagnostics",
                "-p",
                "rustype",
            ]);
            if let Some(icon) = &icon {
                cmd.args(["-p", "rustype-loader"])
                    .env("RUSTYPE_ICON_RES", icon);
            }
            if arch == "x86" {
                cmd.args(["--target", "i686-pc-windows-msvc"]);
            }
            let output = cmd.stderr(std::process::Stdio::inherit()).output()?;
            assert!(output.status.success(), "Build failed for {arch}");
            let pack = dictionary(&output.stdout);
            let path = dist.join("Rustype.dat");
            if arch == "x64" {
                fs::copy(pack, path)?;
            } else {
                assert!(
                    fs::read(pack)? == fs::read(path)?,
                    "Dictionaries differ between architectures"
                )
            }
            fs::copy(
                bin.join("rustype.dll"),
                dist.join(format!("RustypeEngine-{arch}.dll")),
            )?;
            if loader {
                fs::copy(
                    bin.join("rustype_loader.dll"),
                    dist.join(format!("Rustype-{arch}.dll")),
                )?;
            }
        }
        for path in [
            "LICENSE",
            "NOTICE.txt",
            "PRIVACY.md",
            "data/ENGLISH.md",
            "data/CC-BY-SA-4.0.txt",
            "data/EMOJI.md",
            "data/UNICODE-LICENSE.txt",
            "data/TWEMOJI-LICENSE.txt",
        ] {
            fs::copy(path, dist.join(Path::new(path).file_name().unwrap()))?;
        }
        Ok(())
    }
    fn host(&self, product: &str) -> io::Result<()> {
        let name = format!("Rustype{product}");
        let bin = if product == "Maintenance" {
            "rustype-maintenance"
        } else {
            "rustype-desktop"
        };
        let rc = include_str!("../desktop/host.rc.in")
            .replace(
                "@PAYLOAD@",
                if product == "Setup" {
                    r#"102 RCDATA "payload.bin""#
                } else {
                    ""
                },
            )
            .replace("@NAME@", &format!("Rustype {product}"))
            .replace(
                "@NUMBERS@",
                &format!("{},0", self.version.replace('.', ",")),
            )
            .replace("@VERSION@", &self.version);
        let resource = self.resource(&name, &rc)?;
        // Cargo does not track the bytes of an external resource passed to the linker.
        let hash = format!("{:X}", Sha256::digest(fs::read(&resource)?));
        run(self.cargo("rustc").args([
            "-p",
            "rustype-desktop",
            "--bin",
            bin,
            "--",
            "-C",
            &format!("metadata={hash}"),
            "-C",
            "opt-level=z",
            "-C",
            &format!("link-arg={}", resource.display()),
            "-C",
            "link-arg=/MANIFEST:NO",
        ]))?;
        fs::copy(
            format!("target/release/{bin}.exe"),
            format!("dist/{name}.exe"),
        )?;
        Ok(())
    }
}
fn main() -> io::Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    let flag = |s: &str| args.iter().any(|a| a == s);
    let arg = |s: &str| {
        args.windows(2)
            .find(|pair| pair[0] == s)
            .map(|pair| pair[1].clone())
    };
    let version = arg("--version").unwrap_or_else(|| version().into());
    let source = arg("--source").unwrap_or_else(|| "poopsterbate/Rustype".into());
    assert!(
        regex::Regex::new(r"^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}$")
            .unwrap()
            .is_match(&version)
    );
    assert!(
        regex::Regex::new(r"^(https://[A-Za-z0-9./_-]+|[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+)$")
            .unwrap()
            .is_match(&source)
    );
    let dir = env::current_dir()?;
    let flags = [
        "-C",
        "target-feature=+crt-static",
        &format!(
            "--remap-path-prefix={}=/home/builder",
            env::var("USERPROFILE").expect("Run on Windows")
        ),
        &format!("--remap-path-prefix={}=/rustype", dir.display()),
    ]
    .join("\x1f");
    let builder = Build {
        source,
        version,
        flags,
        rc: arg("--rc").map_or_else(resource_compiler, |p| Ok(PathBuf::from(p)))?,
        dir: dir.join("artifacts/pack"),
    };
    fs::create_dir_all(&builder.dir)?;
    fs::create_dir_all("dist")?;
    if flag("--initialize-publisher") {
        builder.utility("rustype-publisher", &["init"])?
    }
    if flag("--build") {
        builder.engines(flag("--loader"))?
    }
    builder.host("Maintenance")?;
    builder.host("Settings")?;
    if flag("--settings-only") {
        return Ok(());
    }
    builder.utility("rustype-pack", &[])?;
    builder.host("Setup")?;
    let meta = Path::new("dist/Rustype.update");
    if meta.exists() {
        fs::remove_file(meta)?
    }
    if flag("--sign") {
        builder.utility("rustype-publisher", &["sign", &builder.version])?
    }
    println!(
        "RustypeSetup.exe {} bytes",
        fs::metadata("dist/RustypeSetup.exe")?.len()
    );
    Ok(())
}
