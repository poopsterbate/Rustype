![Rustype · 离线拼音输入法 · West Lake, Hangzhou](docs/rustype.jpg)

<p align="center">
  <strong>100% Rust · Offline Pinyin for Simplified &amp; Traditional Chinese · 离线全拼，简繁切换</strong><br>
  Windows · <strong>10.1 µs</strong> per key / 每键中位耗时 · <strong>3.1 MiB</strong> private memory / 私有内存<br>
  <a href="docs/guide.md#english">User guide</a> · <a href="docs/guide.md#简体中文">使用指南</a> · <a href="#benchmarks--性能实测">Benchmarks / 实测</a> · <a href="PRIVACY.md">Privacy / 隐私</a> · <a href="https://github.com/poopsterbate/Rustype/releases/latest">Release notes / 更新日志</a>
</p>

<div align="center">

| [↓ Windows · .exe](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe) | [↓ macOS · .pkg](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype.pkg) | [↓ Linux · .deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb) |
| :---: | :---: | :---: |
| 10 (1607+) / 11 · x64 | 13+ · Apple silicon / Intel | Debian / Ubuntu · x64 · IBus |
| **22.9 MB** · [Setup](docs/guide.md#windows) / [安装](docs/guide.md#windows-安装) | **22.7 MB** · [Setup](docs/guide.md#macos) / [安装](docs/guide.md#macos-安装) | **15.5 MB** · [Setup](docs/linux.md) / [安装](docs/linux.md#中文说明) |

<a name="macos"></a><a name="macos-安装"></a>[Apple can’t verify the installer?](docs/guide.md#macos) · [提示「未打开 Rustype.pkg」？](docs/guide.md#macos-安装)

</div>

- [**Build from source**](docs/guide.md#build--构建) · The input engine, desktop apps, installer hooks and release tools are written in Rust.
- [**从源码构建**](docs/guide.md#build--构建) · 从输入引擎、桌面应用到安装钩子和发布工具，全部用 Rust 编写。
- **Offline** · Typing, learning and lookups stay on your device. No account or telemetry.
- **离线输入** · 打字、选词学习和查词都在本机完成，无需账号，不收集使用数据。
- [Network / 联网说明](PRIVACY.md) · GitHub · Auto-updates (on by default) and pack downloads. 自动更新（默认开启）及语言包下载。

## Try it / 试一试

![shangyoutiantangxiayousuhang → 上有天堂下有苏杭 · Full Pinyin with tones](docs/suhang.png)

| Feature / 功能 | Type / 输入 → First choice / 首选 |
| --- | --- |
| Full sentence · 整句 | `zhoumowomenyiqiquxihusanbuba` → 周末我们一起去西湖散步吧 |
| Initials · 简拼 | `zjdx` → 浙江大学 |
| Missing **g** · 漏字母纠错 | `huanjinbaohu` → 环境保护 · huán **jìng** bǎo hù |
| Pronunciation · 多音字 | `yinhanghangzhang` → 银行行长 · yín háng háng zhǎng |
| Emoji · 表情 | `naicha` → 奶茶　<kbd>2</kbd> 🧋 |

**摸鱼 · mō yú**　`moyu` → Pause / 停顿 → **›** Next meaning / 切换释义　Linux · <kbd>F2</kbd>

| At work / 上班时 | By the lake / 在湖边 |
| :---: | :---: |
| ![摸鱼 · Slack off at work](docs/moyu.png) | ![摸鱼 · Catch fish by hand](docs/moyu-next.png) |

## Language packs / 语言包

| Built-in English · 中英混输 | [＋ Türkçe · 土耳其语插件](https://github.com/poopsterbate/Rustype-Turkish) |
| :---: | :---: |
| ![English spelling correction · numbar → number](docs/english.png) | ![Turkish accent restoration · tesekkurler → teşekkürler](docs/turkish.png) |

- **Windows / Mac** · Paste the [Turkish repo link](https://github.com/poopsterbate/Rustype-Turkish) into **Settings → Language packs**. Type in all three languages and optionally switch the menus to Turkish.
- 在**设置 → 语言包**粘贴上方仓库链接，即可中英土三语混输，也可切换到土耳其语界面。
- [Linux / 本地安装](docs/linux.md#personal-dictionary-and-language-packs) · [Create a pack / 制作语言包](CONTRIBUTING.md) · [Backups / 备份词库和设置](docs/guide.md#languages-and-backups)

## Benchmarks / 性能实测

**Windows 11** · 4 offline engines · 735 passages · 16,717 keystrokes<br>
同一台电脑，4 款离线引擎，735 段全拼，16,717 次按键。

| Metric / 指标 | Rustype 1.4.2 | Best other result / 其余三款各项最佳 |
| --- | ---: | ---: |
| Median per key / 每键中位耗时 | **10.1 µs** | 580.5 µs |
| P95 per key / 每键 P95 耗时 | **62.7 µs** | 1,892.9 µs |
| Private memory / 私有内存 | **3.1 MiB** | 10.6 MiB |
| Working set / 驻留内存 | **26.2 MiB** | 26.8 MiB |
| Exact first choice / 整段首选命中 | **68.6%** | 66.3% |
| Exact match in top 5 / 前五命中 | **85.3%** | 66.7% |

The next fastest engine took about **57×** as long per key at the median. 第二快的引擎每键中位耗时约为 Rustype 的 **57 倍**。

Engine only, excluding UI. Memory sampled after replay. 仅测引擎，不含界面绘制，内存取自回放结束时。[Method / 测试方法](docs/benchmark.md) · [Raw data / 原始数据](docs/benchmark-142.csv) · [Comparison / 对比](docs/benchmark-runs.csv)

---

I live in Hangzhou. After ten years learning Chinese, I finally built the Pinyin keyboard I wanted.<br>
我住在杭州，学中文十年了。试了不少输入法，总有些地方不顺手，干脆自己做了一个。

[![Buy me a coffee · 微信赞赏 · Open the full-size WeChat code](docs/coffee.png)](https://raw.githubusercontent.com/poopsterbate/Rustype/main/docs/coffee.png)

<a name="build--构建"></a><a name="data-and-licenses--数据与许可"></a>[GPLv3](LICENSE) · [Data & licenses / 数据与许可](docs/guide.md#data-and-licenses--数据与许可) · [Build / 构建](docs/guide.md#build--构建) · [Contribute / 参与](CONTRIBUTING.md) · [Feedback / 反馈](https://github.com/poopsterbate/Rustype/issues/new/choose)
