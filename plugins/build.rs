//! Compile reviewed data into immutable UTF-8 tables. No plug-in code runs in a host app.
use std::{
    collections::{BTreeMap, HashSet},
    fmt::Write,
    fs,
    path::Path,
};

pub fn compile(out: &Path) {
    println!("cargo:rerun-if-changed=plugins");
    let mut generated = String::from("&[\n");
    let mut seen = HashSet::new();
    let mut previous = String::new();
    for lang in fs::read_to_string("plugins/languages.tsv").unwrap().lines() {
        let (id, name) = lang.split_once('\t').unwrap();
        assert!(
            id > previous.as_str(),
            "Keep the language registry sorted by code"
        );
        previous = id.to_owned();
        assert!(
            id.len() == 2
                && id != "en"
                && id.bytes().all(|b| b.is_ascii_lowercase())
                && seen.insert(id.to_owned())
        );
        assert!(
            !name.is_empty() && name.chars().count() <= 20 && !name.chars().any(char::is_control)
        );
        let path = Path::new("plugins").join(id);
        let mut map = BTreeMap::new();
        let mut letters = vec![];
        for row in fs::read_to_string(path.join("letters.tsv"))
            .unwrap()
            .lines()
        {
            let (pair, fold) = row.split_once('\t').unwrap();
            let cs = pair.chars().collect::<Vec<_>>();
            assert!(
                cs.len() == 2
                    && pair.chars().all(char::is_alphabetic)
                    && fold.len() == 1
                    && fold.as_bytes()[0].is_ascii_lowercase()
            );
            for ch in &cs {
                assert!(map.insert(*ch, fold.as_bytes()[0] as char).is_none())
            }
            letters.push((cs[0], cs[1], fold.as_bytes()[0] as char));
        }
        let mut buckets: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let mut unique = HashSet::new();
        let mut glossary = String::new();
        let mut add = |text: &str| {
            assert!((2..=32).contains(&text.chars().count()), "{id}: {text}");
            let key: String = text
                .chars()
                .map(|ch| {
                    map.get(&ch)
                        .copied()
                        .unwrap_or_else(|| ch.to_ascii_lowercase())
                })
                .collect();
            assert!(
                key.bytes().all(|b| b.is_ascii_lowercase()),
                "missing letter mapping in {id}: {text}"
            );
            if unique.insert(text.to_lowercase()) {
                buckets
                    .entry(key[..2].to_string())
                    .or_default()
                    .push(format!("{key}\t{text}\n"));
            }
            key
        };
        let mut entries = HashSet::new();
        for row in fs::read_to_string(path.join("words.tsv")).unwrap().lines() {
            let parts = row.split('\t').collect::<Vec<_>>();
            assert!(parts.len() == 3 && entries.insert(row.to_string()), "{row}");
            let (word, zh, pinyin) = (parts[0], parts[1], parts[2]);
            assert!(
                !zh.is_empty()
                    && zh.chars().all(|c| matches!(c, '㐀'..='鿿'))
                    && zh.chars().count() <= 16
            );
            assert!(
                !pinyin.is_empty()
                    && pinyin.len() <= 128
                    && pinyin.chars().all(|c| c.is_alphabetic() || c == ' ')
            );
            writeln!(glossary, "{}\t{row}", add(word)).unwrap();
        }
        let extra = path.join("frequency.txt");
        if extra.exists() {
            for word in fs::read_to_string(extra).unwrap().lines() {
                add(word);
            }
        }
        let mut words = String::new();
        let mut offsets = Vec::new();
        for a in 'a'..='z' {
            for b in 'a'..='z' {
                offsets.push(words.len());
                if let Some(group) = buckets.get(&format!("{a}{b}")) {
                    for row in group {
                        words.push_str(row)
                    }
                }
            }
        }
        offsets.push(words.len());
        let code = u16::from_be_bytes(id.as_bytes().try_into().unwrap());
        writeln!(generated,"Pack{{key:\"Pack.{id}\",id:{code},name:{name:?},letters:&{letters:?},words:{words:?},offsets:&{offsets:?},glossary:{glossary:?}}},").unwrap();
    }
    generated.push(']');
    fs::write(out.join("packs.rs"), generated).unwrap();
}
