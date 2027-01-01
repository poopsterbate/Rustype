#Requires -Version 5.1
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo run --quiet --release --locked -p rustype-desktop --bin rustype-verify -- --instances
    if($LASTEXITCODE){throw 'Settings probe failed'}
} finally {Pop-Location}
