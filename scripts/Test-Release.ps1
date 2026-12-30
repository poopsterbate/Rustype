#Requires -Version 5.1
param([switch]$Published,[switch]$Install)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $fx="$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    $argsList=@('/nologo','/codepage:65001','/platform:x64','/r:System.Net.Http.dll','/resource:desktop\publisher.xml,publisher.xml')
    $test='tests\Release.cs'
    if($Published){$test='tests\Published.cs'}else{$argsList+='/define:RELEASE_TEST'}
    New-Item -ItemType Directory -Force -Path artifacts\pack |Out-Null
    & "$fx\csc.exe" @argsList /out:artifacts\pack\VerifyRelease.exe desktop\Updates.cs $test
    if($LASTEXITCODE){throw 'Failed to compile release tests.'}
    $flags=@()
    if($Install){$flags+='--install'}
    & .\artifacts\pack\VerifyRelease.exe @flags
    if($LASTEXITCODE){throw 'Release verification failed.'}
} finally {Pop-Location}
