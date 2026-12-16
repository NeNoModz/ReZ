@echo off
rem ReZ: double-click entry point for PLAY.cmd and PREPARE.cmd.
rem %1 is retained for compatibility; %2 = play | prepare. English only.
rem Play: checks PowerShell 7 and the x64 Visual C++ runtime, asks the game folder once and keeps it
rem in game-folder.txt beside rez-engine.exe, then starts scripts\PLAY_AMD.ps1 (reverb bypass on).
rem Prepare: scripts\PREPARE_AMD.ps1 with the same folder and switches (the pipeline cache's identity).
rem No delayed expansion and no parenthesised blocks around paths: folder names may hold ! ( ) &.
setlocal EnableExtensions DisableDelayedExpansion
set "LANG_=en"
set "MODE_=%~2"
if "%MODE_%"=="" set "MODE_=play"
set "ROOT=%~dp0.."
for %%I in ("%ROOT%") do set "ROOT=%%~fI"
set "FOLDER_FILE=%ROOT%\game-folder.txt"

if not exist "%ROOT%\rez-engine.exe" goto no_exe
if not exist "%ROOT%\D3D12\D3D12Core.dll" goto no_dlls
if not exist "%ROOT%\fsr\amd_fidelityfx_loader_dx12.dll" goto no_dlls

where pwsh.exe >nul 2>nul
if errorlevel 1 goto no_pwsh

reg query "HKLM\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\X64" /v Installed >nul 2>nul
if not errorlevel 1 goto vc_ok
reg query "HKLM\SOFTWARE\WOW6432Node\Microsoft\VisualStudio\14.0\VC\Runtimes\X64" /v Installed >nul 2>nul
if errorlevel 1 goto no_vc
:vc_ok

rem Play and prepare pass the same switches, so the first start reuses what PREPARE made.
set "REZ_LAUNCHER_SWITCHES=REVERB_BYPASS=1"
if /i "%MODE_%"=="prepare" goto prepare

set "GAMEDIR="
set "ASKED=0"
if exist "%FOLDER_FILE%" set /p GAMEDIR=<"%FOLDER_FILE%"
if defined GAMEDIR if exist "%GAMEDIR%\game_scarlett_master.exe" goto play

:ask
echo.
echo Game folder: type or drag here the folder that contains game_scarlett_master.exe and press Enter.
set "GAMEDIR="
set /p GAMEDIR=^>
set /a ASKED+=1
rem Three empty answers (input closed): give up instead of asking for ever.
if not defined GAMEDIR if %ASKED% GEQ 3 goto no_folder
if not defined GAMEDIR goto ask
set "GAMEDIR=%GAMEDIR:"=%"
if "%GAMEDIR:~-1%"=="\" set "GAMEDIR=%GAMEDIR:~0,-1%"
if exist "%GAMEDIR%\game_scarlett_master.exe" goto save
echo game_scarlett_master.exe is not in "%GAMEDIR%".
goto ask
:save
rem Quoted, so a folder name with & or ( ) is written as it is (no newline; set /p reads it back).
<nul set /p "=%GAMEDIR%" > "%FOLDER_FILE%"
echo Saved in game-folder.txt (delete it to choose another folder).

:play
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\PLAY_AMD.ps1" -GameDirectory "%GAMEDIR%"
set "CODE=%ERRORLEVEL%"
if "%CODE%"=="0" goto end
echo.
echo The game ended with code %CODE%. The logs are in %LOCALAPPDATA%\ReZ\amd-preload-v1\logs
pause
goto end

:prepare
set "GAMEDIR="
if exist "%FOLDER_FILE%" set /p GAMEDIR=<"%FOLDER_FILE%"
if defined GAMEDIR set "REZ_GAME_DIR=%GAMEDIR%"
pwsh.exe -NoProfile -ExecutionPolicy Bypass -File "%ROOT%\scripts\PREPARE_AMD.ps1"
set "CODE=%ERRORLEVEL%"
pause
goto end

:no_folder
echo No game folder was given.
set "CODE=1"
pause
goto end

:no_exe
echo rez-engine.exe was not found. Extract the whole ZIP.
set "CODE=1"
pause
goto end

:no_dlls
echo D3D12\D3D12Core.dll or fsr\*.dll is missing. Extract the whole ZIP with its folders.
set "CODE=1"
pause
goto end

:no_pwsh
echo PowerShell 7 (pwsh) is required. Install it with: winget install --id Microsoft.PowerShell
echo or from https://aka.ms/powershell-release?tag=stable and open this file again.
set "CODE=1"
pause
goto end

:no_vc
echo Microsoft Visual C++ Redistributable x64 is required. Install it with: winget install --id Microsoft.VCRedist.2015+.x64
echo or from https://aka.ms/vs/17/release/vc_redist.x64.exe and open this file again.
set "CODE=1"
pause
goto end

:end
endlocal & exit /b %CODE%
