//! Shared by the Settings sender and each TSF candidate window. Windows
//! rejects PostMessage(WM_SETTINGCHANGE) even with a null string (1159).
pub const CLASS: &str = "Rustype.Candidates.v2.";
pub const CHANGED: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 0x521;
