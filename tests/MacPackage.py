"""Inspect a Rustype productbuild archive in memory, including both Mach-O slices."""
import gzip
import plistlib
import re
import struct
import sys
import xml.etree.ElementTree as ET
import zlib
from pathlib import Path

# Read-only inspection on the release host, after comparing the CI digest.
root = Path(__file__).resolve().parents[1]
version = re.search(r'^version = "([^"]+)"', (root / "Cargo.toml").read_text(), re.M)[1]
raw = Path(sys.argv[1]).read_bytes()
magic, h, v, compressed, expanded, _ = struct.unpack_from(">4sHHQQI", raw)
assert (magic, v) == (b"xar!", 1)
base = h + compressed
xml = zlib.decompress(raw[h:base])
assert len(xml) == expanded

def contents(parent, prefix=""):
    for node in parent.findall("file"):
        name = prefix + node.findtext("name")
        entry = node.find("data")
        if entry is None:
            yield from contents(node,name+"/")
            continue
        at = base + int(entry.findtext("offset"))
        blob = raw[at:at+int(entry.findtext("length"))]
        style = entry.find("encoding").get("style")
        if style == "application/x-gzip":
            blob = zlib.decompress(blob)
        else:
            assert style == "application/octet-stream"
        assert len(blob) == int(entry.findtext("size"))
        yield name,blob

files = dict(contents(ET.fromstring(xml).find("toc")))
dist = ET.fromstring(files["Distribution"])
assert set(dist.find("options").get("hostArchitectures").split(",")) == {"arm64","x86_64"}
info = ET.fromstring(files["RustypeCore.pkg/PackageInfo"])
assert info.get("install-location") == "/" and info.get("version") == version
assert info.get("identifier") == "io.github.poopsterbate.Rustype.pkg"
for lang in ("en","zh-Hans","zh-Hant","tr"):
    for page in ("Welcome","Finish"):
        assert files[f"Resources/{lang}.lproj/{page}.html"].decode("utf-8")

# Old portable ASCII cpio format. Never extract files into a system location.
data = gzip.decompress(files["RustypeCore.pkg/Payload"])
pos = 0
entries = {}
while True:
    fields = data[pos:pos+76]
    assert fields[:6] == b"070707"
    mode = int(fields[18:24],8)
    length = int(fields[59:65],8)
    size = int(fields[65:76],8)
    pos += 76
    path = data[pos:pos+length-1].decode("utf-8")
    if path == "TRAILER!!!":
        break
    assert path not in entries, f"Duplicated installer entry {path}"
    assert not any(p == ".DS_Store" or p.startswith("._") or p.lower() in ("tests","artifacts","__macosx")
                   for p in path.split("/")), f"Unrelated file in installer {path}"
    pos += length
    entries[path] = (mode, data[pos:pos+size])
    pos += size

job = plistlib.loads(entries["./Library/LaunchDaemons/io.github.poopsterbate.Rustype.Updater.plist"][1])
assert job["StartInterval"] == 900 and job["ProgramArguments"] == ["/Library/Application Support/Rustype/Updater"]
assert entries["./Library/Application Support/Rustype/Updater"][0] & 0o111
assert entries["./Library/Application Support/Rustype/publisher.der"][1] == entries["./Applications/Rustype Settings.app/Contents/Resources/publisher.der"][1]
for folder,exe in (("Library/Input Methods","Rustype"),("Applications","Rustype Settings")):
    bundle = f"./{folder}/{exe}.app/Contents/"
    meta = plistlib.loads(entries[bundle+"Info.plist"][1])
    assert meta["CFBundleExecutable"] == exe and meta["CFBundleShortVersionString"] == version
    assert entries[bundle+"Resources/ui.tsv"][1] == (root/"locales/ui.tsv").read_bytes()
    entries[bundle+"Resources/ui.tsv"][1].decode("utf-8")
    assert entries[bundle+"Resources/languages.tsv"][1] == (root/"plugins/languages.tsv").read_bytes()
    if "Input Methods/" in bundle:
        for name in ("LICENSE","NOTICE.txt","PRIVACY.md"):
            assert entries[bundle+"Resources/"+name][1] == (root/name).read_bytes()
    assert entries[bundle+"_CodeSignature/CodeResources"][1]
    mode,binary = entries[bundle+"MacOS/"+exe]
    assert mode & 0o111 and binary[:8] == bytes.fromhex("cafebabe00000002")
    cpus = set()
    for i in range(2):
        cpu, _, at, n, _ = struct.unpack_from(">5I", binary, 8+i*20)
        assert at+n <= len(binary)
        assert struct.unpack_from("<II",binary,at) == (0xfeedfacf,cpu)
        cpus.add(cpu)
    assert cpus == {0x01000007,0x0100000c}
    if exe == "Rustype":
        assert meta["InputMethodServerControllerClass"] == "RustypeController"
        # Only the content fingerprint and native emoji artwork differ.
        full=(root/"dist/Rustype.dat").read_bytes()[8:]
        art=(root/"data/emoji.pngs").read_bytes()
        assert full.count(art)==1
        assert entries[bundle+"Resources/Rustype.dat"][1][8:] == full.replace(art,b"",1)
        frameworks = [path for path in entries if path.endswith(".dylib")]
        ui = meta["RustypeTypingVersion"]
        assert re.fullmatch(r"[a-f0-9]{24}",ui)
        ui_path = bundle+f"Frameworks/RustypeTyping-{ui}.dylib"
        engine_path = bundle+f"Frameworks/RustypeEngine-{version}.dylib"
        assert set(frameworks) == {engine_path,ui_path}
        mode, typing = entries[ui_path]
        assert mode & 0o111 and typing[:8] == bytes.fromhex("cafebabe00000002")
        remaining = cpus.copy()
        for i in range(2):
            cpu, _, offset, length, _ = struct.unpack_from(">5I",typing,8+i*20)
            remaining.remove(cpu)
            image = typing[offset:offset+length]
            assert len(image)==length and struct.unpack_from("<II",image)==(0xfeedfacf,cpu)
            assert f"RTBehavior_{ui}".encode() in image and f"RTStrip_{ui}".encode() in image
        assert not remaining
        engine_mode, engine = entries[engine_path]
        assert engine_mode & 0o111 and engine[:8] == bytes.fromhex("cafebabe00000002")
        for i in range(2):
            cpu, _, offset, length, _ = struct.unpack_from(">5I",engine,8+i*20)
            assert cpu in cpus and offset+length<=len(engine)
            cpus.remove(cpu)
            image=engine[offset:offset+length]
            assert struct.unpack_from("<II",image)==(0xfeedfacf,cpu)
            assert b"_rt_meanings" in image and b"_rt_translate_words" in image and b"_rt_translation" in image and b"_RustypeEngineV1" in image and b"/usr/lib/libsqlite3" in image
            assert f"RustypeEngine-{version}.dylib".encode() in image
        assert not cpus
        print("Versioned engine, V1 bridge and system SQLite passed on both architectures")
    else:
        assert entries[bundle+"Resources/publisher.der"][1]
        mark = entries[bundle+"Resources/About.png"][1]
        assert mark.startswith(b"\x89PNG\r\n\x1a\n")
        assert mark[16:24] == (128).to_bytes(4, "big") * 2
    print(f"{exe} {version} universal executable, permissions, settings and resources passed")
print("Mac product archive and localized installer checks passed")
