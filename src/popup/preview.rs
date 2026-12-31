//! Render the actual candidate painter offscreen. No Windows preferences
//! are changed and no screen contents are captured.
use super::*;
use crate::engine::Engine;
use std::{fs, io::BufWriter};

unsafe fn render(view: View, dpi: u32, dark: bool, stem: &str) -> (i32, i32) {
    let dc = CreateCompatibleDC(null_mut());
    let f = Frame::layout(
        dc,
        view,
        Font::new(dc, dpi, Preferences::default()),
        1920,
        0,
    );
    let (w, h) = (f.w, f.h);
    let mut surface = Surface::exact(dc, w, h).unwrap();
    f.draw(surface.dc, None, Palette::system(dark, None));
    surface.finish(&f);
    let pixels = std::slice::from_raw_parts(surface.pixels, (w * h) as usize);
    let rgba: Vec<u8> = pixels
        .iter()
        .flat_map(|px| {
            let a = px >> 24;
            let channel = |shift: u32| (((px >> shift) & 255) * 255 / a.max(1)).min(255) as u8;
            [channel(16), channel(8), channel(0), a as u8]
        })
        .collect();
    fs::create_dir_all("artifacts").unwrap();
    let path = format!("artifacts/{stem}-{dpi}.png");
    let file = BufWriter::new(fs::File::create(path).unwrap());
    let mut enc = png::Encoder::new(file, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
    let mut lf = LOGFONTW::default();
    GetObjectW(
        f.font.face,
        size_of::<LOGFONTW>() as i32,
        (&mut lf as *mut LOGFONTW).cast(),
    );
    println!(
        "{} dpi, {} @ {} px, {w}x{h}",
        dpi,
        String::from_utf16_lossy(&lf.lfFaceName).trim_end_matches('\0'),
        lf.lfHeight
    );
    drop(surface);
    DeleteDC(dc);
    (w, h)
}

#[test]
fn reuse_buffer_on_repeated_compositions() {
    unsafe {
        // Render the transition from single-character to phrase candidates
        // hundreds of times to the same backing store without showing a window.
        let popup = Popup::new(|_| None, |_| {}, || {}, || {});
        assert!(!popup.wnd.is_null());
        let dc = GetDC(popup.wnd);
        let font = Font::new(dc, 96, Preferences::default());
        let mut engine = Engine::default();
        let mut views = vec![];
        for ch in "nihao".chars() {
            engine.handle(Action::Letter(ch));
            views.push(engine.view());
        }
        let mut warm_bitmap = None;
        let mut times = Vec::new();
        for pass in 0..201 {
            let mut width = 0;
            for view in &views {
                let before = std::time::Instant::now();
                let frame = Frame::layout(dc, view.clone(), font.clone(), 1920, width);
                width = frame.w;
                popup.data.frame.replace(Some(frame));
                popup.data.dirty.set(true);
                popup.data.prepare(dc);
                GdiFlush();
                if pass > 0 {
                    times.push(before.elapsed())
                }
                let surface = popup.data.surface.borrow();
                let s = surface.as_ref().unwrap();
                assert!(s.width >= width);
                if let Some(bitmap) = warm_bitmap {
                    assert_eq!(s.bitmap, bitmap)
                }
            }
            warm_bitmap = popup.data.surface.borrow().as_ref().map(|s| s.bitmap);
        }
        times.sort_unstable();
        println!(
            "{} offscreen layouts and redraws, median {:?}, p95 {:?}",
            times.len(),
            times[times.len() / 2],
            times[times.len() * 95 / 100]
        );
        ReleaseDC(popup.wnd, dc);
    }
}

#[test]
fn steady_layout_and_alpha() {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let mut s = Surface::new(dc, 1024, 256).unwrap();
        for dpi in [96, 120, 144, 192] {
            let font = Font::new(dc, dpi, Preferences::default());
            let mut dims = None;
            for seq in ["shi", "nihao", "hello", "world"] {
                let mut e = Engine::default();
                for c in seq.chars() {
                    if let Some(write) = e.handle(Action::Letter(c)) {
                        e.inserted(write);
                    }
                    if e.view().items.is_empty() {
                        continue;
                    }
                    let f = Frame::layout(dc, e.view(), font.clone(), 1920, 0);
                    assert_eq!(
                        *dims.get_or_insert((f.w, f.h)),
                        (f.w, f.h),
                        "{dpi} {seq} {c}"
                    );
                    f.draw(s.dc, None, Palette::system(true, None));
                    s.finish(&f);
                    assert_eq!(*s.pixels, 0);
                    for y in 0..f.h {
                        assert_eq!(
                            *s.pixels.offset((y * s.width + f.w / 2) as isize) >> 24,
                            255
                        );
                    }
                }
            }
        }
        DeleteDC(dc);
    }
}

