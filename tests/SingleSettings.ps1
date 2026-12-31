#Requires -Version 5.1
# Use an unshown primary window, then exercise the real other-process path.
$ErrorActionPreference='Stop'
Add-Type -AssemblyName PresentationFramework
$exe=Join-Path (Split-Path $PSScriptRoot -Parent) 'dist\RustypeSettings.exe'
$assembly=[Reflection.Assembly]::LoadFrom($exe)
$type=$assembly.GetType('Rustype.Settings',$true)
$prefs=[Activator]::CreateInstance($assembly.GetType('Rustype.Preferences',$true), [object[]]@($true))
$open=$type.GetMethod('Open',[Reflection.BindingFlags]'NonPublic,Static')
$flags=[Reflection.BindingFlags]'NonPublic,Instance'
$window=$open.Invoke($null,@($prefs,$null,'--settings',$null))
if(!$window){throw 'Settings is already open'}
try {
    $jobs=foreach($arg in '--settings','--settings','--updates','--settings'){
        Start-Process -FilePath $exe -ArgumentList $arg -PassThru -WindowStyle Hidden
    }
    foreach($process in $jobs) {
        if(!$process.WaitForExit(8000) -or $process.ExitCode -ne 0){throw 'A second settings process stayed open or failed'}
    }
    $until=(Get-Date).AddSeconds(3)
    do {
        $window.Dispatcher.Invoke([Windows.Threading.DispatcherPriority]::Background,[Action]{})
        $page=$type.GetField('page',$flags).GetValue($window)
        if($page -eq 2){break}
        Start-Sleep -Milliseconds 20
    } while((Get-Date) -lt $until)
    if($page -ne 2){throw 'Updates did not reach the first window'}
    if($open.Invoke($null,@($prefs,$null,'--settings',$null))){throw 'Repeated request created a new window'}
    'Four simultaneous Settings launches reused the original editor and routed Updates correctly.'
} finally {
    $window.Close()
}
$again=$open.Invoke($null,@($prefs,$null,'--settings',$null))
if(!$again){throw 'Closing the window did not release the instance'}
$again.Close()
'Settings opened again after closing.'
