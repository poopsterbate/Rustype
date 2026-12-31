#Requires -Version 5.1
param([switch]$Preview,[switch]$Measure)
$ErrorActionPreference="Stop"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    $refs = @("/r:$fx\WPF\PresentationCore.dll","/r:$fx\WPF\PresentationFramework.dll",
        "/r:$fx\WPF\WindowsBase.dll",'/r:System.Xaml.dll','/r:System.Net.Http.dll','/r:System.Security.dll',
        '/resource:dist\Rustype.ico,icon','/resource:locales\ui.tsv,ui.tsv','/resource:plugins\languages.tsv,languages.tsv','/resource:desktop\publisher.xml,publisher.xml')
    $sources=@('artifacts\pack\Build.cs','desktop\Language.cs','desktop\Ui.cs','desktop\ColorPicker.cs',
        'desktop\Preferences.cs','desktop\Transfer.cs','desktop\Settings.cs','desktop\Keyboards.cs','desktop\Updates.cs')
    & "$fx\csc.exe" /nologo /codepage:65001 /platform:x64 /main:ShortcutTest @refs /out:artifacts\pack\TestShortcut.exe tests\Shortcut.cs @sources
    if($LASTEXITCODE){throw 'Could not build the settings test. Run Build.ps1 first.'}
    & .\artifacts\pack\TestShortcut.exe
    if($LASTEXITCODE){throw 'Settings shortcut test failed.'}
    & "$fx\csc.exe" /nologo /codepage:65001 /platform:x64 /main:RemovalTest @refs /out:artifacts\pack\TestRemoval.exe tests\Removal.cs desktop\Removal.cs desktop\ExplorerRestart.cs @sources
    if($LASTEXITCODE){throw 'Could not build the removal test.'}
    & .\artifacts\pack\TestRemoval.exe artifacts
    if($LASTEXITCODE){throw 'Removal test failed.'}
    if($Preview) {
        & "$fx\csc.exe" /nologo /unsafe /codepage:65001 /platform:x64 /main:Preview @refs /r:System.IO.Compression.dll /out:artifacts\pack\Preview.exe tests\DesktopPreview.cs desktop\Installer.cs @sources
        if($LASTEXITCODE){throw 'Could not build desktop previews.'}
        & .\artifacts\pack\Preview.exe artifacts
        if($LASTEXITCODE){throw 'Desktop previews failed. Run Package.ps1 -Sign first.'}
    }
    if($Measure) {
        & "$fx\csc.exe" /nologo /codepage:65001 /optimize+ /platform:x64 /main:SettingsMemory @refs /out:artifacts\pack\SettingsMemory.exe tests\SettingsMemory.cs @sources
        if($LASTEXITCODE){throw 'Could not build navigation benchmark.'}
        & .\artifacts\pack\SettingsMemory.exe --motion
        if($LASTEXITCODE){throw 'Settings benchmark failed.'}
    }
} finally {Pop-Location}
