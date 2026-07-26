@echo off
setlocal
title NoteBuns - Anti-Cheat Whitelist Admin

rem ===========================================================================
rem Launches the anti-cheat whitelist admin console.
rem
rem NOTE: this file is intentionally ASCII-only. cmd.exe parses .bat files in
rem the console OEM codepage, so non-ASCII comments corrupt the parser.
rem Russian documentation lives in README.md instead.
rem ===========================================================================

cd /d "%~dp0"

rem UTF-8 console so the Russian interface of the Python tool renders correctly
chcp 65001 >nul

set "PY="
where py >nul 2>&1 && set "PY=py -3"
if not defined PY (
    where python >nul 2>&1 && set "PY=python"
)
if not defined PY (
    echo [ERROR] Python 3 was not found in PATH.
    echo.
    echo Install Python 3 from https://www.python.org/downloads/
    echo and tick "Add Python to PATH" during setup.
    echo.
    pause
    exit /b 1
)

%PY% -c "import paramiko" >nul 2>&1
if errorlevel 1 (
    echo The paramiko library is required. Installing...
    %PY% -m pip install --quiet paramiko
    if errorlevel 1 (
        echo.
        echo [ERROR] Failed to install paramiko.
        echo Try manually: pip install paramiko
        pause
        exit /b 1
    )
)

%PY% notebuns_admin.py
set "RC=%ERRORLEVEL%"

echo.
pause
exit /b %RC%
