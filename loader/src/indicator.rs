//! Windows owns the input indicator. Only an active text service adds a
//! button. No polling, global keyboard hooks or per-application tray icons.
#![allow(non_snake_case)]
use crate::{
    abi::REFRESH_ICON,
    engine,
    server::{CLSID, Lifetime},
};
use std::{
    cell::{Cell, RefCell},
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
        System::Registry::*,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::w,
};

const SETTINGS: u32 = 1;
const UPDATES: u32 = 2;
const COOKIE: u32 = 1;
const NO_CONNECTION: HRESULT = HRESULT(0x80040200u32 as _);
const ADVISE_LIMIT: HRESULT = HRESULT(0x80040201u32 as _);

#[derive(Default)]
struct State {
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
pub struct Indicator {
    manager: ITfLangBarItemMgr,
    item: ITfLangBarItem,
    state: Rc<State>,
}
impl Indicator {
    pub fn attach(thread: &ITfThreadMgr) -> Result<Self> {
        let manager = thread.cast::<ITfLangBarItemMgr>()?;
        let state = Rc::new(State::default());
        let item = Button::make(state.clone()).cast::<ITfLangBarItem>()?;
        unsafe {
            manager.AddItem(&item)?;
        }
        Ok(Self {
            manager,
            item,
            state,
        })
    }
    pub fn update(&self, value: usize) {
        if value == REFRESH_ICON
            || (value < 2 && self.state.english.replace(value == 1) != (value == 1))
        {
            self.state
                .notify(TF_LBI_ICON | TF_LBI_TOOLTIP | TF_LBI_TEXT);
        }
    }
}
impl Drop for Indicator {
    fn drop(&mut self) {
        unsafe {
            let _ = self.manager.RemoveItem(&self.item);
        }
        let _ = self.state.sink.take();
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
    let channel = engine::directory().ok_or(E_FAIL)?;
    let root = channel.parent().ok_or(E_FAIL)?;
    let exe = root.join("RustypeSettings.exe");
    if !exe.is_file() {
        return Err(E_FAIL.into());
    }
    let rc = unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            engine::wide(&exe).as_ptr(),
            args,
            engine::wide(root).as_ptr(),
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
    _live: Lifetime,
}
impl Button {
    fn make(state: Rc<State>) -> ITfLangBarItemButton {
        state.visible.set(true);
        Button {
            state,
            _live: Lifetime::new(),
        }
        .into()
    }
}
impl ITfLangBarItem_Impl for Button_Impl {
    fn GetInfo(&self, p: *mut TF_LANGBARITEMINFO) -> Result<()> {
        let info = unsafe { p.as_mut() }.ok_or(E_POINTER)?;
        *info = TF_LANGBARITEMINFO {
            clsidService: CLSID,
            guidItem: GUID_LBI_INPUTMODE,
            dwStyle: TF_LBI_STYLE_BTN_MENU | TF_LBI_STYLE_SHOWNINTRAY,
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
        // Older hosts deliver right clicks directly instead of requesting InitMenu.
        if click == TF_LBI_CLK_RIGHT || click == TF_LBI_CLK_LEFT {
            launch(SETTINGS)
        } else {
            Ok(())
        }
    }
    fn GetText(&self) -> Result<BSTR> {
        Ok(BSTR::from(if self.state.english.get() {
            "EN"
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

// Draw the glyphs on the device pixel grid so both fit even at 16 px.
// A fresh icon belongs to TSF, which destroys it after display.
fn pixels(english: bool, color: u32, size: usize) -> Vec<u32> {
    let fg = if ((color >> 16) * 299 + ((color >> 8) & 255) * 587 + (color & 255) * 114) > 156000 {
        0x101010
    } else {
        0xffffff
    };
    let mut data = Vec::with_capacity(size * size);
    for j in 0..size {
        for i in 0..size {
            let x = (2 * i + 1) * 8 / size;
            let y = (2 * j + 1) * 8 / size;
            let edge = x.min(15 - x) + y.min(15 - y) < 2;
            let ink = if english {
                (4..=11).contains(&y)
                    && ((2..=6).contains(&x) && (x == 2 || x == 3 || matches!(y, 4 | 7 | 11))
                        || x == 8
                        || x == 13
                        || (9..=12).contains(&x) && x == 9 + (y - 4) / 2)
            } else {
                ((7..=8).contains(&x) && (2..=13).contains(&y))
                    || ((3..=12).contains(&x) && matches!(y, 4 | 10))
                    || (matches!(x, 3 | 12) && (4..=10).contains(&y))
            };
            data.push(if edge {
                0
            } else {
                0xff000000 | if ink { fg } else { color }
            });
        }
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
        let _serial = crate::server::COM_TEST.lock().unwrap();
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
            for (english, expected) in [(false, "中"), (true, "EN")] {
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
