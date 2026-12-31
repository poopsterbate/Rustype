use crate::{
    dictionary::{self, Choice},
    english::Word,
    history::History,
    resources::Resources,
};

pub const PAGE: usize = 5;
const MAX: usize = 63;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preference {
    Pin,
    Demote,
    Forget,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Customize(Preference),
    Letter(char),
    Separator,
    Back,
    Cancel,
    Choose(usize),
    Accept,
    Previous,
    Next,
    Left,
    Right,
    Singles,
    Literal,
    Punct(char),
}

#[derive(Default)]
pub struct Engine {
    pub(crate) resources: Resources,
    recent: crate::recent::Recent,
    code: String,
    original: String,
    required: u64,
    picked: Vec<Choice>,
    /// Loaded candidates. Use all_choices() to inspect pages beyond the visible one.
    pub choices: Vec<Choice>,
    pub cursor: usize,
    pub english: Option<Word>,
    // Non-Pinyin input that is not yet a dictionary word stays editable.
    unresolved: Option<View>,
    pub(crate) pinyin_only: bool,
    pub(crate) manual_english: bool,
    pub(crate) packs: crate::packs::Active,
    pub traditional: bool,
    pub(crate) hide_completions: bool,
    pub(crate) hide_emoji: bool,
    pub(crate) translate_words: bool,
    pub(crate) history: Option<History>,
}

#[derive(Clone)]
pub struct Commit {
    pub text: String,
    pub literal: bool,
    pub replace: Option<String>,
    code: String,
    parts: Vec<Choice>,
}

impl Commit {
    pub(crate) fn plain(text: String, literal: bool) -> Self {
        Self {
            text,
            literal,
            replace: None,
            code: String::new(),
            parts: Vec::new(),
        }
    }
}

#[derive(Clone)]
#[cfg_attr(test, derive(PartialEq, Debug))]
pub struct View {
    pub reading: String,
    pub hint: String,
    pub items: Vec<String>,
    pub selected: usize,
    pub page: usize,
    pub pages: usize,
    pub english: bool,
}

fn mask(n: usize) -> u64 {
    u64::MAX >> (63 - n)
}

// Find an exact cover of the spelling. Edges are whole dictionary words.
// Each boundary written by the user is mandatory. The cost favors common
// words over accidental chains of characters with very short syllables.
#[derive(Clone, Copy)]
struct PathStep<'a> {
    cost: f64,
    ends: u64,
    word: &'a [u8],
    next: usize,
}

fn paths<'a>(
    resources: &'a Resources,
    code: &str,
    required: u64,
    spans: &[u64; 64],
) -> [Option<PathStep<'a>>; MAX + 1] {
    let n = code.len();
    let mut best = [None; MAX + 1];
    best[n] = Some(PathStep {
        cost: 0.,
        ends: 0,
        word: &[],
        next: n,
    });
    if spans[0] & (1 << n) == 0 {
        return best;
    }
    for i in (0..n).rev() {
        if spans[i] & (1 << n) == 0 {
            continue;
        }
        let mut ends_at = spans[i];
        while ends_at != 0 {
            let j = 63 - ends_at.leading_zeros() as usize;
            ends_at ^= 1 << j;
            let Some(tail) = best[j] else { continue };
            let need = ((required & mask(j)) >> i) & !1;
            let Some((word, ends, w, _, false)) =
                dictionary::tokens(resources, &code[i..j], need).next()
            else {
                continue;
            };
            let cost =
                tail.cost + if ends.count_ones() == 1 { 23. } else { 18. } - (w.max(1) as f64).ln();
            if best[i].is_none_or(|step| cost < step.cost) {
                best[i] = Some(PathStep {
                    cost,
                    ends: ends | (tail.ends << (j - i)),
                    word,
                    next: j,
                });
            }
        }
    }
    best
}

// Extend only the last syllable. Earlier letters and explicit apostrophes
// must match exactly. This never substitutes, drops or swaps sounds.
fn predictions(
    resources: &Resources,
    code: &str,
    required: u64,
    history: Option<&History>,
    valid: u64,
) -> Vec<Choice> {
    let n = code.len();
    if required & (1 << n) != 0 || n == MAX {
        return Vec::new();
    }
    let mut result = history
        .and_then(|h| h.predict(code, required).ok())
        .unwrap_or_default();
    // Retain only the visible completion pages, even for a common
    // initial with many possible final syllables.
    let mut ranked = Vec::with_capacity(3 * PAGE);
    let mut key = String::with_capacity(n + 5);
    for start in n.saturating_sub(5)..n {
        if required & !mask(start) != 0 || valid & (1 << start) == 0 {
            continue;
        }
        let partial = &code[start..];
        let boundary = if start == 0 { 0 } else { 1 << start };
        for syllable in dictionary::starting_with(partial).filter(|s| s.len() > partial.len()) {
            key.clear();
            key.push_str(&code[..start]);
            key.push_str(syllable);
            if key.len() > MAX {
                continue;
            }
            let end = 1u64 << key.len();
            for (text, ends, freq) in dictionary::matches(resources, &key, required | boundary)
                .filter(|(_, ends, _)| ends & !mask(start) == end)
                .take(PAGE)
            {
                // Complete greetings are useful as standalone suggestions.
                // The source corpus favors unfinished fragments like 你还.
                let weight = if text == "你好" {
                    freq.saturating_mul(2)
                } else {
                    freq
                };
                let rank = std::cmp::Reverse(weight);
                let place = ranked
                    .partition_point(|(w, k, t, b)| (*w, k, t, *b) <= (rank, &key, &text, ends));
                if place < 3 * PAGE {
                    let item = (rank, key.clone(), text, ends);
                    if ranked.len() == 3 * PAGE {
                        ranked.pop();
                    }
                    ranked.insert(place, item);
                }
            }
        }
    }
    result.extend(
        ranked
            .into_iter()
            .take(3 * PAGE)
            .map(|(_, key, text, ends)| Choice {
                text,
                ends,
                prediction: Some(key),
            }),
    );
    result
}

// Try one omitted final g only at a genuine syllable boundary. Keep the
// typed reading editable and never reinterpret the g as the next initial.
fn missing_g(resources: &Resources, code: &str, required: u64, mut floor: u32) -> Option<Choice> {
    if !(4..MAX).contains(&code.len()) || !code.contains('n') {
        return None;
    }
    let mut best = None;
    let mut key = String::with_capacity(code.len() + 1);
    for (i, pair) in code.as_bytes().windows(2).enumerate() {
        if !matches!(pair, b"an" | b"en" | b"in") {
            continue;
        }
        let pos = i + 2;
        key.clear();
        key.push_str(&code[..pos]);
        key.push('g');
        key.push_str(&code[pos..]);
        let before = mask(pos - 1);
        let need = (required & before) | ((required & !before) << 1) | (1 << (pos + 1));
        if let Some((text, ends, weight)) = dictionary::matches(resources, &key, need).next()
            && ends.count_ones() >= 2
            && ends & (1 << pos) == 0
            && weight > floor
        {
            floor = weight;
            best = Some(Choice {
                text,
                ends,
                prediction: Some(key.clone()),
            });
        }
    }
    best
}

fn spaced(key: &str, ends: u64) -> String {
    let mut out = String::new();
    for (i, ch) in key.chars().enumerate() {
        if i > 0 && ends & (1 << i) != 0 {
            out.push(' ');
        }
        out.push(ch);
    }
    out
}

