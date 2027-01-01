//! Exercise the installed input method on the AppKit main thread. This test
//! changes the disposable runner's keyboard list, never a developer's.
#[cfg(target_os = "macos")]
#[macro_use]
mod cocoa;
#[cfg(target_os = "macos")]
#[allow(dead_code)]
mod keyboards;
#[cfg(target_os = "macos")]
mod policy;

fn main() {
    #[cfg(target_os = "macos")]
    if std::env::args().nth(1).as_deref() == Some("--installed") {
        assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
        assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(), Ok("github-hosted"));
        cocoa::autoreleasepool(|_| verify());
    }
}

#[cfg(target_os = "macos")]
fn verify() {
    use cocoa::*;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(source: Id, key: u16, down: bool) -> Id;
        fn CFRelease(value: Id);
    }
    let app = application();
    let _ = yes!(app,setActivationPolicy:0isize);
    let window = new!(NSWindow,initWithContentRect:rect(0.,0.,480.,200.),styleMask:1usize,backing:2usize,defer:NO);
    let field = new!(NSTextView,initWithFrame:rect(0.,0.,480.,200.));
    set!(window,setContentView:field);
    let pump = |seconds| {
        let stop = until(seconds);
        while num!(stop, timeIntervalSinceNow) > 0. {
            let event = obj!(app,nextEventMatchingMask:usize::MAX,untilDate:stop,inMode:ns("kCFRunLoopDefaultMode"),dequeue:YES);
            if !event.is_null() {
                set!(app,sendEvent:event);
            }
            set!(app,updateWindows);
        }
    };
    set!(app, finishLaunching);
    set!(app,activateIgnoringOtherApps:YES);
    pump(0.8);
    set!(window,makeKeyAndOrderFront:NIL);
    assert!(yes!(window,makeFirstResponder:field));
    set!(app,activateIgnoringOtherApps:YES);
    pump(1.);
    let before = keyboards::ids();
    assert!(!keyboards::enabled());
    for cycle in 1..=2 {
        let original = keyboards::current();
        keyboards::enable();
        for _ in 0..25 {
            pump(0.2);
            if keyboards::enabled() { break }
        }
        assert!(keyboards::enabled(), "missing after registration {cycle}");
        assert!(keyboards::enable());
        assert_eq!(original, keyboards::current());
        let ids = keyboards::ids();
        assert!(before.iter().all(|id| ids.contains(id)));
        assert_eq!(ids.iter().filter(|id| *id == policy::INPUT).count(),1);
        assert!(keyboards::select());
        pump(3.);
        assert!(keyboards::selected());
        // Deliver hardware-key-backed events only to our own NSTextView.
        // NSEvent.keyEvent with synthetic characters skips input methods.
        set!(field,setString:ns(""));
        for key in [45,34,4,0,31,49] {
            let event = unsafe { CGEventCreateKeyboardEvent(NIL,key,true) };
            assert!(!event.is_null());
            set!(app,sendEvent:obj!(class!(NSEvent),eventWithCGEvent:event));
            unsafe { CFRelease(event) }
            pump(0.2);
        }
        pump(1.);
        assert_eq!(text(obj!(field,string)), "你好");
        assert!(!yes!(field,hasMarkedText));
        assert!(keyboards::switch_away());
        assert!(keyboards::disable());
        pump(0.5);
        assert!(!keyboards::enabled());
        println!("Input menu cycle {cycle} passed: enabled once, selected, nihao + Space → 你好, removed.");
    }
    let settings = obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns("com.apple.systempreferences"));
    assert!(items(settings).is_empty(), "System Settings opened unexpectedly");
}
