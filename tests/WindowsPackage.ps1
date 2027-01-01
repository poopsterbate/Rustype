#Requires -Version 5.1
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo run --quiet --release --locked -p rustype-desktop --bin rustype-verify -- --package
    if($LASTEXITCODE){throw 'Windows package verification failed'}
} finally {Pop-Location}
