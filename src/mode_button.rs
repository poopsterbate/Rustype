//! Engine-owned optional TSF button. Older V1 loaders register a legacy
//! menu on startup, so take over only the entry whose service is Rustype.
#![allow(non_snake_case)]
use std::{
    cell::{Cell, OnceCell, RefCell},
    ptr::null_mut,
    rc::Rc,
};
use windows::{
    Win32::{
        Foundation::*,
        UI::{TextServices::*, WindowsAndMessaging::HICON},
    },
    core::*,
};
use windows_sys::{
    Win32::{
        Globalization::GetUserDefaultUILanguage,
        Graphics::{Dwm::DwmGetColorizationColor, Gdi::*},
        System::{LibraryLoader::*, Registry::*},
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::w,
};

const CLSID: GUID = GUID::from_u128(0x128f0dd7_bec5_4ac0_8916_7e66d4ada36c);
const SETTINGS: u32 = 1;
const UPDATES: u32 = 2;
const COOKIE: u32 = 1;
const NO_CONNECTION: HRESULT = HRESULT(0x80040200u32 as _);
const ADVISE_LIMIT: HRESULT = HRESULT(0x80040201u32 as _);

#[derive(Default)]
struct State {
    toggle: OnceCell<Box<dyn Fn()>>,
    english: Cell<bool>,
    visible: Cell<bool>,
    sink: RefCell<Option<ITfLangBarItemSink>>,
}
impl State {
    fn notify(&self, flags: u32) {
        let sink = self.sink.borrow().clone();
        if let Some(s) = sink {
            unsafe {
                let _ = s.OnUpdate(flags);
            }
        }
    }
}
pub(crate) fn thread() -> Result<ITfThreadMgr> {
    // TF_GetThreadMgr has no import library. Use only the TSF module already
    // hosting this apartment, without creating another manager.
    unsafe {
        let dll = GetModuleHandleW(w!("msctf.dll"));
        if dll.is_null() {
            return Err(E_FAIL.into());
        }
        let address = GetProcAddress(dll, c"TF_GetThreadMgr".as_ptr().cast()).ok_or(E_FAIL)?;
        type Get = unsafe extern "system" fn(*mut *mut std::ffi::c_void) -> HRESULT;
        let get: Get = std::mem::transmute(address);
        let mut raw = null_mut();
        get(&mut raw).ok()?;
        if raw.is_null() {
            return Err(E_FAIL.into());
        }
        Ok(ITfThreadMgr::from_raw(raw))
    }
}
#[derive(Default)]
pub(crate) struct ModeButton {
    state: Rc<State>,
    attached: RefCell<Option<(ITfLangBarItemMgr, ITfLangBarItem)>>,
}
impl ModeButton {
    pub fn bind(&self, toggle: impl Fn() + 'static, visible: bool) {
        let _ = self.state.toggle.set(Box::new(toggle));
        let _ = self.sync(visible, true);
    }
    pub fn apply(&self, visible: bool) {
        if self.state.toggle.get().is_some() && self.attached.borrow().is_some() != visible {
            let _ = self.sync(visible, false);
        }
    }
    fn sync(&self, visible: bool, binding: bool) -> Result<()> {
        if !binding && !visible {
            self.detach();
            return Ok(());
        }
        let manager = thread()?.cast::<ITfLangBarItemMgr>()?;
        unsafe {
            if let Ok(old) = manager.GetItem(&GUID_LBI_INPUTMODE) {
                let mut info = TF_LANGBARITEMINFO::default();
                old.GetInfo(&mut info)?;
                if info.clsidService != CLSID {
                    return Ok(());
                }
                manager.RemoveItem(&old)?;
            }
            if visible {
                let button = Button::make(self.state.clone()).cast::<ITfLangBarItem>()?;
                manager.AddItem(&button)?;
                self.attached.replace(Some((manager, button)));
            }
        }
        Ok(())
    }
    fn detach(&self) {
        if let Some((manager, item)) = self.attached.take() {
            // RemoveItem matches by GUID. The replacement may already have
            // attached its own item before the old engine is released.
            unsafe {
                if manager
                    .GetItem(&GUID_LBI_INPUTMODE)
                    .is_ok_and(|current| current == item)
                {
                    let _ = manager.RemoveItem(&item);
                }
            }
            self.state.sink.take();
        }
    }
    pub fn update(&self, english: bool) {
        if self.state.english.replace(english) != english {
            self.refresh();
        }
    }
    pub fn refresh(&self) {
        self.state
            .notify(TF_LBI_ICON | TF_LBI_TOOLTIP | TF_LBI_TEXT);
    }
}
impl Drop for ModeButton {
    fn drop(&mut self) {
        self.detach();
    }
}
fn preference(name: *const u16, fallback: u32) -> u32 {
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Rustype"),
            name,
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut n as *mut u32).cast(),
            &mut 4,
        ) == 0
        {
            n
        } else {
            fallback
        }
    }
}
fn language(choice: u32, system: u16) -> usize {
    match choice {
        1..=3 => choice as usize - 1,
        _ => match system {
            0x404 | 0xc04 | 0x1404 | 0x7c04 => 2,
            0x804 | 0x1004 | 0x0004 => 1,
            _ => 0,
        },
    }
}
fn locale() -> usize {
    language(preference(w!("Language"), 0), unsafe {
        GetUserDefaultUILanguage()
    })
}
fn labels() -> [&'static str; 2] {
    [
        ["Rustype Settings", "Updates"],
        ["Rustype 设置", "更新"],
        ["Rustype 設定", "更新"],
    ][locale()]
}
fn launch(id: u32) -> Result<()> {
    let args = match id {
        SETTINGS => w!("--settings"),
        UPDATES => w!("--updates"),
        _ => return Err(E_INVALIDARG.into()),
    };
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    let mut path = [0u16; 32768];
    let n =
        unsafe { GetModuleFileNameW(crate::popup::module(), path.as_mut_ptr(), path.len() as u32) }
            as usize;
    if n == 0 || n >= path.len() {
        return Err(E_FAIL.into());
    }
    let file = std::path::PathBuf::from(std::ffi::OsString::from_wide(&path[..n]));
    let root = file
        .parent()
        .and_then(std::path::Path::parent)
        .ok_or(E_FAIL)?;
    let wide = |path: &std::path::Path| {
        path.as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>()
    };
    let exe = root.join("RustypeSettings.exe");
    if !exe.is_file() {
        return Err(E_FAIL.into());
    }
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            wide(&exe).as_ptr(),
            args,
            wide(root).as_ptr(),
            SW_SHOWNORMAL,
        )
    };
    if rc as isize <= 32 {
        Err(E_FAIL.into())
    } else {
        Ok(())
    }
}

