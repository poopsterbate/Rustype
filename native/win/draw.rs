use super::*;
use Event::*;
pub(super) struct Canvas<'a> {
    pub app: &'a mut App,
    pub dc: HDC,
}
// Drawing primitives take logical bounds and explicit typography or paint.
#[allow(clippy::too_many_arguments)]
impl Canvas<'_> {
    fn panel(&self, x: i32, y: i32, w: i32, h: i32, r: i32, color: u32, line: u32) {
        let b = self.app.rect(x, y, w, h);
        unsafe {
            let brush = CreateSolidBrush(bgr(color));
            let pen = CreatePen(PS_SOLID, 1, bgr(line));
            let oldb = SelectObject(self.dc, brush);
            let oldp = SelectObject(self.dc, pen);
            let radius = self.app.scaled(2 * r);
            RoundRect(self.dc, b.left, b.top, b.right, b.bottom, radius, radius);
            SelectObject(self.dc, oldb);
            SelectObject(self.dc, oldp);
            DeleteObject(brush);
            DeleteObject(pen);
        }
    }
    fn label(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        s: &str,
        size: i32,
        bold: bool,
        color: u32,
        center: bool,
    ) {
        if w <= 0 || h <= 0 {
            return;
        }
        let mut rect = self.app.rect(x, y, w, h);
        let name = wide(self.app.t(s));
        let mut flags = DT_NOPREFIX | DT_END_ELLIPSIS | if center { DT_CENTER } else { DT_LEFT };
        if h >= size * 2 + 8 && !center && h != 38 && h != 37 {
            flags |= DT_WORDBREAK
        } else {
            flags |= DT_SINGLELINE | DT_VCENTER
        }
        unsafe {
            let face = if name.iter().any(|c| (0xe000..0xf900).contains(c)) {
                1
            } else if name.iter().any(|c| (0x3400..0xa000).contains(c)) {
                2
            } else {
                0
            };
            let font = self.app.typeface(size, bold, face);
            let last = SelectObject(self.dc, font);
            SetTextColor(self.dc, bgr(color));
            SetBkMode(self.dc, TRANSPARENT as i32);
            DrawTextW(self.dc, name.as_ptr(), -1, &mut rect, flags);
            SelectObject(self.dc, last);
        }
    }
    fn action(&mut self, x: i32, y: i32, w: i32, h: i32, event: Event) -> (bool, bool) {
        if self.app.confirming.is_some()
            && !matches!(event, CancelRemoval | ConfirmRemoval(_) | ReviewPage(_))
        {
            return (false, false);
        }
        let n = self.app.buttons.len();
        self.app.buttons.push(Button {
            rect: self.app.rect(x, y, w, h),
            event,
        });
        (self.app.hover == Some(n), self.app.focus == Some(n))
    }
    fn button(
        &mut self,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        title: &str,
        event: Event,
        selected: bool,
        primary: bool,
    ) {
        let p = self.app.colors;
        let (hot, focus) = self.action(x, y, w, h, event);
        let bg = if primary {
            p.accent
        } else if selected {
            mix(p.card, p.accent, 13)
        } else if hot {
            mix(p.side, p.accent, 10)
        } else if matches!(
            event,
            Backup(_) | RemovePack(_) | Color | Keyboard(_) | ConfirmRemoval(_)
        ) {
            p.card
        } else {
            p.side
        };
        self.panel(
            x,
            y,
            w,
            h,
            7,
            bg,
            if focus {
                p.accent
            } else if selected {
                mix(p.card, p.accent, 42)
            } else if matches!(
                event,
                Backup(_) | RemovePack(_) | Color | Keyboard(_) | ConfirmRemoval(_)
            ) {
                p.edge
            } else {
                bg
            },
        );
        self.label(
            x + 2,
            y,
            w - 4,
            h,
            title,
            13,
            primary || selected || matches!(event, Backup(_)),
            if primary {
                if dark(p.accent) { 0xffffff } else { 0x15202b }
            } else if selected {
                p.accent
            } else {
                p.ink
            },
            true,
        );
    }
    fn card(&mut self, x: i32, y: i32, w: i32, h: i32, title: &str, hint: &str, space: i32) {
        let p = self.app.colors;
        self.panel(x, y, w, h, 10, p.card, p.edge);
        let width = w - 32 - space;
        if hint.is_empty() {
            self.label(
                x + 17,
                y + (h - 26) / 2,
                width,
                26,
                title,
                14,
                true,
                p.ink,
                false,
            );
        } else {
            self.label(
                x + 17,
                y + if h >= 68 { 14 } else { 8 },
                width,
                22,
                title,
                14,
                true,
                p.ink,
                false,
            );
            self.label(
                x + 17,
                y + if h >= 68 { 36 } else { 29 },
                width,
                if h > 80 { h - 40 } else { 24 },
                hint,
                13,
                false,
                p.muted,
                false,
            );
        }
    }
    fn switch(&mut self, x: i32, y: i32, w: i32, on: bool, event: Event) {
        let p = self.app.colors;
        let right = x + w - 16;
        let (hot, focus) = self.action(x, y, w, 58, event);
        self.label(
            right - 112,
            y + 12,
            60,
            38,
            if on { "On" } else { "Off" },
            13,
            false,
            p.muted,
            true,
        );
        let fill = if on { p.accent } else { p.side };
        self.panel(
            right - 45,
            y + 20,
            45,
            23,
            12,
            fill,
            if focus || hot || on {
                p.accent
            } else {
                p.muted
            },
        );
        let knob = if on {
            if dark(fill) { 0xffffff } else { 0x15202b }
        } else {
            p.muted
        };
        self.panel(
            if on { right - 20 } else { right - 41 },
            y + 24,
            15,
            15,
            8,
            knob,
            knob,
        );
    }
    fn row(&mut self, x: i32, y: i32, w: i32, r: Row) {
        let p = self.app.colors;
        let current = self.app.value(r.key);
        let right = x + w - 14;
        match r.kind {
            Kind::Select(values) => {
                let h = if self.app.page == 0 { 68 } else { 58 };
                let top = y + (h - 34) / 2;
                let hint = if r.key == "Traditional" && !self.app.quick {
                    "Full Pinyin"
                } else {
                    ""
                };
                if r.key == "Language"
                    && !self.app.setup
                    && !pages::languages::installed().is_empty()
                {
                    let label = pages::languages::installed()
                        .into_iter()
                        .find(|p| p.mode() == current)
                        .map(|p| p.name)
                        .or_else(|| values.get(current as usize).copied())
                        .unwrap_or("System");
                    self.card(x, y, w, h, r.label, hint, 235);
                    self.button(
                        right - 224,
                        top,
                        222,
                        34,
                        &format!("{}    ▾", self.app.t(label)),
                        LanguageMenu,
                        false,
                        false,
                    );
                    return;
                }
                let widths = match r.key {
                    "Language" => vec![79, 62, 78, 78],
                    "Traditional" => {
                        if self.app.value("Language") == 1 || self.app.value("Language") == 0 {
                            vec![122, 132]
                        } else {
                            vec![84, 84]
                        }
                    }
                    "Translations" => vec![67, 108, 105],
                    "Spacing" => vec![76, 72, 52],
                    _ => vec![73, 56, 54],
                };
                let total = widths.iter().sum::<i32>() + 6;
                let mut pos = right - total - 1;
                self.card(x, y, w, h, r.label, hint, total);
                self.panel(pos, top, total, 34, 8, p.side, p.side);
                pos += 3;
                for (n, value) in values.iter().enumerate() {
                    let selected = current == n as i32;
                    let (hot, focus) = self.action(pos, top, widths[n], 34, Set(r.key, n as i32));
                    if selected || hot || focus {
                        self.panel(
                            pos,
                            top + 3,
                            widths[n],
                            28,
                            6,
                            p.card,
                            if focus { p.accent } else { p.edge },
                        )
                    }
                    self.label(
                        pos,
                        top + 2,
                        widths[n],
                        30,
                        value,
                        13,
                        selected,
                        if selected { p.accent } else { p.ink },
                        true,
                    );
                    pos += widths[n];
                }
            }
            Kind::Color => {
                let ctext = if current < 0 {
                    "Windows".into()
                } else {
                    format!("#{current:06X}")
                };
                self.card(x, y, w, 68, r.label, &ctext, 286);
                for (i, c) in [-1, 0x1476d4, 0x008577, 0x7354c7, 0xbf3678, 0xc85525]
                    .into_iter()
                    .enumerate()
                {
                    let a = right - 282 + i as i32 * 38;
                    let (hot, focus) = self.action(a, y + 15, 34, 38, Set("Accent", c));
                    if hot || focus || current == c {
                        self.panel(a, y + 17, 34, 34, 17, p.card, p.accent)
                    }
                    if c < 0 {
                        for dx in [10, 17] {
                            for dy in [27, 34] {
                                self.panel(a + dx, y + dy, 6, 6, 0, p.ink, p.ink);
                            }
                        }
                    } else {
                        self.panel(a + 4, y + 21, 26, 26, 13, c as _, c as _);
                    }
                }
                self.button(right - 49, y + 19, 46, 30, "RGB", Color, false, false);
            }
            Kind::Step(min, max, by) => {
                self.card(
                    x,
                    y,
                    w,
                    if self.app.page == 0 { 68 } else { 58 },
                    r.label,
                    r.hint,
                    158,
                );
                let y = y + if self.app.page == 0 { 3 } else { -2 };
                self.button(
                    right - 151,
                    y + 15,
                    32,
                    32,
                    "−",
                    Set(r.key, current.saturating_sub(by).clamp(min, max)),
                    false,
                    false,
                );
                let unit = match r.key {
                    "IdleSeconds" => "sec",
                    "Scale" => "%",
                    _ => "ms",
                };
                let text = if unit == "sec" && current == 0 {
                    self.app.t("Off").to_owned()
                } else {
                    format!("{} {}", current.clamp(min, max), self.app.t(unit))
                };
                self.label(right - 118, y + 13, 84, 36, &text, 14, true, p.ink, true);
                self.button(
                    right - 32,
                    y + 15,
                    32,
                    32,
                    "+",
                    Set(r.key, current.saturating_add(by).clamp(min, max)),
                    false,
                    false,
                );
            }
            Kind::Shortcut => {
                self.card(x, y, w, 58, r.label, r.hint, 203);
                let key = key_name(current);
                self.button(
                    right - 197,
                    y + 13,
                    115,
                    36,
                    if self.app.pick {
                        "Press a key…"
                    } else {
                        &key
                    },
                    Pick,
                    self.app.pick,
                    false,
                );
                self.button(
                    right - 77,
                    y + 13,
                    77,
                    36,
                    if self.app.pick { "Cancel" } else { "Reset" },
                    Set(r.key, if self.app.pick { current } else { 16 }),
                    false,
                    false,
                );
            }
            Kind::Switch => {
                self.card(x, y, w, 58, r.label, r.hint, 116);
                if current < 0 {
                    self.label(
                        right - 115,
                        y,
                        115,
                        62,
                        "Unavailable",
                        12,
                        false,
                        p.muted,
                        true,
                    );
                    return;
                }
                let on = current != 0;
                self.switch(x, y, w, on, Set(r.key, !on as i32));
            }
            Kind::Info => self.card(x, y, w, 84, r.label, r.hint, 0),
            Kind::Sample => {
                self.panel(x, y, w, 112, 11, p.side, p.edge);
                let size = 15 * self.app.value("Scale").clamp(80, 180) / 100;
                let unit = (size * 2 + 39).clamp(69, 91);
                let width = unit * 5 + 12;
                let left = x + (w - width) / 2;
                let surface = mix(p.card, p.paper, 54);
                self.panel(left, y + 14, width, 85, 10, surface, p.edge);
                self.label(left + 12, y + 19, 89, 32, "ni'hao", 15, false, p.ink, false);
                self.panel(left + 56, y + 27, 2, 17, 0, p.accent, p.accent);
                self.label(
                    left + width - 100,
                    y + 19,
                    91,
                    30,
                    "‹    1 / 6    ›",
                    14,
                    false,
                    p.muted,
                    true,
                );
                self.panel(left + 11, y + 53, width - 22, 1, 0, p.edge, p.edge);
                for (i, word) in ["你好", "拟好", "你", "好", "尼"].iter().enumerate() {
                    let a = left + 6 + i as i32 * unit;
                    if i == 0 {
                        self.panel(a, y + 59, unit, 34, 6, mix(surface, p.accent, 19), surface);
                        self.panel(a + 1, y + 66, 3, 19, 2, p.accent, p.accent);
                    }
                    self.label(
                        a + 5,
                        y + 60,
                        14,
                        32,
                        &(i + 1).to_string(),
                        12,
                        false,
                        if i == 0 { p.accent } else { p.muted },
                        true,
                    );
                    for (n, ch) in word.chars().enumerate() {
                        self.label(
                            a + 22 + n as i32 * (size + self.app.value("Spacing").clamp(0, 2)),
                            y + 57,
                            size + 6,
                            38,
                            &ch.to_string(),
                            size,
                            false,
                            p.ink,
                            false,
                        );
                    }
                }
            }
        }
    }
    fn rows(&mut self, x: i32, mut y: i32, w: i32) {
        let multi = pages::packs().any(|(key, _)| self.app.value(key) != 0);
        pages::rows(
            self.app.page,
            self.app.quick,
            multi,
            self.app.value("HoverMs"),
            self.app.value("TranslateOnPause") == 1,
            |r| {
                self.row(x, y, w, r);
                y += if r.kind == Kind::Sample {
                    130
                } else if self.app.page == 0 {
                    76
                } else if r.kind == Kind::Info {
                    90
                } else {
                    64
                };
            },
        );
        self.app.end = (y + self.app.scroll + 16 - self.app.height).max(0);
    }
    fn mark(&self, x: i32, y: i32, s: i32) {
        let d = self.app.scaled(s);
        unsafe {
            DrawIconEx(
                self.dc,
                self.app.scaled(x),
                self.app.scaled(y),
                self.app.icon,
                d,
                d,
                0,
                null_mut(),
                DI_NORMAL,
            );
        }
    }
    fn welcome(&mut self) {
        let p = self.app.colors;
        let w = self.app.width;
        let h = self.app.height;
        self.mark(26, 26, 44);
        let busy = self.app.work.is_some();
        if self.app.setup {
            self.label(88, 24, 320, 50, "Rustype  全拼", 22, true, p.ink, false);
            self.label(
                w - 165,
                28,
                145,
                36,
                &format!("Windows   ·   {}", env!("CARGO_PKG_VERSION")),
                13,
                false,
                p.muted,
                true,
            );
            self.label(
                32,
                101,
                w - 64,
                40,
                if busy {
                    "Installing…"
                } else if self.app.fresh {
                    "Install Rustype"
                } else {
                    "Update Rustype"
                },
                25,
                true,
                p.ink,
                false,
            );
            self.label(33,153,w-66,62,"Full Pinyin with offline learning and translations. Automatic updates are on by default. Change this in Settings.",15,false,p.muted,false);
            self.row(
                32,
                222,
                w - 64,
                Row {
                    key: "Language",
                    label: "Language",
                    hint: "",
                    kind: Kind::Select(pages::LANGUAGES),
                },
            );
            self.label(33,310,w-66,58,if busy{"You can leave your apps open."}else if self.app.fresh{"Setup will switch to Rustype so you can try it. Your Windows default stays the same."}else{"Your keyboards and Windows default will stay the same."},14,false,p.muted,false);
            self.button(w - 276, h - 66, 104, 40, "Cancel", Exit, false, false);
            self.button(
                w - 158,
                h - 66,
                126,
                40,
                if self.app.fresh { "Install" } else { "Update" },
                Launch,
                false,
                true,
            );
            return;
        }
        let page = self.app.page as usize;
        self.label(
            82,
            23,
            373,
            31,
            [
                "Welcome to Rustype",
                "Typing",
                "Translations",
                "Other Chinese keyboards",
            ][page],
            22,
            true,
            p.ink,
            false,
        );
        self.label(82,55,377,36,[if self.app.active{"Rustype is active. Try typing below."}else{"Choose your theme and Chinese output. You can change these later in Rustype Settings."},"Space ends automatic English and returns to Pinyin.","Look up words offline before pressing Space.","All Chinese regions. Choose Done to keep every keyboard."][page],13,false,p.muted,false);
        let badge = mix(p.paper, p.accent, 12);
        self.panel(w - 69, 35, 45, 28, 6, badge, badge);
        self.label(
            w - 69,
            35,
            45,
            28,
            &format!("{} / {}", page + 1, self.app.quick_steps()),
            13,
            true,
            p.accent,
            true,
        );
        if page == 3 {
            self.keyboard_list();
        } else {
            self.rows(24, 95, w - 48);
        }
        if page == 0 {
            self.label(
                26,
                410,
                237,
                26,
                "Try nihao + Space → 你好",
                13,
                false,
                p.muted,
                false,
            );
            self.panel(266, 403, 242, 40, 8, p.card, p.accent);
            if !self.app.active {
                self.label(
                    26,
                    448,
                    w - 52,
                    38,
                    "Press Win + Space and select Rustype 全拼.",
                    13,
                    false,
                    p.muted,
                    false,
                );
            }
        }
        if page == 2 {
            self.panel(24, 232, 486, 152, 10, p.side, p.edge);
            self.label(
                44,
                246,
                450,
                27,
                "nihao     →     你好    nǐ hǎo    ·    hello / hi",
                16,
                true,
                p.ink,
                false,
            );
            self.label(
                44,
                285,
                450,
                27,
                "number     →     数字    ·    shù zì",
                16,
                true,
                p.ink,
                false,
            );
            self.label(
                44,
                327,
                447,
                46,
                "Pause on the highlighted word or a complete word to look it up offline.",
                13,
                false,
                p.muted,
                false,
            );
        }
        self.link(24, 494, 150, 37, "More settings", Page(6));
        if page > 0 {
            self.button(w - 216, 494, 88, 37, "Back", Back, false, false);
        }
        self.button(
            w - 114,
            494,
            90,
            37,
            if self.app.page + 1 == self.app.quick_steps() {
                "Done"
            } else {
                "Next"
            },
            Next,
            false,
            true,
        );
    }
    fn keyboard_list(&mut self) {
        let p = self.app.colors;
        let page = self.app.keyboard_page;
        let count = self.app.keyboards.len();
        let mut y = 103;
        for index in (page * 3..count).take(3) {
            let item = &self.app.keyboards[index];
            let name = item.name.clone();
            let removed = item.removed;
            let region = item.region.clone();
            self.card(
                24,
                y,
                486,
                62,
                &name,
                if removed {
                    "Removed from input menu"
                } else {
                    &region
                },
                120,
            );
            self.button(
                384,
                y + 13,
                110,
                36,
                if removed { "Add back" } else { "Remove" },
                Keyboard(index),
                false,
                false,
            );
            y += 69;
        }
        if self.app.keyboards.iter().any(|item| !item.removed) {
            self.button(
                24,
                y,
                215,
                34,
                "Remove all other keyboards",
                RemoveAll,
                false,
                false,
            );
        }
        if count > 3 {
            if page > 0 {
                self.button(382, y, 35, 32, "‹", KeyboardPage(page - 1), false, false);
            }
            self.label(
                417,
                y,
                58,
                32,
                &format!("{} / {}", page + 1, count.div_ceil(3)),
                13,
                false,
                p.muted,
                true,
            );
            if (page + 1) * 3 < count {
                self.button(475, y, 35, 32, "›", KeyboardPage(page + 1), false, false);
            }
        }
        y += 45;
        if self.app.keyboard_error {
            self.label(
                27,
                y,
                480,
                22,
                "Some changes couldn’t be confirmed",
                14,
                true,
                p.ink,
                false,
            );
            self.label(
                27,
                y + 24,
                480,
                40,
                "Select Rustype first, then try again or use Windows language settings.",
                13,
                false,
                p.muted,
                false,
            );
        } else {
            self.label(27,y+8,471,54,"Keep any keyboards you still use. You can add them back in Windows language settings.",13,false,p.muted,false);
        }
    }
    fn confirm_keyboard(&mut self, target: keyboards::Target) {
        let p = self.app.colors;
        // Dim the existing page in its back buffer. Only the two dialog
        // buttons participate in mouse hit testing and keyboard traversal.
        unsafe {
            let dc = CreateCompatibleDC(self.dc);
            let pixel = CreateCompatibleBitmap(self.dc, 1, 1);
            let old = SelectObject(dc, pixel);
            SetPixel(dc, 0, 0, bgr(0x070b13));
            AlphaBlend(
                self.dc,
                0,
                0,
                self.app.scaled(self.app.width),
                self.app.scaled(self.app.height),
                dc,
                0,
                0,
                1,
                1,
                BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as u8,
                    SourceConstantAlpha: if dark(p.paper) { 155 } else { 75 },
                    ..Default::default()
                },
            );
            SelectObject(dc, old);
            DeleteObject(pixel);
            DeleteDC(dc);
        }
        if target == keyboards::Target::All {
            let page = self.app.keyboard_page;
            let items: Vec<_> = self
                .app
                .keyboards
                .iter()
                .filter(|k| !k.removed)
                .map(|k| (self.app.t(&k.name).to_owned(), k.region.clone()))
                .collect();
            let count = items.len();
            let pages = count.div_ceil(5);
            self.panel(27, 49, 480, 457, 15, p.card, p.edge);
            self.label(
                51,
                69,
                432,
                31,
                "Remove all other Chinese keyboards?",
                19,
                true,
                p.ink,
                false,
            );
            self.label(51,109,432,59,"This removes the listed keyboards from your input menu across all Chinese regions. Languages and apps stay installed.",14,false,p.muted,false);
            for (i, (name, region)) in items.iter().skip(page * 5).take(5).enumerate() {
                let y = 176 + i as i32 * 39;
                self.label(51, y, 345, 32, name, 14, true, p.ink, false);
                self.label(399, y, 88, 32, region, 13, false, p.muted, true);
                self.panel(51, y + 34, 432, 1, 0, p.edge, p.edge);
            }
            self.label(
                51,
                380,
                246,
                32,
                &format!("{} · {}", self.app.t("Keyboards"), count),
                14,
                false,
                p.muted,
                false,
            );
            self.button(372, 445, 110, 38, "Cancel", CancelRemoval, false, true);
            self.button(
                237,
                445,
                124,
                38,
                "Remove all",
                ConfirmRemoval(target),
                false,
                false,
            );
            if pages > 1 {
                if page > 0 {
                    self.button(348, 380, 35, 32, "‹", ReviewPage(page - 1), false, false);
                }
                self.label(
                    383,
                    380,
                    65,
                    32,
                    &format!("{} / {pages}", page + 1),
                    13,
                    true,
                    p.accent,
                    true,
                );
                if page + 1 < pages {
                    self.button(448, 380, 35, 32, "›", ReviewPage(page + 1), false, false);
                }
            }
            return;
        }
        let keyboards::Target::One(index) = target else {
            unreachable!()
        };
        let k = &self.app.keyboards[index];
        let name = format!("{} · {}", self.app.t(&k.name), k.region);
        let x = 60;
        let y = 160;
        self.panel(x, y, 414, 234, 14, p.card, p.edge);
        self.label(
            x + 24,
            y + 18,
            365,
            31,
            "Remove keyboard",
            20,
            true,
            p.ink,
            false,
        );
        self.label(x + 24, y + 57, 365, 24, &name, 15, true, p.accent, false);
        self.label(x+24,y+86,365,66,"Remove this keyboard from your input menu? The language and app stay installed. You can add it back in Windows language settings.",14,false,p.muted,false);
        self.panel(x + 1, y + 158, 412, 1, 0, p.edge, p.edge);
        self.button(
            x + 282,
            y + 176,
            110,
            38,
            "Cancel",
            CancelRemoval,
            false,
            true,
        );
        self.button(
            x + 160,
            y + 176,
            110,
            38,
            "Remove",
            ConfirmRemoval(target),
            false,
            false,
        );
    }
    fn link(&mut self, x: i32, y: i32, w: i32, h: i32, title: &str, event: Event) {
        let p = self.app.colors;
        let (hot, focus) = self.action(x, y, w, h, event);
        if hot || focus {
            self.panel(x, y, w, h, 5, mix(p.paper, p.accent, 6), p.edge);
        }
        self.label(x + 2, y, w - 4, h, title, 13, true, p.accent, false);
    }
    fn settings(&mut self) {
        let p = self.app.colors;
        self.panel(0, 0, 174, self.app.height, 0, p.side, p.side);
        self.mark(20, 27, 38);
        self.label(70, 26, 100, 26, "Rustype", 18, true, p.ink, false);
        self.label(70, 48, 104, 21, "Full Pinyin", 12, false, p.muted, false);
        for (i, name) in TABS.iter().enumerate() {
            let y = 97 + i as i32 * 45;
            let (hot, focus) = self.action(12, y, 150, 41, Page(i as i32));
            let selected = i as i32 == self.app.page;
            if selected || hot || focus {
                let fill = mix(p.side, p.accent, if selected { 8 } else { 5 });
                self.panel(12, y, 150, 41, 8, fill, if focus { p.accent } else { fill });
                if selected {
                    self.panel(12, y + 11, 3, 20, 2, p.accent, p.accent)
                }
            }
            self.label(
                19,
                y + 1,
                31,
                40,
                [
                    "\u{e790}", "\u{e765}", "\u{e895}", "\u{e946}", "\u{e74e}", "\u{e774}",
                ][i],
                16,
                false,
                if selected { p.accent } else { p.muted },
                true,
            );
            self.label(55, y + 7, 106, 28, name, 13, selected, p.ink, false);
        }
        self.label(22, 566, 145, 24, "Win + Space", 14, true, p.ink, false);
        self.label(
            22,
            585,
            149,
            22,
            "Switch keyboards",
            13,
            false,
            p.muted,
            false,
        );
        self.label(
            22,
            615,
            148,
            20,
            &format!("Rustype {}", env!("CARGO_PKG_VERSION")),
            12,
            false,
            p.muted,
            false,
        );
        let x = 204;
        let w = 546;
        let y = 79 - self.app.scroll;
        self.label(
            x,
            19 - self.app.scroll,
            w,
            46,
            TABS[self.app.page as usize],
            27,
            true,
            p.ink,
            false,
        );
        match self.app.page {
            0 | 1 => {
                self.rows(x, y, w);
                if self.app.page == 0 {
                    self.label(
                        x,
                        600,
                        326,
                        36,
                        "Changes apply to your next word.",
                        13,
                        false,
                        p.muted,
                        false,
                    );
                    self.link(x + w - 114, 595, 114, 36, "Restore defaults", Reset);
                }
            }
            2 => {
                self.card(
                    x,
                    y,
                    w,
                    78,
                    "Installed version",
                    &format!("Rustype {}   ·   Windows", env!("CARGO_PKG_VERSION")),
                    0,
                );
                self.row(
                    x,
                    y + 88,
                    w,
                    Row {
                        key: "AutomaticUpdates",
                        label: "Automatic updates",
                        hint: "Automatic updates every 15 minutes",
                        kind: Kind::Switch,
                    },
                );
                self.panel(x, y + 160, w, 103, 10, p.card, p.edge);
                self.label(
                    x + 17,
                    y + 176,
                    w - 34,
                    24,
                    "Manual update source",
                    14,
                    true,
                    p.ink,
                    false,
                );
                self.button(
                    x + w - 104,
                    y + 218,
                    89,
                    34,
                    "Save",
                    SaveSource,
                    false,
                    false,
                );
                self.panel(x, y + 275, w, 148, 10, p.card, p.edge);
                let status = self.app.status.clone();
                self.label(
                    x + 17,
                    y + 290,
                    w - 34,
                    54,
                    if status.is_empty() {
                        "Ready to check for updates."
                    } else {
                        &status
                    },
                    15,
                    true,
                    p.ink,
                    false,
                );
                self.button(
                    x + 16,
                    y + 358,
                    226,
                    43,
                    if self.app.available.is_empty() {
                        "Check for updates"
                    } else {
                        "Install update"
                    },
                    Check,
                    false,
                    true,
                );
                self.label(x,y+446,w,69,"By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.",14,false,p.muted,false);
            }
            3 => {
                self.card(
                    x,
                    y,
                    w,
                    85,
                    "Rustype Chinese Pinyin",
                    "Made with Love by V-技术  ·  GPLv3",
                    90,
                );
                self.mark(x + w - 68, y + 18, 48);
                self.label(x, y + 103, w, 32, "Privacy policy", 19, true, p.ink, false);
                for(i,(title,hint)) in [
                    ("Typing and translation","Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics."),
                    ("Local learning","To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history."),
                    ("Update checks","By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.")].iter().enumerate(){
                    self.card(x,y+146+i as i32*108,w,99,title,hint,0);
                }
                self.button(
                    x,
                    y + 491,
                    176,
                    40,
                    "View on GitHub",
                    Web(SITE),
                    false,
                    true,
                );
                self.button(
                    x + 190,
                    y + 491,
                    140,
                    40,
                    "Licenses",
                    Web("https://github.com/poopsterbate/Rustype/blob/main/NOTICE.txt"),
                    false,
                    false,
                );
                self.button(
                    x + 346,
                    y + 491,
                    190,
                    40,
                    "Quick setup",
                    Welcome,
                    false,
                    false,
                );
            }
            5 => {
                self.card(x,y,w,134,"Add from GitHub","Paste a public GitHub repository link. Only install packs from authors you trust.",0);
                self.panel(x + 14, y + 72, 319, 39, 7, p.card, p.edge);
                self.button(
                    x + 342,
                    y + 72,
                    188,
                    39,
                    if self.app.work.is_some() {
                        "Downloading…"
                    } else {
                        "Add from GitHub"
                    },
                    AddPack,
                    false,
                    true,
                );
                let mut top = y + 146;
                for (id, name) in pages::packs() {
                    self.card(
                        x,
                        top,
                        w,
                        68,
                        name,
                        "Use alongside Chinese and English.",
                        170,
                    );
                    self.button(
                        x + w - 140,
                        top + 16,
                        123,
                        36,
                        "Remove",
                        RemovePack(id),
                        false,
                        false,
                    );
                    top += 76;
                }
                self.app.end = (top + self.app.scroll + 16 - self.app.height).max(0);
            }
            _ => {
                for (i, (title, hint)) in [
                    (
                        "Personal dictionary",
                        "Merge learned words and usage counts.",
                    ),
                    ("Preferences", "Appearance, language and typing options."),
                ]
                .iter()
                .enumerate()
                {
                    let yy = y + i as i32 * 76;
                    self.card(x, yy, w, 68, title, hint, 182);
                    self.button(
                        x + w - 183,
                        yy + 16,
                        80,
                        37,
                        "Import",
                        Backup(i as i32 * 2 + 1),
                        false,
                        false,
                    );
                    self.button(
                        x + w - 95,
                        yy + 16,
                        78,
                        37,
                        "Export",
                        Backup(i as i32 * 2),
                        false,
                        false,
                    );
                }
                self.card(x,y+162,w,121,"Keep your backup private","Files are readable text. Save them in a private folder. Rustype does not upload them.",0);
                self.label(x+18,y+228,w-36,49,"Windows and Mac share the same format. Shortcuts, update settings and system keyboards stay unchanged.",13,false,p.muted,false);
            }
        }
        if self.app.end > 0 {
            let h = self.app.height - 16;
            let thumb = h * h / (self.app.end + h);
            let top = 8 + (h - thumb) * self.app.scroll / self.app.end;
            self.panel(
                self.app.width - 10,
                top,
                5,
                thumb,
                3,
                mix(p.paper, p.accent, 71),
                p.paper,
            );
        }
    }
    fn uninstall(&mut self, step: Removal) {
        let p = self.app.colors;
        let confirm = step == Removal::Confirm;
        let busy = self.app.work.is_some();
        let y = self.app.height - 60;
        self.mark(25, 23, 36);
        self.label(
            75,
            22,
            415,
            38,
            if confirm {
                "Remove Rustype from Windows?"
            } else {
                "Rustype has been removed"
            },
            21,
            true,
            p.ink,
            false,
        );
        let detail = if confirm {
            "Finish typing before you continue. Your preferences and learned words will be kept."
        } else if !self.app.status.is_empty() {
            &self.app.status
        } else {
            "Your preferences and learned words are still on this PC."
        };
        let detail = detail.to_owned();
        self.label(
            26,
            74,
            462,
            if confirm { 53 } else { 39 },
            &detail,
            14,
            false,
            p.muted,
            false,
        );
        if confirm {
            self.button(272, y, 100, 36, "Cancel", Exit, true, false);
            self.button(382, y, 104, 36, "Uninstall", Uninstall, false, true);
            if let Some(on) = self.app.restore_pinyin {
                self.card(
                    25,
                    124,
                    462,
                    58,
                    "Add Microsoft Pinyin back",
                    "For this Windows account after removal",
                    116,
                );
                self.switch(25, 124, 462, on, TogglePinyin);
            }
        } else {
            let (title, detail) = if step == Removal::Failed {
                (
                    "Windows Explorer could not restart",
                    "Save your work and sign out of Windows, then sign back in. If the taskbar is missing, press Ctrl + Shift + Esc and run explorer.exe from Task Manager.",
                )
            } else {
                (
                    if busy {
                        "Restarting Windows Explorer…"
                    } else {
                        "If suggestions are missing"
                    },
                    "Restarting Windows Explorer may bring back your keyboard suggestions. The taskbar will briefly disappear. Folder windows may close and file transfers may be interrupted.",
                )
            };
            self.panel(25, 116, 462, 125, 10, p.card, p.edge);
            self.label(41, 127, 430, 24, title, 14, true, p.ink, false);
            self.label(41, 156, 430, 79, detail, 14, false, p.muted, false);
            self.button(382, y, 104, 36, "Finish", Exit, false, true);
            if step == Removal::Complete && !busy {
                self.button(
                    204,
                    y,
                    166,
                    36,
                    "Restart Explorer",
                    RestartExplorer,
                    false,
                    false,
                );
            }
        }
    }
    pub fn render(&mut self) {
        self.app.buttons.clear();
        self.app.end = 0;
        let p = self.app.colors;
        self.panel(
            -2,
            -2,
            self.app.width + 4,
            self.app.height + 4,
            0,
            p.paper,
            p.paper,
        );
        if let Some(step) = self.app.removal {
            self.uninstall(step);
        } else if self.app.setup || self.app.quick {
            self.welcome();
            if let Some(index) = self.app.confirming {
                self.confirm_keyboard(index);
            }
        } else {
            self.settings()
        }
        if self.app.work.is_some() {
            self.panel(
                0,
                self.app.height - 4,
                self.app.width,
                4,
                0,
                p.accent,
                p.accent,
            );
        }
    }
}
