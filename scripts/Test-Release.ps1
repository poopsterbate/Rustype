#Requires -Version 5.1
param([switch]$Published,[switch]$Install)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo test --locked --release -p rustype-desktop --lib --bin rustype-publisher
    if($LASTEXITCODE){throw 'Release safety tests failed'}
    $flags=@()
    if($Published){$flags+='--published'}
    if($Install){$flags+='--install'}
    cargo run --quiet --locked --release -p rustype-desktop --bin rustype-verify -- @flags
    if($LASTEXITCODE){throw 'Release verification failed.'}
} finally {Pop-Location}
