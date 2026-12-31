#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=13.0
version=$(awk -F'"' '/^version = /{print $2;exit}' Cargo.toml)
mkdir -p dist
work=$(mktemp -d "$PWD/target-mac.XXXXXX")
trap 'rm -rf "$work"' EXIT
ime="$work/payload/Library/Input Methods/Rustype.app"
settings="$work/payload/Applications/Rustype Settings.app"
cargo run --locked --release -p rustype --example artwork -- "$work"
sips -s format tiff -s dpiWidth 144 -s dpiHeight 144 "$work/Menu.png" --out "$work/Menu.tiff" >/dev/null
mkdir -p "$work/Rustype.iconset"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" "$work/Rustype.png" --out "$work/Rustype.iconset/icon_""$size""x$size.png" >/dev/null
    sips -z "$((size*2))" "$((size*2))" "$work/Rustype.png" --out "$work/Rustype.iconset/icon_""$size""x$size@2x.png" >/dev/null
done
iconutil -c icns "$work/Rustype.iconset" -o "$work/Rustype.icns"
python3 mac/bundles.py "$work" "$version"
mkdir -p "$ime/Contents/Frameworks"
engine="$ime/Contents/Frameworks/RustypeEngine-$version.dylib"
ui=$(shasum -a 256 mac/Input.m mac/Live.h mac/Common.h mac/Rustype.h locales/ui.tsv plugins/languages.tsv | shasum -a 256 | cut -c 1-24)
typing="$ime/Contents/Frameworks/RustypeTyping-$ui.dylib"
plutil -insert RustypeTypingVersion -string "$ui" "$ime/Contents/Info.plist"
link_typing() {
    clang -dynamiclib mac/Input.m -DStrip="RTStrip_$1" -DRTBehavior="RTBehavior_$1" \
        -install_name "@rpath/RustypeTyping-$1.dylib" -framework InputMethodKit \
        -framework Carbon -framework QuartzCore "${options[@]}" -o "$2"
}
link_engine() {
    clang -arch "$arch" -Os -dynamiclib mac/Exports.c "$lib" -DRT_VERSION="\"$1\"" \
        -Wl,-dead_strip,-exported_symbol,_RustypeEngineV1,-exported_symbol,_rt_translation,-exported_symbol,_rt_translate_words,-exported_symbol,_rt_meanings,-exported_symbol,_rt_transfer -install_name "@rpath/RustypeEngine-$1.dylib" \
        -liconv -lz -lsqlite3 -framework CoreFoundation -framework SystemConfiguration -framework Security -o "$2"
}
for arch in arm64 x86_64; do
    cpu="$arch"
    if [[ "$arch" == "arm64" ]]; then cpu=aarch64; fi
    target="$cpu-apple-darwin"
    lib="target/$target/release/librustype.a"
    CARGO_PROFILE_RELEASE_OPT_LEVEL=s cargo rustc --release --locked --config 'profile.release.package.rustype.opt-level=3' \
        -p rustype --lib --features shared-data --target "$target" --crate-type staticlib --message-format json-render-diagnostics > "$work/build.json"
    pack=$(python3 - "$work/build.json" <<'PY'
import sys,json,pathlib
for line in open(sys.argv[1]):
    d=json.loads(line)
    if d["reason"]=="build-script-executed":
        f=pathlib.Path(d["out_dir"])/"Rustype.dat"
        if f.is_file():
            print(f)
            break
else:
    raise SystemExit("Rustype.dat not built")
PY
)
    if [[ "$arch" == arm64 ]]; then cp "$pack" "$ime/Contents/Resources/Rustype.dat"; else cmp "$pack" "$ime/Contents/Resources/Rustype.dat"; fi
    options=(-arch "$arch" -Os -fobjc-arc -fblocks -framework Cocoa -framework Security -Wl,-dead_strip)
    link_engine "$version" "$work/engine-$arch"
    link_typing "$ui" "$work/typing-$arch"
    if [[ "$arch" == "$(uname -m)" && "${RUSTYPE_TEST_INSTALL:-}" == 1 ]]; then
        link_engine 0.0.1 "$work/fixture.dylib"
        link_typing 000000000000000000000001 "$work/fixture-typing.dylib"
    fi
    for controller in server settings; do
        rustc --edition 2024 --crate-type staticlib -C panic=abort -C opt-level=z --target "$target" \
            --cfg "$controller" mac/app.rs -o "$work/$controller-$arch.a"
    done
    clang mac/Server.m mac/Live.m "$work/server-$arch.a" -framework InputMethodKit -framework CoreServices "${options[@]}" -o "$work/input-$arch"
    clang mac/Background.m -DRT_VERSION="\"$version\"" -arch "$arch" -Os -fobjc-arc -framework Foundation -framework Security -o "$work/auto-$arch"
    clang mac/Settings.m "$work/settings-$arch.a" -framework UniformTypeIdentifiers -framework Carbon -framework QuartzCore "${options[@]}" -o "$work/settings-$arch"
