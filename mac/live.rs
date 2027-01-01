//! The V1 Objective-C selector surface stays stable across typing images.
//! Never share a Rust allocation between two versions of a dynamically loaded image.
use crate::{
    abi::*,
    cocoa::*,
    loader::{Module, Session},
    queue,
};
use std::{
    collections::BTreeMap,
    rc::{Rc, Weak as RcWeak},
    sync::Arc,
};
thread_local! {
    static ACTIVE:RefCell<Option<Arc<Module>>>=const{RefCell::new(None)};
    static INPUTS:RefCell<BTreeMap<usize,RcWeak<Input>>>=const{RefCell::new(BTreeMap::new())};
    static NEXT:Cell<usize>=const{Cell::new(0)};
}
pub fn active() -> Arc<Module> {
    ACTIVE.with(|a| a.borrow().as_ref().unwrap().clone())
}
pub fn publish(module: Arc<Module>) {
    ACTIVE.with(|a| a.replace(Some(module.clone())));
    INPUTS.with(|list| {
        for &key in list.borrow().keys() {
            let next = module.clone();
            queue::background(0, move || {
                if let Some(s) = Session::new(next).filter(Session::learning) {
                    queue::main_thread(move || {
                        let input =
                            INPUTS.with(|list| list.borrow().get(&key).and_then(RcWeak::upgrade));
                        if let Some(input) = input
                            && Arc::ptr_eq(&active(), &s.module)
                        {
                            input.pending.replace(Some(s));
                            input.adopt();
                        }
                    })
                }
            })
        }
    })
}
struct Input {
    key: usize,
    me: Id,
    owner: Option<Weak<AnyObject>>,
    typing: Hold,
    current: RefCell<Session>,
    pending: RefCell<Option<Session>>,
    config: Cell<[bool; 4]>,
    translate: Cell<bool>,
    edits: Cell<usize>,
    reload: Hold,
    waiting: Cell<bool>,
}
impl Input {
    fn configure(&self) {
        let s = self.current.borrow();
        let [a, w, e, m] = self.config.get();
        unsafe {
            (s.module.api().config)(s.raw, a, w, e, m);
            if let Some(f) = s.module.translate_words {
                f(s.raw, self.translate.get())
            }
        }
    }
    fn attach(&self, live: bool) -> bool {
        let class = self.current.borrow().module.behavior;
        let new = obj!(obj!(class,alloc),initWithSession:self.me,owner:load(&self.owner),active:Bool::new(live),manual:Bool::new(self.config.get()[3]));
        if new.is_null() {
            return false;
        }
        self.typing.set(new);
        release(new);
        true
    }
    fn adopt(&self) {
        if self.edits.get() != 0 || self.pending.borrow().is_none() || !self.current.borrow().idle()
        {
            return;
        }
        let next = self.pending.take().unwrap();
        if !Arc::ptr_eq(&next.module, &active()) {
            return;
        }
        let changed = next.module.behavior != unsafe { &*self.typing.get() }.class();
        self.current.replace(next);
        self.configure();
        self.waiting.set(changed);
        self.schedule();
    }
    fn schedule(&self) {
        self.reload.cancel();
        if !self.waiting.get() {
            return;
        }
        let key = self.key;
        self.reload.set(timer(2., false, move |timer| {
            let Some(s) = INPUTS.with(|list| list.borrow().get(&key).and_then(RcWeak::upgrade))
            else {
                return;
            };
            if s.reload.get() != timer {
                return;
            }
            s.reload.set(NIL);
            let old = s.typing.get();
            if s.edits.get() == 0
                && yes!(old, canReload)
                && s.current.borrow().idle()
                && s.attach(yes!(old, isActive))
            {
                s.waiting.set(false)
            }
        }))
    }
}
impl Drop for Input {
    fn drop(&mut self) {
        self.reload.cancel();
        self.typing.set(NIL);
        let _ = INPUTS.try_with(|list| list.borrow_mut().remove(&self.key));
    }
}
fn input<'a>(o: Id) -> &'a Input {
    unsafe { state::<Rc<Input>>(o) }.unwrap()
}
pub fn create(owner: Id, attach: bool) -> Id {
    let Some(current) = Session::new(active()) else {
        return NIL;
    };
    let o = obj!(AnyClass::get(c"RTInput").unwrap(), new);
    let key = NEXT.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    let s = Rc::new(Input {
        key,
        me: o,
        owner: weak(owner),
        typing: Hold::default(),
        current: RefCell::new(current),
        pending: RefCell::new(None),
        config: Cell::new([true, true, true, false]),
        translate: Cell::new(false),
        edits: Cell::new(0),
        reload: Hold::default(),
        waiting: Cell::new(false),
    });
    INPUTS.with(|list| list.borrow_mut().insert(key, Rc::downgrade(&s)));
    unsafe { super::cocoa::attach(o, s) }
    if attach && !input(o).attach(false) {
        release(o);
        return NIL;
    }
    o
}
pub fn typing(o: Id) -> Id {
    input(o).typing.get()
}
pub fn for_event(o: Id) -> Id {
    let s = input(o);
    if s.waiting.get() {
        s.schedule()
    }
    s.typing.get()
}
pub fn generation(o: Id) -> String {
    input(o).current.borrow().module.version.clone()
}
extern "C-unwind" fn dealloc(o: Id, _: Sel) {
    unsafe { destroy::<Rc<Input>>(o, class!(NSObject)) }
}
extern "C-unwind" fn config(o: Id, _: Sel, a: Bool, w: Bool, e: Bool, m: Bool) {
    let s = input(o);
    s.config.set([a, w, e, m].map(Bool::as_bool));
    s.configure()
}
extern "C-unwind" fn get_translate(o: Id, _: Sel) -> Bool {
    Bool::new(input(o).translate.get())
}
extern "C-unwind" fn set_translate(o: Id, _: Sel, v: Bool) {
    input(o).translate.set(v.as_bool())
}
extern "C-unwind" fn begin(o: Id, _: Sel) {
    let s = input(o);
    s.edits.set(s.edits.get() + 1)
}
extern "C-unwind" fn end(o: Id, _: Sel) {
    let s = input(o);
    s.edits.set(s.edits.get().saturating_sub(1));
    s.adopt();
    if s.edits.get() == 0 && s.waiting.get() && s.reload.get().is_null() {
        s.schedule()
    }
}
extern "C-unwind" fn reset(o: Id, _: Sel) {
    let s = input(o);
    {
        let c = s.current.borrow();
        unsafe { (c.module.api().reset)(c.raw) }
    }
    s.adopt();
    if s.waiting.get() {
        s.schedule()
    }
}
extern "C-unwind" fn key(
    o: Id,
    _: Sel,
    k: u32,
    t: *mut *const c_char,
    r: *mut *const c_char,
) -> Bool {
    let c = input(o).current.borrow();
    Bool::new(unsafe { (c.module.api().key)(c.raw, k, t, r) })
}
extern "C-unwind" fn finish(o: Id, _: Sel, ok: Bool) {
    let c = input(o).current.borrow();
    unsafe { (c.module.api().finish)(c.raw, ok.as_bool()) }
}
extern "C-unwind" fn view(o: Id, _: Sel, page: Ptr) {
    let c = input(o).current.borrow();
    unsafe { (c.module.api().view)(c.raw, page.cast()) }
}
fn translated(o: Id, slot: usize, multiple: bool) -> Id {
    if slot >= 5 {
        return NIL;
    }
    let c = input(o).current.borrow();
    let f = if multiple {
        c.module.meanings.or(c.module.translation)
    } else {
        c.module.translation
    };
    let Some(f) = f else { return NIL };
    let p = unsafe { f(c.raw, slot as _) };
    if p.is_null() {
        return NIL;
    }
    let value = obj!(class!(NSString),stringWithUTF8String:p);
    if multiple {
        obj!(value,componentsSeparatedByString:ns("\n"))
    } else {
        value
    }
}
extern "C-unwind" fn translation(o: Id, _: Sel, i: usize) -> Id {
    translated(o, i, false)
}
extern "C-unwind" fn meanings(o: Id, _: Sel, i: usize) -> Id {
    translated(o, i, true)
}
pub fn register() {
    let mut b = build(c"RTInput", class!(NSObject));
    method!(b, dealloc, dealloc);
    method!(b,configure:Bool,completions:Bool,emoji:Bool,manual:Bool=>config);
    method!(b, translateWords, get_translate);
    method!(b,setTranslateWords:Bool=>set_translate);
    method!(b, beginEdit, begin);
    method!(b, endEdit, end);
    method!(b, reset, reset);
    method!(b,key:u32,text:*mut *const c_char,replace:*mut *const c_char=>key);
    method!(b,finish:Bool=>finish);
    method!(b,view:Ptr=>view);
    method!(b,translation:usize=>translation);
    method!(b,meanings:usize=>meanings);
    b.register();
}
