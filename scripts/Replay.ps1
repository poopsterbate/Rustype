#Requires -Version 5.1
# Replay on Windows with the release engine and no access to real user history.
param([Parameter(Mandatory=$true)][string]$InputFile,[string]$DevFile,[string]$TrainFile)
$ErrorActionPreference='Stop'
$inputs=@((Resolve-Path -LiteralPath $InputFile).Path)
$expectedKeys=16717
$expectedRows=735
if($DevFile -or $TrainFile){
    if(!$DevFile -or !$TrainFile){throw 'Use both -DevFile and -TrainFile for the additional replay.'}
    $inputs+=(Resolve-Path -LiteralPath $DevFile).Path
    $inputs+=(Resolve-Path -LiteralPath $TrainFile).Path
    $expectedKeys=135946
    $expectedRows=5938
}
$previous=$env:LOCALAPPDATA
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    cargo run --quiet --locked -p rustype-tools --bin replay-fixture -- @inputs
    if($LASTEXITCODE){throw 'Fixture generation failed'}
    $out="$PWD\artifacts\replay"
    $dir=Join-Path $out ([guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path "$dir\isolated" | Out-Null
    Copy-Item -LiteralPath "$out\cases.txt","$out\ud.txt" -Destination $dir
    $data=$null
    cargo build --release --locked -p rustype --example replay --features shared-data --message-format json-render-diagnostics |
        ForEach-Object {
            if($_ -match '"reason":"build-script-executed"'){
                $path=Join-Path ($_ | ConvertFrom-Json).out_dir 'Rustype.dat'
                if(Test-Path -LiteralPath $path){$data=$path}
            }
        }
    if($LASTEXITCODE -or !$data){throw 'Release data missing'}
    Copy-Item -LiteralPath $data,'target\release\examples\replay.exe' -Destination $dir
    $env:LOCALAPPDATA="$dir\isolated"
    Set-Location -LiteralPath $dir
    foreach($case in 'full','short'){
        $rows=if($case -eq 'full'){ & .\replay.exe --ud }else{ & .\replay.exe }
        if($LASTEXITCODE){throw "Failed $case"}
        [IO.File]::WriteAllLines("$dir\$case.tsv",[string[]]$rows,[Text.UTF8Encoding]::new($false))
        $first=0;$five=0;$total=0
        $keys=foreach($line in $rows){
            $parts=$line.Split([char]9)
            if($parts[0] -eq 'TIME'){[int]$parts[5]}
            elseif($parts[0] -eq 'RESULT'){
                ++$total
                $choices=$parts[4].Split('|')
                if($choices[0] -ceq $parts[3]){++$first}
                if($choices -ccontains $parts[3]){++$five}
            }
        }
        $times=@($keys|Sort-Object)
        $n=$times.Count
        if(($case -eq "full" -and ($n -ne $expectedKeys -or $total -ne $expectedRows)) -or ($case -eq "short" -and ($n -ne 3720 -or $total -ne 40))){throw "Incorrect fixture for $case"}
        $median=($times[[int][Math]::Floor(($n-1)/2)]+$times[[int][Math]::Floor($n/2)])/2000
        $p95=$times[[int][Math]::Ceiling(0.95*$n)-1]/1000
        "$case, $n keys, first $first/$total, within five $five/$total, median $median us, p95 $p95 us"
    }
    "Results saved under $dir"
} finally {
    $env:LOCALAPPDATA=$previous
    Pop-Location
}
