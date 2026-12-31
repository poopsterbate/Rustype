//! Convert Rime Ice's tab-separated Simplified Chinese dictionaries to a
//! read-only, sorted index. Windows shares the DLL's read-only pages among
//! hosts. Lookups need no dictionary parser or per-process heap copy.
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    env, fs,
    path::PathBuf,
};

#[path = "src/spelling.rs"]
mod spelling;

#[path = "plugins/build.rs"]
mod packs;

fn main() {
    println!("cargo:rerun-if-changed=src/spelling.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    english_index(&out);
    packs::compile(&out);
    for name in ["emoji-keys", "emoji-icons"] {
        let path = format!("data/{name}.tsv");
        println!("cargo:rerun-if-changed={path}");
        let data = fs::read_to_string(path).unwrap();
        let mut offsets = Vec::new();
        let mut pos = 0u32;
        let mut last = "";
        for line in data.split_inclusive('\n') {
            let key = line.split_once('\t').unwrap().0;
            assert!(key > last);
            last = key;
            offsets.extend(pos.to_le_bytes());
            pos += line.len() as u32;
        }
        offsets.extend(pos.to_le_bytes());
        fs::write(out.join(format!("{name}.bin")), offsets).unwrap();
    }
    let mut rows = Vec::new();
    let mut alphabet = HashSet::new();
    let mut syllables = BTreeSet::new();
    for name in ["8105", "base", "ext", "places"] {
        let path = format!("data/{name}.dict.yaml");
        println!("cargo:rerun-if-changed={path}");
        let data = fs::read_to_string(path).unwrap();
        let mut extension = false;
        for line in data.lines() {
            if line.starts_with("### ") {
                extension = name == "8105" && line.starts_with("### 扩展");
            }
            if extension || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split('\t');
            let (Some(text), Some(pinyin), Some(freq)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let Ok(weight) = freq.trim().parse::<u32>() else {
                continue;
            };
            let n = text.chars().count();
            if n == 0
                || n != pinyin.split_whitespace().count()
                || !pinyin.bytes().all(|x| x == b' ' || x.is_ascii_lowercase())
            {
                continue;
            }
            if name == "8105" {
                // The upstream table includes a few nonstandard variants
                // alongside standard characters. Do not offer those forms.
                if matches!(text, "車" | "祕" | "甦" | "於") {
                    continue;
                }
                alphabet.insert(text.chars().next().unwrap());
                syllables.insert(pinyin.to_owned());
            } else if !text.chars().all(|c| alphabet.contains(&c)) {
                continue;
            }
            let code = pinyin.replace(' ', "");
            if code.len() > 63 || code.is_empty() {
                continue;
            }
            // Bit i marks a boundary after i letters, including the final syllable.
            let mut ends = 0u64;
            let mut i = 0;
            for syl in pinyin.split_whitespace() {
                i += syl.len();
                ends |= 1 << i;
            }
            rows.push((code, std::cmp::Reverse(weight), text.to_owned(), ends));
        }
    }
    rows.sort_unstable();
    assert!(rows.len() > 500_000);
    println!("cargo:rustc-env=RUSTYPE_ENTRIES={}", rows.len());
    println!("cargo:rerun-if-changed=data/context.txt");
    println!("cargo:rerun-if-changed=data/context.bin");
    let vocab = fs::read_to_string("data/context.txt").unwrap();
    let ids: std::collections::HashMap<_, _> = vocab
        .lines()
        .enumerate()
        .map(|(id, text)| (text, id as u16))
        .collect();
    assert_eq!(ids.len(), 65535);
    let mut prefixes = Vec::<u8>::new();
    let mut base = 0;
    let mut idx = Vec::<u8>::new();
    let mut buf = Vec::new();
    let mut previous = "";
    let mut short = Vec::new();
    let mut slot = 0u32;
    for (code, weight, text, ends) in &rows {
        if previous != code {
            let key = spelling::prefix(code.as_bytes());
            while prefixes.len() / 8 <= key {
                base = buf.len();
                prefixes.extend(((idx.len() / 3) as u32).to_le_bytes());
                prefixes.extend((base as u32).to_le_bytes());
            }
            let relative = buf.len() - base;
            assert!(relative < 1 << 24);
            idx.extend(&(relative as u32).to_le_bytes()[..3]);
            let suffix = &code.as_bytes()[3.min(code.len())..];
            buf.push(suffix.len() as u8);
            buf.extend(suffix);
            previous = code;
            slot = 0;
        }
        let n = ends.count_ones();
        let floor = match n {
            2 => 0,
            3 => 500,
            _ => 10000,
        };
        if weight.0 >= floor
            && slot < 256
            && let Some(key) = spelling::initials(code, *ends)
        {
            // Reference an existing dictionary group and entry. Don't store
            // another copy of the Hanzi, Pinyin or syllable boundaries.
            let group = idx.len() / 3 - 1;
            assert!(group < 1 << 24);
            let rank = if matches!(text.as_str(), "神经病" | "你好") {
                u32::MAX
            } else {
                weight.0
            };
            short.push((
                key,
                std::cmp::Reverse(rank),
                ((group as u32) << 8) | slot,
                n,
            ));
        }
        slot += 1;
        // Most frequencies fit in one byte. The last boundary follows
        // from the spelling length, so only encode internal boundaries.
        let mut w = weight.0;
        while w >= 128 {
            buf.push((w as u8) | 128);
            w >>= 7;
        }
        buf.push(w as u8);
        let bits = (ends & !(1 << code.len())) >> 1;
        buf.extend(&bits.to_le_bytes()[..(code.len() - 1).div_ceil(8)]);
        // Tag only common words so the long tail needs no extra field.
        assert!(text.len() < 128);
        if let Some(&id) = ids.get(text.as_str()) {
            buf.push(text.len() as u8 | 128);
            buf.extend(id.to_le_bytes());
        } else {
            buf.push(text.len() as u8);
        }
        buf.extend(text.as_bytes());
    }
    while prefixes.len() / 8 <= spelling::PREFIXES {
        prefixes.extend(((idx.len() / 3) as u32).to_le_bytes());
        prefixes.extend((buf.len() as u32).to_le_bytes());
    }
    println!("cargo:rerun-if-changed=data/emoji.pngs");
    // One file for both architectures. The fingerprint identifies the
    // matching engine build, not a substitute for signed release checks.
    use std::hash::{DefaultHasher, Hasher};
    let mut pack = vec![0u8; 8];
    pack.extend(prefixes);
    let words = pack.len() + idx.len();
    let shortcuts = words + buf.len();
    pack.extend(idx);
    pack.extend(buf);
    short.sort_unstable();
    let (mut last, mut count) = (0, 0);
    for (key, _, reference, n) in short {
        if key != last {
            count = 0;
            last = key;
        }
        if count >= if n == 2 { 10 } else { 6 } {
            continue;
        }
        pack.extend(key.to_le_bytes());
        pack.extend(reference.to_le_bytes());
        count += 1;
    }
    let context = pack.len();
    pack.extend(fs::read("data/context.bin").unwrap());
    let icons = pack.len();
    // AppKit renders color emoji natively. Omit Windows-only artwork
    // from the universal package, keeping exactly the same candidate keys.
    let native_emoji = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var_os("CARGO_FEATURE_SHARED_DATA").is_some();
    if !native_emoji {
        pack.extend(fs::read("data/emoji.pngs").unwrap());
    }
    println!("cargo:rerun-if-changed=data/glossary.tsv");
    let glossary = fs::read_to_string("data/glossary.tsv").unwrap();
    let references = pack.len();
    // Each marked syllable occurs thousands of times. Store it once,
    // along with its keyboard spelling, and use 16-bit byte offsets.
    let mut sounds = BTreeMap::new();
    let mut entries = Vec::new();
    let mut records = Vec::new();
    let mut previous = "";
    for line in glossary.lines() {
        let (key, rest) = line.split_once('\t').unwrap();
        let (pinyin, meaning) = rest.split_once('\t').unwrap();
        let word = if key.is_ascii() {
            key
        } else {
            key.trim_end_matches(|c: char| c.is_ascii())
        };
        assert!(word >= previous && !word.is_empty());
        previous = word;
        entries.extend(u32::try_from(records.len()).unwrap().to_le_bytes());
        records.extend_from_slice(word.as_bytes());
        records.push(0);
        records.push(u8::try_from(pinyin.split_whitespace().count()).unwrap());
        let mut unmarked = String::new();
        for syl in pinyin.split_whitespace() {
            let start = unmarked.len();
            for ch in syl.chars() {
                unmarked.push(match ch {
                    'ā' | 'á' | 'ǎ' | 'à' => 'a',
                    'ē' | 'é' | 'ě' | 'è' => 'e',
                    'ī' | 'í' | 'ǐ' | 'ì' => 'i',
                    'ō' | 'ó' | 'ǒ' | 'ò' => 'o',
                    'ū' | 'ú' | 'ǔ' | 'ù' => 'u',
                    'ǖ' | 'ǘ' | 'ǚ' | 'ǜ' | 'ü' => 'v',
                    _ => ch,
                });
            }
            let offset = sounds.entry(syl).or_insert_with(|| {
                let position = u16::try_from(pack.len() - references).unwrap();
                let plain = &unmarked[start..];
                pack.push(plain.len() as u8);
                pack.push(syl.len() as u8);
                pack.extend(plain.as_bytes());
                pack.extend(syl.as_bytes());
                position
            });
            records.extend(offset.to_le_bytes());
        }
        assert!(
            key.is_ascii() || key[word.len()..] == unmarked,
            "{key} {pinyin}"
        );
        records.extend(meaning.as_bytes());
    }
    entries.extend(u32::try_from(records.len()).unwrap().to_le_bytes());
    let glossary_index = pack.len();
    pack.extend(entries);
    let definitions = pack.len();
    pack.extend(records);
    let mut hash = DefaultHasher::new();
    hash.write(&pack[8..]);
    let id = hash.finish();
    pack[..8].copy_from_slice(&id.to_le_bytes());
    fs::write(out.join("layout.rs"), format!(
        "const WORDS: usize = {words}; const SHORTCUTS: usize = {shortcuts}; const CONTEXT: usize = {context}; const ICONS: usize = {icons}; const REFERENCES: usize = {references}; const GLOSSARY_INDEX: usize = {glossary_index}; const DEFINITIONS: usize = {definitions}; const LENGTH: usize = {}; const BUILD: u64 = {id};",pack.len())).unwrap();
    fs::write(out.join("Rustype.dat"), pack).unwrap();
    // Only a few hundred distinct endings need to be checked for a prefix.
    fs::write(
        out.join("syllables.txt"),
        syllables.into_iter().collect::<Vec<_>>().join("\n"),
    )
    .unwrap();
}

// Keep each two-letter bucket in corpus frequency order. The IME can
// directly scan one short slice of read-only data, without a heap index.
fn english_index(out: &std::path::Path) {
    let path = "data/en_50k.txt";
    println!("cargo:rerun-if-changed={path}");
    let source = fs::read_to_string(path).unwrap();
    let mut groups: BTreeMap<&str, String> = BTreeMap::new();
    let mut count = 0;
    let mut common = String::new();
    for line in source.lines().take(20000) {
        let (word, frequency) = line.split_once(' ').unwrap();
        if !(3..=24).contains(&word.len()) || !word.bytes().all(|c| c.is_ascii_lowercase()) {
            continue;
        }
        // Avoid suggesting common profanity unprompted.
        if [
            "fuck",
            "shit",
            "bitch",
            "asshole",
            "bastard",
            "cunt",
            "dick",
            "piss",
            "bullshit",
            "nigg",
            "motherfuck",
            "porn",
            "cock",
            "whore",
            "slut",
        ]
        .iter()
        .any(|s| word.contains(s))
        {
            continue;
        }
        let bucket = groups.entry(&word[..2]).or_default();
        bucket.push_str(word);
        bucket.push('\n');
        if word.len() <= 7 && frequency.parse::<u32>().unwrap() >= 100_000 {
            common.push_str(word);
            common.push('\n');
        }
        count += 1;
    }
    assert!(count > 15000);
    let mut words = String::new();
    println!("cargo:rerun-if-changed=data/english-extra.txt");
    let extra = fs::read_to_string("data/english-extra.txt").unwrap();
    let mut extras = BTreeMap::<&str, String>::new();
    for word in extra.lines() {
        assert!((4..=24).contains(&word.len()) && word.bytes().all(|c| c.is_ascii_lowercase()));
        let list = extras.entry(&word[..2]).or_default();
        list.push_str(word);
        list.push('\n');
    }
    let mut offsets = Vec::new();
    for a in 'a'..='z' {
        for b in 'a'..='z' {
            offsets.push(words.len());
            if let Some(section) = groups.get(format!("{a}{b}").as_str()) {
                words.push_str(section);
            }
            // Lower priority and excluded from automatic mode detection.
            offsets.push(words.len());
            if let Some(section) = extras.get(format!("{a}{b}").as_str()) {
                words.push_str(section);
            }
        }
    }
    offsets.push(words.len());
    println!("cargo:rustc-env=RUSTYPE_ENGLISH={count}");
    fs::write(out.join("en_offsets.rs"), format!("{offsets:?}")).unwrap();
    fs::write(out.join("en.txt"), words).unwrap();
    fs::write(out.join("en_common.txt"), common).unwrap();
}
