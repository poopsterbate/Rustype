use super::*;
use Event::*;
use keyboards::Target;
use pages::languages;
use std::cell::RefCell;
const STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
const SHOW: u32 = WM_APP + 120;
thread_local! {static CURRENT:RefCell<Option<App>>=const{RefCell::new(None)};}
impl App {
    unsafe fn fit(&mut self) {
        (self.width, self.height) = if let Some(step) = self.removal {
            (
                512,
                match step {
                    Removal::Confirm if self.restore_pinyin.is_some() => 262,
                    Removal::Confirm => 202,
                    _ => 324,
                },
            )
        } else if self.setup {
            (618, 436)
        } else if self.quick {
            (534, 555)
        } else {
            (780, 656)
        };
        self.clear_fonts();
        self.dpi = GetDpiForWindow(self.hwnd).max(96) as i32;
        let mut bounds: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut bounds as *mut RECT).cast(), 0);
        let (mut w, mut h);
        loop {
            let mut r = self.rect(0, 0, self.width, self.height);
            AdjustWindowRectEx(&mut r, STYLE, 0, 0);
            (w, h) = (r.right - r.left, r.bottom - r.top);
            if self.dpi <= 72
                || (h <= bounds.bottom - bounds.top && w <= bounds.right - bounds.left)
            {
                break;
            }
            self.dpi -= 4;
        }
        SetWindowPos(
            self.hwnd,
            null_mut(),
            (bounds.left + bounds.right - w) / 2,
            (bounds.top + bounds.bottom - h) / 2,
            w,
            h,
            SWP_NOZORDER | SWP_NOACTIVATE,
        );
        self.palette();
        self.sync_edit();
    }
    unsafe fn sync_edit(&mut self) {
        let next = if self.setup {
            0
        } else if self.quick {
            if self.page == 0 { 1 } else { 0 }
        } else if self.page == 2 {
            2
        } else if self.page == 5 {
            3
        } else {
            0
        };
        if next != self.edit_kind {
            if !self.edit.is_null() {
                DestroyWindow(self.edit);
                self.edit = null_mut();
            }
            self.edit_kind = next;
        }
        if next == 0 {
            return;
        }
        let test = next == 1;
        let rect = if test {
            self.rect(279, 411, 220, 25)
        } else if next == 3 {
            self.rect(225, 159 - self.scroll, 307, 24)
        } else {
            self.rect(221, 302, 408, 27)
        };
        if self.edit.is_null() {
            let initial = if next != 2 { String::new() } else { feed() };
            self.edit = CreateWindowExW(
                0,
                w!("EDIT"),
                wide(&initial).as_ptr(),
                WS_CHILD | WS_VISIBLE | WS_TABSTOP | ES_AUTOHSCROLL as u32,
                0,
                0,
                0,
                0,
                self.hwnd,
                null_mut(),
                GetModuleHandleW(null()),
                null(),
            );
            SendMessageW(self.edit, 0xc5, 1023, 0);
        }
        let f = self.font(if test { 17 } else { 14 }, false);
        SendMessageW(self.edit, WM_SETFONT, f as _, 1);
        MoveWindow(
            self.edit,
            rect.left,
            rect.top,
            rect.right - rect.left,
            rect.bottom - rect.top,
            1,
        );
    }
    pub(super) fn quick_steps(&self) -> i32 {
        if self.keyboards.is_empty() { 3 } else { 4 }
    }
    fn begin_quick(&mut self) {
        self.quick = true;
        self.keyboard_page = 0;
        self.keyboards = keyboards::others();
    }
    unsafe fn navigate(&mut self, page: i32) {
        self.confirming = None;
        self.keyboard_error = false;
        self.pressed = None;
        self.buttons.clear();
        self.page = page;
        self.scroll = 0;
        self.end = 0;
        self.focus = None;
        self.hover = None;
        self.pick = false;
        self.sync_edit();
        self.invalidate();
    }
    unsafe fn spawn(
        &mut self,
        task: Task,
        call: impl FnOnce() -> Result<String, ()> + Send + 'static,
    ) {
        let (tx, rx) = channel();
        self.work = Some((task, rx));
        std::thread::spawn(move || {
            let _ = tx.send(call());
        });
        SetTimer(self.hwnd, 1, 60, None);
    }
    unsafe fn pack_changed(&mut self, id: &'static str, on: bool) {
        self.save(id, on as i32);
        self.save("PackGeneration", get("PackGeneration", 0).wrapping_add(1));
        self.system = lang();
        self.reload();
        self.navigate(5);
    }
    unsafe fn complete(&mut self) {
        let Some((task, rx)) = &self.work else { return };
        let result = match rx.try_recv() {
            Ok(r) => r,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => Err(()),
        };
        let task = *task;
        self.work = None;
        KillTimer(self.hwnd, 1);
        match (task, result) {
            (Task::UninstallApp, Ok(_)) => {
                // Only after successful removal, in the original user's session.
                // An elevated helper may be running under a different account.
                if self.restore_pinyin == Some(true) {
                    self.status = if keyboards::restore(&keyboards::Choice::microsoft().id) {
                        "Microsoft Pinyin is available. Your preferences and learned words were kept."
                    } else {
                        "Couldn’t confirm Microsoft Pinyin. Add it in Windows language settings."
                    }.into();
                }
                self.removal = Some(Removal::Complete);
                self.navigate(0);
                self.focus = Some(0);
                self.fit();
            }
            (Task::UninstallApp, Err(_)) => self.message("Setup couldn’t finish"),
            (Task::Restart, Ok(_)) => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            (Task::Restart, Err(_)) => {
                self.removal = Some(Removal::Failed);
                self.buttons.clear();
                self.focus = Some(0);
            }
            (Task::Install, Ok(state)) => {
                self.setup = false;
                if self.fresh || get("Theme", -1) < 0 {
                    self.begin_quick();
                }
                self.active = state == "selected";
                self.navigate(0);
                self.fit();
                if !self.edit.is_null() {
                    SetFocus(self.edit);
                }
            }
            (Task::Install, Err(_)) => self.message("Setup couldn’t finish"),
            (Task::Check, Ok(version)) => {
                self.available = version;
                self.status = if self.available.is_empty() {
                    self.t("You're up to date.").into()
                } else {
                    self.t("Version {0} is available.")
                        .replace("{0}", &self.available)
                };
            }
            (Task::Update, Ok(_)) => {
                self.status = self
                    .t("Rustype has been updated. Reopen Settings to see the new version.")
                    .into();
                self.available.clear()
            }
            (Task::Pack, Ok(data)) => {
                if let Some((id, name)) = languages::header(&data) {
                    let info = format!("{}  ·  {id}\n\n{}", name, self.status);
                    if MessageBoxW(
                        self.hwnd,
                        wide(&info).as_ptr(),
                        wide(self.t("Install")).as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) == IDYES
                    {
                        if languages::install(&data).is_ok() {
                            if let Some(p) = languages::installed().into_iter().find(|p| p.id == id)
                            {
                                self.pack_changed(p.id, true);
                                SetWindowTextW(self.edit, w!(""));
                            }
                        } else {
                            self.message(
                                "Could not add this pack. Check the link and the latest release.",
                            )
                        }
                    }
                }
                self.status.clear();
            }
            (Task::Pack, Err(_)) => {
                self.status.clear();
                self.message("Could not add this pack. Check the link and the latest release.")
            }
            (Task::Settings, Ok(_)) => {
                self.reload();
                self.notify_engines();
            }
            (Task::Settings, Err(_)) => self.message("Settings couldn’t be saved"),
            (_, Err(_)) => {
                self.status = self.t("Update failed").into();
                self.available.clear();
            }
        }
        self.invalidate();
    }
    unsafe fn click(&mut self, action: Event) {
        if self.work.is_some() || self.testing {
            return;
        }
        if let Some(index) = self.confirming {
            match action {
                ConfirmRemoval(i) if i == index => {
                    self.navigate(3);
                    self.keyboard_error = !keyboards::remove(&mut self.keyboards, i);
                }
                ReviewPage(page)
                    if index == Target::All
                        && page
                            < self
                                .keyboards
                                .iter()
                                .filter(|k| !k.removed)
                                .count()
                                .div_ceil(5) =>
                {
                    self.keyboard_page = page;
                    self.buttons.clear();
                    self.focus = Some(0);
                    self.hover = None;
                    self.invalidate();
                }
                CancelRemoval | Back | Next => self.navigate(3),
                _ => {}
            }
            return;
        }
        let picking = self.pick;
        self.pick = false;
        match action {
            AddPack => {
                let mut buf = [0; 1024];
                let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), 1024);
                let repo = String::from_utf16_lossy(&buf[..n as usize]);
                if languages::repository(&repo).is_none() {
                    self.message("Could not add this pack. Check the link and the latest release.");
                    return;
                }
                self.status = repo.clone();
                self.spawn(Task::Pack, move || {
                    languages::download(&repo).map_err(|_| ())
                });
            }
            RemovePack(id) => {
                if let Some(p) = languages::installed().into_iter().find(|p| p.id == id)
                    && MessageBoxW(
                        self.hwnd,
                        wide(p.name).as_ptr(),
                        wide(self.t("Remove language pack?")).as_ptr(),
                        MB_YESNO | MB_DEFBUTTON2,
                    ) == IDYES
                {
                    if languages::remove(id).is_ok() {
                        if self.value("Language") == p.mode() {
                            self.save("Language", 0)
                        }
                        self.pack_changed(id, false)
                    } else {
                        self.message("Settings couldn’t be saved")
                    }
                }
            }
            LanguageMenu => {
                let menu = CreatePopupMenu();
                if menu.is_null() {
                    return;
                }
                for (i, s) in pages::LANGUAGES.iter().enumerate() {
                    AppendMenuW(menu, MF_STRING, i + 1, wide(self.t(s)).as_ptr());
                }
                for p in languages::installed() {
                    AppendMenuW(
                        menu,
                        MF_STRING,
                        p.mode() as usize + 1,
                        wide(p.name).as_ptr(),
                    );
                }
                let mut pt = POINT::default();
                GetCursorPos(&mut pt);
                let id = TrackPopupMenu(menu, TPM_RETURNCMD, pt.x, pt.y, 0, self.hwnd, null());
                DestroyMenu(menu);
                if id > 0 {
                    self.save("Language", id - 1);
                    self.palette()
                }
            }
            Page(6) => {
                self.quick = false;
                self.navigate(0);
                self.fit()
            }
            Page(n) => self.navigate(n),
            Set(key, value) => {
                if key == "StickyShortcut" {
                    self.spawn(Task::Settings, move || {
                        helper(&["--shortcut", if value == 1 { "1" } else { "0" }])
                    });
                } else {
                    self.save(key, value);
                    if matches!(key, "Theme" | "Language" | "Accent") {
                        self.palette();
                    }
                    if key == "Translations" {
                        self.scroll = self.scroll.saturating_sub(69).max(0)
                    }
                }
            }
            Pick => {
                self.pick = !picking;
            }
            Color => {
                let mut cfg: CHOOSECOLORW = zeroed();
                let mut custom = [0u32; 16];
                cfg.lStructSize = size_of::<CHOOSECOLORW>() as u32;
                cfg.hwndOwner = self.hwnd;
                cfg.rgbResult = bgr(self.colors.solid);
                cfg.lpCustColors = custom.as_mut_ptr();
                cfg.Flags = CC_RGBINIT | CC_FULLOPEN;
                if ChooseColorW(&mut cfg) != 0 {
                    self.save("Accent", bgr(cfg.rgbResult) as i32);
                    self.palette();
                }
            }
            Exit => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            TogglePinyin => {
                if self.removal == Some(Removal::Confirm)
                    && let Some(restore) = &mut self.restore_pinyin
                {
                    *restore = !*restore;
                }
            }
            Uninstall if self.removal == Some(Removal::Confirm) => {
                self.spawn(Task::UninstallApp, removal::uninstall)
            }
            RestartExplorer if self.removal == Some(Removal::Complete) => {
                self.spawn(Task::Restart, removal::restart)
            }
            Uninstall | RestartExplorer => return,
            Launch => {
                let first = self.fresh;
                self.spawn(Task::Install, move || {
                    setup::elevate().map_err(|_| ())?;
                    Ok(if first && keyboards::select() {
                        "selected"
                    } else {
                        ""
                    }
                    .to_owned())
                })
            }
            Next if self.page + 1 == self.quick_steps() => {
                self.save("Theme", self.value("Theme"));
                self.quick = false;
                self.navigate(0);
                self.fit();
            }
            Next => self.navigate(self.page + 1),
            Back => self.navigate((self.page - 1).max(0)),
            Reset => {
                if MessageBoxW(
                    self.hwnd,
                    wide(self.t("Restore appearance and typing defaults")).as_ptr(),
                    wide(self.t("Restore defaults")).as_ptr(),
                    MB_YESNO | MB_DEFBUTTON2,
                ) == IDYES
                {
                    for &(key, v) in DEFAULTS {
                        self.save(key, v)
                    }
                    for (k, _) in pages::packs() {
                        self.save(k, 0)
                    }
                    self.palette();
                }
            }
            Welcome => {
                self.begin_quick();
                self.navigate(0);
                self.fit();
            }
            Web(url) => open(url),
            Backup(op) => self.spawn(Task::Settings, move || {
                helper(&["--backup", &op.to_string()])
            }),
            Keyboard(index) if self.quick && self.page == 3 && index < self.keyboards.len() => {
                self.navigate(3);
                if self.keyboards[index].removed {
                    let restored = keyboards::restore(&self.keyboards[index].id);
                    self.keyboards[index].removed = !restored;
                    self.keyboard_error = !restored;
                } else {
                    self.confirming = Some(Target::One(index));
                    self.focus = Some(0); // Cancel is the default action.
                }
            }
            RemoveAll
                if self.quick
                    && self.page == 3
                    && self.keyboards.iter().any(|item| !item.removed) =>
            {
                self.navigate(3);
                self.keyboard_page = 0;
                self.confirming = Some(Target::All);
                self.focus = Some(0);
            }
            KeyboardPage(page)
                if self.quick && self.page == 3 && page * 3 < self.keyboards.len() =>
            {
                self.keyboard_page = page;
                self.navigate(3);
            }
            Keyboard(_) | RemoveAll | ReviewPage(_) | KeyboardPage(_) | ConfirmRemoval(_)
            | CancelRemoval => {}
            SaveSource => {
                let mut buf = [0; 1024];
                let n = GetWindowTextW(self.edit, buf.as_mut_ptr(), 1024);
                let source = String::from_utf16_lossy(&buf[..n as usize]);
                self.available.clear();
                self.status = self
                    .t(if helper(&["--source", &source]).is_err() {
                        "Enter an HTTPS folder or a GitHub owner/repository."
                    } else {
                        "Release source saved."
                    })
                    .into();
            }
            Check => {
                if self.available.is_empty() {
                    self.status = self.t("Checking for updates…").into();
                    self.spawn(Task::Check, || helper(&["--check"]))
                } else {
                    let version = self.available.clone();
                    self.status = self.t("Downloading…").into();
                    self.spawn(Task::Update, move || helper(&["--update", &version]))
                }
            }
        }
        self.invalidate();
    }
    unsafe fn paint(&mut self, dc: HDC, preview: Option<&std::path::Path>) {
        let w = self.scaled(self.width);
        let h = self.scaled(self.height);
        let buffer = CreateCompatibleDC(dc);
        let bitmap = CreateCompatibleBitmap(dc, w, h);
        let orig = SelectObject(buffer, bitmap);
        draw::Canvas {
            app: self,
            dc: buffer,
        }
        .render();
        BitBlt(dc, 0, 0, w, h, buffer, 0, 0, SRCCOPY);
        SelectObject(buffer, orig);
        if let Some(path) = preview {
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = 40;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            let len = w * h * 4;
            let mut bytes = vec![0; 54 + len as usize];
            bytes[..2].copy_from_slice(b"BM");
            bytes[2..6].copy_from_slice(&(54 + len).to_le_bytes());
            bytes[10] = 54;
            GetDIBits(
                dc,
                bitmap,
                0,
                h as u32,
                bytes.as_mut_ptr().add(54).cast(),
                &mut info,
                DIB_RGB_COLORS,
            );
            std::ptr::copy_nonoverlapping(
                (&info.bmiHeader as *const BITMAPINFOHEADER).cast::<u8>(),
                bytes.as_mut_ptr().add(14),
                40,
            );
            std::fs::write(path, bytes).expect("save Settings preview");
        }
        DeleteObject(bitmap);
        DeleteDC(buffer);
    }
    unsafe fn tab(&mut self, from_edit: bool) {
        if self.buttons.is_empty() {
            return;
        }
        let count = self.buttons.len();
        let backwards = GetKeyState(VK_SHIFT.into()) < 0;
        if !from_edit
            && !self.edit.is_null()
            && (self.focus.is_none()
                || (!backwards && self.focus == Some(count - 1))
                || (backwards && self.focus == Some(0)))
        {
            self.focus = None;
            if self.edit_kind == 3 {
                self.scroll_by(-self.scroll)
            }
            SetFocus(self.edit);
            self.invalidate();
            return;
        }
        let next = if from_edit {
            if backwards { count - 1 } else { 0 }
        } else if backwards {
            (self.focus.unwrap_or(0) + count - 1) % count
        } else {
            (self.focus.unwrap_or(count - 1) + 1) % count
        };
        self.focus = Some(next);
        let rect = self.buttons[next].rect;
        if self.end > 0 && rect.left > self.scaled(176) {
            if rect.top < 0 {
                self.scroll = (self.scroll + rect.top * 96 / self.dpi - 10).max(0);
            }
            if rect.bottom > self.scaled(self.height) {
                self.scroll =
                    (self.scroll + rect.bottom * 96 / self.dpi - self.height + 10).min(self.end);
            }
        }
        self.invalidate();
    }
    unsafe fn key(&mut self, v: u16) {
        if self.pick {
            if v != VK_ESCAPE
                && (8..=254).contains(&v)
                && !matches!(v, VK_PROCESSKEY | VK_LWIN | VK_RWIN)
            {
                self.save("SwitchKey", v as i32);
            }
            self.pick = false;
            self.invalidate();
            return;
        }
        match v {
            VK_ESCAPE if self.confirming.is_some() => self.click(CancelRemoval),
            VK_ESCAPE => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            VK_TAB => self.tab(false),
            VK_RETURN | VK_SPACE => {
                if let Some(b) = self.focus.and_then(|i| self.buttons.get(i)) {
                    self.click(b.event)
                } else if self.quick {
                    self.click(Next)
                } else if self.setup {
                    self.click(Launch)
                }
            }
            VK_PRIOR | VK_NEXT => self.scroll_by(if v == VK_NEXT { 380 } else { -380 }),
            VK_UP | VK_DOWN => self.scroll_by(if v == VK_DOWN { 64 } else { -64 }),
            _ => {}
        }
    }
    fn scroll_by(&mut self, step: i32) {
        self.scroll = (self.scroll + step).clamp(0, self.end);
        if self.edit_kind == 3 {
            unsafe {
                self.sync_edit();
            }
        }
        self.hover = None;
        self.invalidate()
    }
    unsafe fn message_loop(&mut self, msg: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        match msg {
            WM_PAINT => {
                let mut ps = zeroed();
                let dc = BeginPaint(self.hwnd, &mut ps);
                self.paint(dc, None);
                EndPaint(self.hwnd, &ps);
            }
            WM_ERASEBKGND => return Some(1),
            WM_CLOSE => {
                if self.work.is_none() {
                    DestroyWindow(self.hwnd);
                }
            }
            WM_TIMER if self.testing => {
                PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
            }
            WM_TIMER => self.complete(),
            WM_MOUSEWHEEL => self.scroll_by(-(w as i32 >> 16) * 62 / 120),
            WM_MOUSEMOVE | WM_LBUTTONUP | WM_LBUTTONDOWN => {
                let x = l as i16 as i32;
                let y = (l >> 16) as i16 as i32;
                let hit = self.buttons.iter().position(|b| {
                    x >= b.rect.left && x < b.rect.right && y >= b.rect.top && y < b.rect.bottom
                });
                let event = hit.map(|i| self.buttons[i].event);
                if msg == WM_MOUSEMOVE {
                    if self.hover != hit {
                        self.hover = hit;
                        self.invalidate()
                    }
                    if hit.is_some() {
                        SetCursor(LoadCursorW(null_mut(), IDC_HAND));
                    }
                    if w & 1 != 0
                        && x >= self.scaled(self.width - 16)
                        && self.end > 0
                        && self.pressed.is_none()
                    {
                        self.scroll_by(y * self.end / self.scaled(self.height) - self.scroll)
                    }
                } else if msg == WM_LBUTTONDOWN {
                    SetFocus(self.hwnd);
                    self.focus = None;
                    self.pressed = event;
                    SetCapture(self.hwnd);
                } else {
                    ReleaseCapture();
                    if let Some(event) = self.pressed.take().filter(|b| Some(*b) == event) {
                        self.click(event)
                    }
                }
            }
            WM_KEYDOWN if l & (1 << 30) != 0 && matches!(w as u16, VK_RETURN | VK_SPACE) => {}
            WM_KEYDOWN => self.key(w as u16),
            WM_SYSKEYDOWN if self.pick => self.key(w as u16),
            WM_CTLCOLOREDIT => {
                SetBkColor(w as HDC, bgr(self.colors.card));
                SetTextColor(w as HDC, bgr(self.colors.ink));
                return Some(self.brush as _);
            }
            WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWMCOLORIZATIONCOLORCHANGED => {
                self.palette();
                self.invalidate();
            }
            SHOW => {
                if w == 1 && !self.quick && !self.setup && self.removal.is_none() {
                    self.navigate(2)
                }
                if self.testing {
                    if w == 2 {
                        PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                    }
                    return Some(1 + self.page as isize);
                }
                ShowWindow(self.hwnd, SW_RESTORE);
                SetForegroundWindow(self.hwnd);
            }
            _ => return None,
        }
        Some(0)
    }
}

unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_DESTROY {
        PostQuitMessage(0);
        return 0;
    }
    let handled = CURRENT.with(|cell| {
        let mut state = cell.try_borrow_mut().ok()?;
        let app = state.as_mut()?;
        if app.hwnd == hwnd {
            app.message_loop(msg, w, l)
        } else {
            None
        }
    });
    handled.unwrap_or_else(|| DefWindowProcW(hwnd, msg, w, l))
}
pub fn run() -> i32 {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let arg = args.first().and_then(|a| a.to_str()).unwrap_or("");
    let setup = setup::payload().is_some();
    if arg == "--check-package" && setup {
        let Some(dir) = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        else {
            return 2;
        };
        return if setup::unpack(setup::payload().unwrap(), |name, data| {
            if std::fs::read(dir.join(name))? != data {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
            Ok(())
        })
        .is_ok()
        {
            0
        } else {
            2
        };
    }
    if setup && !matches!(arg, "--check" | "--preview") {
        let mut build = [0u16; 32];
        let mut len = 64;
        let current = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion"),
                w!("CurrentBuildNumber"),
                RRF_RT_REG_SZ,
                null_mut(),
                build.as_mut_ptr().cast(),
                &mut len,
            )
        };
        let supported = current == 0
            && String::from_utf16_lossy(&build[..(len as usize / 2).saturating_sub(1)])
                .parse::<u32>()
                .is_ok_and(|build| build >= 14393)
            && machine(
                r"SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "CurrentMajorVersionNumber",
                0,
            ) >= 10;
        if !supported {
            if arg != "--quiet" {
                App::new(true, false).message("Windows 10 version 1607 or newer is required.")
            }
            return 1;
        }
    }
    match arg {
        "--quiet" if setup && args.len() == 1 => {
            return match setup::install() {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("Installation failed: {e}");
                    1
                }
            };
        }
        "--probe" | "--probe-second" | "--probe-updates" | "--probe-end" if !setup => {}
        "--uninstall" if !setup && args.len() == 1 => {}
        "--automatic" if !setup => {
            return if helper(&["--automatic"]).is_ok() {
                0
            } else {
                1
            };
        }
        "" | "--check" | "--preview" | "--settings" | "--updates" => {}
        _ => return 1,
    }
    let removing = arg == "--uninstall";
    let probe = arg.starts_with("--probe");
    let testing = matches!(arg, "--check" | "--preview");
    if testing && setup && setup::unpack(setup::payload().unwrap(), |_, _| Ok(())).is_err() {
        return 2;
    }
    unsafe {
        let instance = GetModuleHandleW(null());
        let class = if removing {
            w!("Rustype.Uninstall.1")
        } else if probe {
            w!("Rustype.Test.Singleton")
        } else if testing {
            w!("Rustype.Test.1")
        } else {
            w!("Rustype.Settings.Window.2")
        };
        if !testing {
            let mutex = CreateMutexW(
                null(),
                0,
                if removing {
                    w!("Local\\Rustype.Uninstall.1")
                } else if probe {
                    w!("Local\\Rustype.Test.Singleton")
                } else {
                    w!("Local\\Rustype.Settings.UI.2")
                },
            );
            if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                for _ in 0..25 {
                    let prev = FindWindowW(class, null());
                    if !prev.is_null() {
                        if probe {
                            let code = match arg {
                                "--probe-updates" => 1,
                                "--probe-end" => 2,
                                _ => 0,
                            };
                            return if SendMessageW(prev, SHOW, code, 0) == 3 || code == 0 {
                                0
                            } else {
                                1
                            };
                        }
                        PostMessageW(prev, SHOW, (arg == "--updates") as _, 0);
                        return 0;
                    }
                    Sleep(20)
                }
                return 1;
            }
        }
        let icon = LoadIconW(instance, 1usize as _);
        let wc = WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: instance,
            hIcon: icon,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: class,
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return 3;
        }
        let hwnd = CreateWindowExW(
            0,
            class,
            w!("Rustype"),
            STYLE,
            0,
            0,
            50,
            50,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return 4;
        }
        if probe && arg != "--probe" {
            return 6;
        }
        let mut app = App::new(setup, testing || probe);
        if removing {
            app.restore_pinyin = keyboards::offer_pinyin().then_some(false);
            app.removal = Some(Removal::Confirm);
            app.focus = Some(0);
        }
        app.hwnd = hwnd;
        app.icon = icon;
        app.page = if arg == "--updates" { 2 } else { 0 };
        if !setup && arg.is_empty() && get("Theme", -1) < 0 {
            app.begin_quick();
        }
        app.fit();
        if testing {
            let dc = GetDC(hwnd);
            for lang in [1, 2, 3]
                .into_iter()
                .chain(languages::installed().into_iter().map(|p| p.mode()))
            {
                app.prefs.insert("Language", lang);
                for mode in 1..=2 {
                    app.prefs.insert("Theme", mode);
                    for page in 0..if setup { 1 } else { 16 } {
                        app.removal = match page {
                            12 => Some(Removal::Confirm),
                            13 => Some(Removal::Complete),
                            14 => Some(Removal::Failed),
                            _ => None,
                        };
                        app.quick = matches!(page, 5..=7 | 9..=11 | 15);
                        app.page = match page {
                            12..=14 => 0,
                            8 => 5,
                            9..=11 | 15 => 3,
                            _ => page % 5,
                        };
                        app.keyboards.clear();
                        app.confirming = (page == 10).then_some(Target::One(0));
                        app.restore_pinyin = (page == 12).then_some(false);
                        if (9..=11).contains(&page) {
                            let mut profile = keyboards::Choice::microsoft();
                            profile.removed = page == 11;
                            app.keyboards.push(profile);
                        }
                        if page == 9 || page == 15 {
                            if page == 15 {
                                app.confirming = Some(Target::All);
                                app.keyboards.push(keyboards::Choice::microsoft());
                            }
                            for (name, region) in
                                [("倉頡", "zh-TW"), ("速成", "zh-HK"), ("Wubi", "zh-CN")]
                            {
                                let mut example = keyboards::Choice::microsoft();
                                example.name = name.into();
                                example.region = region.into();
                                app.keyboards.push(example);
                            }
                        }
                        app.fit();
                        let path = args.get(1).map(|dir| {
                            std::path::PathBuf::from(dir).join(format!(
                                "{}-{lang}-{mode}-{page}.bmp",
                                if setup { "setup" } else { "settings" }
                            ))
                        });
                        app.paint(dc, path.as_deref());
                        if app.removal.is_some() {
                            let events = app.buttons.iter().map(|b| b.event).collect::<Vec<_>>();
                            let expected: &[Event] = match page {
                                12 => &[Exit, Uninstall, TogglePinyin],
                                13 => &[Exit, RestartExplorer],
                                _ => &[Exit],
                            };
                            if events != expected {
                                return 5;
                            }
                        }
                        if page == 10
                            && !matches!(
                                app.buttons.as_slice(),
                                [
                                    Button {
                                        event: CancelRemoval,
                                        ..
                                    },
                                    Button {
                                        event: ConfirmRemoval(Target::One(0)),
                                        ..
                                    },
                                ]
                            )
                        {
                            return 5;
                        }
                        if page == 15
                            && !matches!(
                                app.buttons.as_slice(),
                                [
                                    Button {
                                        event: CancelRemoval,
                                        ..
                                    },
                                    Button {
                                        event: ConfirmRemoval(Target::All),
                                        ..
                                    }
                                ]
                            )
                        {
                            return 5;
                        }
                        if page == 9
                            && (!app.buttons.iter().any(|b| b.event == Keyboard(0))
                                || !app.buttons.iter().any(|b| b.event == RemoveAll))
                        {
                            return 5;
                        }
                        if app.buttons.is_empty()
                            || app
                                .buttons
                                .iter()
                                .any(|b| b.rect.left < 0 || b.rect.right > app.scaled(app.width))
                        {
                            return 5;
                        }
                    }
                }
            }
            ReleaseDC(hwnd, dc);
            DestroyWindow(hwnd);
            return 0;
        }
        if probe {
            let dc = GetDC(hwnd);
            for i in 0..42 {
                app.navigate(i % 6);
                app.paint(dc, None);
            }
            app.navigate(0);
            ReleaseDC(hwnd, dc);
        }
        CURRENT.with(|c| c.replace(Some(app)));
        if !probe {
            ShowWindow(hwnd, SW_SHOW);
        } else {
            SetTimer(hwnd, 15, 20000, None);
        }
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if m.message == WM_KEYDOWN && m.wParam == VK_TAB as usize && m.hwnd != hwnd {
                SetFocus(hwnd);
                CURRENT.with(|c| {
                    if let Some(app) = c.borrow_mut().as_mut() {
                        app.tab(true);
                    }
                });
                continue;
            }
            if m.message == WM_KEYDOWN && m.wParam == VK_RETURN as usize && m.hwnd != hwnd {
                CURRENT.with(|c| {
                    if let Some(app) = c.borrow_mut().as_mut() {
                        match app.edit_kind {
                            1 => app.click(Next),
                            2 => app.click(SaveSource),
                            3 => app.click(AddPack),
                            _ => {}
                        }
                    }
                });
                continue;
            }
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    }
    0
}

