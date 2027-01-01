//! Build deterministic alias and image indexes from local Unicode, CLDR and Twemoji data.
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    path::Path,
};
fn glyph(code: &str, separator: char) -> String {
    code.split(separator)
        .map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap())
        .collect()
}
fn normalize(s: &str) -> String {
    s.replace('\u{fe0f}', "")
}
fn han(c: char) -> bool {
    ('\u{3400}'..='\u{9fff}').contains(&c)
}
fn alias(s: &str) -> bool {
    ((2..=80).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_lowercase()))
        || ((1..=16).contains(&s.chars().count()) && s.chars().all(han))
}
fn index(name: &str, data: &BTreeMap<String, String>) {
    let mut lines = data
        .iter()
        .map(|(k, v)| format!("{k}\t{v}\n"))
        .collect::<Vec<_>>();
    lines.sort();
    fs::write(format!("data/{name}.tsv"), lines.concat()).unwrap();
}
fn main() {
    let dir = Path::new("artifacts/twemoji-17.0.3/assets/72x72");
    let mut sprites = BTreeMap::new();
    let mut paths = fs::read_dir(dir)
        .unwrap()
        .map(|p| p.unwrap().path())
        .collect::<Vec<_>>();
    paths.sort();
    for path in paths {
        if path.extension().is_some_and(|s| s == "png") {
            let icon = glyph(path.file_stem().unwrap().to_str().unwrap(), '-');
            sprites.insert(normalize(&icon), path);
        }
    }
    let mut glyphs = HashMap::new();
    let mut icons = BTreeMap::new();
    let mut images = Vec::new();
    for line in fs::read_to_string("artifacts/emoji-test17.txt")
        .unwrap()
        .lines()
    {
        let Some((seq, status)) = line.split_once(';') else {
            continue;
        };
        if status.split('#').next().unwrap().trim() != "fully-qualified" {
            continue;
        }
        let symbol = glyph(seq.trim(), ' ');
        let key = normalize(&symbol);
        let image = fs::read(&sprites[&key]).unwrap();
        icons.insert(symbol.clone(), format!("{}:{}", images.len(), image.len()));
        glyphs.insert(key, symbol);
        images.extend(image);
    }
    let mut keys = BTreeMap::new();
    let mut add = |name: &str, raw: &str| {
        if alias(name)
            && let Some(icon) = glyphs.get(&normalize(raw))
        {
            keys.entry(name.to_owned()).or_insert_with(|| icon.clone());
        }
    };
    for row in include_str!("aliases.tsv")
        .lines()
        .chain(include_str!("../data/emoji.txt").lines())
    {
        let mut parts = row.split_whitespace();
        if let Some(name) = parts.next() {
            for icon in parts {
                add(name, icon)
            }
        }
    }
    let mut synonyms: HashMap<String, HashSet<&str>> = HashMap::new();
    for lang in ["", "zh-"] {
        let read = |file: &str| {
            serde_json::from_slice::<Value>(
                &fs::read(format!("artifacts/{lang}{file}.json")).unwrap(),
            )
            .unwrap()
        };
        let mut data = read("annotations")["annotations"]["annotations"]
            .as_object()
            .unwrap()
            .clone();
        data.extend(
            read("derived")["annotationsDerived"]["annotations"]
                .as_object()
                .unwrap()
                .clone(),
        );
        for (raw, item) in data {
            let Some(icon) = glyphs.get(&normalize(&raw)) else {
                continue;
            };
            let name = item["tts"][0].as_str().unwrap_or_default();
            if !lang.is_empty() {
                add(&name.chars().filter(|&c| han(c)).collect::<String>(), icon);
                continue;
            }
            let lower = name.to_lowercase();
            let key: String = lower
                .strip_prefix("flag: ")
                .unwrap_or(&lower)
                .chars()
                .filter(char::is_ascii_lowercase)
                .collect();
            add(&key, icon);
            if name.starts_with("flag: ") {
                add(&format!("{key}flag"), icon)
            }
            if icon
                .chars()
                .any(|c| ('\u{1f3fb}'..='\u{1f3ff}').contains(&c))
            {
                continue;
            }
            for word in item["default"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                if word != "test"
                    && (3..=20).contains(&word.len())
                    && word.bytes().all(|c| c.is_ascii_lowercase())
                {
                    synonyms.entry(word.into()).or_default().insert(icon);
                }
            }
        }
    }
    for (word, set) in synonyms {
        if set.len() == 1 {
            add(&word, set.into_iter().next().unwrap())
        }
    }
    let reachable: HashSet<_> = keys.values().collect();
    for icon in icons.keys() {
        assert!(reachable.contains(icon), "Missing keyword for {icon}")
    }
    index("emoji-keys", &keys);
    index("emoji-icons", &icons);
    fs::write("data/emoji.pngs", &images).unwrap();
    println!(
        "{} names, {} emoji, {} bytes",
        keys.len(),
        icons.len(),
        images.len()
    );
}
#[test]
fn valid_names() {
    assert!(alias("北京") && alias("yes"));
    assert!(!alias("a") && !alias("xyz1"))
}
