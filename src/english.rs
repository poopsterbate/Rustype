//! Local English suggestions. Nothing from English input is written to
//! the personalization database.
use crate::engine::View;

static WORDS: &str = include_str!(concat!(env!("OUT_DIR"), "/en.txt"));
static OFFSETS: [usize; 677] = include!(concat!(env!("OUT_DIR"), "/en_offsets.rs"));
static COMMON: &str = include_str!(concat!(env!("OUT_DIR"), "/en_common.txt"));

fn complete(prefix: &str, candidate: &str) -> String {
    let mut text = String::from(prefix);
    let suffix = &candidate[prefix.len()..];
    if prefix.bytes().all(|c| c.is_ascii_uppercase()) {
        text.push_str(&suffix.to_ascii_uppercase());
    } else {
        text.push_str(suffix);
    }
    text
}

// Only especially common words may share an unfinished Pinyin page.
pub fn common<'a>(key: &'a str, original: &'a str) -> impl Iterator<Item = String> + 'a {
    COMMON
        .lines()
        .filter(move |s| s.len() > key.len() && s.starts_with(key))
        .take(2)
        .map(move |candidate| complete(original, candidate))
}

#[derive(Default)]
pub struct Word {
    pub prefix: String,
    pub symbol: Option<&'static str>,
    items: Vec<String>,
}

impl Word {
    pub fn suggest(text: &str, completions: bool, emoji: bool) -> Self {
        let mut word = Self::default();
        if !text.bytes().all(|b| b.is_ascii_alphabetic()) || text.len() > 80 {
            return word;
        }
        word.prefix.push_str(text);
        if text.len() < 2 {
            return word;
        }
        let key = text.to_ascii_lowercase();
        if emoji {
            word.symbol = crate::emoji::lookup(&key);
        }
        if let Some(symbol) = word.symbol {
            word.items = vec![text.to_owned(), symbol.to_owned()];
            return word;
        }
        let [a, b, ..] = key.as_bytes() else {
            unreachable!()
        };
        let i = (a - b'a') as usize * 26 + (b - b'a') as usize;
        let bucket = &WORDS[OFFSETS[i]..OFFSETS[i + 1]];
        for candidate in bucket
            .lines()
            .filter(|s| s.len() > key.len() && s.starts_with(&key))
            .take(if completions { 3 } else { 0 })
        {
            word.items.push(complete(text, candidate));
        }
        if word.items.is_empty() && !(emoji && crate::emoji::possible(&key)) {
            // From here on the rest of this word can go straight to Windows.
            word.prefix.clear();
        }
        word
    }

    pub fn tracking(&self) -> bool {
        !self.prefix.is_empty()
    }
    pub fn visible(&self) -> bool {
        !self.items.is_empty()
    }
    pub fn suffix(&self, slot: usize) -> Option<&str> {
        if self.symbol.is_some() {
            return None;
        }
        Some(&self.items.get(slot)?[self.prefix.len()..])
    }
    pub fn view(&self) -> View {
        View {
            reading: self.prefix.clone(),
            hint: self.suffix(0).unwrap_or_default().to_owned(),
            items: self.items.clone(),
            selected: 0,
            page: 0,
            pages: 1,
            english: self.symbol.is_none(),
        }
    }
}
