#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
test "$(dpkg --print-architecture)" = amd64
version=$(sed -n 's/^version = "\([0-9.]*\)"/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
mkdir -p dist artifacts
work=$(mktemp -d "$PWD/artifacts/linux.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
root="$work/root"
lib="$root/usr/lib/rustype"
doc="$root/usr/share/doc/rustype-ibus"
mkdir -p "$lib" "$root/DEBIAN" "$doc" "$root/usr/share/ibus/component" "$root/lib/systemd/system"
# Two engines overlap during a live handoff. Share one set of SQLite file
# locks and WAL state, including when the old connection closes.
cargo build --release --locked -p rustype --features ibus --lib --bin rustype-ibus
# The embedded dictionary is ~27 MB. Catch accidental duplicate copies.
engine_bytes=$(stat -c %s target/release/librustype.so)
echo "Linux engine including dictionary: $engine_bytes bytes"
test "$engine_bytes" -lt 35000000
ldd -r target/release/librustype.so > "$work/links"
grep 'libsqlite3.so' "$work/links"
if grep 'undefined symbol\|not found' "$work/links"; then exit 1; fi
cargo run --release --locked -p rustype --example artwork --features ibus -- "$work"
install -Dm644 "$work/rustype.png" "$root/usr/share/icons/hicolor/128x128/apps/rustype.png"
install -Dm755 target/release/rustype-ibus "$root/usr/bin/rustype-ibus"
install -m644 target/release/librustype.so "$lib/engine-$version.so"
echo "$version" > "$lib/current"
sed "s/@VERSION@/$version/g" linux/rustype.xml > "$root/usr/share/ibus/component/rustype.xml"
install -m644 linux/rustype-update.{service,timer} "$root/lib/systemd/system/"
rustc --edition 2024 -C opt-level=s -C strip=symbols linux/update.rs -o "$lib/update"
install -m755 linux/postinst linux/prerm "$root/DEBIAN/"
install -m644 NOTICE.txt PRIVACY.md data/{LICENSE,ENGLISH.md,CC-BY-SA-4.0.txt,EMOJI.md,UNICODE-LICENSE.txt,CONTEXT.md} "$doc/"
cat LICENSE NOTICE.txt > "$doc/copyright"
python3 - <<'PY' | openssl rsa -RSAPublicKey_in -pubout -inform DER -out "$lib/publisher.pem"
from base64 import b64decode
from xml.etree import ElementTree as ET
import sys
key=ET.parse("desktop/publisher.xml")
def tlv(tag,data):
    n=len(data)
    return bytes([tag])+(bytes([n]) if n<128 else b'\x82'+n.to_bytes(2,'big'))+data
def integer(name):
    part=b64decode(key.findtext(name))
    return tlv(2,(b'\0' if part[0]>=128 else b'')+part)
sys.stdout.buffer.write(tlv(48,integer("Modulus")+integer("Exponent")))
PY
cat > "$root/DEBIAN/control" <<EOF
Package: rustype-ibus
Version: $version
Section: utils
Priority: optional
Architecture: amd64
Maintainer: Rustype contributors <noreply@github.com>
Homepage: https://github.com/poopsterbate/Rustype
Depends: ibus (>= 1.5.20), libibus-1.0-5, libglib2.0-0 | libglib2.0-0t64, opencc, libsqlite3-0, libc6 (>= 2.35), libgcc-s1, curl, openssl, ca-certificates
Recommends: fonts-noto-cjk, fonts-noto-color-emoji
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Description: Offline Pinyin input method for IBus
 Chinese and English input with local learning, tone marks and offline
 translations. Uses the desktop's candidate panel and signed updates.
EOF
dpkg-deb --build --root-owner-group -Zxz -z9 "$root" dist/Rustype-Linux.deb
dpkg-deb --info dist/Rustype-Linux.deb
sha256sum dist/Rustype-Linux.deb
