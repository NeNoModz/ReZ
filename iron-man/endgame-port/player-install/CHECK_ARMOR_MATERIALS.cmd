@echo off
setlocal
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0CHECK_ARMOR_MATERIALS.ps1"
if errorlevel 1 echo Material diagnostic failed. Keep the error above. No game files were changed.
pause
