//! Reproduce the Windows ranking benchmark with an isolated, empty history.
//! See docs/benchmark.md for the data split and execution instructions.
use rustype::engine::{Action, Engine};
fn init() -> Engine {
    assert!(cfg!(windows), "The replay uses Windows profile isolation");
    let store = std::env::current_dir().unwrap().join("isolated");
    assert_eq!(
        std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap())
            .canonicalize()
            .unwrap(),
        store.canonicalize().unwrap()
    );
    let e = Engine::local();
    assert!(store.join("Rustype/choices.sqlite3").exists());
    e
}
fn reset(e: &mut Engine) {
    e.reset();
}
fn step(e: &mut Engine, ch: char) -> Vec<String> {
    if let Some(commit) = e.handle(Action::Letter(ch)) {
        e.advance(&commit);
    }
    let mut items = e.view().items;
    items.truncate(5);
    items
}

use std::{hint::black_box, time::Instant};
fn main() {
    let is_ud = std::env::args().any(|a| a == "--ud");
    let fixtures = std::fs::read_to_string(if is_ud { "ud.txt" } else { "cases.txt" }).unwrap();
    let rows: Vec<_> = fixtures
        .lines()
        .map(|line| {
            let mut cols = line.split_whitespace();
            (
                cols.next().unwrap(),
                cols.next().unwrap(),
                cols.next().unwrap(),
            )
        })
        .collect();
    let mut e = init();
    let mut results = Vec::new();
    if is_ud {
        for line in std::fs::read_to_string("cases.txt").unwrap().lines() {
            reset(&mut e);
            for c in line.split_whitespace().nth(1).unwrap().chars() {
                black_box(step(&mut e, c));
            }
        }
    }
    for pass in 0..=(if is_ud { 0 } else { 8 }) {
        for i in 0..rows.len() {
            let (group, code, want) = rows[(i * 17 + 7 * pass) % rows.len()];
            reset(&mut e);
            let mut last = vec![];
            for (offset, ch) in code.char_indices() {
                let start = Instant::now();
                let items = black_box(step(&mut e, ch));
                let dur = start.elapsed().as_nanos();
                if is_ud || pass > 0 {
                    results.push((pass, group, code, offset + 1, dur));
                }
                last = items;
            }
            if pass == 0 {
                println!("RESULT\t{group}\t{code}\t{want}\t{}", last.join("|"));
            }
        }
    }
    if std::env::var_os("RAMTEST").is_some() {
        println!("MEASURE");
        std::thread::sleep(std::time::Duration::from_millis(1700));
    }
    black_box(&e);
    for (pass, group, code, n, dur) in results {
        println!("TIME\t{pass}\t{group}\t{code}\t{n}\t{dur}");
    }
}
