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
    let mut index = Vec::new();
    let mut pairs = Vec::new();
    // Quantized negative log probabilities and log lifts, in eighths of a nat.
    for &i in &selected {
        let prev = entries[i].1 as f64;
        let cost = ((625_000_000. / prev).ln() * 8.).round() as u8;
        index.extend_from_slice(&(pairs.len() as u32).to_le_bytes()[..3]);
        index.push(cost);
        let start = u32at(offsets, 4 * i) as usize;
        let end = u32at(offsets, 4 * i + 4) as usize;
        let mut row = vec![];
        for edge in links[8 * start..8 * end].chunks_exact(8) {
            let next = u32at(edge, 0) as usize;
            let count = u32at(edge, 4) as f64;
            if ids[next] == u16::MAX || count < 42. {
                continue;
            }
            let prior = entries[next].1 as f64 / 625_000_000.;
            let lift = (1. + count / (prev * prior * 0.16)).ln();
            if lift > 1.0 {
                row.push((ids[next], (lift * 8.).round() as u8));
            }
        }
        row.sort_unstable();
        for (id, value) in row {
            pairs.extend_from_slice(&id.to_le_bytes());
            pairs.push(value);
        }
    }
    assert!(pairs.len() < 1 << 24);
    index.extend_from_slice(&(pairs.len() as u32).to_le_bytes());
    println!("{} words, {} pairs", selected.len(), pairs.len() / 3);
    index.extend(pairs);
    fs::write("data/context.bin", index).unwrap();
    fs::write("data/context.txt", vocab).unwrap();
}
