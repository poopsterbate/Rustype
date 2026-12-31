//! Bounded Viterbi search over spans with valid Pinyin boundaries.
//! All scores are in eighths of a natural log. The borrowed word slices,
//! back pointers and small fixed beams avoid allocating each candidate path.
use crate::{
    dictionary::{self, Choice},
    resources::Resources,
};

const UNKNOWN: u16 = u16::MAX;
const WIDTH: usize = 6;
const HEADER: usize = 65536 * 4;

#[derive(Clone, Copy)]
struct Node<'a> {
    score: i32,
    ends: u64,
    text: &'a str,
    id: u16,
    parent: (u8, u8),
}
const EMPTY: Node<'static> = Node {
    score: i32::MIN,
    ends: 0,
    text: "",
    id: 0,
    parent: (0, 0),
};

fn offset(model: &[u8], id: usize) -> usize {
    let i = id * 4;
    HEADER
        + usize::from(model[i])
        + (usize::from(model[i + 1]) << 8)
        + (usize::from(model[i + 2]) << 16)
}
fn boost(model: &[u8], prev: u16, id: u16) -> i32 {
    if prev == UNKNOWN || id == UNKNOWN {
        return 0;
    }
    let n = prev as usize;
    let pairs = model[offset(model, n)..offset(model, n + 1)]
        .as_chunks::<3>()
        .0;
    if let Ok(k) = pairs.binary_search_by_key(&id, |p| u16::from_le_bytes([p[0], p[1]])) {
        i32::from(pairs[k][2])
    } else {
        0
    }
}
fn score(model: &[u8], id: u16, freq: u32, len: u32) -> i32 {
    if id != UNKNOWN {
        let penalty = if len == 1 && freq < 3000 { 28 } else { 0 };
        -i32::from(model[id as usize * 4 + 3]) - penalty
    } else {
        // Back off to the lexicon for rare words, names and longer phrases.
        -174 + 4 * (freq.max(1).ilog2() as i32) - if len == 1 { 29 } else { 0 }
    }
}

pub(crate) fn rank(resources: &Resources, code: &str, required: u64, valid: u64) -> Vec<Choice> {
    let model = resources.context();
    let n = code.len();
    if model.len() < HEADER || n < 4 {
        return Vec::new();
    }
    let mut beams = vec![[EMPTY; WIDTH]; n + 1];
    beams[0][0].score = 0;
    for i in 0..n {
        if beams[i][0].score == i32::MIN {
            continue;
        }
        let mut ends = valid & !((1u64 << (i + 1)) - 1);
        while ends != 0 {
            let j = ends.trailing_zeros() as usize;
            ends &= ends - 1;
            let need = (required & (u64::MAX >> (63 - j))) >> i & !1;
            let key = &code[i..j];
            for (text, bits, freq, id) in dictionary::tokens(resources, key, need).take(9) {
                let base = score(model, id, freq, bits.count_ones()) - 36;
                for k in 0..WIDTH {
                    let prev = beams[i][k];
                    if prev.score == i32::MIN {
                        break;
                    }
                    let delta = boost(model, prev.id, id) * 5 / 4;
                    let value = prev.score + base + if i == 0 { delta / 2 } else { delta };
                    let row = &mut beams[j];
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
        if root.score == i32::MIN || results.len() == 3 {
            break;
        }
        let mut parts = [""; 64];
        let mut pos = parts.len();
        let mut node = root;
        while !node.text.is_empty() {
            pos -= 1;
            parts[pos] = node.text;
            node = beams[node.parent.0 as usize][node.parent.1 as usize];
        }
        let text = parts[pos..].concat();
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
