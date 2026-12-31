#!/bin/bash
# Exercise the real package only inside a disposable GitHub-hosted Mac.
set -euo pipefail
[[ "${GITHUB_ACTIONS:-}" == true && "${RUNNER_ENVIRONMENT:-}" == github-hosted ]]
work=$1
fixture="$work/fixture/Rustype.app"
target="/Library/Input Methods/Rustype.app"
[[ ! -e "$target" && ! -e "/Applications/Rustype Settings.app" ]]
ditto "$2" "$fixture"
frameworks="$fixture/Contents/Frameworks"
plutil -replace CFBundleVersion -string 0.0.1 "$fixture/Contents/Info.plist"
plutil -replace CFBundleShortVersionString -string 0.0.1 "$fixture/Contents/Info.plist"
ui=$(plutil -extract RustypeTypingVersion raw "$fixture/Contents/Info.plist")
oldUI=000000000000000000000001
plutil -replace RustypeTypingVersion -string "$oldUI" "$fixture/Contents/Info.plist"
mv "$work/fixture-typing.dylib" "$frameworks/RustypeTyping-$oldUI.dylib"
rm "$frameworks/RustypeTyping-$ui.dylib"
codesign --force --sign - "$frameworks/RustypeTyping-$oldUI.dylib"
mv "$work/fixture.dylib" "$frameworks/RustypeEngine-0.0.1.dylib"
rm "$frameworks/RustypeEngine-$3.dylib"
codesign --force --sign - "$frameworks/RustypeEngine-0.0.1.dylib"
codesign --force --sign - "$fixture"
sudo ditto "$fixture" "$target"
sudo chown -R root:wheel "$target"
HOME="$work/live-home" "$target/Contents/MacOS/Rustype" --test-update >"$work/live.log" 2>&1 &
pid=$!
trap 'cat "$work/live.log"' EXIT
for i in {1..100}; do
    if grep -q WAITING "$work/live.log"; then break; fi
    kill -0 "$pid"
    sleep 0.1
done
grep -q WAITING "$work/live.log"
sudo /usr/sbin/installer -pkg "$PWD/dist/Rustype.pkg" -target /
wait "$pid"
grep -Fq "0.0.1 -> $3 passed in PID $pid" "$work/live.log"
grep -Fq 'Typing UI reloaded automatically after idle' "$work/live.log"
codesign --verify --strict --deep "$target"
sudo launchctl print system/io.github.poopsterbate.Rustype.Updater | grep 'Updater'
helper="/Library/Application Support/Rustype"
test "$(stat -f '%u' "$helper/Updater")" = 0
test "$(stat -f '%u' "$helper/publisher.der")" = 0
sudo "$helper/Updater" --check-only
echo "Scheduled Mac updater registered and verified the live signed feed."

# The disposable runner had no prior Rustype installation. Test the same
# per-user preference and engine entry points used by native Settings.
rustc --edition 2024 tests/support/mac_transfer.rs -o "$work/check-transfer"
defaults write io.github.poopsterbate.Rustype Pack.tr -int 1
HOME="$work/transfer-test" "$work/check-transfer" "$3"
defaults delete io.github.poopsterbate.Rustype Pack.tr
