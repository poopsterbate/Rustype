//! A per-engine FIFO of dictionary first pages. The ring holds rendered
//! hints and candidates, never the original input, literals or English.
//! Navigation expands an abbreviated page through the regular ranker.
use crate::{dictionary::Choice, engine::PAGE};
use std::time::{Duration, Instant};
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
};

const BYTES: usize = 36 * 1024;
const COUNT: usize = 512;

#[derive(Default)]
pub(crate) struct Recent {
    hash: RandomState,
    pub prefix_only: bool,
    entries: VecDeque<Entry>,
    data: Vec<u8>,
    current: Option<Entry>,
    last: Option<Instant>,
}
#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    start: u16,
    hint: u16,
    end: u16,
    group: u8,
    limit: u8,
}
impl Recent {
    pub fn clear_current(&mut self) {
        self.current = None;
        self.prefix_only = false;
    }
    pub fn pages(&self) -> Option<usize> {
        self.current.map(|e| {
            let at = e.start as usize;
            u16::from_le_bytes([self.data[at], self.data[at + 1]]) as usize
        })
    }
    pub fn hint(&self) -> Option<&str> {
        let e = self.current?;
        std::str::from_utf8(&self.data[e.hint as usize..e.end as usize]).ok()
    }
    // Exact matches, longer prefixes, predictions and initials for a
    // learned spelling always share its first letter. A deferred write
    // must not alter the page already on screen.
    pub fn changed(&mut self, code: &str) {
        let group = self.hash.hash_one(code.as_bytes()[0]) as u8;
        for e in &mut self.entries {
            if e.group == group && code.len() <= usize::from(e.limit) {
                e.key = 0;
            }
        }
    }
    pub fn key(&mut self, code: &str, flags: u8, version: i64) -> u64 {
        let now = Instant::now();
        if self
            .last
            .replace(now)
            .is_some_and(|last| now.duration_since(last) >= Duration::from_secs(60))
        {
            self.entries.clear();
            self.data.fill(0);
            self.hash = RandomState::new();
        }
        self.hash.hash_one((code, flags, version)).max(1)
    }
    pub fn restore(&mut self, key: u64, choices: &mut Vec<Choice>) -> bool {
        let Some(&e) = self.entries.iter().rev().find(|e| e.key == key) else {
            return false;
        };
        let mut data = &self.data[e.start as usize + 2..e.hint as usize];
        choices.clear();
        while !data.is_empty() {
            let width = data[0] as usize;
            let end = 3 + width + data[1] as usize;
            let next = end + data[2] as usize;
            let text = std::str::from_utf8(&data[3 + width..end])
                .unwrap()
                .to_owned();
            let prediction =
                (next != end).then(|| std::str::from_utf8(&data[end..next]).unwrap().to_owned());
            let mut bits = [0; 8];
            bits[..width].copy_from_slice(&data[3..3 + width]);
            let ends = u64::from_le_bytes(bits);
            choices.push(Choice {
                text,
                prediction,
                ends,
            });
            data = &data[next..];
        }
        self.current = Some(e);
        true
    }
    pub fn remember(&mut self, key: u64, code: &str, choices: &[Choice], hint: &str) {
        let mut len = hint.len() + 2;
        for c in choices.iter().take(PAGE) {
            if c.ends == 0
                || c.text.is_ascii()
                || c.text.len() > 255
                || c.prediction.as_ref().is_some_and(|s| s.len() > 255)
            {
                return;
            }
            len +=
                3 + c.len() / 8 + 1 + c.text.len() + c.prediction.as_ref().map_or(0, String::len);
        }
        if len > BYTES || choices.is_empty() {
            return;
        }
        let tail = self.entries.back().map_or(0, |e| e.end as usize);
        let wrap = tail + len > BYTES;
        let start = if wrap { 0 } else { tail };
        let end = start + len;
        // Insertion is sequential. Drop overlapping records from the old
        // lap before reusing their bytes, including any skipped tail.
        while self.entries.front().is_some_and(|old| {
            self.entries.len() >= COUNT
                || (wrap && old.start as usize >= tail)
                || ((old.start as usize) < end && start < old.end as usize)
        }) {
            self.entries.pop_front();
        }
        if self.data.is_empty() {
            self.data.reserve_exact(BYTES);
            self.entries.reserve_exact(COUNT);
        }
        if self.data.len() < end {
            self.data.resize(end, 0);
        }
        let pages = choices.len().div_ceil(PAGE) as u16;
        self.data[start..start + 2].copy_from_slice(&pages.to_le_bytes());
        let mut at = start + 2;
        for c in choices.iter().take(PAGE) {
            let pred = c.prediction.as_deref().unwrap_or("");
            let width = c.len() / 8 + 1;
            self.data[at..at + 3].copy_from_slice(&[
                width as u8,
                c.text.len() as u8,
                pred.len() as u8,
            ]);
            self.data[at + 3..at + 3 + width].copy_from_slice(&c.ends.to_le_bytes()[..width]);
            at += 3 + width;
            self.data[at..at + c.text.len()].copy_from_slice(c.text.as_bytes());
            at += c.text.len();
            self.data[at..at + pred.len()].copy_from_slice(pred.as_bytes());
            at += pred.len();
        }
        self.data[at..end].copy_from_slice(hint.as_bytes());
        let entry = Entry {
            key,
            start: start as u16,
            hint: at as u16,
            end: end as u16,
            group: self.hash.hash_one(code.as_bytes()[0]) as u8,
            // An exact page didn't query completions or initials. Learning
            // a longer spelling cannot affect any of its prefix matches.
            limit: if self.prefix_only {
                code.len() as u8
            } else {
                u8::MAX
            },
        };
        self.entries.push_back(entry);
        self.current = Some(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_pages_remain_intact() {
        let mut cache = Recent::default();
        let mut restored = Vec::new();
        for i in 1..=12000_u64 {
            let pages = 1 + (i % 13) as usize;
            let candidate = Choice {
                text: "字".repeat(1 + (i % 61) as usize),
                prediction: Some(format!("p{i}")),
                ends: 1 << (i % 63 + 1),
            };
            cache.remember(i, "zi", &vec![candidate; pages], &format!("提示{i}"));
            assert!(cache.entries.len() <= COUNT && cache.data.len() <= BYTES);
            if i % 127 == 0 {
                for k in cache.entries.front().unwrap().key..=i {
                    assert!(cache.restore(k, &mut restored));
                    let count = 1 + (k % 13) as usize;
                    assert_eq!(cache.pages(), Some(count.div_ceil(PAGE)));
                    assert_eq!(restored.len(), count.min(PAGE));
                    assert_eq!(cache.hint().unwrap(), format!("提示{k}"));
                    for c in &restored {
                        assert_eq!(c.text, "字".repeat(1 + (k % 61) as usize));
                        assert_eq!(c.prediction.as_ref().unwrap(), &format!("p{k}"));
                        assert_eq!(c.ends, 1 << (k % 63 + 1));
                    }
                }
            }
        }
    }

    #[test]
    fn skip_literal_pages_and_discard_stale_results() {
        let mut cache = Recent::default();
        let mut out = Vec::new();
        let key = cache.key("ni", 0, 0);
        let mut c = Choice {
            text: "hello".into(),
            prediction: None,
            ends: 4,
        };
        cache.remember(key, "ni", std::slice::from_ref(&c), "");
        assert!(cache.data.is_empty());
        c.text = "你".into();
        cache.remember(key, "ni", &[c], "nǐ");
        cache.clear_current();
        cache.last = Instant::now().checked_sub(Duration::from_secs(61));
        cache.key("ni", 0, 0);
        assert!(!cache.restore(key, &mut out));
    }
}
