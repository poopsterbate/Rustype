#Requires -Version 5.1
# Replay on Windows with the release engine and no access to real user history.
param([Parameter(Mandatory=$true)][string]$InputFile,[string]$DevFile,[string]$TrainFile)
$ErrorActionPreference='Stop'
$inputs=@((Resolve-Path -LiteralPath $InputFile).Path)
if($DevFile -or $TrainFile){
    if(!$DevFile -or !$TrainFile){throw 'Use both -DevFile and -TrainFile for the additional replay.'}
    $inputs+=(Resolve-Path -LiteralPath $DevFile).Path
    $inputs+=(Resolve-Path -LiteralPath $TrainFile).Path
}
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo run --quiet --locked -p rustype-tools --bin replay-fixture -- --measure @inputs
    if($LASTEXITCODE){throw 'Replay failed'}
} finally {Pop-Location}
