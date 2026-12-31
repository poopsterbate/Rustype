//! Linux IBus front end. One input session per engine, with no editor access.
#[cfg(target_os = "linux")]
mod abi;
#[cfg(target_os = "linux")]
mod ffi;
#[cfg(target_os = "linux")]
mod ibus;
mod input;
#[cfg(target_os = "linux")]
mod settings;
#[cfg(test)]
mod tests;

#[cfg(target_os = "linux")]
extern "C" fn cli() -> i32 {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [arg] if arg == "--version" => {
            println!("Rustype {} (IBus)", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [op, path] => settings::backup(op, path),
        _ => {
            println!(
                "rustype-ibus --version | --ibus | --import-words FILE.rtwords | --export-words FILE.rtwords | --import-settings FILE.rtprefs | --export-settings FILE.rtprefs"
            );
            Ok(())
        }
    };
    match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("Rustype: {e}");
            1
        }
    }
}
