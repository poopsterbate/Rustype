//! Native smoke test and release screenshots, with process-local defaults.
use crate::{
    cocoa::*,
    policy::Release,
    prefs::*,
    settings::{Action::*, Settings},
    style::Button,
};

fn defaults(values: &[(&str, isize)]) {
    let domain = ns("NSArgumentDomain");
    set!(prefs(),removeVolatileDomainForName:domain);
    if !values.is_empty() {
        let entries: Vec<_> = values.iter().map(|&(k, v)| (ns(k), number(v))).collect();
        set!(prefs(),setVolatileDomain:dict(&entries),forName:domain);
    }
    invalidate();
}
fn capture(s: &Settings) {
    let Ok(dir) = std::env::var("RUSTYPE_PREVIEWS") else {
        return;
    };
    s.keyboards
        .borrow_mut()
        .insert("example".into(), "Pinyin – Simplified".into());
    s.selected.set(true);
    for theme in 1..=2 {
        for page in 0..10 {
            let lang = match page {
                0 if theme == 1 => 2,
                1 | 5 => 3,
                _ => 1,
            };
            defaults(&[
                ("Theme", theme),
                ("Language", lang),
                ("SwitchPopup", 1),
                ("Scale", 100),
                ("TranslateOnPause", 1),
                ("HoverMs", 700),
            ]);
            s.quick.set((4..8).contains(&page));
            s.tab.set(if page >= 8 { page - 4 } else { page % 4 });
            s.step.set(page % 4);
            s.draw();
            set!(obj!(s.window, contentView), layoutSubtreeIfNeeded);
            let root = s.root.get();
            let rep = obj!(root,bitmapImageRepForCachingDisplayInRect:bounds(root));
            assert!(!rep.is_null());
            set!(root,cacheDisplayInRect:bounds(root),toBitmapImageRep:rep);
            let data = obj!(rep,representationUsingType:4usize,properties:dict(&[]));
            assert!(
                yes!(data,writeToFile:ns(&format!("{dir}/settings-{theme}-{page}.png")),atomically:YES)
            );
        }
    }
    s.selected.set(false);
    s.keyboards.borrow_mut().clear();
    s.quick.set(false);
    s.step.set(0);
    defaults(&[]);
}
fn children(s: &Settings) -> Vec<Id> {
    items(obj!(s.body.get(), subviews))
}
fn buttons(s: &Settings) -> Vec<(Id, crate::settings::Action)> {
    children(s)
        .into_iter()
        .filter(|&v| yes!(v,isKindOfClass:AnyClass::get(c"RTButton").unwrap()))
        .map(|v| (v, unsafe { state::<Button>(v) }.unwrap().action.clone()))
        .collect()
}
fn setup(s: &Settings) {
    s.quick.set(true);
    s.step.set(0);
    s.draw();
    assert!(buttons(s).iter().any(|(_, a)| *a == AddInput));
    s.quick.set(false);
    s.awaiting_approval.set(true);
    for missing in [true, false] {
        s.missing_input.set(missing);
        s.draw();
        let b = buttons(s);
        assert!(b.iter().any(|(_, a)| *a == CheckInput));
        assert!(!b.iter().any(|(_, a)| matches!(a, Next | Done)));
        assert_eq!(b.iter().any(|(_, a)| *a == KeyboardSettings), !missing);
    }
    s.awaiting_approval.set(false);
    s.quick.set(true);
    s.draw();
    for (i, key) in ["Traditional", "SuggestionDelayMs", "Translations"]
        .into_iter()
        .enumerate()
    {
        let b = buttons(s);
        let action = if i < 2 { Next } else { Done };
        assert!(b.iter().any(|(_, a)| *a == action));
        assert!(b.iter().any(|(_, a)| matches!(a,Set(k,_) if k==key)));
        if i < 2 {
            s.click(Next)
        }
    }
    s.click(Previous);
    assert_eq!(s.step.get(), 1);
    s.keyboards
        .borrow_mut()
        .insert("example".into(), "Pinyin".into());
    s.step.set(3);
    s.draw();
    assert!(
        children(s)
            .iter()
            .any(|&c| yes!(c,isKindOfClass:class!(NSScrollView)))
    );
    assert!(!s.practice.get().is_null());
    s.keyboards.borrow_mut().clear();
    if std::env::var("RUNNER_ENVIRONMENT").as_deref() == Ok("github-hosted") {
        s.click(Done);
        assert!(!s.quick.get() && !s.awaiting_approval.get());
        assert!(on("Started"));
        remove("Started");
        println!("Done saved setup with the keyboard still pending.");
    } else {
        s.quick.set(false);
        s.awaiting_approval.set(false);
    }
    s.tab.set(3);
    s.draw();
    let b = buttons(s);
    for a in [Project, Licenses, Quick, Uninstall] {
        assert!(b.iter().any(|(_, v)| *v == a))
    }
    let mut icon = false;
    let mut policy = false;
    for c in children(s) {
        if yes!(c,isKindOfClass:class!(NSImageView)) {
            icon |= yes!(obj!(c, image), isValid)
        }
        if yes!(c,isKindOfClass:class!(NSTextField)) {
            policy |= text(obj!(c, stringValue)) == tr("Privacy policy");
            assert!(send!(Size, c, fittingSize).height <= send!(Rect, c, frame).size.height + 2.);
        }
    }
    assert!(icon && policy);
}
pub fn verify(s: &Settings) -> i32 {
    assert_eq!((delay(), hover(), pause()), (0, 700, true));
    capture(s);
    for tab in 0..6 {
        s.tab.set(tab);
        s.draw();
        assert_eq!(items(obj!(s.root.get(), subviews)).len(), 2);
        assert!(!s.scroll.get().is_null() && !children(s).is_empty());
    }
    for language in 1..=3 {
        for ms in [0, 300, 650, 1000] {
            defaults(&[
                ("SuggestionDelayMs", ms),
                ("Language", language),
                ("IdleSeconds", 3),
            ]);
            if ms == 0 {
                let dialog = crate::settings::uninstall_dialog(false);
                assert!(obj!(dialog, accessoryView).is_null());
                let dialog = crate::settings::uninstall_dialog(true);
                let check = obj!(dialog, accessoryView);
                assert!(!check.is_null());
                assert_eq!(int!(check, state), 0);
                assert_eq!(
                    text(obj!(check, title)),
                    tr("Restore Apple Pinyin for this account")
                );
                set!(check, performClick:NIL);
                assert_eq!(int!(check, state), 1);
                setup(s)
            }
            s.tab.set(1);
            s.draw();
            let mut counts = [0, 0];
            for (v, a) in buttons(s) {
                let Set(k, value) = a else { continue };
                let sign = if text(obj!(v, title)) == "+" { 1 } else { -1 };
                match k.as_str() {
                    "HoverMs" => {
                        assert_eq!(value, 700 + 100 * sign);
                        counts[0] += 1
                    }
                    "SuggestionDelayMs" => {
                        assert_eq!(value, (ms + 50 * sign).clamp(0, 1000));
                        assert_eq!(yes!(v, isEnabled), value != ms);
                        counts[1] += 1
                    }
                    _ => {}
                }
            }
            assert_eq!(counts, [2, 2]);
            let expected = format!("{ms} {}", tr("ms"));
            assert!(
                children(s)
                    .iter()
                    .any(|&c| yes!(c,isKindOfClass:class!(NSTextField))
                        && text(obj!(c, stringValue)) == expected)
            );
            assert_eq!(get("IdleSeconds"), 3);
        }
    }
    defaults(&[]);
    s.tab.set(2);
    s.busy.set(true);
    s.expected.replace(Some(Release {
        size: 100,
        version: env!("RT_VERSION").into(),
        hash: String::new(),
    }));
    s.draw();
    assert!(!s.progress.get().is_null() && !yes!(s.progress.get(), isIndeterminate));
    // An offer left open while Installer finishes must never download again.
    s.busy.set(false);
    s.click(Update);
    assert!(s.expected.borrow().is_none() && s.success.get() && !s.busy.get());
    assert_eq!(&*s.status.borrow(), "You're up to date.");
    println!("Settings, quick setup and delay controls passed in all three built-in languages.");
    0
}
