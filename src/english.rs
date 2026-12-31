//! Local English suggestions. Nothing from English input is written to
//! the personalization database.
use crate::engine::View;

static WORDS: &str = include_str!(concat!(env!("OUT_DIR"), "/en.txt"));
static OFFSETS: [usize; 1353] = include!(concat!(env!("OUT_DIR"), "/en_offsets.rs"));
static COMMON: &str = include_str!(concat!(env!("OUT_DIR"), "/en_common.txt"));

fn bucket(key: &str, include_extra: bool) -> &'static str {
    let [a, b, ..] = key.as_bytes() else {
        return "";
    };
    let i = ((a - b'a') as usize * 26 + (b - b'a') as usize) * 2;
    &WORDS[OFFSETS[i]..OFFSETS[i + 1 + usize::from(include_extra)]]
}
pub(crate) fn listed(key: &str) -> bool {
    bucket(key, true).lines().any(|word| word == key) || (key.len() <= 3 && known(key))
}
// Only an exact entry can opt into automatic English. Suggestions and
// spelling repairs are intentionally separate from this decision.
pub fn known(key: &str) -> bool {
    // The completion list also contains names, abbreviations and bits of
    // speech. Do not let short fragments such as "com" take over a word.
    if !key.bytes().all(|b| b.is_ascii_lowercase()) {
        return false;
    }
    if key.len() == 3 {
        const SHORT: &str = "act add age ago air all and any app are arm art ask ate bad bag bar bat bed big bit box boy bus buy bye can car cat cut day did die dog dry ear eat egg end eye far fat few fit fly for fun get god got guy had has her him his hit hot how ice job key kid law lay let lie lot low man may men met mom new nor not now off old one our out own pay pen pet put red run sad say see she sit six sky son sun ten the too top try two usa use war was way who why win won yes yet you";
        return SHORT.split_ascii_whitespace().any(|s| s == key);
    }
    (4..=24).contains(&key.len())
        && key.contains(['a', 'e', 'i', 'o', 'u', 'y'])
        && !key
            .as_bytes()
            .windows(3)
            .any(|w| w[0] == w[1] && w[1] == w[2])
        && bucket(key, false).lines().any(|w| w == key)
}

// One missing, extra or substituted letter, or a pair typed out of order.
pub(crate) fn one_edit(a: &[u8], b: &[u8]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let n = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let (x, y) = (&a[n..], &b[n..]);
    match x.len().cmp(&y.len()) {
        std::cmp::Ordering::Greater => &x[1..] == y,
        std::cmp::Ordering::Less => x == &y[1..],
        std::cmp::Ordering::Equal => {
            !x.is_empty()
                && (x[1..] == y[1..]
                    || (x.len() >= 2 && x[0] == y[1] && x[1] == y[0] && x[2..] == y[2..]))
        }
    }
}
fn conventional(key: &str) -> Option<&'static str> {
    Some(match key {
        "teh" => "the",
        "helo" | "hellp" => "hello",
        "wrold" | "wolrd" => "world",
        "recieve" => "receive",
        "thier" => "their",
        "freind" => "friend",
        "definately" => "definitely",
        "alot" => "a lot",
        "im" => "I'm",
        "ive" => "I've",
        "idk" => "I don't know",
        "dont" => "don't",
        "cant" => "can't",
        "wont" => "won't",
        "isnt" => "isn't",
        "hasnt" => "hasn't",
        "didnt" => "didn't",
        "doesnt" => "doesn't",
        "wouldnt" => "wouldn't",
        "shouldnt" => "shouldn't",
        "youre" => "you're",
        "theyre" => "they're",
        "thats" => "that's",
        "whats" => "what's",
        _ => return None,
    })
}
fn casing(original: &str, replacement: &str) -> String {
    if original.bytes().all(|b| b.is_ascii_uppercase()) {
        return replacement.to_ascii_uppercase();
    }
    let mut word = replacement.to_string();
    if original.as_bytes()[0].is_ascii_uppercase() {
        word[..1].make_ascii_uppercase();
    }
    word
}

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
    pub(crate) items: Vec<String>,
}

