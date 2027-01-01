//! Quick setup only. Keep the list read-only until a user confirms one row.
//! A removed entry stays in this session so the same user can add it back.
use rustype_desktop::tip::*;
use windows::{
    Win32::UI::TextServices::*,
    core::{GUID, Interface},
};
pub(super) struct Choice {
    pub id: String,
    pub region: String,
    pub name: String,
    pub removed: bool,
}

/// Only called after an interactive first installation, never during OTA.
pub(super) fn select() -> bool {
    profiles(|mgr| unsafe {
        let activate = |flags| {
            mgr.ActivateProfile(
                TF_PROFILETYPE_INPUTPROCESSOR,
                ZH,
                &RUSTYPE,
                &PINYIN,
                Default::default(),
                TF_IPPMF_FORSESSION | TF_IPPMF_ENABLEPROFILE | flags,
            )
        };
        if !active(mgr) {
            activate(TF_IPPMF_DONTCARECURRENTINPUTLANGUAGE)?;
            if !active(mgr) {
                let languages = mgr.cast::<ITfInputProcessorProfiles>()?;
                if languages.GetCurrentLanguage()? != ZH {
                    let _ = languages.ChangeCurrentLanguage(ZH);
                }
                if !active(mgr) {
                    activate(0)?;
                }
            }
        }
        Ok(active(mgr))
    })
    .unwrap_or(false)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Target {
    One(usize),
    All,
}
impl Target {
    pub fn includes(self, i: usize, item: &Choice) -> bool {
        !item.removed && (self == Self::All || self == Self::One(i))
    }
}

fn chinese(lang: u16) -> bool {
    lang & 0x3ff == 0x04
}
fn region(lang: u16) -> String {
    let mut buf = [0u16; 85];
    let n = unsafe {
        windows_sys::Win32::Globalization::LCIDToLocaleName(
            lang.into(),
            buf.as_mut_ptr(),
            buf.len() as i32,
            0,
        )
    };
    if n > 1 {
        String::from_utf16_lossy(&buf[..n as usize - 1])
    } else {
        format!("zh-{lang:04X}")
    }
}

fn layout_name(id: &str) -> String {
    use windows_sys::{Win32::System::Registry::*, core::w};
    let key = rustype_desktop::wide(&format!(
        r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts\{id}"
    ));
    let mut buf = [0u16; 260];
    let mut len = size_of_val(&buf) as u32;
    let rc = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            w!("Layout Text"),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if rc == 0 && len > 2 {
        String::from_utf16_lossy(&buf[..len as usize / 2 - 1])
    } else {
        format!("KLID {id}")
    }
}

fn tip(lang: u16, class: GUID, profile: GUID) -> String {
    format!("0x{lang:04X}:{{{class:?}}}{{{profile:?}}}")
}

// Windows returns disabled IMEs alongside the enabled ones. Match the
// keyboard category and exact language/profile, never a substring of its name.
fn identity(p: &LayoutOrTip) -> Option<String> {
    if !chinese(p.lang)
        || p.category != GUID_TFCAT_TIP_KEYBOARD
        || p.flags & 2 != 0
        || p.class == RUSTYPE
    {
        return None;
    }
    match p.kind {
        TF_PROFILETYPE_INPUTPROCESSOR
            if p.class != GUID::zeroed() && p.profile != GUID::zeroed() =>
        {
            Some(tip(p.lang, p.class, p.profile))
        }
        TF_PROFILETYPE_KEYBOARDLAYOUT => {
            let id = String::from_utf16(p.id.split(|c| *c == 0).next()?).ok()?;
            let (lang, layout) = id.split_once(':')?;
            if u16::from_str_radix(lang.trim_start_matches("0x"), 16).ok()? != p.lang
                || layout.len() != 8
                || !layout.bytes().all(|c| c.is_ascii_hexdigit())
            {
                return None;
            }
            Some(format!("0x{:04X}:{}", p.lang, layout.to_ascii_uppercase()))
        }
        _ => None,
    }
}

fn enumerate(mgr: &ITfInputProcessorProfileMgr) -> Option<Vec<Choice>> {
    let names = mgr.cast::<ITfInputProcessorProfiles>().ok();
    let mut items = vec![];
    for p in input_list()? {
        let Some(id) = identity(&p) else { continue };
        if items.iter().any(|item: &Choice| item.id == id) {
            continue;
        }
        let name = if p.kind == TF_PROFILETYPE_KEYBOARDLAYOUT {
            layout_name(id.split_once(':')?.1)
        } else if p.class == MICROSOFT && p.profile == MS_PINYIN {
            "Microsoft Pinyin".to_owned()
        } else {
            names
                .as_ref()
                .and_then(|n| unsafe {
                    n.GetLanguageProfileDescription(&p.class, p.lang, &p.profile)
                        .ok()
                })
                .map(|s| {
                    s.to_string()
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("{:?}", p.profile))
        };
        items.push(Choice {
            id,
            name,
            region: region(p.lang),
            removed: false,
        });
    }
    Some(items)
}
pub(super) fn others() -> Vec<Choice> {
    profiles(|mgr| Ok(enumerate(mgr).unwrap_or_default())).unwrap_or_default()
}
impl Choice {
    pub fn microsoft() -> Self {
        Self {
            id: tip(ZH, MICROSOFT, MS_PINYIN),
            region: region(ZH),
            name: "Microsoft Pinyin".into(),
            removed: false,
        }
    }
}
fn current() -> Option<Vec<String>> {
    Some(input_list()?.iter().filter_map(identity).collect())
}
pub(super) fn offer_pinyin() -> bool {
    current().is_some_and(|ids| !ids.contains(&Choice::microsoft().id))
}

pub(super) fn restore(id: &str) -> bool {
    let enabled = |ids: Vec<String>| ids.iter().any(|s| s == id);
    let Some(before) = current() else {
        return false;
    };
    enabled(before) || (change(id, false) && current().is_some_and(enabled))
}

fn removal_list(items: &[Choice], target: Target, before: &[String]) -> Option<String> {
    let mut ids = vec![];
    for (i, item) in items.iter().enumerate() {
        if !target.includes(i, item) {
            continue;
        }
        if !before.contains(&item.id) {
            return None;
        }
        ids.push(item.id.as_str());
    }
    (!ids.is_empty()).then(|| ids.join(";"))
}
fn reconcile(items: &mut [Choice], target: Target, after: &[String]) -> bool {
    let mut success = true;
    for (i, item) in items.iter_mut().enumerate() {
        if target.includes(i, item) {
            item.removed = !after.contains(&item.id);
            success &= item.removed;
        }
    }
    success
}

pub(super) fn remove(items: &mut [Choice], target: Target) -> bool {
    profiles(|mgr| {
        let Some(ids) = current().and_then(|before| removal_list(items, target, &before)) else {
            return Ok(false);
        };
        if !active(mgr) {
            return Ok(false);
        }
        // Send only the reviewed IDs. Read back the result even on a partial failure.
        change(&ids, true);
        Ok(current().is_some_and(|after| reconcile(items, target, &after)))
    })
    .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_profiles_and_layouts_only() {
        let mut p: LayoutOrTip = unsafe { std::mem::zeroed() };
        p.kind = TF_PROFILETYPE_INPUTPROCESSOR;
        p.category = GUID_TFCAT_TIP_KEYBOARD;
        p.class = MICROSOFT;
        p.profile = MS_PINYIN;
        p.lang = ZH;
        assert_eq!(
            identity(&p).unwrap(),
            "0x0804:{81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E}{FA550B04-5AD7-411F-A5AC-CA038EC515D7}"
        );
        p.class = GUID::from_u128(42);
        for lang in [0x0404, 0x0804, 0x0c04, 0x1004, 0x1404] {
            p.lang = lang;
            assert!(identity(&p).is_some());
        }
        p.lang = 0x409;
        assert!(identity(&p).is_none());
        p.lang = ZH;
        p.flags = 2;
        assert!(identity(&p).is_none());
        p.flags = 0;
        p.class = RUSTYPE;
        assert!(identity(&p).is_none());
        p.class = GUID::zeroed();
        p.kind = TF_PROFILETYPE_KEYBOARDLAYOUT;
        for (text, ok) in [
            ("0804:00000409", true),
            ("0409:00000409", false),
            ("0804:00000409;0409:00000409", false),
        ] {
            p.id.fill(0);
            for (dst, c) in p.id.iter_mut().zip(text.encode_utf16()) {
                *dst = c;
            }
            assert_eq!(identity(&p).is_some(), ok);
        }
    }
    #[test]
    fn only_reviewed_ids_can_be_removed() {
        let mut items = vec![
            Choice::microsoft(),
            Choice::microsoft(),
            Choice::microsoft(),
        ];
        items[1].id = "0x0404:00000409".into();
        items[2].removed = true;
        let a = items[0].id.clone();
        let b = items[1].id.clone();
        let before = [a.clone(), b.clone(), "0x0C04:00000409".into()];
        assert_eq!(
            removal_list(&items, Target::All, &before).unwrap(),
            format!("{a};{b}")
        );
        assert_eq!(removal_list(&items, Target::One(1), &before).unwrap(), b);
        assert!(removal_list(&items, Target::All, &before[1..]).is_none());
        assert!(!reconcile(&mut items, Target::All, &before[1..]));
        assert!(items[0].removed && !items[1].removed && items[2].removed);
        assert_eq!(removal_list(&items, Target::All, &before[1..]).unwrap(), b);
    }
    #[test]
    #[ignore = "read-only check on a Windows desktop with TSF"]
    fn installed_profiles() {
        profiles(|mgr| {
            let choices = enumerate(mgr).expect("Input list unavailable");
            println!(
                "Rustype active: {}, other Chinese keyboards: {}, offer Pinyin: {}",
                active(mgr),
                choices.len(),
                offer_pinyin()
            );
            Ok(())
        })
        .unwrap();
    }
}
