//! Quick setup only. Keep the list read-only until a user confirms one row.
//! A removed entry stays in this session so the same user can add it back.
use windows::{
    Win32::{System::Com::*, UI::TextServices::*},
    core::{GUID, Interface, Result},
};
use windows_sys::{
    Win32::{Foundation::FreeLibrary, System::LibraryLoader::*},
    core::w,
};

const ZH: u16 = 0x0804;
const RUSTYPE: GUID = GUID::from_u128(0x128f0dd7_bec5_4ac0_8916_7e66d4ada36c);
const PINYIN: GUID = GUID::from_u128(0xf40b4a10_7f29_4844_b6d3_865692494d9e);
const MICROSOFT: GUID = GUID::from_u128(0x81d4e9c9_1d3b_41bc_9e6c_4b40bf79e35e);
const MS_PINYIN: GUID = GUID::from_u128(0xfa550b04_5ad7_411f_a5ac_ca038ec515d7);

pub(super) struct Choice {
    class: GUID,
    id: GUID,
    pub name: String,
    pub removed: bool,
}

fn profiles<T>(run: impl FnOnce(&ITfInputProcessorProfileMgr) -> Result<T>) -> Result<T> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _apt = Apartment;
        let mgr = CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        run(&mgr)
    }
}
fn active(mgr: &ITfInputProcessorProfileMgr) -> bool {
    let mut p = TF_INPUTPROCESSORPROFILE::default();
    unsafe { mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p) }.is_ok()
        && p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
        && p.langid == ZH
        && p.clsid == RUSTYPE
        && p.guidProfile == PINYIN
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

fn eligible(p: &TF_INPUTPROCESSORPROFILE) -> bool {
    p.langid == ZH
        && p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
        && p.catid == GUID_TFCAT_TIP_KEYBOARD
        && p.dwFlags & TF_IPP_FLAG_ENABLED != 0
        && p.clsid != RUSTYPE
        && p.clsid != GUID::zeroed()
        && p.guidProfile != GUID::zeroed()
        && (p.clsid != MICROSOFT || p.guidProfile == MS_PINYIN)
}
fn enumerate(mgr: &ITfInputProcessorProfileMgr) -> Result<Vec<Choice>> {
    unsafe {
        let profiles = mgr.EnumProfiles(ZH)?;
        let names = mgr.cast::<ITfInputProcessorProfiles>()?;
        let mut items = vec![];
        let mut buf = [TF_INPUTPROCESSORPROFILE::default()];
        let mut count = 0;
        loop {
            profiles.Next(&mut buf, &mut count)?;
            if count != 1 {
                break;
            }
            let p = buf[0];
            if !eligible(&p) {
                continue;
            }
            if p.clsid == MICROSOFT {
                items.push(Choice::microsoft());
            } else if let Ok(name) =
                names.GetLanguageProfileDescription(&p.clsid, ZH, &p.guidProfile)
            {
                let name = name.to_string();
                let latin = name.to_ascii_lowercase();
                if name.contains("拼音") || latin.contains("pinyin") || latin.contains("pin yin")
                {
                    items.push(Choice {
                        class: p.clsid,
                        id: p.guidProfile,
                        name,
                        removed: false,
                    });
                }
            }
        }
        Ok(items)
    }
}
pub(super) fn others() -> Vec<Choice> {
    profiles(enumerate).unwrap_or_default()
}
impl Choice {
    pub fn microsoft() -> Self {
        Self {
            class: MICROSOFT,
            id: MS_PINYIN,
            name: "Microsoft Pinyin".into(),
            removed: false,
        }
    }
    fn tip(&self) -> String {
        format!("0x0804:{{{:?}}}{{{:?}}}", self.class, self.id)
    }
    pub fn change(&mut self) -> bool {
        let ok = profiles(|mgr| {
            // Never drop the active keyboard or apply a stale selection.
            let listed = enumerate(mgr)?
                .iter()
                .any(|p| p.class == self.class && p.id == self.id);
            if listed == self.removed || (!self.removed && !active(mgr)) {
                return Ok(false);
            }
            // InstallLayoutOrTip has no import library. Restrict lookup to System32.
            unsafe {
                let dll = LoadLibraryExW(
                    w!("input.dll"),
                    std::ptr::null_mut(),
                    LOAD_LIBRARY_SEARCH_SYSTEM32,
                );
                if dll.is_null() {
                    return Ok(false);
                }
                let ok =
                    GetProcAddress(dll, c"InstallLayoutOrTip".as_ptr().cast()).is_some_and(|f| {
                        type Install = unsafe extern "system" fn(*const u16, u32) -> i32;
                        let install: Install = std::mem::transmute(f);
                        install(super::wide(&self.tip()).as_ptr(), u32::from(!self.removed)) != 0
                    });
                FreeLibrary(dll);
                Ok(ok)
            }
        })
        .unwrap_or(false);
        if ok {
            self.removed = !self.removed;
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_other_enabled_pinyin_profiles() {
        let mut p = TF_INPUTPROCESSORPROFILE {
            dwProfileType: TF_PROFILETYPE_INPUTPROCESSOR,
            langid: ZH,
            catid: GUID_TFCAT_TIP_KEYBOARD,
            dwFlags: TF_IPP_FLAG_ENABLED,
            clsid: MICROSOFT,
            guidProfile: MS_PINYIN,
            ..Default::default()
        };
        assert!(eligible(&p));
        assert_eq!(
            Choice::microsoft().tip(),
            "0x0804:{81D4E9C9-1D3B-41BC-9E6C-4B40BF79E35E}{FA550B04-5AD7-411F-A5AC-CA038EC515D7}"
        );
        p.dwFlags = 0;
        assert!(!eligible(&p));
        p.dwFlags = TF_IPP_FLAG_ENABLED;
        p.guidProfile = PINYIN;
        assert!(!eligible(&p));
        p.clsid = RUSTYPE;
        assert!(!eligible(&p));
    }
    #[test]
    #[ignore = "read-only check on a Windows desktop with TSF"]
    fn installed_profiles() {
        profiles(|mgr| {
            let choices = enumerate(mgr)?;
            println!(
                "Rustype active: {}, other Pinyin keyboards: {}",
                active(mgr),
                choices.len()
            );
            Ok(())
        })
        .unwrap();
    }
}
