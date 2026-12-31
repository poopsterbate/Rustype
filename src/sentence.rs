//! Bounded Viterbi search over spans with valid Pinyin boundaries.
//! All scores are in eighths of a natural log. The borrowed word slices,
//! back pointers and small fixed beams avoid allocating each candidate path.
use crate::{
    dictionary::{self, Choice},
    resources::Resources,
};

const UNKNOWN: u16 = u16::MAX;
const WIDTH: usize = 16;
const STRIDE: usize = 7;
const CLASSES: usize = 65536 * STRIDE;
const HEADER: usize = CLASSES + 65536;

#[derive(Clone, Copy)]
struct Node<'a> {
    score: i32,
    ends: u64,
    text: &'a [u8],
    id: u16,
    parent: (u8, u8),
}
const EMPTY: Node<'static> = Node {
    score: i32::MIN,
    ends: 0,
    text: &[],
    id: 0,
    parent: (0, 0),
};

fn offset(model: &[u8], id: usize) -> usize {
    let i = id * STRIDE;
    HEADER
        + usize::from(model[i])
        + (usize::from(model[i + 1]) << 8)
        + (usize::from(model[i + 2]) << 16)
}
// Skip to the last block whose preceding ID is smaller than the target.
// Each block holds at most 32 delta-coded transitions.
fn residual(row: &[u8], id: u16) -> i32 {
    if row.is_empty() {
        return 0;
    }
    let read = |data: &[u8]| u16::from_le_bytes([data[0], data[1]]);
    let (skip, body) = row[2..].split_at(usize::from(read(row)) * 4);
    let blocks = skip.as_chunks::<4>().0;
    let k = blocks.partition_point(|p| read(p) < id);
    let (mut prev, mut pos) = if k == 0 {
        (0, 0)
    } else {
        let entry = &blocks[k - 1];
        (read(entry), usize::from(read(&entry[2..])))
    };
    while pos < body.len() {
        let b = body[pos];
        pos += 1;
        let mut gap = u16::from((b & 127) >> 3);
        if b >= 128 {
            let second = body[pos];
            pos += 1;
            gap |= u16::from(second & 127) << 4;
            if second >= 128 {
                gap |= u16::from(body[pos]) << 11;
                pos += 1;
            }
        }
        prev += gap + 1;
        if prev >= id {
            return if prev == id {
                8 * (i32::from(b & 7) + 1)
            } else {
                0
            };
        }
    }
    0
}
fn boost(model: &[u8], prev: u16, id: u16, base: i32, floor: i32) -> i32 {
    if prev == UNKNOWN {
        return 0;
    }
    let n = prev as usize;
    let backoff = -i32::from(model[n * STRIDE + 6]);
    if id == UNKNOWN {
        return backoff;
    }
    let left = model[n * STRIDE + 4] as usize;
    let right = model[id as usize * STRIDE + 5] as usize;
    let class = model[CLASSES + left * 256 + right] as i8;
    let score = backoff + i32::from(class);
    // The three stored weight bits can add at most 64 points. A tie
    // cannot displace an existing path, so skip those model reads.
    if base + score + 64 <= floor {
        return score;
    }
    score + residual(&model[offset(model, n)..offset(model, n + 1)], id)
}
fn score(model: &[u8], id: u16, freq: u32, len: u32) -> i32 {
    let prior = if id != UNKNOWN {
        -i32::from(model[id as usize * STRIDE + 3])
    } else {
        // Back off to the lexicon for rare words, names and longer phrases.
        -174 + 4 * (freq.max(1).ilog2() as i32) - if len == 1 { 32 } else { 0 }
    };
    prior - 40 - 16 * len as i32
}

