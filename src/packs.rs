//! Opt-in Latin-script dictionaries. The default English path stays unchanged.
use crate::english::{Word, one_edit};

pub(crate) struct Pack {
    pub key: &'static str,
    #[cfg_attr(not(test), allow(dead_code))]
    id: u16,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub name: &'static str,
    letters: &'static [(char, char, char)],
    offsets: &'static [usize; 677],
    words: &'static str,
    glossary: &'static str,
}
pub(crate) const PACKS: &[Pack] = include!(concat!(env!("OUT_DIR"), "/packs.rs"));
#[derive(Clone, Copy, Debug)]
pub(crate) struct Active([bool; PACKS.len()]);
impl Default for Active {
    fn default() -> Self {
        Self([false; PACKS.len()])
    }
}
impl Active {
    pub fn read(enabled: impl Fn(&str) -> bool) -> Self {
        Self(std::array::from_fn(|i| enabled(PACKS[i].key)))
    }
    pub fn iter(&self) -> impl Iterator<Item = &'static Pack> + '_ {
        PACKS
            .iter()
            .zip(self.0)
            .filter_map(|(pack, on)| on.then_some(pack))
    }
}
#[cfg(test)]
pub(crate) fn find(id: u32) -> Option<&'static Pack> {
    PACKS.iter().find(|p| u32::from(p.id) == id)
}
impl Pack {
    fn lower(&self, c: char) -> char {
        self.letters
            .iter()
            .find(|l| l.1 == c)
            .map_or(c.to_ascii_lowercase(), |l| l.0)
    }
    fn upper(&self, c: char) -> char {
        self.letters
            .iter()
            .find(|l| l.0 == c)
            .map_or(c.to_ascii_uppercase(), |l| l.1)
    }
    pub fn accepts(&self, c: char) -> bool {
        c.is_ascii_alphabetic() || self.letters.iter().any(|l| l.0 == c || l.1 == c)
    }
    fn fold(&self, s: &str) -> String {
        s.chars()
            .map(|c| {
                self.letters
                    .iter()
                    .find(|l| l.0 == c || l.1 == c)
                    .map_or(c.to_ascii_lowercase(), |l| l.2)
            })
            .collect()
    }
    fn bucket(&self, key: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
        let data = if let [a @ b'a'..=b'z', b @ b'a'..=b'z', ..] = key.as_bytes() {
            let i = usize::from(*a - b'a') * 26 + usize::from(*b - b'a');
            &self.words[self.offsets[i]..self.offsets[i + 1]]
        } else {
            ""
        };
        data.lines().filter_map(|s| s.split_once('\t'))
    }
    pub fn exact(&self, text: &str) -> bool {
        let key = self.fold(text);
        self.bucket(&key).any(|(k, word)| {
            k == key
                && word
                    .chars()
                    .map(|c| self.lower(c))
                    .eq(text.chars().map(|c| self.lower(c)))
        })
    }
    pub fn known(&self, key: &str) -> bool {
        key.len() >= 4 && self.bucket(key).any(|(k, _)| k == key)
    }
    fn case(&self, input: &str, text: &str) -> String {
        if input.chars().all(char::is_uppercase) {
            return text.chars().map(|c| self.upper(c)).collect();
        }
        if input.starts_with(char::is_uppercase) {
            let mut chars = text.chars();
            if let Some(first) = chars.next() {
                return format!("{}{}", self.upper(first), chars.as_str());
            }
        }
        text.to_owned()
    }
    pub fn suggest(&self, text: &str, completions: bool, emoji: bool) -> Word {
        if text.len() > 80 || !text.chars().all(|c| self.accepts(c)) {
            return Word::suggest(text, completions, emoji);
        }
        let key = self.fold(text);
        let mut w = Word {
            prefix: text.to_owned(),
            ..Default::default()
        };
        if key.len() < 2 {
            return w;
        }
        if emoji && let Some(symbol) = crate::emoji::lookup(&key) {
            w.symbol = Some(symbol);
            w.items = vec![text.to_owned(), symbol.to_owned()];
            return w;
        }
        if !completions {
            return w;
        }
        // Prefer a missing accent to a longer completion. Leave correct words quiet.
        for (_, word) in self.bucket(&key).filter(|(k, _)| *k == key) {
            if word
                .chars()
                .map(|c| self.lower(c))
                .eq(text.chars().map(|c| self.lower(c)))
            {
                w.items.clear();
                return w;
            }
            if w.items.len() < 3 {
                w.items.push(self.case(text, word))
            }
        }
        if !w.items.is_empty() {
            return w;
        }
        for (_, word) in self
            .bucket(&key)
            .filter(|(k, _)| k.starts_with(&key))
            .take(3)
        {
            w.items.push(self.case(text, word));
        }
        if w.items.is_empty() && (4..=24).contains(&key.len()) {
            for (_, word) in self
                .bucket(&key)
                .filter(|(k, _)| one_edit(key.as_bytes(), k.as_bytes()))
                .take(3)
            {
                w.items.push(self.case(text, word));
            }
        }
        w
    }
    pub fn translations(
        &self,
        text: &str,
        output: impl Fn(String) -> String,
    ) -> Option<Vec<String>> {
        let latin = text.chars().all(|c| self.accepts(c));
        let folded = latin.then(|| self.fold(text));
        let mut values = Vec::new();
        for row in self.glossary.lines() {
            let mut fields = row.split('\t');
            let key = fields.next()?;
            if latin && folded.as_deref() != Some(key) {
                continue;
            }
            let word = fields.next()?;
            let zh = fields.next()?;
            let reading = fields.next()?;
            let line = if latin {
                format!("{}   ·   {reading}", output(zh.to_owned()))
            } else if text == zh {
                format!("{reading}   ·   {word}")
            } else {
                continue;
            };
            if !values.contains(&line) {
                values.push(line)
            }
            if values.len() == 5 {
                break;
            }
        }
        (!values.is_empty()).then_some(values)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turkish_accents_case_quiet_words_and_typos() {
        let tr = find(u16::from_be_bytes(*b"tr") as u32).unwrap();
        for (prefix, expected) in [
            ("merh", "merhaba"),
            ("Turkce", "Türkçe"),
            ("ISTANBUL", "İSTANBUL"),
            ("günay", "günaydın"),
            ("tesekkurler", "teşekkürler"),
            ("merhba", "merhaba"),
        ] {
            assert_eq!(
                tr.suggest(prefix, true, false)
                    .items
                    .first()
                    .map(String::as_str),
                Some(expected),
                "{prefix}"
            );
        }
        assert!(!tr.suggest("dünya", true, false).visible());
        assert!(!tr.suggest("merhaba", true, false).visible());
        assert!(!tr.suggest("merh", false, false).visible());
        assert_eq!(
            tr.translations("İstanbul", |s| s).unwrap()[0],
            "伊斯坦布尔   ·   yī sī tǎn bù ěr"
        );
        assert_eq!(
            tr.translations("你好", |s| s).unwrap()[0],
            "nǐ hǎo   ·   merhaba"
        );
    }
}
