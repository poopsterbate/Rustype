#![cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
mod abi;
mod behavior;
#[allow(dead_code)]
#[path = "../native/pages.rs"]
mod pages;
mod policy;
mod prefs;
mod strip;
mod typing_test;
use objc2::runtime::{AnyProtocol, ProtocolBuilder};
pub const BEHAVIOR: &str = concat!("RTBehavior_", env!("RUSTYPE_TYPING_ID"));
pub const STRIP: &str = concat!("RTStrip_", env!("RUSTYPE_TYPING_ID"));

// Existing IMK hosts expect these classes to appear as soon as dlopen
// returns. Never register an unversioned class in a replaceable image.
#[used]
#[unsafe(link_section = "__DATA,__mod_init_func,mod_init_funcs")]
static REGISTER: extern "C" fn() = register;
extern "C" fn register() {
    let protocol = AnyProtocol::get(c"RTTypingV1").unwrap_or_else(|| {
        let mut p = ProtocolBuilder::new(c"RTTypingV1").unwrap();
        p.add_protocol(AnyProtocol::get(c"NSObject").unwrap());
        p.register()
    });
    strip::register();
    behavior::register(protocol);
}
