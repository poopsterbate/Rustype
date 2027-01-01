//! Platform-independent parts of the macOS event and update protocols.
#![allow(dead_code)]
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
pub fn typing_id(id: &str) -> bool {
    id.len() == 24
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

#[derive(Debug, Clone)]
pub struct Release {
    pub version: String,
    pub size: usize,
    pub hash: String,
}
impl Release {
    pub fn parse(bytes: &[u8], verify: impl FnOnce(&[u8], &str) -> bool) -> Option<Self> {
        if bytes.len() > 1024 || !bytes.is_ascii() {
            return None;
        }
        let fields: Vec<_> = std::str::from_utf8(bytes).ok()?.split('\n').collect();
        let ["Rustype-Mac-1", v, n, hash, sig, ""] = fields.as_slice() else {
            return None;
        };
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
pub const INPUT: &str = "io.github.poopsterbate.inputmethod.Rustype";
pub const APP: &str = "/Library/Input Methods/Rustype.app";
pub fn other_pinyin(id: &str, name: &str, zh: bool) -> bool {
    if id.is_empty() || name.is_empty() || id.starts_with(INPUT) {
        return false;
    }
    let lower = name.to_lowercase();
    id == "com.apple.inputmethod.SCIM.ITABC"
        || ((zh || id.starts_with("com.apple.inputmethod.SCIM."))
            && (name.contains("拼音") || lower.contains("pinyin") || lower.contains("pin yin")))
}
pub const SHIFT: usize = 1 << 17;
pub const CAPS: usize = 1 << 16;
pub const CTRL: usize = 1 << 18;
pub const OPTION: usize = 1 << 19;
pub const COMMAND: usize = 1 << 20;
pub fn single(k: u16) -> u16 {
    match k {
        60 => 56,
        61 => 58,
        62 => 59,
        54 => 55,
        _ => k,
    }
}
pub fn modifier(k: u16) -> usize {
    match single(k) {
        56 => SHIFT,
        57 => CAPS,
        58 => OPTION,
        59 => CTRL,
        55 => COMMAND,
        63 => 1 << 23,
        _ => 0,
    }
}
pub fn key_name(code: u16, chars: &str) -> String {
    match single(code) {
        56 => "Shift",
        57 => "Caps Lock",
        58 => "Option",
        59 => "Control",
        55 => "Command",
        63 => "Fn",
        36 => "Return",
        49 => "Space",
        48 => "Tab",
        53 => "Esc",
        51 => "Delete",
        123 => "←",
        124 => "→",
        125 => "↓",
        126 => "↑",
        _ => {
            return match chars.encode_utf16().next() {
                Some(c @ 0xf704..=0xf726) => format!("F{}", c - 0xf704 + 1),
                Some(32..=0xf6ff) => chars.to_uppercase(),
                _ => format!("#{code}"),
            };
        }
    }
    .into()
}
pub fn language(preferred: &str) -> i32 {
    let p = preferred.to_ascii_lowercase();
    if p.starts_with("yue") {
        3
    } else if !p.starts_with("zh") {
        1
    } else if !p.contains("hans") && ["hant", "-hk", "-mo", "-tw"].iter().any(|s| p.contains(s)) {
        3
    } else {
        2
    }
}
pub fn popup(screen: [f64; 4], caret: [f64; 4], w: f64, h: f64, notice: bool) -> (f64, f64) {
    let [left, bottom, sw, sh] = screen;
    let [cx, cy, cw, ch] = caret;
    let above = cy + ch + 5.;
    let mut x = cx - 8.;
    let mut y = cy - h - 5.;
    if notice {
        y = above;
        if y + h > bottom + sh {
            x = if cx + cw + 5. + w <= left + sw {
                cx + cw + 5.
            } else {
                cx - w - 5.
            };
            y = cy + (ch - h) / 2.;
        }
    } else if y < bottom {
        y = above
    }
    (
        x.min(left + sw - w).max(left).round(),
        y.min(bottom + sh - h).max(bottom).round(),
    )
}
pub fn replacement(location: usize, selection: usize, prefix: &str) -> Option<(usize, usize)> {
    if selection != 0 || location == isize::MAX as usize {
        return None;
    }
    let len = prefix.encode_utf16().count();
    Some((location.checked_sub(len)?, len))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_updates() {
        let body = format!("Rustype-Mac-1\n1.10.1\n101\n{}\n", "A".repeat(64));
        let m = format!("{body}{}\n", "B".repeat(512));
        let parse = |s: &str| Release::parse(s.as_bytes(), |_, _| true);
        assert_eq!(
            Release::parse(m.as_bytes(), |b, s| b == body.as_bytes()
                && s == "B".repeat(512))
            .unwrap()
            .size,
            101
        );
        assert!(Release::parse(m.as_bytes(), |_, _| false).is_none());
        for s in [
            m.replace("Mac", "Win"),
            m.replace("101", "0"),
            m.replace("101", "150000001"),
            m.replace("1.10.1", "../a"),
            m.replace('A', "g"),
            m.trim().to_owned(),
        ] {
            assert!(parse(&s).is_none())
        }
        assert!(version("1.10.1") > version("1.9.9"));
        assert!(typing_id("000000000000000000000001"));
        assert!(!typing_id("00000000000000000000000/"));
    }
    #[test]
    fn caret_edges() {
        let s = [-1440., -100., 1440., 900.];
        let c = [-500., 400., 1., 24.];
        assert!(popup(s, c, 80., 30., true).1 > 424.);
        assert!(popup(s, c, 80., 30., false).1 + 30. < 400.);
        assert!(popup(s, [-500., -100., 1., 24.], 360., 60., false).1 > -76.);
        for x in [-1440., -1.] {
            let (a, b) = popup(s, [x, 776., 1., 24.], 80., 30., true);
            assert!(a >= -1440. && a + 80. <= 0. && (a > x || a + 80. < x) && b == 770.);
        }
    }
    #[test]
    fn filters() {
        assert!(!other_pinyin(INPUT, "Pinyin", true));
        assert!(!other_pinyin("other", "Pinyin", false));
        assert!(!other_pinyin("other", "Wubi", true));
        assert!(other_pinyin(
            "com.apple.inputmethod.SCIM.ITABC",
            "Pinyin",
            false
        ));
        assert_eq!(modifier(60), SHIFT);
        assert_eq!(key_name(54, ""), "Command");
        assert_eq!(language("zh-Hans-HK"), 2);
        assert_eq!(language("zh-TW"), 3);
        assert_eq!(replacement(8, 0, "🦀x"), Some((5, 3)));
        assert!(replacement(2, 0, "abc").is_none());
        assert!(replacement(8, 1, "abc").is_none());
    }
}
