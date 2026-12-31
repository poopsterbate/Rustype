#[cfg(windows)]
#[allow(dead_code)]
mod abi;
mod dictionary;
mod emoji;
pub mod engine;
mod english;
mod history;
mod packs;
mod transfer;
#[cfg(any(target_os = "macos", test))]
mod mac;
#[cfg(windows)]
mod mode_button;
#[cfg(windows)]
mod popup;
mod resources;
#[cfg(windows)]
mod settings;
mod spelling;
#[cfg(windows)]
mod tsf;
