#Requires -Version 5.1
param([Parameter(Mandatory=$true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSHA256)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
    if((Get-FileHash -LiteralPath dist\Rustype.pkg).Hash -ne $ExpectedSHA256) {throw 'Mac package does not match the build output.'}
    cargo run --quiet --locked --release -p rustype-desktop --bin rustype-publisher -- sign-mac $version
    if($LASTEXITCODE){throw 'Mac update signing failed.'}
} finally {Pop-Location}
