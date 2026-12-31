//! Opt-in Latin-script dictionaries. The default English path stays unchanged.
use crate::english::{Word, one_edit};

#[path = "../native/languages.rs"]
pub(crate) mod languages;
use languages::Data;
use std::sync::OnceLock;
pub(crate) struct Pack {
    #[cfg_attr(not(windows), allow(dead_code))]
    pub name: &'static str,
    data: Data,
}
impl std::ops::Deref for Pack {
    type Target = Data;
    fn deref(&self) -> &Data {
        &self.data
    }
}
static CACHE: [OnceLock<Box<Pack>>; 676] = [const { OnceLock::new() }; 676];
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Active([u16; languages::MAX]);
impl Active {
    pub fn read(enabled: impl Fn(&str) -> bool) -> Self {
        let mut result = Self::default();
        for (n, info) in languages::installed()
            .into_iter()
            .filter(|p| enabled(&p.key()))
            .enumerate()
        {
            let slot = &CACHE[info.ordinal];
            if slot.get().is_none() {
                if let Some(data) = info.data().and_then(|s| languages::parse(&s)) {
                    let _ = slot.set(Box::new(Pack {
                        name: info.name,
                        data,
                    }));
                }
            }
            result.0[n] = (info.ordinal + 1) as u16;
        }
        result
    }
    pub fn iter(&self) -> impl Iterator<Item = &'static Pack> + '_ {
        self.0
            .iter()
            .take_while(|&&i| i != 0)
            .filter_map(|&i| CACHE[usize::from(i) - 1].get().map(Box::as_ref))
    }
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
    fn bucket(&self, key: &str) -> impl Iterator<Item = (&str, &str)> {
        let data = if let [a @ b'a'..=b'z', b @ b'a'..=b'z', ..] = key.as_bytes() {
            let i = usize::from(*a - b'a') * 26 + usize::from(*b - b'a');
            &self.words[self.offsets[i]..self.offsets[i + 1]]
        } else {
            ""
        };
        data.lines().filter_map(|s| s.split_once('\t'))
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
                w.exact = true;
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
    fn independent_language() {
        let p=Pack{name:"Sample",data:languages::parse("Rustype language 1\txx\tSample\nL\téÉ\te\nG\tcafe\tcafé\t咖啡\tkā fēi\nW\tcafe\tcafé\n").unwrap()};
        assert!(p.known("cafe"));
        assert_eq!(p.suggest("Cafe", true, false).items, ["Café"]);
        assert!(p.suggest("café", true, false).items.is_empty());
        assert!(p.translations("咖啡", |s| s).unwrap()[0].contains("café"));
    }
    #[test]
    fn external_pack_smoke() {
        let Ok(path) = std::env::var("RUSTYPE_TEST_PACK") else {
            return;
        };
        let s = std::fs::read_to_string(path).unwrap();
        let data = languages::parse(&s).unwrap();
        let p = Pack {
            name: "Example",
            data,
        };
        assert!(p.offsets.is_sorted());
        assert_eq!(p.offsets[676], p.words.len());
        for row in p.words.lines() {
            let (k, w) = row.split_once('\t').unwrap();
            assert_eq!(p.fold(w), k);
            assert!(p.bucket(k).any(|(_, word)| word == w));
        }
        for row in p.glossary.lines() {
            let word = row.split('\t').nth(1).unwrap();
            assert!(p.translations(word, |s| s).is_some());
        }
    }
}
