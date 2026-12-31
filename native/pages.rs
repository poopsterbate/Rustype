//! Single source for the two native Settings panels. Platform adapters own
//! fonts, focus, window lifetimes, persistence and system-only controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Select(&'static [&'static str]),
    Switch,
    Step(i32, i32, i32),
    Color,
    Sample,
    Shortcut,
    Info,
}
#[derive(Clone, Copy)]
pub struct Row {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub kind: Kind,
}
pub const TABS: [&str; 5] = ["Appearance", "Typing", "Updates", "About", "Backup"];
pub const LANGUAGES: &[&str] = &["System", "English", "简体中文", "繁體中文", "Türkçe"];
pub const THEME: &[&str] = &["System", "Light", "Dark"];
pub const OUTPUT: &[&str] = &["简体  Simplified", "繁體  Traditional"];
pub const RANK_HINT: &str =
    "Ctrl + Shift + P to pin, D to demote or F to forget the highlighted Chinese candidate.";
pub const PACKS: &str = include_str!("../plugins/languages.tsv");
pub fn packs() -> impl Iterator<Item = (&'static str, &'static str)> {
    PACKS
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter(|(id, _)| id.len() == 2)
}
pub type Text = &'static str;
pub fn rows(
    page: i32,
    quick: bool,
    multi: bool,
    hover: i32,
    pause: bool,
    mut emit: impl FnMut(Row),
) {
    use Kind::*;
    let mut row = |key, label, hint, kind| {
        emit(Row {
            key,
            label,
            hint,
            kind,
        })
    };
    if page == 0 {
        row("Language", "Language", "", Select(LANGUAGES));
        if !quick {
            row("", "Preview", "", Sample)
        }
        row("Theme", "Theme", "", Select(THEME));
        row("Accent", "Accent color", "", Color);
        if quick {
            row("Traditional", "Chinese output", "", Select(OUTPUT))
        } else {
            row(
                "Scale",
                "Candidate size",
                if cfg!(windows) {
                    "Relative to the Windows font"
                } else {
                    "Relative to the macOS font"
                },
                Step(80, 180, 10),
            );
            row(
                "Spacing",
                "Character spacing",
                "",
                Select(&["Compact", "Regular", "Wide"]),
            );
        }
    }
    if page == 1 {
        if !quick {
            row("Traditional", "Chinese output", "", Select(OUTPUT));
            for (id, name) in packs() {
                row(id, name, "Use alongside Chinese and English.", Switch)
            }
        }
        row(
            "SwitchKey",
            if multi {
                "Switch typing language"
            } else {
                "Switch Chinese / English"
            },
            "Tap once to switch. Tap again to return.",
            Shortcut,
        );
        if !quick {
            row(
                "SwitchPopup",
                "Show language on switch",
                if multi {
                    "Show the language above the cursor."
                } else {
                    "Briefly show 中文 or English above the cursor."
                },
                Switch,
            );
            #[cfg(windows)]
            {
                row(
                    "ModeButton",
                    "Show extra 中 / 英 button",
                    "Left-click to switch. Right-click for Settings.",
                    Switch,
                );
                row(
                    "StickyShortcut",
                    "Disable five-Shift shortcut",
                    "Stops the Windows Sticky Keys prompt in all apps.",
                    Switch,
                );
            }
        }
        row(
            "AutoEnglish",
            if multi {
                "Automatic switching"
            } else {
                "Automatic English"
            },
            if multi {
                "Switch only for a recognized word."
            } else {
                "Switch only for a recognized English word."
            },
            Switch,
        );
        if !quick {
            row(
                "IdleSeconds",
                "Return to Pinyin after a pause",
                if multi {
                    "Keep your text. Space ends the word."
                } else {
                    "Keeps your English text. Space ends the word."
                },
                Step(0, 60, 1),
            );
        }
        row(
            "Completions",
            if multi {
                "Word suggestions"
            } else {
                "English suggestions"
            },
            if multi {
                "Press Tab for completions and spelling fixes."
            } else {
                "Tab accepts a completion, spelling or punctuation fix."
            },
            Switch,
        );
        row(
            "SuggestionDelayMs",
            if multi {
                "Word suggestion delay"
            } else {
                "English suggestion delay"
            },
            "Set to 0 ms for immediate suggestions.",
            Step(0, 1000, 50),
        );
        row(
            "Emoji",
            "Emoji suggestions",
            "Show matching emoji alongside words.",
            Switch,
        );
    }
    if (page == 1 && !quick) || (page == 2 && quick) {
        row(
            "Translations",
            "Translations",
            "",
            Select(&["Off", "Hover only", "On pause"]),
        );
        if hover != 0 {
            row(
                "HoverMs",
                "Translation delay",
                if pause {
                    "Pause on a word or hover over a suggestion."
                } else {
                    "Move the pointer over a suggestion and wait."
                },
                Step(100, 2000, 100),
            );
        }
        if !quick {
            row("", "Candidate shortcuts", RANK_HINT, Info)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switches_and_bounds() {
        for multi in [false, true] {
            let mut seen = Vec::new();
            rows(1, false, multi, 700, true, |r| seen.push(r));
            assert!(
                seen.iter()
                    .any(|r| r.key == "SuggestionDelayMs" && r.kind == Kind::Step(0, 1000, 50))
            );
            assert!(seen.iter().any(|r| r.kind == Kind::Info));
            rows(2, true, multi, 0, false, |r| assert_ne!(r.key, "HoverMs"));
        }
    }
}
