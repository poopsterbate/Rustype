//! A per-engine FIFO of dictionary first pages. The ring holds rendered
//! hints and candidates, never the original input, literals or English.
//! Navigation expands an abbreviated page through the regular ranker.
use crate::{dictionary::Choice, engine::PAGE};
use std::time::{Duration, Instant};
use std::{
    collections::VecDeque,
    hash::{BuildHasher, RandomState},
};

const BYTES: usize = 32 * 1024;
const BUCKETS: usize = 512;
const COUNT: usize = 512;

#[derive(Default)]
pub(crate) struct Recent {
    hash: RandomState,
    pub prefix_only: bool,
    pub deferred: usize,
    entries: VecDeque<Entry>,
    heads: Vec<u16>,
    serial: u16,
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
        self.deferred = 0;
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
            self.heads.fill(0);
            self.serial = 0;
            self.hash = RandomState::new();
        }
        self.hash.hash_one((code, flags, version)).max(1)
    }
    // Each bucket points to its newest entry. Relative distances always go
    // backwards, even after the serial wraps. A stale head can only cost an
    // extra comparison, and full keys are checked before a page is reused.
    fn find(&self, key: u64) -> Option<Entry> {
        let head = *self.heads.get(key as usize % BUCKETS)?;
        let mut age = self.serial.wrapping_sub(head) as usize;
        while age < self.entries.len() {
            let e = self.entries[self.entries.len() - 1 - age];
            if e.key == key {
                return Some(e);
            }
            let at = e.start as usize + 2;
            age += usize::from(u16::from_le_bytes([self.data[at], self.data[at + 1]])) + 1;
        }
        None
    }
    pub fn restore(&mut self, key: u64, code: &str, choices: &mut Vec<Choice>) -> bool {
        let Some(e) = self.find(key) else {
            return false;
        };
        let mut data = &self.data[e.start as usize + 4..e.hint as usize];
        let mut used = 0;
        while !data.is_empty() {
            // Header: boundary mask width, text bytes, prediction bytes.
            // The high bits mark BMP text and a shared prediction prefix.
            let width = usize::from(data[0] & 127);
            let packed = data[0] & 128 != 0;
            let suffix = data[2] & 128 != 0;
            let pred = usize::from(data[2] & 127);
            let header = 3;
            let end = header + width + data[1] as usize;
            let next = end + pred;
            let text = &data[header + width..end];
            let prediction =
                (suffix || next != end).then(|| std::str::from_utf8(&data[end..next]).unwrap());
            let mut bits = [0; 8];
            bits[..width].copy_from_slice(&data[header..header + width]);
            let ends = u64::from_le_bytes(bits);
            if used == choices.len() {
                choices.push(Choice {
                    text: String::new(),
                    prediction: None,
                    ends,
                });
            }
            let c = &mut choices[used];
            if packed {
                c.text.clear();
                c.text.reserve(text.len() / 2 * 3);
                for b in text.as_chunks::<2>().0 {
                    c.text
                        .push(char::from_u32(u16::from_le_bytes(*b) as u32).unwrap());
                }
            } else {
                std::str::from_utf8(text).unwrap().clone_into(&mut c.text);
            }
            c.ends = ends;
            if let Some(pred) = prediction {
                let value = c.prediction.get_or_insert_default();
                value.clear();
                if suffix {
                    value.push_str(code);
                }
                value.push_str(pred);
            } else {
                c.prediction = None;
            }
            used += 1;
            data = &data[next..];
        }
        choices.truncate(used);
        self.current = Some(e);
        true
    }
    pub fn remember(&mut self, key: u64, code: &str, choices: &[Choice], hint: &str) {
        let mut len = hint.len() + 4;
        let mut sizes = [0; PAGE];
        for (size, c) in sizes.iter_mut().zip(choices) {
            if c.ends == 0
                || c.text.is_ascii()
                || c.text.len() > 255
                || c.prediction.as_ref().is_some_and(|s| s.len() > 127)
            {
                return;
            }
            let pred = c
                .prediction
                .as_deref()
                .map_or(0, |s| s.strip_prefix(code).unwrap_or(s).len());
            // Store three-byte BMP scalars as u16. Preserve emoji,
            // supplementary ideographs and mixed text as ordinary UTF-8.
            *size = if c.text.chars().all(|ch| ch.len_utf8() == 3) {
                c.text.len() / 3 * 2
            } else {
                c.text.len()
            };
            len += 3 + c.len() / 8 + 1 + *size + pred;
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
            self.heads.resize(BUCKETS, 0);
        }
        if self.data.len() < end {
            self.data.resize(end, 0);
        }
        let pages = (choices.len() + self.deferred).div_ceil(PAGE) as u16;
        self.data[start..start + 2].copy_from_slice(&pages.to_le_bytes());
        let head = &mut self.heads[key as usize % BUCKETS];
        self.data[start + 2..start + 4]
            .copy_from_slice(&self.serial.wrapping_sub(*head).to_le_bytes());
        self.serial = self.serial.wrapping_add(1);
        *head = self.serial;
        let mut at = start + 4;
        for (size, c) in sizes.into_iter().zip(choices) {
            let full = c.prediction.as_deref().unwrap_or("");
            let (pred, flag) = full.strip_prefix(code).map_or((full, 0), |s| (s, 128));
            let width = c.len() / 8 + 1;
            let packed = size != c.text.len();
            self.data[at] = width as u8 | ((packed as u8) << 7);
            self.data[at + 1] = size as u8;
            self.data[at + 2] = pred.len() as u8 | flag;
            at += 3;
            self.data[at..at + width].copy_from_slice(&c.ends.to_le_bytes()[..width]);
            at += width;
            if packed {
                for (dest, ch) in self.data[at..at + size]
                    .as_chunks_mut::<2>()
                    .0
                    .iter_mut()
                    .zip(c.text.chars())
                {
                    dest.copy_from_slice(&(ch as u16).to_le_bytes());
                }
            } else {
                self.data[at..at + size].copy_from_slice(c.text.as_bytes());
            }
            at += size;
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
                    assert!(cache.restore(k, "zi", &mut restored));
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
    fn page_round_trips_mixed_scripts_and_supplementary_characters() {
        let mut cache = Recent::default();
        let mut out = Vec::new();
        for (i, text) in ["你好", "𠮷", "🇨🇳", "拼音A", "测试𠮷"]
            .into_iter()
            .enumerate()
        {
            let item = Choice {
                text: text.to_owned(),
                prediction: Some("nihaowoshizhongguoren".to_owned()),
                ends: 36,
            };
            cache.remember(i as u64 + 1, "ni", &[item], "nǐ");
            assert!(cache.restore(i as u64 + 1, "ni", &mut out));
            assert_eq!(out[0].text, text);
            assert_eq!(out[0].prediction.as_deref(), Some("nihaowoshizhongguoren"));
        }
    }

    #[test]
    fn colliding_buckets_survive_eviction_and_serial_wrap() {
        let mut cache = Recent {
            serial: u16::MAX - 2,
            ..Default::default()
        };
        let mut out = Vec::new();
        let c = Choice {
            text: "你好".into(),
            prediction: Some("nihao".into()),
            ends: 36,
        };
        for i in 1..=COUNT as u64 + 1 {
            cache.remember(i * BUCKETS as u64, "nih", std::slice::from_ref(&c), "ao");
        }
        assert!(!cache.restore(BUCKETS as u64, "nih", &mut out));
        assert!(cache.restore(2 * BUCKETS as u64, "nih", &mut out));
        assert_eq!(out[0].prediction.as_deref(), Some("nihao"));
        cache.changed("nihao");
        assert!(!cache.restore(2 * BUCKETS as u64, "nih", &mut out));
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
        assert!(!cache.restore(key, "ni", &mut out));
    }
}
