//! Exercise a different shortcut in this test editor only. Never change the
//! user's Rustype key, theme or output script.
use super::*;
use windows_sys::Win32::System::Registry::*;

// RichEdit may load the user's real service alongside our explicitly
// activated test instance. Do not apply test-only settings to both.
thread_local! {
    static EXISTING: std::cell::RefCell<Vec<HWND>> = const {std::cell::RefCell::new(Vec::new())};
}
unsafe fn candidate(w: HWND) -> bool {
    let mut name = [0u16; 96];
    let n = GetClassNameW(w, name.as_mut_ptr(), 96);
    String::from_utf16_lossy(&name[..n as usize]).starts_with("Rustype.Candidates.")
}
pub(super) unsafe fn exclude_existing() {
    unsafe extern "system" fn remember(w: HWND, _: isize) -> i32 {
        if candidate(w) {
            EXISTING.with_borrow_mut(|list| list.push(w));
        }
        1
    }
    EnumThreadWindows(
        windows_sys::Win32::System::Threading::GetCurrentThreadId(),
        Some(remember),
        0,
    );
    println!(
        "Pre-existing Rustype windows excluded from private settings: {}",
        EXISTING.with_borrow(Vec::len)
    );
}
pub(super) unsafe fn owned(w: HWND) -> bool {
    candidate(w) && !EXISTING.with_borrow(|list| list.contains(&w))
}
pub(super) struct TemporaryKey(Vec<u16>, HKEY);
impl TemporaryKey {
    pub(super) unsafe fn delay(&self, ms: u32) {
        assert_eq!(
            RegSetKeyValueW(
                self.1,
                w!("Software\\Rustype"),
                w!("SuggestionDelayMs"),
                REG_DWORD,
                (&ms as *const u32).cast(),
                4
            ),
            0
        );
        notify();
    }
}
impl Drop for TemporaryKey {
    fn drop(&mut self) {
        unsafe {
            RegOverridePredefKey(HKEY_CURRENT_USER, null_mut());
            RegCloseKey(self.1);
            RegDeleteTreeW(HKEY_CURRENT_USER, self.0.as_ptr());
            notify();
        }
    }
}
unsafe fn notify() {
    unsafe extern "system" fn update(w: HWND, _: isize) -> i32 {
        if owned(w) {
            SendMessageW(w, WM_SETTINGCHANGE, 0, 0);
        }
        1
    }
    EnumThreadWindows(
        windows_sys::Win32::System::Threading::GetCurrentThreadId(),
        Some(update),
        0,
    );
}
unsafe fn overrides(values: &[(*const u16, u32)]) -> TemporaryKey {
    let path: Vec<_> = format!(
        "Software\\Rustype-Test-{}-{}\0",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
    .encode_utf16()
    .collect();
    let mut node = null_mut();
    assert_eq!(
        RegCreateKeyW(HKEY_CURRENT_USER, path.as_ptr(), &mut node),
        0
    );
    let guard = TemporaryKey(path, node);
    for &(key, value) in values {
        assert_eq!(
            RegSetKeyValueW(
                node,
                w!("Software\\Rustype"),
                key,
                REG_DWORD,
                (&value as *const u32).cast(),
                4
            ),
            0
        );
    }
    assert_eq!(RegOverridePredefKey(HKEY_CURRENT_USER, node), 0);
    notify();
    guard
}
pub(super) unsafe fn button(visible: bool) -> TemporaryKey {
    overrides(&[(w!("ModeButton"), visible as u32)])
}
pub(super) unsafe fn custom(keys: &Keys, edit: HWND) -> Result<()> {
    let _guard = overrides(&[
        (w!("SwitchKey"), VK_F8 as u32),
        (w!("Traditional"), 1),
        (w!("IdleSeconds"), 1),
        (w!("SwitchPopup"), 0),
        (w!("HoverMs"), 0),
        (w!("Completions"), 0),
        (w!("Emoji"), 0),
    ]);
    let before = read(edit);
    assert!(
        !keys
            .TestKeyDown(WPARAM(VK_SHIFT as usize), LPARAM(1))?
            .as_bool()
    );
    assert!(
        !keys
            .TestKeyUp(WPARAM(VK_SHIFT as usize), LPARAM(1))?
            .as_bool()
    );
    press(keys, VK_F8 as u8)?;
    assert!(!popup_visible(), "disabled language notice appeared");
    let until = std::time::Instant::now() + std::time::Duration::from_millis(1300);
    while std::time::Instant::now() < until {
        pump();
    }
    assert!(
        !keys
            .TestKeyDown(WPARAM(b'N' as usize), LPARAM(1))?
            .as_bool()
    );
    press(keys, VK_F8 as u8)?;
    for k in b"ZHONGGUO " {
        press(keys, *k)?;
    }
    assert_eq!(read(edit), format!("{before}中國"));
    println!(
        "Custom F8, sustained manual English, settings refresh and Traditional insertion passed"
    );
    Ok(())
}
