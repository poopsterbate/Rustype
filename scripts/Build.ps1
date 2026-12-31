# Compile the loader only for initial packaging or a deliberate loader update.
param([switch]$Loader,[switch]$Sign,[string]$Source='poopsterbate/Rustype')
$ErrorActionPreference='Stop'
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
$oldRes=$env:RUSTYPE_ICON_RES
$oldOpt=$env:CARGO_PROFILE_RELEASE_OPT_LEVEL
Push-Location (Split-Path $PSScriptRoot -Parent)
try {
    if(Test-Path -LiteralPath '.tools\cargo\bin\cargo.exe'){
        $env:RUSTUP_HOME="$PWD\.tools\rustup"
        $env:CARGO_HOME="$PWD\.tools\cargo"
        $env:Path="$env:CARGO_HOME\bin;$env:Path"
    }
    # Preserve the static CRT from .cargo/config.toml and avoid embedding
    # the builder's home directory in panic strings in public binaries.
    $env:CARGO_ENCODED_RUSTFLAGS=(@('-C','target-feature=+crt-static',
        "--remap-path-prefix=$env:USERPROFILE=/home/builder",
        "--remap-path-prefix=$PWD=/rustype") -join [char]31)
    # Optimize bundled libraries for size and the typing engine for speed.
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL='s'
    $opt=@('--config','profile.release.package.rustype.opt-level=3',
        '--config','profile.release.package.rustype-loader.opt-level=3')
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    if(!(Test-Path -LiteralPath 'dist\RustypeEngine-x64.dll') -or !(Test-Path -LiteralPath 'dist\Rustype-x86.dll') -or !(Test-Path -LiteralPath 'dist\Rustype-x64.dll')){
        $Loader=$true
    }
    if($Loader -or !(Test-Path -LiteralPath 'dist\Rustype.ico')){
        cargo run --quiet --locked --release @opt -p rustype --features shared-data --example artwork -- dist
        if($LASTEXITCODE){throw 'Could not render the Rustype icon'}
    }
    if($Loader){
        $kits=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
        $rc=Get-ChildItem -Path "$kits\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
        if(!$rc){throw 'Install Windows SDK resource tools before building the loader.'}
        New-Item -ItemType Directory -Force -Path artifacts\pack | Out-Null
        $env:RUSTYPE_ICON_RES="$PWD\artifacts\pack\Rustype.res"
        Set-Content -LiteralPath artifacts\pack\Rustype.rc -Value '101 ICON "Rustype.ico"' -Encoding ascii
        & $rc.FullName /nologo /i "$PWD\dist" /fo $env:RUSTYPE_ICON_RES "$PWD\artifacts\pack\Rustype.rc"
        if($LASTEXITCODE){throw 'Could not build the embedded Rustype icon'}
    }
    foreach($arch in 'x64','x86'){
        $flags=@()
        $bin='target\release'
        if($arch -eq 'x86'){
            $flags=@('--target','i686-pc-windows-msvc')
            $bin='target\i686-pc-windows-msvc\release'
        }
        $packages=@('-p','rustype')
        if($Loader){$packages+=@('-p','rustype-loader')}
        $pack=$null
        cargo build --locked --release @opt --features rustype/shared-data --message-format json-render-diagnostics @packages @flags |
            ForEach-Object {
                if($_ -match '"reason":"build-script-executed"'){
                    $out=($_ | ConvertFrom-Json).out_dir
                    $data=Join-Path $out 'Rustype.dat'
                    if([IO.File]::Exists($data)){$pack=$data}
                }
            }
        if($LASTEXITCODE){throw "Build failed for $arch"}
        if(!$pack){throw "Missing dictionary for $arch"}
        if($arch -eq 'x64'){Copy-Item -LiteralPath $pack -Destination dist\Rustype.dat}
        elseif((Get-FileHash -LiteralPath $pack).Hash -ne (Get-FileHash -LiteralPath 'dist\Rustype.dat').Hash){throw 'Data differs across architectures'}
    }
    foreach($arch in 'x64','x86'){
        $bin=if($arch -eq 'x86'){'target\i686-pc-windows-msvc\release'}else{'target\release'}
        Copy-Item -LiteralPath "$bin\rustype.dll" -Destination "dist\RustypeEngine-$arch.dll"
        if($Loader){Copy-Item -LiteralPath "$bin\rustype_loader.dll" -Destination "dist\Rustype-$arch.dll"}
    }
    Copy-Item -LiteralPath scripts\Setup.ps1,scripts\Install.cmd,scripts\Uninstall.cmd,LICENSE,NOTICE.txt,PRIVACY.md,data\ENGLISH.md,data\CC-BY-SA-4.0.txt,data\EMOJI.md,data\UNICODE-LICENSE.txt,data\TWEMOJI-LICENSE.txt -Destination dist
    $version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
    & .\scripts\Package.ps1 -Version $version -Sign:$Sign -Source $Source
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags
    $env:RUSTYPE_ICON_RES=$oldRes
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL=$oldOpt
    Pop-Location
}
