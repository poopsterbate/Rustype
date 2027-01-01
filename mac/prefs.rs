//! The same defaults suite and distributed notification name as older hosts.
#![allow(dead_code)]
use crate::{cocoa::*, pages::languages, policy};
use std::collections::BTreeMap;
pub const CHANGE: &str = "io.github.poopsterbate.Rustype.PreferencesChanged";
pub const DEFAULTS: &[(&str, isize)] = &[
    ("TranslateOnPause", 1),
    ("HoverMs", 700),
    ("Scale", 100),
    ("Spacing", 1),
    ("IdleSeconds", 3),
    ("SuggestionDelayMs", 0),
    ("AutoEnglish", 1),
    ("Completions", 1),
    ("Emoji", 1),
    ("SwitchKey", 57),
    ("SwitchPopup", 1),
];
thread_local! {
    static PREFS:Hold={
        let p=new!(NSUserDefaults,initWithSuiteName:ns("io.github.poopsterbate.Rustype"));
        let entries:Vec<_>=DEFAULTS.iter().map(|&(k,v)|(ns(k),number(v))).collect();
        set!(p,registerDefaults:dict(&entries));
        let holder=Hold::default();holder.set(p);holder
    };
    static WORDS:RefCell<Option<(isize,i32,BTreeMap<String,String>)>>=const{RefCell::new(None)};
}
pub fn prefs() -> Id {
    PREFS.with(Hold::get)
}
pub fn get(k: &str) -> isize {
    int!(prefs(),integerForKey:ns(k))
}
pub fn on(k: &str) -> bool {
    yes!(prefs(),boolForKey:ns(k))
}
pub fn put(k: &str, v: isize) {
    set!(prefs(),setInteger:v,forKey:ns(k))
}
pub fn remove(k: &str) {
    set!(prefs(),removeObjectForKey:ns(k))
}
pub fn center() -> Id {
    obj!(class!(NSDistributedNotificationCenter), defaultCenter)
}
pub fn sync() {
    let _ = yes!(prefs(), synchronize);
}
pub fn notify() {
    sync();
    invalidate();
    set!(center(),postNotificationName:ns(CHANGE),object:NIL,userInfo:NIL,deliverImmediately:YES)
}
pub fn hover() -> isize {
    get("HoverMs").clamp(0, 2000)
}
pub fn pause() -> bool {
    hover() > 0 && on("TranslateOnPause")
}
pub fn delay() -> isize {
    get("SuggestionDelayMs").clamp(0, 1000)
}
pub fn invalidate() {
    WORDS.with(|c| c.take());
}
pub fn tr(key: &str) -> String {
    WORDS.with(|c| {
        let mut cache = c.borrow_mut();
        if cache.is_none() {
            let generation = get("PackGeneration");
            let mode = get("Language") as i32;
            let packs = languages::installed();
            let preferred = text(obj!(
                obj!(class!(NSLocale), preferredLanguages),
                firstObject
            ))
            .to_ascii_lowercase();
            let id = if (1..=3).contains(&mode) || packs.iter().any(|p| p.mode() == mode) {
                mode
            } else {
                packs
                    .iter()
                    .find(|p| Some(p.id) == preferred.split('-').next())
                    .map_or_else(|| policy::language(&preferred), |p| p.mode())
            };
            let mut words = BTreeMap::new();
            if (2..=3).contains(&id) {
                for line in include_str!("../locales/ui.tsv").lines() {
                    let mut row = line.split('\t');
                    if let (Some(k), Some(v)) = (row.next(), row.nth((id - 2) as usize)) {
                        words.insert(k.into(), v.into());
                    }
                }
            } else if let Some(data) = packs.iter().find(|p| p.mode() == id).and_then(|p| p.data())
            {
                for line in data.lines().filter_map(|s| s.strip_prefix("U\t")) {
                    if let Some((k, v)) = line.split_once('\t') {
                        words.insert(k.into(), v.into());
                    }
                }
            }
            *cache = Some((generation, id, words))
        }
        cache
            .as_ref()
            .unwrap()
            .2
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_owned())
    })
}
pub fn label(key: &str) -> Id {
    ns(&tr(key))
}
pub fn multi() -> bool {
    languages::installed().iter().any(|p| on(&p.key()))
}
pub fn pack_name() -> String {
    let mut packs = languages::installed().into_iter().filter(|p| on(&p.key()));
    match (packs.next(), packs.next()) {
        (None, _) => "English".into(),
        (Some(p), None) => format!("English + {}", p.name),
        _ => "ABC".into(),
    }
}
pub fn theme() -> Id {
    match get("Theme") {
        0 => NIL,
        n => {
            obj!(class!(NSAppearance),appearanceNamed:ns(if n==2{"NSAppearanceNameDarkAqua"}else{"NSAppearanceNameAqua"}))
        }
    }
}
pub fn accent() -> Id {
    let data = obj!(prefs(),dataForKey:ns("Accent"));
    if !data.is_null() {
        let c = obj!(class!(NSKeyedUnarchiver),unarchivedObjectOfClass:class!(NSColor),fromData:data,error:null_mut::<Id>());
        if !c.is_null() {
            return c;
        }
    }
    obj!(class!(NSColor), controlAccentColor)
}
pub fn save_accent(color: Id) {
    if color.is_null() {
        remove("Accent");
        return;
    }
    let data = obj!(class!(NSKeyedArchiver),archivedDataWithRootObject:alpha(color,1.),requiringSecureCoding:YES,error:null_mut::<Id>());
    if !data.is_null() {
        set!(prefs(),setObject:data,forKey:ns("Accent"))
    }
}
pub fn accent_code() -> i32 {
    if obj!(prefs(),dataForKey:ns("Accent")).is_null() {
        return -1;
    }
    let c = obj!(accent(),colorUsingColorSpace:obj!(class!(NSColorSpace),sRGBColorSpace));
    if c.is_null() {
        return -1;
    }
    let component = |v: f64| (v * 255.).round().clamp(0., 255.) as i32;
    component(num!(c, redComponent)) << 16
        | component(num!(c, greenComponent)) << 8
        | component(num!(c, blueComponent))
}
pub fn converted(s: &str, traditional: bool) -> String {
    if !traditional || s.is_ascii() {
        return s.to_owned();
    }
    let t = obj!(ns(s),stringByApplyingTransform:ns("Hans-Hant"),reverse:NO);
    if t.is_null() { s.to_owned() } else { text(t) }
}
