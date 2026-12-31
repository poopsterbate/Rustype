//! Engine-owned optional TSF button. Older V1 loaders register a legacy
//! menu on startup, so take over only the entry whose service is Rustype.
#![allow(non_snake_case)]
#[path = "accent.rs"]
mod accent;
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
        Graphics::Gdi::*,
        System::{LibraryLoader::*, Registry::*},
        UI::{Accessibility::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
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
    read(w!("Software\\Rustype"), name, fallback)
}
fn read(path: *const u16, name: *const u16, fallback: u32) -> u32 {
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(
            HKEY_CURRENT_USER,
            path,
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
        icon(self.state.english.get(), taskbar_ink())
    }
}

fn taskbar_ink() -> u32 {
    let mut high = HIGHCONTRASTW {
        cbSize: std::mem::size_of::<HIGHCONTRASTW>() as u32,
        ..Default::default()
    };
    unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            high.cbSize,
            (&mut high as *mut HIGHCONTRASTW).cast(),
            0,
        );
        if high.dwFlags & HCF_HIGHCONTRASTON != 0 {
            let c = GetSysColor(COLOR_WINDOWTEXT);
            return (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255);
        }
    }
    let night = read(
        w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
        w!("SystemUsesLightTheme"),
        1,
    ) == 0;
    accent::ink(accent::resolve(preference(w!("Accent"), u32::MAX)), night)
}

// Render only when TSF requests an icon. Leave room for font bearings
// while measuring the glyph, then fit the actual strokes to the tray slot.
fn pixels(english: bool, color: u32, size: usize) -> Vec<u32> {
    let n = (size * 5) as i32;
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
            -(size as i32) * 4,
            0,
            0,
            0,
            700,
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
            let stride = n as usize;
            let (mut left, mut right, mut top, mut bottom) = (stride, 0, stride, 0);
            for (y, row) in samples.chunks_exact(stride).enumerate() {
                if let Some(x) = row.iter().position(|v| v & 255 != 0) {
                    left = left.min(x);
                    right = right.max(row.iter().rposition(|v| v & 255 != 0).unwrap() + 1);
                    top = top.min(y);
                    bottom = y + 1;
                }
            }
            if right > left {
                let span = (right - left).max(bottom - top);
                // A half pixel of clear space at each end protects the
                // brush tips. Premultiply RGB by coverage for CreateIconIndirect.
                let samples_per_side = 4 * size;
                let scale = |i: usize, len: usize| {
                    ((2 * i + 1) * (span + 4) / (2 * samples_per_side))
                        .checked_sub(2 + (span - len) / 2)
                        .filter(|&v| v < len)
                };
                for i in 0..samples_per_side {
                    let Some(y) = scale(i, bottom - top) else {
                        continue;
                    };
                    for j in 0..samples_per_side {
                        if let Some(x) = scale(j, right - left) {
                            data[(i / 4) * size + j / 4] +=
                                samples[(top + y) * stride + left + x] & 255;
                        }
                    }
                }
                for px in &mut data {
                    let alpha = (*px + 8) / 16;
                    let channel = |s: u32| ((((color >> s) & 255) * alpha + 127) / 255) << s;
                    *px = alpha << 24 | channel(16) | channel(8) | channel(0);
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
        let custom = accent::resolve(0xbf3678);
        assert_eq!(accent::ink(custom, false), 0xbf3678);
        assert_ne!(accent::ink(custom, true), accent::ink(0x1476d4, true));
        assert_eq!(accent::ink(0, true), 0x757575);
        assert_eq!(accent::ink(0xffffff, false), 0x9e9e9e);
        for size in [16, 20, 24, 32, 48, 64] {
            let cn = pixels(false, 0x23ab78, size);
            let en = pixels(true, 0x23ab78, size);
            assert_ne!(cn, en);
            for image in [cn, en] {
                assert!(image.contains(&0xff23ab78));
                let coverage: u32 = image.iter().map(|v| v >> 24).sum();
                assert!(coverage < (size * size * 155) as u32);
                assert_eq!(image[0], 0);
                let rows = image
                    .chunks(size)
                    .filter(|r| r.iter().any(|&px| px != 0))
                    .count();
                assert!(rows >= size - 2, "visible rows {rows} at size {size}");
                for pixel in image {
                    let a = pixel >> 24;
                    for s in [0, 8, 16] {
                        assert_eq!(
                            (pixel >> s) & 255,
                            (((0x23ab78 >> s) & 255) * a + 127) / 255
                        );
                    }
                }
            }
            assert!(pixels(true, 0xffffaa, size).contains(&0xffffffaa));
        }
    }
}
