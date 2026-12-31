#Requires -Version 5.1
param([Parameter(Mandatory=$true)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version)
$ErrorActionPreference='Stop'
$vswhere=Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
$vs=& $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if(!$vs){throw 'Install Visual C++ x64 build tools.'}
$toolset=Join-Path $vs 'Common7\Tools\Launch-VsDevShell.ps1'
$before=Get-Location
try {
    & $toolset -Arch amd64 -HostArch amd64 -SkipAutomaticLocation |Out-Null
    Set-Location -LiteralPath $before
    $numbers=$Version.Replace('.',',')+',0'
    $rc=@"
1 ICON "Rustype.ico"
1 24 "desktop.manifest"
101 RCDATA "SetupUI.exe"
102 RCDATA "payload.zip"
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
   VALUE "FileDescription", "Rustype Setup"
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
    & rc.exe /nologo /i dist /i desktop /i artifacts\pack /fo artifacts\pack\host.res artifacts\pack\host.rc
    if($LASTEXITCODE){throw 'Could not embed installer files'}
    & cl.exe /nologo /utf-8 /std:c++17 /MT /O1 /GL /W3 /EHsc /I "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319" /Foartifacts\pack\SetupHost.obj desktop\SetupHost.cpp /link /LTCG /OPT:REF /OPT:ICF /MANIFEST:NO /SUBSYSTEM:WINDOWS,6.01 /OUT:dist\RustypeSetup.exe artifacts\pack\host.res user32.lib advapi32.lib shell32.lib ole32.lib oleaut32.lib
    if($LASTEXITCODE){throw 'Installer host build failed'}
}finally {Set-Location -LiteralPath $before}
