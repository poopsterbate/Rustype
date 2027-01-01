//! Platform-bound release metadata. Verify the exact bytes received, including newlines.
pub fn version(v: &str) -> Option<[u32; 3]> {
    if v.len() > 32 {
        return None;
    }
    let mut numbers = [0; 3];
    let mut parts = v.split('.');
    for n in &mut numbers {
        let s = parts.next()?;
        if !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *n = s.parse().ok()?;
    }
    parts.next().is_none().then_some(numbers)
}
#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub size: usize,
    pub hash: String,
}
impl Release {
    pub fn parse(
        platform: &str,
        bytes: &[u8],
        verify: impl FnOnce(&[u8], &str) -> bool,
    ) -> Option<Self> {
        if bytes.len() > 1024 || !bytes.is_ascii() {
            return None;
        }
        let fields: Vec<_> = std::str::from_utf8(bytes).ok()?.split('\n').collect();
        let [header, v, n, hash, sig, ""] = fields.as_slice() else {
            return None;
        };
        if *header != platform
            || n.starts_with('0')
            || !sig
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/'))
        {
            return None;
        }
        version(v)?;
        let size = n.parse().ok()?;
        if !(1..=150_000_000).contains(&size)
            || !n.bytes().all(|c| c.is_ascii_digit())
            || hash.len() != 64
            || !hash
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_lowercase())
            || sig.len() != 512
            || !verify(&bytes[..bytes.len() - 513], sig)
        {
            return None;
        }
        Some(Self {
            version: v.to_string(),
            size,
            hash: hash.to_string(),
        })
    }
}
