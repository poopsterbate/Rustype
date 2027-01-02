//! Assemble both slices from the same dictionary, then sign the nested images
//! before the app bundles. An installed IMK server may still own an older image.
use super::*;
#[path = "test_update.rs"]
mod test_update;
fn fingerprint() -> io::Result<String> {
    let mut hash = Sha256::new();
    for path in [
        "mac/abi.rs",
        "mac/behavior.rs",
        "mac/cocoa.rs",
        "mac/policy.rs",
        "mac/prefs.rs",
        "mac/strip.rs",
        "mac/typing.rs",
        "mac/typing_test.rs",
        "mac/Cargo.toml",
        "mac/build.rs",
        "Cargo.lock",
        "src/signed.rs",
        "locales/ui.tsv",
        "native/languages.rs",
        "native/pages.rs",
    ] {
        hash.update(format!(
            "{:x}  {path}\n",
            Sha256::digest(fs::read(
                Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(path)
            )?)
        ));
    }
    Ok(format!("{:x}", hash.finalize())[..24].into())
}
fn artwork(work: &Path) -> io::Result<()> {
    run!(
        "cargo",
        "run",
        "--locked",
        "--release",
        "-p",
        "rustype",
        "--example",
        "artwork",
        "--",
        work
    );
    run!(
        "sips",
        "-s",
        "format",
        "tiff",
        "-s",
        "dpiWidth",
        "144",
        "-s",
        "dpiHeight",
        "144",
        work.join("Menu.png"),
        "--out",
        work.join("Menu.tiff")
    );
    let icons = work.join("Rustype.iconset");
    fs::create_dir_all(&icons)?;
    for size in [16, 32, 128, 256, 512] {
        for (scale, label) in [(1, ""), (2, "@2x")] {
            let width = (scale * size).to_string();
            run!(
                "sips",
                "-z",
                &width,
                &width,
                work.join("Rustype.png"),
                "--out",
                icons.join(format!("icon_{size}x{size}{label}.png"))
            );
        }
    }
    run!(
        "iconutil",
        "-c",
        "icns",
        icons,
        "-o",
        work.join("Rustype.icns")
    );
    bundles::assemble(work)
}
fn build_arch(
    work: &Path,
    arch: &str,
    target: &str,
    pack: &Path,
    ui: &str,
    fixture: bool,
) -> io::Result<()> {
    run!(
        "rustc",
        "--edition",
        "2024",
        "--target",
        target,
        "-C",
        "opt-level=z",
        "-C",
        "panic=abort",
        "mac/postinstall.rs",
        "-o",
        work.join(format!("postinstall-{arch}"))
    );
    let release = Path::new("target").join(target).join("release");
    let mut build = cmd!(
        "cargo",
        "rustc",
        "--release",
        "--locked",
        "--config",
        "profile.release.package.rustype.opt-level=3",
        "-p",
        "rustype",
        "--lib",
        "--features",
        "shared-data",
        "--target",
        target,
        "--crate-type",
        "staticlib",
        "--message-format",
        "json-render-diagnostics"
    );
    build.env("CARGO_PROFILE_RELEASE_OPT_LEVEL", "s");
    let path = rustype_tools::dictionary(capture(build)?.as_bytes());
    if pack.is_file() {
        assert!(
            fs::read(pack)? == fs::read(path)?,
            "Mismatched architecture data"
        )
    } else {
        fs::copy(path, pack)?;
    }
    let engine = |v: &str, path: PathBuf| -> io::Result<()> {
        let object = work.join(format!("exports-{arch}.o"));
        let mut cmd = cmd!(
            "rustc",
            "--edition",
            "2024",
            "--target",
            target,
            "--crate-type",
            "lib",
            "--emit=obj",
            "-C",
            "panic=abort",
            "-C",
            "opt-level=s",
            "mac/exports.rs",
            "-o",
            &object
        );
        cmd.env("RT_VERSION", v);
        execute(cmd)?;
        run!(
            "clang",
            "-arch",
            arch,
            "-Os",
            "-dynamiclib",
            object,
            release.join("librustype.a"),
            "-Wl,-dead_strip,-exported_symbol,_RustypeEngineV1,-exported_symbol,_rt_translation,-exported_symbol,_rt_translate_words,-exported_symbol,_rt_meanings,-exported_symbol,_rt_transfer",
            "-install_name",
            format!("@rpath/RustypeEngine-{v}.dylib"),
            "-liconv",
            "-lz",
            "-lsqlite3",
            "-framework",
            "CoreFoundation",
            "-framework",
            "SystemConfiguration",
            "-framework",
            "Security",
            "-o",
            path
        );
        Ok(())
    };
    let typing = |id: &str, path: PathBuf| -> io::Result<()> {
        let mut cmd = cmd!(
            "cargo",
            "rustc",
            "--release",
            "--locked",
            "-p",
            "rustype-mac",
            "--target",
            target,
            "--lib",
            "--",
            "-C",
            "link-arg=-Wl,-headerpad_max_install_names"
        );
        cmd.env("RUSTYPE_TYPING_ID", id);
        execute(cmd)?;
        fs::copy(release.join("librustype_typing.dylib"), &path)?;
        run!(
            "install_name_tool",
            "-id",
            format!("@rpath/RustypeTyping-{id}.dylib"),
            path
        );
        Ok(())
    };
    engine(version(), work.join(format!("engine-{arch}")))?;
    typing(ui, work.join(format!("typing-{arch}")))?;
    if fixture {
        engine("0.0.1", work.join("fixture.dylib"))?;
        typing(
            "000000000000000000000001",
            work.join("fixture-typing.dylib"),
        )?;
    }
    run!(
        "cargo",
        "build",
        "--release",
        "--locked",
        "-p",
        "rustype-mac",
        "--target",
        target,
        "--bins"
    );
    for (bin, name) in [
        ("server", "input"),
        ("settings", "settings"),
        ("updater", "auto"),
    ] {
        fs::copy(
            release.join(format!("rustype-{bin}")),
            work.join(format!("{name}-{arch}")),
        )?;
    }
    Ok(())
}
fn sign(path: &Path) -> io::Result<()> {
    let identity = env::var("MAC_APP_IDENTITY")
        .ok()
        .filter(|s| !s.is_empty())
        .unwrap_or("-".into());
    run!("codesign", "--force", "--sign", identity, path);
    run!("codesign", "--verify", "--strict", path);
    Ok(())
}
fn universal(work: &Path, name: &str, path: &Path) -> io::Result<()> {
    run!(
        "lipo",
        "-create",
        work.join(format!("{name}-arm64")),
        work.join(format!("{name}-x86_64")),
        "-output",
        path
    );
    // Xcode 27 parses the second -verify_arch argument as an input file.
    let archs = output!("lipo", "-archs", path);
    let mut slices: Vec<_> = archs.split_whitespace().collect();
    slices.sort_unstable();
    assert_eq!(slices, ["arm64", "x86_64"], "{}", path.display());
    run!("strip", "-x", path);
    Ok(())
}
pub fn package(work: &Path) -> io::Result<&'static str> {
    run!(
        "cargo",
        "test",
        "--locked",
        "-p",
        "rustype-mac",
        "--test",
        "mac-policy",
        "--bin",
        "rustype-settings"
    );
    artwork(work)?;
    let payload = work.join("payload");
    let ime = payload.join("Library/Application Support/Rustype/Rustype.app");
    let settings = payload.join("Applications/Rustype Settings.app");
    let frameworks = ime.join("Contents/Frameworks");
    fs::create_dir_all(&frameworks)?;
    let ui = fingerprint()?;
    run!(
        "plutil",
        "-insert",
        "RustypeTypingVersion",
        "-string",
        &ui,
        ime.join("Contents/Info.plist")
    );
    let test = env::var("RUSTYPE_TEST_INSTALL").as_deref() == Ok("1");
    let native = output!("uname", "-m");
    for (arch, target) in [
        ("arm64", "aarch64-apple-darwin"),
        ("x86_64", "x86_64-apple-darwin"),
    ] {
        build_arch(
            work,
            arch,
            target,
            &ime.join("Contents/Resources/Rustype.dat"),
            &ui,
            test && native == arch,
        )?;
    }
    let engine = frameworks.join(format!("RustypeEngine-{}.dylib", version()));
    for (name, path) in [
        (
            "auto",
            payload.join("Library/Application Support/Rustype/Updater"),
        ),
        ("engine", engine.clone()),
        (
            "typing",
            frameworks.join(format!("RustypeTyping-{ui}.dylib")),
        ),
    ] {
        universal(work, name, &path)?;
        sign(&path)?;
    }
    assert!(output!("otool", "-L", &engine).contains("libsqlite3"));
    let previews = env::current_dir()?.join("artifacts/mac-previews");
    fs::create_dir_all(&previews)?;
    for (app, bin) in [(&ime, "input"), (&settings, "settings")] {
        let plist = app.join("Contents/Info.plist");
        run!("plutil", "-lint", &plist);
        let name = output!("plutil", "-extract", "CFBundleExecutable", "raw", plist);
        let file = app.join("Contents/MacOS").join(name);
        universal(work, bin, &file)?;
        sign(app)?;
        let mut cmd = Command::new(file);
        cmd.env("HOME", work.join("test-home"))
            .env("RUSTYPE_PREVIEWS", &previews);
        bundles::smoke(cmd)?;
    }
    let components = work.join("components.plist");
    let core = work.join("RustypeCore.pkg");
    let installer = work.join("Rustype.pkg");
    let scripts = work.join("scripts");
    fs::create_dir(&scripts)?;
    let hook = scripts.join("postinstall");
    universal(work, "postinstall", &hook)?;
    sign(&hook)?;
    run!("pkgbuild", "--analyze", "--root", &payload, &components);
    bundles::components(&components)?;
    run!(
        "pkgbuild",
        "--root",
        payload,
        "--scripts",
        &scripts,
        "--ownership",
        "recommended",
        "--component-plist",
        components,
        "--install-location",
        "/",
        "--identifier",
        "io.github.poopsterbate.Rustype.pkg",
        "--version",
        version(),
        &core
    );
    let mut product = cmd!(
        "productbuild",
        "--distribution",
        "mac/Distribution.xml",
        "--resources",
        work.join("localized"),
        "--package-path",
        work
    );
    if let Ok(key) = env::var("MAC_INSTALLER_IDENTITY")
        && !key.is_empty()
    {
        product.arg("--sign").arg(key);
    }
    product.arg(&installer);
    execute(product)?;
    run!("pkgutil", "--expand", &installer, work.join("expanded"));
    assert!(work.join("expanded/RustypeCore.pkg").exists());
    let files = output!("pkgutil", "--payload-files", core);
    for name in ["Rustype", "Rustype Settings"] {
        assert!(files.contains(&format!("{name}.app/Contents/MacOS/{name}")))
    }
    let dest = "dist/Rustype.pkg";
    fs::copy(installer, dest)?;
    if test {
        test_update::verify(work, &ime)?;
    }
    Ok(dest)
}
#[test]
fn valid_id() {
    let id = fingerprint().unwrap();
    assert_eq!(id.len(), 24);
    assert!(
        id.bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
}
