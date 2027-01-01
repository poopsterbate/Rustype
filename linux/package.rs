//! Stage only files owned by the Debian package.
use super::*;
pub fn package(work: &Path) -> io::Result<&'static str> {
    assert_eq!(output!("dpkg", "--print-architecture"), "amd64");
    let root = work.join("root");
    let lib = root.join("usr/lib/rustype");
    let doc = root.join("usr/share/doc/rustype-ibus");
    let units = root.join("lib/systemd/system");
    let control = root.join("DEBIAN");
    let components = root.join("usr/share/ibus/component");
    for dir in [&lib, &doc, &units, &control, &components] {
        fs::create_dir_all(dir)?
    }
    run!(
        "cargo",
        "build",
        "--release",
        "--locked",
        "-p",
        "rustype",
        "--features",
        "ibus",
        "--lib",
        "--bin",
        "rustype-ibus"
    );
    let engine = "target/release/librustype.so";
    let size = fs::metadata(engine)?.len();
    println!("Linux engine including dictionary: {size} bytes");
    assert!(size < 35_000_000, "Dictionary duplication");
    let links = output!("ldd", "-r", engine);
    assert!(
        links.contains("libsqlite3.so")
            && !links.contains("undefined symbol")
            && !links.contains("not found"),
        "{links}"
    );
    run!(
        "cargo",
        "run",
        "--release",
        "--locked",
        "-p",
        "rustype",
        "--example",
        "artwork",
        "--features",
        "ibus",
        "--",
        work
    );
    run!(
        "install",
        "-Dm644",
        work.join("rustype.png"),
        root.join("usr/share/icons/hicolor/128x128/apps/rustype.png")
    );
    run!(
        "install",
        "-Dm755",
        "target/release/rustype-ibus",
        root.join("usr/bin/rustype-ibus")
    );
    run!(
        "install",
        "-m644",
        engine,
        lib.join(format!("engine-{}.so", version()))
    );
    fs::write(lib.join("current"), format!("{}\n", version()))?;
    fs::write(
        components.join("rustype.xml"),
        include_str!("rustype.xml").replace("@VERSION@", version()),
    )?;
    run!(
        "install",
        "-m644",
        "linux/rustype-update.service",
        "linux/rustype-update.timer",
        units
    );
    run!(
        "rustc",
        "--edition",
        "2024",
        "-C",
        "opt-level=s",
        "-C",
        "strip=symbols",
        "linux/update.rs",
        "-o",
        lib.join("update")
    );
    for hook in ["postinst", "prerm"] {
        run!(
            "rustc",
            "--edition",
            "2024",
            "--cfg",
            hook,
            "-C",
            "opt-level=z",
            "-C",
            "panic=abort",
            "-C",
            "strip=symbols",
            "linux/hooks.rs",
            "-o",
            control.join(hook)
        );
        run!("chmod", "755", control.join(hook));
    }
    run!(
        "install",
        "-m644",
        "NOTICE.txt",
        "PRIVACY.md",
        "data/LICENSE",
        "data/ENGLISH.md",
        "data/CC-BY-SA-4.0.txt",
        "data/EMOJI.md",
        "data/UNICODE-LICENSE.txt",
        "data/CONTEXT.md",
        &doc
    );
    fs::write(
        doc.join("copyright"),
        [fs::read("LICENSE")?, fs::read("NOTICE.txt")?].concat(),
    )?;
    let key = work.join("publisher.der");
    fs::write(&key, rustype_tools::public_key())?;
    run!(
        "openssl",
        "rsa",
        "-RSAPublicKey_in",
        "-pubout",
        "-inform",
        "DER",
        "-in",
        key,
        "-out",
        lib.join("publisher.pem")
    );
    let size = output!("du", "-sk", root.join("usr"));
    fs::write(
        control.join("control"),
        include_str!("control.in")
            .replace("@VERSION@", version())
            .replace("@SIZE@", size.split_whitespace().next().unwrap()),
    )?;
    let file = "dist/Rustype-Linux.deb";
    run!(
        "dpkg-deb",
        "--build",
        "--root-owner-group",
        "-Zxz",
        "-z9",
        root,
        file
    );
    run!("dpkg-deb", "--info", file);
    Ok(file)
}
