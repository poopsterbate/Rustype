//! The settings process has no resident component. All persistent preferences
//! are shared with the TSF engine. A single hidden check path never writes them.
#![allow(unsafe_op_in_unsafe_fn)]
#[path = "../src/refresh.rs"]
mod refresh;
use crate::{
    pages::{self, Kind, Row, TABS},
    setup,
};
use std::{
    collections::BTreeMap,
    mem::{size_of, zeroed},
    os::windows::process::CommandExt,
    process::Command,
    ptr::{null, null_mut},
    sync::mpsc::{Receiver, channel},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Globalization::*,
        Graphics::{Dwm::*, Gdi::*},
        System::{LibraryLoader::*, Registry::*, Threading::*},
        UI::{
            Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
type Color = u32;
const TITLE: &str = "Rustype Settings";
const PATH: &str = r"Software\Rustype";
const DEFAULTS: &[(&str, i32)] = &[
    ("Theme", 0),
    ("Traditional", 0),
    ("Scale", 100),
    ("Spacing", 1),
    ("Accent", -1),
    ("IdleSeconds", 3),
    ("SwitchKey", 16),
    ("SwitchPopup", 1),
    ("ModeButton", 0),
    ("Completions", 1),
    ("AutoEnglish", 1),
    ("Emoji", 1),
    ("HoverMs", 700),
    ("TranslateOnPause", 1),
    ("SuggestionDelayMs", 0),
];
const SITE: &str = "https://github.com/poopsterbate/Rustype";
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn read(root: HKEY, path: &str, key: &str, default: i32) -> i32 {
    let mut value = 0i32;
    if unsafe {
        RegGetValueW(
            root,
            wide(path).as_ptr(),
            wide(key).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            (&mut value as *mut i32).cast(),
            &mut 4,
        )
    } == 0
    {
        value
    } else {
        default
    }
}
fn get(key: &str, default: i32) -> i32 {
    read(HKEY_CURRENT_USER, PATH, key, default)
}
fn put(key: &str, value: i32) -> bool {
    unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            wide(PATH).as_ptr(),
            wide(key).as_ptr(),
            REG_DWORD,
            (&value as *const i32).cast(),
            4,
        ) == 0
    }
}
fn feed() -> String {
    let mut buf = [0u16; 1024];
    let mut n = 2048;
    if unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(PATH).as_ptr(),
            w!("Source"),
            RRF_RT_REG_SZ,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut n,
        )
    } == 0
    {
        String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)])
    } else {
        option_env!("RUSTYPE_FEED")
            .unwrap_or("poopsterbate/Rustype")
            .to_string()
    }
}
unsafe extern "system" fn notify(hwnd: HWND, _: LPARAM) -> i32 {
    let mut name = [0; 128];
    let n = GetClassNameW(hwnd, name.as_mut_ptr(), 128);
    let class = String::from_utf16_lossy(&name[..n as usize]);
    if class.starts_with(refresh::CLASS) {
        PostMessageW(hwnd, refresh::CHANGED, 0, 0);
    } else if class.starts_with("Rustype.Candidates.") {
        // Apps still running the old engine need the synchronous Windows message.
        SendMessageTimeoutW(
            hwnd,
            WM_SETTINGCHANGE,
            0,
            0,
            SMTO_ABORTIFHUNG,
            80,
            null_mut(),
        );
    }
    1
}
fn helper(args: &[&str]) -> Result<String, ()> {
    let root = setup::root().map_err(|_| ())?;
    let out = Command::new(root.join("RustypeMaintenance.exe"))
        .args(args)
        .current_dir(&root)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| ())?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(())
    }
}
fn lang() -> i32 {
    let id = unsafe { GetUserDefaultUILanguage() };
    match id & 1023 {
        4 => {
            if matches!(id >> 10, 1 | 3 | 5) {
                3
            } else {
                2
            }
        }
        _ => {
            let mut locale = [0; 85];
            let n = unsafe { GetUserDefaultLocaleName(locale.as_mut_ptr(), 85) };
            let lc = String::from_utf16_lossy(&locale[..(n.max(1) as usize - 1)]);
            pages::languages::installed()
                .iter()
                .find(|p| lc.split('-').next() == Some(p.id))
                .map_or(1, |p| p.mode())
        }
    }
}
fn key_name(v: i32) -> String {
    unsafe {
        let mut buf = [0u16; 100];
        let n = GetKeyNameTextW(
            (MapVirtualKeyW(v as u32, MAPVK_VK_TO_VSC) << 16) as i32,
            buf.as_mut_ptr(),
            100,
        );
        if n > 0 {
            String::from_utf16_lossy(&buf[..n as usize])
        } else {
            format!("Key {v}")
        }
    }
}
fn bgr(c: u32) -> u32 {
    (c & 255) << 16 | (c & 0xff00) | (c >> 16 & 255)
}
fn mix(a: u32, b: u32, f: u32) -> u32 {
    let mut result = 0;
    for n in [0, 8, 16] {
        result |= ((((a >> n) & 255) * (100 - f) + ((b >> n) & 255) * f) / 100) << n
    }
    result
}
fn dark(c: u32) -> bool {
    ((c >> 16) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114) < 145000
}
fn open(url: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            w!("open"),
            wide(url).as_ptr(),
            null(),
            null(),
            SW_SHOW,
        );
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Event {
    AddPack,
    RemovePack(&'static str),
    LanguageMenu,
    Page(i32),
    Set(&'static str, i32),
    Color,
    Pick,
    Reset,
    Launch,
    Exit,
    Back,
    Next,
    Welcome,
    Web(&'static str),
    Keyboard(usize),
    KeyboardPage(usize),
    CancelRemoval,
    ConfirmRemoval(usize),
    Backup(i32),
    SaveSource,
    Check,
}
#[derive(Clone, Copy)]
struct Button {
    rect: RECT,
    event: Event,
}
#[derive(Clone, Copy)]
struct Palette {
    paper: Color,
    side: Color,
    card: Color,
    edge: Color,
    ink: Color,
    muted: Color,
    accent: Color,
    solid: Color,
}
impl Palette {
    fn new(night: bool, accent: i32) -> Self {
        let (paper, side, card, edge, ink, muted) = if night {
            (0x1c1e22, 0x202226, 0x26292e, 0x35383d, 0xf8f9fa, 0xb4bdc8)
        } else {
            (0xf5f6f8, 0xeef1f5, 0xffffff, 0xdbe3f0, 0x182233, 0x536079)
        };
        let mut dwm = 0;
        let mut opaque = 0;
        let solid = if accent >= 0 {
            accent as u32 & 0xffffff
        } else if unsafe { DwmGetColorizationColor(&mut dwm, &mut opaque) } == 0 {
            dwm & 0xffffff
        } else {
            0x1476d4
        };
        let accent = if night {
            mix(solid, 0xffffff, if dark(solid) { 46 } else { 22 })
        } else if !dark(solid) {
            mix(solid, 0, 38)
        } else {
            solid
        };
        Self {
            paper,
            side,
            card,
            edge,
            ink,
            muted,
            accent,
            solid,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Task {
    Install,
    Check,
    Update,
    Settings,
    Pack,
}
struct App {
    hwnd: HWND,
    dpi: i32,
    width: i32,
    height: i32,
    setup: bool,
    quick: bool,
    page: i32,
    scroll: i32,
    end: i32,
    focus: Option<usize>,
    hover: Option<usize>,
    pressed: Option<Event>,
    pick: bool,
    buttons: Vec<Button>,
    prefs: BTreeMap<&'static str, i32>,
    strings: BTreeMap<String, String>,
    system: i32,
    colors: Palette,
    edit: HWND,
    edit_kind: i32,
    brush: HBRUSH,
    fonts: BTreeMap<(i32, bool, u8), HFONT>,
    icon: HICON,
    work: Option<(Task, Receiver<Result<String, ()>>)>,
    available: String,
    status: String,
    testing: bool,
    fresh: bool,
    active: bool,
    keyboards: Vec<keyboards::Choice>,
    keyboard_page: usize,
    confirming: Option<usize>,
    keyboard_error: bool,
}
impl App {
    fn new(setup: bool, testing: bool) -> Self {
        let mut app = Self {
            hwnd: null_mut(),
            dpi: 96,
            width: 780,
            height: 656,
            setup,
            quick: false,
            page: 0,
            scroll: 0,
            end: 0,
            focus: None,
            hover: None,
            pressed: None,
            pick: false,
            buttons: vec![],
            prefs: BTreeMap::new(),
            strings: BTreeMap::new(),
            system: lang(),
            colors: Palette::new(false, -1),
            edit: null_mut(),
            edit_kind: 0,
            brush: null_mut(),
            fonts: BTreeMap::new(),
            icon: null_mut(),
            work: None,
            available: String::new(),
            status: String::new(),
            testing,
            fresh: !setup::root().is_ok_and(|r| r.join("channel-v1/current.txt").is_file()),
            active: false,
            keyboards: vec![],
            keyboard_page: 0,
            confirming: None,
            keyboard_error: false,
        };
        app.reload();
        app
    }
    fn reload(&mut self) {
        for &(k, v) in DEFAULTS {
            self.prefs.insert(k, get(k, v));
        }
        for (k, _) in pages::packs() {
            self.prefs.insert(k, get(&format!("Pack.{k}"), 0));
        }
        let requested = get("Language", 0);
        self.prefs.insert(
            "Language",
            if requested < 4
                || pages::languages::installed()
                    .iter()
                    .any(|p| p.mode() == requested)
            {
                requested
            } else {
                0
            },
        );
        self.prefs
            .insert("AutomaticUpdates", get("AutomaticUpdates", get("Daily", 1)));
        let mut sticky = [8u32, 0];
        let ok = unsafe { SystemParametersInfoW(58, 8, sticky.as_mut_ptr().cast(), 0) };
        self.prefs.insert(
            "StickyShortcut",
            if ok == 0 {
                -1
            } else {
                (sticky[1] & 4 == 0) as i32
            },
        );
        self.palette()
    }
    fn value(&self, key: &str) -> i32 {
        if key == "Translations" {
            return if self.value("HoverMs") == 0 {
                0
            } else {
                1 + self.value("TranslateOnPause")
            };
        }
        self.prefs.get(key).copied().unwrap_or(0)
    }
    fn t<'a>(&'a self, key: &'a str) -> &'a str {
        self.strings.get(key).map_or(key, String::as_str)
    }
    fn palette(&mut self) {
        let id = match self.value("Language") {
            1..=679 => self.value("Language"),
            _ => self.system,
        };
        self.strings.clear();
        if id >= 4 && !self.setup {
            if let Some(data) = pages::languages::installed()
                .iter()
                .find(|p| p.mode() == id)
                .and_then(|p| p.data())
            {
                for row in data.lines().filter_map(|s| s.strip_prefix("U\t")) {
                    if let Some((k, v)) = row.split_once('\t') {
                        self.strings.insert(k.into(), v.into());
                    }
                }
            }
        } else if (2..=3).contains(&id) {
            for line in include_str!("../locales/ui.tsv").lines() {
                let mut c = line.split('\t');
                if let (Some(key), Some(text)) = (c.next(), c.nth((id - 2) as usize)) {
                    self.strings.insert(key.into(), text.into());
                }
            }
        }
        let night = match self.value("Theme") {
            1 => false,
            2 => true,
            _ => {
                read(
                    HKEY_CURRENT_USER,
                    r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                    "AppsUseLightTheme",
                    1,
                ) == 0
            }
        };
        self.colors = Palette::new(night, self.value("Accent"));
        unsafe {
            if !self.brush.is_null() {
                DeleteObject(self.brush);
            }
            self.brush = CreateSolidBrush(bgr(self.colors.card));
            if !self.hwnd.is_null() {
                DwmSetWindowAttribute(self.hwnd, 20, (&(night as i32) as *const i32).cast(), 4);
                SetWindowTextW(
                    self.hwnd,
                    wide(self.t(if self.setup {
                        "Rustype Setup"
                    } else if self.quick {
                        "Rustype · Quick setup"
                    } else {
                        TITLE
                    }))
                    .as_ptr(),
                );
                if !self.edit.is_null() {
                    InvalidateRect(self.edit, null(), 1);
                }
            }
        }
    }
    fn save(&mut self, key: &'static str, value: i32) {
        if self.testing {
            return;
        }
        if key == "Translations" {
            self.save(
                "HoverMs",
                if value == 0 {
                    0
                } else if self.value("HoverMs") == 0 {
                    700
                } else {
                    self.value("HoverMs")
                },
            );
            if value != 0 {
                self.save("TranslateOnPause", (value == 2) as i32)
            }
            return;
        }
        let name = if key.len() == 2 {
            format!("Pack.{key}")
        } else {
            key.to_string()
        };
        if !put(&name, value) {
            self.message("Settings couldn’t be saved");
            return;
        }
        self.prefs.insert(key, value);
        self.notify_engines();
    }
    fn notify_engines(&self) {
        if !self.testing {
            unsafe {
                EnumWindows(Some(notify), 0);
            }
        }
    }
    fn message(&self, text: &str) {
        unsafe {
            MessageBoxW(
                self.hwnd,
                wide(self.t(text)).as_ptr(),
                w!("Rustype"),
                MB_OK | MB_ICONINFORMATION,
            );
        }
    }
    fn scaled(&self, v: i32) -> i32 {
        (v * self.dpi + 48) / 96
    }
    fn rect(&self, x: i32, y: i32, width: i32, height: i32) -> RECT {
        RECT {
            left: self.scaled(x),
            top: self.scaled(y),
            right: self.scaled(x + width),
            bottom: self.scaled(y + height),
        }
    }
    fn invalidate(&self) {
        unsafe {
            InvalidateRect(self.hwnd, null(), 0);
        }
    }
    fn font(&mut self, size: i32, bold: bool) -> HFONT {
        self.typeface(size, bold, 0)
    }
    fn typeface(&mut self, size: i32, bold: bool, face: u8) -> HFONT {
        let height = -self.scaled(size);
        *self
            .fonts
            .entry((size, bold, face))
            .or_insert_with(|| unsafe {
                CreateFontW(
                    height,
                    0,
                    0,
                    0,
                    if bold && face == 0 { 600 } else { 400 },
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as _,
                    0,
                    0,
                    CLEARTYPE_QUALITY as _,
                    0,
                    match face {
                        1 => w!("Segoe MDL2 Assets"),
                        2 => w!("Microsoft YaHei UI"),
                        _ if bold => w!("Segoe UI Semibold"),
                        _ => w!("Segoe UI"),
                    },
                )
            })
    }
    fn clear_fonts(&mut self) {
        for (_, f) in std::mem::take(&mut self.fonts) {
            unsafe {
                DeleteObject(f);
            }
        }
    }
}
mod draw;
mod events;
mod keyboards;
#[cfg(test)]
mod tests;
pub use events::run;
