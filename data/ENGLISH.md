# Offline Chinese and English reference

[CC-CEDICT](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), maintained
by the CC-CEDICT community and published by MDBG, supplies readings and senses.
It continues CEDICT, copyright © 1997, 1998 Paul Andrew Denisowski.
The source and Rustype's adapted glossary are available under
[CC BY-SA 4.0](CC-BY-SA-4.0.txt). The snapshot is dated December 30, 2026
(UTC). The original gzip SHA-256 is
`904FE352D10764EE583EA28D1B08BF142C95FBA5C6C227E4CC70CF761EA547C2`.

`python scripts/glossary.py path/to/cedict.gz` filters to supported words,
converts tone numbers to diacritics, shortens definitions, adds selected
common meanings and builds an English reverse index ranked for everyday use.
Repeated lines for a headword in `data/glossary.tsv` are alternative senses
in display order. The first matching reading is used while typing. A paused
lookup can show up to five senses, including selected slang. The generator
also uses the short definitions, extra readings and ranked translations in
`scripts/meanings.tsv`, distributed under the same CC BY-SA 4.0 license.
The spelling and frequency filters use Rustype's existing input dictionaries.
No cloud translation is involved.

# English completions

[FrequencyWords by Hermit Dave](https://github.com/hermitdave/FrequencyWords)
provides [en_50k.txt](https://github.com/hermitdave/FrequencyWords/blob/master/content/2018/en/en_50k.txt)
from the 2018 OpenSubtitles corpus. The original list and Rustype's derived
English word index are licensed under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).
See [the license text](CC-BY-SA-4.0.txt).

At build time Rustype takes a frequency-ranked subset, filters out punctuation,
non-ASCII words, uncommon lengths and some profanity, removes counts and groups
the remaining words by their first two letters. No network access is needed
to build or use the index.

## Supplemental words and places

The separate English supplement in `english-extra.txt` is derived from
[Rime Ice's English list](https://github.com/iDvel/rime-ice/blob/1b6b7d8f02889df9a7fb17e6597bcb4b3835c8f9/en_dicts/en.dict.yaml)
with additional city and regional names. The supplement uses lowercase
ASCII, omits abbreviations and duplicates where possible and follows the
frequency list in completions. It does not expand automatic language switching.

`places.dict.yaml` contains a small selection of names and places from
[Rime Ice's Tencent list](https://github.com/iDvel/rime-ice/blob/1b6b7d8f02889df9a7fb17e6597bcb4b3835c8f9/cn_dicts/tencent.dict.yaml)
and local additions. Rustype adds syllables from the existing Chinese
dictionaries, manually assigns readings to selected places, and gives
these entries low initial weights. Both supplements follow the Rime Ice
distribution's [GPL-3.0](LICENSE).

## Turkish completions

The optional Turkish pack's frequency list is adapted from
[FrequencyWords by Hermit Dave / OpenSubtitles 2018](https://github.com/hermitdave/FrequencyWords/blob/525f9b560de45753a5ea01069454e72e9aa541c6/content/2018/tr/tr_50k.txt)
under [CC BY-SA 4.0](CC-BY-SA-4.0.txt). The list and its derived index retain
that license. Rustype normalizes dotted i, filters characters, length and
some explicit terms, deduplicates, removes counts and keeps 15,000 entries.
Run `python plugins/tr/frequency.py path/to/tr_50k.txt` to regenerate it.
The separately authored entries in `plugins/tr/words.tsv` and the letter
mapping use the project license, GPL-3.0-only.