done
auto="$work/payload/Library/Application Support/Rustype/Updater"
lipo -create "$work/auto-arm64" "$work/auto-x86_64" -output "$auto"
strip -x "$auto"
codesign --force --sign "${MAC_APP_IDENTITY:--}" "$auto"
codesign --verify --strict "$auto"
chmod 755 mac/scripts/postinstall
lipo -create "$work/engine-arm64" "$work/engine-x86_64" -output "$engine"
strip -x "$engine"
codesign --force --sign "${MAC_APP_IDENTITY:--}" "$engine"
codesign --verify --strict "$engine"
otool -L "$engine" | grep libsqlite3
lipo -create "$work/typing-arm64" "$work/typing-x86_64" -output "$typing"
lipo "$typing" -verify_arch arm64 x86_64
strip -x "$typing"
codesign --force --sign "${MAC_APP_IDENTITY:--}" "$typing"
codesign --verify --strict "$typing"
lipo -create "$work/input-arm64" "$work/input-x86_64" -output "$ime/Contents/MacOS/Rustype"
lipo -create "$work/settings-arm64" "$work/settings-x86_64" -output "$settings/Contents/MacOS/Rustype Settings"
mkdir -p "$PWD/artifacts/mac-previews"
for bundle in "$ime" "$settings"; do
    plutil -lint "$bundle/Contents/Info.plist"
    exe=$(plutil -extract CFBundleExecutable raw "$bundle/Contents/Info.plist")
    binary="$bundle/Contents/MacOS/$exe"
    lipo "$binary" -verify_arch arm64 x86_64
    strip -x "$binary"
    codesign --force --sign "${MAC_APP_IDENTITY:--}" "$bundle"
    codesign --verify --strict "$bundle"
    HOME="$work/test-home" RUSTYPE_PREVIEWS="$PWD/artifacts/mac-previews" python3 - "$binary" <<'PY'
import subprocess,sys
subprocess.run([sys.argv[1], "--test"],check=True,timeout=45)
PY
done
pkgbuild --analyze --root "$work/payload" "$work/components.plist"
python3 - "$work/components.plist" <<'PY'
import plistlib,sys
p=sys.argv[1]
with open(p,"rb") as f: items=plistlib.load(f)
for item in items:
    item['BundleIsRelocatable']=False
    item['BundleOverwriteAction']='upgrade'
with open(p,'wb') as f: plistlib.dump(items,f)
PY
pkgbuild --root "$work/payload" --scripts mac/scripts --ownership recommended --component-plist "$work/components.plist" --install-location / --identifier io.github.poopsterbate.Rustype.pkg --version "$version" "$work/RustypeCore.pkg"
if [[ -z "${MAC_INSTALLER_IDENTITY:-}" ]]; then
    productbuild --distribution mac/Distribution.xml --resources "$work/localized" --package-path "$work" "$work/Rustype.pkg"
else
    productbuild --distribution mac/Distribution.xml --resources "$work/localized" --package-path "$work" --sign "$MAC_INSTALLER_IDENTITY" "$work/Rustype.pkg"
fi
pkgutil --expand "$work/Rustype.pkg" "$work/expanded"
pkgutil --payload-files "$work/RustypeCore.pkg" > "$work/files.txt"
test -e "$work/expanded/RustypeCore.pkg"
grep 'Rustype.app/Contents/MacOS/Rustype' "$work/files.txt"
grep 'Rustype Settings.app/Contents/MacOS/Rustype Settings' "$work/files.txt"
cp "$work/Rustype.pkg" dist/Rustype.pkg
shasum -a 256 dist/Rustype.pkg
if [[ "${RUSTYPE_TEST_INSTALL:-}" == 1 ]]; then
    bash mac/TestUpdate.sh "$work" "$ime" "$version"
fi
