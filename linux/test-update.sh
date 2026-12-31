#!/bin/bash
# Exercise an actual package upgrade with a temporary test signing identity.
# This runs only in the disposable GitHub Actions container. The installed
# updater has a single production URL and public key, with no test switches.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && $EUID == 0 ]]
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
pkg="$work/Rustype-Linux.deb"
cp dist/Rustype-Linux.deb "$pkg"
version=$(dpkg-deb -f "$pkg" Version)
dpkg-deb --raw-extract "$pkg" "$work/old"
sed -i 's/^Version:.*/Version: 0.0.1/' "$work/old/DEBIAN/control"
mv "$work/old/usr/lib/rustype/engine-$version.so" "$work/old/usr/lib/rustype/engine-0.0.1.so"
echo 0.0.1 >"$work/old/usr/lib/rustype/current"
dpkg-deb --build -Znone "$work/old" "$work/old.deb" >/dev/null
dpkg -i "$work/old.deb"
openssl genpkey -algorithm RSA -pkeyopt rsa_keygen_bits:3072 -out "$work/test.key" 2>/dev/null
openssl pkey -in "$work/test.key" -pubout -out "$work/test.pem"
# Replace only network transport and the key path in a throwaway verifier.
sed -e "s|/usr/lib/rustype/publisher.pem|$work/test.pem|" \
    -e "/^download() {/,/^}/c\\download() { cp \"$work/\$1\" \"\$3\"; }" linux/update > "$work/verify"
printf 'Rustype-Linux-amd64-1\n%s\n%s\n%s\n' "$version" "$(stat -c %s "$pkg")" \
    "$(sha256sum "$pkg" | cut -d' ' -f1 | tr a-f A-F)" > "$work/header"
openssl dgst -sha256 -sign "$work/test.key" -out "$work/test.sig" "$work/header"
meta="$work/RustypeLinux.update"
cat "$work/header" > "$meta"
base64 -w0 "$work/test.sig" >> "$meta"
echo >> "$meta"
cp "$meta" "$work/valid"
sed -i '2s/^/9/' "$meta"
if bash "$work/verify"; then echo "Accepted altered metadata"; exit 1; fi
cp "$work/valid" "$meta"
printf 'X' | dd of="$pkg" bs=1 count=1 conv=notrunc status=none
if bash "$work/verify"; then echo "Accepted altered package"; exit 1; fi
test "$(cat /usr/lib/rustype/current)" = 0.0.1
cp dist/Rustype-Linux.deb "$pkg"
bash "$work/verify"
test "$(cat /usr/lib/rustype/current)" = "$version"
test "$(dpkg-query -W -f='${Version}' rustype-ibus)" = "$version"
rm "$pkg"
bash "$work/verify"
echo "Signed update, changed manifest, changed package and equal version checks passed"
