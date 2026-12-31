//! The Settings swatch and the optional language glyph use the same RGB
//! palette. The taskbar can have a different light/dark mode from the app.
use windows_sys::Win32::Graphics::Dwm::DwmGetColorizationColor;

pub fn mix(a: u32, b: u32, f: u32) -> u32 {
    let mut result = 0;
    for n in [0, 8, 16] {
        result |= ((((a >> n) & 255) * (100 - f) + ((b >> n) & 255) * f) / 100) << n
    }
    result
}
pub fn dark(c: u32) -> bool {
    ((c >> 16) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114) < 145000
}
pub fn resolve(choice: u32) -> u32 {
    let mut color = 0;
    if choice <= 0xffffff {
        choice
    } else if unsafe { DwmGetColorizationColor(&mut color, &mut 0) } == 0 {
        color & 0xffffff
    } else {
        0x1476d4
    }
}
pub fn ink(solid: u32, night: bool) -> u32 {
    if night {
        mix(solid, 0xffffff, if dark(solid) { 46 } else { 22 })
    } else if !dark(solid) {
        mix(solid, 0, 38)
    } else {
        solid
    }
}
