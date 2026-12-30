# Rustype 全拼

[English](#english) · [简体中文](#简体中文) · [Download for Windows / 下载 Windows 安装包](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)

![Rustype suggesting 你好 for nihao](docs/nihao.png)

## English

I live in Hangzhou and I’ve been learning Chinese for ten years. I’ve tried the
Pinyin keyboard built into Windows and plenty of other input methods. None of
them quite worked the way I wanted, so I made Rustype.

One small example is 创界. It might be a brand name you use every day, even
if it’s missing from a dictionary. Type `chuangjie`, pick 创 and 界 separately
once, and Rustype puts 创界 first the next time you type it.

### Get started

1. [Download RustypeSetup.exe](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)
   for x64 Windows 10 or 11 with .NET Framework 4.8. Run it and approve the
   Windows administrator prompt. Your other keyboards and default stay in place.
2. Quick setup starts with **System** and **Simplified**. Choose a light or
   dark theme if you prefer. Settings and suggestions use the same theme.
   Choose **Traditional** to type traditional characters with the same Pinyin.
3. Press **Win + Space**, choose **Rustype 全拼**, type `nihao` and press
   **Space** for 你好.

Windows may show **Unknown publisher** because the installer has no Authenticode
certificate. Updates have a separate signature checked by Rustype Settings.

### Try it

| Type | What happens |
| --- | --- |
| `nih` or `niha` | 你好 appears before you finish typing. |
| `shi` | Common characters come first. Picking 室 repeatedly moves it up. |
| `zhongguo` | Choose 中国 in Simplified or 中國 in Traditional. |
| `hello world` | English passes through when the spelling stops matching Pinyin. Space keeps the letters and inserts a space. |
| `hello`, pause three seconds, then `nih` and Space | You get hello你好. Pausing during Pinyin keeps your unfinished word. |
| `meiguo` or `USA` | The word stays first. Press **2** for 🇺🇸. |

Rustype uses full Pinyin without fuzzy matching. Press **1–5** to pick a
candidate, **Space** or **Enter** to accept the highlighted one, **Page Up**
or **Page Down** to change pages, and **Esc** to cancel. **Tab** jumps to
individual characters in Pinyin and accepts a suggested completion in English.
Use an apostrophe to mark a boundary, as in `xi'an`.

Open **Rustype Settings** from Start to change the accent color, candidate
size, character spacing, output script, English timeout, suggestions and emoji.
The default font and scale follow Windows. Traditional output uses Windows
character conversion and shares your learned rankings. Some characters have
several traditional forms, so check ambiguous names and phrases.

![Quick setup in dark mode](docs/quick.png)

### Privacy and updates

Typing and learning work offline. Your selections stay in
`%LOCALAPPDATA%\Rustype\choices.sqlite3`. Only completed Chinese selections
are learned. Rustype bypasses protected fields when the app or Windows
identifies them.

Open **Updates → Check for updates** or enable **Check daily**. Only the
separate settings app contacts the release host. No typed text is sent.
Rustype verifies the signed manifest and installer hash before asking Windows
to install an update. Compatible engines switch between words, so you can
keep working. A loader change or a restricted app may require reopening it.

Use **Settings → Apps** in Windows to uninstall Rustype. Your preferences
and learned words are kept.

## 简体中文

我在杭州生活，学中文已经十年了。Windows 自带的拼音输入法我用过，其他输入法也试了不少，总有些地方不合我的打字习惯。于是我自己做了 Rustype。

比如「创界」，它可能是你天天要打的品牌名，词库里却没有。第一次输入 `chuangjie` 时，分别选出「创」和「界」，下次再打同样的拼音，Rustype 就会把「创界」排在第一位。

### 安装与使用

1. [下载 RustypeSetup.exe](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)，适用于装有 .NET Framework 4.8 的 x64 版 Windows 10 和 11。运行安装包，根据 Windows 提示授予管理员权限。安装会保留原有键盘和默认输入法。
2. 首次设置默认选择**跟随系统（System）**和**简体（Simplified）**。也可以指定浅色或深色，设置窗口和候选框会一起切换。选择**繁體（Traditional）**后，仍然用全拼输入。
3. 按 **Win + 空格** 切换到 **Rustype 全拼**，输入 `nihao`，按空格即可打出「你好」。

安装包没有 Windows Authenticode 证书，系统可能显示「未知发布者」。Rustype 设置程序会单独验证更新签名。

### 试一试

| 输入 | 效果 |
| --- | --- |
| `nih` 或 `niha` | 拼音还没打完，候选框里就有「你好」。 |
| `shi` | 开始按常用程度排序。如果经常选「室」，它就会往前排。 |
| `zhongguo` | 简体模式显示「中国」，繁体模式显示「中國」。 |
| `hello world` | 拼不成拼音时自动转为英文。空格会保留已输入的字母，并正常插入空格。 |
| 输入 `hello`，停三秒，再打 `nih` 并按空格 | 得到「hello你好」。打拼音时停顿，未完成的拼音会保留。 |
| `meiguo` 或 `USA` | 文字排在首位，按 **2** 可以选 🇺🇸。 |

Rustype 只用全拼，不做模糊匹配。按 **1–5** 选词，按**空格**或**回车**确认当前候选，按 **Page Up / Page Down** 翻页，按 **Esc** 取消。输入拼音时按 **Tab** 跳到单字候选，输入英文时按 **Tab** 补全单词。可以用单引号分隔音节，例如 `xi'an`。

从开始菜单打开 **Rustype Settings**，可以调整主题色、候选字大小和字距，切换简繁体，设置英文自动切换的等待时间、英文补全和表情推荐。默认字体和缩放跟随 Windows。简繁体共用选词记录。繁体输出采用 Windows 的简繁转换，遇到一简对多繁的字，尤其是人名和地名，建议确认一下。

![候选框外观设置](docs/settings.png)

### 隐私与更新

打字和选词学习都能离线使用。Rustype 只学习已经确认的中文选词，记录保存在本机的 `%LOCALAPPDATA%\Rustype\choices.sqlite3`。如果应用或 Windows 将输入框标记为密码框等受保护区域，Rustype 会跳过该输入框。

在 **Updates** 页面点击 **Check for updates** 手动检查更新，也可以开启 **Check daily** 每天检查一次。只有独立的设置程序会连接更新服务器，输入内容不会上传。安装更新前，程序会验证更新签名和安装包哈希值。兼容的输入引擎会在当前词输入完毕后自动切换。加载器变更或应用本身有限制时，可能需要重新打开应用。

可以在 Windows 的「设置 → 应用」中卸载 Rustype，卸载后会保留偏好设置和选词记录。

## Build / 构建

The input engine and Windows TSF loader use Rust. The standalone setup and
settings windows use WPF. Build on x64 Windows with Rust MSVC (x64 and x86),
Visual Studio C++ Build Tools, Windows SDK and .NET Framework 4.8.

输入引擎和 Windows TSF 加载器用 Rust 编写，安装和设置界面使用 WPF。请在 x64 Windows 上安装 Rust MSVC 的 x64 和 x86 目标、Visual Studio C++ 生成工具、Windows SDK 和 .NET Framework 4.8，在项目根目录执行以下命令。

```powershell
cargo test --workspace --locked --release --lib -- --include-ignored
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build.ps1
```

[Release guide / 发布说明](docs/releases.md) · [Latest release / 最新版本](https://github.com/poopsterbate/Rustype/releases/latest)

## Data and licenses / 数据与许可

- Chinese dictionary / 中文词库 — [Rime Ice](https://github.com/iDvel/rime-ice), [GPL-3.0](data/LICENSE)
- English completions / 英文补全 — [FrequencyWords](https://github.com/hermitdave/FrequencyWords), [CC BY-SA 4.0](data/ENGLISH.md)
- Emoji / 表情 — [Rime Ice, Unicode CLDR, Twemoji](data/EMOJI.md)
