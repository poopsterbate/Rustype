use std::path::Path;

// Existing updaters stage the verified file in a private mkdtemp directory.
// Keep ordinary command-line / managed installs noninteractive.
pub fn scheduled(path: &Path) -> bool {
    let Ok(relative) = path
        .strip_prefix("/private/var/tmp")
        .or_else(|_| path.strip_prefix("/var/tmp"))
    else {
        return false;
    };
    let mut parts = relative.iter();
    let Some(suffix) = parts
        .next()
        .and_then(|s| s.to_str())
        .and_then(|s| s.strip_prefix("rustype."))
    else {
        return false;
    };
    suffix.len() == 6
        && suffix.bytes().all(|b| b.is_ascii_alphanumeric())
        && parts.next().is_some_and(|name| name == "Rustype.pkg")
}

#[cfg(test)]
#[test]
fn recognizes_existing_updater_staging_only() {
    for path in [
        "/private/var/tmp/rustype.Qc98Kp/Rustype.pkg",
        "/var/tmp/rustype.1234AB/Rustype.pkg/Contents/RustypeCore.pkg",
    ] {
        assert!(scheduled(Path::new(path)));
    }
    for path in [
        "/tmp/Rustype.pkg",
        "/Users/me/Downloads/Rustype.pkg",
        "/var/tmp/rustype.abc123/Other.pkg",
        "/var/tmp/manual/Rustype.pkg",
    ] {
        assert!(!scheduled(Path::new(path)));
    }
}
