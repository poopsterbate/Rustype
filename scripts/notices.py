"""Regenerate dependency notices from the locked Cargo sources after a dependency update."""
import json, subprocess
from pathlib import Path

packages = json.loads(subprocess.check_output(
    ["cargo","metadata","--locked","--format-version","1","--offline"]))["packages"]
texts = {}
for package in packages:
    if not package["source"]:
        continue
    directory = Path(package["manifest_path"]).parent
    files = {file.name.lower():file for file in directory.iterdir() if file.is_file()}
    names = [next(files[n] for n in ("license-mit","license-mit.md","license","license.md") if n in files)]
    if "Unicode-3.0" in package["license"]:
        names.append(files["license-unicode"])
    for file in names:
        text = "\n".join(line.rstrip() for line in file.read_text(encoding="utf8").strip().splitlines())
        texts.setdefault(text, []).append(package["name"]+" "+package["version"])
with Path("NOTICE.txt").open("w",encoding="utf8",newline="\n") as out:
    out.write("""Rustype | Copyright 2026 V-技术 and Rustype contributors
Original code and original language-pack entries are licensed under GPL-3.0-only.
See LICENSE. This program comes without warranty. Source and build instructions
for each release are available under its matching tag at
https://github.com/poopsterbate/Rustype/releases

Third-party words and artwork retain their own licenses.
Rime Ice (GPLv3) supplies Chinese dictionaries and supplemental entries.
See ENGLISH.md and EMOJI.md for provenance, modifications and license links.
The Windows build includes SQLite, dedicated to the public domain.
https://sqlite.org/copyright.html

Third-party Rust components (including build tools)
""")
    for text, names in texts.items():
        out.write("\n"+"\n".join(names)+"\n\n"+text+"\n")
