#Requires -Version 5.1
param([Parameter(Mandatory=$true)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$ExpectedSHA256)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
    $fx="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    New-Item -ItemType Directory -Force -Path artifacts\pack |Out-Null
    if((Get-FileHash -LiteralPath dist\Rustype-Linux.deb).Hash -ne $ExpectedSHA256) {throw 'Linux package does not match the build output.'}
    & "$fx\csc.exe" /nologo /platform:x64 /r:System.Net.Http.dll /r:System.Security.dll /out:artifacts\pack\Publisher.exe scripts\Publisher.cs desktop\Updates.cs
    if($LASTEXITCODE){throw 'Publisher failed to build'}
    & .\artifacts\pack\Publisher.exe sign-linux $version
    if($LASTEXITCODE){throw 'Linux update signing failed.'}
} finally {Pop-Location}
