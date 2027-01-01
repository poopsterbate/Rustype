//! Per-user input menu decisions. Only the fixed file cleanup needs an administrator.
#[derive(Debug, PartialEq)]
pub enum Launch {
    Setup,
    Repair,
    Settings,
}
pub fn prompt_after_update(enabled: bool, last_prompt: &str, version: &str) -> bool {
    !enabled && last_prompt != version
}
pub fn launch(started: bool, post_install: bool) -> Launch {
    match (started, post_install) {
        (false, _) => Launch::Setup,
        (true, true) => Launch::Repair,
        (true, false) => Launch::Settings,
    }
}

#[derive(Debug, PartialEq)]
pub enum Removal {
    SwitchFailed,
    Cancelled,
    Failed,
    Removed,
}

pub fn uninstall(
    switch_away: impl FnOnce() -> bool,
    disable: impl FnOnce() -> bool,
    cleanup: impl FnOnce() -> Removal,
    restore: impl FnOnce() -> bool,
) -> Removal {
    let result = if switch_away() && disable() {
        cleanup()
    } else {
        Removal::SwitchFailed
    };
    if result != Removal::Removed && !restore() {
        return Removal::Failed;
    }
    result
}

// No user-supplied paths, interpolated shell arguments or per-user files.
// Check both bundle identities before stopping the job or removing anything.
// Leave unknown files in the support folder alone. Remove Settings last so
// that an incomplete uninstall can be retried.
#[cfg(target_os = "macos")]
pub const CLEANUP: &str = r#"set -e
test ! -L '/Applications'
test ! -L '/Library/Input Methods'
test ! -L '/Library/Application Support'
test ! -L '/Library/Application Support/Rustype'
test ! -L '/Library/LaunchDaemons'
test ! -L '/Applications/Rustype Settings.app'
test ! -L '/Library/Input Methods/Rustype.app'
test ! -L '/Library/Application Support/Rustype/Rustype.app'
if test -e '/Library/Application Support/Rustype/Rustype.app'; then
    test "$(/usr/bin/plutil -extract CFBundleIdentifier raw '/Library/Application Support/Rustype/Rustype.app/Contents/Info.plist')" = io.github.poopsterbate.inputmethod.Rustype
fi
test "$(/usr/bin/plutil -extract CFBundleIdentifier raw '/Applications/Rustype Settings.app/Contents/Info.plist')" = io.github.poopsterbate.Rustype.Settings
if test -e '/Library/Input Methods/Rustype.app'; then
    test "$(/usr/bin/plutil -extract CFBundleIdentifier raw '/Library/Input Methods/Rustype.app/Contents/Info.plist')" = io.github.poopsterbate.inputmethod.Rustype
fi
if /bin/launchctl print system/io.github.poopsterbate.Rustype.Updater >/dev/null 2>&1; then
    /bin/launchctl bootout system/io.github.poopsterbate.Rustype.Updater
fi
/bin/rm -f '/Library/LaunchDaemons/io.github.poopsterbate.Rustype.Updater.plist'
/bin/rm -rf '/Library/Application Support/Rustype/Rustype.app'
/bin/rm -f '/Library/Application Support/Rustype/Updater' '/Library/Application Support/Rustype/publisher.der' '/Library/Application Support/Rustype/PauseUpdates'
/bin/rmdir '/Library/Application Support/Rustype' 2>/dev/null || true
/bin/rm -rf '/Library/Input Methods/Rustype.app'
/bin/rm -rf '/Applications/Rustype Settings.app'
/usr/sbin/pkgutil --forget io.github.poopsterbate.Rustype.pkg >/dev/null 2>&1 || true"#;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_only_prompt_for_a_missing_keyboard_once_per_version() {
        assert!(!prompt_after_update(true, "", "1.5.4"));
        assert!(prompt_after_update(false, "", "1.5.4"));
        assert!(!prompt_after_update(false, "1.5.4", "1.5.4"));
        assert!(prompt_after_update(false, "1.5.4", "1.5.5"));
    }

    #[test]
    fn reinstall_repairs_even_after_quick_setup() {
        assert_eq!(launch(true, true), Launch::Repair);
        assert_eq!(launch(true, false), Launch::Settings);
        assert_eq!(launch(false, true), Launch::Setup);
        assert_eq!(launch(false, false), Launch::Setup);
    }

    #[test]
    fn removal_requires_a_working_fallback_and_rolls_back_on_cancel() {
        use Removal::*;
        for (switched, disabled) in [(false, false), (true, false)] {
            assert_eq!(
                uninstall(|| switched, || disabled, || panic!(), || true),
                SwitchFailed
            );
        }
        for result in [Cancelled, Failed] {
            let mut restored = false;
            let actual = uninstall(
                || true,
                || true,
                || result,
                || {
                    restored = true;
                    true
                },
            );
            assert!(restored && matches!(actual, Cancelled | Failed));
        }
        assert_eq!(uninstall(|| true, || true, || Cancelled, || false), Failed);
        assert_eq!(
            uninstall(|| true, || true, || Removed, || panic!()),
            Removed
        );
    }
}
