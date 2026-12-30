# Compile the loader only for initial packaging or a deliberate loader update.
param([switch]$Loader,[switch]$Sign,[string]$Source='poopsterbate/Rustype')
$ErrorActionPreference='Stop'
$oldFlags=$env:CARGO_ENCODED_RUSTFLAGS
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
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    if(!(Test-Path -LiteralPath 'dist\RustypeEngine-x64.dll') -or !(Test-Path -LiteralPath 'dist\Rustype-x86.dll') -or !(Test-Path -LiteralPath 'dist\Rustype-x64.dll')){
        $Loader=$true
    }
    foreach($arch in 'x64','x86'){
        $flags=@()
        $bin='target\release'
        if($arch -eq 'x86'){
            $flags=@('--target','i686-pc-windows-msvc')
            $bin='target\i686-pc-windows-msvc\release'
        }
        if($Loader){
            cargo build --locked --release --workspace @flags
        } else {
            cargo build --locked --release -p rustype @flags
        }
        if($LASTEXITCODE){throw "Build failed for $arch"}
    }
    foreach($arch in 'x64','x86'){
        $bin=if($arch -eq 'x86'){'target\i686-pc-windows-msvc\release'}else{'target\release'}
        Copy-Item -LiteralPath "$bin\rustype.dll" -Destination "dist\RustypeEngine-$arch.dll"
        if($Loader){Copy-Item -LiteralPath "$bin\rustype_loader.dll" -Destination "dist\Rustype-$arch.dll"}
    }
    if(!(Test-Path -LiteralPath 'dist\Rustype.ico')){& .\scripts\icon.ps1 -Path "$PWD\dist\Rustype.ico"}
    Copy-Item -LiteralPath scripts\Setup.ps1,scripts\Install.cmd,scripts\Uninstall.cmd,data\LICENSE,data\ENGLISH.md,data\CC-BY-SA-4.0.txt,data\EMOJI.md,data\UNICODE-LICENSE.txt,data\TWEMOJI-LICENSE.txt -Destination dist
    $version=(Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"$').Matches[0].Groups[1].Value
    & .\scripts\Package.ps1 -Version $version -Sign:$Sign -Source $Source
} finally { $env:CARGO_ENCODED_RUSTFLAGS=$oldFlags; Pop-Location }
