#![allow(non_snake_case)]
use crate::{abi::*, runtime::Runtime, server::Lifetime};
use std::{cell::RefCell, rc::Rc};
use windows::{
    Win32::{
        Foundation::{LPARAM, WPARAM},
        UI::TextServices::*,
    },
    core::*,
};
struct Sinks {
    tid: u32,
    keys: ITfKeystrokeMgr,
    source: ITfSource,
    focus: Option<u32>,
    documents: Option<u32>,
}

#[implement(
    ITfTextInputProcessorEx,
    ITfKeyEventSink,
    ITfThreadMgrEventSink,
    ITfThreadFocusSink
)]
pub struct Service {
    _live: Lifetime,
    runtime: RefCell<Option<Rc<Runtime>>>,
    sinks: RefCell<Option<Sinks>>,
}
impl Service {
    pub fn create() -> ITfTextInputProcessorEx {
        Service {
            _live: Lifetime::new(),
            runtime: RefCell::default(),
            sinks: RefCell::new(None),
        }
        .into()
    }
}
impl ITfTextInputProcessor_Impl for Service_Impl {
    fn Activate(&self, mgr: Ref<ITfThreadMgr>, tid: u32) -> Result<()> {
        unsafe {
            let flags = mgr
                .ok()?
                .cast::<ITfThreadMgrEx>()
                .and_then(|m| m.GetActiveFlags())
                .unwrap_or(0);
            self.ActivateEx(mgr, tid, flags)
        }
    }
    fn Deactivate(&self) -> Result<()> {
        let sinks = self.sinks.take();
        if let Some(s) = sinks {
            unsafe {
                let _ = s.keys.UnadviseKeyEventSink(s.tid);
                for cookie in [s.focus, s.documents].into_iter().flatten() {
                    let _ = s.source.UnadviseSink(cookie);
                }
            }
        }
        self.runtime.take();
        Ok(())
    }
}
impl ITfTextInputProcessorEx_Impl for Service_Impl {
    fn ActivateEx(&self, mgr: Ref<ITfThreadMgr>, tid: u32, flags: u32) -> Result<()> {
        if flags & (TF_TMF_SECUREMODE | TF_TMF_UIELEMENTENABLEDONLY) != 0 {
            return Ok(());
        }
        let mgr = mgr.ok()?;
        let keys = mgr.cast::<ITfKeystrokeMgr>()?;
        let source = mgr.cast::<ITfSource>()?;
        self.runtime.replace(Some(Runtime::start(tid, mgr)?));
        unsafe {
            keys.AdviseKeyEventSink(tid, &self.to_interface::<ITfKeyEventSink>(), true)?;
            let sink = self.to_interface::<ITfKeyEventSink>().cast::<IUnknown>()?;
            let focus = source.AdviseSink(&ITfThreadFocusSink::IID, &sink).ok();
            let documents = source.AdviseSink(&ITfThreadMgrEventSink::IID, &sink).ok();
            self.sinks.replace(Some(Sinks {
                tid,
                keys,
                source,
                focus,
                documents,
            }));
        }
        Ok(())
    }
}
impl ITfThreadMgrEventSink_Impl for Service_Impl {
    fn OnInitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnUninitDocumentMgr(&self, _: Ref<ITfDocumentMgr>) -> Result<()> {
        Ok(())
    }
    fn OnSetFocus(&self, _: Ref<ITfDocumentMgr>, _: Ref<ITfDocumentMgr>) -> Result<()> {
        let _ = self.forward(RESET, None, 0);
        Ok(())
    }
    fn OnPushContext(&self, _: Ref<ITfContext>) -> Result<()> {
        let _ = self.forward(RESET, None, 0);
        Ok(())
    }
    fn OnPopContext(&self, _: Ref<ITfContext>) -> Result<()> {
        let _ = self.forward(RESET, None, 0);
        Ok(())
    }
}
impl ITfThreadFocusSink_Impl for Service_Impl {
    fn OnSetThreadFocus(&self) -> Result<()> {
        Ok(())
    }
    fn OnKillThreadFocus(&self) -> Result<()> {
        let _ = self.forward(RESET, None, 0);
        Ok(())
    }
}
impl ITfKeyEventSink_Impl for Service_Impl {
    fn OnSetFocus(&self, foreground: BOOL) -> Result<()> {
        if !foreground.as_bool() {
            let _ = self.forward(RESET, None, 0);
        }
        Ok(())
    }
    fn OnTestKeyDown(&self, c: Ref<ITfContext>, k: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(self.forward(TEST_DOWN, c.as_ref(), k.0))
    }
    fn OnKeyDown(&self, c: Ref<ITfContext>, k: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(self.forward(DOWN, c.as_ref(), k.0))
    }
    fn OnTestKeyUp(&self, c: Ref<ITfContext>, k: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(self.forward(TEST_UP, c.as_ref(), k.0))
    }
    fn OnKeyUp(&self, c: Ref<ITfContext>, k: WPARAM, _: LPARAM) -> Result<BOOL> {
        Ok(self.forward(UP, c.as_ref(), k.0))
    }
    fn OnPreservedKey(&self, _: Ref<ITfContext>, _: *const GUID) -> Result<BOOL> {
        Ok(false.into())
    }
}
impl Service_Impl {
    fn forward(&self, event: u32, context: Option<&ITfContext>, key: usize) -> BOOL {
        // Never hold a RefCell borrow while calling into an editor. Some
        // text stores re-enter the service on selection or focus changes.
        let runtime = self.runtime.borrow().clone();
        let ctx = context.map_or(std::ptr::null_mut(), Interface::as_raw);
        BOOL(runtime.map_or(0, |r| r.forward(event, ctx, key)))
    }
}
