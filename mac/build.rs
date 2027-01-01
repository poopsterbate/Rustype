fn main() {
    println!("cargo:rerun-if-changed=../Cargo.toml");
    let root = include_str!("../Cargo.toml");
    let version = root
        .lines()
        .find_map(|l| l.strip_prefix("version = "))
        .unwrap()
        .trim_matches('"');
    println!("cargo:rustc-env=RT_VERSION={version}");
    println!("cargo:rerun-if-env-changed=RUSTYPE_TYPING_ID");
    let id =
        std::env::var("RUSTYPE_TYPING_ID").unwrap_or_else(|_| "000000000000000000000000".into());
    assert!(
        id.len() == 24
            && id
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    );
    println!("cargo:rustc-env=RUSTYPE_TYPING_ID={id}");
}
