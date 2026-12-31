use super::*;

unsafe extern "system" fn observe(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if matches!(msg, WM_SETTINGCHANGE | refresh::CHANGED) {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, msg as _);
        return 0;
    }
    DefWindowProcW(hwnd, msg, w, l)
}

#[test]
fn settings_reach_running_windows_across_an_update() {
    // Real windows keep the OS message restrictions in this regression test.
    // Never broadcast to installed keyboards or write the user's registry.
    unsafe {
        let instance = GetModuleHandleW(null());
        for (prefix, expected) in [
            ("Rustype.Candidates.", WM_SETTINGCHANGE),
            (refresh::CLASS, refresh::CHANGED),
            ("Unrelated.", 0),
        ] {
            let class = wide(&format!("{prefix}Test"));
            let wc = WNDCLASSW {
                lpfnWndProc: Some(observe),
                hInstance: instance,
                lpszClassName: class.as_ptr(),
                ..zeroed()
            };
            assert_ne!(RegisterClassW(&wc), 0);
            let hwnd = CreateWindowExW(
                0,
                class.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                1,
                1,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            assert!(!hwnd.is_null());
            notify(hwnd, 0);
            let mut msg = MSG::default();
            if PeekMessageW(
                &mut msg,
                hwnd,
                refresh::CHANGED,
                refresh::CHANGED,
                PM_REMOVE,
            ) != 0
            {
                DispatchMessageW(&msg);
            }
            assert_eq!(GetWindowLongPtrW(hwnd, GWLP_USERDATA), expected as isize);
            DestroyWindow(hwnd);
            UnregisterClassW(class.as_ptr(), instance);
        }
    }
}
