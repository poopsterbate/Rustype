# Rustype · User guide / 使用指南

[← Rustype](../README.md) · [Benchmarks / 性能实测](benchmark.md) · [Privacy / 隐私](../PRIVACY.md) · [Build / 构建](#build--构建) · [Licenses / 数据与许可](#data-and-licenses--数据与许可)

| | Install / 安装 | Typing / 输入 | Settings / 设置 |
| --- | --- | --- | --- |
| [English](#english) | [Windows](#windows) · [Mac](#macos) · [Linux](linux.md) | [Switch](#switch-between-chinese-and-english) · [Definitions](#learn-as-you-type) · [Examples](#try-it) | [Packs & backups](#languages-and-backups) · [Defaults](#fresh-install-defaults) · [Updates](#privacy-and-updates) |
| [简体中文](#简体中文) | [Windows](#windows-安装) · [Mac](#macos-安装) · [Linux](linux.md#中文说明) | [中英切换](#中英文切换) · [释义](#边打字边学读音和词义) · [示例](#试一试) | [语言包与备份](#多语言输入与备份) · [默认设置](#首次安装的默认设置) · [更新](#隐私与更新) |

## English

I live in Hangzhou and I’ve been learning Chinese for ten years. I’ve tried the
Pinyin keyboard built into Windows and plenty of other input methods. None of
them quite worked the way I wanted, so I made Rustype.

**Using Linux?** See the [IBus guide](linux.md) for installation, the native input menu, packs, backups and updates. The Settings screenshots below show Windows and Mac.

On Windows and Mac, the installer and Settings follow the system language. You can choose **English**,
**简体中文** or **繁體中文** in **Appearance → Language**. This is independent of
the characters you type. Simplified Chinese is the default output.

### Sentence suggestions and personal ranking

Type a whole phrase in Pinyin. The shared Rust engine scores adjacent words locally and keeps several plausible readings. The first page still offers shorter words so you can build your own phrase. Rustype remembers your selections on this device.

While a Chinese candidate is highlighted, hold **Ctrl + Shift** (Control + Shift on Mac) and press **P** to pin it, **D** to move it down or **F** to forget its learned ranking. The command applies to the current spelling. Built-in entries can appear again after forgetting. Complete a prediction's spelling first. Personal dictionary backups include manual rankings.

### Languages and backups

[Linux instructions](linux.md#personal-dictionary-and-language-packs) · [Windows and Mac example pack](https://github.com/poopsterbate/Rustype-Turkish)

Chinese and English are built in. To add a language, open **Settings → Language packs**, paste a trusted pack’s public GitHub repository link, choose **Add from GitHub**, verify the source and confirm. Only install packs from authors you trust. A pack may translate Settings as well as suggest words.

Use **Typing** to enable packs together or separately. Use **Appearance → Language** to choose an interface. Shift on Windows or Caps Lock on Mac switches between Pinyin and combined Latin suggestions. Valid Pinyin takes priority. Use Latin mode for ambiguous spellings.

Remove packs in **Language packs**. To replace an existing pack, remove it and add the new release. Reopen an editor if it still uses an earlier copy. App updates and personal backups do not download pack files. [Publish your own pack](../CONTRIBUTING.md).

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
| ![Import or export words and settings](backup.png) | ![Install a pack from a GitHub repository](packs.png) |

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

![Windows typing settings](switch-en.png)

</details>

### Windows

Rustype supports **x64 Windows 10 (version 1607 or newer) and Windows 11**.
[Earlier Windows versions](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi) lack APIs that the input method requires.
Setup, keyboard registration and the desktop utilities run as native Windows applications. Optional GitHub pack downloads use the system copy of curl. No separate DirectX,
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

**Other Chinese keyboards** appears after Translations when Windows lists other Chinese input methods or keyboard layouts. It includes Microsoft Pinyin and third-party keyboards across all Chinese regions, including Taiwan and Hong Kong. Choose **Done** to keep everything. To remove keyboards from the input menu, first select Rustype. Choose **Remove** on one row, or **Remove all other keyboards** to review the list across all regions and confirm once. The apps and languages stay installed. Use **Add back** on a removed row during setup, or use Windows language settings later. Reopen **Rustype Settings → About → Quick setup** at any time.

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
3. Open the package in the account that will use Rustype. If the keyboard
   is missing, Rustype opens **Keyboard Settings** before Quick setup.
   Click **Add Rustype** and choose **Allow** if macOS asks. If there is
   no permission dialog, click **Edit** next to Input Sources, click **+**,
   search for **Rustype**, select **Rustype 全拼** and click **Add**.
4. Once Rustype is enabled, if Apple Pinyin is present, choose **Keep both**
   or **Remove Apple Pinyin** before Quick setup. Removal only affects
   Pinyin – Simplified in this account. You can add it back in Keyboard Settings.
   When Quick setup opens, try `nihao` and
   **Space** for **你好**. If the guide is still visible, click **Check again**.
   To retry after cancelling, open **Rustype Settings → About → Quick setup**.
5. **After an automatic update**, Rustype checks the signed-in user's
   enabled keyboards. If Rustype is missing, it asks once per version
   whether to add it. If it is already enabled, no prompt appears.
6. **Reinstalling?** Run the package without uninstalling. If Rustype is
   already enabled, you can keep using your current keyboard.
7. **Other Pinyin keyboards** only appears for additional Pinyin keyboards.
   Use **Remove** or **Add back** for those keyboards. Wubi stays available.

If the menu bar still shows a black Rustype symbol after an automatic
update, open **Rustype Settings**. Once per account, Rustype asks macOS
to reload its input menu helper to show the color icon. The menu may
briefly disappear. You can keep Apple Pinyin enabled.

Mac Settings uses the same sidebar as Windows. Select **Appearance** to
preview candidate size, spacing and accent color. Click **RGB** to use
the Mac color picker. **Restore defaults** resets appearance and typing
without clearing learned words or changing your update preference.

<details>
<summary>See Mac Settings in light and dark mode</summary>

| Light · 简体中文 | Dark · English |
| --- | --- |
| ![Mac Settings in light mode](mac-light.png) | ![Mac Settings in dark mode](mac-dark.png) |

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

**Uninstall on Mac** — Finish typing and open **Rustype Settings → About →
Uninstall**. During Quick setup, use **Uninstall Rustype** in the app menu.
If Apple Pinyin is missing, you can select **Restore Apple Pinyin for this account**.
It is unchecked by default and takes effect only after successful removal.
Confirm and approve the macOS administrator prompt. This removes the apps and
updater for everyone on the Mac. Your learned words and personal settings stay
on the Mac. If prompted, switch to ABC and try again. You can also restore
Apple Pinyin in [Keyboard Settings](https://support.apple.com/en-mo/guide/mac-help/-mchlp1406/mac).
If an app still shows the old menu entry, reopen that app.

### Linux

Download [Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb). Run `sudo apt install ./Rustype-Linux.deb` in its folder, then add **Chinese → Rustype** under Input Sources or in `ibus-setup`. Press **Shift** to switch languages and **F2** to cycle through definitions. The package enables signed automatic updates on systemd desktops. [Linux controls, updates and removal](linux.md)

### Learn as you type

![Typing nihao in the Windows candidate window](nihao.png)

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

![First meaning of 摸鱼, slack off at work](moyu.png)
![Second meaning of 摸鱼, catch fish by hand](moyu-next.png)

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

![Quick setup in dark mode](quick.png)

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
If Microsoft Pinyin is missing, turn on **Add Microsoft Pinyin back** to
restore it for this Windows account after a successful uninstall. This is off
by default. Canceling leaves your keyboards unchanged.
If Rustype is selected, setup tries to return to Microsoft Pinyin when
it is already enabled. Windows removes any cached copies it is still using
on its next restart.

After removal, **Finish** is selected by default. Press Enter, press Esc
or close the window to leave Explorer running. If Microsoft Pinyin or
another keyboard stops showing suggestions, you can choose **Restart Explorer**.
Let file transfers finish first. The taskbar briefly disappears and folder
windows may close. This does not restart the PC.

## 简体中文

**Linux 用户**请查阅 [IBus 使用指南](linux.md#中文说明)。Linux 使用系统输入法菜单，以下设置窗口截图来自 Windows 和 Mac。

我在杭州生活，学中文已经十年了。Windows 自带的拼音输入法我用过，其他输入法也试了不少，总有些地方不合我的打字习惯。于是我自己做了 Rustype。

安装程序和设置界面默认跟随系统语言。可以在「外观 → 界面语言」中选择 **English、简体中文、繁體中文**。界面语言和输入的简繁体可以分别设置，默认输出简体中文。

### 整句候选与个人排序

直接输入完整拼音。三个平台共用 Rust 引擎，根据相邻词语在本机计算多种可能的组合。也可以选择较短的词，逐步组成新词。输入法会在本机记住你的选择。

选中中文候选词时，按住 **Ctrl + Shift**（Mac 用 Control + Shift），按 **P** 置顶、**D** 降权或 **F** 忘记当前拼音下的学习记录。忘记后内置词条仍可能出现。请先补全预测词的拼音。个人词库备份包含手动排序。

### 多语言输入与备份

[Linux 操作说明](linux.md#中文说明) · [Windows 和 Mac 语言包示例](https://github.com/poopsterbate/Rustype-Turkish)

内置中文和英文。打开「设置 → 语言包」，粘贴公开的 GitHub 仓库链接，选择「从 GitHub 添加」，核对来源后确认。语言包还可以提供设置界面翻译，请只安装可信作者发布的语言包。

在「输入」中分别开关各语言包，在「外观 → 界面语言」选择界面。Windows 按 Shift、Mac 按 Caps Lock 切换拼音和多语言西文输入。拼写重合时优先拼音，可以手动切换。

可在「语言包」中移除。更新词库时，移除后重新添加。若编辑器仍用旧版本，请重新打开编辑器。应用更新和备份不会自动下载语言包。[发布自己的语言包](../CONTRIBUTING.md)。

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

![Windows 输入设置](switch-zh.png)

</details>

### Windows 安装

支持 **x64 版 Windows 10（1607 或更高版本）和 Windows 11**。[旧版 Windows 缺少必要的系统接口](https://learn.microsoft.com/zh-cn/windows/win32/api/winuser/nf-winuser-systemparametersinfofordpi)，安装运行库也无法兼容。安装、输入法注册和桌面工具均使用原生 Windows 程序。可选的 GitHub 语言包下载使用系统自带的 curl。无需另装 DirectX、Visual C++ 运行库、Rust 或 SQLite。

1. [下载 Rustype Windows 版](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)，运行 `RustypeSetup.exe`，点击「安装」，按提示授予管理员权限。
2. 安装完成后，同一窗口会进入快速设置。首次安装会尝试切换到 Rustype。在试打框输入 `nihao`，按空格即可打出「你好」。如果没有切换，请按 **Win + 空格** 选择 **Rustype 全拼**。安装不会更改 Windows 默认输入法，后台更新也不会切换键盘。
3. 设置外观、输入和翻译。默认跟随系统语言、主题和强调色，使用简体中文，开启单词级自动英文、即时英文建议和表情推荐。繁体也可以用全拼输入。

Windows 检测到其他中文键盘或输入法时，会在「翻译」后显示**「其他中文输入法」**，列出包括台湾和香港在内的所有中文地区的键盘、微软拼音和第三方输入法。点击「完成」即可全部保留。若要移除，请先切换到 Rustype。可点击对应行的「移除」，也可点击「移除其他所有中文输入法」，核对各地区的列表后一次确认。此操作仅从输入法列表中移除键盘，语言和应用仍会保留。向导中可点击「重新添加」撤销，之后也可在 Windows 语言设置中添加。可从「Rustype 设置 → 关于 → 快速设置」重新打开向导。

安装包没有 Windows Authenticode 证书，系统可能显示「未知发布者」。Rustype 设置程序会单独验证更新签名。

### macOS 安装

1. [下载 Rustype macOS 版](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype.pkg)，打开 `Rustype.pkg`。支持搭载 Apple 芯片或 Intel 处理器的 Mac，需要 macOS 13 或更高版本。
2. **若提示「未打开 Rustype.pkg」，且 Apple 无法验证安装包**，点 **完成** 保留文件。此安装包尚无 Apple 开发者 ID 签名，也未经 Apple 公证。确认下载来源可信后，打开 **系统设置 → 隐私与安全性**，向下滚动到 **安全性**，在 `Rustype.pkg` 旁点击 **仍要打开**，再点 **打开**。如果找不到按钮，请先尝试重新打开安装包。如果系统明确提示文件已损坏或包含恶意软件，请停止安装。[Apple 官方说明](https://support.apple.com/zh-cn/102445)
3. 请登录要使用 Rustype 的账户后打开安装包。如果尚未启用 Rustype，会先打开「键盘」设置。点击 **添加 Rustype**，如果 macOS 询问是否允许，请点击 **允许**。若没有弹窗，请点击「输入法」旁的 **编辑**，点击 **+**，搜索 **Rustype**，选择 **Rustype 全拼** 并点击 **添加**。
4. 启用 Rustype 后，如果已启用苹果「简体拼音」，会先询问要**全部保留**还是**移除简体拼音**。移除仅影响当前账户，以后可在「键盘」设置中重新添加。快速设置打开后，输入 `nihao`，按空格试打「你好」。如果仍显示键盘引导窗口，请点击 **重新检查**。取消后可从 **Rustype 设置 → 关于 → 快速设置** 重试。
5. **自动更新后**，Rustype 会检查当前登录账户已启用的输入法。如果缺少 Rustype，每个版本只会询问一次是否添加。已启用时不会弹窗。
6. **重新安装**时，直接打开安装包即可，无需先卸载。如果已启用 Rustype，现有输入法选择会保留。
7. 仅在还有其他拼音输入法时才会显示**其他拼音输入法**步骤，可选择**移除**或**重新添加**这些输入法。五笔会保留。

自动更新后，如果菜单栏仍显示黑色的 Rustype 图标，请打开 **Rustype 设置**。为了显示彩色图标，Rustype 会请求 macOS 重新载入输入法菜单进程，每个账户只执行一次。菜单可能短暂消失。无需移除苹果「简体拼音」。

Mac 版设置与 Windows 版采用相同的侧栏布局。点击「外观」可实时预览候选字大小、字距和主题色。点击 **RGB** 可打开 Mac 系统调色板。「恢复默认设置」可重置外观和输入选项，保留选词记录和更新设置。

<details>
<summary>查看 Mac 版设置的浅色和深色界面</summary>

| 浅色 · 简体中文 | 深色 · English |
| --- | --- |
| ![Mac 版浅色外观设置](mac-light.png) | ![Mac 版深色外观设置](mac-dark.png) |

</details>

Mac 版使用原生 InputMethodKit 和 AppKit。兼容的引擎和词库会在当前词输入完毕后自动切换。从 1.2.12 版起，输入操作和候选框也会自动更新。输入完成、候选框关闭后，停顿两秒即可生效。输入到一半时即使暂停，正在输入的词也会保留。设置窗口本身的更新会在下次打开时生效。

**从 1.2.11 或更早版本升级？** macOS 下次启动 Rustype 时会自动启用这项功能，可以照常使用。如需立即启用，请先完成输入并切换到其他键盘，退出并重新打开「Rustype 设置 → 更新」。如果有「重新加载输入法」按钮，点击它，然后重新选择 Rustype。以后更新输入法主程序时也可以使用这个选项。

**在 Mac 上卸载**时，请先完成输入，再打开 **Rustype 设置 → 关于 → 卸载**。在快速设置中也可从应用菜单选择「卸载 Rustype」。如果缺少苹果「简体拼音」，可以勾选「为当前账户恢复苹果『简体拼音』」。该选项默认关闭，仅在成功卸载后生效。确认并通过 macOS 管理员验证后，将为这台 Mac 上的所有用户移除应用和更新程序，保留个人偏好设置和选词记录。若提示切换输入法，请选择 ABC 后重试。如需恢复之前移除的系统拼音，请在[键盘设置](https://support.apple.com/zh-cn/guide/mac-help/mchlp1406/mac)中将它加回。如果某个应用仍显示旧的菜单项，请重新打开该应用。

### Linux 安装

下载 [Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb)，在下载目录中运行 `sudo apt install ./Rustype-Linux.deb`，在「输入源」或 `ibus-setup` 中添加「中文 → Rustype」。按 Shift 切换中英文，按 F2 切换释义。使用 systemd 的桌面默认开启签名验证和自动更新。[Linux 操作、更新与卸载说明](linux.md#中文说明)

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

![「摸鱼」的网络用法，上班时偷懒](moyu.png)
![「摸鱼」的字面义，徒手抓鱼](moyu-next.png)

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

![候选框外观设置](settings.png)

英文建议默认即时显示。在「输入 → 英文建议延迟」中可以每次调整 50 毫秒，范围为 0 到 1,000 毫秒。设为 0 即可立即显示，不影响停顿后切回拼音的时间。按 Tab 可立即接受建议。已识别的完整单词不会再提示更长的词，例如输入 `icon` 不再提示 `iconic`。表情建议可单独开关。中文候选仍即时显示。新增了部分人名和地名，例如输入 `hangzhoudongzhan` 可选「杭州东站」。

### 隐私与更新

打开「设置 → 关于」可查看隐私政策、项目链接和数据许可。打字、选词学习和翻译都能离线使用。Rustype 只学习已经确认的中文选词，保留拼音和使用情况以调整排序。Windows 版记录保存在 `%LOCALAPPDATA%\Rustype\choices.sqlite3`，Mac 版保存在 `~/Library/Application Support/Rustype/choices.sqlite3`。如果应用或系统将输入框标记为密码框等受保护区域，Rustype 会跳过该输入框。Rustype 不会上传使用统计。检查或下载更新时，GitHub 和手动指定的下载服务器可看到你的 IP 地址。卸载后选词记录会保留。如需清除，先退出所有使用 Rustype 的应用，再删除 `choices.sqlite3` 及其可能存在的 `-wal` 和 `-shm` 文件。

**自动更新默认开启**。电脑处于唤醒状态时，每 15 分钟检查一次 GitHub 官方发布页。Windows 使用安装账户的任务计划程序，在该账户登录时运行。Mac 使用系统级 launchd 任务。发现新版本后，更新程序先验证签名、版本、文件大小和 SHA-256 哈希值，再自动安装。离线时会等到下次检查再尝试。每次检查完成后程序就会退出，不会上传输入内容或学习记录。

可在「Rustype 设置 → 更新」中关闭自动更新或点击「检查更新」。Mac 更改自动更新设置需要管理员授权。Windows 的「手动更新来源」只用于手动检查。兼容的引擎会在当前词输入完毕后切换。若 Windows 加载器或 Mac 输入法主程序发生变化，可能需要重新打开相关应用或重新加载输入法。

可以在 Windows 的「设置 → 应用」中卸载 Rustype。卸载时会通知已打开的应用停用 Rustype，并保留偏好设置和选词记录。如果尚未启用微软拼音，可选择**「重新添加微软拼音」**，卸载成功后会为当前 Windows 账户添加。此选项默认关闭，取消卸载不会更改键盘。如果当前选中 Rustype 且已启用微软拼音，卸载程序会尝试切回微软拼音。Windows 仍在使用的缓存文件会在下次重启时清理。

卸载后默认选中**「完成」**。按回车、按 Esc 或关闭窗口，资源管理器都会继续运行。如果微软拼音或其他输入法的候选框消失，可以选择**「重启资源管理器」**。请先等待文件传输完成。任务栏会短暂消失，文件夹窗口可能会关闭，电脑不会重启。

## Build / 构建

Rust runs the input engine, TSF loader, Windows setup, Settings, maintenance,
signed updates, the macOS input server and candidate panel, and the shared settings controls.
The Windows maintenance helper also handles registration and removal. The Mac apps call AppKit and
InputMethodKit from Rust through objc2. Build on x64 Windows with Rust MSVC (x64 and x86),
Visual Studio 2022 C++ Build Tools and the Windows SDK. Use
`cargo verify --package` to verify the installer without installing or changing keyboards.

输入引擎、Windows 加载器、安装和设置界面、维护工具、签名更新、Mac 输入法服务、候选框及共用控件逻辑用 Rust 编写。Windows 维护工具也负责注册和卸载。Mac 通过 Rust 的 objc2 绑定调用 AppKit 和 InputMethodKit。请在 x64 Windows 上安装 Rust MSVC 的 x64 和 x86 目标、Visual Studio 2022 C++ 生成工具和 Windows SDK，在项目根目录执行以下命令。

```powershell
cargo test --workspace --locked --release --lib -- --include-ignored
cargo windows-build
cargo verify --package
```

On macOS, use Xcode command line tools and Rust stable. The
Rust packaging tool builds both architectures, runs native smoke tests and creates
`dist/Rustype.pkg`.

在 macOS 上安装 Xcode 命令行工具和 Rust 稳定版，运行以下命令构建通用安装包并执行基础测试。

```sh
rustup target add aarch64-apple-darwin x86_64-apple-darwin
MACOSX_DEPLOYMENT_TARGET=13.0 cargo package-mac
```

On x86-64 Ubuntu with stable Rust, build the IBus host, engine and Debian package as follows. / 在 x86-64 Ubuntu 上安装 Rust 稳定版，执行以下命令构建 IBus 输入法和安装包。

```sh
sudo apt install build-essential libibus-1.0-dev libopencc-dev libsqlite3-dev openssl xz-utils
cargo test --locked --release -p rustype --lib --features ibus
cargo package-linux
```

[Release guide / 发布说明](releases.md) · [Latest release / 最新版本](https://github.com/poopsterbate/Rustype/releases/latest)

## Data and licenses / 数据与许可

Original code and original language pack entries are licensed under [GNU GPL version 3 only](../LICENSE). Distributed modifications must follow the GPL, including its corresponding source requirements. [Dependency notices](../NOTICE.txt) · [Privacy](../PRIVACY.md) · [Release source](https://github.com/poopsterbate/Rustype/releases).

Rustype 原创代码和原创语言包词条采用 [GPLv3](../LICENSE)。分发修改版时请遵守该许可证，包括提供相应源代码的要求。第三方数据及图标保留各自的许可。

- Sentence ranking / 整句排序 — [Model attribution, sources and reproduction](../data/CONTEXT.md)
- Chinese dictionary / 中文词库 — [Rime Ice](https://github.com/iDvel/rime-ice), [GPL-3.0](../data/LICENSE)
- Tone marks and offline meanings / 声调与离线释义 — [CC-CEDICT via MDBG](https://www.mdbg.net/chinese/dictionary?page=cc-cedict), [CC BY-SA 4.0 and adaptation notes](../data/ENGLISH.md)
- English completions / 英文补全 — [FrequencyWords](https://github.com/hermitdave/FrequencyWords), [CC BY-SA 4.0](../data/ENGLISH.md)
- Emoji / 表情 — [Rime Ice, Unicode CLDR, Twemoji](../data/EMOJI.md)
