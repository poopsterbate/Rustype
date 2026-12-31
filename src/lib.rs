#[cfg(windows)]
#[allow(dead_code)]
mod abi;
mod changes;
mod dictionary;
mod emoji;
pub mod engine;
mod english;
mod history;
#[cfg(all(feature = "ibus", any(target_os = "linux", test)))]
#[path = "../linux/mod.rs"]
pub mod linux;
#[cfg(any(target_os = "macos", test))]
mod mac;
#[cfg(windows)]
mod mode_button;
mod packs;
#[cfg(windows)]
mod popup;
mod recent;
mod resources;
mod sentence;
#[cfg(windows)]
mod settings;
mod spelling;
mod transfer;
#[cfg(windows)]
mod tsf;
