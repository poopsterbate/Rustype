//! Produce both app bundles, the launchd job and localised installer pages.
use rustype_tools::{public_key, version};
use std::{fs, io, path::PathBuf};
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#x27;")
}
fn main() -> io::Result<()> {
    let mut args = std::env::args().skip(1);
    let work = PathBuf::from(args.next().expect("Provide build directory"));
    use std::process::Command;
    let mode = args.next();
    if mode.as_deref() == Some("--pack-path") {
        println!("{}", rustype_tools::dictionary(&fs::read(work)?).display());
        return Ok(());
    }
    if mode.as_deref() == Some("--smoke") {
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let mut child = Command::new(work).arg("--test").spawn()?;
        loop {
            if let Some(status) = child.try_wait()? {
                assert!(status.success(), "Smoke test failed {status}");
                return Ok(());
            }
            if start.elapsed() > Duration::from_secs(45) {
                child.kill()?;
                child.wait()?;
                panic!("Smoke test timed out")
            }
            std::thread::sleep(Duration::from_millis(50))
        }
    }
    if mode.as_deref() == Some("--components") {
        let json = Command::new("/usr/bin/plutil")
            .args(["-convert", "json", "-o", "-"])
            .arg(&work)
            .output()?;
        assert!(json.status.success());
        let mut entries: serde_json::Value = serde_json::from_slice(&json.stdout)?;
        let components = entries.as_array_mut().unwrap();
        assert!(!components.is_empty());
        for item in components {
            item["BundleIsRelocatable"] = false.into();
            item["BundleOverwriteAction"] = "upgrade".into();
        }
        fs::write(&work, serde_json::to_vec(&entries)?)?;
        assert!(
            Command::new("/usr/bin/plutil")
                .args(["-convert", "xml1"])
                .arg(work)
                .status()?
                .success()
        );
        return Ok(());
    }
    let key = public_key();
    if mode.as_deref() == Some("--key-only") {
        return fs::write(work.join("publisher.der"), key);
    }
    let root = work.join("payload");
    for (is_input, folder, template) in [
        (
            true,
            "Library/Input Methods/Rustype.app",
            include_str!("Input.plist"),
        ),
        (
            false,
            "Applications/Rustype Settings.app",
            include_str!("Settings.plist"),
        ),
    ] {
        let contents = root.join(folder).join("Contents");
        let resources = contents.join("Resources");
        fs::create_dir_all(contents.join("MacOS"))?;
        fs::create_dir_all(&resources)?;
        fs::write(
            contents.join("Info.plist"),
            template.replace("@VERSION@", version()),
        )?;
        for (lang, name) in [
            ("en", "Rustype Settings"),
            ("zh-Hans", "Rustype 设置"),
            ("zh-Hant", "Rustype 設定"),
        ] {
            let dir = resources.join(format!("{lang}.lproj"));
            fs::create_dir_all(&dir)?;
            let title = if is_input { "Rustype 全拼" } else { name };
            fs::write(
                dir.join("InfoPlist.strings"),
                format!(
                    "\"CFBundleDisplayName\" = \"{title}\";\n\"CFBundleName\" = \"{title}\";\n"
                ),
            )?;
        }
        fs::copy("locales/ui.tsv", resources.join("ui.tsv"))?;
        fs::copy(work.join("Rustype.icns"), resources.join("Rustype.icns"))?;
        if is_input {
            fs::copy(work.join("Menu.tiff"), resources.join("Menu.tiff"))?;
            for path in [
                "LICENSE",
                "NOTICE.txt",
                "PRIVACY.md",
                "data/ENGLISH.md",
                "data/CC-BY-SA-4.0.txt",
                "data/EMOJI.md",
                "data/UNICODE-LICENSE.txt",
                "data/TWEMOJI-LICENSE.txt",
            ] {
                fs::copy(path, resources.join(path.rsplit('/').next().unwrap()))?;
            }
        } else {
            fs::copy(
                work.join("Rustype.iconset/icon_128x128.png"),
                resources.join("About.png"),
            )?;
            fs::write(resources.join("publisher.der"), &key)?;
        }
    }
    let helper = root.join("Library/Application Support/Rustype");
    fs::create_dir_all(&helper)?;
    fs::write(helper.join("publisher.der"), key)?;
    let jobs = root.join("Library/LaunchDaemons");
    fs::create_dir_all(&jobs)?;
    fs::write(
        jobs.join("io.github.poopsterbate.Rustype.Updater.plist"),
        include_bytes!("Updater.plist"),
    )?;
    for row in include_str!("installer.tsv").lines() {
        let [lang, page, title, body]: [&str; 4] =
            row.split('\t').collect::<Vec<_>>().try_into().unwrap();
        let dir = work.join("localized").join(format!("{lang}.lproj"));
        fs::create_dir_all(&dir)?;
        fs::write(
            dir.join(format!("{page}.html")),
            format!(
                r#"<html><head><meta charset="utf-8"><style>html{{color-scheme:light dark}}body{{font:14px -apple-system;padding:12px;line-height:1.5}}</style></head><body><h2>{}</h2><p>{}</p></body></html>"#,
                escape(title),
                escape(body)
            ),
        )?;
    }
    Ok(())
}
