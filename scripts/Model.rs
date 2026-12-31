//! Rebuild the offline counts from data-v10. See data/CONTEXT.md.
//! No text examples, typed data or benchmark inputs are used by this tool.
use std::{env, fs};
fn u32at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn main() {
    let bytes = fs::read(env::args_os().nth(1).expect("lm.qj path")).unwrap();
    assert_eq!(&bytes[..8], b"QINGJIAN");
    let section = |tag: &[u8]| {
        let entry = bytes[32..272]
            .chunks_exact(24)
            .find(|r| &r[..4] == tag)
            .unwrap();
        let at = u32at(entry, 8) as usize;
        &bytes[at..at + u32at(entry, 16) as usize]
    };
    let words = section(b"WORD");
    let entries: Vec<_> = section(b"ENTR")
        .chunks_exact(12)
        .map(|r| {
            let at = u32at(r, 0) as usize;
            let len = u16::from_le_bytes([r[8], r[9]]) as usize;
            (
                std::str::from_utf8(&words[at..at + len]).unwrap(),
                u32at(r, 4),
            )
        })
        .collect();
    assert_eq!(entries[0].0, "<s>");
    let mut selected: Vec<_> = (0..entries.len())
        .filter(|&i| i == 0 || entries[i].0.chars().all(|c| ('㐀'..='鿿').contains(&c)))
        .collect();
    selected.sort_by_key(|&i| std::cmp::Reverse(entries[i].1));
    selected.truncate(65535);
    let mut ids = vec![u16::MAX; entries.len()];
    let mut vocab = String::new();
    for (id, &i) in selected.iter().enumerate() {
        ids[i] = id as u16;
        vocab.push_str(entries[i].0);
        vocab.push('\n');
    }
    let offsets = section(b"OFFS");
    let links = section(b"SUCC");
    let mut rows = vec![Vec::new(); selected.len()];
    let mut cols = rows.clone();
    let mut counts = vec![(0., 0.); selected.len()];
    for (id, &i) in selected.iter().enumerate() {
        let start = u32at(offsets, 4 * i) as usize;
        let end = u32at(offsets, 4 * i + 4) as usize;
        let mut sum = 0.;
        for edge in links[8 * start..8 * end].chunks_exact(8) {
            let other = ids[u32at(edge, 0) as usize];
            let count = u32at(edge, 4) as f32;
            sum += count;
            if other != u16::MAX {
                rows[id].push((other as u32, count));
                cols[other as usize].push((id as u32, count));
            }
        }
        // Interpolate the prior more strongly when most continuations
        // occurred too rarely to be present in the source statistics.
        let total = sum.max(entries[i].1 as f32);
        let remaining = (1. - (sum - 1.5 * (end - start) as f32) / total).clamp(0.025, 1.);
        counts[id] = (total, remaining.sqrt());
    }

    // Cluster left and right contexts separately. A word can act like
    // one group after a verb and quite another before a noun.
    let n = 256;
    let mut state = 7u32;
    let mut left = (0..rows.len())
        .map(|i| {
            if i < n {
                i
            } else {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                1 + ((state >> 8) as usize) % (n - 1)
            }
        })
        .collect::<Vec<usize>>();
    let mut right = left.clone();
    for _ in 0..14 {
        optimize(n, &rows, &mut left, &right);
        optimize(n, &cols, &mut right, &left);
    }
    let mut matrix = vec![0f32; n * n];
    let mut before = vec![0f32; n];
    let mut after = before.clone();
    for (i, row) in rows.iter().enumerate() {
        for &(j, freq) in row {
            let (a, b) = (left[i], right[j as usize]);
            matrix[a * n + b] += freq;
            before[a] += freq;
            after[b] += freq;
        }
    }
    let total = before.iter().sum::<f32>();
    let prior = matrix
        .iter()
        .enumerate()
        .map(|(k, &v)| {
            let exp = before[k / n] * after[k % n] / total;
            (6.4 * ((v + 1.) / (exp + 1.) + 0.02).ln()).round() as i8
        })
        .collect::<Vec<_>>();

    let mut index = Vec::new();
    let mut pairs = Vec::new();
    let mut count = 0;
    for (id, &i) in selected.iter().enumerate() {
        let (mass, backoff) = counts[id];
        let cost = ((625_000_000. / entries[i].1 as f32).ln() * 8.).round() as u8;
        index.extend_from_slice(&(pairs.len() as u32).to_le_bytes()[..3]);
        index.extend([
            cost,
            left[id] as u8,
            right[id] as u8,
            (-10.4 * backoff.ln()).round() as u8,
        ]);
        let mut row = Vec::new();
        for &(next, freq) in &rows[id] {
            if freq < 8. {
                continue;
            }
            let next = next as usize;
            let expected = mass * entries[selected[next]].1 as f32 / 625_000_000.;
            let lift = 1.3 * (1. + freq / (0.5 * backoff * expected)).ln();
            let diff = lift - prior[left[id] * n + right[next]] as f32 / 8.;
            if diff > 1. {
                row.push((next as u16, diff.round().clamp(1., 8.) as u8 - 1));
            }
        }
        row.sort_unstable();
        count += row.len();
        encode(&row, &mut pairs);
    }
    assert!(pairs.len() < 1 << 24);
    index.extend_from_slice(&(pairs.len() as u32).to_le_bytes()[..3]);
    index.extend([0; 4]);
    index.extend(prior.into_iter().map(|v| v as u8));
    println!(
        "{} words, {count} pairs, {} bytes",
        selected.len(),
        index.len() + pairs.len()
    );
    index.extend(pairs);
    fs::write("data/context.bin", index).unwrap();
    fs::write("data/context.txt", vocab).unwrap();
}

