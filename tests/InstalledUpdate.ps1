#Requires -Version 5.1
# Run in Windows PowerShell to exercise a previous installation's real
# metadata check without invoking the installer or changing user preferences.
param([Parameter(Mandatory=$true)][string]$ExpectedVersion)
$ErrorActionPreference='Stop'
$base=Split-Path $PSScriptRoot -Parent
$exe=Join-Path $env:ProgramFiles 'Rustype\RustypeSettings.exe'
$adapter=Join-Path $env:ProgramFiles 'Rustype\RustypeMaintenance.exe'
if(Test-Path -LiteralPath $adapter){$exe=$adapter}
if((Get-Item -LiteralPath $exe).VersionInfo.FileDescription -eq 'Rustype Maintenance'){
    $installed=([version](Get-Item -LiteralPath $exe).VersionInfo.FileVersion).ToString(3)
    $version=(& $exe --verify-published (Join-Path $base 'dist\RustypeSetup.exe') | Out-String).Trim()
    if($LASTEXITCODE -or $version -ne $ExpectedVersion){throw "Expected $ExpectedVersion, received $version."}
    "Installed $installed verified published $version. Update available = $([version]$version -gt [version]$installed). No install requested."
    return
}
# Compatibility test for pre-migration installations.
$settings=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes($exe))
$api=$settings.GetType('Rustype.Release',$true)
$static=[Reflection.BindingFlags]'NonPublic,Static'
$instance=[Reflection.BindingFlags]'NonPublic,Instance'
$installed=$api.GetField('Installed',$static).GetValue($null)
$repo=$settings.GetType('Rustype.Build',$true).GetField('Feed',$static).GetRawConstantValue()
if($repo -ne 'poopsterbate/Rustype'){throw 'This test requires the official release source.'}
$job=$api.GetMethod('Check',$static).Invoke($null,@($repo))
$next=$job.GetAwaiter().GetResult()
$version=$api.GetField('Version',$instance).GetValue($next)
if($version.ToString(3) -ne $ExpectedVersion){throw "Expected $ExpectedVersion, received $version."}
$installer=[IO.File]::OpenRead((Join-Path $base 'dist\RustypeSetup.exe'))
try {
    $api.GetMethod('Validate',$instance).Invoke($next,@($installer))
} finally {
    $installer.Dispose()
}
"Installed $installed verified published $version. Update available = $($version -gt $installed). No install requested."
