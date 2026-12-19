@echo off
setlocal
set "PSModulePath=%SystemRoot%\System32\WindowsPowerShell\v1.0\Modules;%PSModulePath%"
cd /d "%~dp0"
"%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -Command "$ErrorActionPreference='Stop'; $p=Join-Path (Get-Location) 'REZ-Iron-Man-Compatibility.txt'; if(!(Test-Path -LiteralPath $p)){throw 'No report found here. Launch through REZ, enter gameplay and wait 20 seconds first. If still missing, send ViceHook.log.'}; $z=Join-Path (Get-Location) ('REZ-Iron-Man-Report-'+(Get-Date -Format 'yyyyMMdd-HHmmss')+'.zip'); Compress-Archive -LiteralPath $p -DestinationPath $z; Write-Host ('Send this ZIP in chat: '+[IO.Path]::GetFileName($z))"
set "REZ_PROBE_RESULT=%ERRORLEVEL%"
pause
exit /b %REZ_PROBE_RESULT%
