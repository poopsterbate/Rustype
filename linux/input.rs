//! Keep English corrections in the IBus preedit. No surrounding text reads,
//! synthetic backspaces or deleting earlier text from a different application.
use crate::engine::{Action, Commit, Engine, PAGE, Preference, View};

// IBus key values follow the X keysyms, including on Wayland.
pub const RELEASE: u32 = 1 << 30;
const SHIFT: u32 = 1;
const CTRL: u32 = 4;
const SHORTCUTS: u32 = CTRL | (1 << 3) | (1 << 6) | (1 << 7) | (7 << 26);
const ESC: u32 = 0xff1b;
const BACK: u32 = 0xff08;
const TAB: u32 = 0xff09;
pub const LEFT: u32 = 0xff51;
pub const RIGHT: u32 = 0xff53;
pub const PREVIOUS: u32 = 0xff55;
pub const NEXT: u32 = 0xff56;

#[derive(Default)]
pub(super) struct Input {
    pub engine: Engine,
    pub manual: bool,
    pub protected: bool,
    shift: Option<u32>,
    latin: String,
}

#[derive(Default)]
pub(super) struct Event {
    pub handled: bool,
    pub redraw: bool,
    pub commit: Option<Commit>,
    pub mode_changed: bool,
}

impl Event {
    fn draw() -> Self {
        Self {
            handled: true,
            redraw: true,
            ..Self::default()
        }
    }
    fn commit(c: Commit) -> Self {
        Self {
            commit: Some(c),
            ..Self::draw()
        }
    }
}

impl Input {
    pub fn busy(&self) -> bool {
        self.engine.active() || self.latin() || self.shift.is_some()
    }

    pub fn reset(&mut self) {
        self.engine.reset();
        self.shift = None;
        self.latin.clear();
    }

    pub fn content_type(&mut self, purpose: u32, hints: u32) {
        // Password, PIN and private input hints must bypass all processing.
        let protected = matches!(purpose, 8 | 9) || hints & (1 << 11) != 0;
        if protected != self.protected {
            self.reset();
            self.protected = protected;
        }
    }

    pub fn latin(&self) -> bool {
        !self.latin.is_empty()
    }

    pub fn view(&self) -> Option<View> {
        if self.protected || !(self.engine.active() || self.latin()) {
            return None;
        }
        let mut view = self.engine.view();
        if self.latin() {
            view.reading.clone_from(&self.latin);
        }
        Some(view)
    }

    fn refresh_latin(&mut self) -> Event {
        self.engine.reset();
        if self.latin() {
            self.engine.english = Some(self.engine.suggest_word(
                &self.latin,
                !self.engine.hide_completions,
                !self.engine.hide_emoji,
            ));
        }
        Event::draw()
    }

    pub fn flush_latin(&mut self) -> Event {
        if !self.latin() {
            return Event::default();
        }
        let text = std::mem::take(&mut self.latin);
        self.reset();
        Event::commit(Commit::plain(text, false))
    }

    fn action(&mut self, action: Action) -> Event {
        let Some(commit) = self.engine.handle(action) else {
            return Event::draw();
        };
        if commit.literal && !self.engine.pinyin_only {
            self.latin = commit.text;
            return self.refresh_latin();
        }
        self.reset();
        Event::commit(commit)
    }

    pub fn toggle(&mut self) -> Event {
        if self.protected {
            return Event::default();
        }
        // Shift ends a temporary English word in one tap.
        let manual = !self.manual && !self.latin();
        let mut result = if self.latin() {
            self.flush_latin()
        } else if self.engine.active() {
            self.action(Action::Literal)
        } else {
            Event::draw()
        };
        self.manual = manual;
        result.mode_changed = true;
        result
    }

    pub fn choose(&mut self, slot: usize) -> Event {
        if self.protected || slot >= PAGE {
            return Event::default();
        }
        if self.latin() {
            let Some(text) = self
                .engine
                .english
                .as_ref()
                .and_then(|w| w.items.get(slot))
                .cloned()
            else {
                return Event::default();
            };
            self.reset();
            Event::commit(Commit::plain(text, false))
        } else if self.engine.active() {
            self.action(Action::Choose(slot))
        } else {
            Event::default()
        }
    }

