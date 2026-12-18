@echo off
setlocal
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0EXPORT_GAME_REFERENCES.ps1" %*
if errorlevel 1 echo Reference export failed. Keep the error above; no Iron Man mod was installed.
pause
