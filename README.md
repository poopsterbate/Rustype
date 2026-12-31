# Rustype 全拼

[![Stable version](https://img.shields.io/github/v/release/poopsterbate/Rustype?label=Download)](https://github.com/poopsterbate/Rustype/releases/latest) [![Shared engine](https://github.com/poopsterbate/Rustype/actions/workflows/engine.yml/badge.svg)](https://github.com/poopsterbate/Rustype/actions/workflows/engine.yml) [![macOS](https://github.com/poopsterbate/Rustype/actions/workflows/macos.yml/badge.svg)](https://github.com/poopsterbate/Rustype/actions/workflows/macos.yml) [![Linux IBus](https://github.com/poopsterbate/Rustype/actions/workflows/linux.yml/badge.svg?branch=main)](https://github.com/poopsterbate/Rustype/actions/workflows/linux.yml) [![License GPLv3](https://img.shields.io/badge/License-GPLv3-blue)](LICENSE)

[English](#english) · [简体中文](#简体中文) · [Privacy / 隐私](PRIVACY.md) · [Contribute / 参与](CONTRIBUTING.md) · [Feedback / 反馈](https://github.com/poopsterbate/Rustype/issues/new/choose)

Type `nih` for **你好**, pause to see **nǐ hǎo**, then compare meanings without leaving your editor. Full Pinyin for Windows, macOS and Linux with Simplified and Traditional Chinese output.

输入 `nih` 就能看到**你好**，停一下看 **nǐ hǎo** 和离线释义。支持 Windows、macOS 和 Linux，可用全拼输入简体或繁体中文。

| Download / 下载 | System / 系统要求 | Saved as / 保存为 |
| --- | --- | --- |
| **[Rustype-Windows.exe](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)** | Windows 10 (1607+) / 11 · x64 | `RustypeSetup.exe` |
| **[Rustype-macOS.pkg](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype.pkg)** | macOS 13+ · Apple silicon / Intel | `Rustype.pkg` |
| **[Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb)** | [Debian / Ubuntu · x86-64 · IBus](docs/linux.md) | `Rustype-Linux.deb` |

**Download one installer for your system.** Rustype handles the `.update` files automatically. You can skip the source code archives.

**只需下载适合你系统的一个安装包。** Rustype 会自动读取 `.update` 文件，无需手动下载更新文件或源码压缩包。

**Mac installer blocked?** Click **Done** to keep the file, then follow the [Mac instructions](#macos).

**Mac 提示「未打开」？** 点 **完成** 保留安装包，按 [Mac 安装说明](#macos-安装) 操作。

### 10.1 µs per key · 3.1 MiB private memory · 23 MB Windows installer

**Rustype 1.4.2** led the four offline engines in our Windows passage test for median speed, private memory and first-choice accuracy. The next fastest engine took **about 57× as long** per key on that test. On repeated inputs, Rustype took **0.4 µs** per key and got **40/40** first choices right. [Measurements and test code](#benchmarks--性能实测)

在 Windows 的 735 段全拼测试中，**Rustype 1.4.2** 在四款离线引擎中响应最快、私有内存占用最低、首选命中率最高。第二快的引擎每键中位耗时约为 Rustype 的 **57 倍**。重复输入时，Rustype 每键中位耗时 **0.4 微秒**，**40 个例子全部首选命中**。[查看数据与复测方法](#benchmarks--性能实测)

![Rustype suggesting 你好 for nihao](docs/nihao.png)

### Try it in a blank document / 打开空白文档试一试

| Keys / 按键 | What to check / 试用内容 |
| --- | --- |
| `nih` → 你好 | Pause to see the tones and meaning / 停顿查看声调和释义 |
| `sjb` or `shenjinbing` → 神经病 | Initials or a missed final g / 首字母简拼或漏打 g |
| `moyu` → 摸鱼 | Compare meanings with the arrows or F2 on Linux / 点击箭头切换词义，Linux 上按 F2 |
| `numbar` → number | In English, press Tab to accept a correction / 英文模式下按 Tab 接受纠错 |
| Ctrl + Shift + P / D / F | Pin, lower or forget the highlighted Chinese choice / 置顶、降权或忘记当前中文候选词 |

**Privacy / 隐私** · No account. Keystrokes, learned words and translations stay local. The updater contacts GitHub by default. [What is stored and how to disable checks](PRIVACY.md). 无需账号。按键、个人词库和翻译留在本机。自动更新默认会连接 GitHub，[查看存储位置和关闭方式](PRIVACY.md)。

## English

I live in Hangzhou and I’ve been learning Chinese for ten years. I’ve tried the
Pinyin keyboard built into Windows and plenty of other input methods. None of
them quite worked the way I wanted, so I made Rustype.

**Using Linux?** See the [IBus guide](docs/linux.md) for installation, the native input menu, packs, backups and updates. The Settings screenshots below show Windows and Mac.

On Windows and Mac, the installer and Settings follow the system language. You can choose **English**,
**简体中文** or **繁體中文** in **Appearance → Language**. This is independent of
the characters you type. Simplified Chinese is the default output.

### Sentence suggestions and personal ranking

Type a whole phrase in Pinyin. The shared Rust engine scores adjacent words locally and keeps several plausible readings. The first page still offers shorter words so you can build your own phrase. Rustype remembers your selections on this device.

While a Chinese candidate is highlighted, hold **Ctrl + Shift** (Control + Shift on Mac) and press **P** to pin it, **D** to move it down or **F** to forget its learned ranking. The command applies to the current spelling. Built-in entries can appear again after forgetting. Complete a prediction's spelling first. Personal dictionary backups include manual rankings.

### Languages and backups

Chinese and English are built in. To add a language, open **Settings → Language packs**, paste a public GitHub repository link, choose **Add from GitHub**, verify the source and confirm. Only install packs from authors you trust. A pack may translate Settings as well as suggest words.

Use **Typing** to enable packs together or separately. Use **Appearance → Language** to choose an interface. Shift on Windows or Caps Lock on Mac switches between Pinyin and combined Latin suggestions. Valid Pinyin takes priority. Use Latin mode for ambiguous spellings.

Remove packs in **Language packs**. To replace an existing pack, remove it and add the new release. Reopen an editor if it still uses an earlier copy. App updates and personal backups do not download pack files. [Publish your own pack](CONTRIBUTING.md).

**Settings → Backup** lets you transfer files between Windows and Mac. Use version 1.4 or newer on both devices to transfer manual rankings.

| File | What import does |
| --- | --- |
| Personal dictionary · `.rtwords` | Merges learned Chinese words with their Pinyin and ranking information. Duplicate counts use the larger value, so reimporting the same file is safe. |
| Preferences · `.rtprefs` | Replaces appearance, interface language, pack choices and shared typing options after confirmation. Your switch key, OS keyboards and update settings stay unchanged. |

These files are plain text. Store them privately. Keep your own copy before importing someone else's settings.

<details>
<summary>Backup and language packs / 备份与语言包</summary>

| Backup | Language packs |
| --- | --- |
| ![Import or export words and settings](docs/backup.png) | ![Install a pack from a GitHub repository](docs/packs.png) |

</details>

### Fresh install defaults

Windows and Mac start with the same typing preferences. Updates keep your settings.

| Setting | Default |
| --- | --- |
| Language, theme and accent | Follow the system |
| Chinese output | Simplified |
| Candidate size and spacing | 100% of the system size, regular spacing |
| Automatic English | One word, with a three-second idle timeout |
| English suggestions and emoji | On, with no suggestion delay |
| Offline translations | On pause, after 700 ms |
| Language notice | On, above the cursor when space allows |
| Automatic updates | On, checked every 15 minutes while awake |
| Switch key | Shift on Windows, Caps Lock on Mac |

### Switch between Chinese and English

Tap **Shift** on Windows or **Caps Lock** on Mac. Tap again to go back.
Holding Shift to capitalize a letter keeps the current language. English
selected with the switch stays on through a pause. Automatic English lasts
one word. A space, punctuation, accepting a suggestion or the three-second
idle timeout returns you to Pinyin. One tap also returns you to Chinese.

On Windows, new installs show a single **R/中** logo with a red diagonal in the keyboard picker. It identifies Rustype and stays the same in both languages. For a live indicator, turn on
**Typing → Show extra 中 / 英 button**. This adds a second button to the
left of the picker. The letter uses your accent on a transparent background,
adjusted for the taskbar theme. **中** means Chinese and **英** means English. Left-click
to switch, right-click to open Settings or bring it forward. Updates keep your
saved preference. With Rustype selected, the button updates in open apps
when you click the switch or its label.

On Windows and Mac, a brief **中文** or **English** notice appears above the
text cursor. If there is no room above, the notice moves to the side.
Start typing to dismiss it immediately. You can also turn it off under
**Typing → Show language on switch**.

If tapping Shift five times brings up Sticky Keys, turn on **Typing → Disable
five-Shift shortcut**. This changes the Windows shortcut for your account
across all apps. Sticky Keys itself keeps its current state. Turn the option
off to restore the shortcut. Installing or resetting Rustype leaves it alone.

In **Rustype Settings → Typing → Switch Chinese / English**, click the
current key, then press the single key you want. **Reset** restores the
platform default. Choose a key you can spare, since tapping it switches
languages while Rustype is active. Some shortcuts are reserved by the
system. If macOS uses Caps Lock to change input sources, choose a different
key in Rustype or change that option in Keyboard settings.

The Windows scrollbar follows your theme and accent. Move the pointer over
the page and scroll, or drag along the right edge.

<details>
<summary>See the Windows typing settings</summary>

![Windows typing settings](docs/switch-en.png)

</details>

### Windows

Rustype supports **x64 Windows 10 (version 1607 or newer) and Windows 11**.
[Earlier Windows versions](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi) lack APIs that the input method requires.
Setup and Settings need [.NET Framework 4.8 or later](https://learn.microsoft.com/en-us/dotnet/framework/install/versions-and-dependencies).
Windows 10 version 1903 and later and Windows 11 include it. If needed,
install the framework first. Optional GitHub pack downloads use the system copy of curl. No separate DirectX,
Visual C++, Rust or SQLite installation is necessary.

1. [Download Rustype for Windows](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe).
   Run `RustypeSetup.exe`, click **Install** and approve the administrator prompt.
2. Quick setup opens in the same window. A fresh install tries to switch to
   Rustype right away. Type `nihao` in the test box and press **Space** for 你好.
   If necessary, press **Win + Space** and choose **Rustype 全拼**.
   Installing leaves your Windows default unchanged. Background updates never switch keyboards.
3. Choose appearance, typing and translation options. Quick setup follows your
   system language, theme and accent. Defaults include Simplified Chinese,
   one-word automatic English, immediate suggestions and emoji.
   Choose **Traditional** to use the same Pinyin for traditional characters.

Removing another keyboard is optional. Choose **Done** to keep all keyboards. If Windows or macOS finds another Pinyin keyboard, Quick setup shows **Other Pinyin keyboards** after Translations. Choose **Remove** on a specific row and confirm in Rustype. Use **Add back** on that row to undo the change, or restore it later in system settings. Reopen **Rustype Settings → About → Quick setup** at any time.

Windows may show **Unknown publisher** because the installer has no Authenticode
certificate. Updates have a separate signature checked by Rustype Settings.

### macOS

1. [Download Rustype for macOS](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype.pkg) and open `Rustype.pkg`.
   The universal installer supports macOS 13 or newer on Apple silicon and Intel.
2. **If Apple can’t verify the package**, click **Done** to keep the file.
   The package has no Developer ID signature or Apple notarization.
   Only if you trust the download, open **System Settings → Privacy & Security**,
   scroll to **Security**, click **Open Anyway** for `Rustype.pkg` and confirm
   **Open**. If the button is missing, try opening the package again first.
   Stop if macOS says the package is damaged or contains malware.
   [Apple’s guide](https://support.apple.com/en-us/102445)
3. Finish installing. If Quick setup does not appear, open **Applications →
   Rustype Settings**. It tries to select Rustype on first setup. Type `nihao`
   in the test box and press **Space**. You can keep all other keyboards.
4. If Rustype is inactive, click **Open Keyboard Settings**. In **Keyboard →
   Text Input → Edit → +**, add **Rustype 全拼** under **Chinese, Simplified**
   and select it in the input menu. If missing, sign out and back in once.

Mac Settings uses the same sidebar as Windows. Select **Appearance** to
preview candidate size, spacing and accent color. Click **RGB** to use
the Mac color picker. **Restore defaults** resets appearance and typing
without clearing learned words or changing your update preference.

<details>
<summary>See Mac Settings in light and dark mode</summary>

| Light · 简体中文 | Dark · English |
| --- | --- |
| ![Mac Settings in light mode](docs/mac-light.png) | ![Mac Settings in dark mode](docs/mac-dark.png) |

</details>

The Mac input method uses InputMethodKit and AppKit. Compatible engine and
dictionary updates take effect between words. Starting with the 1.2.12
input method, the typing controls and candidate window also refresh
automatically. Rustype waits for a two-second pause with no unfinished
word or open suggestions. Pausing halfway through a word keeps it intact.
Reopen Settings to see changes to the Settings window itself.

**Upgrading from 1.2.11 or earlier?** The new automatic refresh starts when
macOS next launches Rustype. You can keep working. To start it immediately,
finish typing, select another keyboard and reopen **Rustype Settings →
Updates**. Click **Reload input method** if shown, then select Rustype again.
This option also remains available for changes to the input method host.

**Before removing Rustype on Mac**, switch to Apple Pinyin and try `nihao` + Space. If you removed Apple Pinyin during setup, [add it back in Keyboard Settings](https://support.apple.com/en-mo/guide/mac-help/-mchlp1406/mac) under Chinese, Simplified. Removing Rustype does not automatically re-enable a keyboard you disabled.

To uninstall on Mac, turn off automatic updates and remove Rustype in Keyboard
settings. After signing out and back in, remove the two apps from
`/Library/Input Methods` and `/Applications`, plus the updater folder
`/Library/Application Support/Rustype` and its schedule
`/Library/LaunchDaemons/io.github.poopsterbate.Rustype.Updater.plist`. The
schedule stops loading at the next startup. The updater exits without checking
for releases if either app is missing.

### Linux

Download [Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb). Run `sudo apt install ./Rustype-Linux.deb` in its folder, then add **Chinese → Rustype** under Input Sources or in `ibus-setup`. Press **Shift** to switch languages and **F2** to cycle through definitions. The package enables signed automatic updates on systemd desktops. [Linux controls, updates and removal](docs/linux.md)

### Learn as you type

Type `nihao` and the picker shows **nǐ hǎo** next to what you typed. The
tone marks are a reading aid. Keep typing plain letters. Use **←** or **→**
to highlight another candidate. Initials and spelling repairs show the full
reading too, for example `sjb` → 神经病 · **shén jīng bìng**.

Pause **before pressing Space**. By default, Rustype looks up the
highlighted candidate automatically. You can also hover over another word.

| What to try | After 700 ms |
| --- | --- |
| Type `nihao` for 你好 | nǐ hǎo · hello / hi |
| Type `yinhang` for 银行 | yín háng · bank |
| `number` after typing `numbe` or `numbar` in English | 数字 · shù zì |
| Type the whole word `icon` in English | 图标 · tú biāo |

The meaning appears above the candidates. A complete English word gets a
small translation by itself. Keep typing to dismiss it. Looking up a word
leaves your text unchanged.

In **Settings → Typing → Translations**, choose **On pause**, **Hover only**
or **Off**. The translation delay is adjustable from 100 to 2,000 ms.
Updates keep your saved delays and respect an earlier Off setting.

When the definition has **‹ 1/2 ›** beside it, click **‹** or **›** to
browse meanings. The candidate and the text in your editor stay put. The
keyboard arrows still move between Chinese candidates. Try `bank` in English
for 银行 (bank) and 河岸 (riverbank). In Chinese, try `moyu` for 摸鱼,
which can mean slacking off at work or catching fish. Entries such as
吃瓜, 躺平 and 破防 include informal usage.

![First meaning of 摸鱼, slack off at work](docs/moyu.png)
![Second meaning of 摸鱼, catch fish by hand](docs/moyu-next.png)

The offline dictionary looks up words and phrases. It cannot translate
a whole sentence or choose the right meaning from context. If a definition
is missing, the picker keeps the spelling and available readings visible.

### Try it

| Type | What happens |
| --- | --- |
| `nih` or `niha` | 你好 appears before you finish typing. |
| `sjb`, `nhm`, `wsm` | Try initials for 神经病, 你好吗 and 为什么. The highlighted suggestion shows its full Pinyin. |
| `shenjinbing` | The first suggestion is 神经病 with the spelling `shén jīng bìng`. |
| `wenti` or `bushi` | Keep typing past `went` and `bush` to get 问题 and 不是. |
| `shi` | Common characters come first. Picking 室 repeatedly moves it up. |
| `zhongguo` | Choose 中国 in Simplified or 中國 in Traditional. |
| `nihx`, Backspace, `ao` | The typo stays editable. Space selects 你好 after the correction. |
| `hello world` | Automatic English waits for a recognized word. Space keeps your spelling and inserts a space. |
| In manual English, type `teh` or `hello,world`, then Tab | Accept the suggested `the` or `hello, world`. Space always keeps your original spelling. |
| `numbe` or `numbar`, then Tab | Both suggest `number`. Space keeps exactly what you typed. |
| `hello`, pause three seconds, then `nih` and Space | You get hello你好. Pausing during Pinyin keeps your unfinished word. |
| `meiguo` or `USA` | The word stays first. Press **2** for 🇺🇸. |

Full Pinyin comes first. For common phrases of two to six characters, try
typing one lowercase initial per syllable. Rustype also indexes learned
phrases. If an abbreviation overlaps with Pinyin or English, use the full
spelling. For a missing final `g` in `ang`, `eng` or `ing`, Rustype can
suggest a dictionary phrase and show the corrected syllables. Selecting it
teaches the correct spelling. Other sounds stay distinct.

Press **1–5** to pick a
candidate, **Space** or **Enter** to accept the highlighted one, **Page Up**
or **Page Down** to change pages, and **Esc** to cancel. **Tab** jumps to
individual characters in Pinyin and accepts a suggested completion in English.
Use an apostrophe to mark a boundary, as in `xi'an`. Full Pinyin takes priority
when a word is ambiguous. The offline English dictionary is finite, so use
manual English for names and unusual spellings. Corrections cover common
spelling mistakes, contractions and spacing after punctuation. They only
apply when you select one. English suggestions appear immediately by default.
Use **Typing → English suggestion delay** to set it from 0 to 1,000 ms
in 50 ms steps. Set it to 0 for immediate suggestions. This setting is
independent of the automatic return to Pinyin.
Tab works immediately. A complete word like `icon` skips longer completions
like `iconic`. Emoji matches are controlled separately. Chinese candidates
appear immediately. Try `hangzhoudongzhan` for 杭州东站.

Open **Rustype Settings** from Start or Applications. The highlight follows
the system accent by default. Choose a preset or enter RGB values with
**RGB** on Windows or the native color panel on Mac. You can also adjust
candidate size and spacing, the English timeout, suggestions and emoji.
The default font and scale follow your system. Traditional output uses system
character conversion and shares your learned rankings. Some characters have
several traditional forms, so check ambiguous names and phrases.

![Quick setup in dark mode](docs/quick.png)

### Privacy and updates

Open **Settings → About** for the privacy policy, project link and data licenses.
Typing, learning and translation work offline. To rank candidates, Rustype
stores confirmed Chinese words, Pinyin and usage information in
`%LOCALAPPDATA%\Rustype\choices.sqlite3` on Windows and
`~/Library/Application Support/Rustype/choices.sqlite3` on Mac. Only completed Chinese selections
are learned. Rustype bypasses protected fields when the app or system
identifies them. Rustype sends no usage analytics. GitHub and any manual
download source can see your IP address when checking or downloading updates.
Uninstalling keeps your learned choices. To remove them, quit any apps using
Rustype, then delete `choices.sqlite3` and its `-wal` and `-shm` files if present.

**Automatic updates are on by default.** With the computer awake, a
scheduled check runs every 15 minutes. Windows uses Task Scheduler for
the installing account while signed in. Mac uses a system-wide launchd job.
The updater checks the official GitHub release, verifies the signed version,
size and SHA-256 digest, then installs newer releases in the background.
If offline, it tries again at a later check. No typing or learning data is sent.
The updater exits after each check.

Use **Rustype Settings → Updates** to switch automatic updates off or run
**Check for updates** now. Changing the Mac switch requires administrator
approval. On Windows, the optional **Manual update source** applies only to
manual checks. Compatible engines switch between words. Changes to the
Windows loader or Mac input method host can require reopening the affected
app or reloading the input method.

Use **Settings → Apps** in Windows to uninstall Rustype. Uninstalling
asks open apps to release Rustype and keeps preferences and learned words.
If Rustype is selected, setup tries to return to Microsoft Pinyin when
it is already enabled. Windows removes any cached copies it is still using
on its next restart.

After removal, **Finish** is selected by default. Press Enter, press Esc
or close the window to leave Explorer running. If Microsoft Pinyin or
another keyboard stops showing suggestions, you can choose **Restart Explorer**.
Let file transfers finish first. The taskbar briefly disappears and folder
windows may close. This does not restart the PC.

## 简体中文

**Linux 用户**请查阅 [IBus 使用指南](docs/linux.md#中文说明)。Linux 使用系统输入法菜单，以下设置窗口截图来自 Windows 和 Mac。

我在杭州生活，学中文已经十年了。Windows 自带的拼音输入法我用过，其他输入法也试了不少，总有些地方不合我的打字习惯。于是我自己做了 Rustype。

安装程序和设置界面默认跟随系统语言。可以在「外观 → 界面语言」中选择 **English、简体中文、繁體中文**。界面语言和输入的简繁体可以分别设置，默认输出简体中文。

### 整句候选与个人排序

直接输入完整拼音。两端共用 Rust 引擎，根据相邻词语在本机计算多种可能的组合。也可以选择较短的词，逐步组成新词。输入法会在本机记住你的选择。

选中中文候选词时，按住 **Ctrl + Shift**（Mac 用 Control + Shift），按 **P** 置顶、**D** 降权或 **F** 忘记当前拼音下的学习记录。忘记后内置词条仍可能出现。请先补全预测词的拼音。个人词库备份包含手动排序。

### 多语言输入与备份

内置中文和英文。打开「设置 → 语言包」，粘贴公开的 GitHub 仓库链接，选择「从 GitHub 添加」，核对来源后确认。语言包还可以提供设置界面翻译，请只安装可信作者发布的语言包。

在「输入」中分别开关各语言包，在「外观 → 界面语言」选择界面。Windows 按 Shift、Mac 按 Caps Lock 切换拼音和多语言西文输入。拼写重合时优先拼音，可以手动切换。

可在「语言包」中移除。更新词库时，移除后重新添加。若编辑器仍用旧版本，请重新打开编辑器。应用更新和备份不会自动下载语言包。[发布自己的语言包](CONTRIBUTING.md)。

在「设置 → 备份」中分别导入、导出个人词库和偏好设置，Windows 和 Mac 通用。迁移手动排序时，请确保两端均为 1.4 或更高版本。

- **个人词库**（`.rtwords`）合并词语、拼音和排序信息。相同词条取较高的使用次数，重复导入不会叠加。
- **偏好设置**（`.rtprefs`）确认后替换外观、界面语言、语言包开关和通用输入选项。切换键、系统键盘和更新设置保持不变。

文件为明文，请妥善保管。建议先导出自己的备份再导入其他设置。

### 首次安装的默认设置

Windows 和 Mac 的输入选项默认一致，升级时保留已有设置。

| 设置 | 默认值 |
| --- | --- |
| 界面语言、主题和主题色 | 跟随系统 |
| 中文输出 | 简体 |
| 候选字大小和字距 | 系统字号的 100%，标准字距 |
| 自动切换英文 | 仅当前单词，停顿 3 秒后回到拼音 |
| 英文建议和表情推荐 | 开启，建议立即显示 |
| 离线翻译 | 停顿 700 毫秒后显示 |
| 输入模式提示 | 开启，优先显示在光标上方 |
| 自动更新 | 开启，电脑唤醒时每 15 分钟检查一次 |
| 切换按键 | Windows 用 Shift，Mac 用 Caps Lock |

### 中英文切换

Windows 上轻按 **Shift**，Mac 上按 **Caps Lock**，再按一次就能切回。按住 Shift 输入大写字母时，输入模式保持不变。手动切到英文后，即使停顿也会保持英文。自动英文只持续一个单词，按空格、输入标点、接受建议或停顿三秒后就会回到拼音。

自动识别为英文后，轻按一次切换键即可回到中文。Windows 新安装时默认只显示一个带红色斜线的 **R/中** 系统键盘图标。这个图标表示当前选用了 Rustype，不随中英文模式变化。想随时查看输入模式，可以开启「输入 → 额外显示中 / 英按钮」。系统图标左侧会多出一个透明背景的按钮，中文显示「中」，英文显示「英」。文字颜色跟随所选强调色，并根据任务栏的深浅调整亮度。左键切换语言，右键打开设置或将已打开的设置窗口移到前台。更新会保留已有选择。选中 Rustype 时，点击开关或该行文字即可在已打开的应用中显示或隐藏按钮。

切换语言时，光标上方会短暂显示「中文」或「English」。若上方空间不足，提示会移到光标侧面。继续输入时提示立即消失。可在「输入 → 切换时显示输入模式」中关闭提示。

如果连按五次 Shift 弹出粘滞键提示，可以开启「输入 → 禁用连按五次 Shift 快捷键」。此选项对当前 Windows 账户下的所有应用生效，粘滞键本身的开关状态保持不变。关闭此选项即可恢复快捷键。安装 Rustype 或恢复默认设置都不会改动这个 Windows 选项。

在「Rustype 设置 → 输入 → 中英文切换」中，点击当前按键，再按一下想用的键即可。点击「重置」可恢复默认按键。单独按下这个键会切换语言，建议选择平时不常用的键。部分按键可能被系统占用。如果 macOS 已经用 Caps Lock 切换输入法，可以在 Rustype 里另选按键，也可以在系统的键盘设置中更改该选项。

Windows 设置中的滚动条跟随当前主题和强调色。可以用滚轮或拖动右侧滑块。

<details>
<summary>查看 Windows 版的按键设置界面</summary>

![Windows 输入设置](docs/switch-zh.png)

</details>

### Windows 安装

支持 **x64 版 Windows 10（1607 或更高版本）和 Windows 11**。[旧版 Windows 缺少必要的系统接口](https://learn.microsoft.com/zh-cn/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi)，安装运行库也无法兼容。安装程序和设置需要 [.NET Framework 4.8 或更高版本](https://learn.microsoft.com/zh-cn/dotnet/framework/install/versions-and-dependencies)。Windows 10 1903 及以后的版本和 Windows 11 已自带。如缺少该组件，请先安装。可选的 GitHub 语言包下载使用系统自带的 curl。无需另装 DirectX、Visual C++ 运行库、Rust 或 SQLite。

1. [下载 Rustype Windows 版](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)，运行 `RustypeSetup.exe`，点击「安装」，按提示授予管理员权限。
2. 安装完成后，同一窗口会进入快速设置。首次安装会尝试切换到 Rustype。在试打框输入 `nihao`，按空格即可打出「你好」。如果没有切换，请按 **Win + 空格** 选择 **Rustype 全拼**。安装不会更改 Windows 默认输入法，后台更新也不会切换键盘。
3. 设置外观、输入和翻译。默认跟随系统语言、主题和强调色，使用简体中文，开启单词级自动英文、即时英文建议和表情推荐。繁体也可以用全拼输入。

可以选择保留或移除其他拼音输入法。点击「完成」即可全部保留。Windows 和 macOS 检测到其他拼音输入法时，会在「翻译」之后显示「其他拼音输入法」。点击对应行的「移除」并确认后才会生效。可在该行点击「重新添加」撤销操作，也可稍后在系统键盘设置中添加。可从「Rustype 设置 → 关于 → 快速设置」重新打开向导。

安装包没有 Windows Authenticode 证书，系统可能显示「未知发布者」。Rustype 设置程序会单独验证更新签名。

### macOS 安装

1. [下载 Rustype macOS 版](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype.pkg)，打开 `Rustype.pkg`。支持搭载 Apple 芯片或 Intel 处理器的 Mac，需要 macOS 13 或更高版本。
2. **若提示「未打开 Rustype.pkg」，且 Apple 无法验证安装包**，点 **完成** 保留文件。此安装包尚无 Apple 开发者 ID 签名，也未经 Apple 公证。确认下载来源可信后，打开 **系统设置 → 隐私与安全性**，向下滚动到 **安全性**，在 `Rustype.pkg` 旁点击 **仍要打开**，再点 **打开**。如果找不到按钮，请先尝试重新打开安装包。如果系统明确提示文件已损坏或包含恶意软件，请停止安装。[Apple 官方说明](https://support.apple.com/zh-cn/102445)
3. 完成安装。若未显示快速设置，请打开 **应用程序 → Rustype 设置**。首次设置会尝试切换到 Rustype。在试打框输入 `nihao`，按空格即可试打「你好」。可保留全部其他输入法。
4. 若未切换，请点击「打开键盘设置」，前往「键盘 → 文本输入 → 编辑 → +」，在简体中文下添加 **Rustype 全拼**，再从输入法菜单中选择。若未显示，请注销后重新登录一次。

Mac 版设置与 Windows 版采用相同的侧栏布局。点击「外观」可实时预览候选字大小、字距和主题色。点击 **RGB** 可打开 Mac 系统调色板。「恢复默认设置」可重置外观和输入选项，保留选词记录和更新设置。

<details>
<summary>查看 Mac 版设置的浅色和深色界面</summary>

| 浅色 · 简体中文 | 深色 · English |
| --- | --- |
| ![Mac 版浅色外观设置](docs/mac-light.png) | ![Mac 版深色外观设置](docs/mac-dark.png) |

</details>

Mac 版使用原生 InputMethodKit 和 AppKit。兼容的引擎和词库会在当前词输入完毕后自动切换。从 1.2.12 版起，输入操作和候选框也会自动更新。输入完成、候选框关闭后，停顿两秒即可生效。输入到一半时即使暂停，正在输入的词也会保留。设置窗口本身的更新会在下次打开时生效。

**从 1.2.11 或更早版本升级？** macOS 下次启动 Rustype 时会自动启用这项功能，可以照常使用。如需立即启用，请先完成输入并切换到其他键盘，退出并重新打开「Rustype 设置 → 更新」。如果有「重新加载输入法」按钮，点击它，然后重新选择 Rustype。以后更新输入法主程序时也可以使用这个选项。

卸载前请先切换到系统拼音，输入 `nihao` 并按空格确认可用。如果在快速设置中移除了系统拼音，请先在[键盘设置](https://support.apple.com/zh-cn/guide/mac-help/mchlp1406/mac)中将它加回。卸载 Rustype 不会自动恢复手动移除的键盘。

如需卸载，先关闭自动更新，在键盘设置中移除 Rustype。注销并重新登录后，移除 `/Library/Input Methods/Rustype.app`、`/Applications/Rustype Settings.app`、`/Library/Application Support/Rustype` 和 `/Library/LaunchDaemons/io.github.poopsterbate.Rustype.Updater.plist`。下次开机时系统将不再加载此任务。移除任一应用后，更新程序会直接退出。

### Linux 安装

下载 [Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb)，在下载目录中运行 `sudo apt install ./Rustype-Linux.deb`，在「输入源」或 `ibus-setup` 中添加「中文 → Rustype」。按 Shift 切换中英文，按 F2 切换释义。使用 systemd 的桌面默认开启签名验证和自动更新。[Linux 操作、更新与卸载说明](docs/linux.md#中文说明)

### 边打字，边学读音和词义

输入 `nihao`，候选框会在原拼音旁显示 **nǐ hǎo**。直接输入字母即可，无需输入声调。用 **←** 和 **→** 切换当前候选。简拼和纠错也会显示完整读音，例如 `sjb` → 神经病 · **shén jīng bìng**。

在**按空格之前**停顿片刻，Rustype 默认会自动查询高亮候选词。也可以将鼠标停在其他候选词上查看释义。

| 输入示例 | 默认停顿 700 毫秒后显示 |
| --- | --- |
| 输入 `nihao`，选中「你好」 | nǐ hǎo · hello / hi |
| 输入 `yinhang`，选中「银行」 | yín háng · bank |
| 英文模式输入 `numbe` 或 `numbar` 后出现的 `number` | 数字 · shù zì |
| 英文模式输入完整单词 `icon` | 图标 · tú biāo |

释义显示在候选词上方。已拼写正确的英文单词会单独显示一行翻译。继续输入后释义自动消失，原文保持不变。

打开「设置 → 输入 → 翻译」可选择「停顿时」「仅悬停」或「关」。翻译延迟可在 100 至 2,000 毫秒之间调节。升级时会保留原有延迟设置，先前关闭翻译的用户仍保持关闭。

释义旁出现 **‹ 1/2 ›** 时，点击 **‹** 或 **›** 可切换释义。当前候选和已输入的文字保持不变，键盘方向键仍可切换中文候选。英文模式试试 `bank`，可查看「银行」和「河岸」。中文模式输入 `moyu`，可查看「摸鱼」的网络用法和字面义。「吃瓜」「躺平」「破防」等词也收录了口语或网络用法。

![「摸鱼」的网络用法，上班时偷懒](docs/moyu.png)
![「摸鱼」的字面义，徒手抓鱼](docs/moyu-next.png)

离线词典支持单词和短语查词，暂不支持整句翻译或根据上下文自动判断词义。查不到整词释义时，候选框会保留原拼音和可用读音。

### 试一试

| 输入 | 效果 |
| --- | --- |
| `nih` 或 `niha` | 拼音还没打完，候选框里就有「你好」。 |
| `sjb`、`nhm`、`wsm` | 用首字母输入「神经病」「你好吗」「为什么」，候选框会显示完整拼音。 |
| `shenjinbing` | 首位推荐「神经病」，同时提示正确拼音 `shén jīng bìng`。 |
| `wenti` 或 `bushi` | 输入到 `went` 或 `bush` 时仍可继续输入，得到「问题」或「不是」。 |
| `shi` | 开始按常用程度排序。如果经常选「室」，它就会往前排。 |
| `zhongguo` | 简体模式显示「中国」，繁体模式显示「中國」。 |
| 输入 `nihx`，退格后输入 `ao` | 打错时可以继续改拼音，改好后按空格即可打出「你好」。 |
| `hello world` | 识别出完整英文单词时才切换，空格会保留原文并正常插入空格。 |
| 手动切到英文，输入 `teh` 或 `hello,world` 后按 Tab | 接受建议，得到 `the` 或 `hello, world`。直接按空格则保留原文。 |
| 输入 `numbe` 或 `numbar` 后按 Tab | 两种写法都会推荐 `number`。按空格保留原文。 |
| 输入 `hello`，停三秒，再打 `nih` 并按空格 | 得到「hello你好」。打拼音时停顿，未完成的拼音会保留。 |
| `meiguo` 或 `USA` | 文字排在首位，按 **2** 可以选 🇺🇸。 |

Rustype 优先匹配全拼。二至六字的常用词和学过的词组可以尝试用小写首字母输入。若与全拼或英文冲突，请输入完整拼音。输入 `ang`、`eng`、`ing` 时漏掉一个 `g`，候选框会根据词库提示正确拼音，选中后按正确拼音学习。其他读音仍严格区分。

按 **1–5** 选词，按**空格**或**回车**确认当前候选，按 **Page Up / Page Down** 翻页，按 **Esc** 取消。输入拼音时按 **Tab** 跳到单字候选，输入英文时按 **Tab** 接受建议。可以用单引号分隔音节，例如 `xi'an`。

从开始菜单或「应用程序」打开 **Rustype 设置**。默认主题色跟随系统。可以选择预设颜色，也可以通过 Windows 版的 **RGB** 按钮或 Mac 的系统颜色面板自定义颜色。还可以调整候选字大小、字距、英文自动切换等待时间、英文补全和表情推荐。简繁体共用选词记录。繁体输出采用系统的简繁转换，遇到一简对多繁的字，尤其是人名和地名，建议确认一下。

拼音和英文拼写相同时，全拼优先。离线英文词库有限，遇到人名或生僻词可以手动切换。英文建议包括常见拼写错误、缩写和标点后的空格，选择建议后才会修改原文。

![候选框外观设置](docs/settings.png)

英文建议默认即时显示。在「输入 → 英文建议延迟」中可以每次调整 50 毫秒，范围为 0 到 1,000 毫秒。设为 0 即可立即显示，不影响停顿后切回拼音的时间。按 Tab 可立即接受建议。已识别的完整单词不会再提示更长的词，例如输入 `icon` 不再提示 `iconic`。表情建议可单独开关。中文候选仍即时显示。新增了部分人名和地名，例如输入 `hangzhoudongzhan` 可选「杭州东站」。

### 隐私与更新

打开「设置 → 关于」可查看隐私政策、项目链接和数据许可。打字、选词学习和翻译都能离线使用。Rustype 只学习已经确认的中文选词，保留拼音和使用情况以调整排序。Windows 版记录保存在 `%LOCALAPPDATA%\Rustype\choices.sqlite3`，Mac 版保存在 `~/Library/Application Support/Rustype/choices.sqlite3`。如果应用或系统将输入框标记为密码框等受保护区域，Rustype 会跳过该输入框。Rustype 不会上传使用统计。检查或下载更新时，GitHub 和手动指定的下载服务器可看到你的 IP 地址。卸载后选词记录会保留。如需清除，先退出所有使用 Rustype 的应用，再删除 `choices.sqlite3` 及其可能存在的 `-wal` 和 `-shm` 文件。

**自动更新默认开启**。电脑处于唤醒状态时，每 15 分钟检查一次 GitHub 官方发布页。Windows 使用安装账户的任务计划程序，在该账户登录时运行。Mac 使用系统级 launchd 任务。发现新版本后，更新程序先验证签名、版本、文件大小和 SHA-256 哈希值，再自动安装。离线时会等到下次检查再尝试。每次检查完成后程序就会退出，不会上传输入内容或学习记录。

可在「Rustype 设置 → 更新」中关闭自动更新或点击「检查更新」。Mac 更改自动更新设置需要管理员授权。Windows 的「手动更新来源」只用于手动检查。兼容的引擎会在当前词输入完毕后切换。若 Windows 加载器或 Mac 输入法主程序发生变化，可能需要重新打开相关应用或重新加载输入法。

可以在 Windows 的「设置 → 应用」中卸载 Rustype。卸载时会通知已打开的应用停用 Rustype，并保留偏好设置和选词记录。如果当前选中 Rustype 且已启用微软拼音，卸载程序会尝试切回微软拼音。Windows 仍在使用的缓存文件会在下次重启时清理。

卸载后默认选中**「完成」**。按回车、按 Esc 或关闭窗口，资源管理器都会继续运行。如果微软拼音或其他输入法的候选框消失，可以选择**「重启资源管理器」**。请先等待文件传输完成。任务栏会短暂消失，文件夹窗口可能会关闭，电脑不会重启。

## Benchmarks / 性能实测

**Repeated typing / 重复输入**

We reran Rustype and C, the previous leader, on the same PC. Each run scored the first attempt at 40 everyday inputs, then timed 3,720 keystrokes across eight more passes. The smaller the time, the faster the suggestions.

在同一台电脑上复测 Rustype 和此前最快的 C。每轮先用 40 个日常输入例子统计首选和前五命中，再重复八遍，共计时 3,720 次按键。耗时越短，候选词出现得越快。

| Engine / 引擎 | Median / 中位耗时 | P95 | First / 首选 | Top 5 / 前五 |
| --- | ---: | ---: | ---: | ---: |
| **Rustype 1.4.2** | **0.4 µs** | **0.6 µs** | **40/40** | **40/40** |
| C | 1.0 µs | 1.2 µs | 26/40 | 30/40 |
| Rustype 1.4.1 | 27.4 µs | 69.4 µs | 40/40 | 40/40 |

The repeat test favors caching and excludes learning writes. A separate test accepted and learned every word. Median lookup time fell from **22.7 to 15.3 µs** per key. Saving a choice took **14.2 µs**, up from 13.6 µs.

重复测试受缓存影响，不写入个人词库。另测每次选词都上屏并学习的场景，每键中位耗时从 **22.7 微秒降至 15.3 微秒**，保存选词的耗时从 13.6 微秒增至 **14.2 微秒**。

**735 passages / 735 段全拼**

Each engine processed 16,717 keystrokes per run. A match requires the entire passage, character for character. / 每轮每款引擎处理 16,717 次按键。候选须与原文整段完全一致才算命中。

| Engine / 引擎 | Median / 中位耗时 | P95 | First / 首选 | Top 5 / 前五 | Private / 私有内存 | Resident / 驻留内存 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| **Rustype 1.4.2** | **10.1 µs** | **62.7 µs** | **68.6%** | **85.3%** | **3.1 MiB** | **26.2 MiB** |
| Rustype 1.4.1 | 39.8 µs | 93.9 µs | 68.0% | 81.1% | 3.2 MiB | 25.7 MiB |
| A | 982.9 µs | 2637.7 µs | 56.9% | 66.7% | 27.0 MiB | 179.9 MiB |
| B | 594.9 µs | 1892.9 µs | 66.3% | 66.7% | 36.5 MiB | 195.6 MiB |
| C | 580.5 µs | 3556.0 µs | 41.8% | 51.7% | 10.6 MiB | 26.8 MiB |

Rustype returned the exact passage first **504/735** times. The closest competitor scored **487**. Compared with 1.4.1, the wider search found four more correct first choices and 31 more matches in the first five. On 5,938 additional passages, Rustype led **64.9% to 62.0%**.

Rustype 整段首选命中 **504/735**，第二名为 **487**。与 1.4.1 相比，新版搜索更多组词方案，首选多命中 4 段，前五多命中 31 段。另测 5,938 段文本，首选命中率为 **64.9%**，第二名为 **62.0%**。

Windows engine times exclude drawing, background reranking and Mac performance. We used five alternating trials for both Rustype versions and the repeat comparison with C. The A, B and C passage figures come from the original three trials. Private and resident memory overlap. / 数据仅反映 Windows 离线引擎，不含界面绘制、后台重排及 Mac 性能。两个 Rustype 版本的对比和与 C 的重复输入复测均取五轮交替运行的中位数。A、B、C 的长文数据沿用原始三轮测试。私有内存与驻留内存有重叠，不可相加。

[Method and replay / 复测方法](docs/benchmark.md) · [1.4.2 results / 新版数据](docs/benchmark-142.csv) · [Original comparison / 原始对比](docs/benchmark-runs.csv)

## Contribute / 参与

[Report a bug or suggest a word](https://github.com/poopsterbate/Rustype/issues/new/choose) with a short, invented example and your OS version. [Add another language](CONTRIBUTING.md) by publishing a data-only pack from your own GitHub repository. Please do not upload real dictionary backups.

欢迎用虚构的例子[反馈问题或建议词条](https://github.com/poopsterbate/Rustype/issues/new/choose)。也可以参考[贡献指南](CONTRIBUTING.md)在自己的公开仓库中发布独立语言包。请勿上传真实个人词库。

## Build / 构建

Rust runs the input engine, TSF loader, Windows setup and Settings windows, Mac app entry points and shared settings controls. Windows still uses .NET for maintenance, system dialogs and signed updates. macOS uses AppKit and InputMethodKit through native adapters. Build on x64 Windows with Rust MSVC (x64 and x86),
Visual Studio 2022 C++ Build Tools, Windows SDK and .NET Framework 4.8.
The small native setup launcher checks Windows and .NET before loading
the embedded Windows interface. Use `tests/WindowsPackage.ps1` to verify it
without installing or changing keyboards.

输入引擎、Windows 加载器、安装与设置窗口、Mac 应用入口及共用控件逻辑用 Rust 编写。Windows 维护程序仍使用 .NET，Mac 通过原生适配层调用 AppKit 和 InputMethodKit。原生启动程序在加载界面前检查系统版本和 .NET 环境。请在 x64 Windows 上安装 Rust MSVC 的 x64 和 x86 目标、Visual Studio 2022 C++ 生成工具、Windows SDK 和 .NET Framework 4.8，在项目根目录执行以下命令。

```powershell
cargo test --workspace --locked --release --lib -- --include-ignored
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build.ps1
```

On macOS, use Xcode command line tools, Python 3 and Rust stable. The
script builds both architectures, runs native smoke tests and creates
`dist/Rustype.pkg`.

在 macOS 上安装 Xcode 命令行工具、Python 3 和 Rust 稳定版，运行以下命令构建通用安装包并执行基础测试。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
bash mac/build.sh
```

On x86-64 Ubuntu with stable Rust, build the IBus host, engine and Debian package as follows. / 在 x86-64 Ubuntu 上安装 Rust 稳定版，执行以下命令构建 IBus 输入法和安装包。

```sh
sudo apt install build-essential libibus-1.0-dev libopencc-dev libsqlite3-dev openssl python3 xz-utils
cargo test --locked --release -p rustype --lib --features ibus
bash linux/build.sh
```

[Release guide / 发布说明](docs/releases.md) · [Latest release / 最新版本](https://github.com/poopsterbate/Rustype/releases/latest)

## Data and licenses / 数据与许可

Original code and original language pack entries are licensed under [GNU GPL version 3 only](LICENSE). Distributed modifications must follow the GPL, including its corresponding source requirements. [Dependency notices](NOTICE.txt) · [Privacy](PRIVACY.md) · [Release source](https://github.com/poopsterbate/Rustype/releases).

Rustype 原创代码和原创语言包词条采用 [GPLv3](LICENSE)。分发修改版时请遵守该许可证，包括提供相应源代码的要求。第三方数据及图标保留各自的许可。

- Sentence ranking / 整句排序 — [Model attribution, sources and reproduction](data/CONTEXT.md)
- Chinese dictionary / 中文词库 — [Rime Ice](https://github.com/iDvel/rime-ice), [GPL-3.0](data/LICENSE)
- Tone marks and offline meanings / 声调与离线释义 — [CC-CEDICT via MDBG](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), [CC BY-SA 4.0 and adaptation notes](data/ENGLISH.md)
- English completions / 英文补全 — [FrequencyWords](https://github.com/hermitdave/FrequencyWords), [CC BY-SA 4.0](data/ENGLISH.md)
- Emoji / 表情 — [Rime Ice, Unicode CLDR, Twemoji](data/EMOJI.md)
