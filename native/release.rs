//! The release source only selects a transport. It never supplies a key,
//! executable name, local path, command line, or the automatic update feed.
use crate::{
    check,
    crypto::{Key, digest},
    profile::get,
    require, root, system, transport, wide,
};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        process::CommandExt,
    },
    path::Path,
    process::Command,
    ptr::null_mut,
};
use url::Url;
use windows_sys::{
    Win32::{
        Storage::FileSystem::*,
        System::{Com::CoCreateGuid, Threading::*},
        UI::Shell::*,
    },
    core::w,
};

pub const OFFICIAL: &str = "poopsterbate/Rustype";
pub const PACKAGE: &str = "RustypeSetup.exe";
pub const METADATA: &str = "Rustype.update";
pub const VERSION: &str = match option_env!("RUSTYPE_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

pub fn version(text: &str) -> io::Result<[u32; 3]> {
    let mut parts = text.split('.');
    let mut out = [0; 3];
    for i in &mut out {
        let s = parts.next().unwrap_or("");
        require(
            (1..=5).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()),
            "Invalid version",
        )?;
        *i = s.parse().map_err(io::Error::other)?;
    }
    require(parts.next().is_none(), "Invalid version")?;
    Ok(out)
}
pub fn normalize(source: &str) -> io::Result<Option<Url>> {
    const ERR: &str = "Enter an HTTPS folder or a GitHub owner/repository.";
    let source = source.trim().trim_end_matches('/');
    if source.is_empty() {
        return Ok(None);
    }
    let valid = |c: u8| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-');
    let repo = source.split_once('/').is_some_and(|(a, b)| {
        !a.is_empty()
            && !b.is_empty()
            && !matches!(b, "." | "..")
            && a.bytes().all(valid)
            && b.bytes().all(|c| valid(c) || c == b'.')
    });
    require(
        repo || source
            .get(..8)
            .is_some_and(|s| s.eq_ignore_ascii_case("https://")),
        ERR,
    )?;
    let prefix = if repo { "https://github.com/" } else { "" };
    let mut base = Url::parse(&format!("{prefix}{source}/")).map_err(|_| io::Error::other(ERR))?;
    require(
        base.query().is_none() && base.fragment().is_none() && transport::allowed(&base).is_ok(),
        ERR,
    )?;
    if base.host_str() == Some("github.com") && base.path_segments().is_some_and(|s| s.count() == 3)
    {
        base = base
            .join("releases/latest/download/")
            .map_err(io::Error::other)?;
    }
    Ok(Some(base))
}