fn lookup(
    resources: &Resources,
    code: &str,
    required: u64,
    history: Option<&History>,
    list: &mut Vec<Choice>,
    expand: bool,
) -> (bool, usize) {
    list.clear();
    if code.is_empty() {
        return (false, 0);
    }
    let alphabet = resources.symbols();
    let mut deferred = 0;
    let mut seen = [0u64; 432];
    let mut prefix_only = true;
    // Use one short read snapshot for the entire candidate list. Reopening
    // the WAL for every prefix is costly and can mix different revisions.
    let snapshot = history.and_then(|h| h.snapshot().ok());
    let learned_limit = if snapshot.is_some() {
        history.map_or(0, |h| h.prefix_bound(code))
    } else {
        code.len()
    };
    let mut demoted = Vec::new();
    let spans = dictionary::spans(code, required);
    let best = paths(resources, code, required, &spans);
    // Most dictionary hits are distinct. Don't allocate a second copy of
    // each candidate just to check membership. This tiny filter has no
    // false negatives, and collisions go through an exact text comparison.
    let mut filter = [0u64; 16];
    let mut unique = |text: &str, shown: &[Choice], lower: &[Choice]| {
        // A compact bitmap counts single Han characters exactly, including
        // pins and demotions, without allocating strings for later pages.
        if text.len() == 3
            && let Some(ch @ '㐀'..='鿿') = text.chars().next()
        {
            let index = ch as usize - 0x3400;
            let slot = &mut seen[index / 64];
            let bit = 1u64 << (index % 64);
            let new = *slot & bit == 0;
            *slot |= bit;
            return new;
        }
        let tag = text
            .bytes()
            .fold(0usize, |h, b| h.wrapping_mul(31).wrapping_add(b as usize));
        let slot = &mut filter[(tag >> 6) & 15];
        let bit = 1u64 << (tag & 63);
        if *slot & bit != 0 && shown.iter().chain(lower).any(|c| c.text == text) {
            return false;
        }
        *slot |= bit;
        true
    };
    // Show normal syllable boundaries first. For example, chuang|jie
    // must come before a possible but unlikely chuang|ji|e split.
    let preferred = best[0].map_or(0, |word| word.ends);
    let aligned = |len: &usize| preferred & (1 << *len) != 0;
    let lengths = (1..=code.len()).rev();
    for len in lengths
        .clone()
        .filter(aligned)
        .chain(lengths.filter(|n| !aligned(n)))
    {
        if best[0].is_some() && best[len].is_none() {
            continue;
        }
        if len != code.len() && len > learned_limit && spans[0] & (1 << len) == 0 {
            continue;
        }
        let key = &code[..len];
        let need = required & mask(len);
        let mut raw = dictionary::tokens(resources, key, need)
            .take_while(|v| !v.4)
            .peekable();
        let exact = len == code.len();
        if !exact && raw.peek().is_none() && history.is_none() {
            continue;
        }
        if len <= learned_limit
            && let Some(h) = history
            && let Ok(learned) = h.ranked(key, need)
        {
            for (choice, lower) in learned {
                if unique(&choice.text, list, &demoted) {
                    if lower {
                        demoted.push(choice)
                    } else {
                        list.push(choice)
                    }
                }
            }
        }
        if exact && best[0].is_some() && list.len() < PAGE {
            let floor = raw.peek().map_or(0, |entry| entry.2);
            if let Some(word) = missing_g(resources, code, required, floor)
                && unique(&word.text, list, &demoted)
            {
                // Exact readings and personal selections retain first place.
                if let Some((text, ends)) = raw
                    .peek()
                    .map(|v| (dictionary::written(alphabet, v.0), v.1))
                    && text != word.text
                    && unique(&text, list, &demoted)
                {
                    list.push(Choice {
                        text,
                        ends,
                        prediction: None,
                    });
                }
                list.push(word);
            }
        }
        if exact && raw.peek().is_none() && list.is_empty() {
            prefix_only = false;
            for word in predictions(resources, code, required, history, spans[0] | 1) {
                if unique(&word.text, list, &demoted) {
                    list.push(word)
                }
            }
        }
        // Offer a sentence when there is no single dictionary entry.
        // Don't fabricate a two-character name from two unrelated syllables.
        if exact
            && raw.peek().is_none()
            && let Some(sentence) = best[0]
            && sentence.ends.count_ones() >= 3
        {
            let valid = best.iter().enumerate().fold(0u64, |mask, (i, entry)| {
                mask | (u64::from(entry.is_some()) << i)
            });
            for choice in crate::sentence::rank(resources, code, required, valid, &spans) {
                if unique(&choice.text, list, &demoted) {
                    list.push(choice);
                }
            }
            if list.len() < 3 {
                let mut text = String::with_capacity(sentence.ends.count_ones() as usize * 3);
                let mut part = sentence;
                while !part.word.is_empty() {
                    dictionary::append(resources.symbols(), part.word, &mut text);
                    part = best[part.next].unwrap();
                }
                if unique(&text, list, &demoted) {
                    list.push(Choice {
                        text,
                        ends: sentence.ends,
                        prediction: None,
                    });
                }
            }
        }
        for (ids, ends, _, _, _) in raw {
            if !expand && ids.len() == 2 && list.len() >= PAGE {
                let ch = dictionary::single(alphabet, ids);
                if matches!(ch, '㐀'..='鿿') {
                    deferred += usize::from(unique(ch.encode_utf8(&mut [0; 4]), list, &demoted));
                    continue;
                }
            }
            let text = dictionary::written(alphabet, ids);
            if unique(&text, list, &demoted) {
                list.push(Choice {
                    text,
                    ends,
                    prediction: None,
                })
            }
        }
    }
    let at = list.len().min(PAGE - 1);
    list.splice(at..at, demoted);
    if deferred != 0 {
        deferred += list.len() - PAGE;
        list.truncate(PAGE);
    }
    (prefix_only, deferred)
}

impl Engine {
    pub(crate) fn editable(&self) -> bool {
        self.history.is_some()
            && self.english.is_none()
            && self.unresolved.is_none()
            && self.choices.get(self.cursor).is_some_and(|c| {
                c.prediction.is_none()
                    && !c.text.is_ascii()
                    && !crate::emoji::is_symbol(&c.text)
                    && c.text.chars().count() == c.ends.count_ones() as usize
            })
    }
    fn customize(&mut self, op: Preference) {
        if !self.editable() {
            return;
        }
        let c = &self.choices[self.cursor];
        let start = self.consumed();
        let Some(key) = self.code.get(start..start + c.len()) else {
            return;
        };
        if self
            .history
            .as_mut()
            .is_some_and(|h| h.customize(key, c, op).is_ok())
        {
            self.recent.changed(key);
            self.refresh(false);
        }
    }
    // Only convert displayed candidates and committed text. Ranking,
    // Pinyin boundaries, emoji aliases and learning stay in dictionary form.
    fn output(&self, text: String) -> String {
        #[cfg(windows)]
        if self.traditional && !text.is_ascii() && text.chars().any(|ch| matches!(ch, '㐀'..='鿿'))
        {
            use windows_sys::{
                Win32::Globalization::{LCMAP_TRADITIONAL_CHINESE, LCMapStringEx},
                core::w,
            };
            let input: Vec<_> = text.encode_utf16().collect();
            let mut out = vec![0u16; input.len() * 2];
            let count = unsafe {
                LCMapStringEx(
                    w!("zh-CN"),
                    LCMAP_TRADITIONAL_CHINESE,
                    input.as_ptr(),
                    input.len() as i32,
                    out.as_mut_ptr(),
                    out.len() as i32,
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    0,
                )
            };
            if count > 0
                && let Ok(mapped) = String::from_utf16(&out[..count as usize])
            {
                return mapped;
            }
        }
        text
    }
    pub fn local() -> Self {
        Self {
            history: History::local(),
            ..Self::default()
        }
    }
    pub fn active(&self) -> bool {
        !self.code.is_empty()
    }
    #[cfg(windows)]
    pub(crate) fn delay_suggestions(&self) -> bool {
        self.english.as_ref().is_some_and(Word::visible)
            || self.unresolved.as_ref().is_some_and(|v| v.english)
    }
    pub fn reset(&mut self) {
        self.recent.clear_current();
        self.english = None;
        self.unresolved = None;
        self.code.clear();
        self.original.clear();
        self.required = 0;
        self.picked.clear();
        self.choices.clear();
        self.cursor = 0;
    }
    fn consumed(&self) -> usize {
        self.picked.iter().map(Choice::len).sum()
    }
    fn literal(&self) -> Commit {
        let mut text: String = self.picked.iter().map(|c| c.text.as_str()).collect();
        for (i, c) in self.original.bytes().enumerate().skip(self.consumed()) {
            text.push(c as char);
            if self.required & (1 << (i + 1)) != 0 {
                text.push('\'')
            }
        }
        Commit::plain(self.output(text), true)
    }
    fn refresh(&mut self, expand: bool) {
        self.recent.clear_current();
        let start = self.consumed();
        self.cursor = 0;
        (self.recent.prefix_only, self.recent.deferred) = lookup(
            &self.resources,
            &self.code[start..],
            (self.required >> start) & !1,
            self.history
                .as_ref()
                .filter(|h| h.relevant(&self.code[start..])),
            &mut self.choices,
            expand,
        );
        if !self.hide_emoji && start == 0 && !self.choices.is_empty() {
            // Only completed words qualify. A partial syllable or an emoji
            // for just the first character must not crowd out the full word.
            let found = self
                .choices
                .iter()
                .take(PAGE - 1)
                .enumerate()
                .find_map(|(i, c)| {
                    if c.prediction.is_some() || c.len() != self.code.len() {
                        return None;
                    }
                    crate::emoji::lookup(&c.text).map(|symbol| (i + 1, symbol, c.ends))
                });
            if let Some((slot, symbol, ends)) = found {
                self.choices.insert(
                    slot,
                    Choice {
                        text: symbol.into(),
                        ends,
                        prediction: None,
                    },
                );
                return;
            }
            // A few English names (sun, moon, panda...) also parse as
            // Pinyin. Offer the pair together after the Chinese choices.
            if !self.pinyin_only
                && self.required == 0
                && let Some(symbol) = crate::emoji::lookup(&self.code)
            {
                let slot = self.choices.len().min(PAGE - 2);
                for (i, text) in [self.original.clone(), symbol.to_owned()]
                    .into_iter()
                    .enumerate()
                {
                    self.choices.insert(
                        slot + i,
                        Choice {
                            text,
                            ends: 1 << self.code.len(),
                            prediction: None,
                        },
                    );
                }
                return;
            }
        }
        // "hel" and "wor" still have possible Pinyin endings. Keep the
        // leading Chinese choices and offer explicit English completions
        // only when the Pinyin is incomplete, never for "shi" or "nihao".
        if !self.pinyin_only
            && !self.hide_completions
            && start == 0
            && self.required == 0
            && (3..=6).contains(&self.code.len())
            && self.choices.len() >= 3
            && !dictionary::possible(&self.code, 1 << self.code.len())
        {
            for (slot, text) in crate::english::common(&self.code, &self.original).enumerate() {
                self.choices.insert(
                    3 + slot,
                    Choice {
                        ends: 1 << text.len(),
                        prediction: Some(text.to_ascii_lowercase()),
                        text,
                    },
                );
            }
        }
    }

