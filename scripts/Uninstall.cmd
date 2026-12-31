@echo off
powershell.exe -NoProfile -STA -ExecutionPolicy Bypass -File "%~dp0Setup.ps1" -Uninstall -ConfirmRemove
if errorlevel 1 pause
