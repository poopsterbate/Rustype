"""Create the 735-case Pinyin replay input from the pinned local UD test split."""
import hashlib
import re
import sys
import unicodedata
from pathlib import Path


def normalize(text):
    text = unicodedata.normalize("NFD", text.lower()).replace("u\u0308", "v")
    return "".join(c for c in text if not unicodedata.combining(c) and c not in "'’")


def passages(source):
    text = codes = ""
    valid = True
    for line in source.splitlines() + [""]:
        if line.startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) == 10 and re.fullmatch("[一-鿿]+", parts[1]):
            text += parts[1]
            group = re.search(r"(?:^|\|)Translit=([^|]+)", parts[-1])
            if group:
                codes += normalize(group[1])
            else:
                valid = False
        else:
            if valid and 4 <= len(text) <= 12 and re.fullmatch("[a-z]{1,60}", codes):
                yield text, codes
            text = codes = ""
            valid = True


raw = Path(sys.argv[1]).read_bytes()
expected = "5af5c5b74afb334f2d4f6e95e32764a22569c809726edaa2be59761616452f0b"
if hashlib.sha256(raw).hexdigest() != expected:
    raise SystemExit("Use the exact UD test split linked in docs/benchmark.md.")
rows = dict(passages(raw.decode("utf8")))
assert len(rows) == 735 and sum(map(len, rows.values())) == 16717
out = Path("artifacts/replay")
out.mkdir(exist_ok=True, parents=True)
(out / "ud.txt").write_text(
    "".join(f"ud{len(word)} {code} {word}\n" for word, code in rows.items()), encoding="utf8"
)
(out / "cases.txt").write_bytes(Path("docs/benchmark-cases.txt").read_bytes())
