# Privacy / 隐私

Applies to official Windows and macOS builds from 1.4.0 and Linux builds from 1.4.2. Updated 2026-12-31.

**Rustype does not send your keystrokes, text, selected words, translations or personal dictionary to us.** Typing and word lookup work offline. Rustype has no account, advertising, usage analytics or crash upload service.

## What stays on your device

- Suggestions, spelling, emoji, Pinyin and translations run locally. The engine skips fields the host identifies as protected. Applications control how they mark fields. Text you commit goes to the application you are using.
- From 1.4.2, each active typing engine can reuse up to 41 KiB of recent Chinese suggestion pages in memory, including learned candidates and pronunciation hints. The lookup key is a randomized fingerprint. This cache is never written to disk and resets on the next eligible lookup after a minute of inactivity or when the engine closes. Local change notifications carry no words or keystrokes.
- To rank candidates, Rustype stores confirmed Chinese selections, their Pinyin, syllable boundaries, usage counts, pinned or lowered rankings and relative order. It does not keep a transcript of everything you type. A learned word can still contain a name or other sensitive information.
- Windows keeps the database in `%LOCALAPPDATA%\Rustype\choices.sqlite3` and preferences under `HKEY_CURRENT_USER\Software\Rustype`. macOS uses `~/Library/Application Support/Rustype/choices.sqlite3` and the preferences domain `io.github.poopsterbate.Rustype`. System keyboard choices and accessibility settings belong to your OS.
- Linux stores learning data in `$XDG_DATA_HOME/rustype/choices.sqlite3` and settings in `$XDG_CONFIG_HOME/rustype/settings.rtprefs`. Defaults are `~/.local/share` and `~/.config`. Optional language packs are local files in the `languages` subdirectory beside the database. Linux imports and exports use the [command line](docs/linux.md).
- Uninstalling keeps your personal dictionary and preferences for reuse. To erase the learned data, quit Rustype and any apps using it or sign out first. Remove only the Rustype database and its `-wal` and `-shm` sidecars from your account. Remove any personal exports separately.
- **Settings → Backup** writes readable files only when you request it. A folder synced by OneDrive, iCloud or another service may copy them elsewhere. Use a private local folder. Never attach a real backup to a public issue.

## When Rustype connects

Automatic updates are on by default. The updater normally checks GitHub Releases every 15 minutes and downloads a package when a newer signed update is available. GitHub and its download providers receive ordinary connection information such as your IP address, the requested file, time and client headers. The Windows updater identifies its Rustype version. Manual Windows checks can use a server you choose. No typing history is included in these requests.

**Optional language packs** use a separate download when you submit a public GitHub repository in Settings. GitHub receives the requested repository and ordinary connection details. Rustype stores the data file under `Languages` beside your database until you remove it. Packs can supply suggestions, translations and Settings text. Only add packs from publishers you trust. Their data cannot run scripts or read your typing history. Rustype does not automatically fetch pack updates.

On Linux the system-wide updater runs separately from IBus. Disable it with `sudo systemctl disable --now rustype-update.timer`. On Windows and Mac use **Settings → Updates**. A manual check still uses the network. Project and help links open external sites in your browser. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement). A fork or a third-party build can behave differently.

## 简体中文

适用于 1.4.0 起的 Windows 和 macOS 官方版本以及 1.4.2 起的 Linux 官方版本。更新日期为 2026 年 12 月 31 日。

**Rustype 不会向我们发送按键、输入内容、选词、翻译或个人词库。** 拼音、候选词、纠错、表情和查词均在本机完成。无需账号，没有广告、使用统计或崩溃报告上传。Rustype 会跳过应用标记为受保护的输入框。输入框的标记由应用决定，上屏的文字交给当前应用处理。

从 1.4.2 起，每个正在使用的输入引擎可在内存中暂存最多 41 KiB 的中文候选页，可能包含已学词语和读音提示。引擎通过随机化的指纹查找候选页。此缓存不会写入磁盘，停止查询一分钟后再次查询时清空，关闭引擎时释放。本机的词库变更通知不含词语或按键内容。

为了调整排序，Rustype 会保存已确认的中文选词、拼音、音节分界、使用次数、置顶或降权信息和先后顺序。不会记录完整的输入过程，但学到的词可能包含姓名等私人信息。数据库路径和偏好设置位置见上文。卸载会保留个人词库和设置。如要清除选词记录，请先退出使用 Rustype 的应用及输入法，或注销账户，再删除个人目录中的 `choices.sqlite3` 及其同名 `-wal`、`-shm` 文件。另行删除你保存的备份。

Linux 默认将个人词库保存在 `~/.local/share/rustype/choices.sqlite3`，设置保存在 `~/.config/rustype/settings.rtprefs`，可通过 XDG 环境变量指定目录。语言包由用户放到词库旁的 `languages` 子目录，导入导出使用[命令行](docs/linux.md)。系统更新服务独立于输入法运行，执行 `sudo systemctl disable --now rustype-update.timer` 可为整台电脑关闭自动更新。

Windows 和 Mac 的「设置 → 备份」只在你主动导出时写入明文文件。请保存在私人文件夹中。云盘或系统同步服务可能会复制这些文件。请勿把真实备份上传到公开的问题报告中。

自动更新默认开启，通常每 15 分钟访问一次 GitHub Releases，发现有签名的新版本时下载安装包。下载服务可见 IP 地址、请求时间、文件名和客户端请求头等连接信息。Windows 更新器会标明 Rustype 版本。Windows 手动检查可访问你指定的服务器。更新请求不包含输入记录。

通过「设置 → 语言包」提交公开仓库地址时，Rustype 会从 GitHub 下载所选语言包。GitHub 可见请求的仓库和常规连接信息。文件保存在词库旁的 `Languages` 文件夹中，直到你手动移除。语言包可提供候选词、释义及设置界面文本，请只添加可信来源。语言包无法执行脚本或读取个人词库，不会自动更新。

可在「设置 → 更新」关闭自动检查。手动检查仍需联网。项目和帮助链接会在浏览器中打开外部网站。请参阅 [GitHub 隐私声明](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement)。第三方分支或自行构建的版本可能有所不同。
