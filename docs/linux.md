# Rustype for Linux / Linux 版全拼

[Download Rustype-Linux.deb](https://github.com/poopsterbate/Rustype/releases/latest/download/Rustype-Linux.deb) · [中文说明](#中文说明)

## Install and select Rustype

The first package targets x86-64 Debian and Ubuntu desktops with glibc 2.35 or newer and **IBus**. IBus controls the candidate panel, fonts and theme. Desktops using Fcitx 5 need an IBus session to use this version. Installation keeps your existing input sources.

1. Download the `.deb`. In the download folder run `sudo apt install ./Rustype-Linux.deb`. APT installs IBus, OpenCC and other required libraries.
2. Open your desktop's keyboard settings. Add **Chinese → Rustype** under **Input Sources**. With the standalone IBus panel, run `ibus-setup` and add Rustype under **Input Method**. If the new engine isn't listed, save your work, sign out and sign in once.
3. Select Rustype. Type `nih` in an editor and press **Space** for 你好. Use `rustype-ibus --version` to see the installed engine version.

## Controls

| Keys | Action |
| --- | --- |
| Shift by itself | Switch between Chinese and English. Automatic English ends on Space or after three seconds by default. |
| 1–5, click or Space | Choose a candidate or accept the highlighted one. |
| Arrow keys, Page Up / Page Down, − / = | Move the highlight or change pages. |
| Tab | Jump to single characters in Pinyin or accept the first English suggestion. |
| Enter / Esc | Keep the literal spelling or cancel the composition. |
| F2 | Look up the highlighted choice and cycle through meanings. |
| Ctrl + Shift + P / D / F | Pin, lower or forget a fully typed Chinese choice. |

Use the **IBus input menu** to choose Traditional Chinese, automatic English, English suggestions, emoji, translation on pause and language notices. Simplified Chinese is the default. Linux uses this menu and the commands below in place of the Windows and Mac Settings app.

## Personal dictionary and language packs

Export to a new file as your normal user. Word imports merge into your dictionary. Settings imports replace supported preferences. Switch away and back to Rustype to reload preferences. Personal backups are readable text.

```sh
rustype-ibus --export-words my-words.rtwords
rustype-ibus --export-settings my-settings.rtprefs
rustype-ibus --import-words my-words.rtwords
rustype-ibus --import-settings my-settings.rtprefs
```

For optional [language packs](../CONTRIBUTING.md), place a trusted file named with its two-letter ID, for example `xx.rtlang`, in `~/.local/share/rustype/languages/`. Start a new IBus session and enable the pack from the input menu. Linux reads local packs. The standard XDG data and configuration directories are respected. See [Privacy](../PRIVACY.md) for paths and network use.

## Updates and removal

The installer enables a system-wide timer on systemd desktops. A separate process checks the official GitHub release about every 15 minutes. It checks the signed version, size, SHA-256 digest, package name and architecture before installing. Compatible engines switch in the existing IBus process after you finish your word. A change to the host itself can require a new IBus session.

| Operation | Command |
| --- | --- |
| Check status | `systemctl status rustype-update.timer` |
| Check now | `sudo systemctl start rustype-update.service` |
| Turn off automatic updates | `sudo systemctl disable --now rustype-update.timer` |
| Turn on automatic updates | `sudo systemctl enable --now rustype-update.timer` |

Without systemd, install the newest package manually with APT. To uninstall, select another keyboard, remove Rustype from your input sources and uninstall the `rustype-ibus` package in your software manager. Your personal words and preferences stay on disk.

## 中文说明

适用于使用 IBus 的 x86-64 Debian 和 Ubuntu 桌面，要求 glibc 2.35 或更高版本。首版使用系统候选框、字体和主题。当前不包含 Fcitx 5 插件。

1. 下载上方的 `.deb` 文件，在下载目录打开终端，执行 `sudo apt install ./Rustype-Linux.deb`。系统会安装所需依赖。
2. 在系统键盘设置的「输入源」里添加「中文 → Rustype」，或运行 `ibus-setup`，在「输入法」中添加。若列表中暂未出现，请保存工作后注销并重新登录一次。
3. 切换到 Rustype，输入 `nih` 后按空格即可上屏「你好」。轻按 Shift 切换中英文，用 1–5 选词，方向键移动高亮，Page Up 和 Page Down 翻页。Tab 可跳到单字或接受英文纠错。回车保留原拼写，Esc 取消输入，F2 切换释义。Ctrl + Shift + P、D、F 分别用于置顶、降权和忘记完整拼写下的选词。

在 IBus 输入法菜单中切换简繁、自动英文、英文候选、表情、停顿翻译及语言提示。默认简体。上面的四条备份命令分别用于导出词库、导出设置、合并词库和导入设置。语言包按两位语言代码命名，放到 `~/.local/share/rustype/languages/` 后在新的 IBus 会话中启用。

使用 systemd 的系统默认每 15 分钟检查一次 GitHub 发布页，验证签名及安装包后自动更新。兼容的引擎会等当前词输入完成后在原进程内切换。上表列出了查看状态、立即检查、关闭和开启自动更新的命令。没有 systemd 时请用 APT 手动安装新版。

卸载前切换到其他键盘并从输入源移除 Rustype，再用软件管理器卸载 `rustype-ibus` 软件包。个人词库和设置会保留。
