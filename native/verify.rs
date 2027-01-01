//! Explicit release test entry point. Never bundled with the product.
#[cfg(windows)]
mod windows_checks;
#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() -> std::io::Result<()> {
    use rustype_desktop::{release::*, require};
    use std::{
        fs::{self, File},
        path::Path,
    };
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--ci-install"] {
        return windows_checks::install_test::run();
    }
    if args == ["--package"] {
        return windows_checks::package();
    }
    if args == ["--instances"] {
        return windows_checks::instances();
    }
    if args == ["--preview"] {
        return windows_checks::preview();
    }
    if let [flag, expected] = args.as_slice()
        && flag == "--installed"
    {
        return windows_checks::installed(expected);
    }
    require(
        args.iter()
            .all(|a| matches!(a.as_str(), "--published" | "--install")),
        "Unknown verification arguments",
    )?;
    let online = args.iter().any(|s| s == "--published");
    let install = args.iter().any(|s| s == "--install");
    let pin = include_str!("../desktop/publisher.xml");
    let dist = Path::new("dist");
    let package = dist.join(PACKAGE);
    let next = if online {
        Release::check(OFFICIAL, pin)?
    } else {
        let mut signed = fs::read(dist.join(METADATA))?;
        let verify = |b: &[u8]| Release::verify(normalize(OFFICIAL)?.unwrap(), b, pin);
        let next = verify(&signed)?;
        let i = signed.len() - 10;
        signed[i] = if signed[i] == b'a' { b'b' } else { b'a' };
        require(verify(&signed).is_err(), "Modified signature accepted")?;
        next
    };
    next.validate(&File::open(&package)?)?;
    println!(
        "Verified signed release {} and local installer.",
        next.name()
    );
    if install {
        next.install_fixture((!online).then_some(package.as_path()))?;
    }
    Ok(())
}
