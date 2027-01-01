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
    # The objc2 workspace publishes its MIT terms in the upstream root,
    # outside of the individual crates in the registry.
    if package["repository"] == "https://github.com/madsmtm/objc2" and "MIT" in package["license"]:
        text = Path("scripts/objc2-license.txt").read_text(encoding="utf8").strip()
        texts.setdefault(text, []).append(package["name"]+" "+package["version"])
        continue
    names = [next(files[n] for n in ("license-mit","license-mit.md","license","license.md") if n in files)]
    if "Unicode-3.0" in package["license"] and package["license"] != "Unicode-3.0":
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

Chinese sentence statistics adapted by Rustype from Glimmer data-v10
https://github.com/OpenFabrica/glimmer/releases/tag/data-v10
Derived from Chinese Wikipedia contributors (CC BY-SA 4.0) and LCCC
(Tsinghua CoAI, MIT). Pruned, reordered and quantized word and pair
tables are licensed under CC BY-SA 4.0 AND MIT. See CC-BY-SA-4.0.txt.
https://creativecommons.org/licenses/by-sa/4.0/
https://github.com/thu-coai/CDial-GPT

MIT License

Copyright (c) 2020 lemon234071

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

Third-party Rust components (including build tools)
""")
    for text, names in texts.items():
        out.write("\n"+"\n".join(names)+"\n\n"+text+"\n")
