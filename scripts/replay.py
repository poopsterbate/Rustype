"""Create Pinyin replays from pinned local UD Chinese GSDSimp files."""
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


def read(filename, digest):
    raw = Path(filename).read_bytes()
    if hashlib.sha256(raw).hexdigest() != digest:
        raise SystemExit(f"Incorrect data in {filename}. See docs/benchmark.md.")
    return dict(passages(raw.decode("utf8")))


def fixture():
    if len(sys.argv) not in (2, 4):
        raise SystemExit("Expected the test file, optionally followed by dev and train.")
    test = read(sys.argv[1], "5af5c5b74afb334f2d4f6e95e32764a22569c809726edaa2be59761616452f0b")
    if len(sys.argv) == 2:
        assert len(test) == 735 and sum(map(len, test.values())) == 16717
        return test
    dev = read(sys.argv[2], "bd494a95dc3ba35005141daf44f35f51b5bc3497c6921fc2af419313e01857b1")
    train = read(sys.argv[3], "afa9d230acde5173c779d9a1b270a1da0c2174df47fbc74151c4c9958d113d02")
    # Additional evaluation only. No passage is used to build the model.
    rows = {w: k for w, k in train.items() if w not in test and w not in dev}
    assert len(rows) == 5938 and sum(map(len, rows.values())) == 135946
    return rows


rows = fixture()
out = Path("artifacts/replay")
out.mkdir(exist_ok=True, parents=True)
(out / "ud.txt").write_text(
    "".join(f"ud{len(word)} {code} {word}\n" for word, code in rows.items()), encoding="utf8"
)
(out / "cases.txt").write_bytes(Path("docs/benchmark-cases.txt").read_bytes())
