#Requires -Version 5.1
param([switch]$Preview,[switch]$Measure)
$ErrorActionPreference="Stop"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    $fx = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
    $refs = @("/r:$fx\WPF\PresentationCore.dll","/r:$fx\WPF\PresentationFramework.dll",
        "/r:$fx\WPF\WindowsBase.dll",'/r:System.Xaml.dll','/r:System.Net.Http.dll','/r:System.Security.dll',
        '/resource:dist\Rustype.ico,icon','/resource:locales\ui.tsv,ui.tsv','/resource:desktop\publisher.xml,publisher.xml')
    $sources=@('artifacts\pack\Build.cs','desktop\Language.cs','desktop\Ui.cs','desktop\Preferences.cs','desktop\Keyboards.cs','desktop\Updates.cs')
    cargo test --locked --release -p rustype-desktop
    if($LASTEXITCODE){throw 'Native desktop tests failed'}
    & "$fx\csc.exe" /nologo /codepage:65001 /platform:x64 /main:RemovalTest @refs /out:artifacts\pack\TestRemoval.exe tests\Removal.cs desktop\Removal.cs desktop\ExplorerRestart.cs @sources
    if($LASTEXITCODE){throw 'Could not build the removal test.'}
    & .\artifacts\pack\TestRemoval.exe artifacts
    if($LASTEXITCODE){throw 'Removal test failed.'}
    if($Preview){
        $dest="$PWD\artifacts\native-previews"
        New-Item -ItemType Directory -Path $dest -Force | Out-Null
        foreach($app in 'RustypeSetup','RustypeSettings'){
            $proc=Start-Process -FilePath "$PWD\dist\$app.exe" -ArgumentList @('--preview',('"{0}"' -f $dest)) -WindowStyle Hidden -PassThru
            if(!$proc.WaitForExit(60000) -or $proc.ExitCode){throw 'Preview failed'}
        }
    }
    if($Measure){& .\tests\SingleSettings.ps1}
} finally {Pop-Location}
