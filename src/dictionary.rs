use crate::resources::Resources;
static SYLLABLES: std::sync::LazyLock<Vec<&str>> = std::sync::LazyLock::new(|| {
    include_str!(concat!(env!("OUT_DIR"), "/syllables.txt"))
        .lines()
        .collect()
});

pub fn starting_with(prefix: &str) -> impl Iterator<Item = &'static str> + '_ {
    let start = SYLLABLES.partition_point(|s| *s < prefix);
    SYLLABLES[start..]
        .iter()
        .copied()
        .take_while(move |s| s.starts_with(prefix))
}

// A word can stay in composition while there is *any* segmentation into
// complete syllables plus at most one unfinished final syllable.
pub fn possible(code: &str, required: u64) -> bool {
    let mut reachable = 1u64;
    for i in 0..code.len() {
        if reachable & (1u64 << i) == 0 {
            continue;
        }
        for j in i + 1..=code.len().min(i + 6) {
            let part = &code[i..j];
            let Some(first) = starting_with(part).next() else {
                break;
            };
            let split = required & (1 << j) != 0;
            if j == code.len() && !split {
                return true;
            }
            if first == part {
                reachable |= 1 << j;
            }
            if split {
                break;
            }
        }
    }
    reachable & (1u64 << code.len()) != 0
}
#[cfg(test)]
pub const ENTRIES: &str = env!("RUSTYPE_ENTRIES");

#[derive(Clone, Debug)]
pub struct Choice {
    pub text: String,
    pub ends: u64,
    // Full Pinyin for a prediction. Exact choices use the original keystrokes.
    pub prediction: Option<String>,
}

impl Choice {
    pub fn len(&self) -> usize {
        63 - self.ends.leading_zeros() as usize
    }
}

fn group<'a>(index: &[u8], words: &'a [u8], i: usize) -> Option<(&'a [u8], &'a [u8])> {
    let offset =
        |i: usize| u32::from_le_bytes(index[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    let bytes = words.get(offset(i)..offset(i + 1))?;
    let (&length, data) = bytes.split_first()?;
    data.split_at_checked(length as usize)
}

// All slices here are from the immutable, build-time generated resource.
pub fn matches<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
) -> impl Iterator<Item = (&'a str, u64, u32)> + use<'a> {
    let (index, words) = resources.dictionary();
    let (mut lo, mut hi) = (0, (index.len() / 4).saturating_sub(1));
    let mut found: &[u8] = &[];
    while lo < hi {
        let mid = (lo + hi) / 2;
        let Some((k, data)) = group(index, words, mid) else {
            break;
        };
        match k.cmp(code.as_bytes()) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                found = data;
                break;
            }
        }
    }
    records(found, code.len(), required)
}

fn records(mut found: &[u8], len: usize, required: u64) -> impl Iterator<Item = (&str, u64, u32)> {
    let end = 1u64 << len;
    let bytes = len.saturating_sub(1).div_ceil(8);
    std::iter::from_fn(move || {
        while !found.is_empty() {
            let mut freq = 0u32;
            for shift in (0..32).step_by(7) {
                let (&b, tail) = found.split_first()?;
                found = tail;
                freq |= ((b & 127) as u32) << shift;
                if b < 128 {
                    break;
                }
            }
            let mut mask = [0u8; 8];
            mask[..bytes].copy_from_slice(found.get(..bytes)?);
            let ends = (u64::from_le_bytes(mask) << 1) | end;
            let length = *found.get(bytes)? as usize;
            let (t, rest) = found[bytes + 1..].split_at_checked(length)?;
            found = rest;
            if ends & required == required && ends < end.saturating_mul(2) {
                return Some((std::str::from_utf8(t).ok()?, ends, freq));
            }
        }
        None
    })
}

pub fn abbreviated(resources: &Resources, key: u32) -> impl Iterator<Item = Choice> + '_ {
    let table = resources.shortcuts().as_chunks::<8>().0;
    let id = |r: &[u8; 8]| u32::from_le_bytes(r[..4].try_into().unwrap());
    let first = table.partition_point(|r| id(r) < key);
    let (index, words) = resources.dictionary();
    table[first..]
        .iter()
        .take_while(move |r| id(r) == key)
        .filter_map(move |r| {
            let address = u32::from_le_bytes(r[4..].try_into().ok()?) as usize;
            let (code, bytes) = group(index, words, address >> 8)?;
            let (text, ends, _) = records(bytes, code.len(), 0).nth(address & 255)?;
            Some(Choice {
                text: text.into(),
                ends,
                prediction: Some(std::str::from_utf8(code).ok()?.into()),
            })
        })
}
