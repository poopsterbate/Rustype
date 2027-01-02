use crate::{
    cocoa::*,
    fields::FIELDS,
    keyboards,
    maintenance::{self, Launch, Removal},
    pages::languages,
    policy::{self, Release},
    prefs::*,
    queue, release, style,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
    sync::atomic::Ordering,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Page(i32),
    Set(String, isize),
    Color(i32),
    CustomColor,
    Reset,
    Pick,
    CancelPick,
    DefaultKey,
    RemovePack(String),
    AddPack,
    Keyboard(String),
    Previous,
    Next,
    Quick,
    AddInput,
    CheckInput,
    Uninstall,
    Done,
    KeyboardSettings,
    Project,
    Licenses,
    Backup(u32),
    Automatic,
    Reload,
    Update,
}
#[derive(Default)]
pub struct Settings {
    pub owner: Id,
    pub window: Id,
    pub body: Cell<Id>,
    pub root: Cell<Id>,
    pub scroll: Cell<Id>,
    pub tab: Cell<i32>,
    pub page: Cell<i32>,
    pub step: Cell<i32>,
    pub quick: Cell<bool>,
    pub selected: Cell<bool>,
    pub awaiting_approval: Cell<bool>,
    adding: Cell<bool>,
    repair: Cell<bool>,
    checks: Cell<u32>,
    pub missing_input: Cell<bool>,
    pub keyboards: RefCell<BTreeMap<String, String>>,
    pub removed: RefCell<BTreeSet<String>>,
    pub practice: Hold,
    pub picking: Cell<bool>,
    pub fetching: Cell<bool>,
    pub busy: Cell<bool>,
    pub failure: Cell<bool>,
    pub success: Cell<bool>,
    pub status: RefCell<String>,
    pub expected: RefCell<Option<Release>>,
    pub progress: Cell<Id>,
    watch: Hold,
    sheet: Hold,
    bytes: release::Progress,
    registration: Hold,
}
thread_local! {static APP:std::cell::OnceCell<Settings>=const{std::cell::OnceCell::new()};}
pub fn with(f: impl FnOnce(&Settings)) {
    APP.with(|a| {
        if let Some(app) = a.get() {
            f(app)
        }
    })
}
fn alert(title: &str, message: &str) -> Id {
    let a = new!(NSAlert);
    set!(a,setMessageText:label(title));
    set!(a,setInformativeText:label(message));
    a
}
fn say(title: &str, message: &str) {
    let _ = int!(alert(title, message), runModal);
}
fn confirm(title: &str, message: &str, button: &str) -> bool {
    let a = alert(title, message);
    let _ = obj!(a,addButtonWithTitle:label("Cancel"));
    let _ = obj!(a,addButtonWithTitle:label(button));
    int!(a, runModal) == 1001
}
pub fn uninstall_dialog(offer_pinyin: bool) -> Id {
    let a = alert(
        "Uninstall Rustype",
        "Remove Rustype and its updater for everyone on this Mac? Finish typing first. Rustype will switch keyboards if needed. Preferences and learned words will be kept.",
    );
    let _ = obj!(a,addButtonWithTitle:label("Cancel"));
    let _ = obj!(a,addButtonWithTitle:label("Uninstall"));
    if offer_pinyin {
        let check = obj!(class!(NSButton),checkboxWithTitle:label("Restore Apple Pinyin for this account"),target:NIL,action:None::<Sel>);
        set!(check,setState:0isize);
        set!(check, sizeToFit);
        set!(a,setAccessoryView:check);
    }
    a
}
fn uninstall_script() -> Id {
    let command = maintenance::CLEANUP
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\" & linefeed & \"");
    let code = format!(
        r#"try
do shell script ("{command}") with administrator privileges
return "removed"
on error number -128
return "cancelled"
end try"#
    );
    new!(NSAppleScript,initWithSource:ns(&code))
}
fn remove_files() -> Removal {
    let script = uninstall_script();
    if script.is_null() {
        return Removal::Failed;
    }
    let reply = obj!(script,executeAndReturnError:null_mut::<Id>());
    if reply.is_null() {
        return Removal::Failed;
    }
    match text(obj!(reply, stringValue)).as_str() {
        "removed" => Removal::Removed,
        "cancelled" => Removal::Cancelled,
        _ => Removal::Failed,
    }
}
pub fn processes() -> Vec<Id> {
    let all = obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns(policy::INPUT));
    items(all)
        .into_iter()
        .filter(|&p| {
            let url = obj!(p, executableURL);
            !yes!(p, isTerminated)
                && !url.is_null()
                && std::fs::canonicalize(text(obj!(url, path)))
                    .is_ok_and(|p| p == Path::new(policy::APP).join("Contents/MacOS/Rustype"))
        })
        .collect()
}
const SETTINGS_ID: &str = "io.github.poopsterbate.Rustype.Settings";
const SETTINGS_PATH: &str = "/Applications/Rustype Settings.app";