#[test]
fn typing_interrupts_an_expiring_notice() {
    unsafe {
        let popup = Popup::new(|_| None, |_| {}, || {}, || {});
        assert!(!popup.wnd.is_null());
        popup.data.notice.set(Some((Instant::now(), true)));
        popup.data.opacity.set(80);
        let mut engine = Engine::default();
        engine.handle(Action::Letter('n'));
        popup.show(engine.view(), rect(50, 50, 51, 72));
        assert!(popup.data.notice.get().is_none());
        assert_eq!(popup.data.opacity.get(), 255);
        // A timer already in the queue must never hide the new composition.
        window_proc(popup.wnd, WM_TIMER, NOTICE_TIMER, 0);
        assert!(popup.data.bounds.get().is_some());
        assert!(
            !popup
                .data
                .frame
                .borrow()
                .as_ref()
                .unwrap()
                .buttons
                .is_empty()
        );
    }
}

#[test]
fn keyboard_pause_tracks_selection_and_cancels() {
    unsafe {
        let mut engine = Engine::default();
        for c in "nihao".chars() {
            engine.handle(Action::Letter(c));
        }
        let view = engine.view();
        let popup = Popup::new(move |slot| engine.translations(slot), |_| {}, || {}, || {});
        let p = Preferences::default();
        assert_eq!((p.suggestion_delay_ms, p.pause_ms()), (0, 700));
        popup.data.prefs.set(p);
        let anchor = rect(30, 30, 31, 53);
        popup.show(view, anchor);
        let note = || {
            popup
                .data
                .frame
                .borrow()
                .as_ref()
                .unwrap()
                .translation
                .as_ref()
                .map(|p| p[0].clone())
        };
        let tick = || {
            window_proc(popup.wnd, WM_TIMER, HOVER_TIMER, 0);
        };
        assert!(popup.data.hover_deadline.get().is_some());
        tick();
        assert!(note().is_none());
        popup.data.hover_deadline.set(Some(Instant::now()));
        tick();
        let translated = note().unwrap();
        assert!(translated.contains("nǐ hǎo") && translated.contains("hello"));
        popup.data.hover_at(popup.wnd, Some(Action::Choose(1)));
        assert!(note().is_none());
        assert_eq!(popup.data.translation_slot(), Some(1));
        popup.data.hover_at(popup.wnd, None);
        assert_eq!(popup.data.translation_slot(), Some(0));
        popup.finish_word();
        tick();
        assert!(note().is_none() && popup.data.hover_deadline.get().is_none());
        popup.definition(vec!["图标   ·   tú biāo".into()], anchor);
        assert_eq!(
            window_proc(popup.wnd, WM_NCHITTEST, 0, 0),
            HTTRANSPARENT as isize
        );
        assert!(popup.data.hover_deadline.get().is_none());
        popup.hide();
    }
}

