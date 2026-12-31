//! Build-time artwork. The input method only loads the finished icons.
use std::{env, fs, path::PathBuf};
const PAPER: [f32; 3] = [27., 28., 32.];
const WHITE: [f32; 3] = [255., 253., 245.];
const RED: [f32; 3] = [255., 66., 65.];

// A deterministic grain field. Sample it on the same grid at every DPI.
fn grain(x: i32, y: i32) -> f32 {
    let mut n = (x as u32).wrapping_mul(241291) ^ (y as u32).wrapping_mul(478813);
    n = (n ^ (n >> 13)).wrapping_mul(1337437);
    ((n ^ (n >> 11)) & 65535) as f32 / 65535.0
}
fn wash(x: f32, y: f32) -> f32 {
    let (u, v) = (x.floor() as i32, y.floor() as i32);
    let (s, t) = (x - u as f32, y - v as f32);
    let row = |j| grain(u, j) * (1. - s) + grain(u + 1, j) * s;
    row(v) * (1. - t) + row(v + 1) * t
}

// Flatten each brush outline and scan the fill into a supersampled mask.
fn paint(mask: &mut [u8], n: usize, coords: &[f32], color: u8) {
    let mut lines = vec![Vec::new(); n];
    let scale = n as f32 / 64.;
    for a in coords.windows(8).step_by(6) {
        let mut last = (a[0] * scale, a[1] * scale);
        for i in 1..=32 {
            let t = i as f32 / 32.;
            let u = 1. - t;
            let cubic = |k: usize| {
                scale
                    * (u * u * u * a[k]
                        + 3. * u * u * t * a[k + 2]
                        + 3. * u * t * t * a[k + 4]
                        + t * t * t * a[k + 6])
            };
            let (x, y) = (cubic(0), cubic(1));
            let (x0, y0) = last;
            for (j, line) in lines
                .iter_mut()
                .enumerate()
                .take(y.max(y0).ceil() as usize)
                .skip(y.min(y0).ceil() as usize)
            {
                let at = x0 + (j as f32 - y0) * (x - x0) / (y - y0);
                line.push(at.round() as usize);
            }
            last = (x, y);
        }
    }
    for (row, mut line) in mask.chunks_exact_mut(n).zip(lines) {
        line.sort_unstable();
        for span in line.as_chunks::<2>().0 {
            row[span[0]..span[1]].fill(color);
        }
    }
}
fn render(size: usize, menu: bool) -> Vec<u8> {
    let ss = if size < 128 {
        8
    } else if size < 512 {
        4
    } else {
        2
    };
    let n = size * ss;
    let mut mask = vec![0; n * n];
    // The Windows picker and macOS menu provide a fixed, very small slot.
    // Re-centre the asymmetric brush and use the margins for ink at these sizes.
    let small = size <= 32 || menu;
    for line in include_str!("../scripts/mark.txt").lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut tokens = line.split_whitespace();
        let color = match tokens.next().unwrap() {
            "ink" => 1,
            "red" => 2,
            "dry" if size >= 40 && !menu => 3,
            "dry" => continue,
            _ => panic!("unknown ink"),
        };
        let mut c: Vec<f32> = tokens.map(|s| s.parse().unwrap()).collect();
        assert_eq!(c.len() % 6, 2);
        let l = c.len();
        if c[0..2] != c[l - 2..] {
            let (x, y) = (c[0], c[1]);
            c.extend([c[l - 2], c[l - 1], x, y, x, y]);
        }
        if small {
            for pt in c.chunks_exact_mut(2) {
                pt[0] = 32. + (pt[0] - 34.5) * 1.22;
                pt[1] = 32. + (pt[1] - 32.) * 1.06;
            }
        }
        paint(&mut mask, n, &c, color);
    }
    let mut pixels = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            let mut sum = [0.; 3];
            let mut a = 0_f32;
            for j in y * ss..(y + 1) * ss {
                for i in x * ss..(x + 1) * ss {
                    let u = (i as f32 + 0.5) * 64. / n as f32;
                    let v = (j as f32 + 0.5) * 64. / n as f32;
                    let radius = if small { 8. } else { 14. };
                    let dx = ((u - 32.).abs() - (32. - radius)).max(0.);
                    let dy = ((v - 32.).abs() - (32. - radius)).max(0.);
                    if dx * dx + dy * dy > radius * radius {
                        continue;
                    }
                    let mut kind = mask[j * n + i];
                    if !small && (5.0..62.).contains(&u) && (2.0..62.).contains(&v) {
                        let bump = |x: f32, y: f32| {
                            (wash(x * 2.0, y * 2.0) - 0.5) * 0.50
                                + (wash(x * 8., y * 8.) - 0.5) * 0.50
                        };
                        let px = ((u + bump(u, v)) * n as f32 / 64.) as usize;
                        let py = ((v + bump(v, u)) * n as f32 / 64.) as usize;
                        kind = mask[py * n + px];
                    }
                    if menu && kind == 0 {
                        continue;
                    }
                    a += 1.;
                    if menu {
                        continue;
                    }
                    let mut c = PAPER;
                    if kind != 0 {
                        let ink = if kind == 2 || (kind == 3 && u > 33. && v > 34.) {
                            RED
                        } else {
                            WHITE
                        };
                        let fiber = wash(u * 12., v * 12.);
                        let mut density =
                            (0.76 + 0.24 * wash(u * 0.21, v * 0.19) + 0.16 * fiber).min(1.);
                        if kind == 3 {
                            density *= 0.17 + 0.83 * wash(u * 4., v * 4.);
                        }
                        if size >= 64 && fiber < 0.12 {
                            density *= 0.27;
                        }
                        for k in 0..3 {
                            c[k] += density * (ink[k] - c[k]);
                        }
                    }
                    for k in 0..3 {
                        sum[k] += c[k];
                    }
                }
            }
            for value in sum {
                // Restrict the grain to 32 levels to keep the embedded icon small.
                let step = if size >= 64 && value / a.max(1.0) > 32.0 {
                    8.
                } else {
                    1.
                };
                pixels.push(((value / a.max(1.0) / step).round() * step) as u8);
            }
            pixels.push((a * 255. / (ss * ss) as f32).round() as u8);
        }
    }
    let mut bytes = Vec::new();
    let mut out = png::Encoder::new(&mut bytes, size as u32, size as u32);
    out.set_color(png::ColorType::Rgba);
    out.set_depth(png::BitDepth::Eight);
    out.set_filter(png::Filter::NoFilter);
    out.set_compression(png::Compression::High);
    out.write_header()
        .unwrap()
        .write_image_data(&pixels)
        .unwrap();
    bytes
}

fn main() {
    let dir = PathBuf::from(env::args_os().nth(1).expect("destination directory"));
    if cfg!(target_os = "linux") {
        fs::write(dir.join("rustype.png"), render(128, false)).unwrap();
    } else if cfg!(target_os = "macos") {
        fs::write(dir.join("Rustype.png"), render(1024, false)).unwrap();
        fs::write(dir.join("Menu.png"), render(36, true)).unwrap();
    } else {
        let sizes = [16, 20, 24, 32, 40, 48, 64, 128, 256];
        let mut ico = vec![0, 0, 1, 0, sizes.len() as u8, 0];
        let mut offset = 6 + 16 * sizes.len() as u32;
        let mut data = Vec::new();
        for n in sizes {
            let png = render(n, false);
            ico.extend([n as u8, n as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(offset.to_le_bytes());
            offset += png.len() as u32;
            data.extend(png);
        }
        ico.extend(data);
        fs::write(dir.join("Rustype.ico"), ico).unwrap();
    }
}
