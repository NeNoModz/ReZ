@echo off
setlocal EnableExtensions DisableDelayedExpansion
if "%~1"=="" (
    "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0EXPORT_HOT_SHADERS.ps1"
) else (
    "%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -ExecutionPolicy Bypass -File "%~dp0EXPORT_HOT_SHADERS.ps1" -CacheDirectory "%~1"
)
pause
