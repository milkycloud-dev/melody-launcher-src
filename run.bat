@echo off
setlocal
cd /d "%~dp0"

set "LAUNCHER="
if exist "src-tauri\target\release\NoteBuns.exe" set "LAUNCHER=src-tauri\target\release\NoteBuns.exe"
if not defined LAUNCHER (
    for /f "delims=" %%F in ('dir /b /o-d "releases\NoteBuns-Portable-*.exe" 2^>nul') do (
        if not defined LAUNCHER set "LAUNCHER=releases\%%F"
    )
)

if not defined LAUNCHER (
    echo [ERROR] No built launcher found.
    echo         build_and_run.bat builds the release launcher and starts it.
    echo         dev.bat starts the launcher in dev mode without a release build.
    pause
    exit /b 1
)

echo [INFO] Starting %LAUNCHER%
start "" "%~dp0%LAUNCHER%"
exit /b 0