#[implement(ITfLangBarItemButton, ITfSource)]
struct Button {
    state: Rc<State>,
}
impl Button {
    fn make(state: Rc<State>) -> ITfLangBarItemButton {
        state.visible.set(true);
        Button { state }.into()
    }
}
impl ITfLangBarItem_Impl for Button_Impl {
    fn GetInfo(&self, p: *mut TF_LANGBARITEMINFO) -> Result<()> {
        let info = unsafe { p.as_mut() }.ok_or(E_POINTER)?;
        *info = TF_LANGBARITEMINFO {
            clsidService: CLSID,
            guidItem: GUID_LBI_INPUTMODE,
            dwStyle: TF_LBI_STYLE_BTN_BUTTON | TF_LBI_STYLE_SHOWNINTRAY,
            ..Default::default()
        };
        for (to, from) in info
            .szDescription
            .iter_mut()
            .zip("Rustype 全拼".encode_utf16())
        {
            *to = from;
        }
        Ok(())
    }
    fn GetStatus(&self) -> Result<u32> {
        Ok(if self.state.visible.get() {
            0
        } else {
            TF_LBI_STATUS_HIDDEN
        })
    }
    fn Show(&self, show: BOOL) -> Result<()> {
        if self.state.visible.replace(show.as_bool()) != show.as_bool() {
            self.state.notify(TF_LBI_STATUS);
        }
        Ok(())
    }
    fn GetTooltipString(&self) -> Result<BSTR> {
        let i = locale();
        let mode = if self.state.english.get() {
            if let Some(pack) = crate::settings::Preferences::load().packs.iter().next() {
                return Ok(BSTR::from(
                    format!("Rustype · English + {}", pack.name).as_str(),
                ));
            }
            ["English", "英文", "英文"]
        } else {
            ["Chinese", "中文", "中文"]
        };
        Ok(BSTR::from(format!("Rustype · {}", mode[i]).as_str()))
    }
}
impl ITfSource_Impl for Button_Impl {
    fn AdviseSink(&self, id: *const GUID, object: Ref<IUnknown>) -> Result<u32> {
        if unsafe { id.as_ref() } != Some(&ITfLangBarItemSink::IID) {
            return Err(NO_CONNECTION.into());
        }
        let sink = object.ok()?.cast::<ITfLangBarItemSink>()?;
        if self.state.sink.borrow().is_some() {
            return Err(ADVISE_LIMIT.into());
        }
        self.state.sink.replace(Some(sink));
        Ok(COOKIE)
    }
    fn UnadviseSink(&self, id: u32) -> Result<()> {
        if id != COOKIE || self.state.sink.take().is_none() {
            return Err(NO_CONNECTION.into());
        }
        Ok(())
    }
}
impl ITfLangBarItemButton_Impl for Button_Impl {
    fn InitMenu(&self, menu: Ref<ITfMenu>) -> Result<()> {
        let menu = menu.ok()?;
        for (id, label) in [SETTINGS, UPDATES].into_iter().zip(labels()) {
            let text: Vec<_> = label.encode_utf16().collect();
            unsafe {
                menu.AddMenuItem(
                    id,
                    0,
                    Default::default(),
                    Default::default(),
                    &text,
                    null_mut(),
                )?;
            }
        }
        Ok(())
    }
    fn OnMenuSelect(&self, id: u32) -> Result<()> {
        launch(id)
    }
    fn OnClick(&self, click: TfLBIClick, _: &POINT, _: *const RECT) -> Result<()> {
        if click == TF_LBI_CLK_RIGHT {
            return launch(SETTINGS);
        }
        if click == TF_LBI_CLK_LEFT
            && let Some(toggle) = self.state.toggle.get()
        {
            toggle();
        }
        Ok(())
    }
    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(if self.state.english.get() {
            if crate::settings::Preferences::load()
                .packs
                .iter()
                .next()
                .is_some()
            {
                "A"
            } else {
                "英"
            }
        } else {
            "中"
        }))
    }
    fn GetIcon(&self) -> Result<HICON> {
        let mut color = preference(w!("Accent"), u32::MAX);
        if color > 0xffffff {
            color = 0x1476d4;
            unsafe {
                DwmGetColorizationColor(&mut color, &mut 0);
            }
        }
        icon(self.state.english.get(), color & 0xffffff)
    }
}

