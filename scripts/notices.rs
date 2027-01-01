//! Gather dependency notices from the locked sources, offline after cargo fetch.
use indexmap::IndexMap;
use std::{collections::HashMap, fs, path::Path, process::Command};
fn main() {
    let out = Command::new("cargo")
        .args(["metadata", "--locked", "--format-version", "1", "--offline"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let meta: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    let mut notices: IndexMap<String, Vec<String>> = IndexMap::new();
    for package in meta["packages"].as_array().unwrap() {
        if package["source"].is_null() {
            continue;
        }
        let field = |n: &str| package[n].as_str().unwrap_or_default();
        let name = format!("{} {}", field("name"), field("version"));
        let license = field("license");
        let mut record = |t: &str| {
            let text = t
                .trim()
                .lines()
                .map(str::trim_end)
                .collect::<Vec<_>>()
                .join("\n");
            notices.entry(text).or_default().push(name.clone());
        };
        // objc2 publishes the MIT terms in its upstream workspace root.
        if field("repository") == "https://github.com/madsmtm/objc2" && license.contains("MIT") {
            record(include_str!("objc2-license.txt"));
            continue;
        }
        let dir = Path::new(field("manifest_path")).parent().unwrap();
        let files: HashMap<_, _> = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let f = entry.unwrap();
                (f.file_name().to_string_lossy().to_lowercase(), f.path())
            })
            .collect();
        let path = [
            "license-mit",
            "license-mit.md",
            "license",
            "license.md",
            "license-mit.txt",
            "copying",
        ]
        .iter()
        .find_map(|&n| files.get(n))
        .unwrap_or_else(|| panic!("Missing license for {name} ({license})"));
        record(&fs::read_to_string(path).unwrap());
        if license.contains("Unicode-3.0") && license != "Unicode-3.0" {
            record(&fs::read_to_string(&files["license-unicode"]).unwrap())
        }
    }
    let mut text = include_str!("notice-header.txt").to_owned();
    for (body, packages) in notices {
        text += &format!("\n{}\n\n{body}\n", packages.join("\n"));
    }
    if std::env::args().nth(1).as_deref() == Some("--check") {
        assert!(
            fs::read_to_string("NOTICE.txt").unwrap() == text,
            "Regenerate NOTICE.txt"
        );
    } else {
        fs::write("NOTICE.txt", text).unwrap();
    }
}
