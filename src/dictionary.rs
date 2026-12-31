use crate::{resources::Resources, spelling};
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

fn number(data: &[u8], i: usize) -> usize {
    u32::from_le_bytes(data[i..i + 4].try_into().unwrap()) as usize
}
fn offset(index: &[u8], i: usize) -> usize {
    let start = number(index, 0) + 20 * (i / 16);
    let base = number(index, start);
    if base & 0x8000_0000 == 0 {
        base + usize::from(index[start + 4 + i % 16])
    } else {
        number(
            index,
            number(index, 4) + (base & 0x7fff_ffff) + 4 * (i % 16),
        )
    }
}
fn symbols<'a>(alphabet: &'a [u8], ids: &'a [u8]) -> impl Iterator<Item = &'a [u8]> {
    ids.as_chunks::<2>().0.iter().map(|id| {
        let p = u16::from_le_bytes(*id) as usize * 12;
        &alphabet[p..p + 12]
    })
}
pub fn reading_cost(alphabet: &[u8], ids: &[u8]) -> i32 {
    if ids.len() == 2 {
        i32::from(symbols(alphabet, ids).next().unwrap()[11])
    } else {
        0
    }
}
pub fn append(alphabet: &[u8], ids: &[u8], s: &mut String) {
    for entry in symbols(alphabet, ids) {
        s.push(char::from_u32(number(entry, 0) as u32).unwrap());
    }
}
fn group<'a>(resources: &'a Resources, code: &str) -> &'a [u8] {
    let (index, words) = resources.dictionary();
    let n = code.len();
    if index.is_empty()
        || !(1..=63).contains(&n)
        || !code.as_bytes().iter().take(3).all(u8::is_ascii_lowercase)
    {
        return &[];
    }
    let bucket = spelling::prefix(code.as_bytes());
    debug_assert!(bucket < spelling::PREFIXES);
    let dir = number(index, 8 + bucket * 4);
    if dir == 0 || n > index[dir] as usize {
        return &[];
    }
    let p = dir + 1 + 4 * n;
    let (mut lo, mut hi) = (number(index, p), number(index, p + 4));
    let alphabet = resources.symbols();
    while lo < hi {
        let mid = (lo + hi) / 2;
        let start = offset(index, mid);
        let ids = &words[start + 1..start + 1 + 2 * (words[start] & 63) as usize];
        let mut tail = code.as_bytes();
        let mut order = std::cmp::Ordering::Equal;
        for entry in symbols(alphabet, ids) {
            let syl = &entry[5..5 + entry[4] as usize];
            let Some(rest) = tail.strip_prefix(syl) else {
                order = syl.cmp(tail);
                break;
            };
            tail = rest;
        }
        match order {
            std::cmp::Ordering::Equal => return &words[start..offset(index, mid + 1)],
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    &[]
}
pub fn matches<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
) -> impl Iterator<Item = (String, u64, u32)> + use<'a> {
    let alphabet = resources.symbols();
    records(alphabet, group(resources, code), required, false).map(move |(ids, ends, w, _, _)| {
        let mut text = String::with_capacity(ids.len() / 2 * 3);
        append(alphabet, ids, &mut text);
        (text, ends, w)
    })
}
pub fn tokens<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
) -> impl Iterator<Item = (&'a [u8], u64, u32, u16, bool)> + use<'a> {
    records(resources.symbols(), group(resources, code), required, true)
}
fn records<'a>(
    alphabet: &'a [u8],
    mut found: &'a [u8],
    required: u64,
    sentence: bool,
) -> impl Iterator<Item = (&'a [u8], u64, u32, u16, bool)> {
    std::iter::from_fn(move || {
        while let Some((&flags, tail)) = found.split_first() {
            let only = flags & 64 != 0;
            if only && !sentence {
                return None;
            }
            let (ids, mut tail) = tail.split_at((flags & 63) as usize * 2);
            let id = if flags & 128 != 0 {
                let word = u16::from_le_bytes([tail[0], tail[1]]);
                tail = &tail[2..];
                word
            } else {
                u16::MAX
            };
            let mut freq = 0;
            for shift in (0..32).step_by(7) {
                let b = tail[0];
                tail = &tail[1..];
                freq |= u32::from(b & 127) << shift;
                if b < 128 {
                    break;
                }
            }
            found = tail;
            let mut ends = 0;
            let mut n = 0;
            for item in symbols(alphabet, ids) {
                n += item[4];
                ends |= 1u64 << n;
            }
            if ends & required == required {
                return Some((ids, ends, freq, id, only));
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
            let alphabet = resources.symbols();
            let bytes = &words[offset(index, ordinal)..offset(index, ordinal + 1)];
            let (ids, ends, _, _, _) = records(alphabet, bytes, 0, false).nth(address & 255)?;
            let mut code = String::new();
            for symbol in symbols(alphabet, ids) {
                code.push_str(std::str::from_utf8(&symbol[5..5 + symbol[4] as usize]).ok()?);
            }
            let mut text = String::new();
            append(alphabet, ids, &mut text);
            Some(Choice {
                text,
                ends,
                prediction: Some(code),
            })
        })
}

#[test]
fn compact_groups_are_searchable_and_context_is_isolated() {
    let resources = Resources::default();
    let (index, words) = resources.dictionary();
    let alphabet = resources.symbols();
    let (mut i, mut main, mut extra) = (0, 0, 0);
    while offset(index, i) < words.len() {
        let raw = &words[offset(index, i)..offset(index, i + 1)];
        let mut code = String::new();
        let mut context_only = false;
        for (ids, ends, _, id, only) in records(alphabet, raw, 0, true) {
            let mut key = String::new();
            let mut expected = 0u64;
            for entry in symbols(alphabet, ids) {
                key.push_str(std::str::from_utf8(&entry[5..5 + entry[4] as usize]).unwrap());
                expected |= 1 << key.len();
            }
            if code.is_empty() {
                code = key;
            } else {
                assert_eq!(key, code);
            }
            assert_eq!(ends, expected);
            if only {
                assert_ne!(id, u16::MAX);
                context_only = true;
                extra += 1;
            } else {
                assert!(!context_only);
                main += 1;
            }
        }
        assert_eq!(group(&resources, &code), raw, "{i}: {code}");
        i += 1;
    }
    assert_eq!(main, ENTRIES.parse::<usize>().unwrap());
    assert!(extra > 0);
}
