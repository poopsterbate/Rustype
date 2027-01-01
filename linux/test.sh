#!/bin/bash
# Only on a disposable CI machine. Never touch a desktop's active keyboard.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && $EUID == 0 ]]
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
install -m700 dist/verify-linux "$work/verify"
RUSTYPE_FIXTURE="$work" "$work/verify" --ignored --exact test_update::signed_upgrade --nocapture
rm -rf -- "$work"
trap - EXIT
rustype-ibus --version
ldd /usr/lib/rustype/engine-*.so
useradd --create-home rustypetest
work=/home/rustypetest
install -m755 dist/verify-ibus "$work/verify-ibus"
install -d -m700 -o rustypetest -g rustypetest "$work/run"
# Use a second filename so dlopen maps a distinct image on upgrade.
cd /usr/lib/rustype
cp current original
cp "engine-$(cat current).so" engine-0.0.1.so
echo 0.0.1 >current
(
  for i in {1..200}; do
    if test -e "$work/composing"; then
        mv original current
        exit 0
    fi
    sleep 0.2
  done
  exit 1
) &
worker=$!
cd "$work"
runuser -u rustypetest -- env XDG_RUNTIME_DIR="$work/run" G_DEBUG=fatal-criticals \
    dbus-run-session -- xvfb-run -a ./verify-ibus
wait "$worker"
rm /usr/lib/rustype/engine-0.0.1.so
dpkg -r rustype-ibus
test ! -f /usr/bin/rustype-ibus
test ! -f /usr/share/ibus/component/rustype.xml
test ! -f /lib/systemd/system/rustype-update.timer
test -s "$work/.local/share/rustype/choices.sqlite3"
echo "Removal preserved the user's personal dictionary"
