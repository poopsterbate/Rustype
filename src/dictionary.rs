static INDEX: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/index.bin"));
static WORDS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/words.bin"));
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

fn offset(i: usize) -> usize {
    u32::from_le_bytes(INDEX[i * 4..i * 4 + 4].try_into().unwrap()) as usize
}

fn group(i: usize) -> (&'static [u8], &'static [u8]) {
    let bytes = &WORDS[offset(i)..offset(i + 1)];
    bytes[1..].split_at(bytes[0] as usize)
}

// All slices here are from the immutable, build-time generated resource.
pub fn matches(code: &str, required: u64) -> impl Iterator<Item = (&'static str, u64, u32)> {
    let (mut lo, mut hi) = (0, INDEX.len() / 4 - 1);
    let mut found: &[u8] = &[];
    while lo < hi {
        let mid = (lo + hi) / 2;
        let (k, data) = group(mid);
        match k.cmp(code.as_bytes()) {
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
            std::cmp::Ordering::Equal => {
                found = data;
                break;
            }
        }
    }
    std::iter::from_fn(move || {
        while !found.is_empty() {
            let freq = u32::from_le_bytes(found[..4].try_into().unwrap());
            let ends = u64::from_le_bytes(found[4..12].try_into().unwrap());
            let (t, rest) = found[13..].split_at(found[12] as usize);
            found = rest;
            if ends & required == required {
                return Some((std::str::from_utf8(t).unwrap(), ends, freq));
            }
        }
        None
    })
}
