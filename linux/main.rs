#[cfg(target_os = "linux")]
mod abi;
#[cfg(target_os = "linux")]
mod host;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    host::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The IBus engine runs on Linux.");
    std::process::exit(1);
}
