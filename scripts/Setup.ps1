#Requires -Version 5.1
param([switch]$Uninstall,[switch]$ConfirmRemove)
$ErrorActionPreference='Stop'
if(![Environment]::Is64BitProcess){throw "Run from a 64-bit PowerShell window."}
$root=Join-Path ([Environment]::GetFolderPath('ProgramFiles')) 'Rustype'
$program=Join-Path $root 'RustypeSettings.exe'
$maintenance=Join-Path $root 'RustypeMaintenance.exe'
function Test-RustypePath([string]$path) {
    if((Test-Path -LiteralPath $path) -and ((Get-Item -LiteralPath $path -Force).Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw "Unexpected reparse point at $path"
    }
}
# The original desktop process owns both dialogs. It requests elevation
# for this installed script only after the explicit Uninstall action.
if($Uninstall -and $ConfirmRemove){
    Test-RustypePath $root
    Test-RustypePath $program
    Test-RustypePath $maintenance
    if([IO.File]::Exists($program) -and [IO.File]::Exists($maintenance) -and
        (Get-Item -LiteralPath $maintenance).VersionInfo.FileDescription -eq 'Rustype Maintenance'){
        $ui=Start-Process -FilePath $program -ArgumentList '--uninstall' -PassThru -Wait
        if($ui.ExitCode){throw 'Could not open Rustype removal.'}
        return
    }
    # A damaged or older installation can still be removed.
    Add-Type -AssemblyName System.Windows.Forms
    if([Windows.Forms.MessageBox]::Show('Remove Rustype from Windows? Learned words and preferences will be kept.','Uninstall Rustype','YesNo','Question','Button2') -ne 'Yes'){return}
}
if(!(New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)){
    $params='-NoProfile -ExecutionPolicy Bypass -File "'+$PSCommandPath+'"'
    if ($Uninstall) {$params+=' -Uninstall'}
    $elevated=Start-Process -FilePath "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -WindowStyle Hidden -Verb RunAs -ArgumentList $params -Wait -PassThru
    if($elevated.ExitCode){throw 'Setup failed. Run Setup.ps1 in an elevated PowerShell for details.'}
    return
}
$loaderFiles=@('Rustype-x86.dll','Rustype-x64.dll','Rustype.ico')
$engineFiles=@('RustypeEngine-x86.dll','RustypeEngine-x64.dll','LICENSE','NOTICE.txt','PRIVACY.md','ENGLISH.md','CC-BY-SA-4.0.txt','EMOJI.md','UNICODE-LICENSE.txt','TWEMOJI-LICENSE.txt')
$engineFiles+='Rustype.dat'
$channel=Join-Path $root 'channel-v1'
$marker=Join-Path $channel 'current.txt'
$shortcut=Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'Rustype Settings.lnk'
$removeKey='HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Rustype'
$installedScript=Join-Path $root 'Setup.ps1'
$clsid='{128F0DD7-BEC5-4AC0-8916-7E66D4ADA36C}'
$adapter=Join-Path $PSScriptRoot 'RustypeMaintenance.exe'
Test-RustypePath $adapter
function Invoke-RustypeMaintenance([string]$operation,[string]$name='') {
    $arguments=@($operation)
    if($name){$arguments+=$name}
    $process=Start-Process -FilePath $adapter -ArgumentList $arguments -WindowStyle Hidden -Wait -PassThru
    if($process.ExitCode){throw "Rustype maintenance failed ($operation)."}
}
function Invoke-RustypeRegistration([string]$arch,[string]$dll,[bool]$remove) {
    $system=if($arch -eq 'x86'){'SysWOW64'}else{'System32'}
    $flags=if($remove){'/s /u'}else{'/s'}
    $proc=Start-Process -FilePath "$env:SystemRoot\$system\regsvr32.exe" -ArgumentList "$flags `"$dll`"" -WindowStyle Hidden -PassThru -Wait
    if($proc.ExitCode){throw "Registration failed on $arch (regsvr32 code $($proc.ExitCode))."}
}
function Get-RustypeDll([string]$arch) {
    $view=if($arch -eq 'x86'){'Registry32'}else{'Registry64'}
    $reg=[Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine',$view)
    $key=$reg.OpenSubKey("SOFTWARE\Classes\CLSID\$clsid\InprocServer32")
    if($key) {
        $file=$key.GetValue('')
        $key.Dispose()
        if(!$file.StartsWith("$root\",[StringComparison]::OrdinalIgnoreCase)){throw 'Unexpected registration location.'}
        $file
    }
    $reg.Dispose()
}
function Copy-RustypeRelease([string]$destination,[string[]]$names) {
    Test-RustypePath $destination
    New-Item -ItemType Directory -Path $destination -Force | Out-Null
    foreach($name in $names) {
        $file=Join-Path $destination $name
        $source=Join-Path $PSScriptRoot $name
        Test-RustypePath $file
        if(!(Test-Path -LiteralPath $file)){Copy-Item -LiteralPath $source -Destination $file}
        if((Get-FileHash -LiteralPath $file).Hash -ne (Get-FileHash -LiteralPath $source).Hash){
            throw "File verification failed for $name"
        }
    }
}
function Set-RustypeMarker([string]$content) {
    $temp=Join-Path $channel ([Guid]::NewGuid().ToString('N')+'.tmp')
    try {
        [IO.File]::WriteAllText($temp,$content,[Text.Encoding]::ASCII)
        # Same-directory rename with REPLACE_EXISTING and WRITE_THROUGH.
        Invoke-RustypeMaintenance '--commit-marker' ([IO.Path]::GetFileName($temp))
    } finally {
        if([IO.File]::Exists($temp)){[IO.File]::Delete($temp)}
    }
}
function Install-RustypeDesktop {
    # Preserve a stable path for shortcuts and the optional per-user check task.
    foreach($name in 'RustypeMaintenance.exe','RustypeSettings.exe','Setup.ps1'){
        $source=Join-Path $PSScriptRoot $name
        $target=Join-Path $root $name
        Test-RustypePath $target
        $hash=(Get-FileHash -LiteralPath $source).Hash
        if([IO.File]::Exists($target) -and (Get-FileHash -LiteralPath $target).Hash -eq $hash){continue}
        $temp=Join-Path $root ([guid]::NewGuid().ToString('N')+'.tmp')
        $backup=Join-Path $root ([guid]::NewGuid().ToString('N')+'.old')
        try {
            [IO.File]::Copy($source,$temp)
            if((Get-FileHash -LiteralPath $temp).Hash -ne $hash){throw "Unable to verify $name"}
            if([IO.File]::Exists($target)){[IO.File]::Move($target,$backup)}
            try {[IO.File]::Move($temp,$target)}
            catch {
                if([IO.File]::Exists($backup)){[IO.File]::Move($backup,$target)}
                throw
            }
        } finally {
            if([IO.File]::Exists($temp)){[IO.File]::Delete($temp)}
        }
    }
    Get-ChildItem -LiteralPath $root -File -Filter '*.old' | Where-Object { $_.Name -match '^[0-9a-f]{32}\.old$' } |
        ForEach-Object { Remove-Item -LiteralPath $_.FullName -Force -ErrorAction SilentlyContinue }
    Test-RustypePath $shortcut
    $link=(New-Object -ComObject WScript.Shell).CreateShortcut($shortcut)
    $link.TargetPath=$program
    $link.WorkingDirectory=$root
    $link.Description='Adjust Rustype appearance, typing and updates'
    $link.Save()
    $version=([version](Get-Item -LiteralPath $maintenance).VersionInfo.FileVersion).ToString(3)
    $uninstall='"'+$env:SystemRoot+'\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -STA -WindowStyle Hidden -ExecutionPolicy Bypass -File "'+$installedScript+'" -Uninstall -ConfirmRemove'
    New-Item -Path $removeKey -Force | Out-Null
    $props=@{ DisplayName='Rustype'; DisplayVersion=$version; Publisher='Rustype'; DisplayIcon=$program; InstallLocation=$root; UninstallString=$uninstall }
    foreach($p in $props.GetEnumerator()){New-ItemProperty -LiteralPath $removeKey -Name $p.Key -PropertyType String -Value $p.Value -Force | Out-Null}
    foreach($p in 'NoModify','NoRepair'){New-ItemProperty -LiteralPath $removeKey -Name $p -PropertyType DWord -Value 1 -Force | Out-Null}
}
function Register-RustypeUpdates {
    # Only install a task for the installing account. Its action and working
    # directory are always under Program Files and setup owns registration.
    $sid=[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
    $name='Rustype Updates '+$sid
    $service=New-Object -ComObject Schedule.Service
    $service.Connect()
    $tasks=$service.GetFolder('\')
    $existing=$null
    try {$existing=$tasks.GetTask($name)}catch [System.IO.FileNotFoundException] {}
    if($existing){
        $previousAction=$existing.Definition.Actions.Item(1)
        if($previousAction.Path -ne $program){throw 'Rustype update task name is already in use.'}
        if($previousAction.Arguments -eq '--automatic' -and $existing.Definition.Principal.RunLevel -eq 1 -and
           $existing.Definition.Triggers.Item(1).Repetition.Interval -eq 'PT15M'){return}
    }
    $task=$service.NewTask(0)
    $task.RegistrationInfo.Description='Check for signed Rustype releases every 15 minutes and install them when Automatic updates is on.'
    $task.Principal.UserId=$sid
    $task.Principal.LogonType=3
    $task.Principal.RunLevel=1
    $task.Settings.StartWhenAvailable=$true
    $task.Settings.DisallowStartIfOnBatteries=$false
    $task.Settings.StopIfGoingOnBatteries=$false
    $task.Settings.WakeToRun=$false
    $task.Settings.MultipleInstances=2
    $task.Settings.ExecutionTimeLimit='PT12M'
    $timer=$task.Triggers.Create(1)
    $timer.StartBoundary=[DateTime]::Now.AddMinutes(15).ToString('yyyy-MM-ddTHH:mm:ss',[Globalization.CultureInfo]::InvariantCulture)
    $timer.Repetition.Interval='PT15M'
    $action=$task.Actions.Create(0)
    $action.Path=$program
    $action.WorkingDirectory=$root
    $action.Arguments='--automatic'
    [void]$tasks.RegisterTaskDefinition($name,$task,6,$sid,$null,3)
}
function Remove-RustypeOldEngine {
    # Only prune abandoned engine builds from this channel. Preserve the
    # current build, rollback build and anything still loaded by an editor.
    $keep=[IO.File]::ReadAllLines($marker)
    foreach($folder in Get-ChildItem -LiteralPath $root -Directory){
        if($folder.Name -notmatch '^v[0-9A-F]{16}$' -or $folder.Name -in $keep -or
            ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint)){continue}
        $files=@(Get-ChildItem -LiteralPath $folder.FullName -Force)
        $names=$engineFiles
        $prefix='RustypeEngine'
        if([IO.File]::Exists((Join-Path $folder.FullName 'Rustype-x64.dll'))){
            # Pre-loader releases used the same paired version hashes but
            # placed both COM servers directly in the version directory.
            $prefix='Rustype'
            $names=$loaderFiles
            if($files.Count -gt $loaderFiles.Count){
                $names += @($engineFiles | Where-Object {$_ -notlike 'Rustype*'})
            }
        } elseif(![IO.File]::Exists((Join-Path $folder.FullName 'Rustype.dat'))){
            $names=@($engineFiles | Where-Object {$_ -ne 'Rustype.dat'})
        }
        # Previous packages predate the application notices.
        $names=@($names | Where-Object {$_ -notin @('NOTICE.txt','PRIVACY.md') -or $_ -in $files.Name})
        if($files.Count -ne $names.Count -or ($files|Where-Object {
            $_.PSIsContainer -or $_.Name -notin $names -or ($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
        })){continue}
        $a=Join-Path $folder.FullName "$prefix-x64.dll"
        $b=Join-Path $folder.FullName "$prefix-x86.dll"
        if($a -eq $previous.x64 -or $b -eq $previous.x86){continue}
        if(('v'+(Get-FileHash -LiteralPath $a).Hash.Substring(0,8)+(Get-FileHash -LiteralPath $b).Hash.Substring(0,8)) -ne $folder.Name){continue}
        try {
            foreach($dll in $a,$b){$probe=[IO.File]::Open($dll,'Open','ReadWrite','None');$probe.Dispose()}
        } catch {continue}
        foreach($file in $files){Remove-Item -LiteralPath $file.FullName -Force}
        if(!(Get-ChildItem -LiteralPath $folder.FullName -Force)){Remove-Item -LiteralPath $folder.FullName}
    }
}
function Remove-RustypeComponent([string]$file) {
    if(![IO.File]::Exists($file)){return}
    Test-RustypePath $file
    try { Remove-Item -LiteralPath $file -Force -ErrorAction Stop; return }
    catch {
        # Some Windows hosts cache the COM loader even after releasing the
        # input service. Never schedule deletion under a reusable install path.
        $retired=Join-Path $root ('retired-'+[guid]::NewGuid().ToString('N')+'.old')
        try {
            [IO.File]::Move($file,$retired)
            if($file -eq $adapter){$adapter=$retired}
            Invoke-RustypeMaintenance '--retire' ([IO.Path]::GetFileName($retired))
            Write-Output "Windows will remove the cached copy of $([IO.Path]::GetFileName($file)) at the next restart."
        } catch {Write-Warning "Windows is still holding a Rustype file. $($_.Exception.Message)"}
    }
}
Test-RustypePath $root
Test-RustypePath $channel
Test-RustypePath $marker
$previous=@{}
foreach($arch in 'x86','x64') {$previous[$arch]=Get-RustypeDll $arch}
if($Uninstall) {
    try {Invoke-RustypeMaintenance '--detach'}
    catch {Write-Warning "Windows could not release Rustype. $($_.Exception.Message)"}
    if($previous.x86 -or $previous.x64) {
        try {Invoke-RustypeMaintenance '--disable-tip'} catch {Write-Warning 'Could not disable the Rustype input profile.'}
        foreach($arch in 'x86','x64') {
            if($previous[$arch]){Invoke-RustypeRegistration $arch $previous[$arch] $true}
        }
    }
    if(Test-Path -LiteralPath $root){
        $taskName='Rustype Updates '+[Security.Principal.WindowsIdentity]::GetCurrent().User.Value
        $task=Get-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue
        if($task -and $task.Actions.Execute -eq $program){Unregister-ScheduledTask -InputObject $task -Confirm:$false}
        if(Test-Path 'HKCU:\Software\Rustype'){Remove-ItemProperty -LiteralPath 'HKCU:\Software\Rustype' -Name Daily -ErrorAction SilentlyContinue}
        if([IO.File]::Exists($shortcut)){Remove-Item -LiteralPath $shortcut -Force -ErrorAction Continue}
        Remove-RustypeComponent $program
        Remove-RustypeComponent $installedScript
        foreach($backup in (Get-ChildItem -LiteralPath $root -File -Filter '*.old' | Where-Object { $_.Name -match '^[0-9a-f]{32}\.old$' })){
            Remove-RustypeComponent $backup.FullName
        }
        if(Test-Path $removeKey){Remove-Item -LiteralPath $removeKey -Force}
        if(Test-Path -LiteralPath $marker){Remove-Item -LiteralPath $marker -Force}
        if((Test-Path -LiteralPath $channel) -and !(Get-ChildItem -LiteralPath $channel -Force)){Remove-Item -LiteralPath $channel -ErrorAction Continue}
        foreach($folder in (Get-ChildItem -LiteralPath $root -Directory | Where-Object { $_.Name -match '^[hv][0-9A-F]{16}$' -and !($_.Attributes -band [IO.FileAttributes]::ReparsePoint) })) {
            foreach($name in ($loaderFiles+$engineFiles)) {
                $file=Join-Path $folder.FullName $name
                Remove-RustypeComponent $file
            }
            if(!(Get-ChildItem -LiteralPath $folder.FullName -Force)){Remove-Item -LiteralPath $folder.FullName}
        }
        Remove-RustypeComponent $maintenance
        if(!(Get-ChildItem -LiteralPath $root -Force)){Remove-Item -LiteralPath $root}
    }
    Write-Output 'Rustype removed. Learned choices were kept.'
    return
}
$hostBuild='h'+(Get-FileHash "$PSScriptRoot\Rustype-x64.dll").Hash.Substring(0,8)+(Get-FileHash "$PSScriptRoot\Rustype-x86.dll").Hash.Substring(0,8)
$build='v'+(Get-FileHash "$PSScriptRoot\RustypeEngine-x64.dll").Hash.Substring(0,8)+(Get-FileHash "$PSScriptRoot\RustypeEngine-x86.dll").Hash.Substring(0,8)
$dir=Join-Path $root $hostBuild
Copy-RustypeRelease $dir $loaderFiles
Copy-RustypeRelease (Join-Path $root $build) $engineFiles
New-Item -ItemType Directory -Path $channel -Force | Out-Null
$oldMarker=if([IO.File]::Exists($marker)){[IO.File]::ReadAllText($marker)}else{''}
$last=($oldMarker -split '\r?\n')[0]
$next=$build
if($last -match '^v[0-9A-F]{16}$' -and $last -ne $build) {
    $next=$build+[Environment]::NewLine+$last
}
$attempted=@()
try {
    if($last -ne $build){Set-RustypeMarker $next}
    foreach($arch in 'x86','x64'){
        if($previous[$arch] -eq "$dir\Rustype-$arch.dll"){continue}
        $attempted+=$arch
        Invoke-RustypeRegistration $arch "$dir\Rustype-$arch.dll" $false
        if((Get-RustypeDll $arch) -ne "$dir\Rustype-$arch.dll"){throw "Missing $arch registration"}
    }
    # Add only this TIP. Do not request system or user defaults or replace keyboards.
    if($attempted.Count){Invoke-RustypeMaintenance '--enable-tip'}
    if([IO.File]::Exists((Join-Path $PSScriptRoot 'RustypeSettings.exe'))){Install-RustypeDesktop}
} catch {
    if($last -ne $build){
        if($oldMarker){Set-RustypeMarker $oldMarker}
        elseif([IO.File]::Exists($marker)){[IO.File]::Delete($marker)}
    }
    foreach($arch in $attempted) {
        if($previous[$arch]){Invoke-RustypeRegistration $arch $previous[$arch] $false}
        elseif(Get-RustypeDll $arch){Invoke-RustypeRegistration $arch "$dir\Rustype-$arch.dll" $true}
    }
    throw
}
if([IO.File]::Exists($program)){
    try {Register-RustypeUpdates}
    catch {Write-Warning "Windows could not schedule Rustype updates. $($_.Exception.Message)"}
}
if($attempted.Count){Write-Output "Rustype loader $hostBuild installed. Reopen apps still using the old keyboard once."}
Write-Output "Rustype engine $build active. Compatible loaders switch automatically between words."
try { Remove-RustypeOldEngine } catch {Write-Warning 'Cleanup of an older engine was deferred.'}
