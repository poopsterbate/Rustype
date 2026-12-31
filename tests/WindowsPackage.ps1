#Requires -Version 5.1
# Inspect the payload, then run the native host's non-installing startup check.
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    Add-Type -AssemblyName System.IO.Compression
    $expected=@('Rustype-x64.dll','Rustype-x86.dll','RustypeEngine-x64.dll','RustypeEngine-x86.dll',
        'Rustype.dat','RustypeSettings.exe','RustypeMaintenance.exe','Rustype.ico','Setup.ps1','LICENSE','NOTICE.txt','PRIVACY.md','ENGLISH.md',
        'CC-BY-SA-4.0.txt','EMOJI.md','UNICODE-LICENSE.txt','TWEMOJI-LICENSE.txt')
    $seen=@{}
    $utf8=[Text.UTF8Encoding]::new($false,$true)
    $lines=[IO.File]::ReadAllLines("$PWD\locales\ui.tsv",$utf8)
    $keys=@{}
    foreach($line in $lines) {
        $row=$line.Split([char]9)
        if($row.Length -ne 3 -or $row -contains '' -or $keys.ContainsKey($row[0])){throw "Invalid translation $line"}
        $keys[$row[0]]=$true
    }
    $setup="$PWD\dist\RustypeSetup.exe"
    $app=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes("$PWD\dist\RustypeMaintenance.exe"))
    $removal=$app.GetType('Rustype.Removal',$true)
    if(!$removal.GetMethod('Confirm') -or !$removal.GetMethod('Complete')){throw 'Missing uninstall dialogs'}
    $table=$app.GetManifestResourceStream('ui.tsv')
    try {
        if((Get-FileHash -InputStream $table).Hash -ne (Get-FileHash 'locales\ui.tsv').Hash){throw 'Incorrect translations'}
    }finally{$table.Dispose()}
    foreach($file in 'RustypeSettings.exe','RustypeSetup.exe'){
        $path="$PWD\dist\$file"
        if($app.GetName().Version.ToString() -ne (Get-Item $path).VersionInfo.FileVersion){throw 'Desktop version mismatch'}
        $p=Start-Process -FilePath $path -ArgumentList '--check' -WindowStyle Hidden -PassThru
        if(!$p.WaitForExit(30000) -or $p.ExitCode){throw "Native UI check failed for $file ($($p.ExitCode))"}
    }
    if((Get-FileHash scripts\Setup.ps1).Hash -ne (Get-FileHash dist\Setup.ps1).Hash){throw 'Stale setup script'}
    $errors=$null
    [void][Management.Automation.Language.Parser]::ParseFile("$PWD\dist\Setup.ps1",[ref]$null,[ref]$errors)
    if($errors.Count){throw ($errors|Out-String)}
    $p=Start-Process -FilePath $setup -ArgumentList '--check-package' -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit(30000) -or $p.ExitCode){throw 'Payload differs from staged files.'}
    "Windows installer verified. $($expected.Count) files, $($keys.Count) UTF-8 translation rows."
    'Native installer, Settings, maintenance adapter and compressed payload passed.'
}finally{Pop-Location}
