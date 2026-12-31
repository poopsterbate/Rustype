# Publishing Rustype

Release builds include a separate installer and signed update manifest for each platform. GitHub
provides the corresponding source archive for the tag. The private signing
key is never part of the repository, installer or GitHub Actions.

1. Update the package version in Cargo.toml and Cargo.lock. Use a new three-part
   version for each release. Keep the original loader binaries in dist between
   routine builds. Use `-Loader` for a deliberate loader or picker icon change.
   Both icon builders use the stroke coordinates in `scripts/mark.txt`.
2. On the signing machine, run these commands from Windows PowerShell.

```powershell
.\scripts\Build.ps1 -Sign
.\scripts\Test-Release.ps1
.\tests\WindowsPackage.ps1
.\tests\SingleSettings.ps1
.\scripts\Test-Shortcut.ps1 -Preview -Measure
```

3. Push the release commit. Run **Build macOS installer** on the same
   revision. Confirm both app bundles passed the smoke tests and the
   disposable runner logged a successful live engine migration in the
   same PID. Check the log for the old and new version numbers. Download
   **Rustype-mac** from that run and place **Rustype.pkg** in **dist**.
   Check both embedded executables, permissions, translations and dictionary
   with `python tests/MacPackage.py dist/Rustype.pkg`.
   On the signing machine, use the SHA-256 printed by the build in the run log
   for `.\scripts\Sign-Mac.ps1 -ExpectedSHA256 <digest>`. This produces
   **RustypeMac.update**. The manifest signature authenticates an update
   inside Rustype. Distributing a notarized installer also requires Apple
   Developer ID signing and notarization before calculating this digest.
4. Create a draft targeting the verified commit. Use the
   [download labels below](#release-downloads) and put the two installer links
   at the top of the bilingual notes. Check all four uploaded digests against
   the local files before publishing the draft as the latest stable release.
5. Run `.\scripts\Test-Release.ps1 -Published` to verify the public manifest
   against the local installer. Add `-Install` to download, verify and run
   the public installer on the test PC. The offline test without switches
   checks the signature and rejects modified packages and unsafe redirects.
   To check the actual older client's ability to recognize a new release
   without applying it, run
   `.\tests\InstalledUpdate.ps1 -ExpectedVersion $version` in Windows PowerShell
   with `$version` set to the published version without the leading `v`.

## Release downloads

Keep the four filenames stable. Installed versions request them directly.
GitHub displays the text after `#` as the label. Browsers save the original
filename. Each manual install needs just the installer for its platform.

For packages without Apple notarization, include the manual Mac installation
instructions in English and Chinese above the download links. Include the
Apple support link in each language. Follow with the download table and the two short
instructions from the [README](../README.md). In that table, change
`/releases/latest/download/` to `/releases/download/v<version>/` for the
specific tag so older releases keep pointing to their own installers.
Add the changes in English and Chinese below the table in `artifacts/release-notes.md`. From the verified
commit, use the following PowerShell commands to create the draft.

```powershell
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
$assets = @(
    'dist/RustypeSetup.exe#Rustype-Windows.exe'
    'dist/Rustype.pkg#Rustype-macOS.pkg'
    'dist/Rustype.update#Windows · Auto-update only / 仅供自动更新'
    'dist/RustypeMac.update#macOS · Auto-update only / 仅供自动更新'
)
gh release create "v$version" @assets --draft --target (git rev-parse HEAD) --title "Rustype $version" --notes-file artifacts/release-notes.md
```

## Desktop checks

The desktop checks render the installer and update states under
`artifacts` in English, Simplified Chinese, Traditional Chinese and Turkish. The navigation test measures 40 page
changes offscreen and checks rapid transitions using the Windows motion
preference. Forced garbage collection is confined to the measurement tool.
The shortcut tests use isolated Rustype preferences and only read the
Windows five-Shift setting. The Windows checks also round-trip a sample
dictionary and preferences through the packaged x64 engine. On the
disposable Mac runner, look for the installed-engine check covering
Chinese, English and Turkish and the native backup round trip.

When updating locked dependencies, refresh the dependency notices with
`python scripts/notices.py` after `cargo fetch --locked`. Review the notices
and each language pack's data terms before publishing. Keep the repository
and packaged license texts in sync.

To compare the typing footprint of two local builds, run
`cargo run --example verify -- --reload --switch --delay --translations --meanings --corrections --idle --dist <release-directory>`
for each build on the same PC with the same active keyboard. The test
uses a private RichEdit window and a temporary history. On machines with
no Rustype profile, add `--unregistered` alongside `--reload` to test the
staged DLL directly. This skips only the installed profile check. Compare private
bytes after mixed input against the sample before activation. Resident
memory also counts shared code and mapped dictionary pages.

Settings resolves a GitHub repository to the
[latest release download URLs](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases).
A mirror can serve both files from one HTTPS folder. The manifest signs the
protocol identifier, version, byte count and SHA-256 digest with RSA-3072 and
SHA-256. Changing the source does not change the embedded public key.
A signature does not replace checking the source of the initial installer.

## Automatic updates

Publish the four verified assets together. Both schedulers use the official
release feed. A Windows custom mirror applies to manual checks. A scheduled
check runs every 15 minutes while the machine is available, verifies the
signature and strictly newer version, then checks the package length and
digest before starting setup. Never publish staging releases as Latest.

## Independent builds

A regular build needs no private key. For an independent distribution,
use a separate checkout and change the default release source for your fork.
After a regular build, move the original **desktop/publisher.xml** out of
that checkout. Run `.\scripts\Package.ps1 -InitializePublisher -SettingsOnly`
once from a Windows account with no existing Rustype publisher identity.
Commit only the new public key, then rebuild with `-Sign -Source owner/repo`.
Do not replace the signing identity of an existing channel. Clients already
installed with the previous key would need a trusted manual update.

The publisher stores its private key under **%LOCALAPPDATA%\RustypePublisher**
using Windows current-user DPAPI. Protect this Windows profile and its recovery
material. Copying the protected file alone to another machine is insufficient
for recovery. The signing tool is compiled into the ignored artifacts directory.
