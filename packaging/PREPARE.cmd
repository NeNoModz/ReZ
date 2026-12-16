@echo off
rem Prepare shader and pipeline caches without starting the game.
call "%~dp0scripts\START_PACKAGE.cmd" en prepare
exit /b %ERRORLEVEL%
