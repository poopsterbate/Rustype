//! AppKit controls. All coordinates are points, measured from the upper left.
use crate::{
    cocoa::*,
    prefs::{accent, label},
    settings::Action,
};
#[derive(Copy, Clone, PartialEq)]
pub enum Kind {
    Plain,
    Link,
    Primary,
    Segment,
    Nav,
    Dot,
    Switch,
    Step,
}
use Kind::*;
struct Canvas {
    fill: Hold,
    line: Hold,
    radius: f64,
}
pub struct Button {
    pub action: Action,
    pub kind: Kind,
    pub chosen: bool,
}
fn night(appearance: Id) -> bool {
    let names = array(&[ns("NSAppearanceNameDarkAqua"), ns("NSAppearanceNameAqua")]);
    text(obj!(appearance,bestMatchFromAppearancesWithNames:names)) == "NSAppearanceNameDarkAqua"
}
fn dynamic(f: impl Fn(bool) -> Id + 'static) -> Id {
    let block = block2::RcBlock::new(move |a: Id| f(night(a)));
    obj!(class!(NSColor),colorWithName:NIL,dynamicProvider:&*block)
}
pub fn pair(light: u32, dark: u32) -> Id {
    dynamic(move |night| rgb(if night { dark } else { light }))
}
pub fn paper() -> Id {
    pair(0xf6f7f9, 0x1b1d21)
}
pub fn surface() -> Id {
    pair(0xffffff, 0x26292e)
}
pub fn side() -> Id {
    pair(0xeff2f6, 0x202226)
}
pub fn border() -> Id {
    pair(0xdee3ea, 0x393c43)
}
pub fn ink() -> Id {
    pair(0x192230, 0xf5f6f8)
}
pub fn detail() -> Id {
    pair(0x5c6675, 0xb0b8c2)
}
pub fn action() -> Id {
    let held = Hold::default();
    held.set(accent());
    dynamic(move |dark| {
        let mut c = obj!(held.get(),colorUsingColorSpace:obj!(class!(NSColorSpace),sRGBColorSpace));
        if c.is_null() {
            return rgb(0x1476d4);
        }
        for _ in 0..12 {
            let level = 0.213 * num!(c, redComponent)
                + 0.715 * num!(c, greenComponent)
                + 0.072 * num!(c, blueComponent);
            if (dark && level >= 0.66) || (!dark && level <= 0.38) {
                break;
            }
            c = obj!(c,blendedColorWithFraction:0.12f64,ofColor:rgb(if dark{0xffffff}else{0}));
        }
        c
    })
}
fn box_view(parent: Id, frame: Rect, fill: Id, radius: f64, line: Id) -> Id {
    let view = auto(obj!(obj!(AnyClass::get(c"RTCanvas").unwrap(),alloc),initWithFrame:frame));
    let s = Canvas {
        fill: Hold::default(),
        line: Hold::default(),
        radius,
    };
    s.fill.set(fill);
    s.line.set(line);
    unsafe { attach(view, s) }
    if !parent.is_null() {
        set!(parent,addSubview:view)
    }
    view
}
pub fn panel(parent: Id, x: f64, y: f64, w: f64, h: f64, fill: Id, radius: f64, line: Id) -> Id {
    box_view(parent, rect(x, y, w, h), fill, radius, line)
}
pub fn line(
    parent: Id,
    s: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    size: f64,
    bold: bool,
    color: Id,
) -> Id {
    let l = obj!(class!(NSTextField),wrappingLabelWithString:label(s));
    set!(l,setFrame:rect(x,y,w,h));
    set!(l,setTextColor:color);
    set!(l,setFont:font(size,bold));
    set!(parent,addSubview:l);
    l
}
pub fn mark(parent: Id, x: f64, y: f64, size: f64) {
    let image = new!(NSImage,initWithContentsOfFile:ns(&resource("About","png")));
    let view = obj!(class!(NSImageView),imageViewWithImage:image);
    set!(view,setFrame:rect(x,y,size,size));
    set!(view,setImageScaling:3usize);
    set!(parent,addSubview:view);
}
pub fn card(parent: Id, y: f64, h: f64, title: &str, hint: &str, width: f64) {
    panel(
        parent,
        0.,
        y,
        bounds(parent).size.width,
        h,
        surface(),
        10.,
        border(),
    );
    line(
        parent,
        title,
        16.,
        y + ((h - if hint.is_empty() { 19. } else { 39. }) / 2.).round(),
        width,
        20.,
        14.,
        true,
        ink(),
    );
    if !hint.is_empty() {
        line(
            parent,
            hint,
            16.,
            y + (h / 2.).round() + 3.,
            width,
            19.,
            12.,
            false,
            detail(),
        );
    }
}
pub fn scroll(parent: Id, r: Rect) -> Id {
    let s = new!(NSScrollView,initWithFrame:r);
    set!(s,setHasVerticalScroller:YES);
    set!(s,setAutohidesScrollers:YES);
    set!(s,setDrawsBackground:NO);
    set!(s,setScrollerStyle:1isize);
    set!(s,setBorderType:0usize);
    set!(parent,addSubview:s);
    s
}
pub fn button(
    parent: Id,
    owner: Id,
    title: &str,
    frame: Rect,
    kind: Kind,
    chosen: bool,
    act: Action,
) -> Id {
    let b = auto(obj!(obj!(AnyClass::get(c"RTButton").unwrap(),alloc),initWithFrame:frame));
    set!(b,setBordered:NO);
    set!(b,setTitle:label(title));
    set!(b,setTarget:owner);
    set!(b,setAction:sel!(click:));
    set!(b,setAccessibilityLabel:label(title));
    if matches!(kind, Segment | Dot | Switch | Nav) {
        set!(b,setAccessibilityValue:number(chosen as isize))
    }
    if kind == Switch {
        set!(b,setAccessibilityRole:ns("AXCheckBox"))
    }
    unsafe {
        attach(
            b,
            Button {
                action: act,
                kind,
                chosen,
            },
        )
    }
    set!(parent,addSubview:b);
    b
}
extern "C-unwind" fn flipped(_: Id, _: Sel) -> Bool {
    YES
}
extern "C-unwind" fn changed(o: Id, s: Sel) {
    let parent = if yes!(o,isKindOfClass:class!(NSButton)) {
        class!(NSButton)
    } else {
        class!(NSView)
    };
    unsafe { o.send_super_message::<_, ()>(parent, s, ()) }
    set!(o,setNeedsDisplay:YES)
}
extern "C-unwind" fn free_canvas(o: Id, _: Sel) {
    unsafe { destroy::<Canvas>(o, class!(NSView)) }
}
extern "C-unwind" fn free_button(o: Id, _: Sel) {
    unsafe { destroy::<Button>(o, class!(NSButton)) }
}
extern "C-unwind" fn paint(o: Id, _: Sel, _: Rect) {
    if let Some(s) = unsafe { state::<Canvas>(o) } {
        tile(bounds(o), s.radius, s.fill.get(), s.line.get())
    }
}
pub fn symbol(parent: Id, s: &str, r: Rect, color: Id) {
    let image = obj!(class!(NSImage),imageWithSystemSymbolName:ns(s),accessibilityDescription:NIL);
    if image.is_null() {
        return;
    }
    let view = obj!(class!(NSImageView),imageViewWithImage:image);
    set!(view,setFrame:r);
    set!(view,setImageScaling:3usize);
    set!(view,setContentTintColor:color);
    set!(parent,addSubview:view);
}
extern "C-unwind" fn paint_button(o: Id, _: Sel, _: Rect) {
    let Some(b) = (unsafe { state::<Button>(o) }) else {
        return;
    };
    let r = bounds(o);
    let w = r.size.width;
    let h = r.size.height;
    let c = action();
    let mut fg = ink();
    match b.kind {
        Dot => {
            if b.chosen {
                let ring =
                    obj!(class!(NSBezierPath),bezierPathWithOvalInRect:rect(1.,1.,w-2.,h-2.));
                set!(ring,setLineWidth:1.6f64);
                set!(c, setStroke);
                set!(ring, stroke)
            }
            if let Action::Color(v) = b.action
                && v >= 0
            {
                tile(rect(4., 4., w - 8., h - 8.), h / 2., rgb(v as _), NIL)
            }
            return;
        }
        Switch => {
            tile(
                r,
                h / 2.,
                if b.chosen { c } else { side() },
                if b.chosen { NIL } else { detail() },
            );
            tile(
                rect(if b.chosen { w - h + 4. } else { 4. }, 4., h - 8., h - 8.),
                h / 2.,
                if b.chosen {
                    pair(0xffffff, 0x101921)
                } else {
                    detail()
                },
                NIL,
            );
            return;
        }
        Nav => {
            if b.chosen {
                tile(r, 7., alpha(c, 0.1), NIL);
                tile(rect(0., (h - 18.) / 2., 3., 18.), 1.5, c, NIL)
            }
        }
        Primary => {
            tile(r, 6., c, NIL);
            fg = pair(0xffffff, 0x101921)
        }
        Segment => {
            if b.chosen {
                tile(r, 5., surface(), border());
                fg = c
            }
        }
        Step => tile(r, 6., side(), NIL),
        Link => fg = c,
        Plain => tile(r, 6., surface(), border()),
    }
    if yes!(o, isHighlighted) {
        tile(r, 6., alpha(fg, 0.09), NIL)
    }
    if !yes!(o, isEnabled) {
        fg = alpha(fg, 0.38)
    }
    let size = match b.kind {
        Step => 18.,
        Primary => 14.,
        _ => 13.,
    };
    let attr = attrs(font(size, b.kind == Primary || b.chosen), fg);
    let title = obj!(o, title);
    let d = measure(title, attr);
    set!(title,drawAtPoint:Point::new(if b.kind==Nav{43.}else{((w-d.width)/2.).round()},((h-d.height)/2.).round()),withAttributes:attr)
}
pub fn register() {
    let mut b = build(c"RTCanvas", class!(NSView));
    method!(b, isFlipped, flipped);
    method!(b,drawRect:Rect=>paint);
    method!(b, dealloc, free_canvas);
    method!(b, viewDidChangeEffectiveAppearance, changed);
    b.register();
    let mut b = build(c"RTButton", class!(NSButton));
    method!(b,drawRect:Rect=>paint_button);
    method!(b, dealloc, free_button);
    method!(b, viewDidChangeEffectiveAppearance, changed);
    b.register();
}