#[test]
fn hover_waits_and_cancels_without_resizing() {
    unsafe {
        let popup = Popup::new(
            |i| Some(vec![format!("candidate {i}")]),
            |_| {},
            || {},
            || {},
        );
        let mut prefs = popup.preferences();
        prefs.hover_ms = 700;
        prefs.translate_on_pause = false;
        popup.data.prefs.set(prefs);
        let mut engine = Engine::default();
        for ch in "nihao".chars() {
            engine.handle(Action::Letter(ch));
        }
        popup.show(engine.view(), rect(30, 30, 31, 53));
        let bounds = popup.data.bounds.get();
        let note = || {
            popup
                .data
                .frame
                .borrow()
                .as_ref()
                .unwrap()
                .translation
                .as_ref()
                .map(|p| p[0].clone())
        };
        let tick = || {
            window_proc(popup.wnd, WM_TIMER, HOVER_TIMER, 0);
        };
        popup.data.hover_at(popup.wnd, Some(Action::Choose(0)));
        tick();
        assert!(note().is_none());
        popup.data.hover_deadline.set(Some(Instant::now()));
        tick();
        assert_eq!(note().as_deref(), Some("candidate 0"));
        assert_eq!(popup.data.bounds.get(), bounds);
        popup.data.hover_at(popup.wnd, Some(Action::Choose(1)));
        assert!(note().is_none());
        popup.show(engine.view(), rect(30, 30, 31, 53));
        tick();
        assert!(note().is_none() && popup.data.hover_deadline.get().is_none());
        prefs.hover_ms = 0;
        popup.data.prefs.set(prefs);
        popup.data.hover_at(popup.wnd, Some(Action::Choose(1)));
        assert!(popup.data.hover_deadline.get().is_none());
        popup.hide();
    }
}

#[test]
fn language_is_above_or_beside_input_only_flips_at_bottom() {
    for (left, top) in [(0, 0), (-1920, -240), (1920, 40)] {
        let area = rect(left, top, left + 1920, top + 1040);
        let point = |x, y| rect(left + x, top + y, left + x + 1, top + y + 20);
        for (w, h, gap) in [(64, 30, 4), (120, 60, 8)] {
            let position = |caret, placement| popup_origin(area, caret, w, h, gap, placement);
            let middle = point(500, 450);
            assert_eq!(
                position(middle, Placement::Language).1 + h,
                middle.top - gap
            );
            assert_eq!(position(middle, Placement::Input).1, middle.bottom + gap);
            let bottom = point(500, 1020);
            assert_eq!(position(bottom, Placement::Input).1 + h, bottom.top - gap);
            assert_eq!(position(point(0, h + gap), Placement::Language).1, top);
            for x in [0, 500, 1919] {
                let caret = point(x, 0);
                let (x, y) = position(caret, Placement::Language);
                assert!(x >= area.left && x + w <= area.right && y == area.top);
                assert!(x >= caret.right + gap || x + w <= caret.left - gap);
                assert_eq!(position(caret, Placement::Input).1, caret.bottom + gap);
            }
        }
    }
}

#[test]
fn language_and_definition_use_different_sides_of_the_same_caret() {
    let popup = Popup::new(|_| None, |_| {}, || {}, || {});
    popup.data.prefs.set(Preferences::default());
    let anchor = rect(240, 320, 241, 342);
    for english in [false, true] {
        popup.language(english, anchor);
        let (_, y, _, h) = popup.data.bounds.get().unwrap();
        assert!(y + h < anchor.top);
        popup.finish_word();
        popup.definition(vec!["图标   ·   tú biāo".into()], anchor);
        assert!(popup.data.bounds.get().unwrap().1 > anchor.bottom);
    }
    popup.hide();
}

