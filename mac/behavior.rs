use crate::{abi::Page, cocoa::*, policy::*, prefs::*, strip::Strip};
use std::rc::Rc;
#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> bool;
}
fn secure() -> bool {
    unsafe { IsSecureEventInputEnabled() }
}
pub fn utf(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}
pub fn view(session: Id) -> Page {
    let mut p = Page::default();
    set!(session,view:(&mut p as *mut Page).cast::<c_void>());
    p
}
pub fn key(session: Id, k: u32) -> (bool, Option<String>, Option<String>) {
    let mut text: *const c_char = null();
    let mut replace: *const c_char = null();
    let handled = yes!(session,key:k,text:&mut text as *mut _,replace:&mut replace as *mut _);
    (
        handled,
        (!text.is_null()).then(|| utf(text)),
        (!replace.is_null()).then(|| utf(replace)),
    )
}
const HERE: Range = Range {
    location: NONE,
    length: 0,
};

#[derive(Default)]
pub struct Behavior {
    // The stable server owns this delegate, and releases it before its session.
    packs: Cell<Option<isize>>,
    session: Id,
    owner: Option<Weak<AnyObject>>,
    panel: Hold,
    strip: Hold,
    idle: Hold,
    notice: Hold,
    suggestion: Hold,
    pub font: Hold,
    pub accent: Hold,
    pub gap: Cell<f64>,
    pub traditional: Cell<bool>,
    switch: Cell<u16>,
    popup: Cell<bool>,
    seconds: Cell<f64>,
    deadline: Cell<f64>,
    pub hover: Cell<f64>,
    delay: Cell<f64>,
    last: Cell<f64>,
    definition: Cell<bool>,
    english: Cell<bool>,
    manual: Cell<bool>,
    alone: Cell<bool>,
    marked: Cell<bool>,
    editing: Cell<bool>,
    live: Cell<bool>,
    anchor: Cell<Rect>,
}
impl Drop for Behavior {
    fn drop(&mut self) {
        self.idle.cancel();
        self.hide()
    }
}
fn get<'a>(o: Id) -> &'a Rc<Behavior> {
    unsafe { state(o) }.unwrap()
}
impl Behavior {
    pub fn preview(session: Id) -> Rc<Self> {
        let mut b = Behavior::default();
        b.session = session;
        b.live.set(true);
        b.font.set(font(14., false));
        b.accent.set(accent());
        b.hover.set(0.025);
        Rc::new(b)
    }
    pub fn automatic(&self) -> bool {
        yes!(self.session, translateWords)
    }

