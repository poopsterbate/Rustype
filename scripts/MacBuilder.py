"""Make a Mac-only installer builder with both Rust archives and offline data."""
from hashlib import sha256
from pathlib import Path
import json
import os
import zipfile
import sys

root = Path(__file__).resolve().parents[1]
os.chdir(root)
assets = {}
for cpu, name in [("aarch64", "arm64"), ("x86_64", "x86_64")]:
    lib = Path("target", cpu+"-apple-darwin", "release", "librustype.a").read_bytes()
    if not lib.startswith(b"!<arch>\n") or not all(s in lib for s in
        [b"_rt_create", b"_rt_key", b"_rt_view", b"_rt_config", b"_sqlite3_open_v2"]):
        sys.exit("Invalid Rust static library for "+cpu)
    if any(p in lib for p in [b"C:\\Users\\", b"/Users/", str(root).encode()]):
        sys.exit("Rebuild with --remap-path-prefix before packaging")
    assets[name+".a"] = lib
    log = Path("artifacts", "mac-"+cpu+".json").read_text(encoding="utf-8-sig")
    script = next(item for item in map(json.loads, log.splitlines())
                  if item["reason"] == "build-script-executed"
                  and Path(item["out_dir"], "Rustype.dat").is_file())
    data = Path(script["out_dir"], "Rustype.dat").read_bytes()
    if assets.setdefault("Rustype.dat", data) != data:
        sys.exit("Dictionary files differ")

def add(path, content, executable=False):
    info = zipfile.ZipInfo("Rustype Mac/"+str(path))
    info.create_system = 3
    info.external_attr = (0o100755 if executable else 0o100644) << 16
    out.writestr(info, content, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)

files = ["Cargo.toml", "desktop/publisher.xml", "locales/ui.tsv",
    "mac/build.sh", "mac/bundles.py", "mac/Common.h", "mac/Input.m",
    "mac/Settings.m", "mac/Menu.m", "mac/Rustype.h", "mac/Rustype.png",
    "mac/Exports.c", "mac/Live.h", "mac/Live.m",
    "mac/Distribution.xml", "data/LICENSE", "data/ENGLISH.md",
    "data/CC-BY-SA-4.0.txt", "data/EMOJI.md", "data/UNICODE-LICENSE.txt",
    "data/TWEMOJI-LICENSE.txt"]
dest = Path("dist/Rustype-Mac-Builder.zip")
dest.parent.mkdir(exist_ok=True)
with zipfile.ZipFile(dest, "w") as out:
    script = "Install Rustype.command"
    add(script, Path("mac", script).read_bytes(), executable=True)
    for name in files:
        add(name, Path(name).read_bytes())
    for name, content in assets.items():
        add("prebuilt/"+name, content)
    add("prebuilt/SHA256SUMS", "".join(
        f"{sha256(b).hexdigest()}  {name}\n" for name,b in assets.items()).encode())

with zipfile.ZipFile(dest) as archive:
    if archive.testzip() is not None:
        sys.exit("Corrupt archive")
print(dest, dest.stat().st_size, sha256(dest.read_bytes()).hexdigest())
