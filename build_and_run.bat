@echo off
chcp 65001 >nul
setlocal
cd /d "%~dp0"

set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"
set "LAUNCHER=src-tauri\target\release\NoteBuns.exe"

echo [1/4] Checking Node.js...
where node >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] NodeJS is not installed or not in PATH!
    pause
    exit /b 1
)

echo [2/4] Checking Rust/Cargo...
where cargo >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Rust / Cargo is not installed or not in PATH!
    pause
    exit /b 1
)

echo [3/4] Checking NPM dependencies...
if not exist "node_modules\" (
    echo [WARN] node_modules missing, running npm ci...
    call npm ci
    if errorlevel 1 (
        echo [ERROR] npm ci failed.
        pause
        exit /b 1
    )
)

echo [4/4] Building release launcher. The first build takes about 15 minutes, later ones 2-5.
call npx tauri build --no-bundle --ci
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Build failed, see the output above.
    pause
    exit /b 1
)

if not exist "%LAUNCHER%" (
    echo [ERROR] Build finished but %LAUNCHER% is missing.
    pause
    exit /b 1
)

echo [INFO] Starting %LAUNCHER%
start "" "%~dp0%LAUNCHER%"
exit /b 0
