# Help improve Rustype / 参与 Rustype

[Report a bug or suggest a word / 反馈问题或建议词条](https://github.com/poopsterbate/Rustype/issues/new/choose) · [Build instructions / 构建说明](README.md#build--构建) · [Privacy / 隐私](PRIVACY.md)

Try a short example in a blank editor. Tell us the OS, Rustype version, active packs, keys pressed, expected suggestion and actual result. Invent examples. Never upload an actual personal dictionary, preferences file, private text or an unredacted desktop screenshot.

请在空白编辑器里用虚构的例子复现问题，注明系统、Rustype 版本、启用的语言包、按键顺序、期望结果和实际结果。请勿上传个人词库、设置文件、私人文字或未经遮挡的桌面截图。

## Add a language pack / 添加语言包

Packs add word suggestions, spelling help and two-way Chinese glosses to Chinese and English. Each pack can be enabled separately in **Settings → Typing**. Version 1 supports Latin-script words typed with A–Z and letter mappings for accents. Additional scripts, keyboard layouts and sentence translation would need engine work. Packs are reviewed data built into the app. There is no plugin executable, download service or access to private input.

1. Fork the repository. Copy the structure of [Turkish](plugins/tr/), replacing its data with your own. Choose an unused two-letter lowercase code. Register it in [languages.tsv](plugins/languages.tsv) in ascending code order, separated from the native display name by a real tab. English is built in.
2. Create `plugins/<code>/letters.tsv`. Each line contains a lower/uppercase pair, a tab and one ASCII search letter. For example `çÇ` maps to `c`. Leave the file empty for plain ASCII. Give every letter one mapping. For Turkish, dotted and dotless i have different uppercase partners.
3. In `words.tsv`, use UTF-8, real tabs, one sense per line. The three columns are the word as displayed, a Simplified Chinese equivalent and tone-marked Pinyin. Put high-priority entries first. The compiler accepts 2–32 letters per word and up to 16 Han characters. Repeated headwords may have distinct senses.
4. Optionally add `frequency.txt` with one word per line in priority order. Include the source, license, version, edits and a reproducible conversion method. Do not paste content from proprietary dictionaries. Include license notices in the installer when necessary.
5. Run `cargo test --locked --release -p rustype --lib`. Run the [desktop build](README.md#build--构建) on the OS you use. Verify a completion, a typo, an exact word that should stay quiet, a two-way translation and a Chinese phrase with your pack on and off. Include the examples and any limitations in your pull request.

Example from the Turkish pack

```tsv
merhaba	你好	nǐ hǎo
dünya	世界	shì jiè
```

语言包会在保留中英文输入的同时增加补全、拼写建议和双向中文释义。各语言包在「设置 → 输入」中独立开关。第一版支持用 A–Z 输入的拉丁字母语言，可映射带附加符号的字母。语言包经审核后随应用编译发布，不会在输入时运行第三方代码。

1. 派生仓库，参考 [土耳其语示例](plugins/tr/)。按代码升序在 [languages.tsv](plugins/languages.tsv) 中登记两位小写语言代码和本地名称，使用制表符分隔。
2. 在 `plugins/<代码>/letters.tsv` 中填写大小写字母对、制表符和对应的单个小写英文字母。纯 ASCII 语言可留空。
3. 在 `words.tsv` 中用制表符分隔单词、简体中文释义和带声调的拼音。每行一个义项，常用词优先。每个单词 2–32 个字母，中文最多 16 字。
4. 可选的 `frequency.txt` 按常用程度排序，每行一个单词。注明数据来源、许可证、版本和处理方法。请勿复制未经授权的词典。
5. 运行上面的测试并构建应用，测试补全、错拼、完整单词、双向释义，以及打开和关闭语言包后的中文输入。提交合并请求时请附上例子和已知限制。

## Interface translations / 界面翻译

The interface is independent of word packs. [ui.tsv](locales/ui.tsv) contains English, Simplified Chinese, Traditional Chinese and Turkish in that order. Keep placeholders such as `{0}` and use real tabs. A new interface language also needs native language selection, installer resources and layout tests.

界面语言和词库相互独立。界面翻译表依次为英文、简体中文、繁体中文和土耳其语。保留 `{0}` 等占位符。增加界面语言还需要更新系统语言选择、安装资源和布局测试。

Submit only work you have the right to share. Original contributions use [GPL-3.0-only](LICENSE). Third-party data retains its documented terms. / 请仅提交有权分享的内容。原创贡献采用 GPL-3.0-only，第三方数据保留各自的许可。
