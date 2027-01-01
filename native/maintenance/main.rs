#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod backup;
#[cfg(windows)]
mod installer;
#[cfg(windows)]
mod registration;
#[cfg(windows)]
mod shortcut;

#[cfg(not(windows))]
fn main() {}
#[cfg(windows)]
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args.iter().map(String::as_str).collect::<Vec<_>>()) {
        eprintln!("{}", backup::translate(&e.to_string()));
        std::process::exit(1)
    }
}

#[cfg(windows)]
fn run(args: &[&str]) -> std::io::Result<()> {
    use rustype_desktop::{profile::*, release::*, require};
    const PIN: &str = include_str!("../../desktop/publisher.xml");
    match args {
        ["--automatic"] => {
            if get("AutomaticUpdates", get("Daily", 1)) != 1 {
                return Ok(());
            }
            still_current()?;
            let next = Release::check(OFFICIAL, PIN)?;
            if next.number > version(VERSION)? {
                next.install(true)?
            }
        }
        ["--source", source] => {
            normalize(source)?;
            require(
                source.encode_utf16().count() < 1024 && put_string(PATH, "Source", source.trim()),
                "Settings couldn’t be saved",
            )?;
        }
        ["--check"] | ["--update", _] => {
            let next = Release::check(&feed(), PIN)?;
            if next.number > version(VERSION)? {
                if args.len() == 1 {
                    print!("{}", next.name())
                } else {
                    require(args[1] == next.name(), "Release has changed. Check again.")?;
                    next.install(false)?
                }
            }
        }
        ["--verify-published", path] => {
            let next = Release::check(OFFICIAL, PIN)?;
            next.validate(&std::fs::File::open(path)?)?;
            print!("{}", next.name());
        }
        ["--backup", op @ ("0" | "1" | "2" | "3")] => {
            backup::run((op.as_bytes()[0] - b'0') as u32)?
        }
        ["--shortcut", flag @ ("0" | "1")] => shortcut::set(*flag == "1")?,
        ["--test"] => {
            require(
                file_version(&std::env::current_exe()?)? == version(VERSION)?,
                "Mismatched file version",
            )?;
            rustype_desktop::crypto::Key::pinned(PIN)?;
            require(
                !backup::translate("Backup").is_empty(),
                "Missing translation",
            )?;
            print!(
                "{}",
                rustype_desktop::crypto::digest(include_bytes!("../../locales/ui.tsv").as_slice())?
            );
        }
        ["--register"] => installer::run(false)?,
        ["--remove"] => installer::run(true)?,
        _ => return Err(std::io::ErrorKind::InvalidInput.into()),
    }
    Ok(())
}
