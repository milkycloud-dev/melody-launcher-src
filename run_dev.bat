@echo off
chcp 65001 >nul
REM =============================================================================
REM NoteBuns Launcher - Check dependencies and run in DEV mode
REM =============================================================================

echo =============================================================================
echo  NoteBuns Minecraft Launcher - DEV Launch
echo =============================================================================
echo [INFO] Checking environment and dependencies...
echo.

set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

echo [1/4] Checking Node.js...
where node >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Node.js is not installed or not in PATH!
    echo [HINT] Install Node.js LTS from https://nodejs.org/
    pause
    exit /b 1
)

echo [2/4] Checking Rust / Cargo...
where cargo >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Rust / Cargo is not installed or not in PATH!
    echo [HINT] Install Rust from https://rustup.rs/
    pause
    exit /b 1
)

echo [3/4] Checking NPM dependencies (node_modules)...
if not exist "node_modules\" (
    echo [WARN] node_modules folder missing. Running npm install...
    call npm install
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] npm install failed!
        pause
        exit /b 1
    )
)

echo [4/4] Starting Tauri dev...
echo =============================================================================
echo [INFO] Dev mode with hot-reload (No production build created).
echo =============================================================================
echo.

call npx tauri dev

if %ERRORLEVEL% neq 0 (
    echo.
    echo [ERROR] Process exited with error code %ERRORLEVEL%.
    pause
    exit /b %ERRORLEVEL%
)
