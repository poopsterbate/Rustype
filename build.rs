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

fn spelling_key(parts: &[&str]) -> (String, u64) {
    let mut bits = 0;
    let mut key = String::new();
    for s in parts {
        key.push_str(s);
        bits |= 1u64 << key.len();
    }
    (key, bits)
}

// Breadth-first order makes each node's children consecutive. The low 26
// bits select letters. Bit 26 finishes a standalone syllable, bit 27 also
// accepts rare readings used inside dictionary phrases. The last two
// numbers bound the standalone completions in syllables.txt.
fn write_syllable_index<'a>(
    out: &std::path::Path,
    standalone: &BTreeSet<String>,
    readings: impl Iterator<Item = &'a str>,
) {
    let mut nodes = BTreeMap::<(usize, &str), u32>::new();
    for s in readings.collect::<BTreeSet<_>>() {
        assert!((1..=6).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase()));
        for (i, b) in s.bytes().enumerate() {
            *nodes.entry((i, &s[..i])).or_default() |= 1 << (b - b'a');
        }
        *nodes.entry((s.len(), s)).or_default() |= 1 << 27;
    }
    let words = standalone.iter().map(String::as_str).collect::<Vec<_>>();
    assert!(words.iter().all(|s| nodes.contains_key(&(s.len(), *s))));
    let mut base = 1usize;
    let mut table = Vec::new();
    for ((_, s), mut flags) in nodes {
        let first = words.partition_point(|word| *word < s);
        let last = first
            + words[first..]
                .iter()
                .take_while(|word| word.starts_with(s))
                .count();
        if words.get(first) == Some(&s) {
            flags |= 1 << 26;
        }
        table.push((flags, base, first, last));
        base += (flags & ((1 << 26) - 1)).count_ones() as usize;
    }
    assert_eq!(base, table.len());
    fs::write(
        out.join("syllable_index.rs"),
        format!("static NODES:&[(u32,u16,u16,u16)]=&{table:?};"),
    )
    .unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=src/spelling.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    english_index(&out);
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
    // The typed letters and the output string describe the same sequence
    // of readings. Store each (character, syllable) once in a small alphabet.
    // Sentence-only spans may combine valid character readings, but must
    // never turn into a new standalone word, abbreviation or prediction.
    let mut readings = BTreeMap::<char, Vec<(u32, String)>>::new();
    let mut known = BTreeSet::new();

    for (code, weight, text, ends) in &rows {
        if ends.count_ones() == 1 {
            readings
                .entry(text.chars().next().unwrap())
                .or_default()
                .push((weight.0, code.clone()));
        }
        if ids.contains_key(text.as_str()) {
            known.insert(text.as_str());
        }
    }
    for options in readings.values_mut() {
        options.sort_by(|a, b| b.cmp(a));
    }
    let mut extra = Vec::new();
    for text in vocab.lines().skip(1) {
        if known.contains(text) || !(2..=6).contains(&text.chars().count()) {
            continue;
        }
        let Some(parts) = text
            .chars()
            .map(|ch| readings.get(&ch).map(|r| r[0].1.as_str()))
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let (code, ends) = spelling_key(&parts);
        extra.push((code, std::cmp::Reverse(1), text.to_string(), ends));
    }
    // Score adjacent characters as a unit even when a polyphonic character
    // uses a different common reading. Apply a penalty at sentence time.
    let mut variants = BTreeSet::new();
    for (code, _, text, ends) in rows.iter().chain(&extra) {
        if !ids.contains_key(text.as_str()) || !(2..=6).contains(&ends.count_ones()) {
            continue;
        }
        let mut start = 0;
        for (ch, end) in text
            .chars()
            .zip((1..=code.len()).filter(|j| ends & (1 << j) != 0))
        {
            if let Some(options) = readings.get(&ch) {
                for (weight, syllable) in options {
                    if *weight < 3000 || syllable == &code[start..end] {
                        continue;
                    }
                    let mut new = code.clone();
                    new.replace_range(start..end, syllable);
                    let bits = (ends & ((2u64 << start) - 1))
                        | ((ends >> end) << (start + syllable.len()));
                    variants.insert((new, std::cmp::Reverse(0), text.clone(), bits));
                }
            }
            start = end;
        }
    }
    let normal: HashSet<_> = rows
        .iter()
        .filter(|r| ids.contains_key(r.2.as_str()))
        .map(|r| (&r.0, &r.2))
        .collect();
    extra.extend(
        variants
            .into_iter()
            .filter(|r| !normal.contains(&(&r.0, &r.2))),
    );
    let normal_count = rows.len();
    rows.extend(extra);
    let mut glyphs = std::collections::HashMap::<(char, String), u16>::new();
    let mut symbols = Vec::new();
    let mut buf = Vec::new();
    let mut short = Vec::new();
    let mut offsets = Vec::new();
    let mut groups = BTreeMap::new();
    let mut previous = "";
    let mut slot = 0u32;
    let mut order: Vec<_> = (0..rows.len()).collect();
    order.sort_unstable_by_key(|&i| {
        let (code, weight, text, ends) = &rows[i];
        (
            spelling::prefix(code.as_bytes()),
            code.len(),
            code,
            i >= normal_count,
            weight,
            text,
            ends,
        )
    });
    for i in order {
        let (code, weight, text, ends) = &rows[i];
        let only = i >= normal_count;
        if previous != code {
            groups
                .entry((spelling::prefix(code.as_bytes()), code.len()))
                .or_insert(offsets.len() as u32);
            offsets.push(buf.len() as u32);
            previous = code;
            slot = 0;
        }
        let n = ends.count_ones();
        let floor = match n {
            2 => 0,
            3 => 500,
            _ => 10000,
        };
        if !only
            && weight.0 >= floor
            && slot < 256
            && let Some(key) = spelling::initials(code, *ends)
        {
            let group = offsets.len() - 1;
            assert!(group < 1 << 24);
            let rank = if matches!(text.as_str(), "神经病" | "你好") {
                u32::MAX
            } else {
                // The lexicon caps many common words near the same frequency.
                // Break those ties with the independent corpus word rank.
                if weight.0 >= 500_000 {
                    500_000
                        + u32::from(u16::MAX - ids.get(text.as_str()).copied().unwrap_or(u16::MAX))
                } else {
                    weight.0
                }
            };
            short.push((
                key,
                std::cmp::Reverse(rank),
                ((group as u32) << 8) | slot,
                n,
            ));
        }
        slot += 1;
        let id = ids.get(text.as_str());
        buf.push(n as u8 | if id.is_some() { 128 } else { 0 } | if only { 64 } else { 0 });
        let mut start = 0;
        for (ch, end) in text
            .chars()
            .zip((1..=code.len()).filter(|j| ends & (1 << j) != 0))
        {
            let syllable = &code[start..end];
            let id = glyphs.entry((ch, syllable.to_owned())).or_insert_with(|| {
                let index = u16::try_from(symbols.len() / 12).unwrap();
                let mut record = [0u8; 12];
                record[..4].copy_from_slice(&(ch as u32).to_le_bytes());
                assert!(syllable.len() <= 6);
                // Divide a single character's probability among its readings.
                if let Some(options) = readings.get(&ch) {
                    let total = options.iter().map(|r| r.0 as u64).sum::<u64>();
                    let freq = options
                        .iter()
                        .find(|r| r.1 == syllable)
                        .map_or(1, |r| r.0.max(1));
                    record[11] = ((total as f64 / freq as f64).ln() * 8.)
                        .round()
                        .clamp(0., 40.) as u8;
                }
                record[4] = syllable.len() as u8;
                record[5..5 + syllable.len()].copy_from_slice(syllable.as_bytes());
                symbols.extend(record);
                index
            });
            buf.extend(id.to_le_bytes());
            start = end;
        }
        assert_eq!(start, code.len());
        if let Some(id) = id {
            buf.extend(id.to_le_bytes());
        }
        let mut w = weight.0;
        while w >= 128 {
            buf.push((w as u8) | 128);
            w >>= 7;
        }
        buf.push(w as u8);
    }
    offsets.push(buf.len() as u32);
    // Each occupied prefix has a small directory by spelling length. A
    // missing length rejects a lookup without paging in any word records.
    let mut index = vec![0u8; 8 + spelling::PREFIXES * 4];
    let mut next = (offsets.len() - 1) as u32;
    for prefix in (0..spelling::PREFIXES).rev() {
        let Some(((_, max), _)) = groups.range((prefix, 0)..=(prefix, 63)).next_back() else {
            continue;
        };
        let off = index.len() as u32;
        index[8 + prefix * 4..12 + prefix * 4].copy_from_slice(&off.to_le_bytes());
        index.push(*max as u8);
        let mut directory = vec![next; max + 2];
        for len in (1..=*max).rev() {
            if let Some(value) = groups.get(&(prefix, len)) {
                next = *value;
            }
            directory[len] = next;
        }
        for pos in directory {
            index.extend(pos.to_le_bytes());
        }
    }
    // Most blocks of 16 spellings span under 256 bytes. Keep the rare
    // dense blocks (many homophones) in a separate table of wide offsets.
    let at = index.len() as u32;
    index[..4].copy_from_slice(&at.to_le_bytes());
    let mut wide = Vec::new();
    for block in offsets.chunks(16) {
        let mut local = [0u8; 16];
        if block.last().unwrap() - block[0] <= u8::MAX as u32 {
            index.extend(block[0].to_le_bytes());
            for (slot, &offset) in local.iter_mut().zip(block) {
                *slot = (offset - block[0]) as u8;
            }
        } else {
            index.extend((0x8000_0000 | wide.len() as u32).to_le_bytes());
            for &offset in block {
                wide.extend(offset.to_le_bytes());
            }
        }
        index.extend(local);
    }
    let wide_start = index.len() as u32;
    index[4..8].copy_from_slice(&wide_start.to_le_bytes());
    index.extend(wide);
    println!("cargo:rerun-if-changed=data/emoji.pngs");
    use std::hash::{DefaultHasher, Hasher};
    let mut pack = vec![0u8; 8];
    pack.extend(symbols);
    let directory = pack.len();
    pack.extend(index);
    let words = pack.len();
    pack.extend(buf);
    let shortcuts = pack.len();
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
    // AppKit and IBus render emoji natively. Keep the candidate keys.
    let native_emoji = match env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("macos") => env::var_os("CARGO_FEATURE_SHARED_DATA").is_some(),
        Ok("linux") => env::var_os("CARGO_FEATURE_IBUS").is_some(),
        _ => false,
    };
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
    let mut primary = BTreeMap::new();
    let mut singles = BTreeMap::new();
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
        let record_start = records.len();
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
        if !word.is_ascii() {
            if word.chars().count() == 1 {
                singles.entry(key).or_insert(pinyin);
            }
            primary
                .entry((word, key))
                .or_insert((record_start, records.len(), pinyin));
        }
        records.extend(meaning.as_bytes());
    }
    entries.extend(u32::try_from(records.len()).unwrap().to_le_bytes());
    // Keep pronunciations on the typing path separate from cold glosses.
    // Most phrases use the default tones for every constituent character.
    let mut starts = Vec::new();
    let mut hints = Vec::new();
    for ((word, _), (a, b, pinyin)) in primary {
        let simple = word.chars().count() > 1
            && word.chars().count() == pinyin.split_whitespace().count()
            && word
                .chars()
                .zip(pinyin.split_whitespace())
                .all(|(ch, syl)| {
                    let pos = references + sounds[syl] as usize;
                    let plain =
                        std::str::from_utf8(&pack[pos + 2..pos + 2 + pack[pos] as usize]).unwrap();
                    singles.get(format!("{ch}{plain}").as_str()) == Some(&syl)
                });
        if !simple {
            starts.extend((hints.len() as u32).to_le_bytes());
            hints.extend_from_slice(&records[a..b]);
        }
    }
    starts.extend((hints.len() as u32).to_le_bytes());
    let hint_index = pack.len();
    pack.extend(starts);
    let hint_records = pack.len();
    pack.extend(hints);
    let glossary_index = pack.len();
    pack.extend(entries);
    let definitions = pack.len();
    pack.extend(records);
    let mut hash = DefaultHasher::new();
    hash.write(&pack[8..]);
    let id = hash.finish();
    pack[..8].copy_from_slice(&id.to_le_bytes());
    fs::write(out.join("layout.rs"), format!(
        "const DIRECTORY: usize = {directory}; const WORDS: usize = {words}; const SHORTCUTS: usize = {shortcuts}; const CONTEXT: usize = {context}; const ICONS: usize = {icons}; const REFERENCES: usize = {references}; const HINT_INDEX:usize={hint_index}; const HINT_RECORDS:usize={hint_records}; const GLOSSARY_INDEX: usize = {glossary_index}; const DEFINITIONS: usize = {definitions}; const LENGTH: usize = {}; const BUILD: u64 = {id};",pack.len())).unwrap();
    fs::write(out.join("Rustype.dat"), pack).unwrap();
    write_syllable_index(&out, &syllables, glyphs.keys().map(|(_, s)| s.as_str()));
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
