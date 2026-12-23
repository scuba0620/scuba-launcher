@echo off
title Scuba - engine
if not exist "%~dp0source\scripts\scuba-engine.ps1" (echo The source folder is not beside this file.& pause & exit /b 1)
powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0source\scripts\scuba-engine.ps1" %*
echo.
pause
