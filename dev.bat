@echo off
chcp 65001 >nul
REM =============================================================================
REM NoteBuns Launcher - Development mode (npx tauri dev)
REM =============================================================================

echo [INFO] Starting NoteBuns Launcher DEV setup...
echo.

set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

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
    echo [WARN] Running npm install...
    call npm install
    if %ERRORLEVEL% neq 0 (
        pause
        exit /b 1
    )
)

echo [4/4] Starting Tauri dev...
echo =============================================================================
call npx tauri dev

if %ERRORLEVEL% neq 0 (
    echo.
    echo [ERROR] Process exited with error code %ERRORLEVEL%.
    pause
    exit /b %ERRORLEVEL%
)
