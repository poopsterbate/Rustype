//! Candidate presentation stays inside the versioned typing library.
use crate::{
    abi::Page,
    behavior::{Behavior, utf},
    cocoa::*,
    prefs::converted,
};
use std::rc::{Rc, Weak as WeakRc};
#[derive(Default)]
pub struct Strip {
    view: Id,
    owner: WeakRc<Behavior>,
    tracking: Hold,
    hover: Hold,
    slot: Cell<usize>,
    boxes: RefCell<Vec<(Rect, Hold)>>,
    current: Cell<usize>,
    row: Cell<f64>,
    caption: RefCell<String>,
    paging: RefCell<String>,
    pub notice: Cell<bool>,
    pub definitions: RefCell<Vec<String>>,
    sense: Cell<usize>,
}
impl Strip {
    pub fn get<'a>(view: Id) -> &'a Self {
        unsafe { state::<Self>(view) }.unwrap()
    }
    pub fn create(b: &Rc<Behavior>, r: Rect) -> Id {
        let cls = AnyClass::get(&CString::new(crate::STRIP).unwrap()).unwrap();
        let view = auto(obj!(obj!(cls,alloc),initWithFrame:r));
        unsafe {
            attach(
                view,
                Self {
                    view,
                    owner: Rc::downgrade(b),
                    slot: Cell::new(NONE),
                    ..Default::default()
                },
            )
        }
        view
    }
    pub fn clear(&self) {
        self.cancel();
        self.notice.set(false);
        self.boxes.borrow_mut().clear();
        self.paging.borrow_mut().clear();
        self.caption.borrow_mut().clear();
    }
    pub fn cancel(&self) {
        self.hover.cancel();
        self.slot.set(NONE);
        self.set_meanings(vec![])
    }
    pub fn set_meanings(&self, pages: Vec<String>) {
        self.definitions.replace(pages);
        self.sense.set(0);
        set!(self.view,setNeedsDisplay:YES);
    }
    fn hit(&self, p: Point) -> usize {
        self.boxes
            .borrow()
            .iter()
            .position(|(r, _)| {
                p.x >= r.origin.x
                    && p.x < r.origin.x + r.size.width
                    && p.y >= 0.
                    && p.y < r.size.height
            })
            .unwrap_or(NONE)
    }
    pub fn follow(&self, elapsed: f64) {
        let slot = if self.owner.upgrade().is_some_and(|b| b.automatic()) {
            self.current.get()
        } else {
            NONE
        };
        self.schedule(slot, elapsed, false);
    }
    fn schedule(&self, i: usize, elapsed: f64, mouse: bool) {
        let Some(b) = self.owner.upgrade() else {
            return;
        };
        if self.notice.get() || b.hover.get() == 0. || self.slot.get() == i {
            return;
        }
        self.cancel();
        if i >= self.boxes.borrow().len() {
            return;
        }
        self.slot.set(i);
        let view = weak(self.view);
        self.hover.set(timer(
            (b.hover.get() - elapsed).max(0.001),
            false,
            move |t| {
                let v = load(&view);
                if v.is_null() {
                    return;
                }
                let s = Self::get(v);
                let w = obj!(v, window);
                if s.hover.get() != t || s.slot.get() != i || w.is_null() || !yes!(w, isVisible) {
                    return;
                }
                s.hover.set(NIL);
                if mouse {
                    let p = send!(Point, w, mouseLocationOutsideOfEventStream);
                    if s.hit(send!(Point,v,convertPoint:p,fromView:NIL)) != i {
                        s.follow(0.);
                        return;
                    }
                }
                if let Some(b) = s.owner.upgrade() {
                    s.set_meanings(b.meanings(i))
                }
            },
        ))
    }
    pub fn meaning(&self) -> String {
        self.definitions
            .borrow()
            .get(self.sense.get())
            .cloned()
            .unwrap_or_default()
    }
    pub fn turn(&self, p: Point) -> bool {
        let n = self.definitions.borrow().len();
        if n == 0 || (!self.notice.get() && p.y < self.row.get()) {
            return false;
        }
        let edge = bounds(self.view).size.width - p.x;
        if n > 1 && ((4.0..29.).contains(&edge) || (57.0..82.).contains(&edge)) {
            self.sense
                .set((self.sense.get() + if edge < 29. { 1 } else { n - 1 }) % n);
            set!(self.view,setNeedsDisplay:YES)
        }
        true
    }
    pub fn layout(&self, b: &Behavior, page: &Page, screen: f64, old: f64) -> (f64, f64) {
        self.clear();
        let f = b.font.get();
        let size = num!(f, pointSize);
        let row = (size * 2.3).ceil();
        self.row.set(row);
        self.current.set(page.selected as usize);
        let mut x = 5.;
        let count = (page.count as usize).min(5);
        for i in 0..count {
            let word = converted(&utf(page.items[i]), b.traditional.get());
            let prefix = if page.unnumbered != 0 {
                String::new()
            } else {
                format!("{}  ", i + 1)
            };
            let value = new!(NSMutableAttributedString,initWithString:ns(&format!("{prefix}{word}")),attributes:attrs(f,obj!(class!(NSColor),labelColor)));
            if !prefix.is_empty() {
                let c = if i == self.current.get() {
                    b.accent.get()
                } else {
                    obj!(class!(NSColor), secondaryLabelColor)
                };
                set!(value,addAttribute:ns("NSColor"),value:c,range:Range::new(0,prefix.len()));
            }
            let len = word.encode_utf16().count();
            if b.gap.get() != 0.
                && len > 1
                && matches!(word.encode_utf16().next(), Some(0x3400..=0x9fff))
            {
                set!(value,addAttribute:ns("NSKern"),value:real(b.gap.get()),range:Range::new(prefix.len(),len-1));
            }
            let min = (size * if page.unnumbered != 0 { 8.2 } else { 4.55 }).ceil();
            let w = (send!(Size, value, size).width.ceil() + 18.)
                .max(min)
                .min((screen - 12.) / count as f64);
            let held = Hold::default();
            held.set(value);
            self.boxes.borrow_mut().push((rect(x, 0., w, row), held));
            x += w;
        }
        let caption = converted(&utf(page.reading), b.traditional.get()) + &utf(page.hint);
        let extra = measure(ns(&caption), attrs(f, NIL)).width.ceil()
            + if page.pages > 1 { 114. } else { 72. };
        self.caption.replace(caption);
        self.paging.replace(if page.pages > 1 {
            format!("‹   {} / {}   ›", page.page + 1, page.pages)
        } else if page.unnumbered != 0 {
            "Tab".into()
        } else {
            String::new()
        });
        (
            (x + 5.)
                .max(size * 23. + 12.)
                .max(old)
                .max(extra)
                .min(screen),
            row * 2.,
        )
    }
    fn draw_meaning(&self, b: &Behavior, w: f64, y: f64) {
        let pages = self.definitions.borrow();
        let n = pages.len();
        if n == 0 {
            return;
        }
        let width = w - if n > 1 { 96. } else { 24. };
        let style = text_style(b.font.get(), obj!(class!(NSColor), labelColor));
        let mut value = ns(&pages[self.sense.get()]);
        if measure(value, style).width > width {
            value = ns(&pages[self.sense.get()].replace("   ·   ", " · "))
        }
        let size = num!(b.font.get(), pointSize);
        set!(value,drawInRect:rect(12.,y,width.max(0.),(size*1.5).ceil()),withAttributes:style);
        if n < 2 {
            return;
        }
        let marker = attrs(font(12., false), obj!(class!(NSColor), secondaryLabelColor));
        let count = ns(&format!("{}/{}", self.sense.get() + 1, n));
        let mid = y + size * 0.65;
        set!(count,drawAtPoint:Point::new((w-43.-measure(count,marker).width/2.).round(),(mid-7.).round()),withAttributes:marker);
        set!(b.accent.get(), setStroke);
        for d in [-1., 1.] {
            let x = w - 43. + 27. * d;
            let a = obj!(class!(NSBezierPath), bezierPath);
            set!(a,setLineWidth:1.5f64);
            set!(a,moveToPoint:Point::new(x-2.*d,mid+4.));
            set!(a,lineToPoint:Point::new(x+2.*d,mid));
            set!(a,lineToPoint:Point::new(x-2.*d,mid-4.));
            set!(a, stroke);
        }
    }
    fn draw(&self) {
        let Some(b) = self.owner.upgrade() else {
            return;
        };
        let r = bounds(self.view);
        let w = r.size.width;
        let h = r.size.height;
        let color = b.accent.get();
        let f = b.font.get();
        let size = num!(f, pointSize);
        let bg = obj!(class!(NSColor), windowBackgroundColor);
        unsafe { NSRectFillUsingOperation(r, 0) }
        let n = self.definitions.borrow().len();
        if self.notice.get() {
            tile(
                r,
                h / 2.,
                alpha(obj!(bg,blendedColorWithFraction:0.14f64,ofColor:color), 1.),
                NIL,
            );
            if n > 1 {
                self.draw_meaning(&b, w, (h / 2. - size * 0.65).round())
            } else if n == 1 {
                let a = attrs(f, obj!(class!(NSColor), labelColor));
                let s = ns(&self.definitions.borrow()[0]);
                let d = measure(s, a);
                set!(s,drawAtPoint:Point::new(((w-d.width)/2.).round(),((h-d.height)/2.).round()),withAttributes:a)
            }
            return;
        }
        tile(r, 9., bg, NIL);
        let row = self.row.get();
        let baseline = (row - size * 1.25) / 2.;
        if n != 0 {
            self.draw_meaning(&b, w, row + baseline)
        } else {
            let style = text_style(f, obj!(class!(NSColor), secondaryLabelColor));
            let paging = self.paging.borrow();
            set!(ns(&self.caption.borrow()),drawInRect:rect(12.,row,w-if paging.is_empty(){24.}else{104.},row-baseline),withAttributes:style);
            if !paging.is_empty() {
                let label = ns(&paging);
                set!(label,drawAtPoint:Point::new(w-measure(label,style).width-12.,row+baseline),withAttributes:style);
            }
        }
        tile(
            rect(9., row, w - 18., 0.5),
            0.,
            obj!(class!(NSColor), separatorColor),
            NIL,
        );
        for (i, (r, label)) in self.boxes.borrow().iter().enumerate() {
            let x = r.origin.x;
            let w = r.size.width;
            if i == self.current.get() {
                tile(
                    rect(x + 1., 3., w - 2., row - 6.),
                    6.,
                    alpha(color, 0.19),
                    NIL,
                );
                tile(rect(x + 2., 8., 3., row - 16.), 1.5, color, NIL)
            }
            let s = send!(Size, label.get(), size);
            set!(class!(NSGraphicsContext), saveGraphicsState);
            unsafe { NSRectClip(rect(x + 5., 0., w - 10., row)) }
            set!(label.get(),drawAtPoint:Point::new((x+7.).max(x+(w-s.width)/2.),(row-s.height)/2.));
            set!(class!(NSGraphicsContext), restoreGraphicsState);
        }
    }
}
fn text_style(f: Id, c: Id) -> Id {
    let line = new!(NSMutableParagraphStyle);
    set!(line,setLineBreakMode:4isize);
    dict(&[
        (ns("NSFont"), f),
        (ns("NSColor"), c),
        (ns("NSParagraphStyle"), line),
    ])
}
extern "C-unwind" fn tracking(o: Id, s: Sel) {
    unsafe { o.send_super_message::<_, ()>(class!(NSView), s, ()) }
    let Some(st) = (unsafe { state::<Strip>(o) }) else {
        return;
    };
    if !st.tracking.get().is_null() {
        set!(o,removeTrackingArea:st.tracking.get())
    }
    let a =
        new!(NSTrackingArea,initWithRect:Rect::default(),options:0x283usize,owner:o,userInfo:NIL);
    st.tracking.set(a);
    set!(o,addTrackingArea:a)
}
extern "C-unwind" fn dealloc(o: Id, _: Sel) {
    unsafe { destroy::<Strip>(o, class!(NSView)) }
}
extern "C-unwind" fn draw(o: Id, _: Sel, _: Rect) {
    if let Some(s) = unsafe { state::<Strip>(o) } {
        s.draw()
    }
}
extern "C-unwind" fn appearance(o: Id, cmd: Sel) {
    unsafe { o.send_super_message::<_, ()>(class!(NSView), cmd, ()) }
    set!(o,setNeedsDisplay:YES)
}
extern "C-unwind" fn first(_: Id, _: Sel, _: Id) -> Bool {
    YES
}
extern "C-unwind" fn mouse(o: Id, cmd: Sel, e: Id) {
    let s = Strip::get(o);
    if cmd == sel!(mouseExited:) {
        s.follow(0.);
        return;
    }
    let p = send!(Point,o,convertPoint:send!(Point,e,locationInWindow),fromView:NIL);
    let i = s.hit(p);
    if cmd == sel!(mouseDown:) {
        if s.turn(p) || s.notice.get() {
            return;
        }
        let w = bounds(o).size.width;
        let k = if p.y > s.row.get() && s.paging.borrow().starts_with('‹') && p.x > w - 90. {
            if p.x < w - 45. { 0xf72c } else { 0xf72d }
        } else if i != NONE {
            (if *s.paging.borrow() == "Tab" {
                0xe001
            } else {
                49
            }) + i as u32
        } else {
            return;
        };
        if let Some(b) = s.owner.upgrade() {
            b.click(k)
        }
    } else if !s.notice.get() && (s.definitions.borrow().is_empty() || p.y < s.row.get()) {
        if i == NONE || (s.owner.upgrade().is_some_and(|b| b.automatic()) && i == s.current.get()) {
            s.follow(0.)
        } else {
            s.schedule(i, 0., true)
        }
    }
}
pub fn register() {
    let mut b = build(&CString::new(crate::STRIP).unwrap(), class!(NSView));
    method!(b, dealloc, dealloc);
    method!(b,drawRect:Rect=>draw);
    method!(b, updateTrackingAreas, tracking);
    method!(b, viewDidChangeEffectiveAppearance, appearance);
    method!(b,acceptsFirstMouse:Id=>first);
    method!(b,mouseDown:Id=>mouse);
    method!(b,mouseExited:Id=>mouse);
    method!(b,mouseEntered:Id=>mouse);
    method!(b,mouseMoved:Id=>mouse);
    b.register();
}
