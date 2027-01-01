//! Use the Windows trust store. Redirects are followed explicitly so every
//! destination is checked before issuing another request.
use crate::{check, require, wide};
use std::{
    ffi::c_void,
    io::{self, Write},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use url::{Host, Position, Url};
use windows_sys::{
    Win32::{Foundation::GetLastError, Networking::WinHttp::*},
    core::w,
};

pub fn allowed(url: &Url) -> io::Result<()> {
    let remote = match url.host() {
        Some(Host::Domain(s)) => {
            !matches!(
                s.trim_end_matches('.'),
                "localhost" | "localhost.localdomain"
            ) && !s.trim_end_matches('.').ends_with(".localhost")
        }
        Some(Host::Ipv4(ip)) => !ip.is_loopback() && !ip.is_unspecified(),
        Some(Host::Ipv6(ip)) => {
            !ip.is_loopback()
                && !ip.is_unspecified()
                && !ip
                    .to_ipv4()
                    .is_some_and(|ip| ip.is_loopback() || ip.is_unspecified())
        }
        None => false,
    };
    require(
        url.scheme() == "https" && remote && url.username().is_empty() && url.password().is_none(),
        "This update host is not supported.",
    )
}
struct Handle(*mut c_void);
impl Handle {
    fn new(h: *mut c_void) -> io::Result<Self> {
        if h.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(h))
        }
    }
    fn header(&self, name: u32) -> io::Result<Option<String>> {
        let mut buf = [0u16; 8192];
        let mut len = size_of_val(&buf) as u32;
        unsafe {
            if WinHttpQueryHeaders(
                self.0,
                name,
                null(),
                buf.as_mut_ptr().cast(),
                &mut len,
                null_mut(),
            ) == 0
            {
                if GetLastError() == ERROR_WINHTTP_HEADER_NOT_FOUND {
                    return Ok(None);
                }
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Some(
            String::from_utf16(&buf[..len as usize / 2]).map_err(io::Error::other)?,
        ))
    }
    fn timeouts(&self, until: Instant) -> io::Result<()> {
        let ms = until.saturating_duration_since(Instant::now()).as_millis() as i32;
        if ms <= 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        unsafe { check(WinHttpSetTimeouts(self.0, ms, ms, ms, ms)) }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}

pub fn fetch(mut url: Url, target: &mut impl Write, limit: u64) -> io::Result<()> {
    let until = Instant::now() + Duration::from_secs(if limit <= 1024 { 20 } else { 240 });
    let agent = wide(&format!("Rustype/{}", crate::release::VERSION));
    unsafe {
        let session = Handle::new(WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        for _ in 0..6 {
            allowed(&url)?;
            session.timeouts(until)?;
            let host = wide(url.host_str().unwrap());
            let connection = Handle::new(WinHttpConnect(
                session.0,
                host.as_ptr(),
                url.port().unwrap_or(443),
                0,
            ))?;
            let path = wide(&url[Position::BeforePath..Position::AfterQuery]);
            let req = Handle::new(WinHttpOpenRequest(
                connection.0,
                w!("GET"),
                path.as_ptr(),
                null(),
                null(),
                null(),
                WINHTTP_FLAG_SECURE | WINHTTP_FLAG_ESCAPE_DISABLE,
            ))?;
            let flags = WINHTTP_DISABLE_REDIRECTS
                | WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION;
            check(WinHttpSetOption(
                req.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&flags as *const u32).cast(),
                4,
            ))?;
            check(WinHttpSendRequest(req.0, null(), 0, null(), 0, 0, 0))?;
            req.timeouts(until)?;
            check(WinHttpReceiveResponse(req.0, null_mut()))?;
            let status = req
                .header(WINHTTP_QUERY_STATUS_CODE)?
                .unwrap_or_default()
                .parse::<u16>()
                .map_err(io::Error::other)?;
            if (300..400).contains(&status) {
                let dest = req
                    .header(WINHTTP_QUERY_LOCATION)?
                    .ok_or(io::ErrorKind::InvalidData)?;
                url = url.join(&dest).map_err(io::Error::other)?;
                continue;
            }
            require(
                (200..300).contains(&status),
                "Unable to check for updates. Check your connection and try again.",
            )?;
            if let Some(len) = req.header(WINHTTP_QUERY_CONTENT_LENGTH)? {
                require(
                    len.parse::<u64>().is_ok_and(|n| n <= limit),
                    "Unexpected download size.",
                )?;
            }
            let mut buf = [0; 65536];
            let mut total = 0u64;
            loop {
                req.timeouts(until)?;
                let mut n = 0;
                check(WinHttpReadData(
                    req.0,
                    buf.as_mut_ptr().cast(),
                    buf.len() as _,
                    &mut n,
                ))?;
                if n == 0 {
                    return Ok(());
                }
                total += n as u64;
                require(total <= limit, "Download exceeds the expected size.")?;
                target.write_all(&buf[..n as usize])?;
            }
        }
    }
    Err(io::Error::other("Too many download redirects."))
}

#[test]
fn checks_each_redirect() {
    let base = Url::parse("https://github.com/owner/repo/").unwrap();
    for path in [
        "http://example.org",
        "//user:pass@host",
        "//127.1",
        "//[::1]",
        "//localhost.",
        "//[::ffff:127.0.0.1]",
    ] {
        assert!(allowed(&base.join(path).unwrap()).is_err(), "{path}");
    }
    assert!(allowed(&base.join("/asset?key=123").unwrap()).is_ok());
}
