//! Build-time tool only. No publisher files or private key operations in setup.
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> std::io::Result<()> {
    publisher::run()
}

#[cfg(windows)]
mod publisher {
    use rustype_desktop::{
        check,
        crypto::{Key, digest},
        folder,
        release::{METADATA, PACKAGE, version},
        require,
    };
    use std::{
        fs::{self, File},
        io::{self, Write},
        path::Path,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Foundation::LocalFree, Security::Cryptography::*, UI::Shell::FOLDERID_LocalAppData,
    };
    use zeroize::{Zeroize, Zeroizing};

    fn dpapi(input: &[u8], protect: bool) -> io::Result<Zeroizing<Vec<u8>>> {
        require(!input.is_empty() && input.len() < 16384, "Invalid key data")?;
        let data = CRYPT_INTEGER_BLOB {
            cbData: input.len() as _,
            pbData: input.as_ptr().cast_mut(),
        };
        let mut out = CRYPT_INTEGER_BLOB::default();
        unsafe {
            check(if protect {
                CryptProtectData(
                    &data,
                    null(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            } else {
                CryptUnprotectData(
                    &data,
                    null_mut(),
                    null(),
                    null(),
                    null(),
                    CRYPTPROTECT_UI_FORBIDDEN,
                    &mut out,
                )
            })?;
            let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
            let result = Zeroizing::new(bytes.to_vec());
            bytes.zeroize();
            LocalFree(out.pbData.cast());
            Ok(result)
        }
    }
    fn initialize(keyfile: &Path, pin: &Path) -> io::Result<()> {
        require(
            !pin.try_exists()? && !keyfile.try_exists()?,
            "Publisher already initialized.",
        )?;
        let key = Key::generate()?;
        let protected = dpapi(&key.private_blob()?, true)?;
        let xml = key.xml()?;
        fs::create_dir_all(keyfile.parent().unwrap())?;
        File::create_new(keyfile)?.write_all(&protected)?;
        File::create_new(pin)?.write_all(xml.as_bytes())
    }
    fn sign(command: &str, v: &str, keyfile: &Path, pin: &Path, dist: &Path) -> io::Result<()> {
        version(v)?;
        let (package, protocol, metadata) = match command {
            "sign" => (PACKAGE, "Rustype-1", METADATA),
            "sign-mac" => ("Rustype.pkg", "Rustype-Mac-1", "RustypeMac.update"),
            "sign-linux" => (
                "Rustype-Linux.deb",
                "Rustype-Linux-amd64-1",
                "RustypeLinux.update",
            ),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        let key = Key::import(&dpapi(&fs::read(keyfile)?, false)?)?;
        let xml = fs::read_to_string(pin)?;
        require(
            key.xml()? == xml.trim(),
            "Signing identity does not match the pinned public key.",
        )?;
        let file = File::open(dist.join(package))?;
        let len = file.metadata()?.len();
        let text = format!("{protocol}\n{v}\n{len}\n{}\n", digest(file)?);
        let sig = key.sign(text.as_bytes())?;
        Key::pinned(&xml)?.verify(text.as_bytes(), &sig)?;
        fs::write(dist.join(metadata), format!("{text}{sig}\n"))
    }
    pub fn run() -> io::Result<()> {
        let keyfile = folder(&FOLDERID_LocalAppData)?.join("RustypePublisher/release-key.dpapi");
        let pin = Path::new("desktop/publisher.xml");
        let args: Vec<_> = std::env::args().skip(1).collect();
        match args.as_slice() {
            [init] if init == "init" => initialize(&keyfile, pin),
            [command, v] => sign(command, v, &keyfile, pin, Path::new("dist")),
            _ => Err(io::ErrorKind::InvalidInput.into()),
        }
    }
    #[test]
    fn disposable_publisher() {
        use rustype_desktop::release::{OFFICIAL, Release, normalize};
        let dir = std::env::temp_dir().join(format!("rustype-sign-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let pin = dir.join("pin.xml");
        let file = dir.join("key.dpapi");
        initialize(&file, &pin).unwrap();
        assert!(initialize(&file, &pin).is_err());
        let xml = fs::read_to_string(&pin).unwrap();
        let key = Key::pinned(&xml).unwrap();
        for (cmd, package, meta, protocol) in [
            ("sign", PACKAGE, METADATA, "Rustype-1"),
            (
                "sign-linux",
                "Rustype-Linux.deb",
                "RustypeLinux.update",
                "Rustype-Linux-amd64-1",
            ),
            (
                "sign-mac",
                "Rustype.pkg",
                "RustypeMac.update",
                "Rustype-Mac-1",
            ),
        ] {
            fs::write(dir.join(package), b"abc").unwrap();
            sign(cmd, "1.4.3", &file, &pin, &dir).unwrap();
            let signed = fs::read_to_string(dir.join(meta)).unwrap();
            let expected = format!(
                "{protocol}\n1.4.3\n3\nBA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD\n"
            );
            key.verify(
                expected.as_bytes(),
                signed
                    .strip_prefix(&expected)
                    .unwrap()
                    .strip_suffix('\n')
                    .unwrap(),
            )
            .unwrap();
            if cmd == "sign" {
                let verify = |s: &str| {
                    Release::verify(normalize(OFFICIAL).unwrap().unwrap(), s.as_bytes(), &xml)
                };
                let release = verify(&signed).unwrap();
                assert!(verify(&signed.replace("1.4.3", "1.4.4")).is_err());
                assert!(verify(&signed.replace('\n', "\r\n")).is_err());
                assert!(verify(&signed[..signed.len() - 1]).is_err());
                release
                    .validate(&File::open(dir.join(package)).unwrap())
                    .unwrap();
                fs::write(dir.join(package), "abd").unwrap();
                assert!(
                    release
                        .validate(&File::open(dir.join(package)).unwrap())
                        .is_err()
                );
            }
            fs::remove_file(dir.join(package)).unwrap();
            fs::remove_file(dir.join(meta)).unwrap();
        }
        fs::remove_file(file).unwrap();
        fs::remove_file(pin).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
