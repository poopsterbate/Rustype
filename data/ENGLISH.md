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
