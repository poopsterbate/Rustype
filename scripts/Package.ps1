#Requires -Version 5.1
param([switch]$InitializePublisher,[switch]$Sign,[switch]$SettingsOnly,
    [string]$Source='poopsterbate/Rustype', [ValidatePattern('^\d{1,4}\.\d{1,4}\.\d{1,4}$')][string]$Version)
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if(!$Version){$Version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value}
    if($Source -and $Source -notmatch '^(https://[A-Za-z0-9./_-]+|[A-Za-z0-9_-]+/[A-Za-z0-9_.-]+)$'){throw 'Invalid release source.'}
    $fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    $csc = "$fx\csc.exe"
    $common = @('/nologo','/codepage:65001','/optimize+','/platform:x64','/r:System.Net.Http.dll','/r:System.Security.dll')
    $wpf = @('/target:winexe',"/r:$fx\WPF\PresentationCore.dll","/r:$fx\WPF\PresentationFramework.dll",
        "/r:$fx\WPF\WindowsBase.dll",'/r:System.Xaml.dll','/r:System.IO.Compression.dll',
        '/win32icon:dist\Rustype.ico','/resource:dist\Rustype.ico,icon','/resource:locales\ui.tsv,ui.tsv')
    New-Item -ItemType Directory -Path 'artifacts\pack' -Force | Out-Null
    if($InitializePublisher -or $Sign) {
        & $csc @common /out:artifacts\pack\Publisher.exe scripts\Publisher.cs desktop\Updates.cs
        if($LASTEXITCODE){throw 'Publisher failed to build'}
        if($InitializePublisher) {
            & .\artifacts\pack\Publisher.exe init
            if($LASTEXITCODE){throw 'Publisher initialization failed'}
        }
    }
    $config = @"
using System.Reflection;
[assembly: AssemblyVersion("$Version.0")]
[assembly: AssemblyFileVersion("$Version.0")]
[assembly: AssemblyProduct("Rustype")]
namespace Rustype { static class Build { internal const string Feed = "$Source"; } }
"@
    [IO.File]::WriteAllText("$PWD\artifacts\pack\Build.cs",$config)
    & $csc @common @wpf /win32manifest:desktop\desktop.manifest /out:dist\RustypeSettings.exe /resource:desktop\publisher.xml,publisher.xml artifacts\pack\Build.cs desktop\Language.cs desktop\Ui.cs desktop\ColorPicker.cs desktop\Preferences.cs desktop\Settings.cs desktop\Updates.cs
    if($LASTEXITCODE){throw 'Settings failed to build'}
    if($SettingsOnly){return}
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip="$PWD\artifacts\pack\payload.zip"
    if([IO.File]::Exists($zip)){[IO.File]::Delete($zip)}
    $archive=[IO.Compression.ZipFile]::Open($zip,'Create')
    try {
        foreach ($name in @('Rustype-x64.dll','Rustype-x86.dll','RustypeEngine-x64.dll','RustypeEngine-x86.dll',
            'Rustype.dat','RustypeSettings.exe','Rustype.ico','Setup.ps1','LICENSE','ENGLISH.md','CC-BY-SA-4.0.txt','EMOJI.md','UNICODE-LICENSE.txt','TWEMOJI-LICENSE.txt')) {
            [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,"$PWD\dist\$name",$name,'Optimal') | Out-Null
        }
    }finally{$archive.Dispose()}
    $manifest=[IO.File]::ReadAllText("$PWD\desktop\desktop.manifest").Replace('asInvoker','requireAdministrator')
    [IO.File]::WriteAllText("$PWD\artifacts\pack\setup.manifest",$manifest)
    & $csc @common @wpf /win32manifest:artifacts\pack\setup.manifest /out:dist\RustypeSetup.exe /resource:artifacts\pack\payload.zip,payload artifacts\pack\Build.cs desktop\Language.cs desktop\Ui.cs desktop\Installer.cs
    if($LASTEXITCODE){throw 'Installer failed to build'}
    if([IO.File]::Exists("$PWD\dist\Rustype.update")){[IO.File]::Delete("$PWD\dist\Rustype.update")}
    if($Sign){
        & .\artifacts\pack\Publisher.exe sign $Version
        if($LASTEXITCODE){throw 'Signing failed'}
    }
    Get-Item dist\RustypeSetup.exe | Select-Object Name,Length
} finally { Pop-Location }