    pub fn key(&mut self, key: u32, state: u32) -> Event {
        if self.protected {
            return Event::default();
        }
        let shift = matches!(key, 0xffe1 | 0xffe2);
        if state & RELEASE != 0 {
            if shift && self.shift.take() == Some(key) && state & SHORTCUTS == 0 {
                return self.toggle();
            }
            return Event::default();
        }
        self.shift = None;
        if state & SHORTCUTS != 0 {
            if state & (SHORTCUTS | SHIFT) == CTRL | SHIFT && self.engine.editable() {
                let pref = match key {
                    80 | 112 => Preference::Pin,
                    68 | 100 => Preference::Demote,
                    70 | 102 => Preference::Forget,
                    _ => return Event::default(),
                };
                return self.action(Action::Customize(pref));
            }
            return Event::default();
        }
        if shift {
            self.shift = Some(key);
            return Event::default();
        }
        if (0xffe0..=0xffee).contains(&key) {
            return Event::default();
        }
        let ch = match key {
            0x20..=0x7e | 0xa0..=0xff => char::from_u32(key),
            0x0100_0000..=0x0110_ffff => char::from_u32(key & 0x00ff_ffff),
            _ => None,
        };
        if self.latin() {
            match key {
                BACK => {
                    self.latin.pop();
                    return self.refresh_latin();
                }
                ESC => {
                    self.reset();
                    return Event::draw();
                }
                TAB if self.engine.english.as_ref().is_some_and(|w| w.visible()) => {
                    return self.choose(0);
                }
                49..=50
                    if self
                        .engine
                        .english
                        .as_ref()
                        .is_some_and(|w| w.symbol.is_some()) =>
                {
                    return self.choose((key - 49) as usize);
                }
                _ => {}
            }
        }
        if let Some(c) = ch {
            let letter = c.is_ascii_alphabetic();
            let extra = !letter && self.engine.packs.iter().any(|p| p.accepts(c));
            if (letter || extra)
                && (self.manual || self.latin() || (extra && !self.engine.active()))
            {
                self.latin.push(c);
                if self.latin.len() > 80 {
                    return self.flush_latin();
                }
                return self.refresh_latin();
            }
        }
        if self.latin() {
            if let Some(c) = ch {
                self.latin.push(c);
                return self.flush_latin();
            }
            return Event {
                handled: false,
                ..self.flush_latin()
            };
        }
        if self.manual {
            return Event::default();
        }
        if let Some(c) = ch.filter(|c| c.is_ascii_alphabetic()) {
            return self.action(Action::Letter(c));
        }
        let active = self.engine.active();
        if active {
            if (49..=53).contains(&key) {
                return self.choose((key - 49) as usize);
            }
            let action = match key {
                BACK => Some(Action::Back),
                ESC => Some(Action::Cancel),
                TAB => Some(Action::Singles),
                0xff0d | 0xff8d => Some(Action::Literal),
                32 => Some(Action::Accept),
                39 => Some(Action::Separator),
                LEFT | 0xff52 => Some(Action::Left),
                RIGHT | 0xff54 => Some(Action::Right),
                PREVIOUS | 45 => Some(Action::Previous),
                NEXT | 61 => Some(Action::Next),
                _ => None,
            };
            if let Some(a) = action {
                return self.action(a);
            }
        }
        if let Some(c) = ch {
            let punct = match c {
                ',' => '，',
                '.' => '。',
                '!' => '！',
                '?' => '？',
                ':' => '：',
                ';' => '；',
                '(' => '（',
                ')' => '）',
                '[' => '【',
                ']' => '】',
                '<' => '《',
                '>' => '》',
                '\\' => '、',
                _ if active => c,
                _ => return Event::default(),
            };
            return self.action(Action::Punct(punct));
        }
        Event::default()
    }
}
