@echo off
cd /d "%~dp0"
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0PLAYER_FLIGHT_UPDATE.ps1" -Mode Restore
if errorlevel 1 echo Update failed. Read the error above.
pause
