# Emoji data and artwork

Color artwork is [Twemoji 17.0.3](https://github.com/jdecked/twemoji/tree/v17.0.3)
by Twitter and other contributors, licensed under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
The original 72 × 72 PNGs are packed together unchanged and resized for
display at the current system text size. See TWEMOJI-LICENSE.txt.

The [Unicode Emoji 17.0 test data](https://www.unicode.org/Public/17.0.0/emoji/emoji-test.txt)
and [CLDR annotation data](https://github.com/unicode-org/cldr-json) are
copyright © Unicode, Inc. and contributors. See UNICODE-LICENSE.txt.
Chinese keywords also use [Rime Ice](https://github.com/iDvel/rime-ice/blob/main/opencc/emoji.txt),
licensed under GPL-3.0. See LICENSE.

Rustype normalizes keywords, combines synonyms, adds common aliases and
keeps a single preferred emoji per keyword. The generated tables and
artwork are included in the source. Building or using Rustype needs no
online emoji service.

To regenerate the tables, put the Twemoji release folder and
emoji-test17.txt in artifacts. From cldr-json use the English full and
derived annotation files as annotations.json and derived.json, and the
equivalent Simplified Chinese files as zh-annotations.json and
zh-derived.json. Run `cargo run --locked -p rustype-tools --bin emoji` from the project root.
