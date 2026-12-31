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