pub(crate) fn rank(
    resources: &Resources,
    code: &str,
    required: u64,
    valid: u64,
    spans: &[u64; 64],
) -> Vec<Choice> {
    let model = resources.context();
    let n = code.len();
    if model.len() < HEADER || n < 4 {
        return Vec::new();
    }
    // Compositions have at most 63 letters. Bound the workspace independently of the lexicon.
    let mut beams = [[EMPTY; WIDTH]; 64];
    beams[0][0].score = 0;
    for i in 0..n {
        if beams[i][0].score == i32::MIN {
            continue;
        }
        // Paths ending in the same word share the next transition.
        // Keep their distinct text and scores while reading the model once.
        let mut first = [0; WIDTH];
        for (k, slot) in first.iter_mut().enumerate() {
            if beams[i][k].score == i32::MIN {
                break;
            }
            *slot = beams[i][..k]
                .iter()
                .position(|node| node.id == beams[i][k].id)
                .unwrap_or(k);
        }
        let mut ends = valid & spans[i];
        while ends != 0 {
            let j = ends.trailing_zeros() as usize;
            ends &= ends - 1;
            let need = (required & (u64::MAX >> (63 - j))) >> i & !1;
            let key = &code[i..j];
            for (text, bits, freq, id, only) in dictionary::tokens(resources, key, need).take(24) {
                let base = score(model, id, freq, bits.count_ones())
                    - dictionary::reading_cost(resources.symbols(), text)
                    - if only {
                        if freq == 0 { 32 } else { 8 }
                    } else if text.len() > 2 && freq < 32 {
                        12
                    } else {
                        0
                    };
                let mut deltas = [0; WIDTH];
                for k in 0..WIDTH {
                    let prev = beams[i][k];
                    if prev.score == i32::MIN {
                        break;
                    }
                    let row = &mut beams[j];
                    let value = prev.score + base;
                    // The paths are in decreasing score order. If the first
                    // one was pruned, no later duplicate can make the cut.
                    if first[k] == k {
                        deltas[k] = boost(model, prev.id, id, value, row[WIDTH - 1].score);
                    }
                    let value = value + deltas[first[k]];
                    if value <= row[WIDTH - 1].score {
                        continue;
                    }
                    let pos = row.partition_point(|x| x.score >= value);
                    row.copy_within(pos..WIDTH - 1, pos + 1);
                    row[pos] = Node {
                        score: value,
                        ends: prev.ends | (bits << i),
                        id,
                        text,
                        parent: (i as u8, k as u8),
                    };
                }
            }
        }
    }
    let mut results: Vec<Choice> = Vec::new();
    for root in beams[n] {
        if root.score == i32::MIN || results.len() == crate::engine::PAGE {
            break;
        }
        let mut parts = [&[][..]; 64];
        let mut pos = parts.len();
        let mut node = root;
        while !node.text.is_empty() {
            pos -= 1;
            parts[pos] = node.text;
            node = beams[node.parent.0 as usize][node.parent.1 as usize];
        }
        let mut text = String::with_capacity(root.ends.count_ones() as usize * 3);
        for part in &parts[pos..] {
            dictionary::append(resources.symbols(), part, &mut text);
        }
        if !results.iter().any(|r| r.text == text) {
            results.push(Choice {
                text,
                ends: root.ends,
                prediction: None,
            });
        }
    }
    results
}

#[test]
fn every_compressed_transition_is_searchable() {
    let r = Resources::default();
    let model = r.context();
    assert_eq!(offset(model, 65535), model.len());
    for i in 0..65535 {
        let row = &model[offset(model, i)..offset(model, i + 1)];
        if row.is_empty() {
            continue;
        }
        let skip = u16::from_le_bytes([row[0], row[1]]) as usize;
        let mut stream = row[2 + 4 * skip..].iter();
        let mut prev = 0;
        while let Some(&b) = stream.next() {
            let mut value = u32::from(b & 127);
            let mut next = b;
            let mut shift = 7;
            while next & 128 != 0 {
                next = *stream.next().unwrap();
                value |= u32::from(next & 127) << shift;
                shift += 7;
            }
            let id = prev + 1 + (value >> 3);
            assert!(id < 65535);
            assert_eq!(residual(row, id as u16), ((value & 7) + 1) as i32 * 8);
            if id > prev + 1 {
                assert_eq!(residual(row, (id - 1) as u16), 0);
            }
            prev = id;
        }
    }
}
