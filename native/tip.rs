//! Profile operations shared by Settings and the Windows installer.
use windows::{
    Win32::{System::Com::*, UI::TextServices::*},
    core::{GUID, Result},
};
use windows_sys::{
    Win32::{Foundation::FreeLibrary, System::LibraryLoader::*},
    core::w,
};

pub const ZH: u16 = 0x0804;
pub const RUSTYPE: GUID = GUID::from_u128(0x128f0dd7_bec5_4ac0_8916_7e66d4ada36c);
pub const PINYIN: GUID = GUID::from_u128(0xf40b4a10_7f29_4844_b6d3_865692494d9e);
pub const MICROSOFT: GUID = GUID::from_u128(0x81d4e9c9_1d3b_41bc_9e6c_4b40bf79e35e);
pub const MS_PINYIN: GUID = GUID::from_u128(0xfa550b04_5ad7_411f_a5ac_ca038ec515d7);

pub fn profiles<T>(run: impl FnOnce(&ITfInputProcessorProfileMgr) -> Result<T>) -> Result<T> {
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
pub fn active(mgr: &ITfInputProcessorProfileMgr) -> bool {
    let mut p = TF_INPUTPROCESSORPROFILE::default();
    unsafe { mgr.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut p) }.is_ok()
        && p.dwProfileType == TF_PROFILETYPE_INPUTPROCESSOR
        && p.langid == ZH
        && p.clsid == RUSTYPE
        && p.guidProfile == PINYIN
}

// input.dll has no import library. Resolve exports only from System32.
fn input<T>(run: impl FnOnce(windows_sys::Win32::Foundation::HMODULE) -> Option<T>) -> Option<T> {
    unsafe {
        let dll = LoadLibraryExW(
            w!("input.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if dll.is_null() {
            return None;
        }
        let result = run(dll);
        FreeLibrary(dll);
        result
    }
}

pub fn change(tip: &str, remove: bool) -> bool {
    input(|dll| unsafe {
        let f = GetProcAddress(dll, c"InstallLayoutOrTip".as_ptr().cast())?;
        type Install = unsafe extern "system" fn(*const u16, u32) -> i32;
        let install: Install = std::mem::transmute(f);
        Some(install(crate::wide(tip).as_ptr(), u32::from(remove)) != 0)
    })
    .unwrap_or(false)
}

// LAYOUTORTIPPROFILE from EnumEnabledLayoutOrTip. Unlike a raw HKL, szId
// retains the language the user associated with a keyboard layout.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct LayoutOrTip {
    pub kind: u32,
    pub lang: u16,
    pub class: GUID,
    pub profile: GUID,
    pub category: GUID,
    pub substitute: u32,
    pub flags: u32,
    pub id: [u16; 260],
}
const _: () = assert!(size_of::<LayoutOrTip>() == 584);

pub fn input_list() -> Option<Vec<LayoutOrTip>> {
    use std::ptr::{null, null_mut};
    input(|dll| unsafe {
        type List = unsafe extern "system" fn(
            *const u16,
            *const u16,
            *const u16,
            *mut LayoutOrTip,
            u32,
        ) -> u32;
        let f = GetProcAddress(dll, c"EnumEnabledLayoutOrTip".as_ptr().cast())?;
        let list: List = std::mem::transmute(f);
        let count = list(null(), null(), null(), null_mut(), 0);
        if !(1..=4096).contains(&count) {
            return None;
        }
        let mut entries = vec![std::mem::zeroed(); count as usize];
        let copied = list(null(), null(), null(), entries.as_mut_ptr(), count);
        (copied == count).then_some(entries)
    })
}

pub fn rustype(remove: bool) -> bool {
    change(&format!("0x0804:{{{RUSTYPE:?}}}{{{PINYIN:?}}}"), remove)
}

// Before unregistering, switch only an active Rustype session and only to
// an already enabled Microsoft Pinyin profile.
pub fn detach() -> Result<()> {
    profiles(|mgr| unsafe {
        let mut other = TF_INPUTPROCESSORPROFILE::default();
        let kind = TF_PROFILETYPE_INPUTPROCESSOR;
        let session = TF_IPPMF_FORSESSION;
        if active(mgr)
            && mgr
                .GetProfile(
                    kind,
                    ZH,
                    &MICROSOFT,
                    &MS_PINYIN,
                    Default::default(),
                    &mut other,
                )
                .is_ok()
            && other.dwFlags & TF_IPP_FLAG_ENABLED != 0
        {
            let _ = mgr.ActivateProfile(
                kind,
                ZH,
                &MICROSOFT,
                &MS_PINYIN,
                Default::default(),
                session,
            );
        }
        let _ = mgr.DeactivateProfile(kind, ZH, &RUSTYPE, &PINYIN, Default::default(), session);
        mgr.ReleaseInputProcessor(&RUSTYPE, 0)
    })
}
