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