// A running menu agent can keep drawing the old monochrome template even
// after TIS returns RustypeColor.tiff. Only during interactive setup or
// when Settings is opened, ask this session's menu helper to quit normally
// once. macOS relaunches it. Never force a quit or restart the input server.
fn refresh_color_icon_once() {
    const KEY: &str = "ColorMenuRefreshed";
    if on(KEY)
        || text(obj!(bundle(), bundlePath)) != SETTINGS_PATH
        || !keyboards::fresh_input_check("--input-enabled")
    {
        return;
    }
    let agents = obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns("com.apple.TextInputMenuAgent"));
    for agent in items(agents) {
        let url = obj!(agent, bundleURL);
        if !url.is_null()
            && text(obj!(url, path)) == "/System/Library/CoreServices/TextInputMenuAgent.app"
            && yes!(agent, terminate)
        {
            put(KEY, 1);
            sync();
            break;
        }
    }
}

// NSBundle caches Info.plist for the life of the process. Installer can
// replace both bundles while an update check or a Settings window is open.
pub fn installed_version() -> String {
    let built = env!("RT_VERSION");
    if text(obj!(bundle(), bundlePath)) != SETTINGS_PATH {
        return built.into();
    }
    let file = format!("{SETTINGS_PATH}/Contents/Info.plist");
    plist(&file, "CFBundleShortVersionString")
        .filter(|v| policy::version(v).is_some())
        .filter(|v| {
            plist(
                &format!("{}/Contents/Info.plist", policy::APP),
                "CFBundleShortVersionString",
            )
            .as_ref()
                == Some(v)
        })
        .unwrap_or_else(|| built.into())
}
fn retire_previous_settings() {
    if text(obj!(bundle(), bundlePath)) != SETTINGS_PATH {
        return;
    }
    let current = obj!(class!(NSRunningApplication), currentApplication);
    let started = obj!(current, launchDate);
    if started.is_null() {
        return;
    }
    let all =
        obj!(class!(NSRunningApplication),runningApplicationsWithBundleIdentifier:ns(SETTINGS_ID));
    for app in items(all) {
        let date = obj!(app, launchDate);
        let url = obj!(app, bundleURL);
        if !date.is_null()
            && int!(date,compare:started) < 0
            && !url.is_null()
            && text(obj!(url, path)) == SETTINGS_PATH
        {
            // A normal quit request only. Never stop the typing process.
            let _ = yes!(app, terminate);
        }
    }
}
impl Settings {
    fn changed(&self) {
        notify();
        self.draw()
    }
    fn prepare(&self) {
        self.awaiting_approval.set(false);
        self.keyboards.replace(keyboards::others());
        self.removed.borrow_mut().clear();
        self.selected.set(keyboards::selected());
        self.step.set(0);
        self.quick.set(true);
    }
    fn show(&self) {
        self.draw();
        set!(self.window, center);
        set!(self.window,makeKeyAndOrderFront:NIL);
        set!(application(),activateIgnoringOtherApps:YES);
    }
    fn start_setup(&self) {
        self.registration.cancel();
        self.repair.set(false);
        if keyboards::enabled() {
            return self.check_input(false, 0, false);
        }
        // Publish the disabled source before Settings snapshots the list.
        // Only the user's Add action requests permission.
        self.adding.set(true);
        keyboards::register();
        self.keyboard_settings();
        self.registration
            .set(timer(0.8, false, |_| with(|s| s.register(false))));
    }
    fn after_update(&self) {
        let key = ns("LastKeyboardPrompt");
        let previous = text(obj!(prefs(),stringForKey:key));
        let version = env!("RT_VERSION");
        let enabled = keyboards::enabled();
        if !maintenance::prompt_after_update(enabled, &previous, version) {
            set!(application(),terminate:NIL);
            return;
        }
        set!(prefs(),setObject:ns(version),forKey:key);
        sync();
        self.register(true);
    }
    fn keyboard_settings(&self) {
        // Opening ?InputSources immediately puts up an editing sheet on
        // some Macs, preventing the native Allow sheet from being shown.
        if !open(
            obj!(class!(NSURL),URLWithString:ns("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")),
        ) {
            self.input_list();
        }
    }
    fn input_list(&self) {
        open(
            obj!(class!(NSURL),URLWithString:ns("x-apple.systempreferences:com.apple.Keyboard-Settings.extension?InputSources")),
        );
    }
    fn start_host(&self) {
        if processes().is_empty() {
            let _ = std::process::Command::new("/usr/bin/open")
                .args(["-g", policy::APP])
                .status();
        }
    }
    // Some TIS clients retain the old list. Reopen only Rustype Settings
    // once per request. A check never silently requests new access.
    fn reopen_for_check(&self, repair: bool) -> bool {
        self.reopen(match (repair, self.adding.get()) {
            (true, true) => "--check-added-repair",
            (false, true) => "--check-added-setup",
            (true, false) => "--check-repair",
            (false, false) => "--check-setup",
        })
    }
    fn reopen(&self, mode: &str) -> bool {
        sync();
        let path = text(obj!(bundle(), bundlePath));
        if !std::process::Command::new("/usr/bin/open")
            .args(["-n", &path, "--args", mode])
            .status()
            .is_ok_and(|s| s.success())
        {
            return false;
        }
        queue::main_thread(|| set!(application(),terminate:NIL));
        true
    }
    fn register(&self, repair: bool) {
        self.registration.cancel();
        self.repair.set(repair);
        if keyboards::enabled() {
            return self.check_input(repair, 0, false);
        }
        set!(application(),activateIgnoringOtherApps:YES);
        let prompt = alert(
            "Add Rustype to the input menu?",
            "Click Add Rustype, then Allow in Keyboard Settings. If no prompt appears, click Edit next to Input Sources, click +, search for Rustype and add Rustype 全拼.",
        );
        let _ = obj!(prompt,addButtonWithTitle:label("Cancel"));
        let _ = obj!(prompt,addButtonWithTitle:label("Add Rustype"));
        // The system pane may finish opening after the alert appears.
        set!(obj!(prompt,window),setLevel:3isize);
        if int!(prompt, runModal) != 1001 {
            self.adding.set(false);
            if repair {
                set!(application(),terminate:NIL);
            } else {
                // Keep About, Uninstall and the manual retry available.
                self.quick.set(false);
                self.missing_input.set(true);
                self.show();
            }
            return;
        }
        // A client that registered an upgraded bundle may still hold its old URL.
        self.adding.set(true);
        keyboards::register();
        self.start_host();
        let mode = if repair {
            "--approve-repair"
        } else {
            "--approve-input"
        };
        if keyboards::fresh_input_check("--input-discovered") && self.reopen(mode) {
            return;
        }
        self.request_input();
    }
    fn request_input(&self) {
        if keyboards::enabled() {
            return self.check_input(self.repair.get(), 0, false);
        }
        self.start_host();
        self.await_approval(true);
    }
    fn await_approval(&self, request: bool) {
        self.registration.cancel();
        self.quick.set(false);
        self.awaiting_approval.set(true);
        self.checks.set(0);
        self.selected.set(false);
        self.missing_input
            .set(!keyboards::fresh_input_check("--input-discovered"));
        self.draw();
        // Leave the middle of the screen free for the native Allow sheet.
        let screen = send!(Rect, obj!(class!(NSScreen), mainScreen), visibleFrame);
        set!(self.window,setFrameTopLeftPoint:Point::new(screen.origin.x+6.,screen.origin.y+screen.size.height-14.));
        set!(self.window,orderFront:NIL);
        if self.missing_input.get() {
            set!(application(),activateIgnoringOtherApps:YES);
            set!(self.window,makeKeyAndOrderFront:NIL);
            return;
        }
        if request {
            // A successful TIS call does not guarantee that the pane opened.
            // Open first so a later URL cannot dismiss the permission sheet.
            self.keyboard_settings();
            self.registration.set(timer(0.7, false, |_| {
                with(|s| {
                    if s.awaiting_approval.get() {
                        if !keyboards::enabled() {
                            keyboards::request_approval();
                        }
                        s.watch_approval();
                    }
                })
            }));
        } else {
            self.watch_approval();
        }
    }
    fn watch_approval(&self) {
        self.registration.cancel();
        self.registration.set(timer(0.8, true, |_| {
            with(|s| {
                // Float next to Keyboard Settings, never over other apps.
                let front = obj!(workspace(), frontmostApplication);
                let active = !front.is_null()
                    && matches!(
                        text(obj!(front, bundleIdentifier)).as_str(),
                        "com.apple.systempreferences" | "io.github.poopsterbate.Rustype.Settings"
                    );
                let level = if active { 3isize } else { 0isize };
                if int!(s.window, level) != level {
                    set!(s.window,setLevel:level);
                }
                s.checks.set(s.checks.get().saturating_add(1));
                s.check_approval(false);
            })
        }));
    }
    fn check_approval(&self, explicit: bool) {
        if !self.awaiting_approval.get() {
            return;
        }
        // Some TIS clients retain the previous list. Bound automatic helper
        // launches, but always recheck on a user request or return to the app.
        let n = self.checks.get();
        let local = keyboards::enabled();
        if (explicit || (local && n <= 3) || (n <= 100 && n.is_multiple_of(5)))
            && keyboards::fresh_input_check("--input-enabled")
        {
            if local || self.reopen_for_check(self.repair.get()) {
                self.registration.cancel();
                self.awaiting_approval.set(false);
                if local {
                    self.check_input(self.repair.get(), 0, false);
                }
                return;
            }
        }
        if explicit {
            keyboards::register();
            self.await_approval(false);
            if !self.missing_input.get() {
                self.keyboard_settings();
            }
        }
    }
    // Wait for the enabled list, never repeat a permission prompt or write.
    fn check_input(&self, repair: bool, attempt: usize, launched: bool) {
        let enabled = keyboards::enabled();
        // TIS can accept selection without starting the input server. Launch
        // the installed background app without taking focus or switching keys.
        let running = enabled && !processes().is_empty();
        if enabled && !running && !launched {
            self.start_host();
            return self.check_input(repair, 0, true);
        }
        if !running && let Some(&delay) = [0.25, 0.75, 1.5].get(attempt) {
            self.registration.set(timer(delay, false, move |_| {
                with(|s| s.check_input(repair, attempt + 1, launched))
            }));
            return;
        }
        self.registration.cancel();
        if !running {
            if enabled {
                set!(application(),activateIgnoringOtherApps:YES);
                say(
                    "Rustype could not start",
                    "Choose Add Rustype to retry. If the problem continues, reinstall Rustype.pkg.",
                );
                if !yes!(self.window, isVisible) {
                    set!(application(),terminate:NIL);
                }
            } else {
                self.repair.set(repair);
                self.await_approval(false);
            }
        } else {
            if self.adding.replace(false) {
                if keyboards::apple_pinyin_present() {
                    self.offer_pinyin_removal();
                }
                refresh_color_icon_once();
            }
            if repair {
                set!(application(),terminate:NIL);
                return;
            }
            self.prepare();
            self.missing_input.set(false);
            self.show();
            self.selected.set(keyboards::select());
            self.draw();
            let _ = yes!(self.window,makeFirstResponder:self.practice.get());
        }
    }
    fn offer_pinyin_removal(&self) {
        set!(self.window,orderOut:NIL);
        set!(application(),activateIgnoringOtherApps:YES);
        let dialog = alert(
            "Remove Apple Pinyin from the input menu?",
            "Rustype is enabled. You can keep both keyboards or remove Pinyin – Simplified for this account. You can add it back in Keyboard Settings.",
        );
        let _ = obj!(dialog,addButtonWithTitle:label("Keep both"));
        let _ = obj!(dialog,addButtonWithTitle:label("Remove Apple Pinyin"));
        // System Settings can reclaim focus while its Allow sheet dismisses.
        // Keep this choice visible just like the initial Add prompt.
        set!(obj!(dialog,window),setLevel:3isize);
        if int!(dialog, runModal) == 1001
            && !(keyboards::fresh_input_check("--input-enabled")
                && keyboards::select()
                && keyboards::change(keyboards::PINYIN, false))
        {
            say(
                "Couldn’t verify Apple Pinyin removal",
                "Check the input menu in Keyboard Settings. You can continue using Rustype.",
            );
        }
    }
    fn pack_changed(&self, id: &str, added: bool) {
        put(&format!("Pack.{id}"), added as isize);
        let code = id.as_bytes();
        if !added
            && get("Language") == 4 + (code[0] - b'a') as isize * 26 + (code[1] - b'a') as isize
        {
            remove("Language")
        }
        put("PackGeneration", get("PackGeneration").wrapping_add(1));
        self.changed()
    }
    fn add_pack(&self) {
        if self.fetching.get() {
            return;
        }
        let ask = alert(
            "Add from GitHub",
            "Paste a public GitHub repository link. Only install packs from authors you trust.",
        );
        let field = new!(NSTextField,initWithFrame:rect(0.,0.,336.,26.));
        set!(field,setPlaceholderString:ns("https://github.com/owner/repository"));
        set!(ask,setAccessoryView:field);
        set!(obj!(ask,window),setInitialFirstResponder:field);
        let _ = obj!(ask,addButtonWithTitle:label("Next"));
        let _ = obj!(ask,addButtonWithTitle:label("Cancel"));
        if int!(ask, runModal) != 1000 {
            return;
        }
        let repo = text(obj!(field, stringValue));
        self.fetching.set(true);
        self.draw();
        queue::background(0, move || {
            let data = languages::download(&repo);
            queue::main_thread(move || {
                with(|s| {
                    s.fetching.set(false);
                    s.draw();
                    if let Ok(data) = data
                        && let Some((code, name)) = languages::header(&data)
                    {
                        if !confirm(name, &format!("{code}\nGitHub · {repo}"), "Install") {
                            return;
                        }
                        if languages::install(&data).is_ok() {
                            s.pack_changed(code, true);
                            return;
                        }
                    }
                    say(
                        "Could not add this pack. Check the link and the latest release.",
                        "",
                    )
                })
            })
        })
    }
    fn keyboard(&self, id: &str) {
        let Some(name) = self.keyboards.borrow().get(id).cloned() else {
            return;
        };
        let restore = self.removed.borrow().contains(id);
        if !restore
            && !confirm(
                &format!("{} · {name}", tr("Remove keyboard")),
                "Remove this input source? Its app stays installed. You can add it back in Keyboard Settings.",
                "Remove",
            )
        {
            return;
        }
        if !keyboards::change(id, restore) {
            say(
                "Keyboard unchanged",
                "Select Rustype first, then try again or open Keyboard Settings.",
            );
            return;
        }
        if restore {
            self.removed.borrow_mut().remove(id);
        } else {
            self.removed.borrow_mut().insert(id.into());
        }
        self.draw()
    }
    fn reload(&self) {
        let msg = if !keyboards::can_reload() {
            "Switch to a different keyboard first, then click Reload input method."
        } else if processes().into_iter().all(|p| yes!(p, terminate)) {
            "Select Rustype again in the input menu to use the installed version."
        } else {
            "Quit Rustype in Activity Monitor, then select it in the input menu."
        };
        self.status.replace(msg.into());
        self.draw()
    }
    fn uninstall(&self) {
        if self.busy.get() || self.fetching.get() {
            return;
        }
        let dialog = uninstall_dialog(keyboards::apple_pinyin_missing());
        if int!(dialog, runModal) != 1001 {
            return;
        }
        let check = obj!(dialog, accessoryView);
        let restore_pinyin = !check.is_null() && int!(check, state) == 1;
        self.registration.cancel();
        let selected = keyboards::selected();
        let enabled = selected || keyboards::enabled();
        // Resolve the executable while its bundle and user link still exist.
        let hosts = processes();
        let result = maintenance::uninstall(
            keyboards::switch_away,
            keyboards::disable,
            remove_files,
            || {
                !enabled
                    || (Path::new(policy::APP).exists()
                        && keyboards::request_approval()
                        && if keyboards::enabled() {
                            !selected || keyboards::select()
                        } else {
                            self.reopen_for_check(!selected)
                        })
            },
        );
        match result {
            Removal::SwitchFailed => say(
                "Uninstall Rustype",
                "Switch to ABC or another keyboard, then try again. No files were removed.",
            ),
            Removal::Cancelled => {}
            Removal::Failed => say(
                "Couldn’t finish uninstalling Rustype",
                "Try again with administrator access. If Rustype is missing, reinstall the package and try again.",
            ),
            Removal::Removed => {
                keyboards::remove_user_entry();
                for process in hosts {
                    let _ = yes!(process, terminate);
                }
                remove("Started");
                sync();
                let message = if !restore_pinyin {
                    "Your preferences and learned words are still on this Mac."
                } else if keyboards::restore_after_uninstall() {
                    "Apple Pinyin is available again. Your preferences and learned words were kept."
                } else {
                    "Couldn’t confirm Apple Pinyin. Add Pinyin – Simplified in Keyboard → Text Input → Edit → +."
                };
                say("Rustype has been removed", message);
                set!(application(),terminate:NIL);
            }
        }
    }
    pub fn click(&self, action: Action) {
        use Action::*;
        self.picking.set(false);
        match action {
            Page(n) => self.tab.set(n),
            Set(k, v) => {
                if k == "Translations" {
                    if v == 0 {
                        put("HoverMs", 0)
                    } else {
                        if hover() == 0 {
                            put("HoverMs", 700)
                        }
                        put("TranslateOnPause", (v == 2) as isize)
                    }
                } else {
                    put(&k, v)
                }
                notify()
            }
            Color(v) => {
                save_accent(if v < 0 { NIL } else { rgb(v as u32) });
                notify()
            }
            CustomColor => {
                let p = obj!(class!(NSColorPanel), sharedColorPanel);
                set!(p,setTarget:NIL);
                set!(p,setColor:accent());
                set!(p,setShowsAlpha:NO);
                set!(p,setTarget:self.owner);
                set!(p,setAction:sel!(applyColor:));
                set!(p,makeKeyAndOrderFront:NIL);
                return;
            }
            Reset => {
                if !confirm(
                    "Restore defaults",
                    "Reset appearance and typing preferences? Your learned words and update settings will stay in place.",
                    "Reset",
                ) {
                    return;
                }
                for p in languages::installed() {
                    remove(&p.key())
                }
                for (k, _, _) in FIELDS {
                    if k != "Language" {
                        remove(k)
                    }
                }
                remove("SwitchKey");
                remove("SwitchLabel");
                notify()
            }
            Pick => self.picking.set(true),
            CancelPick => {}
            DefaultKey => {
                remove("SwitchKey");
                remove("SwitchLabel");
                notify()
            }
            RemovePack(id) => {
                if let Some(p) = languages::installed().iter().find(|p| p.id == id)
                    && confirm("Remove language pack?", p.name, "Remove")
                    && languages::remove(&id).is_ok()
                {
                    self.pack_changed(&id, false)
                }
                return;
            }
            AddPack => return self.add_pack(),
            Keyboard(id) => return self.keyboard(&id),
            Previous => self.step.set((self.step.get() - 1).max(0)),
            Next => {
                self.registration.cancel();
                self.step.set((self.step.get() + 1).min(3));
            }
            Quick => return self.start_setup(),
            AddInput => return self.register(false),
            CheckInput => return self.check_approval(true),
            Uninstall => return self.uninstall(),
            Done => {
                self.registration.cancel();
                self.awaiting_approval.set(false);
                self.missing_input.set(!keyboards::enabled());
                self.practice.set(NIL);
                self.keyboards.borrow_mut().clear();
                self.removed.borrow_mut().clear();
                put("Started", 1);
                self.quick.set(false);
                notify()
            }
            KeyboardSettings => {
                self.input_list();
                return;
            }
            Project | Licenses => {
                let suffix = if action == Licenses {
                    "/blob/main/README.md#data-and-licenses--%E6%95%B0%E6%8D%AE%E4%B8%8E%E8%AE%B8%E5%8F%AF"
                } else {
                    ""
                };
                let url = format!("https://github.com/poopsterbate/Rustype{suffix}");
                if !open(obj!(class!(NSURL),URLWithString:ns(&url))) {
                    say("Couldn’t open the link", &url)
                }
                return;
            }
            Backup(op) => return self.backup(op),
            Automatic => {
                let op = if Path::new(release::PAUSE).exists() {
                    "/bin/rm -f"
                } else {
                    "/usr/bin/touch"
                };
                let code = format!(
                    "do shell script \"{op} '{}'\" with administrator privileges",
                    release::PAUSE
                );
                let script = new!(NSAppleScript,initWithSource:ns(&code));
                let _ = obj!(script,executeAndReturnError:null_mut::<Id>());
            }
            Reload => return self.reload(),
            Update => return self.update(),
        }
        self.draw();
    }
    fn backup(&self, op: u32) {
        let words = op < 2;
        let read = op % 2 == 1;
        let ext = if words { "rtwords" } else { "rtprefs" };
        let panel = if read {
            obj!(class!(NSOpenPanel), openPanel)
        } else {
            obj!(class!(NSSavePanel), savePanel)
        };
        let ty = obj!(class!(UTType),typeWithFilenameExtension:ns(ext));
        if !ty.is_null() {
            set!(panel,setAllowedContentTypes:array(&[ty]))
        }
        if !read {
            set!(panel,setNameFieldStringValue:ns(if words{"Rustype-words.rtwords"}else{"Rustype-settings.rtprefs"}))
        }
        if int!(panel, runModal) != 1 {
            return;
        }
        let url = obj!(panel, URL);
        if url.is_null() || !yes!(url, isFileURL) {
            return;
        }
        if read
            && !confirm(
                "Import",
                if words {
                    "Merge this dictionary? Existing words are kept."
                } else {
                    "Replace appearance and typing preferences with this backup?"
                },
                "Import",
            )
        {
            return;
        }
        let path = text(obj!(url, path));
        let lib = format!(
            "{}/Contents/Frameworks/RustypeEngine-{}.dylib",
            policy::APP,
            version()
        );
        let mut keys: Vec<_> = FIELDS.iter().map(|(k, _, _)| k.to_string()).collect();
        keys.extend(languages::installed().iter().map(|p| p.key()));
        let mut values: Vec<_> = keys
            .iter()
            .map(|k| {
                if k == "Accent" {
                    accent_code()
                } else {
                    get(k) as i32
                }
            })
            .collect();
        let progress = alert("Backup", "");
        set!(obj!(progress,addButtonWithTitle:label(if read{"Import"}else{"Export"})),setEnabled:NO);
        let sheet = obj!(progress, window);
        set!(progress,beginSheetModalForWindow:self.window,completionHandler:NIL);
        self.sheet.set(sheet);
        queue::background(0, move || {
            let ok = transfer(&lib, &path, op, &mut values);
            queue::main_thread(move || {
                with(|s| {
                    set!(s.window,endSheet:s.sheet.get());
                    s.sheet.set(NIL);
                    if ok && op == 3 {
                        for (k, v) in keys.iter().zip(values) {
                            if k == "Accent" {
                                save_accent(if v < 0 { NIL } else { rgb(v as u32) })
                            } else {
                                put(k, v as isize)
                            }
                        }
                        s.changed()
                    }
                    say(
                        "Backup",
                        if !ok {
                            "Transfer failed. Check the file, folder and installed version, then try again."
                        } else if read {
                            "Import complete."
                        } else {
                            "Export complete."
                        },
                    )
                })
            })
        })
    }
    pub fn received(&self) -> f64 {
        self.bytes.load(Ordering::Relaxed) as f64
    }
    fn update(&self) {
        if self.busy.replace(true) {
            return;
        }
        let current = installed_version();
        let next = self.expected.borrow().clone();
        if next
            .as_ref()
            .is_some_and(|item| !policy::newer(&item.version, &current))
        {
            self.busy.set(false);
            self.up_to_date();
            return;
        }
        self.failure.set(false);
        self.success.set(false);
        self.status.replace(
            if next.is_some() {
                "Downloading…"
            } else {
                "Checking for updates…"
            }
            .into(),
        );
        self.bytes.store(0, Ordering::Relaxed);
        let progress = self.bytes.clone();
        if next.is_some() {
            self.watch.set(timer(0.2, true, |_| {
                with(|s| {
                    if !s.progress.get().is_null() {
                        set!(s.progress.get(),setDoubleValue:s.received())
                    }
                })
            }))
        }
        self.draw();
        let pin = resource("publisher", "der");
        queue::background(0, move || {
            let result = if let Some(item) = next {
                release::download(&item, &progress, false).map(|p| (None, Some(p)))
            } else {
                release::check(&pin, &current).map(|n| (n, None))
            };
            queue::main_thread(move || {
                with(|s| {
                    s.watch.cancel();
                    s.busy.set(false);
                    s.expected.take();
                    if installed_version() != current {
                        // Discard downloads and check results for a replaced install.
                        s.update();
                        return;
                    }
                    let message = match result {
                        Err(e) => {
                            s.failure.set(true);
                            e.into()
                        }
                        Ok((Some(next), _)) => {
                            let message =
                                tr("Version {0} is available.").replace("{0}", &next.version);
                            s.expected.replace(Some(next));
                            message
                        }
                        Ok((_, Some(package))) => {
                            if open(file_url(&package.0.to_string_lossy())) {
                                // Installer opens asynchronously and owns the file from here.
                                std::mem::forget(package);
                                s.success.set(true);
                                "Download verified. Follow the installer. Finish your word to switch engines.".into()
                            } else {
                                s.failure.set(true);
                                "Update failed".into()
                            }
                        }
                        Ok((None, None)) => {
                            s.success.set(true);
                            "You're up to date.".into()
                        }
                    };
                    s.status.replace(message);
                    s.draw()
                })
            })
        })
    }
    fn up_to_date(&self) {
        self.expected.take();
        self.failure.set(false);
        self.success.set(true);
        self.status.replace("You're up to date.".into());
        self.draw()
    }
}
fn transfer(lib: &str, path: &str, op: u32, values: &mut [i32]) -> bool {
    let (Ok(lib), Ok(path)) = (CString::new(lib), CString::new(path)) else {
        return false;
    };
    unsafe {
        let handle = libc::dlopen(lib.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL | 0x100);
        if handle.is_null() {
            return false;
        }
        let address = libc::dlsym(handle, c"rt_transfer".as_ptr());
        let result = if address.is_null() {
            false
        } else {
            let run: unsafe extern "C" fn(*const c_char, u32, *mut i32, usize) -> i32 =
                std::mem::transmute(address);
            run(path.as_ptr(), op, values.as_mut_ptr(), values.len()) == 1
        };
        libc::dlclose(handle);
        result
    }
}
#[link(name = "UniformTypeIdentifiers", kind = "framework")]
unsafe extern "C" {}
extern "C-unwind" fn launched(_: Id, _: Sel, _: Id) {
    with(|s| {
        let arg = std::env::args().nth(1).unwrap_or_default();
        // Refresh the menu resource URL even if the keyboard was already
        // enabled before an upgrade. Registration does not change selection.
        if matches!(arg.as_str(), "--post-install" | "--post-update") {
            retire_previous_settings();
            if keyboards::enabled() {
                keyboards::register();
            }
        }
        if arg == "--post-update" {
            queue::main_thread(|| with(Settings::after_update));
            return;
        }
        if matches!(arg.as_str(), "--approve-input" | "--approve-repair") {
            s.adding.set(true);
            s.repair.set(arg == "--approve-repair");
            queue::main_thread(|| with(Settings::request_input));
            return;
        }
        if matches!(
            arg.as_str(),
            "--check-repair" | "--check-setup" | "--check-added-repair" | "--check-added-setup"
        ) {
            s.adding.set(arg.starts_with("--check-added-"));
            let repair = arg.ends_with("-repair");
            queue::main_thread(move || with(|s| s.check_input(repair, 0, false)));
            return;
        }
        let post_install = arg == "--post-install";
        if (post_install || arg.is_empty()) && keyboards::enabled() {
            refresh_color_icon_once();
        }
        match maintenance::launch(on("Started"), post_install) {
            Launch::Setup => s.start_setup(),
            Launch::Repair if !keyboards::enabled() => s.start_setup(),
            Launch::Repair => queue::main_thread(|| with(|s| s.register(true))),
            Launch::Settings => {
                s.missing_input.set(!keyboards::enabled());
                s.show();
            }
        }
    })
}
extern "C-unwind" fn became_active(_: Id, _: Sel, _: Id) {
    with(|s| {
        if s.awaiting_approval.get() {
            s.checks.set(0);
            queue::main_thread(|| with(|s| s.check_approval(false)));
        } else if !s.busy.get()
            && s.expected
                .borrow()
                .as_ref()
                .is_some_and(|item| !policy::newer(&item.version, &installed_version()))
        {
            s.up_to_date();
        }
    })
}
extern "C-unwind" fn terminate(_: Id, _: Sel, _: Id) -> Bool {
    YES
}
extern "C-unwind" fn uninstall(_: Id, _: Sel, _: Id) {
    with(|s| {
        if yes!(s.window, isVisible) && obj!(s.window, attachedSheet).is_null() {
            s.uninstall()
        }
    })
}
extern "C-unwind" fn choose(_: Id, _: Sel, sender: Id) {
    let Some(b) = (unsafe { state::<style::Button>(sender) }) else {
        return;
    };
    let action = b.action.clone();
    with(|s| s.click(action))
}
extern "C-unwind" fn apply(_: Id, _: Sel, sender: Id) {
    save_accent(obj!(sender, color));
    with(Settings::changed)
}
extern "C-unwind" fn locale(_: Id, _: Sel, sender: Id) {
    put("Language", int!(obj!(sender, selectedItem), tag));
    with(Settings::changed)
}
extern "C-unwind" fn event(o: Id, cmd: Sel, e: Id) {
    let mut handled = false;
    with(|s| {
        if !s.picking.get() {
            return;
        }
        let kind = send!(usize, e, type);
        if !matches!(kind, 10 | 12) {
            return;
        }
        handled = true;
        let code = send!(u16, e, keyCode);
        if (kind == 10 && yes!(e, isARepeat))
            || (kind == 12
                && code != 57
                && send!(usize, e, modifierFlags) & policy::modifier(code) == 0)
        {
            return;
        }
        let chars = if kind == 10 {
            text(obj!(e, charactersIgnoringModifiers))
        } else {
            String::new()
        };
        s.picking.set(false);
        put("SwitchKey", policy::single(code) as _);
        set!(prefs(),setObject:ns(&policy::key_name(code,&chars)),forKey:ns("SwitchLabel"));
        s.changed()
    });
    if !handled {
        unsafe { o.send_super_message::<_, ()>(class!(NSWindow), cmd, (e,)) }
    }
}
extern "C-unwind" fn resign(o: Id, cmd: Sel) {
    with(|s| {
        if s.picking.replace(false) {
            s.draw()
        }
    });
    unsafe { o.send_super_message::<_, ()>(class!(NSWindow), cmd, ()) }
}
pub fn run() -> i32 {
    let arg = std::env::args().nth(1).unwrap_or_default();
    // Make the installed IME available before AppKit snapshots the user's
    // keyboard directory. Enabling and selecting still require confirmation.
    if matches!(
        arg.as_str(),
        "--post-install" | "--post-update" | "--prepare-input"
    ) {
        let ready = keyboards::ensure_user_entry().is_some();
        if arg == "--prepare-input" {
            return if ready { 0 } else { 1 };
        }
    }
    let app = application();
    if arg == "--keyboard-state" {
        return std::env::args()
            .nth(2)
            .and_then(|id| keyboards::keyboard_state(&id))
            .unwrap_or(3);
    }
    if arg == "--input-enabled" {
        return if keyboards::enabled() { 0 } else { 1 };
    }
    if arg == "--input-discovered" {
        return if keyboards::discovered() { 0 } else { 1 };
    }
    style::register();
    let mut window = ClassBuilder::new(c"PickerWindow", class!(NSWindow)).unwrap();
    method!(window,sendEvent:Id=>event);
    method!(window, resignKeyWindow, resign);
    let window = auto(
        obj!(obj!(window.register(),alloc),initWithContentRect:rect(0.,0.,548.,470.),styleMask:7usize,backing:2usize,defer:NO),
    );
    set!(window,setReleasedWhenClosed:NO);
    let mut b = ClassBuilder::new(c"RustypeSettingsDelegate", class!(NSObject)).unwrap();
    method!(b,applicationDidFinishLaunching:Id=>launched);
    method!(b,applicationDidBecomeActive:Id=>became_active);
    method!(b,applicationShouldTerminateAfterLastWindowClosed:Id=>terminate);
    method!(b,click:Id=>choose);
    method!(b,uninstallRustype:Id=>uninstall);
    method!(b,applyColor:Id=>apply);
    method!(b,selectLocale:Id=>locale);
    let owner = auto(obj!(b.register(), new));
    let s = Settings {
        owner,
        window,
        page: Cell::new(-2),
        ..Default::default()
    };
    if arg == "--test" {
        // Validate the administrator prompt script without executing it.
        let script = uninstall_script();
        assert!(!script.is_null() && yes!(script,compileAndReturnError:null_mut::<Id>()));
        return crate::previews::verify(&s);
    }
    APP.with(|cell| {
        let _ = cell.set(s);
    });
    set!(app,setDelegate:owner);
    let menu = new!(NSMenu);
    let sub = new!(NSMenu);
    let item = obj!(menu,addItemWithTitle:ns("Rustype"),action:None::<Sel>,keyEquivalent:ns(""));
    set!(item,setSubmenu:sub);
    let remove = obj!(sub,addItemWithTitle:label("Uninstall Rustype"),action:sel!(uninstallRustype:),keyEquivalent:ns(""));
    set!(remove,setTarget:owner);
    set!(sub,addItem:obj!(class!(NSMenuItem),separatorItem));
    let _ = obj!(sub,addItemWithTitle:label("Close"),action:sel!(terminate:),keyEquivalent:ns("q"));
    set!(app,setMainMenu:menu);
    set!(app, run);
    0
}
