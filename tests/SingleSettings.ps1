#Requires -Version 5.1
# Use the native message loop with an isolated class, hidden HWND and no preference writes.
$ErrorActionPreference='Stop'
$exe=Join-Path (Split-Path $PSScriptRoot -Parent) 'dist\RustypeSettings.exe'
$first=Start-Process -FilePath $exe -ArgumentList '--probe' -PassThru -WindowStyle Hidden
Start-Sleep -Milliseconds 950
$first.Refresh()
if($first.HasExited){throw 'Settings probe failed to initialize'}
"After drawing 42 pages, hidden Settings uses $($first.PrivateMemorySize64) private bytes and $($first.WorkingSet64) resident bytes."
foreach($arg in '--probe-second','--probe-updates','--probe-end'){
    $other=Start-Process -FilePath $exe -ArgumentList $arg -WindowStyle Hidden -PassThru
    if(!$other.WaitForExit(6000) -or $other.ExitCode){throw "Single-instance request failed $arg"}
}
if(!$first.WaitForExit(6000) -or $first.ExitCode){throw 'Settings did not close after request'}
'Single-instance and update navigation passed.'