#[test]
fn removal_actions_on_hidden_window() {
    // Use a private static window and substitute workers. Neither the installed
    // script nor Restart Manager may run during a test.
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            w!("STATIC"),
            null(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let closed = || PeekMessageW(&mut MSG::default(), hwnd, WM_CLOSE, WM_CLOSE, PM_REMOVE) != 0;
        let wait = |app: &mut App| {
            for _ in 0..200 {
                app.complete();
                if app.work.is_none() {
                    return;
                }
                Sleep(5);
            }
            panic!("Removal worker timed out")
        };
        let mut app = App::new(false, false);
        app.hwnd = hwnd;
        let dc = GetDC(hwnd);
        for lang in 1..=3 {
            app.prefs.insert("Language", lang);
            app.removal = Some(Removal::Confirm);
            app.restore_pinyin = None;
            app.focus = Some(0);
            app.fit();
            app.paint(dc, None);
            assert_eq!(app.buttons.len(), 2);
            assert!(app.buttons[0].event == Exit && app.buttons[1].event == Uninstall);
            app.restore_pinyin = Some(false);
            app.fit();
            app.paint(dc, None);
            assert!(app.buttons[2].event == TogglePinyin);
            app.focus = Some(2);
            app.key(VK_SPACE);
            assert_eq!(app.restore_pinyin, Some(true));
            app.key(VK_SPACE);
            assert_eq!(app.restore_pinyin, Some(false));
            app.focus = Some(0);
            app.key(VK_RETURN);
            assert!(closed() && app.work.is_none());
            app.spawn(Task::UninstallApp, || Ok(String::new()));
            wait(&mut app);
            assert_eq!(app.removal, Some(Removal::Complete));
            app.paint(dc, None);
            assert!(
                app.focus == Some(0)
                    && app.buttons[0].event == Exit
                    && app.buttons[1].event == RestartExplorer
            );
            app.key(VK_RETURN);
            assert!(closed() && app.work.is_none());
            app.spawn(Task::Restart, || Ok(String::new()));
            wait(&mut app);
            assert!(closed());
            app.spawn(Task::Restart, || Err(()));
            wait(&mut app);
            assert!(!closed() && app.removal == Some(Removal::Failed));
            app.paint(dc, None);
            assert!(app.buttons.len() == 1 && app.buttons[0].event == Exit);
            app.key(VK_ESCAPE);
            assert!(closed());
        }
        app.removal = None;
        app.quick = true;
        app.navigate(3);
        app.keyboards = (0..7).map(|_| keyboards::Choice::microsoft()).collect();
        app.fit();
        app.click(RemoveAll);
        assert!(app.confirming == Some(Target::All));
        app.paint(dc, None);
        assert!(app.buttons[0].event == CancelRemoval && app.focus == Some(0));
        app.click(ReviewPage(1));
        assert_eq!(app.keyboard_page, 1);
        app.paint(dc, None);
        app.key(VK_RETURN);
        assert!(app.confirming.is_none());
        assert!(app.keyboards.iter().all(|k| !k.removed));
        app.click(RemoveAll);
        app.key(VK_ESCAPE);
        assert!(app.confirming.is_none());
        app.clear_fonts();
        DeleteObject(app.brush);
        ReleaseDC(hwnd, dc);
        DestroyWindow(hwnd);
    }
}