pub struct Release {
    pub number: [u32; 3],
    length: u64,
    digest: String,
    base: Url,
}
impl Release {
    pub fn name(&self) -> String {
        let [a, b, c] = self.number;
        format!("{a}.{b}.{c}")
    }
    pub fn verify(base: Url, bytes: &[u8], pin: &str) -> io::Result<Self> {
        const BAD: &str = "Unrecognized update information.";
        require(bytes.len() <= 1024 && bytes.is_ascii(), BAD)?;
        let text = std::str::from_utf8(bytes).map_err(io::Error::other)?;
        let fields: Vec<_> = text.split('\n').collect();
        let ["Rustype-1", v, len, hash, sig, ""] = fields.as_slice() else {
            return Err(io::Error::other(BAD));
        };
        let number = version(v)?;
        require(
            (1..=9).contains(&len.len())
                && len.bytes().all(|c| c.is_ascii_digit())
                && hash.len() == 64
                && hash
                    .bytes()
                    .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase())
                && sig.len() == 512,
            BAD,
        )?;
        Key::pinned(pin)?.verify(&bytes[..bytes.len() - 513], sig)?;
        let length = len.parse().map_err(io::Error::other)?;
        require((1..=250_000_000).contains(&length), "Invalid package size.")?;
        Ok(Self {
            number,
            length,
            digest: hash.to_string(),
            base,
        })
    }
    pub fn check(source: &str, pin: &str) -> io::Result<Self> {
        let base =
            normalize(source)?.ok_or_else(|| io::Error::other("Choose a release source first."))?;
        let mut buf = Vec::new();
        transport::fetch(
            base.join(METADATA).map_err(io::Error::other)?,
            &mut buf,
            1024,
        )?;
        Self::verify(base, &buf, pin)
    }
    pub fn validate(&self, mut file: &File) -> io::Result<()> {
        require(
            file.metadata()?.len() == self.length && digest(&mut file)? == self.digest,
            "The installer does not match its signed release.",
        )
    }
    pub fn install(&self, automatic: bool) -> io::Result<()> {
        require(
            self.number > version(VERSION)?,
            "This release is already installed or older.",
        )?;
        self.stage(automatic, |file| self.download(file))
    }
    fn download(&self, file: &mut File) -> io::Result<()> {
        transport::fetch(
            self.base.join(PACKAGE).map_err(io::Error::other)?,
            file,
            self.length,
        )
    }
    /// Used only by the explicit -Install test. A freshly built package may
    /// have the same version as the verifier. Always authenticate it first.
    pub fn install_fixture(&self, source: Option<&Path>) -> io::Result<()> {
        self.stage(false, |file| {
            if let Some(path) = source {
                io::copy(&mut File::open(path)?.take(self.length + 1), file)?;
                Ok(())
            } else {
                self.download(file)
            }
        })
    }
    fn stage(
        &self,
        automatic: bool,
        download: impl FnOnce(&mut File) -> io::Result<()>,
    ) -> io::Result<()> {
        let parent = if automatic {
            still_current()?;
            root()?
        } else {
            std::env::temp_dir()
        };
        let mut id = windows_sys::core::GUID::default();
        require(
            unsafe { CoCreateGuid(&mut id) } == 0,
            "Could not create update directory",
        )?;
        let dir = parent.join(format!(
            "Rustype-{:08x}{:04x}{:04x}{:016x}",
            id.data1,
            id.data2,
            id.data3,
            u64::from_be_bytes(id.data4)
        ));
        fs::create_dir(&dir)?;
        let path = dir.join(PACKAGE);
        let result = (|| {
            let mut output = OpenOptions::new()
                .write(true)
                .create_new(true)
                .share_mode(0)
                .open(&path)?;
            download(&mut output)?;
            output.flush()?;
            drop(output);
            // No writes or deletes between final verification and setup exit.
            let file = OpenOptions::new()
                .read(true)
                .share_mode(FILE_SHARE_READ)
                .open(&path)?;
            self.validate(&file)?;
            if automatic {
                still_current()?;
                let status = Command::new(&path)
                    .current_dir(system()?)
                    .arg("--quiet")
                    .creation_flags(CREATE_NO_WINDOW)
                    .status()?;
                require(
                    status.success(),
                    "Setup did not finish. Check Windows permissions and try again.",
                )?;
            } else {
                crate::elevate(&path, "--quiet")?;
            }
            drop(file);
            Ok(())
        })();
        let _ = fs::remove_file(path);
        let _ = fs::remove_dir(dir);
        result
    }
}
pub fn file_version(path: &Path) -> io::Result<[u32; 3]> {
    let path = wide(path.to_str().ok_or(io::ErrorKind::InvalidData)?);
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        require((1..=1 << 20).contains(&size), "Missing version resource")?;
        let mut buf = vec![0u8; size as usize];
        check(GetFileVersionInfoW(
            path.as_ptr(),
            0,
            size,
            buf.as_mut_ptr().cast(),
        ))?;
        let mut ptr = null_mut();
        let mut len = 0;
        check(VerQueryValueW(
            buf.as_ptr().cast(),
            w!("\\"),
            &mut ptr,
            &mut len,
        ))?;
        require(
            len as usize >= size_of::<VS_FIXEDFILEINFO>() && !ptr.is_null(),
            "Missing file version",
        )?;
        let info = ptr.cast::<VS_FIXEDFILEINFO>().read_unaligned();
        Ok([
            info.dwFileVersionMS >> 16,
            info.dwFileVersionMS & 65535,
            info.dwFileVersionLS >> 16,
        ])
    }
}
pub fn still_current() -> io::Result<()> {
    let dir = root()?;
    let path = dir.join("RustypeMaintenance.exe");
    require(
        unsafe { IsUserAnAdmin() } != 0
            && get("AutomaticUpdates", 1) == 1
            && std::env::current_exe()?
                .as_os_str()
                .eq_ignore_ascii_case(path.as_os_str())
            && fs::symlink_metadata(dir)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            && fs::symlink_metadata(&path)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0
            && file_version(&path)? == version(VERSION)?,
        "Scheduled updates require the current installed copy",
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sources() {
        assert_eq!(
            normalize("example/rustype").unwrap().unwrap().as_str(),
            "https://github.com/example/rustype/releases/latest/download/"
        );
        assert_eq!(
            normalize("https://mirror.example.org/path/")
                .unwrap()
                .unwrap()
                .as_str(),
            "https://mirror.example.org/path/"
        );
        assert!(normalize("").unwrap().is_none());
        for url in [
            "http://example.org",
            "https://user:pass@example.org",
            "file:///foo",
            "https://localhost/",
            "https://example.org/?x=1",
            "https://example.org/#fragment",
            "https://127.0.0.1",
        ] {
            assert!(normalize(url).is_err(), "{url}");
        }
        assert!(version("1.10.0").unwrap() > version("1.9.9").unwrap());
    }
}
