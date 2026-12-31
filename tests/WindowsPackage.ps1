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
    Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SetupResources {
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern IntPtr LoadLibraryEx(string name,IntPtr file,int flags);
    [DllImport("kernel32.dll")] static extern bool FreeLibrary(IntPtr module);
    [DllImport("kernel32.dll",EntryPoint="FindResourceW")] static extern IntPtr FindResource(IntPtr module,IntPtr id,IntPtr type);
    [DllImport("kernel32.dll")] static extern uint SizeofResource(IntPtr module,IntPtr id);
    [DllImport("kernel32.dll")] static extern IntPtr LoadResource(IntPtr module,IntPtr id);
    [DllImport("kernel32.dll")] static extern IntPtr LockResource(IntPtr data);
    public static byte[] Read(string path,int id){
        IntPtr module=LoadLibraryEx(path,IntPtr.Zero,0x22);
        if(module==IntPtr.Zero)throw new Exception("Missing setup");
        try{
            IntPtr entry=FindResource(module,(IntPtr)id,(IntPtr)10);
            if(entry==IntPtr.Zero)throw new Exception("Missing resource "+id);
            var bytes=new byte[SizeofResource(module,entry)];
            Marshal.Copy(LockResource(LoadResource(module,entry)),bytes,0,bytes.Length);
            return bytes;
        }finally{FreeLibrary(module);}
    }
}
'@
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
    $archive=[IO.Compression.ZipArchive]::new([IO.MemoryStream]::new([SetupResources]::Read($setup,102)),[IO.Compression.ZipArchiveMode]::Read)
    try {
        foreach($entry in $archive.Entries){
            $name=$entry.FullName
            if($name -cnotin $expected -or $seen.ContainsKey($name)){throw "Unexpected payload entry $name"}
            $seen[$name]=$true
            $stream=$entry.Open()
            try {
                if((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath "dist\$name").Hash){
                    throw "Incorrect bytes in $name"
                }
            }finally{$stream.Dispose()}
        }
        if($seen.Count -ne $expected.Count){throw 'Incomplete installer'}
        "Windows installer verified. $($seen.Count) files, $($keys.Count) UTF-8 translation rows."
    }finally{$archive.Dispose()}
    $p=Start-Process -FilePath $setup -ArgumentList '--check' -WindowStyle Hidden -PassThru
    if(!$p.WaitForExit(15000) -or $p.ExitCode){throw 'Bundled installer could not start.'}
    'Native installer, Settings, maintenance adapter and compressed payload passed.'
}finally{Pop-Location}
