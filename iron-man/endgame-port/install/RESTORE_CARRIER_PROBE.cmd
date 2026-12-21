@echo off
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0CARRIER_UPDATE.ps1" -Mode Restore
pause
