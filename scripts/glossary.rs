//! Build the offline bilingual index from a local CC-CEDICT export.
use flate2::read::MultiGzDecoder;
use indexmap::IndexMap;
use regex::Regex;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, HashMap, HashSet},
    fs::{self, File},
    io::{BufRead, BufReader, BufWriter, Write},
    sync::LazyLock,
};
use unicode_normalization::UnicodeNormalization;
type Page = (String, String);
type Priority = (bool, bool, bool, bool);
struct Reading {
    priority: Priority,
    word: String,
    tones: String,
    senses: Vec<String>,
}
fn marked(syl: &str) -> String {
    let (base, tone) = syl.split_at(syl.len() - 1);
    let tone = (tone.as_bytes()[0] - b'1') as usize;
    let mut out = base.to_owned();
    if tone < 4
        && let Some(v) = "aeo"
            .chars()
            .find(|&c| base.contains(c))
            .or_else(|| base.chars().rev().find(|&c| "aeiouv".contains(c)))
    {
        let marks = ["āáǎà", "ēéěè", "īíǐì", "ōóǒò", "ūúǔù", "ǖǘǚǜ"]["aeiouv".find(v).unwrap()];
        out = out.replacen(v, &marks.chars().nth(tone).unwrap().to_string(), 1)
    }
    out.replace('v', "ü")
}
fn meanings(definition: &str) -> Vec<String> {
    static PATTERNS: LazyLock<[Regex; 4]> = LazyLock::new(|| {
        [
            r"\s*\[[^\]]+\]",
            r"\s*\([^()]*[\x{3400}-\x{9fff}][^()]*\)",
            r"^(?:\([^()]+\)\s*)+([a-zA-Z])",
            r"^\((?:neologism|slang|coll\.|Internet slang|abbr\.|old|archaic)[^()]*\)$",
        ]
        .map(|s| Regex::new(s).unwrap())
    });
    definition
        .trim_matches('/')
        .split('/')
        .filter_map(|sense| {
            if [
                "CL:",
                "also written ",
                "variant of ",
                "see ",
                "used in ",
                "old variant",
            ]
            .iter()
            .any(|p| sense.starts_with(p))
            {
                return None;
            }
            let slang = sense
                .chars()
                .take(90)
                .collect::<String>()
                .to_lowercase()
                .contains("slang");
            let text =
                PATTERNS[0].replace_all(sense.strip_prefix("(bound form) ").unwrap_or(sense), "");
            let text = PATTERNS[1].replace_all(text.trim(), "");
            let text = PATTERNS[2].replace(text.trim(), "$1");
            if text.is_empty()
                || PATTERNS[3].is_match(&text)
                || text.chars().any(|c| c > '\u{2fff}')
            {
                return None;
            }
            Some(if slang {
                format!("(slang) {text}")
            } else {
                text.into_owned()
            })
        })
        .collect()
}
fn dictionary(path: &str) -> IndexMap<String, Reading> {
    let row = Regex::new(r"^\S+ ([\x{3400}-\x{9fff}]+) \[([^\]]+)\] /(.*)/$").unwrap();
    let valid = Regex::new("^[a-z]+[1-5]$").unwrap();
    let mut words = IndexMap::<String, Reading>::new();
    for line in BufReader::new(MultiGzDecoder::new(File::open(path).unwrap())).lines() {
        let line = line.unwrap();
        let Some(caps) = row.captures(line.trim()) else {
            continue;
        };
        let (_, [word, roman, definition]) = caps.extract();
        if word == "创" && roman != "chuang4" {
            continue;
        }
        let code = roman.to_lowercase().replace("u:", "v");
        let syls = code.split_whitespace().collect::<Vec<_>>();
        if syls.len() != word.chars().count() || !syls.iter().all(|s| valid.is_match(s)) {
            continue;
        }
        let key = word.to_owned() + &syls.iter().map(|s| &s[..s.len() - 1]).collect::<String>();
        let senses = meanings(definition);
        let neutral = syls.len() == 1
            && !matches!(
                key.as_str(),
                "的de" | "了le" | "子zi" | "吗ma" | "们men" | "吧ba" | "呢ne"
            )
            && roman.ends_with('5');
        let priority = (
            senses.is_empty(),
            definition.starts_with("surname "),
            roman.chars().next().unwrap().is_uppercase(),
            neutral,
        );
        if words.get(&key).is_none_or(|r| priority < r.priority) {
            let tones = syls.iter().map(|s| marked(s)).collect::<Vec<_>>().join(" ");
            words.insert(
                key,
                Reading {
                    priority,
                    tones,
                    word: word.into(),
                    senses,
                },
            );
        }
    }
    words
}
fn compact(text: &str) -> String {
    let s = if text.chars().count() > 48 {
        text.split("; ").next().unwrap()
    } else {
        text
    };
    if s.chars().count() <= 62 {
        return s.into();
    }
    let prefix = s.chars().take(60).collect::<String>();
    format!(
        "{}…",
        prefix.rsplit_once(' ').map_or(prefix.as_str(), |p| p.0)
    )
}
fn pairs(text: &str) -> HashMap<&str, &str> {
    text.lines().map(|s| s.split_once('\t').unwrap()).collect()
}
fn main() {
    let mut frequency = HashMap::<String, u64>::new();
    let mut allowed = HashSet::new();
    for name in ["8105", "base", "ext", "places"] {
        for line in fs::read_to_string(format!("data/{name}.dict.yaml"))
            .unwrap()
            .lines()
        {
            let mut parts = line.split('\t');
            let (Some(word), Some(code), Some(weight)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            allowed.insert(word.to_owned() + &code.replace(' ', ""));
            if matches!(name, "8105" | "base")
                && let Ok(n) = weight.parse::<u64>()
            {
                let f = frequency.entry(word.into()).or_default();
                *f = (*f).max(n)
            }
        }
    }
    let plain = pairs(include_str!("plain.tsv"));
    let preferred = pairs(include_str!("preferred.tsv"));
    let words = dictionary(
        &std::env::args()
            .nth(1)
            .expect("Supply a local cedict.gz file"),
    );
    let mut english: HashSet<&str> = include_str!("../data/english-extra.txt").lines().collect();
    english.extend(
        include_str!("../data/en_50k.txt")
            .lines()
            .take(20000)
            .filter_map(|s| s.split_whitespace().next()),
    );
    let mut rows = BTreeMap::<String, Vec<Page>>::new();
    let mut reverse = HashMap::<String, Vec<_>>::new();
    let mut readings = HashMap::new();
    let detail = Regex::new(r"\s*\([^()]*\)").unwrap();
    for (key, reading) in words {
        let Reading {
            word,
            tones,
            senses,
            ..
        } = reading;
        if allowed.contains(&key) {
            readings
                .entry(word.clone())
                .or_insert_with(|| tones.clone());
            let mut pages = Vec::new();
            for sense in &senses {
                let page = (tones.clone(), compact(sense));
                if !pages.contains(&page) {
                    pages.push(page)
                }
                if pages.len() == 5 {
                    break;
                }
            }
            if let Some(&s) = plain.get(key.as_str()) {
                pages = vec![(tones.clone(), s.to_string())]
            }
            if pages.is_empty() {
                pages.push((tones.clone(), "-".into()))
            }
            rows.insert(key, pages);
        }
        for (n, sense) in senses.iter().take(5).enumerate() {
            for bit in sense.to_lowercase().split("; ") {
                let text = detail.replace_all(bit, "");
                let en = text.trim().strip_prefix("to ").unwrap_or(text.trim());
                if en == "the"
                    || !(2..=25).contains(&en.len())
                    || !en.bytes().all(|b| b.is_ascii_lowercase())
                    || !english.contains(en)
                {
                    continue;
                }
                let rank = (
                    n == 0,
                    *frequency.get(&word).unwrap_or(&0),
                    Reverse(n),
                    Reverse(word.chars().count()),
                );
                reverse
                    .entry(en.into())
                    .or_default()
                    .push((rank, tones.clone(), word.clone()));
            }
        }
    }
    let station = "杭州东站hangzhoudongzhan";
    if allowed.contains(station) {
        rows.insert(
            station.into(),
            vec![("háng zhōu dōng zhàn".into(), "Hangzhou East Station".into())],
        );
    }
    for (en, mut matches) in reverse {
        matches.sort_by_key(|m| Reverse(m.0));
        let mut pages = Vec::<Page>::new();
        for (rank, tones, word) in matches {
            if !pages.is_empty() && (!rank.0 || rank.1 < 5000 || word.chars().count() < 2) {
                continue;
            }
            if !pages.iter().any(|p| p.1 == word) {
                pages.push((tones, word))
            }
            if pages.len() == 3 {
                break;
            }
        }
        rows.insert(en, pages);
    }
    for (en, word) in preferred {
        if english.contains(en)
            && let Some(tones) = readings.get(word)
        {
            rows.insert(en.into(), vec![(tones.clone(), word.into())]);
        }
    }
    let mut edits = HashMap::<String, Vec<Page>>::new();
    for line in include_str!("meanings.tsv")
        .lines()
        .filter(|s| !s.is_empty() && !s.starts_with('#'))
    {
        let [word, tones, glosses]: [&str; 3] =
            line.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let mut key = word.to_owned();
        if !word.is_ascii() {
            key.extend(
                tones
                    .nfd()
                    .collect::<String>()
                    .replace("u\u{308}", "v")
                    .chars()
                    .filter(|c| c.is_alphabetic()),
            );
            assert!(allowed.contains(&key), "{key}");
        }
        let pages = edits.entry(key).or_default();
        for gloss in glosses.split('|') {
            let entry = (tones.to_string(), gloss.to_string());
            assert!(!gloss.is_empty() && !pages.contains(&entry));
            pages.push(entry)
        }
    }
    rows.extend(edits);
    assert_eq!(rows["number"][0], ("shù zì".into(), "数字".into()));
    for (key, expected) in [
        ("你好nihao", "nǐ hǎo"),
        ("银行yinhang", "yín háng"),
        ("绿lv", "lǜ"),
    ] {
        assert_eq!(rows[key][0].0, expected)
    }
    let mut file = BufWriter::new(File::create("data/glossary.tsv").unwrap());
    for (key, pages) in &rows {
        for (tones, sense) in pages {
            writeln!(file, "{key}\t{tones}\t{sense}").unwrap()
        }
    }
    file.flush().unwrap();
    println!(
        "{} keys, {} records, {} with alternatives",
        rows.len(),
        rows.values().map(Vec::len).sum::<usize>(),
        rows.values().filter(|v| v.len() > 1).count()
    );
}
#[test]
fn tone_marks() {
    assert_eq!(
        [
            marked("lv4"),
            marked("liu2"),
            marked("shui3"),
            marked("de5")
        ],
        ["lǜ", "liú", "shuǐ", "de"]
    )
}
