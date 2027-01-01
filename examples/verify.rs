//! Integration check for an *installed* DLL. Exercises Windows TSF only in
//! this process and drives a private RichEdit. No system-wide key injection.
#![allow(unsafe_op_in_unsafe_fn)]
use std::ptr::{null, null_mut};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        System::Com::*,
        UI::{Input::KeyboardAndMouse::HKL, TextServices::*},
    },
    core::{GUID, Result},
};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::LibraryLoader::*,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};
const CLSID: GUID = GUID::from_u128(0x128f0dd7_bec5_4ac0_8916_7e66d4ada36c);
const PROFILE: GUID = GUID::from_u128(0xf40b4a10_7f29_4844_b6d3_865692494d9e);

#[path = "support/keys.rs"]
mod key_tests;
#[path = "support/reload.rs"]
mod reload;

unsafe fn pump() {
    for _ in 0..4 {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
}

unsafe fn read(wnd: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(wnd, buf.as_mut_ptr(), 512);
    String::from_utf16_lossy(&buf[..n as usize])
}

// A hidden host has no foreground keystroke manager. In this mode use
// the installed service's own sink with the same real RichEdit context.
enum Keys {
    Host(ITfKeystrokeMgr),
    Local(ITfKeyEventSink, ITfContext),
}
#[allow(non_snake_case)]
impl Keys {
    unsafe fn TestKeyDown(&self, k: WPARAM, l: LPARAM) -> Result<windows::core::BOOL> {
        match self {
            Self::Host(mgr) => mgr.TestKeyDown(k, l),
            Self::Local(s, c) => s.OnTestKeyDown(c, k, l),
        }
    }
    unsafe fn KeyDown(&self, k: WPARAM, l: LPARAM) -> Result<windows::core::BOOL> {
        match self {
            Self::Host(mgr) => mgr.KeyDown(k, l),
            Self::Local(s, c) => s.OnKeyDown(c, k, l),
        }
    }
    unsafe fn TestKeyUp(&self, k: WPARAM, l: LPARAM) -> Result<windows::core::BOOL> {
        match self {
            Self::Host(mgr) => mgr.TestKeyUp(k, l),
            Self::Local(s, c) => s.OnTestKeyUp(c, k, l),
        }
    }
    unsafe fn KeyUp(&self, k: WPARAM, l: LPARAM) -> Result<windows::core::BOOL> {
        match self {
            Self::Host(mgr) => mgr.KeyUp(k, l),
            Self::Local(s, c) => s.OnKeyUp(c, k, l),
        }
    }
}
unsafe fn dispatch(keys: &Keys, k: u8) -> Result<std::time::Duration> {
    // A hidden RichEdit still inherits the desktop's Caps Lock and modifiers.
    // Model an unmodified test key on this thread only, then restore its state.
    struct ThreadKeys([u8; 256]);
    impl Drop for ThreadKeys {
        fn drop(&mut self) {
            unsafe {
                SetKeyboardState(self.0.as_ptr());
            }
        }
    }
    let _restore = if matches!(keys, Keys::Local(..)) {
        let mut original = [0; 256];
        assert_ne!(GetKeyboardState(original.as_mut_ptr()), 0);
        let mut neutral = original;
        for vk in [
            VK_CAPITAL,
            VK_SHIFT,
            VK_LSHIFT,
            VK_RSHIFT,
            VK_CONTROL,
            VK_LCONTROL,
            VK_RCONTROL,
            VK_MENU,
            VK_LMENU,
            VK_RMENU,
            VK_LWIN,
            VK_RWIN,
        ] {
            neutral[vk as usize] = 0;
        }
        assert_ne!(SetKeyboardState(neutral.as_ptr()), 0);
        Some(ThreadKeys(original))
    } else {
        None
    };
    let vk = WPARAM(k as usize);
    let flags = LPARAM(1 | ((MapVirtualKeyW(k.into(), MAPVK_VK_TO_VSC) as isize) << 16));
    let start = std::time::Instant::now();
    assert!(keys.TestKeyDown(vk, flags)?.as_bool(), "rejected key {k}");
    assert!(keys.KeyDown(vk, flags)?.as_bool(), "not handled {k}");
    let up = LPARAM(flags.0 | (0xc0000000u32 as isize));
    if keys.TestKeyUp(vk, up)?.as_bool() {
        let _ = keys.KeyUp(vk, up)?;
    }
    Ok(start.elapsed())
}
unsafe fn press(keys: &Keys, k: u8) -> Result<std::time::Duration> {
    let time = dispatch(keys, k)?;
    pump();
    Ok(time)
}
unsafe fn popup_window() -> HWND {
    unsafe extern "system" fn check(w: HWND, found: isize) -> i32 {
        if IsWindowVisible(w) != 0 && key_tests::owned(w) {
            *(found as *mut HWND) = w;
            return 0;
        }
        1
    }
    let mut result: HWND = null_mut();
    EnumThreadWindows(
        windows_sys::Win32::System::Threading::GetCurrentThreadId(),
        Some(check),
        (&mut result as *mut HWND) as isize,
    );
    result
}
unsafe fn popup_visible() -> bool {
    !popup_window().is_null()
}
// Ask only this test editor's Rustype window to draw into an offscreen bitmap.
unsafe fn popup_image(name: &str) -> Vec<u8> {
    use windows_sys::Win32::{Foundation::RECT, Graphics::Gdi::*};
    let window = popup_window();
    assert!(!window.is_null());
    let mut rect = RECT::default();
    assert_ne!(GetClientRect(window, &mut rect), 0);
    let (w, h) = (rect.right, rect.bottom);
    assert!(w > 0 && h > 0);
    let dc = CreateCompatibleDC(null_mut());
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = null_mut();
    let bmp = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
    assert!(!bmp.is_null());
    let old = SelectObject(dc, bmp);
    SendMessageW(window, WM_PRINTCLIENT, dc as usize, 0);
    GdiFlush();
    let bytes = std::slice::from_raw_parts(pixels.cast::<u8>(), (w * h * 4) as usize);
    let rgb: Vec<u8> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[2], p[1], p[0]])
        .collect();
    SelectObject(dc, old);
    DeleteObject(bmp);
    DeleteDC(dc);
    std::fs::create_dir_all("artifacts").unwrap();
    let file = std::fs::File::create(format!("artifacts/{name}-{}.png", usize::BITS)).unwrap();
    let mut encoder = png::Encoder::new(file, w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgb)
        .unwrap();
    rgb
}
unsafe fn click_meaning(next: bool, standalone: bool) {
    let wnd = popup_window();
    assert!(!wnd.is_null());
    let mut rect = windows_sys::Win32::Foundation::RECT::default();
    assert_ne!(GetClientRect(wnd, &mut rect), 0);
    let u = (rect.bottom as f64 / if standalone { 7.0 } else { 15.0 }).round() as i32;
    let x = rect.right - if next { 3 * u } else { 14 * u };
    let point = ((3 * u) << 16 | x) as isize;
    SendMessageW(wnd, WM_MOUSEMOVE, 0, point);
    SendMessageW(wnd, WM_LBUTTONDOWN, 1, point);
    SendMessageW(wnd, WM_LBUTTONUP, 0, point);
    pump();
}
unsafe fn memory_sample(stage: &str) {
    use windows_sys::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
    let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
    m.cb = std::mem::size_of_val(&m) as u32;
    assert_ne!(
        K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut m as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            m.cb
        ),
        0
    );
    println!(
        "memory {stage}: private={} KiB, resident={} KiB",
        m.PrivateUsage / 1024,
        m.WorkingSetSize / 1024
    );
}
unsafe fn check(staged: Option<&reload::Fixture>) -> Result<()> {
    use windows::core::Interface;
    let manual = std::env::args().any(|arg| arg == "--manual");
    let background = staged.is_some() || std::env::args().any(|arg| arg == "--background");
    let tm: ITfThreadMgr = CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)?;
    let mut app_id = 0;
    if background {
        tm.cast::<ITfThreadMgrEx>()?.ActivateEx(
            &mut app_id,
            TF_TMAE_NOACTIVATETIP | TF_TMAE_NOACTIVATEKEYBOARDLAYOUT,
        )?;
    } else {
        tm.Activate()?;
    }
    let pm: ITfInputProcessorProfileMgr =
        CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
    let mut profile = TF_INPUTPROCESSORPROFILE::default();
    if staged.is_some() && std::env::args().any(|arg| arg == "--unregistered") {
        println!(
            "Testing the staged loader in this editor without requiring an installed keyboard"
        );
    } else {
        pm.GetProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            0x804,
            &CLSID,
            &PROFILE,
            HKL::default(),
            &mut profile,
        )?;
        println!(
            "{}-bit profile flags = {} category = {:?}",
            usize::BITS,
            profile.dwFlags,
            profile.catid
        );
        assert_eq!(profile.catid, GUID_TFCAT_TIP_KEYBOARD);
        assert_ne!(profile.dwFlags & TF_IPP_FLAG_ENABLED, 0);
    }
    let service: ITfTextInputProcessor = if let Some(fixture) = staged {
        fixture.create()?
    } else {
        CoCreateInstance(&CLSID, None, CLSCTX_INPROC_SERVER)?
    };
    println!("COM activation passed");
    let module = LoadLibraryExW(w!("msftedit.dll"), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
    assert!(!module.is_null());
    let parent = CreateWindowExW(
        if background { WS_EX_NOACTIVATE } else { 0 },
        w!("STATIC"),
        if manual {
            w!("Rustype temporary test - text is not saved")
        } else {
            w!("Rustype integration test")
        },
        WS_OVERLAPPEDWINDOW,
        80,
        80,
        500,
        150,
        null_mut(),
        null_mut(),
        null_mut(),
        null(),
    );
    let edit = CreateWindowExW(
        0,
        if manual {
            w!("EDIT")
        } else {
            w!("RICHEDIT50W")
        },
        w!(""),
        WS_VISIBLE | WS_CHILD | ES_MULTILINE as u32,
        0,
        0,
        480,
        80,
        parent,
        null_mut(),
        null_mut(),
        null(),
    );
    assert!(!edit.is_null());
    if !manual {
        SendMessageW(edit, WM_USER + 204, 0x10000, 0x10000);
    }
    if !background {
        ShowWindow(parent, SW_SHOW);
        for _ in 0..3500 {
            pump();
            if GetForegroundWindow() == parent {
                break;
            }
        }
        assert_eq!(
            GetForegroundWindow(),
            parent,
            "The test window needs keyboard focus"
        );
    }
    SetFocus(edit);
    pump();
    let mut old = TF_INPUTPROCESSORPROFILE::default();
    if background {
        println!("Private client id {app_id}");
        key_tests::exclude_existing();
        // With Rustype selected, RichEdit can attach the installed language
        // button before the staged service starts. Only detach that duplicate
        // on this private test thread, so GetItem observes the fixture.
        let bar = tm.cast::<ITfLangBarItemMgr>()?;
        if let Ok(item) = bar.GetItem(&GUID_LBI_INPUTMODE) {
            let mut info = TF_LANGBARITEMINFO::default();
            item.GetInfo(&mut info)?;
            if info.clsidService == CLSID {
                bar.RemoveItem(&item)?;
            }
        }
        memory_sample("before");
        // The test client owns its own sink dispatch. With NOACTIVATETIP,
        // TSF will reject registration as its foreground keystroke handler.
        if let Err(err) = service.Activate(&tm, app_id) {
            if err.code() != windows::Win32::Foundation::E_INVALIDARG {
                return Err(err);
            }
            println!("No foreground registration. Testing direct COM events.");
        }
        memory_sample("activated");
    } else {
        pm.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut old)?;
        println!("Starting profile {:x} {:?}", old.langid, old.clsid);
        let mut layouts = [null_mut(); 24];
        let n = GetKeyboardLayoutList(24, layouts.as_mut_ptr());
        let ls = &layouts[..n as usize];
        println!("Layouts {:?}, current {:?}", ls, GetKeyboardLayout(0));
        if let Some(hkl) = ls.iter().find(|h| **h as usize & 0xffff == 0x804) {
            ActivateKeyboardLayout(*hkl, 0);
            pump();
        }
        pm.ActivateProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            0x804,
            &CLSID,
            &PROFILE,
            HKL::default(),
            TF_IPPMF_FORPROCESS,
        )?;
        pump();
        for _ in 0..15 {
            pump()
        }
    }
    println!(
        "Is foreground {} has focus {:?}",
        GetForegroundWindow() == parent,
        tm.IsThreadFocus()
    );
    if !background {
        pm.GetActiveProfile(&GUID_TFCAT_TIP_KEYBOARD, &mut profile)?;
    }
    println!(
        "Active lang = {:x} clsid = {:?}, flags = {} layout = {:?} thread flags = {:x}",
        profile.langid,
        profile.clsid,
        profile.dwFlags,
        GetKeyboardLayout(0),
        tm.cast::<ITfThreadMgrEx>()?.GetActiveFlags()?
    );
    SetFocus(edit);
    pump();
    let keys = tm.cast::<ITfKeystrokeMgr>()?;
    println!(
        "Focused doc {:?}, foreground TIP {:?}",
        tm.GetFocus(),
        keys.GetForeground()
    );
    let ctx = tm.GetFocus()?.GetTop()?;
    println!(
        "Top context {:?}, target {:?}, host {:?}",
        ctx,
        ctx.GetActiveView()?.GetWnd(),
        edit
    );
    let keys = if background {
        Keys::Local(service.cast()?, ctx.clone())
    } else {
        assert_eq!(keys.GetForeground()?, CLSID);
        Keys::Host(keys)
    };
    if manual {
        // Normal Win32 message loop, no explicit key dispatch to TSF.
        // Close the window to finish, or let it time out.
        for _ in 0..7000 {
            if IsWindow(parent) == 0 {
                break;
            }
            pump();
        }
    } else {
        assert_eq!(ctx.GetActiveView()?.GetWnd()?.0, edit);
        let mut timings = vec![];
        for (seq, expect) in [
            ("SHI ", "是"),
            ("NIH ", "是你好"),
            ("CHUANGJIE35", "是你好创界"),
            ("CHUANGJIE ", "是你好创界创界"),
            ("SHI2", "是你好创界创界时"),
            ("SHI ", "是你好创界创界时时"),
            ("ZH\x1b", "是你好创界创界时时"),
            ("SHI\x22\x22\x224", "是你好创界创界时时室"),
            ("SHI ", "是你好创界创界时时室时"),
            ("ZHONGGUO ", "是你好创界创界时时室时中国"),
            ("NIHAO ", "是你好创界创界时时室时中国你好"),
            ("NIHA1", "是你好创界创界时时室时中国你好你好"),
            ("CHUANGJ ", "是你好创界创界时时室时中国你好你好创界"),
        ] {
            for k in seq.bytes() {
                timings.push(press(&keys, k)?);
            }
            let got = read(edit);
            println!("{seq:?} => {got:?}");
            assert_eq!(got, expect);
            assert!(!popup_visible(), "popup still visible after {seq}");
        }
        println!("First key on a new profile {:?}", timings.remove(0));
        timings.sort_unstable();
        println!(
            "TSF key handlers, {} keys, median {:?}, p95 {:?}, max {:?}",
            timings.len(),
            timings[timings.len() / 2],
            timings[timings.len() * 95 / 100],
            timings.last().unwrap()
        );
        // Exercise the TSF path for every letter and Space. Hosts may
        // query a key several times before issuing one actual KeyDown.
        let base = read(edit);
        let initial = key_tests::button(false);
        initial.delay(300);
        let old_client = std::env::args().any(|a| a == "--legacy-122");
        for (seq, expect, visible) in [
            ("HELL", "hell", old_client),
            ("O", "hello", old_client),
            (" ", "hello ", false),
            ("WORL", "hello ", old_client),
            ("D ", "hello world ", false),
            ("NIHAO ", "hello world 你好", false),
            ("NUMBE\t", "hello world 你好number", false),
            ("WORL\t", "hello world 你好numberworld", false),
            ("HEL5", "hello world 你好numberworldhello", false),
            ("WOR5", "hello world 你好numberworldhelloworld", false),
        ] {
            for k in seq.bytes() {
                if k == b' ' {
                    for _ in 0..2 {
                        assert!(keys.TestKeyDown(WPARAM(k as usize), LPARAM(1))?.as_bool());
                    }
                }
                press(&keys, k)?;
            }
            assert_eq!(read(edit).to_ascii_lowercase(), format!("{base}{expect}"));
            assert_eq!(popup_visible(), visible, "{seq}");
            println!("{seq:?} => {expect:?}, visible={visible}");
        }
        drop(initial);
        let before = read(edit).to_ascii_lowercase();
        let mut expected = before;
        let start = std::time::Instant::now();
        for _ in 0..8 {
            for &k in b"HELLO WORLD NIHAO " {
                dispatch(&keys, k)?;
            }
            expected.push_str("hello world 你好");
        }
        let time = start.elapsed();
        pump();
        assert_eq!(read(edit).to_ascii_lowercase(), expected);
        assert!(!popup_visible());
        println!("144 consecutive mixed keys passed in {time:?}, without pauses between keys");
        if std::env::args().any(|arg| arg == "--switch") {
            let bar = tm.cast::<ITfLangBarItemMgr>()?;
            {
                let _single = key_tests::button(false);
                assert!(bar.GetItem(&GUID_LBI_INPUTMODE).is_err());
            }
            let enabled = key_tests::button(true);
            if std::env::args().any(|arg| arg == "--translations") {
                for k in b"NIHAO" {
                    press(&keys, *k)?;
                }
                let typed = popup_image("nihao-input");
                let until = std::time::Instant::now() + std::time::Duration::from_millis(820);
                while std::time::Instant::now() < until {
                    pump();
                }
                let translated = popup_image("nihao-translation");
                assert_eq!(typed.len(), translated.len());
                let mid = typed.len() / 2;
                assert!(typed[..mid] != translated[..mid], "reading did not change");
                assert!(typed[mid..] == translated[mid..], "candidate row moved");
                press(&keys, b' ')?;
                assert!(!popup_visible());
                println!("Chinese definition changed only the reading row after pausing");
                if std::env::args().any(|arg| arg == "--meanings") {
                    let before = read(edit);
                    for k in b"HAO" {
                        press(&keys, *k)?;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(780));
                    pump();
                    let first = popup_image("hao-first");
                    click_meaning(true, false);
                    let second = popup_image("hao-next");
                    assert!(
                        first != second && first[first.len() / 2..] == second[second.len() / 2..]
                    );
                    click_meaning(false, false);
                    assert!(first == popup_image("hao-prev"));
                    assert_eq!(read(edit), before);
                    press(&keys, b' ')?;
                    assert_eq!(read(edit), format!("{before}好"));
                    println!("Chinese meaning clicks preserved the candidate and selection");
                }
            }
            enabled.delay(300);
            let item = bar
                .GetItem(&GUID_LBI_INPUTMODE)?
                .cast::<ITfLangBarItemButton>()?;
            let mode = || -> Result<String> { Ok(item.GetText()?.to_string()) };
            assert_eq!(mode()?, "中");
            for expected in ["英", "中"] {
                item.OnClick(
                    TF_LBI_CLK_LEFT,
                    windows::Win32::Foundation::POINT::default(),
                    std::ptr::null(),
                )?;
                pump();
                assert_eq!(mode()?, expected);
            }
            println!(
                "Single picker, optional mode button and left-click language switching passed"
            );
            let shift = WPARAM(VK_SHIFT as usize);
            let down = LPARAM(1);
            let up = LPARAM(0xc0000001u32 as isize);
            let tap = || -> Result<()> {
                assert!(!keys.TestKeyDown(shift, down)?.as_bool());
                for _ in 0..2 {
                    assert!(keys.TestKeyUp(shift, up)?.as_bool());
                }
                assert!(keys.KeyUp(shift, up)?.as_bool());
                pump();
                Ok(())
            };
            let before = read(edit).to_ascii_lowercase();
            for k in b"NIH" {
                press(&keys, *k)?;
            }
            tap()?;
            assert_eq!(read(edit).to_ascii_lowercase(), format!("{before}nih"));
            assert!(popup_visible(), "notice did not appear");
            assert_eq!(mode()?, "英");
            std::thread::sleep(std::time::Duration::from_millis(880));
            pump();
            assert!(!popup_visible(), "notice did not dismiss");
            for k in b"NIHAO HELO\t TEH\t HELLO\xbcWORLD\t " {
                // Space after a completed correction has no pending word,
                // so let the editor process it just as the real host would.
                if *k == b' ' && !keys.TestKeyDown(WPARAM(32), down)?.as_bool() {
                    SendMessageW(edit, WM_CHAR, 32, 1);
                    pump();
                } else {
                    press(&keys, *k)?;
                }
            }
            assert_eq!(
                read(edit).to_ascii_lowercase(),
                format!("{before}nihnihao hello the hello, world ")
            );
            assert_eq!(mode()?, "英");
            let number_test = || -> Result<()> {
                let before = read(edit).to_ascii_lowercase();
                for k in b"NUMBE\tNUMBAR\tNUMBAR " {
                    press(&keys, *k)?;
                }
                assert_eq!(
                    read(edit).to_ascii_lowercase(),
                    format!("{before}numbernumbernumbar ")
                );
                Ok(())
            };
            number_test()?;
            let pause = || {
                let end = std::time::Instant::now() + std::time::Duration::from_millis(390);
                while std::time::Instant::now() < end {
                    pump();
                }
            };
            for k in b"ICON" {
                press(&keys, *k)?;
            }
            pause();
            assert!(!popup_visible(), "complete English word");
            if std::env::args().any(|arg| arg == "--translations") {
                let literal = read(edit);
                pause();
                assert!(popup_visible(), "missing English meaning after 700 ms");
                let first = popup_image("icon-translation");
                if std::env::args().any(|arg| arg == "--meanings") {
                    click_meaning(true, true);
                    let second = popup_image("icon-next");
                    assert!(first != second && first.len() == second.len());
                    click_meaning(false, true);
                    assert!(first == popup_image("icon-prev"));
                    println!("English meaning clicks changed the text of the definition only");
                }
                assert_eq!(read(edit), literal);
                println!("Complete English translation appeared without changing the text");
            }
            press(&keys, b' ')?;
            assert!(!popup_visible(), "Space did not dismiss the translation");
            for k in b"NUMBE" {
                press(&keys, *k)?;
            }
            assert!(!popup_visible(), "English shown too early");
            pause();
            assert!(popup_visible(), "missing English completion");
            press(&keys, b'R')?;
            pause();
            assert!(!popup_visible(), "stale completion");
            press(&keys, b' ')?;
            for k in b"NUMBAR " {
                press(&keys, *k)?;
            }
            pause();
            assert!(!popup_visible(), "late English popup after Space");
            println!("English quiet time, complete words and delayed-panel cancellation passed");
            if std::env::args().any(|arg| arg == "--delay") {
                enabled.delay(0);
                for k in b"NUMBE" {
                    press(&keys, *k)?;
                }
                assert!(popup_visible(), "zero delay should show immediately");
                press(&keys, b' ')?;
                enabled.delay(650);
                for k in b"NUMBAR" {
                    press(&keys, *k)?;
                }
                pause();
                assert!(!popup_visible(), "custom delay ignored");
                pause();
                assert!(popup_visible(), "missing delayed correction");
                press(&keys, b' ')?;
                enabled.delay(1000);
                for k in b"NUMBE" {
                    press(&keys, *k)?;
                }
                assert!(!popup_visible());
                enabled.delay(0);
                pump();
                assert!(
                    popup_visible(),
                    "pending completion did not pick up new delay"
                );
                press(&keys, b' ')?;
                enabled.delay(300);
                println!("Immediate, delayed and live-retimed English suggestions passed");
            }
            if std::env::args().any(|arg| arg == "--corrections") {
                let before = read(edit).to_ascii_lowercase();
                for k in b"UNMBER\tNYMBER\t" {
                    press(&keys, *k)?;
                }
                assert_eq!(
                    read(edit).to_ascii_lowercase(),
                    format!("{before}numbernumber")
                );
            }
            tap()?;
            assert_eq!(mode()?, "中");
            number_test()?;
            println!(
                "numbe and numbar → number via Tab, original spelling via Space in manual and automatic English passed"
            );
            if std::env::args().any(|arg| arg == "--corrections") {
                let before = read(edit).to_ascii_lowercase();
                for k in b"HELLO\xbcNIHAO WENTI BUSHI SHENJINBING SJB NHM CJ " {
                    press(&keys, *k)?;
                    if *k == 0xbc || *k == b' ' {
                        assert_eq!(mode()?, "中");
                    }
                }
                assert_eq!(
                    read(edit).to_ascii_lowercase(),
                    format!("{before}hello,你好问题不是神经病神经病你好吗创界")
                );
                println!(
                    "One-word automatic English, Pinyin collisions, missing g, initials and personalized initials passed"
                );
            }
            let before = read(edit).to_ascii_lowercase();
            for k in b"NIHX" {
                press(&keys, *k)?;
            }
            assert_eq!(read(edit).to_ascii_lowercase(), before);
            assert_eq!(mode()?, "中");
            press(&keys, VK_BACK as u8)?;
            for k in b"AO HELLO" {
                press(&keys, *k)?;
            }
            assert_eq!(mode()?, "英");
            tap()?;
            assert_eq!(mode()?, "中");
            assert_eq!(
                read(edit).to_ascii_lowercase(),
                format!("{before}你好hello")
            );
            let before = read(edit).to_ascii_lowercase();
            assert!(!keys.TestKeyDown(shift, down)?.as_bool());
            press(&keys, b'N')?;
            assert!(!keys.TestKeyUp(shift, up)?.as_bool());
            for k in b"IHAO " {
                press(&keys, *k)?;
            }
            assert_eq!(read(edit).to_ascii_lowercase(), format!("{before}你好"));
            println!(
                "Language indicator, switch notice, spelling, punctuation, Pinyin repair and single-tap English exit passed"
            );
            println!(
                "Shift tap, repeated tests, literal preservation, Shift chord and manual English passed"
            );
            drop(item);
            drop(enabled);
            if background {
                key_tests::custom(&keys, edit)?;
            }
        }
        if std::env::args().any(|arg| arg == "--idle") {
            let _button = key_tests::button(true);
            let bar = tm.cast::<ITfLangBarItemMgr>()?;
            let item = bar
                .GetItem(&GUID_LBI_INPUTMODE)?
                .cast::<ITfLangBarItemButton>()?;
            let wait = |ms| {
                let until = std::time::Instant::now() + std::time::Duration::from_millis(ms);
                while std::time::Instant::now() < until {
                    pump();
                }
            };
            let base = read(edit).to_ascii_lowercase();
            for k in b"HELL" {
                press(&keys, *k)?;
            }
            wait(1650);
            press(&keys, b'O')?;
            wait(1650);
            assert!(popup_visible(), "did not extend timer");
            assert_eq!(item.GetText()?.to_string(), "英");
            wait(1550);
            assert!(!popup_visible());
            assert_eq!(item.GetText()?.to_string(), "中");
            assert_eq!(read(edit).to_ascii_lowercase(), format!("{base}hello"));
            for k in b"NIH" {
                press(&keys, *k)?;
            }
            wait(3250);
            assert!(popup_visible(), "timed out in Pinyin");
            press(&keys, b' ')?;
            assert_eq!(read(edit).to_ascii_lowercase(), format!("{base}hello你好"));
            for k in b"HELL" {
                press(&keys, *k)?;
            }
            assert!(
                !keys
                    .TestKeyDown(WPARAM(b'7' as usize), LPARAM(1))?
                    .as_bool()
            );
            assert!(!popup_visible());
            std::thread::sleep(std::time::Duration::from_millis(3250));
            for k in b"NIHAO " {
                press(&keys, *k)?;
            }
            assert_eq!(
                read(edit).to_ascii_lowercase(),
                format!("{base}hello你好hell你好")
            );
            println!("English idle timer, extension, stalled message loop and Pinyin pause passed");
        }
        if let Some(fixture) = staged {
            memory_sample("mixed");
            fixture.exercise(&keys, edit)?;
        } else if std::env::args().any(|a| a == "--await-update") {
            reload::installed(&keys, edit)?;
        }
        for (seq, expected) in [
            ("MEIGUO2", "🇺🇸"),
            ("MEIGUO2", "🇺🇸"),
            ("MEIGUO ", "美国"),
            ("ZHONGGUO2", "🇨🇳"),
            ("KAIXIN2", "😄"),
            ("PINGGUO2", "🍎"),
            ("USA2", "🇺🇸"),
            ("USA ", "usa "),
            ("USA1", "usa"),
            ("HELLO2", "👋"),
        ] {
            let base = read(edit);
            for key in seq.bytes() {
                press(&keys, key)?;
            }
            let result = read(edit);
            assert_eq!(
                result.strip_prefix(&base).unwrap().to_ascii_lowercase(),
                expected,
                "{seq}"
            );
            assert!(!popup_visible());
            println!("{seq:?} => {expected:?}");
        }
        // Esc dismisses an English suggestion, digits stay native.
        for &k in b"NUMBE\x1b" {
            press(&keys, k)?;
        }
        assert!(!popup_visible());
        assert!(
            !keys
                .TestKeyDown(WPARAM(b'1' as usize), LPARAM(1))?
                .as_bool()
        );
        press(&keys, b' ')?;
        assert!(read(edit).to_ascii_lowercase().ends_with("numbe "));
        // Local empty Windows control with the password style, no credentials.
        let private = CreateWindowExW(
            0,
            w!("EDIT"),
            w!(""),
            WS_CHILD | WS_VISIBLE | ES_PASSWORD as u32,
            0,
            85,
            300,
            30,
            parent,
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!private.is_null());
        press(&keys, b'N')?;
        assert!(popup_visible());
        SetFocus(private);
        if let Keys::Local(s, _) = &keys {
            s.OnSetFocus(false)?;
        }
        pump();
        assert_eq!(GetFocus(), private);
        assert!(!popup_visible());
        assert!(
            !keys
                .TestKeyDown(WPARAM(b'N' as usize), LPARAM(1))?
                .as_bool()
        );
        assert!(!popup_visible());
        SetFocus(edit);
        pump();
        DestroyWindow(private);
        println!("Password-style edit bypass passed");
        if let Some(fixture) = staged {
            fixture.uninstall(&keys)?;
        }
    }
    if background {
        service.Deactivate()?;
    } else if old.dwProfileType == TF_PROFILETYPE_KEYBOARDLAYOUT {
        ActivateKeyboardLayout(old.hkl.0, 0);
        pump();
    } else if old.dwProfileType != 0 {
        pm.ActivateProfile(
            old.dwProfileType,
            old.langid,
            &old.clsid,
            &old.guidProfile,
            old.hkl,
            0,
        )?;
        pump();
    }
    for _ in 0..if background { 0 } else { 150 } {
        pump();
    }
    DestroyWindow(parent);
    tm.Deactivate()?;
    Ok(())
}

fn main() -> Result<()> {
    let dir = std::env::temp_dir().join(format!(
        "rustype-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis()
    ));
    std::fs::create_dir(&dir).unwrap();
    unsafe {
        std::env::set_var("LOCALAPPDATA", &dir);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let staged = std::env::args()
            .any(|a| a == "--reload")
            .then(|| reload::Fixture::stage(&dir));
        let result = check(staged.as_ref());
        drop(staged);
        CoUninitialize();
        let _ = std::fs::remove_file(dir.join("Rustype/choices.sqlite3"));
        let _ = std::fs::remove_dir(dir.join("Rustype"));
        let _ = std::fs::remove_dir(dir);
        result
    }
}
