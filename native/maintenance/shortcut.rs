use rustype_desktop::{
    check,
    profile::{put_string, string},
    require,
};
use std::io;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
const PROFILE: &str = r"Control Panel\Accessibility\StickyKeys";
fn updated(flags: u32, disable: bool) -> u32 {
    if disable { flags & !4 } else { flags | 4 }
}
fn saved() -> Option<u32> {
    string(PROFILE, "Flags")?.parse().ok()
}
fn current() -> io::Result<u32> {
    let mut keys = [8u32, 0];
    unsafe {
        check(SystemParametersInfoW(
            SPI_GETSTICKYKEYS,
            8,
            keys.as_mut_ptr().cast(),
            0,
        ))?;
    }
    Ok(keys[1])
}
pub fn set(disable: bool) -> io::Result<()> {
    let flags = current()?;
    let desired = updated(flags, disable);
    let before = saved();
    if flags == desired && before.is_none_or(|v| updated(v, disable) == v) {
        return Ok(());
    }
    let mut keys = [8, desired];
    unsafe {
        check(SystemParametersInfoW(
            SPI_SETSTICKYKEYS,
            8,
            keys.as_mut_ptr().cast(),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        ))?;
    }
    // Windows persists the whole runtime flags word. Keep a distinct saved
    // on/off state, without overwriting an unrelated concurrent edit.
    if let Some(old) = before {
        let expected = updated(old, disable);
        if expected != desired && saved() == Some(desired) {
            require(
                put_string(PROFILE, "Flags", &expected.to_string()),
                "Settings couldn’t be saved",
            )?;
        }
        require(saved() == Some(expected), "Settings couldn’t be saved")?;
    }
    require(
        (current()? & 4 == 0) == disable,
        "Settings couldn’t be saved",
    )
}
#[test]
fn only_hotkey_changes() {
    for f in [0, 1, 4, 510, 511, u32::MAX] {
        assert_eq!(updated(f, true), f & !4);
        assert_eq!(updated(f, false), f | 4);
    }
}