    fn client(&self) -> Id {
        let o = load(&self.owner);
        if o.is_null() { NIL } else { obj!(o, client) }
    }
    fn config(&self) {
        set!(self.session,configure:Bool::new(on("AutoEnglish")),completions:Bool::new(on("Completions")),emoji:Bool::new(on("Emoji")),manual:Bool::new(self.manual.get()))
    }
    fn preferences(self: &Rc<Self>) {
        sync();
        let generation = Some(get_pref("PackGeneration"));
        if self.packs.replace(generation) != generation {
            crate::pages::languages::refresh();
        }
        invalidate();
        self.switch.set(get_pref("SwitchKey") as u16);
        self.popup.set(on("SwitchPopup"));
        self.traditional.set(on("Traditional"));
        self.seconds
            .set(get_pref("IdleSeconds").clamp(0, 60) as f64);
        self.delay.set(delay() as f64 / 1000.);
        self.hover.set(hover() as f64 / 1000.);
        set!(self.session,setTranslateWords:Bool::new(pause()));
        let timer = self.suggestion.get();
        if !timer.is_null() {
            let remaining = self.last.get()
                + if self.definition.get() {
                    self.hover.get()
                } else {
                    self.delay.get()
                }
                - now();
            set!(timer,setFireDate:until(remaining.max(0.)));
        }
        let size = (num!(class!(NSFont), systemFontSize) * get_pref("Scale").clamp(80, 180) as f64
            / 100.)
            .round();
        self.font.set(font(size, false));
        self.gap
            .set(get_pref("Spacing").clamp(0, 2) as f64 * size * 0.1);
        self.accent.set(accent());
        self.alone.set(false);
        self.config();
        if !self.panel.get().is_null() {
            set!(self.panel.get(),setAppearance:theme());
            if self.visible() && self.live.get() && !self.editing.get() && !secure() {
                let _ = catch(|| self.refresh(self.client()));
            }
        }
    }
    fn visible(&self) -> bool {
        !self.panel.get().is_null() && yes!(self.panel.get(), isVisible)
    }
    fn cancel_notice(&self) {
        self.notice.cancel();
        if !self.strip.get().is_null() {
            let layer = obj!(self.strip.get(), layer);
            if !layer.is_null() {
                set!(layer,removeAnimationForKey:ns("RustypeNotice"))
            }
            set!(self.panel.get(),setIgnoresMouseEvents:NO);
            set!(self.panel.get(),setHasShadow:YES);
        }
    }
    fn hide(&self) {
        self.suggestion.cancel();
        self.cancel_notice();
        self.anchor.set(Rect::default());
        if !self.panel.get().is_null() {
            Strip::get(self.strip.get()).clear();
            set!(self.panel.get(),orderOut:NIL)
        }
    }
    fn clear(&self) {
        self.idle.cancel();
        self.english.set(false);
        self.deadline.set(0.);
        self.marked.set(false);
        self.hide();
        set!(self.session, reset)
    }
    fn expired(&self) -> bool {
        if self.deadline.get() > 0. && now() >= self.deadline.get() {
            self.clear();
            true
        } else {
            false
        }
    }
    fn schedule(self: &Rc<Self>, secs: f64) {
        let weak = Rc::downgrade(self);
        self.idle.set(timer(secs, false, move |t| {
            if let Some(b) = weak.upgrade()
                && b.idle.get() == t
            {
                b.idle.set(NIL);
                if !b.expired() {
                    b.schedule((b.deadline.get() - now()).max(0.001))
                }
            }
        }))
    }
    fn arm(self: &Rc<Self>) {
        let secs = self.seconds.get();
        if self.manual.get() || !self.english.get() || secs <= 0. {
            self.idle.cancel();
            self.deadline.set(0.);
            return;
        }
        self.deadline.set(now() + secs);
        if self.idle.get().is_null() {
            self.schedule(secs)
        }
    }
    fn screen(self: &Rc<Self>, client: Id) -> Rect {
        if self.panel.get().is_null() {
            let p = new!(NSPanel,initWithContentRect:rect(0.,0.,320.,66.),styleMask:128usize,backing:2usize,defer:NO);
            self.panel.set(p);
            set!(p,setAcceptsMouseMovedEvents:YES);
            set!(p,setFloatingPanel:YES);
            set!(p,setHidesOnDeactivate:NO);
            set!(p,setOpaque:NO);
            set!(p,setBackgroundColor:obj!(class!(NSColor),clearColor));
            set!(p,setHasShadow:YES);
            set!(p,setLevel:101isize);
            set!(p,setCollectionBehavior:((1<<8)|9) as usize);
            set!(p,setAnimationBehavior:2isize);
            set!(p,setAppearance:theme());
            let view = Strip::create(self, bounds(obj!(p, contentView)));
            set!(view,setAutoresizingMask:18usize);
            self.strip.set(view);
            set!(p,setContentView:view);
        }
        let mut r = self.anchor.get();
        if r.size.height <= 0. {
            if !client.is_null() {
                let _ = obj!(client,attributesForCharacterIndex:0usize,lineHeightRectangle:&mut r as *mut Rect);
                if yes!(client,respondsToSelector:sel!(windowLevel)) {
                    set!(self.panel.get(),setLevel:(int!(client,windowLevel)+1).max(101))
                }
            }
            if !r.origin.x.is_finite()
                || !r.origin.y.is_finite()
                || r.size.height <= 0.
                || !r.size.height.is_finite()
            {
                r = Rect::new(
                    send!(Point, class!(NSEvent), mouseLocation),
                    Size::new(1., 20.),
                )
            }
            r.size.width = r.size.width.max(1.);
            self.anchor.set(r);
        }
        for s in items(obj!(class!(NSScreen), screens)) {
            let f = send!(Rect, s, frame);
            if f.origin.x < r.origin.x + r.size.width
                && f.origin.y < r.origin.y + r.size.height
                && f.origin.x + f.size.width > r.origin.x
                && f.origin.y + f.size.height > r.origin.y
            {
                return send!(Rect, s, visibleFrame);
            }
        }
        send!(Rect, obj!(class!(NSScreen), mainScreen), visibleFrame)
    }
    fn present(&self, screen: Rect, w: f64, h: f64, language: bool) {
        let dims = |r: Rect| [r.origin.x, r.origin.y, r.size.width, r.size.height];
        let (x, y) = popup(dims(screen), dims(self.anchor.get()), w, h, language);
        let p = self.panel.get();
        let frame = rect(x, y, w, h);
        if send!(Rect, p, frame) != frame {
            set!(p,setFrame:frame,display:NO)
        }
        set!(self.strip.get(),setNeedsDisplay:YES);
        if !self.visible() {
            set!(p, orderFrontRegardless)
        }
    }
    pub fn meanings(&self, i: usize) -> Vec<String> {
        if !self.live.get() || self.editing.get() || secure() {
            return vec![];
        }
        items(obj!(self.session,meanings:i))
            .into_iter()
            .map(|o| converted(&text(o), self.traditional.get()))
            .collect()
    }
    fn pill(self: &Rc<Self>, client: Id, entries: Vec<String>, language: bool) {
        if entries.is_empty() {
            return;
        }
        let screen = self.screen(client);
        let strip = Strip::get(self.strip.get());
        strip.clear();
        let f = self.font.get();
        let size = num!(f, pointSize);
        let style = attrs(f, NIL);
        let width = entries
            .iter()
            .map(|s| measure(ns(s), style).width)
            .fold(0., f64::max);
        let multiple = entries.len() > 1;
        strip.notice.set(true);
        strip.set_meanings(entries);
        set!(self.panel.get(),setIgnoresMouseEvents:Bool::new(!multiple));
        set!(self.panel.get(),setHasShadow:NO);
        self.present(
            screen,
            (width + if multiple { 102. } else { size * 1.6 })
                .ceil()
                .min(screen.size.width),
            (size * 2.).ceil(),
            language,
        );
        if language {
            let motion = !yes!(workspace(), accessibilityDisplayShouldReduceMotion);
            if motion {
                animate(
                    self.strip.get(),
                    "opacity",
                    "RustypeNotice",
                    1.,
                    0.,
                    0.09,
                    0.65,
                )
            }
            let weak = Rc::downgrade(self);
            self.notice
                .set(timer(if motion { 0.74 } else { 0.65 }, false, move |t| {
                    if let Some(b) = weak.upgrade()
                        && b.notice.get() == t
                    {
                        b.hide()
                    }
                }))
        }
    }
    fn show(self: &Rc<Self>, client: Id, p: &Page) {
        let screen = self.screen(client);
        let old = if self.visible() {
            send!(Rect, self.panel.get(), frame).size.width
        } else {
            0.
        };
        let strip = Strip::get(self.strip.get());
        let (w, h) = strip.layout(self, p, screen.size.width, old);
        self.present(screen, w, h, false);
        strip.follow(if p.english != 0 || p.unnumbered != 0 {
            self.delay.get()
        } else {
            0.
        });
    }
    fn refresh(self: &Rc<Self>, client: Id) {
        self.cancel_notice();
        self.suggestion.cancel();
        let p = view(self.session);
        self.english.set(p.english != 0);
        self.arm();
        if p.english == 0 && p.count > 0 {
            let reading = converted(&utf(p.reading), self.traditional.get());
            self.marked.set(true);
            set!(client,setMarkedText:ns(&reading),selectionRange:Range::new(reading.encode_utf16().count(),0),replacementRange:HERE);
        } else if self.marked.replace(false) && !client.is_null() {
            set!(client,setMarkedText:ns(""),selectionRange:Range::new(0,0),replacementRange:HERE);
        }
        let definition = p.count == 0 && p.english != 0 && yes!(self.session, translateWords);
        self.definition.set(definition);
        if p.count == 0 && !definition {
            self.hide();
            return;
        }
        if definition || (self.delay.get() > 0. && (p.english != 0 || p.unnumbered != 0)) {
            self.hide();
            self.last.set(now());
            let weak = Rc::downgrade(self);
            self.suggestion.set(timer(
                if definition {
                    self.hover.get()
                } else {
                    self.delay.get()
                },
                false,
                move |t| {
                    let Some(b) = weak.upgrade() else { return };
                    if b.suggestion.get() != t {
                        return;
                    }
                    b.suggestion.set(NIL);
                    if !b.live.get() || b.editing.get() || secure() || b.expired() {
                        return;
                    }
                    if catch(|| {
                        if definition {
                            if yes!(b.session, translateWords) {
                                b.pill(b.client(), b.meanings(0), false)
                            }
                        } else {
                            let p = view(b.session);
                            if p.count > 0 && (p.english != 0 || p.unnumbered != 0) {
                                b.show(b.client(), &p)
                            }
                        }
                    })
                    .is_none()
                    {
                        b.hide()
                    }
                },
            ));
        } else {
            self.show(client, &p)
        }
    }
    pub fn click(self: &Rc<Self>, k: u32) {
        if self.live.get() && !self.expired() && !secure() {
            self.process(k, self.client());
        }
    }
    fn process(self: &Rc<Self>, k: u32, c: Id) -> bool {
        if c.is_null() || self.editing.replace(true) {
            return false;
        }
        set!(self.session, beginEdit);
        let result=catch(||{
            let (handled,value,prefix)=key(self.session,k);
            if let Some(value)=value{
                let mut range=HERE;
                if let Some(prefix)=prefix{
                    let selected=send!(Range,c,selectedRange);
                    let Some((at,len))=replacement(selected.location,selected.length,&prefix)else{self.clear();return false};
                    range=Range::new(at,len);
                    let existing=obj!(c,attributedSubstringFromRange:range);
                    if existing.is_null()||text(obj!(existing,string))!=prefix{self.clear();return false}
                }
                set!(c,insertText:ns(&converted(&value,self.traditional.get())),replacementRange:range);
                self.marked.set(false);set!(self.session,finish:YES);
            }
            if !handled&&self.marked.get(){
                if let (true,Some(s),_)=key(self.session,32){
                    set!(c,insertText:ns(&converted(&s,self.traditional.get())),replacementRange:HERE);set!(self.session,finish:YES)
                }
                self.clear()
            }else{self.refresh(c)}
            handled
        }).unwrap_or_else(||{self.clear();false});
        self.editing.set(false);
        set!(self.session, endEdit);
        result
    }
    fn commit(self: &Rc<Self>) {
        if self.editing.get() {
            return;
        }
        if self.marked.get() && self.live.get() && !secure() {
            self.process(32, self.client());
        }
        self.clear()
    }
    fn switch(self: &Rc<Self>, c: Id) {
        self.expired();
        let english = !self.manual.get() && !self.english.get();
        if self.marked.get() {
            self.process(0xe000, c);
        }
        self.clear();
        self.manual.set(english);
        self.config();
        if self.popup.get()
            && self.live.get()
            && !secure()
            && catch(|| {
                self.pill(
                    c,
                    vec![if english {
                        pack_name()
                    } else {
                        "中文".into()
                    }],
                    true,
                )
            })
            .is_none()
        {
            self.hide()
        }
    }
    fn event(self: &Rc<Self>, e: Id, c: Id) -> bool {
        if secure() {
            self.alone.set(false);
            self.clear();
            return false;
        }
        let code = single(send!(u16, e, keyCode));
        let flags = send!(usize, e, modifierFlags);
        let shortcuts = flags & (COMMAND | CTRL | OPTION | SHIFT);
        let kind = send!(usize, e, type);
        if kind == 12 {
            if code != self.switch.get() || shortcuts & !modifier(code) != 0 {
                self.alone.set(false);
                return false;
            }
            if code == 57 {
                self.switch(c);
                return true;
            }
            if flags & modifier(code) != 0 {
                self.alone.set(true);
                return false;
            }
            if self.alone.replace(false) {
                self.switch(c);
                return true;
            }
            return false;
        }
        if kind != 10 {
            return false;
        }
        self.alone.set(false);
        if shortcuts == 0 && code == self.switch.get() && modifier(code) == 0 {
            if !yes!(e, isARepeat) {
                self.switch(c)
            }
            return true;
        }
        let chars = text(obj!(e, characters));
        let mut units = chars.encode_utf16();
        let first = units.next().filter(|_| units.next().is_none());
        if self.manual.get()
            && self.switch.get() == 57
            && flags & CAPS != 0
            && shortcuts & !SHIFT == 0
            && chars.len() == 1
            && chars.as_bytes()[0].is_ascii_alphabetic()
        {
            let v = if shortcuts != 0 {
                chars.to_ascii_uppercase()
            } else {
                chars.to_ascii_lowercase()
            };
            if !self.process(v.as_bytes()[0] as u32, c) {
                set!(c,insertText:ns(&v),replacementRange:HERE)
            }
            return true;
        }
        self.expired();
        if self.marked.get() && shortcuts == CTRL | SHIFT {
            match text(obj!(e, charactersIgnoringModifiers))
                .to_ascii_lowercase()
                .as_str()
            {
                "p" => return self.process(0xe010, c),
                "d" => return self.process(0xe011, c),
                "f" => return self.process(0xe012, c),
                _ => {}
            }
        }
        if shortcuts & (COMMAND | CTRL | OPTION) != 0 || first.is_none() {
            self.commit();
            return false;
        }
        self.process(first.unwrap() as u32, c)
    }
}
use crate::prefs::get as get_pref;
extern "C-unwind" fn init(o: Id, _: Sel, s: Id, owner: Id, active: Bool, manual: Bool) -> Id {
    let o: Id = unsafe { o.send_super_message(class!(NSObject), sel!(init), ()) };
    if o.is_null() {
        return NIL;
    }
    let mut b = Behavior::default();
    b.session = s;
    b.owner = weak(owner);
    b.live.set(active.as_bool());
    b.manual.set(manual.as_bool());
    let b = Rc::new(b);
    unsafe { attach(o, b) }
    set!(center(),addObserver:o,selector:sel!(preferences:),name:ns(CHANGE),object:NIL);
    get(o).preferences();
    o
}
extern "C-unwind" fn dealloc(o: Id, _: Sel) {
    set!(center(),removeObserver:o);
    unsafe { destroy::<Rc<Behavior>>(o, class!(NSObject)) }
}
extern "C-unwind" fn preferences(o: Id, _: Sel, _: Id) {
    get(o).preferences()
}
extern "C-unwind" fn active(o: Id, _: Sel) -> Bool {
    Bool::new(get(o).live.get())
}
extern "C-unwind" fn ready(o: Id, _: Sel) -> Bool {
    let b = get(o);
    Bool::new(
        !b.editing.get()
            && !b.marked.get()
            && !b.alone.get()
            && b.notice.get().is_null()
            && b.suggestion.get().is_null()
            && !b.visible(),
    )
}
extern "C-unwind" fn activate(o: Id, _: Sel, _: Id) {
    let b = get(o);
    b.live.set(true);
    b.preferences()
}
extern "C-unwind" fn deactivate(o: Id, _: Sel, _: Id) {
    let b = get(o);
    if b.marked.get() && !b.editing.get() {
        b.commit()
    }
    b.live.set(false);
    b.alone.set(false);
    b.clear()
}
extern "C-unwind" fn close(o: Id, _: Sel) {
    let b = get(o);
    b.live.set(false);
    b.clear()
}
extern "C-unwind" fn commit(o: Id, _: Sel, _: Id) {
    get(o).commit()
}
extern "C-unwind" fn events(_: Id, _: Sel, _: Id) -> usize {
    (1 << 10) | (1 << 12)
}
extern "C-unwind" fn event(o: Id, _: Sel, e: Id, c: Id) -> Bool {
    Bool::new(get(o).event(e, c))
}
extern "C-unwind" fn show(_: Id, _: Sel, _: Id) {
    open(file_url("/Applications/Rustype Settings.app"));
}
extern "C-unwind" fn menu(o: Id, _: Sel) -> Id {
    let menu = new!(NSMenu,initWithTitle:ns("Rustype"));
    let item = obj!(menu,addItemWithTitle:label("Rustype Settings"),action:sel!(showPreferences:),keyEquivalent:ns(","));
    set!(item,setTarget:o);
    menu
}
pub fn register(protocol: &objc2::runtime::AnyProtocol) {
    let mut b = build(&CString::new(crate::BEHAVIOR).unwrap(), class!(NSObject));
    b.add_protocol(protocol);
    unsafe {
        b.add_class_method(
            sel!(verify:),
            crate::typing_test::verify as extern "C-unwind" fn(*const AnyClass, Sel, Id) -> i32,
        )
    }
    method!(b,initWithSession:Id,owner:Id,active:Bool,manual:Bool=>init);
    method!(b, dealloc, dealloc);
    method!(b,preferences:Id=>preferences);
    method!(b, canReload, ready);
    method!(b, isActive, active);
    method!(b,activateServer:Id=>activate);
    method!(b,deactivateServer:Id=>deactivate);
    method!(b, inputControllerWillClose, close);
    method!(b,commitComposition:Id=>commit);
    method!(b,recognizedEvents:Id=>events);
    method!(b,handleEvent:Id,client:Id=>event);
    method!(b,showPreferences:Id=>show);
    method!(b, menu, menu);
    b.register();
}
