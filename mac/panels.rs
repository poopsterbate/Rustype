//! Settings and first-run panels. Use the same row descriptions and ranges
//! as Windows, with native controls, measured labels and point coordinates.
use crate::{
    cocoa::*,
    pages::{self, Kind as Row, languages},
    prefs::*,
    release,
    settings::{Action, Action::*, Settings, installed_version, processes},
    style::{Kind::*, *},
};
// NSTextAlignment swaps Center and Right between Apple silicon and Intel.
// Match the binary architecture, including Intel builds running in Rosetta.
const CENTER: isize = if cfg!(target_arch = "aarch64") { 1 } else { 2 };
const RIGHT: isize = if cfg!(target_arch = "aarch64") { 2 } else { 1 };
const SWATCHES: [(&str, i32); 6] = [
    ("System", -1),
    ("Blue", 0x1476d4),
    ("Teal", 0x008577),
    ("Violet", 0x7354c7),
    ("Rose", 0xbf3678),
    ("Orange", 0xc85525),
];
impl Settings {
    fn command(&self, title: &str, frame: Rect, kind: Kind, action: Action) -> Id {
        button(
            self.body.get(),
            self.owner,
            title,
            frame,
            kind,
            false,
            action,
        )
    }
    fn rows(&self) -> (Vec<(pages::Row, f64)>, f64) {
        let quick = self.quick.get();
        let page = if quick {
            self.step.get()
        } else {
            self.tab.get()
        };
        let mut y = if quick { 95. } else { 79. };
        let mut result = vec![];
        pages::rows(page, quick, multi(), hover() as i32, pause(), |row| {
            result.push((row, y));
            y += match row.kind {
                Row::Sample => 130.,
                Row::Info => 90.,
                _ if page == 0 => 76.,
                _ => 64.,
            };
        });
        (result, y + 24.)
    }
    fn options(&self, key: &str, title: &str, values: &[&str], y: f64, h: f64, w: f64) {
        let parent = self.body.get();
        let mut selected = get(key);
        if key == "Language" && !languages::installed().is_empty() {
            card(parent, y, h, title, "", w - 260.);
            let menu =
                new!(NSPopUpButton,initWithFrame:rect(w-246.,y+(h-32.)/2.,230.,32.),pullsDown:NO);
            for (i, s) in values.iter().enumerate() {
                set!(menu,addItemWithTitle:label(s));
                set!(obj!(menu,lastItem),setTag:i as isize);
            }
            for p in languages::installed() {
                set!(menu,addItemWithTitle:ns(p.name));
                set!(obj!(menu,lastItem),setTag:p.mode() as isize);
            }
            let _ = yes!(menu,selectItemWithTag:selected);
            set!(menu,setTarget:self.owner);
            set!(menu,setAction:sel!(selectLocale:));
            set!(parent,addSubview:menu);
            return;
        }
        if key == "Translations" {
            selected = if hover() == 0 {
                0
            } else if pause() {
                2
            } else {
                1
            }
        }
        let style = attrs(font(13., true), NIL);
        let sizes: Vec<_> = values
            .iter()
            .map(|s| {
                (measure(label(s), style).width.ceil() + if values.len() == 5 { 13. } else { 21. })
                    .max(53.)
            })
            .collect();
        let width = sizes.iter().sum::<f64>();
        let mut x = w - 22. - width;
        let top = y + (h - 34.) / 2.;
        card(
            parent,
            y,
            h,
            title,
            if !self.quick.get() && key == "Traditional" {
                "Full Pinyin"
            } else {
                ""
            },
            x - 30.,
        );
        panel(parent, x, top, width + 6., 34., side(), 8., NIL);
        x += 3.;
        for (i, (&name, width)) in values.iter().zip(sizes).enumerate() {
            let b = button(
                parent,
                self.owner,
                name,
                rect(x, top + 3., width, 28.),
                Segment,
                i as isize == selected,
                Set(key.into(), i as _),
            );
            set!(b,setAccessibilityLabel:ns(&format!("{} · {}",tr(title),tr(name))));
            x += width;
        }
    }
    fn colors(&self, y: f64, w: f64) {
        let parent = self.body.get();
        let choice = accent_code();
        let hint = SWATCHES
            .iter()
            .find(|(_, c)| choice == *c)
            .map_or("Custom", |p| p.0);
        let mut x = w - 297.;
        card(parent, y, 68., "Accent color", hint, x - 27.);
        for (name, color) in SWATCHES {
            let b = button(
                parent,
                self.owner,
                name,
                rect(x, y + 17., 34., 34.),
                Dot,
                choice == color,
                Color(color),
            );
            set!(b,setToolTip:label(name));
            if color < 0 {
                symbol(
                    b,
                    "circle.lefthalf.filled",
                    rect(9., 9., 16., 16.),
                    detail(),
                )
            }
            x += 38.;
        }
        let custom = self.command("RGB", rect(x + 2., y + 18., 51., 32.), Plain, CustomColor);
        set!(custom,setToolTip:label("Custom color"));
    }
    fn toggle(&self, y: f64, h: f64, title: &str, hint: &str, key: &str) {
        let parent = self.body.get();
        let w = bounds(parent).size.width;
        card(parent, y, h, title, hint, w - 137.);
        let auto = key == "Automatic";
        let enabled = if auto {
            !std::path::Path::new(release::PAUSE).exists()
        } else {
            on(key)
        };
        let l = line(
            parent,
            if enabled { "On" } else { "Off" },
            w - 113.,
            y + h / 2. - 9.,
            42.,
            19.,
            13.,
            false,
            detail(),
        );
        set!(l,setAlignment:RIGHT);
        button(
            parent,
            self.owner,
            title,
            rect(w - 61., y + h / 2. - 11., 44., 22.),
            Switch,
            enabled,
            if auto {
                Automatic
            } else {
                Set(key.into(), (!enabled) as isize)
            },
        );
    }
    fn controls(&self) {
        let parent = self.body.get();
        let w = bounds(parent).size.width;
        let h = if (if self.quick.get() {
            self.step.get()
        } else {
            self.tab.get()
        }) == 0
        {
            68.
        } else {
            58.
        };
        for (r, y) in self.rows().0 {
            let key = if r.key.len() == 2 {
                format!("Pack.{}", r.key)
            } else {
                r.key.to_owned()
            };
            match r.kind {
                Row::Select(v) => self.options(&key, r.label, v, y, h, w),
                Row::Switch => self.toggle(y, h, r.label, r.hint, &key),
                Row::Step(min, max, by) => {
                    card(parent, y, h, r.label, r.hint, w - 207.);
                    let value = (get(&key) as i32).clamp(min, max);
                    let readout = match key.as_str() {
                        "HoverMs" | "SuggestionDelayMs" => format!("{value} {}", tr("ms")),
                        "Scale" => format!("{value}%"),
                        _ if value == 0 => "Off".into(),
                        _ => format!("{value} {}", tr("sec")),
                    };
                    set!(line(parent,&readout,w-133.,y+h/2.-9.,82.,20.,13.,true,ink()),setAlignment:CENTER);
                    for (d, s, x) in [(-1, "−", w - 167.), (1, "+", w - 49.)] {
                        let v = (value + d * by).clamp(min, max);
                        let b = self.command(
                            s,
                            rect(x, y + h / 2. - 16., 32., 32.),
                            Step,
                            Set(key.clone(), v as isize),
                        );
                        set!(b,setEnabled:Bool::new(v!=value));
                        set!(b,setAccessibilityLabel:ns(&format!("{s} {}",tr(r.label))));
                    }
                }
                Row::Color => self.colors(y, w),
                Row::Sample => self.sample(y, w),
                Row::Shortcut => {
                    card(parent, y, 58., r.label, r.hint, w - 218.);
                    let current = text(obj!(prefs(),stringForKey:ns("SwitchLabel")));
                    let picking = self.picking.get();
                    self.command(
                        if picking {
                            "Press a key…"
                        } else if current.is_empty() {
                            "Caps Lock"
                        } else {
                            &current
                        },
                        rect(w - 195., y + 11., 118., 36.),
                        Plain,
                        Pick,
                    );
                    self.command(
                        if picking { "Cancel" } else { "Reset" },
                        rect(w - 77., y + 11., 68., 36.),
                        Link,
                        if picking { CancelPick } else { DefaultKey },
                    );
                }
                Row::Info => {
                    panel(parent, 0., y, w, 84., surface(), 10., border());
                    line(
                        parent,
                        r.label,
                        18.,
                        y + 10.,
                        w - 36.,
                        22.,
                        14.,
                        true,
                        ink(),
                    );
                    line(
                        parent,
                        r.hint,
                        18.,
                        y + 33.,
                        w - 36.,
                        44.,
                        13.,
                        false,
                        detail(),
                    );
                }
            }
        }
    }
    fn sample(&self, y: f64, w: f64) {
        let parent = self.body.get();
        panel(parent, 0., y, w, 112., side(), 12., border());
        let size = 15. * get("Scale").clamp(80, 180) as f64 / 100.;
        let gap = 0.95 * get("Spacing").clamp(0, 2) as f64;
        let width = (356. + (size - 15.).max(0.) * 7. + gap * 3.)
            .round()
            .min(w - 18.);
        let p = panel(
            parent,
            ((w - width) / 2.).round(),
            y + 14.,
            width,
            84.,
            pair(0xf9f9f9, 0x292929),
            9.,
            border(),
        );
        line(p, "ni'hao", 12., 11., 56., 20., 15., false, ink());
        panel(p, 57., 12., 2., 17., action(), 0., NIL);
        line(
            p,
            "‹    1 / 6    ›",
            width - 91.,
            12.,
            87.,
            19.,
            13.,
            false,
            detail(),
        );
        panel(p, 9., 39., width - 18., 1., border(), 0., NIL);
        let unit = (width - 14.) / 5.;
        panel(p, 6., 44., unit, 34., alpha(action(), 0.14), 6., NIL);
        panel(p, 6., 51., 3., 20., action(), 1.5, NIL);
        for (i, s) in ["你好", "拟好", "你", "好", "尼"].iter().enumerate() {
            let x = 6. + i as f64 * unit;
            line(
                p,
                &(i + 1).to_string(),
                x + 7.,
                53.,
                14.,
                18.,
                12.,
                false,
                if i == 0 { action() } else { detail() },
            );
            let word = line(
                p,
                "",
                x + 21.,
                (61. - size * 0.65).round(),
                unit - 21.,
                37.,
                size,
                false,
                ink(),
            );
            let style = attrs(font(size, false), ink());
            set!(style,setObject:real(gap),forKey:ns("NSKern"));
            set!(word,setAttributedStringValue:new!(NSAttributedString,initWithString:ns(&converted(s,on("Traditional"))),attributes:style))
        }
    }
    fn nav(&self) {
        let p = panel(self.root.get(), 0., 0., 174., 656., side(), 0., NIL);
        mark(p, 20., 27., 38.);
        line(p, "Rustype", 70., 28., 95., 25., 18., true, ink());
        line(p, "Full Pinyin", 70., 51., 99., 18., 12., false, detail());
        let icons = [
            "paintpalette",
            "keyboard",
            "arrow.triangle.2.circlepath",
            "info.circle",
            "externaldrive",
            "globe",
        ];
        for (i, title) in pages::TABS.iter().enumerate() {
            let selected = i as i32 == self.tab.get();
            let b = button(
                p,
                self.owner,
                title,
                rect(12., 97. + 45. * i as f64, 150., 41.),
                Nav,
                selected,
                Page(i as _),
            );
            symbol(
                b,
                icons[i],
                rect(14., 12., 16., 16.),
                if selected { action() } else { detail() },
            );
        }
        button(
            p,
            self.owner,
            if self.missing_input.get() {
                "Add Rustype"
            } else {
                "Keyboard Settings"
            },
            rect(12., 551., 150., 33.),
            Plain,
            false,
            if self.missing_input.get() {
                Quick
            } else {
                KeyboardSettings
            },
        );
        line(
            p,
            "Switch keyboards",
            21.,
            588.,
            150.,
            20.,
            12.,
            false,
            detail(),
        );
        line(
            p,
            &format!("Rustype   {}", installed_version()),
            21.,
            619.,
            150.,
            22.,
            12.,
            false,
            detail(),
        );
    }
    fn keyboard_guide(&self, p: Id) {
        let w = bounds(p).size.width;
        let narrow = w < 235.;
        mark(p, 0., 16., 30.);
        line(
            p,
            "Enable Rustype 全拼",
            39.,
            15.,
            w - 39.,
            42.,
            if narrow { 14. } else { 16. },
            true,
            ink(),
        );
        if self.missing_input.get() {
            line(
                p,
                "macOS hasn’t found Rustype yet. Click Retry to register the keyboard again.",
                0.,
                72.,
                w,
                126.,
                14.,
                false,
                detail(),
            );
            self.command("Retry", rect(0., 216., w, 34.), Primary, CheckInput);
            return;
        }
        line(
            p,
            "Choose Allow if macOS asks.",
            0.,
            65.,
            w,
            42.,
            13.,
            true,
            ink(),
        );
        line(
            p,
            "No prompt? In Keyboard Settings, click Edit next to Input Sources. Click +, search for Rustype, select Rustype 全拼 and click Add.",
            0.,
            110.,
            w,
            124.,
            13.,
            false,
            ink(),
        );
        let y = if narrow { 245. } else { 198. };
        line(
            p,
            "Waiting for macOS to enable Rustype…",
            0.,
            y,
            w,
            34.,
            12.,
            false,
            detail(),
        );
        self.command(
            "Open Keyboard Settings",
            rect(0., y + 36., w, 32.),
            Link,
            KeyboardSettings,
        );
        self.command("Check again", rect(0., y + 74., w, 32.), Plain, CheckInput);
    }
    pub fn draw(&self) {
        let guide = self.awaiting_approval.get();
        let quick = self.quick.get();
        let tab = self.tab.get();
        let page = if guide {
            -10
        } else if quick {
            -1 - self.step.get()
        } else {
            tab
        };
        let previous = self.page.replace(page);
        let p = self.window;
        set!(p,setAppearance:theme());
        set!(p,setTitle:label(if guide{"Rustype · Keyboard"}else if quick{"Rustype · Quick setup"}else{"Rustype Settings"}));
        set!(p,setBackgroundColor:paper());
        let y = if previous == page && !self.scroll.get().is_null() {
            bounds(obj!(self.scroll.get(), contentView)).origin.y
        } else {
            0.
        };
        let (w, h) = if guide {
            let screen = send!(Rect, obj!(class!(NSScreen), mainScreen), visibleFrame);
            let width = ((screen.size.width - 656.) / 2.).clamp(184., 294.);
            (width, if width < 263. { 365. } else { 318. })
        } else if quick {
            (534., 555.)
        } else {
            (780., 656.)
        };
        if self.root.get().is_null() || guide != (previous == -10) || quick != (previous < 0) {
            set!(p,setLevel:if guide { 3isize } else { 0isize });
            set!(p,setContentSize:Size::new(w,h));
            if yes!(p, isVisible) {
                set!(p, center)
            }
        }
        if !self.root.get().is_null() {
            set!(self.root.get(), removeFromSuperview)
        }
        self.progress.set(NIL);
        self.scroll.set(NIL);
        let root = panel(obj!(p, contentView), 0., 0., w, h, paper(), 0., NIL);
        self.root.set(root);
        if guide {
            let body = panel(root, 14., 0., w - 28., h, paper(), 0., NIL);
            self.body.set(body);
            self.keyboard_guide(body);
            return;
        }
        if quick {
            self.body
                .set(panel(root, 24., 0., 486., 555., paper(), 0., NIL));
            self.setup()
        } else {
            self.nav();
            let sc = scroll(root, rect(174., 0., 606., 656.));
            self.scroll.set(sc);
            let height = match tab {
                5 => 250. + 76. * languages::installed().len() as f64,
                1 => self.rows().1,
                _ => 656.,
            }
            .max(656.);
            let doc = panel(NIL, 0., 0., 592., height, paper(), 0., NIL);
            set!(sc,setDocumentView:doc);
            let body = panel(doc, 30., 0., 546., height, paper(), 0., NIL);
            self.body.set(body);
            line(
                body,
                pages::TABS[tab as usize],
                0.,
                23.,
                540.,
                38.,
                27.,
                true,
                ink(),
            );
            match tab {
                0 => {
                    self.controls();
                    line(
                        body,
                        "Changes apply to your next word.",
                        0.,
                        605.,
                        350.,
                        24.,
                        12.,
                        false,
                        detail(),
                    );
                    self.command("Restore defaults", rect(407., 596., 139., 33.), Link, Reset);
                }
                1 => self.controls(),
                2 => self.updates(),
                3 => self.about(),
                4 => self.backups(),
                _ => self.packs(),
            }
            set!(doc,scrollPoint:Point::new(0.,y.min(height-656.)))
        }
        if previous != page
            && yes!(p, isVisible)
            && !yes!(workspace(), accessibilityDisplayShouldReduceMotion)
        {
            animate(
                self.body.get(),
                "transform.translation.y",
                "RustypePage",
                -6.,
                0.,
                0.135,
                0.,
            )
        }
    }
    fn packs(&self) {
        let p = self.body.get();
        panel(p, 0., 79., 546., 138., surface(), 10., border());
        line(
            p,
            "Paste a public GitHub repository link. Only install packs from authors you trust.",
            18.,
            96.,
            510.,
            52.,
            14.,
            false,
            detail(),
        );
        self.command(
            if self.fetching.get() {
                "Downloading…"
            } else {
                "Add from GitHub"
            },
            rect(18., 159., 200., 38.),
            Primary,
            AddPack,
        );
        for (i, pack) in languages::installed().iter().enumerate() {
            let y = 229. + 76. * i as f64;
            card(
                p,
                y,
                68.,
                pack.name,
                "Use alongside Chinese and English.",
                370.,
            );
            self.command(
                "Remove",
                rect(404., y + 16., 119., 36.),
                Plain,
                RemovePack(pack.id.into()),
            );
        }
    }
    fn backups(&self) {
        let p = self.body.get();
        for i in 0..2 {
            let y = 79. + 76. * i as f64;
            card(
                p,
                y,
                68.,
                if i == 0 {
                    "Personal dictionary"
                } else {
                    "Preferences"
                },
                if i == 0 {
                    "Merge learned words and usage counts."
                } else {
                    "Appearance, language and typing options."
                },
                305.,
            );
            self.command(
                "Import",
                rect(332., y + 16., 94., 36.),
                Plain,
                Backup(2 * i + 1),
            );
            self.command(
                "Export",
                rect(435., y + 16., 94., 36.),
                Plain,
                Backup(2 * i),
            );
        }
        panel(p, 0., 241., 546., 174., surface(), 10., border());
        line(
            p,
            "Keep your backup private",
            18.,
            259.,
            510.,
            24.,
            15.,
            true,
            ink(),
        );
        line(
            p,
            "Files are readable text. Save them in a private folder. Rustype does not upload them.",
            18.,
            292.,
            510.,
            46.,
            13.,
            false,
            detail(),
        );
        line(
            p,
            "Windows and Mac share the same format. Shortcuts, update settings and system keyboards stay unchanged.",
            18.,
            344.,
            510.,
            55.,
            13.,
            false,
            detail(),
        );
    }
    fn updates(&self) {
        let p = self.body.get();
        let busy = self.busy.get();
        let failure = self.failure.get();
        let size = self.expected.borrow().as_ref().map(|v| v.size);
        let (icon, c) = if failure {
            (
                "exclamationmark.triangle",
                obj!(class!(NSColor), systemOrangeColor),
            )
        } else if self.success.get() {
            ("checkmark", obj!(class!(NSColor), systemGreenColor))
        } else if size.is_some() {
            ("arrow.down", action())
        } else {
            ("arrow.triangle.2.circlepath", action())
        };
        panel(p, 0., 79., 546., 172., surface(), 11., border());
        panel(p, 20., 101., 42., 42., alpha(c, 0.11), 21., NIL);
        symbol(p, icon, rect(32., 113., 18., 18.), c);
        line(
            p,
            "Rustype Chinese Pinyin",
            76.,
            99.,
            448.,
            25.,
            18.,
            true,
            ink(),
        );
        line(p, "macOS", 76., 125., 448., 18., 13., false, detail());
        let status = self.status.borrow();
        line(
            p,
            if status.is_empty() {
                "Ready to check for updates."
            } else {
                &status
            },
            20.,
            153.,
            510.,
            43.,
            13.,
            false,
            ink(),
        );
        line(
            p,
            &format!("{}    {}", tr("Installed version"), installed_version()),
            20.,
            207.,
            236.,
            21.,
            13.,
            false,
            detail(),
        );
        if let Some(length) = size.filter(|_| busy) {
            let bar = new!(NSProgressIndicator,initWithFrame:rect(247.,208.,272.,16.));
            set!(bar,setIndeterminate:NO);
            set!(bar,setMinValue:0f64);
            set!(bar,setMaxValue:length as f64);
            set!(bar,setDoubleValue:self.received());
            set!(p,addSubview:bar);
            self.progress.set(bar)
        } else {
            let title = if size.is_some() {
                "Install update"
            } else if failure {
                "Retry"
            } else {
                "Check for updates"
            };
            set!(self.command(title,rect(332.,195.,195.,38.),Primary,Update),setEnabled:Bool::new(!busy));
        }
        self.toggle(
            267.,
            68.,
            "Automatic updates",
            "Check every 15 minutes and install signed releases.",
            "Automatic",
        );
        if !busy && !processes().is_empty() {
            card(
                p,
                343.,
                72.,
                "Reload input method",
                "Typing updates apply automatically after a pause.",
                505.,
            );
            self.command(
                "Reload input method",
                rect(347., 348., 182., 29.),
                Link,
                Reload,
            );
        }
        line(
            p,
            "Updates are verified before the macOS installer opens.",
            6.,
            435.,
            520.,
            44.,
            13.,
            false,
            detail(),
        );
    }
    fn about(&self) {
        let p = self.body.get();
        panel(p, 0., 79., 546., 82., surface(), 12., border());
        mark(p, 18., 96., 48.);
        line(
            p,
            "Rustype Chinese Pinyin",
            81.,
            98.,
            366.,
            25.,
            18.,
            true,
            ink(),
        );
        line(
            p,
            "Made with Love by V-技术  ·  GPLv3",
            81.,
            126.,
            360.,
            23.,
            13.,
            false,
            detail(),
        );
        panel(p, 445., 105., 81., 30., alpha(action(), 0.1), 6., NIL);
        set!(line(p,&format!("v{}",installed_version()),445.,112.,81.,20.,13.,true,action()),setAlignment:CENTER);
        line(p, "Privacy policy", 0., 185., 500., 25., 18., true, ink());
        panel(p, 0., 220., 546., 300., surface(), 12., border());
        for (title, y) in [
            ("Typing and translation", 237.),
            ("Local learning", 319.),
            ("Update checks", 427.),
        ] {
            line(p, title, 18., y, 510., 22., 14., true, ink());
        }
        line(
            p,
            "Suggestions and translations run on this device. Rustype skips fields marked as protected. It sends no typing data or usage analytics.",
            18.,
            261.,
            510.,
            55.,
            13.,
            false,
            detail(),
        );
        line(
            p,
            "To rank suggestions, Rustype saves confirmed Chinese choices, their Pinyin and usage on this device. Uninstalling keeps this history.",
            18.,
            343.,
            510.,
            53.,
            13.,
            false,
            detail(),
        );
        line(
            p,
            "~/Library/Application Support/Rustype/choices.sqlite3",
            18.,
            392.,
            510.,
            21.,
            12.,
            false,
            detail(),
        );
        line(
            p,
            "By default, Rustype checks GitHub every 15 minutes. Download servers can see your IP address. Turn off automatic checks in Updates.",
            18.,
            451.,
            510.,
            57.,
            13.,
            false,
            detail(),
        );
        self.command(
            "View on GitHub",
            rect(0., 538., 144., 38.),
            Primary,
            Project,
        );
        self.command("Licenses", rect(155., 538., 136., 38.), Plain, Licenses);
        self.command("Quick setup", rect(302., 538., 131., 38.), Plain, Quick);
        set!(self.command("Uninstall",rect(444.,538.,102.,38.),Link,Uninstall),setEnabled:Bool::new(!self.busy.get() && !self.fetching.get()));
    }
    fn setup(&self) {
        let p = self.body.get();
        let i = self.step.get() as usize;
        let steps = if self.keyboards.borrow().is_empty() {
            3
        } else {
            4
        };
        let titles = [
            "Welcome to Rustype",
            "Typing",
            "Translations",
            "Other Pinyin keyboards",
        ];
        let hints = [
            if self.selected.get() {
                "Rustype is active. Try typing below."
            } else {
                "Choose your theme and Chinese output. You can change these later in Rustype Settings."
            },
            if multi() {
                "Space ends the word and returns to Pinyin."
            } else {
                "Space ends automatic English and returns to Pinyin."
            },
            "Look up words offline before pressing Space.",
            "Want to use only Rustype? Removing other keyboards is optional.",
        ];
        mark(p, 0., 26., 44.);
        line(p, titles[i], 58., 22., 370., 29., 22., true, ink());
        line(p, hints[i], 58., 52., 376., 38., 13., false, detail());
        panel(p, 433., 33., 53., 29., alpha(action(), 0.11), 6., NIL);
        set!(line(p,&format!("{} / {steps}",i+1),433.,39.,53.,20.,13.,true,action()),setAlignment:CENTER);
        if i < 3 {
            self.controls()
        }
        if i == 0 {
            if self.practice.get().is_null() {
                self.practice
                    .set(obj!(class!(NSTextField),textFieldWithString:ns("")))
            }
            let field = self.practice.get();
            set!(field,setFrame:rect(255.,412.,219.,24.));
            set!(field,setBordered:NO);
            set!(field,setDrawsBackground:NO);
            set!(field,setFont:font(16.,false));
            set!(field,setTextColor:ink());
            set!(field,setFocusRingType:1usize);
            set!(field,setAccessibilityLabel:label("Try nihao + Space → 你好"));
            panel(p, 244., 403., 242., 40., surface(), 8., action());
            line(
                p,
                "Try nihao + Space → 你好",
                2.,
                414.,
                238.,
                23.,
                13.,
                false,
                detail(),
            );
            set!(p,addSubview:field);
            if !self.selected.get() {
                line(
                    p,
                    "Choose Add Rustype to enable and select Rustype 全拼 for this account.",
                    2.,
                    450.,
                    481.,
                    42.,
                    12.,
                    false,
                    detail(),
                );
            }
        } else if i == 3 {
            let keyboards = self.keyboards.borrow();
            let sc = scroll(p, rect(0., 98., 486., 320.));
            let rows = panel(
                NIL,
                0.,
                0.,
                470.,
                (keyboards.len() as f64 * 64.).max(320.),
                paper(),
                0.,
                NIL,
            );
            for (i, (id, name)) in keyboards.iter().enumerate() {
                let removed = self.removed.borrow().contains(id);
                let y = i as f64 * 64.;
                card(
                    rows,
                    y,
                    58.,
                    name,
                    if removed {
                        "Removed from input menu"
                    } else {
                        ""
                    },
                    298.,
                );
                button(
                    rows,
                    self.owner,
                    if removed { "Add back" } else { "Remove" },
                    rect(335., y + 10., 120., 37.),
                    Plain,
                    false,
                    Keyboard(id.clone()),
                );
            }
            set!(sc,setDocumentView:rows);
            line(
                p,
                "You can add keyboards back in Keyboard Settings.",
                0.,
                430.,
                482.,
                38.,
                13.,
                false,
                detail(),
            );
        } else if i == 2 {
            if hover() > 0 {
                panel(p, 0., 232., 486., 174., side(), 10., border());
                line(
                    p,
                    "nihao     →     你好    nǐ hǎo    ·    hello / hi",
                    20.,
                    251.,
                    450.,
                    28.,
                    16.,
                    true,
                    ink(),
                );
                let example = if pause() {
                    "number     →     数字    ·    shù zì"
                } else {
                    "numbe → number     →     数字    ·    shù zì"
                };
                line(
                    p,
                    &converted(example, on("Traditional")),
                    20.,
                    291.,
                    450.,
                    28.,
                    16.,
                    true,
                    ink(),
                );
                let hint = match (pause(), multi()) {
                    (true, true) => {
                        "Pause on the highlighted word or a complete word to look it up offline."
                    }
                    (true, false) => {
                        "Pause on the highlighted word or a complete English word. Only dictionary matches appear."
                    }
                    (false, true) => "Hover over a suggestion to look it up offline.",
                    _ => {
                        "Hover over a Chinese or English suggestion. Only dictionary matches appear."
                    }
                };
                line(p, hint, 20., 336., 448., 59., 13., false, detail());
            } else {
                line(
                    p,
                    "You can turn translations back on in Typing.",
                    2.,
                    182.,
                    466.,
                    52.,
                    13.,
                    false,
                    detail(),
                );
            }
        }
        if i == 0 && !self.selected.get() {
            self.command("Add Rustype", rect(190., 494., 174., 37.), Plain, AddInput);
        }
        self.command(
            "Open Keyboard Settings",
            rect(0., 494., 181., 37.),
            Link,
            KeyboardSettings,
        );
        if i > 0 {
            self.command("Back", rect(298., 494., 88., 37.), Plain, Previous);
        }
        let more = i + 1 < steps;
        self.command(
            if more { "Next" } else { "Done" },
            rect(396., 494., 90., 37.),
            Primary,
            if more { Next } else { Done },
        );
    }
}
