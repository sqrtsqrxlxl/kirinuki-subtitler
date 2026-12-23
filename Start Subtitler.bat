@echo off
rem Starts the desktop app from this folder, without installing anything.
rem The first time, or after deleting desktop\src-tauri\target, it builds the app.
setlocal
cd /d "%~dp0desktop"
set "APP=%CD%\src-tauri\target\release\subtitler.exe"
if exist "%APP%" goto start

echo Building Subtitler. This takes several minutes the first time.
if exist "src-tauri\bin\llama\llama-server.exe" goto packages
powershell -NoProfile -ExecutionPolicy Bypass -File "scripts\fetch-tools.ps1"
if errorlevel 1 goto failed
:packages
call npm ci
if errorlevel 1 goto failed
call npx tauri build --no-bundle
if errorlevel 1 goto failed

:start
start "" "%APP%"
exit /b 0

:failed
echo.
echo The app could not be built. The reason is in the lines above.
pause
exit /b 1
