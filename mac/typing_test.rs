use crate::{behavior::*, cocoa::*, prefs::converted, strip::Strip};
pub extern "C-unwind" fn verify(_: *const AnyClass, _: Sel, s: Id) -> i32 {
    let enter = |word: &[u8], english: bool| {
        for &ch in word {
            let (ok, t, _) = key(s, ch as u32);
            if !ok || t.is_some() != english {
                return false;
            }
            if english {
                set!(s,finish:YES)
            }
        }
        true
    };
    let translation = |slot: usize| text(obj!(s,translation:slot));
    if !enter(b"nih", false) {
        return 2;
    }
    let p = view(s);
    if p.count == 0
        || utf(p.items[0]) != "你好"
        || !utf(p.hint).contains("nǐ hǎo")
        || !translation(0).contains("hello")
    {
        return 3;
    }
    if key(s, 32).1.as_deref() != Some("你好") {
        return 4;
    }
    set!(s,finish:NO);
    set!(s,configure:YES,completions:YES,emoji:YES,manual:YES);
    if !enter(b"icon", true)
        || view(s).count != 0
        || view(s).english == 0
        || translation(0) != "图标   ·   tú biāo"
        || !translation(1).is_empty()
    {
        return 22;
    }
    set!(s, reset);
    if !enter(b"numbar", true)
        || utf(view(s).items[0]) != "number"
        || translation(0) != "数字   ·   shù zì"
        || !translation(5).is_empty()
    {
        return 7;
    }
    if key(s, 0xe001) != (true, Some("number".into()), Some("numbar".into())) {
        return 8;
    }
    set!(s,finish:YES);
    if converted("中国", true) != "中國" {
        return 5;
    }
    application();
    let b = Behavior::preview(s);
    let v = Strip::create(&b, rect(0., 0., 82., 32.));
    let strip = Strip::get(v);
    for mode in ["中文", "English"] {
        strip.notice.set(true);
        strip.set_meanings(vec![mode.into()]);
        let image = new!(NSImage,initWithSize:bounds(v).size);
        set!(image, lockFocus);
        set!(v,drawRect:bounds(v));
        set!(image, unlockFocus);
        if obj!(image, TIFFRepresentation).is_null() {
            return 9;
        }
    }
    let panel = new!(NSPanel,initWithContentRect:rect(-3000.,-3000.,360.,66.),styleMask:128usize,backing:2usize,defer:NO);
    set!(panel,setHidesOnDeactivate:NO);
    set!(panel,setIgnoresMouseEvents:YES);
    set!(panel,setAlphaValue:0f64);
    set!(panel,setContentView:v);
    set!(panel, orderFrontRegardless);
    // The hover timer intentionally ignores hidden windows. Let AppKit finish
    // ordering the panel before arming it on a busy CI host.
    let deadline = now() + 2.;
    while !yes!(panel, isVisible) && now() < deadline {
        spin(0.02);
    }
    if !yes!(panel, isVisible) {
        eprintln!("Hover test panel did not become visible");
        return 30;
    }
    set!(s, reset);
    set!(s,setTranslateWords:YES);
    set!(s,configure:YES,completions:YES,emoji:YES,manual:NO);
    if !enter(b"nihao", false) {
        return 31;
    }
    strip.layout(&b, &view(s), 360., 0.);
    strip.follow(0.);
    strip.cancel();
    spin(0.08);
    if !strip.definitions.borrow().is_empty() {
        return 32;
    }
    strip.follow(0.);
    let deadline = now() + 2.;
    while strip.definitions.borrow().is_empty() && now() < deadline {
        spin(0.02);
    }
    if strip.definitions.borrow().is_empty() {
        eprintln!("Timed out waiting for the hover definition");
        return 33;
    }
    if !translation(0).contains("hello") {
        eprintln!("Unexpected translation for nihao");
        return 34;
    }
    strip.clear();
    set!(s, reset);
    set!(s,configure:YES,completions:YES,emoji:NO,manual:YES);
    if !enter(b"bank", true) {
        return 38;
    }
    let meanings = b.meanings(0);
    if meanings.len() != 2 || !meanings[0].contains("银行") || !meanings[1].contains("河岸") {
        return 39;
    }
    strip.notice.set(true);
    strip.set_meanings(meanings);
    let w = bounds(v).size.width;
    if !strip.turn(Point::new(w - 16., 15.)) || !strip.meaning().contains("河岸") {
        return 40;
    }
    if !strip.turn(Point::new(w - 70., 15.)) || !strip.meaning().contains("银行") {
        return 41;
    }
    if view(s).count != 0 || view(s).english == 0 {
        return 42;
    }
    strip.clear();
    set!(panel,orderOut:NIL);
    println!("V1 input, conversion, notices, spelling, definitions and hover cancellation passed.");
    0
}
