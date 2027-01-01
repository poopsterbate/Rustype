//! Shared signed update path. Only the Settings process and launchd helper
//! include this module. Both assets and the origin are fixed by the program.
use crate::{
    cocoa::*,
    policy::{self, Release},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
};
pub const PAUSE: &str = "/Library/Application Support/Rustype/PauseUpdates";
const BASE: &str = "https://github.com/poopsterbate/Rustype/releases/latest/download/";
pub type Progress = Arc<AtomicUsize>;
pub type Result<T> = std::result::Result<T, &'static str>;
const NETWORK: &str = "Unable to check for updates. Check your connection and try again.";
const SIGNATURE: &str = "The publisher signature is invalid.";
const MISMATCH: &str = "The installer does not match its signed release.";
#[link(name = "Security", kind = "framework")]
unsafe extern "C" {
    static kSecAttrKeyType: Id;
    static kSecAttrKeyClass: Id;
    static kSecAttrKeyTypeRSA: Id;
    static kSecAttrKeyClassPublic: Id;
    static kSecKeyAlgorithmRSASignatureMessagePKCS1v15SHA256: Id;
    fn SecKeyCreateWithData(data: Id, params: Id, error: *mut Id) -> Id;
    fn SecKeyVerifySignature(
        key: Id,
        algorithm: Id,
        message: Id,
        signature: Id,
        error: *mut Id,
    ) -> bool;
    fn CFRelease(o: Id);
    fn CC_SHA256(data: *const u8, len: u32, out: *mut u8) -> *mut u8;
}
fn data(bytes: &[u8]) -> Id {
    obj!(class!(NSData),dataWithBytes:bytes.as_ptr().cast::<c_void>(),length:bytes.len())
}
fn authentic(pin: &[u8], msg: &[u8], signature: &str) -> bool {
    let Ok(sig) = STANDARD.decode(signature) else {
        return false;
    };
    if sig.len() != 384 {
        return false;
    }
    unsafe {
        let params = dict(&[
            (kSecAttrKeyType, kSecAttrKeyTypeRSA),
            (kSecAttrKeyClass, kSecAttrKeyClassPublic),
        ]);
        let key = SecKeyCreateWithData(data(pin), params, null_mut());
        if key.is_null() {
            return false;
        }
        let valid = SecKeyVerifySignature(
            key,
            kSecKeyAlgorithmRSASignatureMessagePKCS1v15SHA256,
            data(msg),
            data(&sig),
            null_mut(),
        );
        CFRelease(key);
        valid
    }
}
fn fetch(asset: &str, limit: usize, progress: &Progress) -> io::Result<Vec<u8>> {
    // Ignore curl configuration and cookies, enforce HTTPS on every redirect.
    let mut task = Command::new("/usr/bin/curl")
        .args([
            "-q",
            "-fsSL",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "5",
            "--connect-timeout",
            "25",
            "--max-time",
            "240",
            "--max-filesize",
            &limit.to_string(),
        ])
        .arg(format!("{BASE}{asset}"))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut body = Vec::new();
    let result: io::Result<()> = (|| {
        let mut input = task.stdout.take().unwrap();
        let mut buf = [0u8; 65536];
        loop {
            let n = input.read(&mut buf)?;
            if n == 0 {
                break;
            }
            if body.len() + n > limit {
                return Err(io::ErrorKind::InvalidData.into());
            }
            body.extend_from_slice(&buf[..n]);
            progress.store(body.len(), Ordering::Relaxed);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = task.kill();
    }
    let status = task.wait()?;
    result?;
    if !status.success() {
        return Err(io::Error::other(NETWORK));
    }
    Ok(body)
}
pub fn check(pin: &str, current: &str) -> Result<Option<Release>> {
    let key = fs::read(pin).map_err(|_| SIGNATURE)?;
    let bytes = fetch("RustypeMac.update", 1024, &Progress::default()).map_err(|_| NETWORK)?;
    let item =
        Release::parse(policy::PLATFORM, &bytes, |b, s| authentic(&key, b, s)).ok_or(SIGNATURE)?;
    let installed = policy::version(current).ok_or(SIGNATURE)?;
    Ok((policy::version(&item.version).unwrap() > installed).then_some(item))
}
pub struct Package(pub PathBuf);
impl Drop for Package {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
        if let Some(dir) = self.0.parent() {
            let _ = fs::remove_dir(dir);
        }
    }
}
pub fn download(item: &Release, progress: &Progress, system: bool) -> Result<Package> {
    let bytes = fetch("Rustype.pkg", item.size, progress).map_err(|_| NETWORK)?;
    if bytes.len() != item.size {
        return Err(MISMATCH);
    }
    let mut out = [0; 32];
    unsafe {
        CC_SHA256(bytes.as_ptr(), bytes.len() as _, out.as_mut_ptr());
    }
    if out.iter().map(|b| format!("{b:02X}")).collect::<String>() != item.hash {
        return Err(MISMATCH);
    }
    let base = if system {
        Path::new("/private/var/tmp").to_owned()
    } else {
        std::env::temp_dir()
    };
    let mut template = CString::new(base.join("rustype.XXXXXX").as_os_str().as_encoded_bytes())
        .map_err(|_| NETWORK)?
        .into_bytes_with_nul();
    if unsafe { libc::mkdtemp(template.as_mut_ptr().cast()) }.is_null() {
        return Err(NETWORK);
    }
    use std::os::unix::ffi::OsStrExt;
    let dir = Path::new(std::ffi::OsStr::from_bytes(&template[..template.len() - 1]));
    let package = Package(dir.join("Rustype.pkg"));
    fs::File::create_new(&package.0)
        .and_then(|mut f| f.write_all(&bytes))
        .map_err(|_| NETWORK)?;
    Ok(package)
}