    fn pronunciation(&self, choice: &Choice, key: &str) -> Option<String> {
        if !choice
            .text
            .starts_with(|c: char| ('\u{3400}'..='\u{9fff}').contains(&c))
        {
            return None;
        }
        if let Some(reading) = self.resources.reference(&choice.text, key) {
            return Some(reading);
        }
        let syllables = spaced(key, choice.ends);
        // For a new name or a learned phrase, follow the candidate's actual
        // syllable boundaries. Never invent a translation by joining glosses.
        let mut result = String::new();
        let mut chars = choice.text.chars();
        for syllable in syllables.split_whitespace() {
            let c = chars.next()?;
            if !result.is_empty() {
                result.push(' ')
            }
            let entry = self
                .resources
                .reference(c.encode_utf8(&mut [0; 4]), syllable);
            result.push_str(entry.as_deref().unwrap_or(syllable));
        }
        (chars.next().is_none() && !result.is_empty()).then_some(result)
    }

    fn spelling<'a>(&'a self, choice: &'a Choice) -> Option<&'a str> {
        let start = self.consumed();
        choice
            .prediction
            .as_deref()
            .or_else(|| self.code.get(start..start + choice.len()))
    }

    // A completed word has no selection. Its definition must never capture Tab or Space.
    pub fn quiet_word(&self) -> Option<&str> {
        let w = self.english.as_ref()?;
        (!w.visible()
            && w.prefix.len() >= 2
            && w.prefix
                .chars()
                .all(|c| c.is_ascii_alphabetic() || self.packs.iter().any(|p| p.accepts(c))))
        .then_some(w.prefix.as_str())
    }
    // Look up a meaning only after a pause or hover.
    pub fn translation(&self, slot: usize) -> Option<String> {
        self.translations(slot)?.into_iter().next()
    }
    pub fn translations(&self, slot: usize) -> Option<Vec<String>> {
        if slot >= PAGE {
            return None;
        }
        let choice = self.choices.get(self.cursor / PAGE * PAGE + slot);
        let word: &str = if let Some(w) = &self.english {
            if slot == 0 && !w.visible() {
                self.quiet_word()?
            } else {
                w.items.get(slot)?
            }
        } else if let Some(view) = &self.unresolved {
            view.items.get(slot)?
        } else {
            &choice?.text
        };
        let mut results = Vec::new();
        for pack in self.packs.iter() {
            if let Some(extra) = pack.translations(word, |s| self.output(s)) {
                for line in extra {
                    if !results.contains(&line) {
                        results.push(line);
                    }
                }
            }
        }
        if word.is_ascii() {
            self.resources
                .visit(&word.to_ascii_lowercase(), "", |reading, zh| {
                    let value = format!("{}   ·   {reading}", self.output(zh.to_owned()));
                    if !results.contains(&value) {
                        results.push(value);
                    }
                    true
                });
        } else if let Some(key) = choice.and_then(|c| self.spelling(c)) {
            self.resources.visit(word, key, |reading, meaning| {
                if meaning != "-" {
                    results.push(format!("{reading}   ·   {}", meaning.replace("; ", " / ")));
                }
                true
            });
        }
        results.truncate(5);
        (!results.is_empty()).then_some(results)
    }

    fn hint(&self) -> String {
        let choice = self.choices.get(self.cursor);
        let prediction = choice.and_then(|c| c.prediction.as_deref());
        let typed = &self.code[self.consumed()..];
        let mut hint = match prediction {
            Some(key) if key.starts_with(typed) => key[typed.len()..].to_owned(),
            Some(key) => {
                let c = choice.unwrap();
                format!(
                    " → {}",
                    self.pronunciation(c, key)
                        .unwrap_or_else(|| spaced(key, c.ends))
                )
            }
            None => String::new(),
        };
        if hint.is_empty() && self.cursor == 0 {
            for (index, other) in self.choices.iter().take(PAGE).enumerate().skip(1) {
                if let Some(key) = other.prediction.as_deref()
                    && !other.text.is_ascii()
                    && (!key.starts_with(typed) || (typed.ends_with('n') && key.ends_with("ng")))
                    && key.len() == typed.len() + 1
                {
                    hint = format!(
                        "  ·  {} {}",
                        index + 1,
                        self.pronunciation(other, key)
                            .unwrap_or_else(|| spaced(key, other.ends))
                    );
                    break;
                }
            }
        }
        if let Some(c) = choice
            && (hint.is_empty() || prediction.is_some_and(|k| k.starts_with(typed)))
            && let Some(key) = self.spelling(c)
            && let Some(tones) = self.pronunciation(c, key)
        {
            hint.push_str("   ");
            hint.push_str(&tones);
        }
        hint
    }

    pub fn view(&self) -> View {
        if let Some(view) = &self.unresolved {
            return view.clone();
        }
        if let Some(word) = &self.english {
            return word.view();
        }
        let start = self.consumed();
        let mut reading = String::with_capacity(self.code.len() * 2);
        for c in &self.picked {
            reading.push_str(&c.text);
        }
        if start != 0 {
            reading.push(' ')
        }
        let choice = self.choices.get(self.cursor);
        let typed = &self.code[start..];
        let prediction = choice.and_then(|c| c.prediction.as_deref());
        let mut inferred = choice.map_or(0, |c| c.ends << start);
        if prediction.is_some_and(|s| !s.starts_with(typed)) {
            inferred = 0;
        }
        for i in start..self.code.len() {
            if i > start && (self.required | inferred) & (1 << i) != 0 {
                reading.push('\'')
            }
            reading.push(self.code.as_bytes()[i] as char)
        }
        if self.required & (1 << self.code.len()) != 0 {
            reading.push('\'')
        }
        let page = self.cursor / PAGE;
        let hint = if self.cursor == 0 {
            self.recent.hint()
        } else {
            None
        }
        .map_or_else(|| self.hint(), str::to_owned);
        View {
            reading: self.output(reading),
            hint,
            items: self
                .choices
                .iter()
                .skip(page * PAGE)
                .take(PAGE)
                .map(|c| self.output(c.text.clone()))
                .collect(),
            selected: self.cursor % PAGE,
            page,
            pages: self
                .recent
                .pages()
                .unwrap_or_else(|| (self.choices.len() + self.recent.deferred).div_ceil(PAGE)),
            english: false,
        }
    }

