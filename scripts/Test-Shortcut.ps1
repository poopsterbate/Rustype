#Requires -Version 5.1
$ErrorActionPreference="Stop"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    $refs = @("/r:$fx\WPF\PresentationCore.dll","/r:$fx\WPF\PresentationFramework.dll",
        "/r:$fx\WPF\WindowsBase.dll",'/r:System.Xaml.dll','/r:System.Net.Http.dll','/r:System.Security.dll',
        '/resource:dist\Rustype.ico,icon','/resource:locales\ui.tsv,ui.tsv','/resource:desktop\publisher.xml,publisher.xml')
    & "$fx\csc.exe" /nologo /codepage:65001 /platform:x64 /main:ShortcutTest @refs /out:artifacts\pack\TestShortcut.exe tests\Shortcut.cs artifacts\pack\Build.cs desktop\Language.cs desktop\Ui.cs desktop\ColorPicker.cs desktop\Preferences.cs desktop\Settings.cs desktop\Updates.cs
    if($LASTEXITCODE){throw 'Could not build the settings test. Run Build.ps1 first.'}
    & .\artifacts\pack\TestShortcut.exe
    if($LASTEXITCODE){throw 'Settings shortcut test failed.'}
} finally {Pop-Location}
