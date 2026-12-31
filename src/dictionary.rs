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

// Each prefix stores the first ordinal and a byte base. Local offsets fit
// in three bytes even when the whole dictionary exceeds 16 MiB.
const DIRECTORY: usize = (crate::spelling::PREFIXES + 1) * 8;
fn number(data: &[u8], offset: usize) -> usize {
    u32::from_le_bytes(data[offset..offset + 4].try_into().unwrap()) as usize
}
fn group<'a>(index: &[u8], words: &'a [u8], bucket: usize, i: usize) -> (&'a [u8], &'a [u8]) {
    let base = number(index, bucket * 8 + 4);
    let offset = |j| {
        let p = DIRECTORY + 3 * j;
        base + usize::from(index[p])
            + (usize::from(index[p + 1]) << 8)
            + (usize::from(index[p + 2]) << 16)
    };
    let end = if i + 1 == number(index, bucket * 8 + 8) {
        number(index, bucket * 8 + 12)
    } else {
        offset(i + 1)
    };
    let row = &words[offset(i)..end];
    row[1..].split_at(row[0] as usize)
}
pub fn matches<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
) -> impl Iterator<Item = (&'a str, u64, u32)> + use<'a> {
    tokens(resources, code, required).map(|(t, e, f, _)| (t, e, f))
}
pub fn tokens<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
) -> impl Iterator<Item = (&'a str, u64, u32, u16)> + use<'a> {
    let (index, words) = resources.dictionary();
    let mut found: &[u8] = &[];
    if !index.is_empty()
        && !code.is_empty()
        && code.len() <= 63
        && code.as_bytes().iter().take(3).all(u8::is_ascii_lowercase)
    {
        let bucket = crate::spelling::prefix(code.as_bytes());
        let suffix = &code.as_bytes()[3.min(code.len())..];
        let (mut lo, mut hi) = (number(index, bucket * 8), number(index, bucket * 8 + 8));
        while lo < hi {
            let mid = (lo + hi) / 2;
            let (k, data) = group(index, words, bucket, mid);
            match k.cmp(suffix) {
                std::cmp::Ordering::Less => lo = mid + 1,
                std::cmp::Ordering::Greater => hi = mid,
                std::cmp::Ordering::Equal => {
                    found = data;
                    break;
                }
            }
        }
    }
    records(found, code.len().min(63), required)
}

fn records(
    mut found: &[u8],
    len: usize,
    required: u64,
) -> impl Iterator<Item = (&str, u64, u32, u16)> {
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
            let (id, start) = if length & 128 != 0 {
                (
                    u16::from_le_bytes(found[bytes + 1..bytes + 3].try_into().ok()?),
                    bytes + 3,
                )
            } else {
                (u16::MAX, bytes + 1)
            };
            let (t, rest) = found[start..].split_at_checked(length & 127)?;
            found = rest;
            if ends & required == required && ends < end.saturating_mul(2) {
                return Some((std::str::from_utf8(t).ok()?, ends, freq, id));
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
            let ordinal = address >> 8;
            let bucket = index[..DIRECTORY]
                .as_chunks::<8>()
                .0
                .partition_point(|r| number(r, 0) <= ordinal)
                - 1;
            let (suffix, bytes) = group(index, words, bucket, ordinal);
            let mut code = String::new();
            for power in [729, 27, 1] {
                let letter = (bucket / power % 27) as u8;
                if letter > 0 {
                    code.push((letter + b'a' - 1) as char);
                }
            }
            code.push_str(std::str::from_utf8(suffix).ok()?);
            let (text, ends, _, _) = records(bytes, code.len(), 0).nth(address & 255)?;
            Some(Choice {
                text: text.into(),
                ends,
                prediction: Some(code),
            })
        })
}
