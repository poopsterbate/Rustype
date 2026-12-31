# Help improve Rustype / 参与 Rustype

[Report an issue / 反馈问题](https://github.com/poopsterbate/Rustype/issues/new/choose) · [Build / 构建](docs/guide.md#build--构建) · [Privacy / 隐私](PRIVACY.md)

Use a short invented example. Include the operating system, Rustype version, language packs, keys, expected suggestion and actual result. Keep personal dictionaries, settings exports and private text out of public reports.

请在空白编辑器里用虚构的例子复现问题，注明系统、Rustype 版本、启用的语言包、按键顺序、期望结果和实际结果。请勿上传个人词库、设置文件、私人文字或未经遮挡的桌面截图。

## Publish an independent language pack / 发布独立语言包

1. Create a public GitHub repository. Include your source data, build instructions, provenance and licenses. Choose a two-letter lowercase language code other than `en` or `zh`.
2. Create a UTF-8 file named **Rustype.rtlang** with LF line endings, real tabs, no byte order mark and a maximum size of 2 MiB. Use plain text only. Release the file as an asset of your latest stable GitHub release. Leave the filename unchanged.
3. In **Settings → Language packs**, add the repository URL and review the confirmation. Test in a blank editor with Chinese and English enabled. Verify accent repair, completions, spelling corrections, completed words, both directions of translation and removal.
4. Users can enable up to 32 installed packs independently under **Typing**. A pack uses Latin-script input. It cannot add a keyboard layout, run code, change the updater or access a user's history. Pack updates are manual. Only install packs from trusted authors, since they provide user-visible text.

创建独立的公开 GitHub 仓库，注明来源、处理方法与授权。使用两个小写字母的语言代码，避开 `en` 和 `zh`。把 **Rustype.rtlang** 作为附件上传至最新的正式发布版本。文件须为 UTF-8 纯文本，使用 LF 换行和制表符，不带 BOM，最大 2 MiB。在「设置 → 语言包」粘贴仓库地址并确认，测试补全、纠错、双向释义、界面和移除功能。最多可安装 32 个语言包，在「输入」单独开关。仅支持拉丁字母输入。语言包可提供界面文字，请仅使用可信来源。更新需手动进行。

### Minimal example / 最小示例

```text
Rustype language 1	xx	Sample
L	éÉ	e
U	Appearance	Apparence
G	cafe	café	咖啡	kā fēi
W	cafe	café
W	salut	salut
```

| Row / 行 | Fields after the tag, separated by tabs / 制表符分隔 |
| --- | --- |
| Rustype language 1 | Code and display name, up to 20 characters / 代码和名称，最多 20 字符 |
| L | Lowercase and uppercase pair, then one ASCII fold letter / 小写与大写字母对、对应的 ASCII 小写字母 |
| U | Exact English key from [ui.tsv](locales/ui.tsv) and translated Settings label. Preserve placeholders. / 英文原文及设置界面译文，保留占位符 |
| G | Folded spelling, suggested word, Simplified Chinese and Pinyin with tones / 归一化拼写、词语、简体中文和带声调拼音 |
| W | Folded spelling and word, 2–32 letters. Sort by the first two folded letters, then order by frequency within each group. / 归一化拼写和单词，2–32 个字母。按归一化拼写的前两个字母排序，组内按词频排列 |

Include at least one W row. Optional limits are 96 mappings, 1,500 interface labels and 5,000 glossary rows. See [the format reader](native/languages.rs) and [the lookup engine](src/packs.rs). Use `RUSTYPE_TEST_PACK` with the path to your file and run `cargo test --locked --release -p rustype --lib external_pack_smoke` to check every spelling and lookup.

至少包含一条 W 记录。最多 96 条映射、1,500 条界面翻译和 5,000 条词义。可把环境变量 `RUSTYPE_TEST_PACK` 设为文件路径后运行上面的测试命令。

Original contributions to Rustype use [GPL-3.0-only](LICENSE). Third-party data retains its documented terms. / 请仅提交有权分享的内容。原创贡献采用 GPL-3.0-only，第三方数据保留各自的许可。
