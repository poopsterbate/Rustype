//! Read-only productbuild inspection on the signing machine. Never extract archive paths.
use flate2::read::{MultiGzDecoder, ZlibDecoder};
use roxmltree::{Document, Node};
use std::{collections::BTreeMap, fs, io::Read};
fn be(raw: &[u8], at: usize) -> usize {
    u32::from_be_bytes(raw[at..at + 4].try_into().unwrap()) as usize
}
fn large(raw: &[u8], at: usize) -> usize {
    u64::from_be_bytes(raw[at..at + 8].try_into().unwrap())
        .try_into()
        .unwrap()
}
fn inflate(reader: impl Read, limit: usize) -> Vec<u8> {
    assert!(limit <= 200_000_000);
    let mut data = Vec::new();
    reader
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .unwrap();
    assert!(data.len() <= limit);
    data
}
fn xml(raw: &[u8]) -> Document<'_> {
    let text = std::str::from_utf8(raw).unwrap();
    // Ignore the external DTD reference in Apple property lists.
    let text = if let Some((_, tail)) = text.split_once("<!DOCTYPE plist") {
        tail.split_once('>').unwrap().1
    } else {
        text
    };
    Document::parse(text).unwrap()
}
fn child<'a, 'b>(node: Node<'a, 'b>, name: &str) -> Node<'a, 'b> {
    node.children().find(|n| n.has_tag_name(name)).unwrap()
}
fn collect(parent: Node<'_, '_>, prefix: &str, heap: &[u8], files: &mut BTreeMap<String, Vec<u8>>) {
    for node in parent.children().filter(|n| n.has_tag_name("file")) {
        let path = format!("{prefix}{}", child(node, "name").text().unwrap());
        if let Some(data) = node.children().find(|n| n.has_tag_name("data")) {
            let value = |key| child(data, key).text().unwrap().parse::<usize>().unwrap();
            let blob = &heap[value("offset")..][..value("length")];
            let bytes = match child(data, "encoding").attribute("style").unwrap() {
                "application/x-gzip" => inflate(ZlibDecoder::new(blob), value("size")),
                "application/octet-stream" => blob.to_vec(),
                other => panic!("Unsupported XAR encoding {other}"),
            };
            assert_eq!(bytes.len(), value("size"));
            assert!(files.insert(path, bytes).is_none());
        } else {
            collect(node, &format!("{path}/"), heap, files)
        }
    }
}
fn archive(raw: &[u8]) -> BTreeMap<String, Vec<u8>> {
    assert_eq!(&raw[..4], b"xar!");
    assert_eq!(&raw[6..8], &[0, 1]);
    let header = u16::from_be_bytes(raw[4..6].try_into().unwrap()) as usize;
    let heap = header + large(raw, 8);
    let toc = inflate(ZlibDecoder::new(&raw[header..heap]), large(raw, 16));
    assert_eq!(toc.len(), large(raw, 16));
    let mut files = BTreeMap::new();
    collect(
        child(xml(&toc).root_element(), "toc"),
        "",
        &raw[heap..],
        &mut files,
    );
    files
}
fn cpio(mut data: &[u8]) -> BTreeMap<&str, (u32, &[u8])> {
    let mut entries = BTreeMap::new();
    loop {
        assert_eq!(&data[..6], b"070707");
        let oct = |a, b| u32::from_str_radix(std::str::from_utf8(&data[a..b]).unwrap(), 8).unwrap();
        let (mode, len, size) = (oct(18, 24), oct(59, 65) as usize, oct(65, 76) as usize);
        let path = std::str::from_utf8(data[76..][..len].strip_suffix(&[0]).unwrap()).unwrap();
        if path == "TRAILER!!!" {
            return entries;
        }
        assert!(
            !path.starts_with('/')
                && !path.split('/').any(|s| matches!(
                    s.to_ascii_lowercase().as_str(),
                    ".." | ".ds_store" | "__macosx" | "artifacts" | "tests"
                ) || s.starts_with("._")),
            "Unexpected entry {path}"
        );
        data = &data[76 + len..];
        assert!(
            entries.insert(path, (mode, &data[..size])).is_none(),
            "Duplicate {path}"
        );
        data = &data[size..];
    }
}
fn value<'a>(doc: &'a Document<'_>, key: &str) -> &'a str {
    let node = doc
        .descendants()
        .find(|n| n.has_tag_name("key") && n.text() == Some(key))
        .unwrap()
        .next_sibling_element()
        .unwrap();
    if node.has_tag_name("array") {
        assert_eq!(node.children().filter(Node::is_element).count(), 1);
        child(node, "string").text().unwrap()
    } else {
        node.text().unwrap()
    }
}
fn slices((mode, raw): (u32, &[u8]), symbols: &[&str]) {
    assert_ne!(mode & 0o111, 0);
    assert_eq!(be(raw, 0), 0xcafebabe);
    assert_eq!(be(raw, 4), 2);
    let mut cpus = Vec::new();
    for at in [8, 28] {
        let cpu = be(raw, at);
        cpus.push(cpu);
        let image = &raw[be(raw, at + 8)..][..be(raw, at + 12)];
        assert_eq!(image[..4], 0xfeedfacfu32.to_le_bytes());
        assert_eq!(image[4..8], (cpu as u32).to_le_bytes());
        for s in symbols {
            assert!(
                image.windows(s.len()).any(|w| w == s.as_bytes()),
                "Missing {s} on {cpu:x}"
            )
        }
    }
    cpus.sort();
    assert_eq!(cpus, [0x01000007, 0x0100000c]);
}
fn reference_dictionary() -> Vec<u8> {
    if std::env::args().nth(2).as_deref() == Some("--build-reference") {
        // A clean CI host has no Windows dist directory. A default engine
        // build (without shared-data) includes the same emoji artwork.
        let build = std::process::Command::new("cargo")
            .args([
                "check",
                "--locked",
                "--release",
                "-p",
                "rustype",
                "--lib",
                "--message-format=json-render-diagnostics",
            ])
            .stderr(std::process::Stdio::inherit())
            .output()
            .unwrap();
        assert!(build.status.success(), "Reference dictionary build failed");
        fs::read(rustype_tools::dictionary(&build.stdout)).unwrap()
    } else {
        fs::read("dist/Rustype.dat")
            .expect("Build Windows first or pass --build-reference after the package path")
    }
}
fn main() {
    let version = rustype_tools::version();
    let files = archive(
        &fs::read(
            std::env::args()
                .nth(1)
                .unwrap_or_else(|| "dist/Rustype.pkg".into()),
        )
        .unwrap(),
    );
    let dist = xml(&files["Distribution"]);
    let mut arch = child(dist.root_element(), "options")
        .attribute("hostArchitectures")
        .unwrap()
        .split(',')
        .collect::<Vec<_>>();
    arch.sort();
    assert_eq!(arch, ["arm64", "x86_64"]);
    let info = xml(&files["RustypeCore.pkg/PackageInfo"]);
    for (key, val) in [
        ("install-location", "/"),
        ("version", version),
        ("identifier", "io.github.poopsterbate.Rustype.pkg"),
    ] {
        assert_eq!(info.root_element().attribute(key), Some(val))
    }
    for lang in ["en", "zh-Hans", "zh-Hant"] {
        for page in ["Welcome", "Finish"] {
            assert!(
                !std::str::from_utf8(&files[&format!("Resources/{lang}.lproj/{page}.html")])
                    .unwrap()
                    .is_empty()
            )
        }
    }
    let scripts = inflate(
        MultiGzDecoder::new(&files["RustypeCore.pkg/Scripts"][..]),
        8_000_000,
    );
    slices(
        cpio(&scripts)["./postinstall"],
        &[
            "/bin/launchctl",
            "--post-install",
            "--post-update",
            "COMMAND_LINE_INSTALL",
        ],
    );
    println!("Universal executable postinstall hook passed");
    let data = inflate(
        MultiGzDecoder::new(&files["RustypeCore.pkg/Payload"][..]),
        150_000_000,
    );
    let entries = cpio(&data);
    let job =
        xml(entries["./Library/LaunchDaemons/io.github.poopsterbate.Rustype.Updater.plist"].1);
    assert_eq!(value(&job, "StartInterval"), "900");
    assert_eq!(
        value(&job, "ProgramArguments"),
        "/Library/Application Support/Rustype/Updater"
    );
    slices(
        entries["./Library/Application Support/Rustype/Updater"],
        &[],
    );
    let key = rustype_tools::public_key();
    assert_eq!(
        entries["./Library/Application Support/Rustype/publisher.der"].1,
        key
    );
    for (folder, exe) in [
        ("Library/Application Support/Rustype", "Rustype"),
        ("Applications", "Rustype Settings"),
    ] {
        let bundle = format!("./{folder}/{exe}.app/Contents/");
        let file = |name: &str| entries[format!("{bundle}{name}").as_str()];
        let meta = xml(file("Info.plist").1);
        assert_eq!(value(&meta, "CFBundleExecutable"), exe);
        assert_eq!(value(&meta, "CFBundleShortVersionString"), version);
        assert_eq!(
            file("Resources/ui.tsv").1,
            include_str!("../locales/ui.tsv").as_bytes()
        );
        assert!(!file("_CodeSignature/CodeResources").1.is_empty());
        slices(file(&format!("MacOS/{exe}")), &[]);
        if exe == "Rustype" {
            for key in [
                "tsInputMethodIconFileKey",
                "tsInputMethodPaletteIconFileKey",
            ] {
                assert_eq!(value(&meta, key), "RustypeColor.tiff");
            }
            assert!(!file("Resources/RustypeColor.tiff").1.is_empty());
            assert!(meta.descendants().any(|n| {
                n.has_tag_name("key")
                    && n.text() == Some("tsInputMethodIsTemplate")
                    && n.next_sibling_element()
                        .is_some_and(|v| v.has_tag_name("false"))
            }));
            for name in ["LICENSE", "NOTICE.txt", "PRIVACY.md"] {
                assert!(
                    file(&format!("Resources/{name}")).1 == fs::read(name).unwrap(),
                    "{name} mismatch"
                )
            }
            assert_eq!(
                value(&meta, "InputMethodServerControllerClass"),
                "RustypeController"
            );
            let full = reference_dictionary();
            let full = &full[8..];
            let art = fs::read("data/emoji.pngs").unwrap();
            let mut matches = full
                .windows(art.len())
                .enumerate()
                .filter(|(_, b)| *b == art);
            let at = matches.next().unwrap().0;
            assert!(matches.next().is_none());
            let actual = &file("Resources/Rustype.dat").1[8..];
            assert!(
                actual[..at] == full[..at] && actual[at..] == full[at + art.len()..],
                "Shared dictionary mismatch"
            );
            let ui = value(&meta, "RustypeTypingVersion");
            assert!(
                ui.len() == 24
                    && ui
                        .bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
            );
            assert_eq!(entries.keys().filter(|p| p.ends_with(".dylib")).count(), 2);
            slices(
                file(&format!("Frameworks/RustypeTyping-{ui}.dylib")),
                &[&format!("RTBehavior_{ui}"), &format!("RTStrip_{ui}")],
            );
            slices(
                file(&format!("Frameworks/RustypeEngine-{version}.dylib")),
                &[
                    "_rt_meanings",
                    "_rt_translate_words",
                    "_rt_translation",
                    "_rt_transfer",
                    "_RustypeEngineV1",
                    "/usr/lib/libsqlite3",
                    &format!("RustypeEngine-{version}.dylib"),
                ],
            );
        } else {
            assert_eq!(file("Resources/publisher.der").1, key);
            slices(
                file(&format!("MacOS/{exe}")),
                &[
                    "_TISRegisterInputSource",
                    "_TISEnableInputSource",
                    "_TISDisableInputSource",
                    "Uninstall Rustype",
                ],
            );
            let mark = file("Resources/About.png").1;
            assert_eq!(&mark[..8], b"\x89PNG\r\n\x1a\n");
            assert_eq!((be(mark, 16), be(mark, 20)), (128, 128));
        }
        println!("{exe} {version} universal binaries, permissions and resources passed");
    }
    println!("Mac installer, pinned key, localized pages and shared dictionary passed");
}
