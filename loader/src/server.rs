//! COM class factory and registration for the x86 and x64 TSF views.
#![allow(non_snake_case, unsafe_op_in_unsafe_fn)]
use std::{
    ffi::c_void,
    ptr::{null, null_mut},
    sync::atomic::{AtomicUsize, Ordering::SeqCst},
};
use windows::{
    Win32::{
        Foundation::*,
        System::Com::*,
        UI::{Input::KeyboardAndMouse::HKL, TextServices::*},
    },
    core::*,
};
use windows_sys::Win32::System::{LibraryLoader::GetModuleFileNameW, Registry::*};

pub const CLSID: GUID = GUID::from_u128(0x128f0dd7_bec5_4ac0_8916_7e66d4ada36c);
pub const PROFILE: GUID = GUID::from_u128(0xf40b4a10_7f29_4844_b6d3_865692494d9e);
const LANG: u16 = 0x0804;
const NAME: &str = "Rustype 全拼";
const CATEGORIES: [GUID; 3] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
];
static REFERENCES: AtomicUsize = AtomicUsize::new(0);
pub struct Lifetime;
impl Lifetime {
    pub fn new() -> Self {
        REFERENCES.fetch_add(1, SeqCst);
        Self
    }
}
impl Drop for Lifetime {
    fn drop(&mut self) {
        REFERENCES.fetch_sub(1, SeqCst);
    }
}

#[implement(IClassFactory)]
struct Factory(Lifetime);

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        out: *mut *mut c_void,
    ) -> Result<()> {
        if out.is_null() || iid.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe {
            *out = null_mut();
        }
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        unsafe { crate::tsf::Service::create().query(iid, out).ok() }
    }
    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            REFERENCES.fetch_add(1, SeqCst);
        } else {
            REFERENCES.fetch_sub(1, SeqCst);
        }
        Ok(())
    }
}

#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetClassObject(
    class: *const GUID,
    iid: *const GUID,
    out: *mut *mut c_void,
) -> HRESULT {
    if class.is_null() || iid.is_null() || out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if *class != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = Factory(Lifetime::new()).into();
    factory.query(iid, out)
}

#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if REFERENCES.load(SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

unsafe fn set(key: &str, name: *const u16, value: &[u16]) -> Result<()> {
    let status = RegSetKeyValueW(
        HKEY_LOCAL_MACHINE,
        wide(key).as_ptr(),
        name,
        REG_SZ,
        value.as_ptr().cast(),
        std::mem::size_of_val(value) as u32,
    );
    HRESULT::from_win32(status).ok()
}

unsafe fn registration(install: bool) -> Result<()> {
    let base = format!("Software\\Classes\\CLSID\\{{{CLSID:?}}}");
    let categories: ITfCategoryMgr =
        CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
    let profiles: ITfInputProcessorProfileMgr =
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
    if install {
        let mut file = vec![0u16; 32768];
        let len =
            GetModuleFileNameW(crate::module(), file.as_mut_ptr(), file.len() as u32) as usize;
        if len == 0 || len >= file.len() {
            return Err(E_FAIL.into());
        }
        file.truncate(len + 1);
        let sub = format!("{base}\\InprocServer32");
        set(&base, null(), &wide(NAME))?;
        set(&sub, null(), &file)?;
        set(&sub, wide("ThreadingModel").as_ptr(), &wide("Apartment"))?;
        let name: Vec<_> = NAME.encode_utf16().collect();
        profiles.RegisterProfile(
            &CLSID,
            LANG,
            &PROFILE,
            &name,
            &file[..len],
            0,
            HKL::default(),
            0,
            false,
            0,
        )?;
        for cat in CATEGORIES {
            categories.RegisterCategory(&CLSID, &cat, &CLSID)?
        }
    } else {
        for cat in CATEGORIES {
            let _ = categories.UnregisterCategory(&CLSID, &cat, &CLSID);
        }
        let _ = profiles.UnregisterProfile(&CLSID, LANG, &PROFILE, 0);
        if let Ok(old) = profiles.cast::<ITfInputProcessorProfiles>() {
            let _ = old.Unregister(&CLSID);
        }
        let status = RegDeleteTreeW(HKEY_LOCAL_MACHINE, wide(&base).as_ptr());
        if status != 2 {
            HRESULT::from_win32(status).ok()?;
        }
    }
    Ok(())
}

unsafe fn register(install: bool) -> HRESULT {
    let init = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    if init.is_err() && init != RPC_E_CHANGED_MODE {
        return init;
    }
    let result = registration(install);
    if init.is_ok() {
        CoUninitialize()
    }
    result.into()
}
#[unsafe(no_mangle)]
unsafe extern "system" fn DllRegisterServer() -> HRESULT {
    register(true)
}
#[unsafe(no_mangle)]
unsafe extern "system" fn DllUnregisterServer() -> HRESULT {
    register(false)
}

// DllCanUnloadNow covers all concurrent COM objects in this process.
#[cfg(test)]
pub static COM_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());
#[test]
fn factory_supports_tsf() {
    let _serial = COM_TEST.lock().unwrap();
    unsafe {
        let mut raw = null_mut();
        DllGetClassObject(&CLSID, &IClassFactory::IID, &mut raw)
            .ok()
            .unwrap();
        let factory = IClassFactory::from_raw(raw);
        let tip: ITfTextInputProcessor = factory.CreateInstance(None).unwrap();
        assert!(tip.cast::<ITfTextInputProcessorEx>().is_ok());
        assert!(tip.cast::<ITfKeyEventSink>().is_ok());
        assert!(tip.cast::<ITfThreadMgrEventSink>().is_ok());
        assert_eq!(DllCanUnloadNow(), S_FALSE);
        drop((tip, factory));
        assert_eq!(DllCanUnloadNow(), S_OK);
    }
}
