# Publishing Rustype

Release builds include a separate installer and signed update manifest for each platform. GitHub
provides the corresponding source archive for the tag. The private signing
key is never part of the repository, installer or GitHub Actions.
The Windows-only Rust publisher uses the existing account-bound DPAPI key
and checks it against `desktop/publisher.xml` before signing. The release
tests use a disposable key for the signing round trip.

1. Update the version in Cargo.toml, native/Cargo.toml, mac/Cargo.toml and Cargo.lock. Use a new three-part
   version for each release. Keep the original loader binaries in dist between
   routine builds. Use `--loader` for a deliberate loader or picker icon change.
   Both icon builders use the stroke coordinates in `scripts/mark.txt`.
2. On the signing machine, run these commands from Windows PowerShell.

```powershell
cargo windows-build --sign
cargo test --locked --release -p rustype-desktop
cargo test --locked --release -p rustype-desktop --bin rustype-maintenance staged_preferences -- --ignored
cargo verify
cargo verify --package
cargo verify --instances
cargo verify --preview
```

3. Push the release commit. Run **Build macOS installer** on the same
   revision. Confirm both app bundles passed the smoke tests and the
   disposable runner logged a successful live engine migration in the
   same PID. Check the log for the old and new version numbers and two
   successful input menu cycles. Both must commit 你好 in an AppKit text
   view and remove Rustype without dropping existing keyboards. Confirm
   Apple Pinyin removal and restoration both alone and alongside Wubi. The
   AppKit typing test seeds the runner account without a permission sheet.
   Separately exercise Quick setup → Add Rustype → Allow on a Mac.
   Verify that
   the scheduled installer prompts for a missing keyboard and stays silent
   when the keyboard is already enabled. Download
   **Rustype-mac** from that run and place **Rustype.pkg** in **dist**.
   Check the universal apps and installer hook, permissions, translations and dictionary
   with `cargo run --locked -p rustype-tools --bin inspect-mac -- dist/Rustype.pkg`.
   On the signing machine, use the SHA-256 printed by the build in the run log
   for `cargo publisher sign-mac <digest>`. This produces
   **RustypeMac.update**. The manifest signature authenticates an update
   inside Rustype. Distributing a notarized installer also requires Apple
   Developer ID signing and notarization before calculating this digest.
4. Run **Build Linux IBus package** on the same commit. Confirm that the
   isolated Ubuntu installation, signed test upgrade, IBus live reload,
   protected fields, personal dictionary, removal and shared tests pass.
   Download **Rustype-Linux** and place **Rustype-Linux.deb** in **dist**.
   Run `cargo publisher sign-linux <digest>` using the package
   digest printed by the workflow. This produces **RustypeLinux.update**.
   The Linux updater verifies the same publisher identity with a distinct
   platform header. Keep the three-part release version synchronized.
5. Create a draft targeting the verified commit. Use the
   [download labels below](#release-downloads) and put the three installer links
   at the top of the bilingual notes. Check all six uploaded digests against
   the local files before publishing the draft as the latest stable release.
6. Run `cargo verify --published` to verify the public manifest
   against the local installer. Add `--install` to download, verify and run
   the public installer on the test PC. The offline test without switches
   checks the signature and rejects modified packages and unsafe redirects.
   To check the actual older client's ability to recognize a new release
   without applying it, run
   `cargo verify --installed $version` in Windows PowerShell
   with `$version` set to the published version without the leading `v`.
   On 1.5.0 and later, the installed helper validates the published manifest
   and local installer. For older clients the current verifier validates both
   and asks the legacy helper for the available version when present.

## Release downloads

Keep the six filenames stable. Installed versions request them directly.
GitHub displays the text after `#` as the label. Browsers save the original
filename. Each manual install needs just the installer for its platform.

For packages without Apple notarization, include the manual Mac installation
instructions in English and Chinese above the download links. Include the
Apple support link in each language. Use the download table from the
[README](../README.md), with absolute links to the setup guides. Remind readers in
both languages to download just their installer and skip the update files.
In the installer links, change
`/releases/latest/download/` to `/releases/download/v<version>/` for the
specific tag so older releases keep pointing to their own installers.
Add the changes in English and Chinese below the table in `artifacts/release-notes.md`. From the verified
commit, use the following PowerShell commands to create the draft.

```powershell
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
$assets = @(
    'dist/RustypeSetup.exe#Rustype-Windows.exe'
    'dist/Rustype.pkg#Rustype-macOS.pkg'
    'dist/Rustype-Linux.deb#Rustype-Linux.deb'
    'dist/RustypeLinux.update#Linux · Auto-update only / 仅供自动更新'
    'dist/Rustype.update#Windows · Auto-update only / 仅供自动更新'
    'dist/RustypeMac.update#macOS · Auto-update only / 仅供自动更新'
)
gh release create "v$version" @assets --draft --target (git rev-parse HEAD) --title "Rustype $version" --notes-file artifacts/release-notes.md
```

## Desktop checks

The native Windows checks render setup and Settings under `artifacts/native-previews` in both themes and the three built-in languages. A hidden probe draws 42 pages and verifies that subsequent processes reuse the initial window. The removal tests simulate an Explorer restart. The disposable macOS runner exercises the installed engine, a sample external language pack, the backup round trip and a live update.

When updating locked dependencies, refresh the dependency notices with
`cargo run --locked -p rustype-tools --bin notices` after `cargo fetch --locked`. Review the notices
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

Publish the six verified assets together. All three platforms use the official
release feed. A Windows custom mirror applies to manual checks. A scheduled
check runs every 15 minutes while the machine is available, verifies the
signature and strictly newer version, then checks the package length and
digest before starting setup. Never publish staging releases as Latest.

## Independent builds

A regular build needs no private key. For an independent distribution,
use a separate checkout and change the default release source for your fork.
After a regular build, move the original **desktop/publisher.xml** out of
that checkout. Run `cargo publisher init`
once from a Windows account with no existing Rustype publisher identity.
Commit only the new public key, then rebuild with `cargo windows-build --sign --source owner/repo`.
Do not replace the signing identity of an existing channel. Clients already
installed with the previous key would need a trusted manual update.

The publisher stores its private key under **%LOCALAPPDATA%\RustypePublisher**
using Windows current-user DPAPI. Protect this Windows profile and its recovery
material. Copying the protected file alone to another machine is insufficient
for recovery. The signing tool is compiled into the ignored artifacts directory.
