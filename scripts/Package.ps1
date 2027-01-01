#Requires -Version 5.1
param([switch]$InitializePublisher,[switch]$Sign,[switch]$SettingsOnly,
    [string]$Source='poopsterbate/Rustype', [ValidatePattern('^\d{1,4}\.\d{1,4}\.\d{1,4}$')][string]$Version)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if(!$Version){$Version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value}
    if($Source -and $Source -notmatch '^(https://[A-Za-z0-9./_-]+|[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+)$'){throw 'Invalid release source.'}
    New-Item -ItemType Directory -Path 'artifacts\pack' -Force | Out-Null
    if($InitializePublisher) {
        cargo run --quiet --locked --release -p rustype-desktop --bin rustype-publisher -- init
        if($LASTEXITCODE){throw 'Publisher initialization failed'}
    }
    & .\scripts\SetupHost.ps1 -Version $Version -Source $Source -Maintenance
    & .\scripts\SetupHost.ps1 -Version $Version -Source $Source -Settings
    if($SettingsOnly){return}
    cargo run --quiet --locked --release -p rustype-desktop --bin rustype-pack
    if($LASTEXITCODE){throw 'Could not compress the installer'}
    & .\scripts\SetupHost.ps1 -Version $Version -Source $Source
    if([IO.File]::Exists("$PWD\dist\Rustype.update")){[IO.File]::Delete("$PWD\dist\Rustype.update")}
    if($Sign){
        cargo run --quiet --locked --release -p rustype-desktop --bin rustype-publisher -- sign $Version
        if($LASTEXITCODE){throw 'Signing failed'}
    }
    Get-Item dist\RustypeSetup.exe | Select-Object Name,Length
} finally { Pop-Location }