impl Word {
    pub fn suggest(text: &str, completions: bool, emoji: bool) -> Self {
        let mut word = Self::default();
        if text.len() > 80 {
            return word;
        }
        if !text.bytes().all(|b| b.is_ascii_alphabetic()) {
            // Keep at most the two words touching this punctuation mark.
            // Offer spacing/case repairs via Tab, never by changing Space.
            if completions
                && let Some(i) = text.find([',', '.', '!', '?', ':', ';'])
                && i > 0
                && text[..i].bytes().all(|c| c.is_ascii_alphabetic())
                && text[i + 1..].bytes().all(|c| c.is_ascii_alphabetic())
            {
                word.prefix.push_str(text);
                let mut tail = text[i + 1..].to_owned();
                if !tail.is_empty() {
                    if matches!(text.as_bytes()[i], b'.' | b'!' | b'?') {
                        tail[..1].make_ascii_uppercase();
                    }
                    word.items.push(format!("{} {tail}", &text[..=i]));
                }
            }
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
        let bucket = bucket(&key, true);
        if completions {
            if let Some(repair) = conventional(&key) {
                word.items.push(casing(text, repair));
                return word;
            }
            // Check the entire bucket before taking the first three matches.
            // A valid word can rank below several longer completions. Keep
            // tracking so a later letter or punctuation can still use it.
            if matches!(
                key.as_str(),
                "am" | "an"
                    | "as"
                    | "at"
                    | "be"
                    | "by"
                    | "do"
                    | "go"
                    | "he"
                    | "if"
                    | "in"
                    | "is"
                    | "it"
                    | "me"
                    | "my"
                    | "no"
                    | "of"
                    | "oh"
                    | "ok"
                    | "on"
                    | "or"
                    | "so"
                    | "to"
                    | "up"
                    | "us"
                    | "we"
            ) || bucket.lines().any(|w| w == key)
            {
                return word;
            }
            for candidate in bucket.lines().filter(|s| s.starts_with(&key)) {
                word.items.push(complete(text, candidate));
                if word.items.len() == 3 {
                    break;
                }
            }
            if word.items.is_empty() && (4..=24).contains(&key.len()) {
                // For an early typo (e.g. "unmber"), reuse the small list
                // of common words. Keep the normal two-letter lookup for
                // everything else. Neither path influences mode detection.
                let common = if (5..=8).contains(&key.len()) {
                    COMMON
                } else {
                    ""
                };
                let early = common.lines().filter(|s| !s.starts_with(&key[..2]));
                for candidate in self::bucket(&key, false)
                    .lines()
                    .chain(early)
                    .filter(|s| one_edit(key.as_bytes(), s.as_bytes()))
                    .take(3)
                {
                    word.items.push(casing(text, candidate));
                }
            }
        } else if !(emoji && crate::emoji::possible(&key)) {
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
        self.items.get(slot)?.strip_prefix(&self.prefix)
    }
    pub fn replacement(&self, slot: usize) -> Option<&str> {
        let item = self.items.get(slot)?;
        (self.symbol.is_none() && !item.starts_with(&self.prefix)).then_some(item)
    }
    pub fn view(&self) -> View {
        View {
            reading: self.prefix.clone(),
            hint: self
                .suffix(0)
                .unwrap_or(if self.replacement(0).is_some() {
                    " →"
                } else {
                    ""
                })
                .to_owned(),
            items: self.items.clone(),
            selected: 0,
            page: 0,
            pages: 1,
            english: self.symbol.is_none(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_words_do_not_offer_longer_words() {
        for text in [
            "icon", "ICON", "Icon", "iconic", "number", "it", "in", "hell", "Hangzhou", "Zhejiang",
        ] {
            let w = Word::suggest(text, true, true);
            assert!(w.tracking() && !w.visible(), "{text} {:?}", w.items);
        }
        assert_eq!(Word::suggest("Hangzho", true, true).suffix(0), Some("u"));
        assert!(!known("hangzhou"));
    }
    #[test]
    fn completions_and_spelling_suggestions() {
        let w = Word::suggest("numbe", true, true);
        assert_eq!(w.suffix(0), Some("r"));
        for text in [
            "numbar", "numbr", "numbber", "numbre", "unmber", "nymber", "nmber",
        ] {
            let w = Word::suggest(text, true, true);
            assert_eq!(w.replacement(0), Some("number"), "{text}: {:?}", w.items);
            assert!(!known(text));
            assert!(!Word::suggest(text, false, false).visible());
        }
        for (text, expected) in [("Numbar", "Number"), ("NUMBAR", "NUMBER")] {
            assert_eq!(
                Word::suggest(text, true, true).replacement(0),
                Some(expected)
            );
        }
        assert_eq!(Word::suggest("number", true, true).replacement(0), None);
    }
}
