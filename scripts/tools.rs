//! Shared inputs for release tools. Neither the tools nor their dependencies ship in the IME.
use base64::{Engine, engine::general_purpose::STANDARD};
pub fn version() -> &'static str {
    include_str!("../Cargo.toml")
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .unwrap()
        .trim_matches('"')
}
pub fn public_key() -> Vec<u8> {
    fn tlv(tag: u8, bytes: &[u8]) -> Vec<u8> {
        let mut result = vec![tag];
        if bytes.len() < 128 {
            result.push(bytes.len() as u8)
        } else {
            result.push(0x82);
            result.extend(u16::try_from(bytes.len()).unwrap().to_be_bytes());
        }
        result.extend(bytes);
        result
    }
    let xml = roxmltree::Document::parse(include_str!("../desktop/publisher.xml")).unwrap();
    let mut out = Vec::new();
    for name in ["Modulus", "Exponent"] {
        let raw = xml
            .root_element()
            .children()
            .find(|n| n.has_tag_name(name))
            .unwrap()
            .text()
            .unwrap();
        let mut n = STANDARD.decode(raw).unwrap();
        if n[0] >= 128 {
            n.insert(0, 0)
        }
        out.extend(tlv(2, &n));
    }
    tlv(48, &out)
}
#[test]
fn publisher() {
    let key = public_key();
    assert_eq!(key.len(), 398);
    assert!(key.ends_with(&[2, 3, 1, 0, 1]));
}

/// A build may produce several Cargo build-script records. Use the directory Cargo actually selected.
pub fn dictionary(log: &[u8]) -> std::path::PathBuf {
    for line in log.split(|&b| b == b'\n').filter(|s| !s.is_empty()) {
        let record: serde_json::Value = serde_json::from_slice(line).unwrap();
        if record["reason"] == "build-script-executed"
            && let Some(dir) = record["out_dir"].as_str()
        {
            let path = std::path::Path::new(dir).join("Rustype.dat");
            if path.is_file() {
                return path;
            }
        }
    }
    panic!("Rustype.dat not built")
}