    // No mutation for a final choice until the target confirms insertion.
    fn known_word(&self) -> bool {
        crate::english::known(&self.code) || self.packs.iter().any(|p| p.known(&self.code))
    }
    pub(crate) fn suggest_word(&self, text: &str, completions: bool, emoji: bool) -> Word {
        let mut base = Word::suggest(text, completions, emoji);
        if base.symbol.is_some()
            || base.exact
            || self.packs.iter().next().is_none()
            || text.len() > 80
            || text.is_empty()
            || !text.chars().all(char::is_alphabetic)
        {
            return base;
        }
        for p in self.packs.iter() {
            if !text.chars().all(|c| p.accepts(c)) {
                continue;
            }
            let extra = p.suggest(text, completions, false);
            if extra.exact {
                return extra;
            }
            if !base.tracking() {
                base.prefix = text.to_owned()
            }
            if extra.items.is_empty() {
                continue;
            }
            let mut merged = Vec::new();
            let mut other = extra.items.into_iter();
            let mut english = base.items.into_iter();
            let preferred = english
                .as_slice()
                .first()
                .is_some_and(|s| s.starts_with(text));
            if preferred {
                merged.extend(english.next());
            }
            merged.extend(other.next());
            for candidate in english.chain(other) {
                if merged.len() == 3 {
                    break;
                }
                if !merged.contains(&candidate) {
                    merged.push(candidate)
                }
            }
            base.items = merged;
        }
        base
    }
    /// Expand a cached first page on demand, preserving the current selection.
    pub fn all_choices(&mut self) -> &[Choice] {
        if self.recent.deferred > 0
            || self
                .recent
                .pages()
                .is_some_and(|p| p > self.choices.len().div_ceil(PAGE))
        {
            let cursor = self.cursor;
            self.recent.clear_current();
            self.resolve(true);
            self.cursor = cursor.min(self.choices.len().saturating_sub(1));
        }
        &self.choices
    }
    pub fn handle(&mut self, action: Action) -> Option<Commit> {
        use Action::*;
        if let Some(view) = &self.unresolved {
            match action {
                Choose(slot) => return Some(Commit::plain(view.items.get(slot)?.clone(), false)),
                Singles => return Some(Commit::plain(view.items.first()?.clone(), false)),
                Literal | Accept | Punct(_) => {
                    let mut text = self.literal().text;
                    if let Punct(ch) = action {
                        text.push(ch);
                    }
                    if action == Accept {
                        text.push(' ');
                    }
                    return Some(Commit::plain(text, false));
                }
                Customize(_) => return None,
                Back | Cancel | Separator | Letter(_) => self.unresolved = None,
                _ => return None,
            }
        }
        if let Some(word) = &self.english {
            return match action {
                // The prefix has already been written to the editor.
                Letter(ch) => Some(Commit::plain(ch.to_string(), true)),
                // Only explicit English keeps context across punctuation
                // for spacing suggestions. Automatic English lasts one word.
                Punct(ch) if ch.is_ascii_punctuation() => {
                    Some(Commit::plain(ch.to_string(), self.manual_english))
                }
                Choose(1) if word.symbol.is_some() => {
                    let mut c = Commit::plain(word.symbol?.into(), false);
                    c.replace = Some(word.prefix.clone());
                    Some(c)
                }
                Choose(slot) => {
                    if let Some(replacement) = word.replacement(slot) {
                        let mut c = Commit::plain(replacement.into(), false);
                        c.replace = Some(word.prefix.clone());
                        Some(c)
                    } else {
                        Some(Commit::plain(word.suffix(slot)?.to_owned(), false))
                    }
                }
                Accept => Some(Commit::plain(" ".into(), false)),
                _ => None,
            };
        }
        if matches!(action, Singles | Next)
            || (action == Right && self.cursor + 1 == PAGE)
            || matches!(action,Choose(slot) if slot>=PAGE)
        {
            self.all_choices();
        }
        let end = self.code.len();
        match action {
            Customize(op) => {
                self.customize(op);
                return None;
            }
            Literal if end > 0 => return Some(Commit::plain(self.literal().text, false)),
            Letter(c) if c.is_ascii_alphabetic() && end < MAX => {
                self.code.push(c.to_ascii_lowercase());
                self.original.push(c);
            }
            Letter(c) if c.is_ascii_alphabetic() => {
                let mut raw = self.literal();
                raw.text.push(c);
                raw.literal = false;
                return Some(raw);
            }
            Separator if end > self.consumed() => self.required |= 1 << end,
            Back if end > 0 => {
                if self.required & (1 << end) != 0 {
                    self.required &= !(1 << end)
                } else if self.picked.pop().is_none() {
                    self.code.pop();
                    self.original.pop();
                }
            }
            Cancel => {
                self.reset();
                return None;
            }
            Singles => {
                if let Some(i) = self.choices.iter().position(|c| {
                    !c.text.is_ascii()
                        && c.ends.count_ones() == 1
                        && !crate::emoji::is_symbol(&c.text)
                }) {
                    self.cursor = i;
                }
                return None;
            }
            Previous | Next | Left | Right => {
                let last = self.choices.len().saturating_sub(1);
                self.cursor = match action {
                    Previous => (self.cursor / PAGE).saturating_sub(1) * PAGE,
                    Next if (self.cursor / PAGE + 1) * PAGE <= last => {
                        (self.cursor / PAGE + 1) * PAGE
                    }
                    Left => self.cursor.saturating_sub(1),
                    Right => (self.cursor + 1).min(last),
                    _ => self.cursor,
                };
                return None;
            }
            Punct(c) if !self.active() => {
                return Some(Commit::plain(c.to_string(), false));
            }
            Choose(_) | Accept | Punct(_) => {
                let idx = if let Choose(slot) = action {
                    self.cursor / PAGE * PAGE + slot
                } else {
                    self.cursor
                };
                let c = self.choices.get(idx)?.clone();
                if c.text.is_ascii() || crate::emoji::is_symbol(&c.text) {
                    let mut word = c.text;
                    if let Punct(ch) = action {
                        word.push(ch);
                    }
                    return Some(Commit::plain(word, false));
                }
                if c.prediction.is_none() && self.consumed() + c.len() < end {
                    if !matches!(action, Punct(_)) {
                        self.picked.push(c);
                    }
                } else {
                    let mut code = self.code.clone();
                    if let Some(key) = &c.prediction {
                        code.replace_range(self.consumed().., key);
                    }
                    let mut parts = self.picked.clone();
                    parts.push(c);
                    let mut text: String = parts.iter().map(|p| p.text.as_str()).collect();
                    // Do not overflow the 63-letter boundary mask with a predicted ending.
                    if code.len() > MAX {
                        parts.clear()
                    }
                    if let Punct(ch) = action {
                        text.push(ch)
                    }
                    return Some(Commit {
                        text: self.output(text),
                        replace: None,
                        code,
                        parts,
                        literal: false,
                    });
                }
            }
            _ => return None,
        }
        self.recent.clear_current();
        let rev = self.history.as_mut().map_or(Some(0), |h| h.revision().ok());
        let key = if self.required == 0
            && self.picked.is_empty()
            && !self.code.is_empty()
            && self.code == self.original
            && self.packs.iter().next().is_none()
        {
            let flags = self.pinyin_only as u8
                | (self.hide_completions as u8) << 1
                | (self.hide_emoji as u8) << 2;
            rev.map(|version| self.recent.key(&self.code, flags, version))
        } else {
            None
        };
        if let Some(key) = key
            && self.recent.restore(key, &self.code, &mut self.choices)
        {
            self.cursor = 0;
            return None;
        }
        let commit = self.resolve(false);
        if let Some(key) = key
            && commit.is_none()
            && !self.choices.is_empty()
            && self.unresolved.is_none()
        {
            self.recent
                .remember(key, &self.code, &self.choices, &self.hint());
        }
        commit
    }
    fn resolve(&mut self, expand: bool) -> Option<Commit> {
        let start = self.consumed();
        let possible = dictionary::possible(&self.code[start..], (self.required >> start) & !1);
        if possible || !self.active() {
            self.refresh(expand);
            if !self.pinyin_only
                && start == 0
                && self.required == 0
                && self.code.len() >= 4
                && !dictionary::possible(&self.code, 1 << self.code.len())
                && self.known_word()
            {
                // "went" and "bush" are words, but also start 问题 and 不是.
                // Respect full-phrase predictions, including learned ones.
                if !self
                    .choices
                    .iter()
                    .take(PAGE)
                    .any(|c| c.prediction.is_some() && !c.text.is_ascii())
                {
                    return Some(self.literal());
                }
                if !self.hide_completions
                    && !self
                        .choices
                        .iter()
                        .take(PAGE)
                        .any(|c| c.text == self.original)
                {
                    self.choices.insert(
                        self.choices.len().min(PAGE - 1),
                        Choice {
                            text: self.original.clone(),
                            ends: 1 << self.code.len(),
                            prediction: None,
                        },
                    );
                }
            }
            if !self.active() || !self.choices.is_empty() {
                return None;
            }
        }
        self.choices.clear();
        self.recent.prefix_only = false;
        self.cursor = 0;
        let whole = start == 0 && self.required == 0;
        let known = whole && !self.pinyin_only && self.known_word();
        if !possible
            && whole
            && (self.pinyin_only || !known)
            && self.code == self.original
            && let Some(key) = crate::spelling::initials(&self.code, u64::MAX)
        {
            if let Some(h) = &self.history
                && let Ok(words) = h.abbreviated(key)
            {
                self.choices = words;
            }
            if self.pinyin_only
                || self.hide_completions
                || (!self.code.contains(['a', 'e', 'i', 'o', 'u'])
                    && crate::english::common(&self.code, &self.original)
                        .next()
                        .is_none())
            {
                for word in dictionary::abbreviated(&self.resources, key) {
                    if !self.choices.iter().any(|c| c.text == word.text) {
                        self.choices.push(word);
                    }
                }
            }
            if !self.choices.is_empty() {
                return None;
            }
        }
        let raw = self.literal();
        if !possible && (self.pinyin_only || known) {
            return Some(raw);
        }
        // Preserve the complete reading (including any selections) and
        // never record a spelling error as a new Chinese word.
        let offer = whole && !self.pinyin_only && !self.hide_completions;
        let mut view = if offer {
            self.suggest_word(&raw.text, true, false).view()
        } else {
            Word::default().view()
        };
        if view.items.is_empty() {
            view.reading = raw.text.clone();
            view.items.push(raw.text);
            view.english = false;
        }
        self.unresolved = Some(view);
        None
    }

