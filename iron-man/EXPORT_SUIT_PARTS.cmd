@echo off
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0EXPORT_GAME_REFERENCES.ps1" -SuitParts %*
if errorlevel 1 echo Export failed. Keep the error above. No game files were changed.
pause
