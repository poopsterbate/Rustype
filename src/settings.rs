//! Read once per candidate window, then only on a settings notification.
use windows_sys::{Win32::System::Registry::*, core::w};

#[derive(Clone, Copy, Debug)]
pub struct Preferences {
    pub theme: u32,
    pub packs: crate::packs::Active,
    pub traditional: bool,
    pub accent: Option<u32>,
    pub scale: i32,
    pub spacing: i32,
    pub auto_english: bool,
    pub completions: bool,
    pub emoji: bool,
    pub seconds: u32,
    pub suggestion_delay_ms: u32,
    pub hover_ms: u32,
    pub translate_on_pause: bool,
    pub switch_key: u16,
    pub switch_popup: bool,
    pub mode_button: bool,
}

impl Preferences {
    pub fn pause_ms(&self) -> u32 {
        if self.translate_on_pause {
            self.hover_ms
        } else {
            0
        }
    }
    pub fn load() -> Self {
        Self::read(|name, fallback| unsafe {
            let mut value = 0u32;
            let result = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Rustype"),
                name,
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut value as *mut u32).cast(),
                &mut 4,
            );
            if result == 0 { value } else { fallback }
        })
    }
    fn read(get: impl Fn(*const u16, u32) -> u32) -> Self {
        static REVISION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let revision = get(w!("PackGeneration"), 0);
        if REVISION.swap(revision, std::sync::atomic::Ordering::Relaxed) != revision {
            crate::packs::languages::refresh()
        }
        let color = get(w!("Accent"), u32::MAX);
        Self {
            theme: get(w!("Theme"), 0),
            packs: crate::packs::Active::read(|key| {
                let name: Vec<_> = key.encode_utf16().chain([0]).collect();
                get(name.as_ptr(), 0) == 1
            }),
            traditional: get(w!("Traditional"), 0) == 1,
            accent: (color <= 0xffffff).then_some(color),
            scale: get(w!("Scale"), 100).clamp(80, 180) as i32,
            spacing: get(w!("Spacing"), 1).min(2) as i32,
            auto_english: get(w!("AutoEnglish"), 1) != 0,
            completions: get(w!("Completions"), 1) != 0,
            emoji: get(w!("Emoji"), 1) != 0,
            switch_popup: get(w!("SwitchPopup"), 1) != 0,
            translate_on_pause: get(w!("TranslateOnPause"), 1) != 0,
            hover_ms: get(w!("HoverMs"), 700).min(2000),
            mode_button: get(w!("ModeButton"), 0) != 0,
            seconds: get(w!("IdleSeconds"), 3).min(60),
            suggestion_delay_ms: get(w!("SuggestionDelayMs"), 0).min(1000),
            switch_key: match get(w!("SwitchKey"), 16) {
                code @ 8..=254 => code as u16,
                _ => 16,
            },
        }
    }
}

#[cfg(test)]
impl Default for Preferences {
    fn default() -> Self {
        Self::read(|_, default| default)
    }
}
