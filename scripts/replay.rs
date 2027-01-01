//! Reproduce the pinned UD Chinese GSDSimp benchmark without touching user history.
use indexmap::IndexMap;
use sha2::{Digest, Sha256};
use std::{fs, path::Path};
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};
fn normalize(text: &str) -> String {
    text.to_lowercase()
        .nfd()
        .collect::<String>()
        .replace("u\u{308}", "v")
        .chars()
        .filter(|&c| !is_combining_mark(c) && !matches!(c, '\'' | '’'))
        .collect()
}
fn passages(source: &str) -> IndexMap<String, String> {
    let mut rows = IndexMap::new();
    let mut text = String::new();
    let mut code = String::new();
    let mut valid = true;
    for line in source.lines().chain([""]) {
        if line.starts_with('#') {
            continue;
        }
        let parts: Vec<_> = line.split('\t').collect();
        if parts.len() == 10
            && !parts[1].is_empty()
            && parts[1].chars().all(|c| ('一'..='鿿').contains(&c))
        {
            text.push_str(parts[1]);
            match parts[9]
                .split('|')
                .find_map(|s| s.strip_prefix("Translit="))
                .filter(|s| !s.is_empty())
            {
                Some(s) => code += &normalize(s),
                None => valid = false,
            }
        } else {
            if valid
                && (4..=12).contains(&text.chars().count())
                && (1..=60).contains(&code.len())
                && code.bytes().all(|c| c.is_ascii_lowercase())
            {
                rows.insert(std::mem::take(&mut text), std::mem::take(&mut code));
            }
            text.clear();
            code.clear();
            valid = true;
        }
    }
    rows
}
fn read(path: &str, digest: &str) -> IndexMap<String, String> {
    let text = fs::read_to_string(path).unwrap();
    assert_eq!(
        format!("{:x}", Sha256::digest(text.as_bytes())),
        digest,
        "Unexpected data in {path}. See docs/benchmark.md"
    );
    passages(&text)
}
fn main() {
    let a: Vec<_> = std::env::args().skip(1).collect();
    assert!(
        matches!(a.len(), 1 | 3),
        "Supply test, optionally followed by dev and train."
    );
    let test = read(
        &a[0],
        "5af5c5b74afb334f2d4f6e95e32764a22569c809726edaa2be59761616452f0b",
    );
    let (rows, expected) = if a.len() == 1 {
        (test, (735, 16717))
    } else {
        let dev = read(
            &a[1],
            "bd494a95dc3ba35005141daf44f35f51b5bc3497c6921fc2af419313e01857b1",
        );
        let mut train = read(
            &a[2],
            "afa9d230acde5173c779d9a1b270a1da0c2174df47fbc74151c4c9958d113d02",
        );
        train.retain(|word, _| !test.contains_key(word) && !dev.contains_key(word));
        (train, (5938, 135946))
    };
    assert_eq!(
        (rows.len(), rows.values().map(String::len).sum::<usize>()),
        expected
    );
    let out = Path::new("artifacts/replay");
    fs::create_dir_all(out).unwrap();
    let lines = rows
        .iter()
        .map(|(word, code)| format!("ud{} {code} {word}\n", word.chars().count()))
        .collect::<String>();
    #[cfg(windows)]
    let lines = lines.replace('\n', "\r\n");
    fs::write(out.join("ud.txt"), lines).unwrap();
    fs::copy("docs/benchmark-cases.txt", out.join("cases.txt")).unwrap();
}
#[test]
fn tones() {
    assert_eq!(normalize("Lǜ’āN"), "lvan")
}