fn optimize(n: usize, side: &[Vec<(u32, f32)>], old: &mut [usize], next: &[usize]) {
    let mut sums = vec![1f32; n];
    let mut table = vec![0f32; n * n];
    let mut counts = vec![0f32; n];
    for (i, row) in side.iter().enumerate() {
        let a = old[i];
        for &(j, num) in row {
            let b = next[j as usize];
            table[b * n + a] += num;
            sums[a] += num;
            counts[b] += num;
        }
    }
    let total = sums.iter().sum::<f32>();
    for (row, total_b) in table.chunks_exact_mut(n).zip(counts) {
        for (num, &tot) in row.iter_mut().zip(&sums) {
            *num = ((*num + 0.1) / tot + 0.015 * total_b / total).ln();
        }
    }
    let mut scores = vec![0f32; n];
    let mut c = vec![0f32; n];
    let mut ids = Vec::new();
    for (i, row) in side.iter().enumerate().skip(1) {
        if row.is_empty() {
            continue;
        }
        scores.fill(0.);
        for &(j, num) in row {
            let b = next[j as usize];
            if c[b] == 0. {
                ids.push(b)
            }
            c[b] += num;
        }
        for b in ids.drain(..) {
            let weight = c[b];
            c[b] = 0.;
            for (s, &p) in scores.iter_mut().zip(&table[b * n..b * n + n]) {
                *s += weight * p;
            }
        }
        old[i] = (1..n)
            .max_by(|&a, &b| scores[a].total_cmp(&scores[b]))
            .unwrap();
    }
}

// Group sorted IDs into short runs. Only long rows need skip pointers.
// Store three bits of residual and a variable-width gap in the same byte.
fn encode(row: &[(u16, u8)], out: &mut Vec<u8>) {
    if row.is_empty() {
        return;
    }
    let n = (row.len() - 1) / 32;
    out.extend((n as u16).to_le_bytes());
    let dir = out.len();
    out.resize(dir + n * 4, 0);
    let base = out.len();
    let mut prev = 0u16;
    for (i, &(id, score)) in row.iter().enumerate() {
        if i != 0 && i % 32 == 0 {
            let slot = dir + 4 * (i / 32 - 1);
            let pos = u16::try_from(out.len() - base).unwrap();
            out[slot..slot + 2].copy_from_slice(&prev.to_le_bytes());
            out[slot + 2..slot + 4].copy_from_slice(&pos.to_le_bytes());
        }
        let mut v = ((id - prev - 1) as u32) << 3 | score as u32;
        while v >= 128 {
            out.push((v as u8) | 128);
            v >>= 7;
        }
        out.push(v as u8);
        prev = id;
    }
}
