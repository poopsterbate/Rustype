# Publishing Rustype

Release builds include the Windows installer and a signed manifest. GitHub
provides the corresponding source archive for the tag. The private signing
key is never part of the repository, installer or GitHub Actions.

1. Update the package version in Cargo.toml and Cargo.lock. Use a new three-part
   version for each release. Keep the original loader binaries in dist between
   routine builds. Build a replacement loader only for a deliberate loader change.
2. On the signing machine, run these commands from Windows PowerShell.

```powershell
.\scripts\Build.ps1 -Sign
.\scripts\Test-Release.ps1
```

3. Commit the source, push the release commit, and create a GitHub release
   targeting that exact commit. Attach **dist/RustypeSetup.exe** and
   **dist/Rustype.update** together. Keep the filenames unchanged. Make it
   the latest stable release only after both assets are uploaded.
4. Run `.\scripts\Test-Release.ps1 -Published` to verify the public manifest
   against the local installer. Add `-Install` to download, verify and run
   the public installer on the test PC. The offline test without switches
   checks the signature and rejects modified packages and unsafe redirects.

Settings resolves a GitHub repository to the
[latest release download URLs](https://docs.github.com/en/repositories/releasing-projects-on-github/linking-to-releases).
A mirror can serve both files from one HTTPS folder. The manifest signs the
protocol identifier, version, byte count and SHA-256 digest with RSA-3072 and
SHA-256. Changing the source does not change the embedded public key.
A signature does not replace checking the source of the initial installer.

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