    // Windows can accept an asynchronous edit. Move on to the next key
    // immediately, but record a choice only once the edit actually succeeds.
    pub fn advance(&mut self, commit: &Commit) {
        let english = (commit.literal && !self.pinyin_only).then(|| {
            let previous = self.english.take();
            if previous.as_ref().is_some_and(|w| !w.tracking())
                || (self.hide_completions && self.hide_emoji && !self.translate_words)
            {
                return Word::default();
            }
            let mut word = previous.unwrap_or_default();
            word.prefix.push_str(&commit.text);
            let mut next =
                self.suggest_word(&word.prefix, !self.hide_completions, !self.hide_emoji);
            if self.translate_words
                && self.hide_completions
                && next.prefix.is_empty()
                && word.prefix.len() <= 80
                && word.prefix.bytes().all(|c| c.is_ascii_alphabetic())
            {
                next.prefix = word.prefix;
            }
            next
        });
        self.reset();
        self.english = english;
    }

    pub fn learn(&mut self, commit: &Commit) {
        if !commit.parts.is_empty()
            && let Some(h) = &mut self.history
            && h.save(&commit.code, &commit.parts).is_ok()
        {
            let mut start = 0;
            for c in &commit.parts {
                self.recent.changed(&commit.code[start..start + c.len()]);
                start += c.len();
            }
        }
    }
    #[cfg(test)]
    pub fn inserted(&mut self, commit: Commit) {
        self.advance(&commit);
        self.learn(&commit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    fn fresh() -> Engine {
        Engine {
            history: Some(History::open(Path::new(":memory:")).unwrap()),
            ..Engine::default()
        }
    }
    fn type_in(e: &mut Engine, code: &str) {
        for c in code.chars() {
            e.handle(if c == '\'' {
                Action::Separator
            } else {
                Action::Letter(c)
            });
        }
    }
    fn choose(e: &mut Engine, s: &str) -> Option<Commit> {
        let i = e
            .all_choices()
            .iter()
            .position(|c| c.text == s)
            .unwrap_or_else(|| panic!("no {s} for {}", e.code));
        while e.cursor / PAGE < i / PAGE {
            e.handle(Action::Next);
        }
        e.handle(Action::Choose(i % PAGE))
    }
    #[test]
    fn context_is_scoped_to_a_complete_reading() {
        let mut e = fresh();
        for (spelling, want) in [
            ("wozaishanghaigongzuo", "我在上海工作"),
            ("womenmingtianjian", "我们明天见"),
            ("woxiangqubeijing", "我想去北京"),
        ] {
            type_in(&mut e, spelling);
            assert_eq!(e.choices[0].text, want);
            let mut words = std::collections::HashSet::new();
            assert!(
                e.choices.iter().all(|c| words.insert(&c.text)),
                "{spelling}"
            );
            e.reset();
        }
        type_in(&mut e, "xi'anren");
        assert!(
            e.choices
                .iter()
                .all(|c| c.len() < 2 || c.ends & (1 << 2) != 0)
        );
        e.reset();
        type_in(&mut e, "zhongqing");
        assert!(!e.choices.iter().any(|c| c.text == "重庆"));
        e.reset();
        type_in(&mut e, "chongqing");
        assert_eq!(e.choices[0].text, "重庆");
        assert!(e.view().hint.contains("chóng qìng"));
    }

    #[test]
    fn manual_adjustments_preserve_builtin_words() {
        use Preference::*;
        let mut e = fresh();
        type_in(&mut e, "shi");
        let original = e.choices[0].text.clone();
        let next = e.choices[1].text.clone();
        e.cursor = 1;
        assert!(e.handle(Action::Customize(Pin)).is_none());
        assert_eq!(e.choices[0].text, next);
        let selection = e.handle(Action::Choose(1)).unwrap();
        e.inserted(selection);
        type_in(&mut e, "shi");
        assert_eq!(e.choices[0].text, next);
        e.handle(Action::Customize(Demote));
        assert_eq!(e.choices[0].text, original);
        e.cursor = e.choices.iter().position(|c| c.text == next).unwrap();
        e.handle(Action::Customize(Forget));
        assert!(e.choices.iter().any(|c| c.text == next));
        assert!(
            !e.history
                .as_ref()
                .unwrap()
                .get("shi", 0)
                .unwrap()
                .iter()
                .any(|c| c.text == next)
        );
    }
    #[test]
    #[cfg(windows)]
    fn output_script_preserves_history() {
        let mut e = fresh();
        e.traditional = true;
        type_in(&mut e, "zhongguo");
        assert_eq!(e.view().items[0], "中國");
        assert_eq!(e.view().items[1], "🇨🇳");
        let commit = e.handle(Action::Accept).unwrap();
        assert_eq!(commit.text, "中國");
        e.inserted(commit);
        type_in(&mut e, "chuangjie");
        assert!(choose(&mut e, "创").is_none());
        assert!(e.view().reading.starts_with('創'));
        let commit = choose(&mut e, "界").unwrap();
        assert_eq!(commit.text, "創界");
        e.inserted(commit);
        e.traditional = false;
        type_in(&mut e, "chuangjie");
        assert_eq!(e.view().items[0], "创界");
    }
    #[test]
    fn typing_preferences_are_independent() {
        let mut e = fresh();
        e.pinyin_only = true;
        type_in(&mut e, "hel");
        assert!(!e.view().items.iter().any(|item| item.is_ascii()));
        let literal = e.handle(Action::Letter('l')).unwrap();
        assert_eq!(literal.text, "hell");
        e.inserted(literal);
        assert!(e.english.is_none());
        type_in(&mut e, "nihao");
        assert_eq!(e.view().items[0], "你好");
        e.reset();
        e.pinyin_only = false;
        e.hide_emoji = true;
        type_in(&mut e, "meiguo");
        assert!(!e.view().items.iter().any(|c| c == "🇺🇸"));
        e.reset();
        type_in(&mut e, "hel");
        assert!(e.view().items.iter().any(|c| c == "hello"));
        e.reset();
        e.hide_completions = true;
        for c in "hello".chars() {
            if let Some(write) = e.handle(Action::Letter(c)) {
                e.inserted(write);
            }
        }
        assert!(!e.english.as_ref().unwrap().visible());
    }
    #[test]
    fn omitted_final_g_and_initials_use_canonical_history() {
        let mut first = fresh();
        type_in(&mut first, "sjb");
        assert_eq!(first.view().items[0], "神经病");
        let alternative = choose(&mut first, "世界杯").unwrap();
        assert_eq!(alternative.code, "shijiebei");
        first.inserted(alternative);
        type_in(&mut first, "sjb");
        assert_eq!(first.view().items[0], "世界杯");
        assert!(first.view().hint.contains("shì jiè bēi"));
        first.handle(Action::Back);
        assert!(first.active() && first.code == "sj");
        first.reset();
        type_in(&mut first, "shen'jin'bing");
        assert_eq!(first.view().items[0], "神经病");
        assert_eq!(first.handle(Action::Literal).unwrap().text, "shen'jin'bing");
        let mut e = fresh();
        for (typed, phrase) in [
            ("shenjinbing", "神经病"),
            ("sjb", "神经病"),
            ("nh", "你好"),
            ("zgr", "中国人"),
            ("wsm", "为什么"),
            ("nhm", "你好吗"),
        ] {
            e.reset();
            for ch in typed.chars() {
                assert!(e.handle(Action::Letter(ch)).is_none(), "{typed}");
            }
            let view = e.view();
            println!("{typed}: {} {} {:?}", view.reading, view.hint, view.items);
            assert_eq!(view.items[0], phrase, "{typed}");
            if phrase == "神经病" {
                assert!(view.hint.contains("shén jīng bìng"));
                let write = e.handle(Action::Accept).unwrap();
                assert_eq!(write.code, "shenjingbing");
                e.inserted(write);
                assert!(
                    e.history
                        .as_ref()
                        .unwrap()
                        .get(typed, 0)
                        .unwrap()
                        .is_empty()
                );
                assert_eq!(
                    e.history.as_ref().unwrap().get("shenjingbing", 0).unwrap()[0].text,
                    phrase
                );
            }
        }
        for (typed, original, alternative) in [
            ("mintian", "民田", "明天"),
            ("pinguo", "品过", "苹果"),
            ("shanhai", "山海", "上海"),
        ] {
            e.reset();
            type_in(&mut e, typed);
            let view = e.view();
            println!("{typed} hint={} {:?}", view.hint, view.items);
            assert_eq!(view.items[0], original);
            assert!(view.items.iter().any(|word| word == alternative));
        }
        e.reset();
        type_in(&mut e, "chuangjie");
        assert!(choose(&mut e, "创").is_none());
        let c = choose(&mut e, "界").unwrap();
        e.inserted(c);
        type_in(&mut e, "cj");
        assert_eq!(e.view().items[0], "创界");
        assert!(e.view().hint.contains("chuàng jiè"));
    }
    #[test]
    fn multiple_meanings_follow_the_reading_without_selecting_text() {
        let mut e = fresh();
        for (code, word, first, next) in [
            ("moyu", "摸鱼", "slack off", "fish"),
            ("tangping", "躺平", "rat race", "lie flat"),
            ("hao", "好", "hǎo", "OK"),
            ("chigua", "吃瓜", "drama", "melon"),
        ] {
            e.reset();
            type_in(&mut e, &code.to_ascii_lowercase());
            let view = e.view();
            let slot = view
                .items
                .iter()
                .position(|s| s == word)
                .unwrap_or_else(|| panic!("{code} {:?}", view.items));
            let values = e.translations(slot).unwrap();
            assert!(
                values[0].contains(first) && values[1].contains(next),
                "{values:?}"
            );
            if code == "hao" {
                assert!(values.iter().any(|s| s.contains("hào")));
            }
            assert_eq!(view.items, e.view().items);
        }
        e.reset();
        e.english = Some(Word::suggest("bank", true, true));
        assert_eq!(
            e.translations(0).unwrap(),
            ["银行   ·   yín háng", "河岸   ·   hé àn"]
        );
        assert!(e.translations(1).is_none());
    }
    #[test]
    fn translations_are_read_only_and_follow_the_candidate() {
        let mut e = fresh();
        for (code, tones, definition) in [
            ("nihao", "nǐ hǎo", "hello"),
            ("sjb", "shén jīng bìng", "mental disorder"),
            ("yinhang", "yín háng", "bank"),
            ("zhongguo", "zhōng guó", "China"),
            ("shi", "shì", "to be"),
        ] {
            e.reset();
            type_in(&mut e, code);
            let before = e.view();
            assert!(before.hint.contains(tones), "{code} {}", before.hint);
            let result = e.translation(0).unwrap();
            assert!(
                result.contains(tones) && result.contains(definition),
                "{result}"
            );
            assert_eq!(e.view().reading, before.reading);
            assert!(e.translation(PAGE).is_none());
        }
        e.reset();
        e.english = Some(Word::suggest("Numbar", true, true));
        assert_eq!(e.translation(0).as_deref(), Some("数字   ·   shù zì"));
        e.english = Some(Word::suggest("ICON", true, true));
        assert_eq!(e.translation(0).as_deref(), Some("图标   ·   tú biāo"));
        assert!(e.translation(1).is_none() && !e.english.as_ref().unwrap().visible());
        for s in ["i", "icon.", "zzzzzzzzzzzz"] {
            e.english = Some(Word::suggest(s, false, false));
            assert!(e.translation(0).is_none());
        }
        e.reset();
        assert!(e.translation(0).is_none());
    }
    #[test]
    fn common_spellings() {
        println!("{} dictionary entries", dictionary::ENTRIES);
        for (code, expected) in [
            ("shi", "是"),
            ("nihao", "你好"),
            ("zhongguo", "中国"),
            ("woaini", "我爱你"),
            ("nihaoshijie", "你好世界"),
            ("jintiantianqi", "今天天气"),
            ("xi'an", "西安"),
            ("nv", "女"),
            ("lv", "绿"),
        ] {
            let mut e = fresh();
            type_in(&mut e, code);
            assert_eq!(e.choices[0].text, expected, "{code}");
        }
    }
    #[test]
    fn incomplete_spelling_always_has_candidates() {
        for letter in 'a'..='z' {
            let mut e = fresh();
            let result = e.handle(Action::Letter(letter));
            assert!(result.is_none());
            assert!(!e.view().items.is_empty(), "{letter}");
        }
        for code in [
            "sh",
            "nihaoq",
            "siq",
            "chuanjieq",
            "xi'an",
            "zhonghua",
            "woainihaoshijie",
        ] {
            let mut e = fresh();
            for c in code.chars() {
                let action = if c == '\'' {
                    Action::Separator
                } else {
                    Action::Letter(c)
                };
                assert!(e.handle(action).is_none(), "{code}");
                assert!(!e.view().items.is_empty(), "{code}");
                assert!(e.view().pages >= 1);
            }
        }
        let mut e = fresh();
        type_in(&mut e, "si");
        assert!(!e.choices.iter().any(|c| c.text == "是"));
    }
    #[test]
    fn prefix_completion() {
        for (typed, full, text) in [
            ("nih", "nihao", "你好"),
            ("niha", "nihao", "你好"),
            ("ni'h", "nihao", "你好"),
            ("sh", "shi", "是"),
            ("zhongg", "zhongguo", "中国"),
            ("shij", "shijian", "时间"),
        ] {
            let mut e = fresh();
            type_in(&mut e, typed);
            let v = e.view();
            println!("{typed} => {} + {} {:?}", v.reading, v.hint, v.items);
            assert_eq!(v.items[0], text, "{typed}");
            let commit = e.handle(Action::Accept).unwrap();
            assert_eq!(commit.code, full);
            assert_eq!(commit.text, text);
            e.inserted(commit);
            let h = e.history.as_ref().unwrap();
            assert_eq!(h.get(full, 0).unwrap()[0].text, text);
            assert!(h.get(typed, 0).unwrap().is_empty());
        }
    }
    #[test]
    fn partial_character_selection_keeps_tail_and_trains_expanded_code() {
        let mut e = fresh();
        type_in(&mut e, "nih");
        assert!(choose(&mut e, "你").is_none());
        assert_eq!(e.view().reading, "你 h");
        let c = choose(&mut e, "好").unwrap();
        assert_eq!(c.code, "nihao");
        e.inserted(c);
        type_in(&mut e, "nih");
        assert_eq!(e.view().items[0], "你好");
        assert_eq!(e.view().hint, "ao   nǐ hǎo");
        e.handle(Action::Letter('a'));
        assert_eq!(e.view().hint, "o   nǐ hǎo");
        e.handle(Action::Letter('o'));
        assert_eq!(e.view().hint.trim(), "nǐ hǎo");
    }
    #[test]
    fn malformed_spelling_cannot_be_learned() {
        let mut e = fresh();
        for key in [
            "v", "U", "zzzz", "nhao", "s'hi", "nihx", "nihaoxx", "worl", "compu", "teh",
        ] {
            e.reset();
            for ch in key.chars() {
                let action = if ch == '\'' {
                    Action::Separator
                } else {
                    Action::Letter(ch)
                };
                assert!(e.handle(action).is_none(), "{key}");
                assert!(e.english.is_none() && !e.view().items.is_empty(), "{key}");
            }
            let raw = e.handle(Action::Literal).unwrap();
            assert_eq!(raw.text, key);
            assert!(raw.parts.is_empty() && !raw.literal);
        }
        e.reset();
        type_in(&mut e, "nihx");
        e.handle(Action::Back);
        type_in(&mut e, "ao");
        assert_eq!(e.view().items[0], "你好");
        for (key, raw) in [
            ("Hello", "Hell"),
            ("test", "test"),
            ("paSSword", "paSS"),
            ("EnglishX", "English"),
        ] {
            e.reset();
            let c = key
                .chars()
                .find_map(|ch| {
                    e.handle(if ch == '\'' {
                        Action::Separator
                    } else {
                        Action::Letter(ch)
                    })
                })
                .unwrap_or_else(|| panic!("no automatic English for {key}"));
            assert!(c.literal);
            assert_eq!(c.text, raw);
            assert!(c.parts.is_empty(), "{key}");
            e.inserted(c);
            assert!(
                e.history
                    .as_ref()
                    .unwrap()
                    .get(&raw.to_ascii_lowercase(), 0)
                    .unwrap()
                    .is_empty()
            );
        }
    }
    #[test]
    fn chinese_emoji_never_displace_the_word() {
        let mut e = fresh();
        for (code, word, icon) in [
            ("meiguo", "美国", "🇺🇸"),
            ("zhongguo", "中国", "🇨🇳"),
            ("pingguo", "苹果", "🍎"),
            ("kaixin", "开心", "😄"),
            ("aixin", "爱心", "❤️"),
            ("kafei", "咖啡", "☕"),
            ("nihao", "你好", "👋"),
        ] {
            type_in(&mut e, code);
            assert_eq!(&e.view().items[..2], [word, icon], "{code}");
            let c = e.handle(Action::Choose(1)).unwrap();
            assert_eq!(c.text, icon);
            assert!(c.parts.is_empty() && c.replace.is_none());
            e.inserted(c);
            type_in(&mut e, code);
            assert_eq!(e.view().items[0], word);
            e.reset();
        }
    }
    #[test]
    fn english_emoji_require_explicit_selection() {
        let mut e = fresh();
        for (key, icon) in [
            ("USA", "🇺🇸"),
            ("usa", "🇺🇸"),
            ("UsA", "🇺🇸"),
            ("hello", "👋"),
            ("world", "🌍"),
            ("coffee", "☕"),
            ("apple", "🍎"),
        ] {
            let mut doc = String::new();
            for c in key.chars() {
                if let Some(commit) = e.handle(Action::Letter(c)) {
                    doc.push_str(&commit.text);
                    e.inserted(commit);
                }
            }
            assert_eq!(doc, key);
            assert_eq!(&e.view().items[..2], [key, icon], "{key}");
            assert_eq!(e.handle(Action::Accept).unwrap().text, " ");
            let c = e.handle(Action::Choose(1)).unwrap();
            assert_eq!(c.replace.as_deref(), Some(key));
            assert_eq!(c.text, icon);
            assert!(c.parts.is_empty());
            e.inserted(c);
        }
    }
    #[test]
    fn english_options_leave_chinese_first() {
        let mut e = fresh();
        for (prefix, expected) in [("Hel", "Hello"), ("wor", "world")] {
            type_in(&mut e, prefix);
            let items = e.view().items;
            assert!(items[..3].iter().all(|w| !w.is_ascii()));
            assert_eq!(items[4], expected);
            let commit = e.handle(Action::Choose(4)).unwrap();
            assert!(commit.parts.is_empty());
            assert_eq!(commit.text, expected);
            e.inserted(commit);
        }
        for pinyin in ["shi", "you", "nihao", "chuangjie", "she"] {
            type_in(&mut e, pinyin);
            assert!(e.view().items.iter().all(|w| !w.is_ascii()));
            e.reset();
        }
    }
    #[test]
    fn english_completions_preserve_typed_prefix_and_space() {
        println!("{} English words", env!("RUSTYPE_ENGLISH"));
        for (prefix, expected) in [
            ("numbe", "number"),
            ("Numbe", "Number"),
            ("NUMBE", "NUMBER"),
            ("worl", "world"),
            ("compu", "computer"),
            ("th", "the"),
        ] {
            let mut e = fresh();
            let mut text = String::new();
            for ch in prefix.chars() {
                if let Some(c) = e.handle(Action::Letter(ch)) {
                    text.push_str(&c.text);
                    e.inserted(c);
                }
            }
            let view = e.view();
            // A complete shorter word ("numb") can start English earlier.
            let known = (3..=prefix.len())
                .any(|n| crate::english::known(&prefix[..n].to_ascii_lowercase()));
            assert_eq!(text, if known { prefix } else { "" }, "{prefix}");
            assert_eq!(e.english.is_some(), known);
            assert!(view.english);
            assert_eq!(view.items[0], expected);
            assert_eq!(format!("{}{}", view.reading, view.hint), expected);
            let completion = e.handle(Action::Choose(0)).unwrap();
            assert_eq!(format!("{text}{}", completion.text), expected);
            assert!(completion.parts.is_empty());
            let space = e.handle(Action::Accept).unwrap();
            assert_eq!(
                space.text,
                if known {
                    " ".into()
                } else {
                    format!("{prefix} ")
                }
            );
            assert!(space.parts.is_empty());
            e.inserted(space);
            assert!(e.english.is_none() && !e.active());
        }
    }
    #[test]
    fn places_and_names_are_available_without_stealing_pinyin() {
        for (code, expected) in [
            ("hangzhoudongzhan", "杭州东站"),
            ("hangzhouxiaoshanguojijichang", "杭州萧山国际机场"),
            ("shanghaihongqiaozhan", "上海虹桥站"),
            ("hangzhou", "杭州"),
            ("nihao", "你好"),
        ] {
            let mut e = fresh();
            type_in(&mut e, code);
            assert_eq!(e.view().items[0], expected, "{code}");
        }
        let mut e = fresh();
        type_in(&mut e, "wangxiaoming");
        assert_eq!(e.view().items[0], "王晓明");
        assert!(e.view().items.iter().any(|item| item == "王小明"));
    }
    #[test]
    fn english_collisions_and_word_boundaries() {
        let mut e = fresh();
        for prefix in ["went", "bush"] {
            type_in(&mut e, prefix);
            let items = e.view().items;
            assert!(!items[0].is_ascii() && items.contains(&prefix.to_string()));
            assert_eq!(choose(&mut e, prefix).unwrap().text, prefix);
            e.reset();
        }
        let mut writes = String::new();
        for (keys, expected) in [
            ("wenti ", "问题"),
            ("bushi ", "不是"),
            ("women ", "我们"),
            ("hello nihao ", "hello 你好"),
            ("hello,nihao ", "hello,你好"),
            ("hello.world nihao ", "hello.world 你好"),
        ] {
            e.reset();
            writes.clear();
            for c in keys.chars() {
                let key = match c {
                    ' ' => Action::Accept,
                    ',' | '.' => Action::Punct(c),
                    _ => Action::Letter(c),
                };
                if let Some(commit) = e.handle(key) {
                    writes.push_str(&commit.text);
                    e.advance(&commit);
                }
            }
            println!("{keys} => {writes}");
            assert_eq!(writes, expected, "{keys}");
            assert!(e.english.is_none() && !e.active());
        }
    }
    #[test]
    fn mixed_text_rapid_edits() {
        let mut e = fresh();
        let mut output = String::new();
        let mut writes = vec![];
        for ch in "Hello world nihao ".chars() {
            let a = if ch == ' ' {
                Action::Accept
            } else {
                Action::Letter(ch)
            };
            if let Some(commit) = e.handle(a) {
                output.push_str(&commit.text);
                e.advance(&commit);
                writes.push(commit);
            }
        }
        assert_eq!(output, "Hello world 你好");
        type_in(&mut e, "shi");
        for write in &writes {
            e.learn(write);
        }
        assert_eq!(e.view().reading, "shi");
        assert_eq!(e.view().items[0], "是");
        assert!(
            e.history
                .as_ref()
                .unwrap()
                .get("hello", 0)
                .unwrap()
                .is_empty()
        );
        assert!(
            e.history
                .as_ref()
                .unwrap()
                .get("world", 0)
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn valid_prefixes_do_not_switch_to_english() {
        for syl in dictionary::starting_with("") {
            let mut e = Engine::default();
            for ch in syl.chars() {
                assert!(e.handle(Action::Letter(ch)).is_none(), "{syl}");
                assert!(!e.choices.is_empty(), "{syl}");
            }
        }
        let mut e = fresh();
        type_in(&mut e, "NiHao");
        assert_eq!(e.view().items[0], "你好");
        e.handle(Action::Back);
        assert_eq!(e.view().items[0], "你好");
        e.handle(Action::Cancel);
        type_in(&mut e, "hE");
        e.handle(Action::Back);
        type_in(&mut e, "el");
        assert_eq!(e.handle(Action::Letter('L')).unwrap().text, "helL");
    }
    #[test]
    fn learned_completions_and_backspace() {
        let mut e = fresh();
        type_in(&mut e, "nih");
        let c = choose(&mut e, "你还").unwrap();
        e.inserted(c);
        type_in(&mut e, "nihao");
        assert_eq!(e.choices[0].text, "你好");
        e.handle(Action::Back);
        assert_eq!(e.view().items[0], "你还");
        e.handle(Action::Back);
        assert_eq!(e.view().items[0], "你还");
        e.handle(Action::Cancel);
        type_in(&mut e, "chuangjie");
        choose(&mut e, "创");
        let c = choose(&mut e, "界").unwrap();
        e.inserted(c);
        type_in(&mut e, "chuangj");
        assert_eq!(e.view().items[0], "创界");
    }
    #[test]
    fn frequency_then_counts() {
        let mut e = fresh();
        for word in ["室", "室", "试"] {
            type_in(&mut e, "shi");
            let commit = choose(&mut e, word).unwrap();
            assert_eq!(commit.text, word);
            e.inserted(commit);
        }
        type_in(&mut e, "shi");
        assert_eq!(&e.view().items[..3], ["室", "试", "是"]);
        assert_eq!(e.choices.iter().filter(|c| c.text == "室").count(), 1);
    }
    #[test]
    fn every_replayed_keystroke_matches_uncached_with_and_without_learning() {
        let mut cached = fresh();
        let mut direct = fresh();
        let cases: Vec<_> = include_str!("../docs/benchmark-cases.txt")
            .lines()
            .map(|line| line.split_whitespace().nth(1).unwrap())
            .collect();
        for pass in 0..=10 {
            for i in 0..cases.len() {
                let code = cases[(i * 17 + 7 * pass) % cases.len()];
                cached.reset();
                direct.reset();
                for letter in code.chars() {
                    direct.recent = Default::default();
                    let a = cached.handle(Action::Letter(letter));
                    let b = direct.handle(Action::Letter(letter));
                    assert_eq!(a.as_ref().map(|c| &c.text), b.as_ref().map(|c| &c.text));
                    if let (Some(a), Some(b)) = (a, b) {
                        cached.advance(&a);
                        direct.advance(&b);
                    }
                    assert_eq!(cached.view(), direct.view(), "{code} pass {pass}");
                }
                if pass >= 8 {
                    let a = cached.handle(Action::Accept);
                    let b = direct.handle(Action::Accept);
                    assert_eq!(a.as_ref().map(|c| &c.text), b.as_ref().map(|c| &c.text));
                    if let (Some(a), Some(b)) = (a, b) {
                        cached.inserted(a);
                        direct.inserted(b);
                    }
                }
            }
        }
    }

    #[test]
    fn deferred_homophones_keep_every_page_and_personal_ranking() {
        let mut e = fresh();
        for code in dictionary::starting_with("")
            .chain(["shijie", "nih", "zhongguo", "shi", "shijie", "shi"])
        {
            e.reset();
            type_in(&mut e, code);
            if code == "shi" {
                e.handle(Action::Right);
                e.handle(Action::Customize(Preference::Pin));
                e.handle(Action::Right);
                e.handle(Action::Customize(Preference::Demote));
            }
            let initial = e.view();
            e.resolve(true);
            assert_eq!(initial, e.view(), "{code}");
            let expected = e.choices.iter().map(|x| x.text.clone()).collect::<Vec<_>>();
            if expected.is_empty() {
                continue;
            }
            e.reset();
            type_in(&mut e, code);
            assert_eq!(e.view(), initial, "repeat {code}");
            let mut actual = Vec::new();
            for i in 0..initial.pages {
                let v = e.view();
                assert_eq!(v.page, i, "{code}");
                assert_eq!(v.pages, initial.pages, "{code}");
                actual.extend(v.items);
                e.handle(Action::Next);
            }
            assert_eq!(actual, expected, "{code}");
        }
    }

    #[test]
    fn repeated_pages_match_fresh_lookups_and_navigation() {
        let mut cached = fresh();
        for code in [
            "shi",
            "nihao",
            "shijie",
            "meiguo",
            "nih",
            "shenjinbing",
            "sjb",
            "woshizhongguoren",
        ] {
            cached.reset();
            type_in(&mut cached, code);
            cached.reset();
            let mut direct = fresh();
            for c in code.chars() {
                cached.handle(Action::Letter(c));
                direct.handle(Action::Letter(c));
                assert_eq!(cached.view(), direct.view(), "{code}");
            }
            assert!(cached.recent.pages().is_some(), "{code}");
            for event in [
                Action::Right,
                Action::Left,
                Action::Next,
                Action::Previous,
                Action::Singles,
                Action::Back,
            ] {
                cached.handle(event);
                direct.handle(event);
                assert_eq!(cached.view(), direct.view(), "{code} {event:?}");
            }
            assert_eq!(cached.all_choices().len(), direct.all_choices().len());
        }
        cached.reset();
        cached.hide_emoji = true;
        type_in(&mut cached, "meiguo");
        assert!(
            !cached
                .view()
                .items
                .iter()
                .any(|x| crate::emoji::is_symbol(x))
        );
    }

    #[test]
    fn learn_after_insert_across_process_connections() {
        let path =
            std::env::temp_dir().join(format!("rustype-{}-test.sqlite3", std::process::id()));
        let mut e = Engine {
            history: Some(History::open(&path).unwrap()),
            ..Engine::default()
        };
        let mut other = Engine {
            history: Some(History::open(&path).unwrap()),
            ..Engine::default()
        };
        type_in(&mut e, "chuangjie");
        assert_eq!(&e.view().items[..3], ["床", "窗", "创"]);
        assert_eq!(e.view().reading, "chuang'jie");
        assert!(!e.choices.iter().any(|c| c.text == "创界"));
        assert!(choose(&mut e, "创").is_none());
        assert_eq!(e.view().reading, "创 jie");
        let commit = choose(&mut e, "界").unwrap();
        assert_eq!(commit.text, "创界");
        type_in(&mut other, "chuangjie");
        assert_ne!(other.choices[0].text, "创界");
        e.inserted(commit);
        other.reset();
        type_in(&mut other, "chuangjie");
        assert_eq!(other.choices[0].text, "创界");
        other.reset();
        type_in(&mut other, "chuang'jie");
        assert_eq!(other.choices[0].text, "创界");
        drop((e, other));
        let mut reopened = Engine {
            history: Some(History::open(&path).unwrap()),
            ..Engine::default()
        };
        type_in(&mut reopened, "chuangjie");
        assert_eq!(reopened.choices[0].text, "创界");
        drop(reopened);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn cancel_undo_and_prioritize_new_compound() {
        let mut e = fresh();
        for _ in 0..3 {
            type_in(&mut e, "shijie");
            let c = choose(&mut e, "世界").unwrap();
            e.inserted(c);
        }
        type_in(&mut e, "shijie");
        choose(&mut e, "试");
        e.handle(Action::Back);
        assert_eq!(e.view().reading, "shi'jie");
        choose(&mut e, "试");
        e.handle(Action::Cancel);
        type_in(&mut e, "shijie");
        assert_eq!(e.choices[0].text, "世界");
        choose(&mut e, "试");
        let c = choose(&mut e, "界").unwrap();
        e.inserted(c);
        type_in(&mut e, "shijie");
        assert_eq!(e.choices[0].text, "试界");
    }
    #[test]
    fn skip_words_and_punctuate() {
        let mut e = fresh();
        type_in(&mut e, "shijie");
        assert_eq!(e.choices[0].text, "世界");
        e.handle(Action::Singles);
        assert_eq!(e.choices[e.cursor].text, "是");
        e.handle(Action::Accept);
        assert_eq!(e.view().reading, "是 jie");
        let c = e.handle(Action::Punct('。')).unwrap();
        assert_eq!(c.text, "是接。");
        e.inserted(c);
        type_in(&mut e, "shijie");
        assert_eq!(e.choices[0].text, "是接");
    }
    #[test]
    fn no_traditional_variants() {
        for (code, traditional) in [
            ("ju", "車"),
            ("che", "車"),
            ("que", "卻"),
            ("shi", "時"),
            ("chuang", "創"),
            ("guo", "國"),
        ] {
            let mut e = fresh();
            type_in(&mut e, code);
            assert!(!e.choices.iter().any(|item| item.text == traditional));
        }
    }
    #[test]
    #[ignore = "release-mode timing with a disposable on-disk database"]
    fn typing_latency() {
        use std::time::Instant;
        let path =
            std::env::temp_dir().join(format!("rustype-latency-{}.sqlite3", std::process::id()));
        let mut e = Engine {
            history: Some(History::open(&path).unwrap()),
            ..Engine::default()
        };
        let (mut letters, mut commits) = (vec![], vec![]);
        for _ in 0..24 {
            for code in [
                "shi",
                "nihao",
                "zhongguo",
                "jintiantianqi",
                "woaini",
                "nihaoshijie",
                "woshizhongguoren",
            ] {
                for c in code.chars() {
                    let before = Instant::now();
                    e.handle(Action::Letter(c));
                    std::hint::black_box(e.view());
                    letters.push(before.elapsed());
                }
                let before = Instant::now();
                let commit = e.handle(Action::Accept).unwrap();
                e.inserted(commit);
                commits.push(before.elapsed());
            }
        }
        for (name, times) in [("key", &mut letters), ("commit", &mut commits)] {
            times.sort_unstable();
            let n = times.len();
            println!(
                "{name} (n={n}): median {:?}, p95 {:?}, max {:?}",
                times[n / 2],
                times[n * 95 / 100],
                times[n - 1]
            );
        }
        drop(e);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn bounded_long_input() {
        let mut e = fresh();
        type_in(&mut e, &"shi".repeat(30));
        assert_eq!(e.code.len(), 63);
        let c = e.handle(Action::Accept).unwrap();
        e.inserted(c);
        type_in(&mut e, &"shi".repeat(21));
        assert_eq!(e.choices[0].len(), 63);
    }
}
