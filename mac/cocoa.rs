//! Shared Cocoa boundary. All object pointers returned here are borrowed
//! until the current autorelease pool drains. Long-lived fields use Hold.
//! objc2 selects the correct message ABI (including x86_64 CGRect returns).
#![allow(dead_code, unused_macros, unused_imports)]
pub use objc2::{
    class,
    rc::{Retained, Weak, autoreleasepool},
    runtime::{AnyClass, AnyObject, Bool, ClassBuilder, MessageReceiver, Sel},
    sel,
};
pub use objc2_foundation::{NSPoint as Point, NSRange as Range, NSRect as Rect, NSSize as Size};
pub use std::{
    cell::{Cell, RefCell},
    ffi::{CStr, CString, c_char, c_void},
    ptr::{null, null_mut},
};
pub type Id = *mut AnyObject;
pub const NIL: Id = null_mut();
pub const YES: Bool = Bool::YES;
pub const NO: Bool = Bool::NO;
pub const NONE: usize = isize::MAX as usize;

macro_rules! send {
    ($t:ty,$r:expr,$method:ident) => {{
        let recv=$r;
        unsafe {recv.send_message::<_, $t>(sel!($method),())}
    }};
    ($t:ty,$r:expr,$($name:ident:$v:expr),+ $(,)?) => {{
        let recv=$r;
        let args=($($v,)+);
        unsafe {recv.send_message::<_,$t>(sel!($($name:)+),args)}
    }};
}
macro_rules! obj {($($args:tt)*)=>{send!(Id,$($args)*)}}
macro_rules! yes {($($args:tt)*)=>{send!(Bool,$($args)*).as_bool()}}
macro_rules! int {($($args:tt)*)=>{send!(isize,$($args)*)}}
macro_rules! num {($($args:tt)*)=>{send!(f64,$($args)*)}}
macro_rules! set {($($args:tt)*)=>{send!((),$($args)*)}}
macro_rules! new {($name:ident)=>{auto(obj!(class!($name),new))};($name:ident,$($args:tt)*)=>{auto(obj!(obj!(class!($name),alloc),$($args)*))}}
macro_rules! method {
    ($builder:expr,$name:ident,$f:expr)=>{unsafe{$builder.add_method(sel!($name),$f as extern "C-unwind" fn(Id,Sel)->_)}};
    ($builder:expr,$($name:ident : $arg:ty),+ => $f:expr)=>{unsafe{$builder.add_method(sel!($($name:)+),$f as extern "C-unwind" fn(Id,Sel,$($arg),+)->_)}};
}
pub fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect::new(Point::new(x, y), Size::new(w, h))
}
pub fn ns(s: &str) -> Id {
    auto(
        obj!(obj!(class!(NSString),alloc),initWithBytes:s.as_ptr().cast::<c_void>(),length:s.len(),encoding:4usize),
    )
}
pub fn text(o: Id) -> String {
    if o.is_null() {
        return String::new();
    }
    let p = send!(*const c_char, o, UTF8String);
    if p.is_null() {
        return String::new();
    }
    let n = send!(usize,o,lengthOfBytesUsingEncoding:4usize);
    String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(p.cast(), n) }).into_owned()
}
pub fn auto(o: Id) -> Id {
    if o.is_null() {
        return NIL;
    }
    Retained::autorelease_ptr(unsafe { Retained::from_raw(o) }.unwrap())
}
pub fn weak(o: Id) -> Option<Weak<AnyObject>> {
    unsafe { o.as_ref() }.map(Weak::new)
}
pub fn load(w: &Option<Weak<AnyObject>>) -> Id {
    w.as_ref()
        .and_then(Weak::load)
        .map_or(NIL, Retained::autorelease_ptr)
}
#[derive(Default)]
pub struct Hold(Cell<Id>);
impl Hold {
    pub fn get(&self) -> Id {
        self.0.get()
    }
    pub fn set(&self, o: Id) {
        let new = unsafe { Retained::retain(o) }.map_or(NIL, Retained::into_raw);
        drop(unsafe { Retained::from_raw(self.0.replace(new)) });
    }
    pub fn cancel(&self) {
        let timer = self.get();
        if !timer.is_null() {
            set!(timer, invalidate);
            self.set(NIL)
        }
    }
}
impl Drop for Hold {
    fn drop(&mut self) {
        self.set(NIL)
    }
}
pub fn array(items: &[Id]) -> Id {
    obj!(class!(NSArray),arrayWithObjects:items.as_ptr(),count:items.len())
}
pub fn items(a: Id) -> Vec<Id> {
    if a.is_null() {
        return vec![];
    }
    (0..send!(usize, a, count))
        .map(|i| obj!(a,objectAtIndex:i))
        .collect()
}
pub fn dict(pairs: &[(Id, Id)]) -> Id {
    let d = obj!(class!(NSMutableDictionary), dictionary);
    for &(key, v) in pairs {
        if !v.is_null() {
            set!(d,setObject:v,forKey:key);
        }
    }
    d
}
pub fn number(v: isize) -> Id {
    obj!(class!(NSNumber),numberWithInteger:v)
}
pub fn real(v: f64) -> Id {
    obj!(class!(NSNumber),numberWithDouble:v)
}
pub fn bundle() -> Id {
    obj!(class!(NSBundle), mainBundle)
}
pub fn info(key: &str) -> String {
    text(obj!(bundle(),objectForInfoDictionaryKey:ns(key)))
}
pub fn version() -> String {
    info("CFBundleShortVersionString")
}
pub fn file_url(path: &str) -> Id {
    obj!(class!(NSURL),fileURLWithPath:ns(path))
}
pub fn resource(name: &str, ext: &str) -> String {
    text(obj!(bundle(),pathForResource:ns(name),ofType:ns(ext)))
}
pub fn plist(path: &str, key: &str) -> Option<String> {
    let d = obj!(class!(NSDictionary),dictionaryWithContentsOfFile:ns(path));
    if d.is_null() {
        return None;
    }
    let v = obj!(d,objectForKey:ns(key));
    (!v.is_null() && yes!(v,isKindOfClass:class!(NSString))).then(|| text(v))
}
pub fn now() -> f64 {
    num!(obj!(class!(NSProcessInfo), processInfo), systemUptime)
}
pub fn until(secs: f64) -> Id {
    obj!(class!(NSDate),dateWithTimeIntervalSinceNow:secs)
}
pub fn spin(secs: f64) {
    set!(obj!(class!(NSRunLoop),currentRunLoop),runUntilDate:until(secs))
}
pub fn timer(interval: f64, repeat: bool, call: impl Fn(Id) + 'static) -> Id {
    let block = block2::RcBlock::new(call);
    obj!(class!(NSTimer),scheduledTimerWithTimeInterval:interval,repeats:Bool::new(repeat),block:&*block)
}
pub fn build(name: &CStr, parent: &AnyClass) -> ClassBuilder {
    let mut b = ClassBuilder::new(name, parent).expect("duplicate class");
    b.add_ivar::<*mut c_void>(c"_rustypeState");
    b
}
// Each class creates and destroys exactly one Box of its own state type.
// AppKit may reenter a method while handling an event. Only take shared
// references here, and release any RefCell guards before calling clients.
unsafe fn slot(o: Id) -> *mut *mut c_void {
    let object = unsafe { &*o };
    unsafe {
        object
            .class()
            .instance_variable(c"_rustypeState")
            .unwrap()
            .load_ptr(object)
    }
}
pub unsafe fn attach<T>(o: Id, value: T) {
    unsafe { *slot(o) = Box::into_raw(Box::new(value)).cast() }
}
pub unsafe fn state<'a, T>(o: Id) -> Option<&'a T> {
    if o.is_null() {
        return None;
    }
    unsafe { (*slot(o)).cast::<T>().as_ref() }
}
pub unsafe fn destroy<T>(o: Id, parent: &AnyClass) {
    unsafe {
        let p = slot(o).replace(null_mut());
        if !p.is_null() {
            drop(Box::from_raw(p.cast::<T>()))
        }
        o.send_super_message::<_, ()>(parent, sel!(dealloc), ());
    }
}
pub fn release(o: Id) {
    drop(unsafe { Retained::from_raw(o) })
}
pub fn catch<R>(f: impl FnOnce() -> R) -> Option<R> {
    objc2::exception::catch(std::panic::AssertUnwindSafe(f)).ok()
}
pub fn application() -> Id {
    obj!(class!(NSApplication), sharedApplication)
}
pub fn workspace() -> Id {
    obj!(class!(NSWorkspace), sharedWorkspace)
}
pub fn open(url: Id) -> bool {
    yes!(workspace(),openURL:url)
}
pub fn bounds(view: Id) -> Rect {
    send!(Rect, view, bounds)
}
pub fn rgb(c: u32) -> Id {
    let channel = |v: u32| (v & 255) as f64 / 255.;
    obj!(class!(NSColor),colorWithSRGBRed:channel(c>>16),green:channel(c>>8),blue:channel(c),alpha:1f64)
}
pub fn alpha(color: Id, a: f64) -> Id {
    obj!(color,colorWithAlphaComponent:a)
}
pub fn font(size: f64, bold: bool) -> Id {
    obj!(class!(NSFont),systemFontOfSize:size,weight:if bold{0.3f64}else{0.0})
}
pub fn attrs(face: Id, color: Id) -> Id {
    dict(&[(ns("NSFont"), face), (ns("NSColor"), color)])
}
pub fn measure(s: Id, style: Id) -> Size {
    send!(Size,s,sizeWithAttributes:style)
}
pub fn tile(r: Rect, radius: f64, fill: Id, line: Id) {
    let shape =
        obj!(class!(NSBezierPath),bezierPathWithRoundedRect:r,xRadius:radius,yRadius:radius);
    if !fill.is_null() {
        set!(fill, setFill);
        set!(shape, fill)
    }
    if !line.is_null() {
        set!(line, setStroke);
        set!(shape, stroke)
    }
}
pub fn animate(view: Id, path: &str, key: &str, start: f64, end: f64, duration: f64, delay: f64) {
    set!(view,setWantsLayer:YES);
    let layer = obj!(view, layer);
    let a = obj!(class!(CABasicAnimation),animationWithKeyPath:ns(path));
    set!(a,setFromValue:real(start));
    set!(a,setToValue:real(end));
    set!(a,setDuration:duration);
    if delay > 0.0 {
        let time = num!(layer,convertTime:unsafe{CACurrentMediaTime()},fromLayer:NIL);
        set!(a,setBeginTime:time+delay);
        set!(a,setFillMode:ns("forwards"));
        set!(a,setRemovedOnCompletion:NO);
    } else {
        set!(a,setTimingFunction:obj!(class!(CAMediaTimingFunction),functionWithName:ns("easeOut")));
    }
    set!(layer,addAnimation:a,forKey:ns(key));
}
#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {
    fn CACurrentMediaTime() -> f64;
}
#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    pub fn NSRectClip(r: Rect);
    pub fn NSRectFillUsingOperation(r: Rect, op: usize);
}
