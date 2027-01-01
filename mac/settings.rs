#[cfg(not(target_os = "macos"))]
fn main() {}
#[cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
#[cfg(target_os = "macos")]
#[path = "../src/preference_fields.rs"]
mod fields;
#[cfg(test)]
mod install_mode;
#[cfg(target_os = "macos")]
mod keyboards;
#[cfg(any(test, target_os = "macos"))]
mod maintenance;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
#[path = "../native/pages.rs"]
mod pages;
#[cfg(target_os = "macos")]
mod panels;
#[cfg(target_os = "macos")]
mod policy;
#[cfg(target_os = "macos")]
mod prefs;
#[cfg(target_os = "macos")]
mod previews;
#[cfg(target_os = "macos")]
mod queue;
#[cfg(target_os = "macos")]
mod release;
#[cfg(target_os = "macos")]
#[path = "settings_app.rs"]
mod settings;
#[cfg(target_os = "macos")]
mod style;
#[cfg(target_os = "macos")]
fn main() {
    std::process::exit(cocoa::autoreleasepool(|_| settings::run()))
}
