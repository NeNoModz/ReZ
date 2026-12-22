@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0GENESIS_V_SETUP.ps1"
if errorlevel 1 goto failed
echo Ready. Start V_BASELINE.cmd or V_HOT.cmd from this folder.
pause
exit /b 0
:failed
echo Setup failed. Read the error above before testing.
pause
exit /b 1