// Render a real Chinese glyph at 4x only when TSF requests an icon.
fn pixels(english: bool, color: u32, size: usize) -> Vec<u32> {
    let fg = if ((color >> 16) * 299 + ((color >> 8) & 255) * 587 + (color & 255) * 114) > 156000 {
        0x101010u32
    } else {
        0xffffff
    };
    let n = (size * 4) as i32;
    let mut data = vec![0; size * size];
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        if dc.is_null() {
            return data;
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n,
                biHeight: -n,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        let font = CreateFontW(
            -n * 4 / 5,
            0,
            0,
            0,
            550,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            ANTIALIASED_QUALITY as u32,
            0,
            w!("Microsoft YaHei UI"),
        );
        if !bmp.is_null() && !font.is_null() && !bits.is_null() {
            let prev = SelectObject(dc, bmp);
            let prevfont = SelectObject(dc, font);
            let mut rect = windows_sys::Win32::Foundation::RECT {
                left: 0,
                top: 0,
                right: n,
                bottom: n,
            };
            FillRect(dc, &rect, GetStockObject(BLACK_BRUSH));
            SetTextColor(dc, 0xffffff);
            SetBkMode(dc, TRANSPARENT as i32);
            DrawTextW(
                dc,
                if !english {
                    w!("中")
                } else if crate::settings::Preferences::load()
                    .packs
                    .iter()
                    .next()
                    .is_some()
                {
                    w!("A")
                } else {
                    w!("英")
                },
                1,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            GdiFlush();
            let samples = std::slice::from_raw_parts(bits.cast::<u32>(), (n * n) as usize);
            let r = size as f32 * 0.24;
            for y in 0..size {
                for x in 0..size {
                    let mut ink = 0;
                    for j in 0..4 {
                        for i in 0..4 {
                            ink += samples[(4 * y + j) * n as usize + 4 * x + i] & 255;
                        }
                    }
                    let t = (ink / 16 * 115 / 100).min(255);
                    let edge = |x: usize| (r - 0.5 - x.min(size - 1 - x) as f32).max(0.);
                    let alpha = ((r + 0.5 - edge(x).hypot(edge(y))).clamp(0., 1.) * 255.) as u32;
                    let channel = |s: u32| {
                        ((((color >> s) & 255) * (255 - t) + ((fg >> s) & 255) * t) / 255 * alpha
                            / 255)
                            << s
                    };
                    data[y * size + x] = alpha << 24 | channel(16) | channel(8) | channel(0);
                }
            }
            SelectObject(dc, prevfont);
            SelectObject(dc, prev);
        }
        if !font.is_null() {
            DeleteObject(font);
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        DeleteDC(dc);
    }
    data
}
fn icon(english: bool, color: u32) -> Result<HICON> {
    unsafe {
        let n = GetSystemMetrics(SM_CXSMICON).clamp(16, 64);
        let data = pixels(english, color, n as usize);
        let mask = vec![0u8; ((n + 15) / 16 * 2 * n) as usize];
        let bitmap = CreateBitmap(n, n, 1, 32, data.as_ptr().cast());
        let mono = CreateBitmap(n, n, 1, 1, mask.as_ptr().cast());
        let result = if !bitmap.is_null() && !mono.is_null() {
            CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                hbmMask: mono,
                hbmColor: bitmap,
                ..Default::default()
            })
        } else {
            null_mut()
        };
        if !bitmap.is_null() {
            DeleteObject(bitmap);
        }
        if !mono.is_null() {
            DeleteObject(mono);
        }
        if result.is_null() {
            Err(E_FAIL.into())
        } else {
            Ok(HICON(result))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::HBITMAP;
    type Entries = Rc<RefCell<Vec<(u32, String)>>>;
    #[implement(ITfMenu)]
    struct Menu(Entries);
    impl ITfMenu_Impl for Menu_Impl {
        fn AddMenuItem(
            &self,
            id: u32,
            _: u32,
            _: HBITMAP,
            _: HBITMAP,
            label: &PCWSTR,
            len: u32,
            _: OutRef<ITfMenu>,
        ) -> Result<()> {
            let buf = unsafe { std::slice::from_raw_parts(label.0, len as usize) };
            self.0
                .borrow_mut()
                .push((id, String::from_utf16_lossy(buf)));
            Ok(())
        }
    }
    #[implement(ITfLangBarItemSink)]
    struct Sink(Rc<Cell<u32>>);
    impl ITfLangBarItemSink_Impl for Sink_Impl {
        fn OnUpdate(&self, flags: u32) -> Result<()> {
            self.0.set(flags);
            Ok(())
        }
    }
    #[test]
    fn menu_and_icon_events() -> Result<()> {
        let state = Rc::new(State::default());
        let button = Button::make(state.clone());
        let entries = Entries::default();
        let menu: ITfMenu = Menu(entries.clone()).into();
        let source = button.cast::<ITfSource>()?;
        let flags = Rc::new(Cell::new(0));
        let sink: ITfLangBarItemSink = Sink(flags.clone()).into();
        let sink = sink.cast::<IUnknown>()?;
        unsafe {
            let mut info = TF_LANGBARITEMINFO::default();
            button.GetInfo(&mut info)?;
            assert_eq!(info.guidItem, GUID_LBI_INPUTMODE);
            assert_ne!(info.dwStyle & TF_LBI_STYLE_SHOWNINTRAY, 0);
            assert_ne!(info.dwStyle & TF_LBI_STYLE_BTN_BUTTON, 0);
            let toggled = Rc::new(Cell::new(0));
            let count = toggled.clone();
            assert!(
                state
                    .toggle
                    .set(Box::new(move || count.set(count.get() + 1)))
                    .is_ok()
            );
            button.OnClick(TF_LBI_CLK_LEFT, POINT::default(), std::ptr::null())?;
            assert_eq!(toggled.get(), 1);
            button.InitMenu(&menu)?;
            let [settings, updates] = labels();
            assert_eq!(
                *entries.borrow(),
                [(SETTINGS, settings.into()), (UPDATES, updates.into())]
            );
            assert!(button.OnMenuSelect(99).is_err());
            let cookie = source.AdviseSink(&ITfLangBarItemSink::IID, &sink)?;
            assert!(source.AdviseSink(&ITfLangBarItemSink::IID, &sink).is_err());
            button.Show(false)?;
            assert_eq!(button.GetStatus()?, TF_LBI_STATUS_HIDDEN);
            assert_eq!(flags.get(), TF_LBI_STATUS);
            button.Show(true)?;
            for (english, expected) in [(false, "中"), (true, "英")] {
                state.english.set(english);
                state.notify(TF_LBI_ICON);
                assert_eq!(flags.get(), TF_LBI_ICON);
                assert_eq!(button.GetText()?.to_string(), expected);
                let icon = button.GetIcon()?;
                assert_ne!(DestroyIcon(icon.0), 0);
            }
            source.UnadviseSink(cookie)?;
            assert!(source.UnadviseSink(cookie).is_err());
        }
        Ok(())
    }
    #[test]
    fn accent_and_language() {
        assert_eq!(language(0, 0x804), 1);
        assert_eq!(language(0, 0x404), 2);
        assert_eq!(language(1, 0x804), 0);
        for size in [16, 20, 24, 32, 48, 64] {
            let cn = pixels(false, 0x23ab78, size);
            let en = pixels(true, 0x23ab78, size);
            assert_ne!(cn, en);
            for image in [cn, en] {
                assert!(image.contains(&0xff23ab78));
                assert!(image.contains(&0xffffffff));
                assert_eq!(image[0], 0);
            }
            assert!(pixels(true, 0xffffaa, size).contains(&0xff101010));
        }
    }
}
