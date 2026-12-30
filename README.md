# Rustype 全拼

Rustype is a Windows input method for Simplified Chinese. Type full Pinyin,
pick a word, and Rustype remembers your choices locally.

[**Download Rustype for Windows**](https://github.com/poopsterbate/Rustype/releases/latest/download/RustypeSetup.exe)

Run **RustypeSetup.exe** on x64 Windows 10 or 11 with .NET Framework 4.8.
Approve the Windows administrator prompt to register the 32-bit and 64-bit
input services. Windows can show **Unknown publisher** because this installer
does not have an Authenticode certificate. Your other keyboards and default
stay in place. Press **Win + Space** and choose **Rustype 全拼**.

![Candidates for nihao](docs/nihao.png)

## Settings

Open **Rustype Settings** in Start. Changes apply on the next word.

* **Appearance** follows Windows by default. Choose a light or dark theme,
  a highlight color, text size from 80% to 180%, and Chinese character spacing.
  The input method uses Explorer's icon-title font and monitor scaling.
* **Typing** controls automatic English, its idle timeout, English suggestions
  and emoji. The default timeout is three seconds. Set it to zero to wait for
  a word boundary. A pause leaves committed letters alone and never cancels Pinyin.
* **Updates** checks the public GitHub release. Use **Check for updates** or
  enable **Check daily** for a scheduled check while signed in. When a newer
  release appears, choose **Install update** and approve the Windows prompt.

![Rustype Settings](docs/settings.png)

Remove Rustype from **Settings → Apps → Installed apps**. Your local choices
and preferences are kept.

## Updates and privacy

Typing, predictions and learning run locally. The separate Settings app only
contacts the release host for update checks and downloads. No typing data
is sent. Updates use a signed manifest and SHA-256 installer hash checked
against the publisher key built into Settings. The signature is separate
from Windows Authenticode. Other HTTPS mirrors must carry a release signed
by that same publisher.

Once the loader is in place, you can leave your apps open during routine
updates. Finish your current word and pause briefly. The next engine takes
over automatically. Apps using a pre-loader build need to be reopened once.

The loader stays registered with Windows. It watches a version file under
Program Files using a Windows change notification. A thread-pool callback
loads the matching engine and prepares the dictionary and SQLite queries.
No update file is checked from the typing path. The handoff runs on the
editor thread at idle priority, after outstanding key events, compositions
and text edits have finished. A failed load leaves the current engine in
service. A new session can fall back to the previous compatible release.

Changes to the loader or its interface can still require reopening apps.
On machines that restrict DLL loading or directory notifications, an app
can also need a restart to pick up a new release.

## Typing

| Input | Result |
| --- | --- |
| Type `nih` or `niha` | The first suggestion is normally 你好. Space accepts it. |
| Type `shi` | Candidates start in frequency order. Choosing one repeatedly promotes it. |
| Type `chuangjie` and select 创, then 界 | The next time, 创界 is offered first. |
| Type `hel` or `wor` | The first three suggestions stay Chinese. Press 5 for hello or world. |
| Type `hell` or `worl` | The letters are already in the editor. Use Tab for the first completion or click another. |
| Type `hello world ` | Each Space keeps exactly what you typed and starts a new word. |
| Type `hello`, wait three seconds, type `nih` and press Space | The result is hello你好. |
| Type `meiguo` or `USA` | The word stays first. Press 2 for 🇺🇸 or click the flag. |
| Type `kaixin`, `pingguo` or `aixin` | Choose the word or its matching emoji 😄, 🍎 or ❤️. |

When the word is farther down the list, its emoji can appear directly after
it on the first page. Emoji are never learned as preferred words. Rustype
inserts standard Unicode characters. Their appearance in the document
depends on the receiving app's emoji support.

Pinyin takes priority when the spelling is valid in both languages. Space
and Enter accept the highlighted Chinese candidate. Keys 1 through 5 choose
numbered candidates. Tab jumps to individual characters. Page Up and Page Down
change pages. Use an apostrophe to mark a syllable boundary, as in `xi'an`.
Escape cancels Pinyin or dismisses English suggestions.

Only completed Chinese selections are learned. The local database is at
`%LOCALAPPDATA%\Rustype\choices.sqlite3`. English completions are offline.
Rustype bypasses protected fields when Windows or the app identifies them.

## Building and installing

The engine, candidate window and TSF loader use Rust. The standalone installer
and Settings use WPF and the .NET Framework C# compiler. Build on x64 Windows
with Rust MSVC targets for x64 and x86, Visual Studio C++ Build Tools, the
Windows SDK and .NET Framework 4.8. Run in PowerShell from the project folder.

```powershell
cargo test --workspace --locked --release --lib -- --include-ignored
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\scripts\Build.ps1
.\dist\RustypeSetup.exe
```

Distribute the single installer. The first build packages both loaders
automatically. Add `-Loader` when
deliberately updating the loader itself. The smaller Rustype DLLs in dist
are the COM servers. The RustypeEngine DLLs contain the updatable input
method. Keep all four DLLs and the remaining package files together.
**dist\Uninstall.cmd** removes the keyboard and keeps learned choices.
See [release instructions](docs/releases.md) for signing and verification.

For an isolated live-update test, build the debug engine with
`cargo build --locked --lib` and run
`cargo run --locked --example verify -- --reload` after installation.
The test uses a private RichEdit, temporary history and two local engine
versions. It leaves the installed release pointer alone.

## Platform boundary

The Rust library exposes the Pinyin and English engine, ranking, SQLite
history and emoji suggestions independently of Windows. The TSF loader,
edit sessions, keyboard integration and candidate window are Windows-specific.
A macOS app would need an InputMethodKit adapter and a native candidate
window. No macOS application bundle is included.

The Chinese dictionary comes from [Rime Ice](https://github.com/iDvel/rime-ice)
under [GPL-3.0](data/LICENSE). English completions use
[FrequencyWords](https://github.com/hermitdave/FrequencyWords) under
[CC BY-SA 4.0](data/ENGLISH.md).
The [emoji data and artwork](data/EMOJI.md) use Rime Ice, Unicode CLDR and
Twemoji. The color graphics are licensed under CC BY 4.0.
