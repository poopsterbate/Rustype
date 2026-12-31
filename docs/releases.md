# Publishing Rustype

Release builds include a separate installer and signed update manifest for each platform. GitHub
provides the corresponding source archive for the tag. The private signing
key is never part of the repository, installer or GitHub Actions.

1. Update the package version in Cargo.toml and Cargo.lock. Use a new three-part
   version for each release. Keep the original loader binaries in dist between
   routine builds. Build a replacement loader only for a deliberate loader change.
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
4. Create a GitHub release targeting the verified commit. Attach
   **dist/RustypeSetup.exe**, **dist/Rustype.update**, **dist/Rustype.pkg**
   and **dist/RustypeMac.update**. Keep the filenames unchanged. Make it
   the latest stable release only after all assets are uploaded.
5. Run `.\scripts\Test-Release.ps1 -Published` to verify the public manifest
   against the local installer. Add `-Install` to download, verify and run
   the public installer on the test PC. The offline test without switches
   checks the signature and rejects modified packages and unsafe redirects.
   To check the actual older client's ability to recognize a new release
   without applying it, run
   `.\tests\InstalledUpdate.ps1 -ExpectedVersion 1.2.5` in Windows PowerShell
   with the version you published.

The desktop checks render the installer, alerts and update states under
`artifacts` in all three languages. The navigation test measures 30 page
changes offscreen and checks rapid transitions using the Windows motion
preference. Forced garbage collection is confined to the measurement tool.
The shortcut tests use isolated Rustype preferences and only read the
Windows five-Shift setting.

To compare the typing footprint of two local builds, run
`cargo run --example verify -- --reload --switch --dist <release-directory>`
for each build on the same PC with the same active keyboard. The test
uses a private RichEdit window and a temporary history. Compare private
bytes after mixed input against the sample before activation. Resident
memory also counts shared code and mapped dictionary pages.

Settings resolves a GitHub repository to the
[latest release download URLs](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases).
A mirror can serve both files from one HTTPS folder. The manifest signs the
protocol identifier, version, byte count and SHA-256 digest with RSA-3072 and
SHA-256. Changing the source does not change the embedded public key.
A signature does not replace checking the source of the initial installer.

## Mac builder preview

If the native package still needs verification, publish the Windows pair and
the separate **Rustype-Mac-Builder.zip** developer preview. Keep the Mac
manifest and direct package link off that release until the native build
passes. The preview includes both compiled Rust libraries, input data and
native source. Opening **Install Rustype.command** builds the remaining
components on a Mac with Apple Command Line Tools. It only launches Installer
after verifying the data, smoke tests and package contents.

To prepare this archive from the same checkout, use the two Cargo commands
from `mac/build.sh` with JSON output in `artifacts/mac-aarch64.json` and
`artifacts/mac-x86_64.json`, respectively. Set Rust's `--remap-path-prefix`
for the home and source directories. Run `python3 scripts/MacBuilder.py`.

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
