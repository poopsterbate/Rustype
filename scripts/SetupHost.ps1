#Requires -Version 5.1
param([switch]$Settings,[switch]$Maintenance,[string]$Source="poopsterbate/Rustype",[Parameter(Mandatory=$true)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference='Stop'
$kits=(Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows Kits\Installed Roots').KitsRoot10
$compiler=Get-ChildItem -Path "$kits\bin\*\x64\rc.exe" | Sort-Object FullName -Descending | Select-Object -First 1
if(!$compiler){throw 'Install Windows SDK resource tools.'}
$oldFeed=$env:RUSTYPE_FEED
$oldVersion=$env:RUSTYPE_VERSION
try {
    $env:RUSTYPE_FEED=$Source
    $env:RUSTYPE_VERSION=$Version
    $bin=if($Maintenance){'rustype-maintenance'}else{'rustype-desktop'}
    $description=if($Maintenance){'Rustype Maintenance'}elseif($Settings){'Rustype Settings'}else{'Rustype Setup'}
    $payload=if($Settings -or $Maintenance){''}else{'102 RCDATA "payload.bin"'}
    $product=if($Maintenance){'RustypeMaintenance'}elseif($Settings){'RustypeSettings'}else{'RustypeSetup'}
    $numbers=$Version.Replace('.',',')+',0'
    $rc=@"
1 ICON "Rustype.ico"
1 24 "desktop.manifest"
$payload
1 VERSIONINFO
FILEVERSION $numbers
PRODUCTVERSION $numbers
FILEOS 0x40004L
FILETYPE 1
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904b0"
  BEGIN
   VALUE "FileDescription", "$description"
   VALUE "FileVersion", "$Version.0"
   VALUE "ProductVersion", "$Version.0"
   VALUE "ProductName", "Rustype"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x0409, 1200
 END
END
"@
    Set-Content -LiteralPath artifacts\pack\host.rc -Value $rc -Encoding Ascii
    $res="$PWD\artifacts\pack\$product.res"
    & $compiler.FullName /nologo /i dist /i desktop /i artifacts\pack /fo $res artifacts\pack\host.rc
    if($LASTEXITCODE){throw 'Could not embed installer files'}
    # Cargo does not track the contents of linker inputs passed through -C.
    $resourceHash=(Get-FileHash -LiteralPath $res).Hash
    cargo rustc --locked --release -p rustype-desktop --bin $bin -- -C "metadata=$resourceHash" -C opt-level=z -C "link-arg=$res" -C link-arg=/MANIFEST:NO
    if($LASTEXITCODE){throw 'Installer host build failed'}
    Copy-Item -LiteralPath "target\release\$bin.exe" -Destination "dist\$product.exe"
}finally {$env:RUSTYPE_FEED=$oldFeed; $env:RUSTYPE_VERSION=$oldVersion}
