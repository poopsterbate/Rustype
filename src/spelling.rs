// Six base-27 letters fit in a u32. Only the starts of syllables matter.
// Passing all ones encodes the initials already entered by the user.
pub fn initials(code: &str, ends: u64) -> Option<u32> {
    if code.len() > 63 || !code.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let mut key = 0;
    let mut n = 0;
    for (i, b) in code.bytes().enumerate() {
        if i == 0 || ends & (1 << i) != 0 {
            n += 1;
            if n > 6 {
                return None;
            }
            key = key * 27 + u32::from(b - b'a' + 1);
        }
    }
    (n >= 2).then_some(key)
}
// Preserve lexicographic order. Zero pads prefixes shorter than three letters.
pub const PREFIXES: usize = 27 * 27 * 27;
pub fn prefix(key: &[u8]) -> usize {
    (0..3).fold(0, |v, i| {
        v * 27 + key.get(i).map_or(0, |b| (b - b'a' + 1) as usize)
    })
}
