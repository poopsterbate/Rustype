#Requires -Version 5.1
param([switch]$Preview,[switch]$Measure)
$ErrorActionPreference="Stop"
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo test --locked --release -p rustype-desktop
    if($LASTEXITCODE){throw 'Native desktop tests failed'}
    cargo test --locked --release -p rustype-desktop --bin rustype-maintenance staged_preferences -- --ignored
    if($LASTEXITCODE){throw 'Backup transfer test failed'}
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