#[test]
fn notice_size_and_cache() {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        for dpi in [96, 120, 144, 192] {
            let font = Font::new(dc, dpi, Preferences::default());
            let a = Frame::layout(dc, mode_view(false), font.clone(), 1920, 0);
            let b = Frame::layout(dc, mode_view(true), font.clone(), 1920, 0);
            assert!(a.w < b.w && a.h == b.h);
            for f in [&a, &b] {
                let mut surface = Surface::exact(dc, f.w, f.h).unwrap();
                for dark in [true, false] {
                    let colors = Palette::system(dark, Some(0x146cef));
                    f.draw(surface.dc, None, colors);
                    surface.finish(f);
                    let (w, h) = (f.w as usize, f.h as usize);
                    let pix = std::slice::from_raw_parts(surface.pixels, w * h);
                    let background = rgb(colors.active);
                    assert_eq!(pix[0], 0);
                    assert_eq!(pix[w / 2] >> 24, 255);
                    for (y, row) in pix.chunks_exact(w).enumerate() {
                        for (x, &px) in row.iter().enumerate() {
                            let alpha = px >> 24;
                            assert_eq!(alpha, row[w - 1 - x] >> 24);
                            if alpha < 255 || x.min(w - 1 - x) < 2 || y.min(h - 1 - y) < 2 {
                                for shift in [0, 8, 16] {
                                    let expected =
                                        (((background >> shift) & 255u32) * alpha + 127) / 255;
                                    assert_eq!(
                                        (px >> shift) & 255u32,
                                        expected,
                                        "{dpi} dpi at {x}, {y}"
                                    );
                                }
                            }
                        }
                    }
                }
            }
            assert!(a.buttons.is_empty() && b.buttons.is_empty());
            let icon = Surface::exact(dc, font.height, font.height).unwrap();
            assert_eq!((icon.width, icon.height), (font.height, font.height));
        }
        DeleteDC(dc);
    }
}

#[test]
fn themes_and_scaling() {
    unsafe {
        render(mode_view(false), 96, false, "mode-zh");
        render(mode_view(false), 144, false, "mode-zh");
        render(mode_view(true), 144, true, "mode-en");
        for code in ["shenjinbing", "sjb", "mintian"] {
            let mut e = Engine::default();
            for ch in code.chars() {
                e.handle(Action::Letter(ch));
            }
            render(e.view(), 144, code != "sjb", code);
        }
        let mut e = Engine::default();
        for c in "shi".chars() {
            e.handle(Action::Letter(c));
        }
        let small = render(e.view(), 96, false, "light");
        let large = render(e.view(), 144, false, "light");
        assert!(large.0 > small.0 && large.1 > small.1);
        assert_eq!(large, render(e.view(), 144, true, "dark"));
        e.reset();
        for c in "nih".chars() {
            e.handle(Action::Letter(c));
        }
        render(e.view(), 144, true, "nih");
        e.handle(Action::Letter('a'));
        render(e.view(), 144, false, "niha");
        e.handle(Action::Letter('o'));
        render(e.view(), 96, false, "nihao");
        render(e.view(), 144, true, "nihao");
        e.reset();
        for c in "chuangjie".chars() {
            e.handle(Action::Letter(c));
        }
        e.handle(Action::Choose(2));
        render(e.view(), 144, true, "composing");
        e.reset();
        for c in "nihaoshijie".chars() {
            e.handle(Action::Letter(c));
        }
        render(e.view(), 144, false, "sentence");
        for seq in [
            "meiguo", "zhongguo", "pingguo", "kaixin", "USA", "hello", "world",
        ] {
            e.reset();
            for c in seq.chars() {
                if let Some(write) = e.handle(Action::Letter(c)) {
                    e.inserted(write);
                }
            }
            println!("emoji {seq} {:?}", e.view().items);
            render(e.view(), 144, seq == "meiguo" || seq == "world", seq);
        }
        for seq in ["hel", "wor"] {
            e.reset();
            for c in seq.chars() {
                e.handle(Action::Letter(c));
            }
            render(e.view(), 144, true, seq);
            render(e.view(), 96, false, seq);
        }
        render(
            crate::english::Word::suggest("Hell", true, true).view(),
            144,
            true,
            "english",
        );
        render(
            crate::english::Word::suggest("worl", true, true).view(),
            144,
            false,
            "world-completion",
        );
        render(
            crate::english::Word::suggest("numbe", true, true).view(),
            144,
            false,
            "number-completion",
        );
        render(
            crate::english::Word::suggest("numbar", true, true).view(),
            144,
            true,
            "number-correction",
        );
    }
}
