#Requires -Version 5.1
# Inspect the final installer without running either executable or extracting it.
$ErrorActionPreference='Stop'
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    Add-Type -AssemblyName System.IO.Compression
    $expected=@('Rustype-x64.dll','Rustype-x86.dll','RustypeEngine-x64.dll','RustypeEngine-x86.dll',
        'Rustype.dat','RustypeSettings.exe','Rustype.ico','Setup.ps1','LICENSE','ENGLISH.md',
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
    $setup=$null
    foreach($file in 'RustypeSettings.exe','RustypeSetup.exe'){
        $app=[Reflection.Assembly]::Load([IO.File]::ReadAllBytes("$PWD\dist\$file"))
        $table=$app.GetManifestResourceStream('ui.tsv')
        try {
            if((Get-FileHash -InputStream $table).Hash -ne (Get-FileHash 'locales\ui.tsv').Hash){throw "Incorrect translations in $file"}
        }finally{$table.Dispose()}
        $setup=$app
    }
    $archive=[IO.Compression.ZipArchive]::new($setup.GetManifestResourceStream('payload'),[IO.Compression.ZipArchiveMode]::Read)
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
}finally{Pop-Location}
