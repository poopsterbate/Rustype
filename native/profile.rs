use crate::wide;
use std::ptr::null_mut;
use windows_sys::Win32::System::Registry::*;
pub const PATH: &str = r"Software\Rustype";
pub const DEFAULTS: &[(&str, i32)] = &[
    ("Theme", 0),
    ("Traditional", 0),
    ("Scale", 100),
    ("Spacing", 1),
    ("Accent", -1),
    ("IdleSeconds", 3),
    ("SwitchKey", 16),
    ("SwitchPopup", 1),
    ("ModeButton", 0),
    ("Completions", 1),
    ("AutoEnglish", 1),
    ("Emoji", 1),
    ("HoverMs", 700),
    ("TranslateOnPause", 1),
    ("SuggestionDelayMs", 0),
];
pub fn user(path: &str, key: &str, default: i32) -> i32 {
    read(HKEY_CURRENT_USER, path, key, default)
}
pub fn machine(path: &str, key: &str, default: i32) -> i32 {
    read(HKEY_LOCAL_MACHINE, path, key, default)
}
fn read(root: HKEY, path: &str, key: &str, default: i32) -> i32 {
    let mut value = 0i32;
    if unsafe {
        RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(key).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut i32).cast(),
            &mut 4,
        )
    } == 0
    {
        value
    } else {
        default
    }
}
pub fn get(key: &str, default: i32) -> i32 {
    read(HKEY_CURRENT_USER, PATH, key, default)
}
pub fn put(key: &str, value: i32) -> bool {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(PATH).as_ptr(),
            wide(key).as_ptr(),
            REG_DWORD,
            (&value as *const i32).cast(),
            4,
        ) == 0
    }
}
pub fn string(path: &str, key: &str) -> Option<String> {
    let mut buf = [0u16; 1024];
    let mut n = 2048;
    if unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(key).as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut n,
        )
    } == 0
    {
        String::from_utf16(&buf[..(n as usize / 2).saturating_sub(1)]).ok()
    } else {
        None
    }
}
pub fn put_string(path: &str, key: &str, value: &str) -> bool {
    let value = wide(value);
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(path).as_ptr(),
            wide(key).as_ptr(),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as _,
        ) == 0
    }
}
pub fn feed() -> String {
    string(PATH, "Source").unwrap_or_else(|| {
        option_env!("RUSTYPE_FEED")
            .unwrap_or(crate::release::OFFICIAL)
            .to_string()
    })
}
