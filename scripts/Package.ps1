#Requires -Version 5.1
param([switch]$InitializePublisher,[switch]$Sign,[switch]$SettingsOnly,[switch]$Build,[switch]$Loader,
    [string]$Source='poopsterbate/Rustype',[string]$Version)
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if(Test-Path -LiteralPath '.tools\cargo\bin\cargo.exe'){
        $env:RUSTUP_HOME="$PWD\.tools\rustup"
        $env:CARGO_HOME="$PWD\.tools\cargo"
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    $kits=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
    $compiler=Get-ChildItem -Path "$kits\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
    if(!$compiler){throw 'Install Windows SDK resource tools.'}
    $flags=@('--rc',$compiler.FullName,'--source',$Source)
    if($Build){$flags+='--build'}
    if($Loader){$flags+='--loader'}
    if($Sign){$flags+='--sign'}
    if($SettingsOnly){$flags+='--settings-only'}
    if($InitializePublisher){$flags+='--initialize-publisher'}
    if($Version){$flags+=@('--version',$Version)}
    cargo run --locked --quiet -p rustype-tools --bin windows-build -- @flags
    if($LASTEXITCODE){throw 'Windows packaging failed.'}
} finally {Pop-Location}
