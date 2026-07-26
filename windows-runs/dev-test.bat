@echo off
setlocal
title NoteBuns - Testing Mode

rem ===========================================================================
rem NoteBuns Launcher - testing mode.
rem
rem Runs the full check suite (TypeScript types, Rust tests, frontend build),
rem then starts the launcher in dev mode with verbose logging.
rem
rem NOTE: this file is intentionally ASCII-only. cmd.exe parses .bat files in
rem the console OEM codepage, so non-ASCII comments corrupt the parser.
rem Russian documentation lives in README.md instead.
rem
rem Flags:
rem     --quick    skip checks, launch immediately
rem     --no-run   run checks only, do not launch
rem ===========================================================================

cd /d "%~dp0\.."

set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

set "QUICK=0"
set "NORUN=0"
for %%A in (%*) do (
    if /i "%%~A"=="--quick"  set "QUICK=1"
    if /i "%%~A"=="--no-run" set "NORUN=1"
)

echo ==========================================================
echo   NoteBuns Launcher - Testing Mode
echo ==========================================================
echo.

echo [1/6] Checking Node.js...
where node >nul 2>nul
if errorlevel 1 (
    echo [ERROR] Node.js not found in PATH
    pause
    exit /b 1
)
for /f "delims=" %%v in ('node --version') do echo       node %%v

echo [2/6] Checking Rust/Cargo...
where cargo >nul 2>nul
if errorlevel 1 (
    echo [ERROR] Rust/Cargo not found in PATH
    pause
    exit /b 1
)
for /f "delims=" %%v in ('cargo --version') do echo       %%v

echo [3/6] Checking node_modules...
if not exist "node_modules\" (
    echo       node_modules missing - running npm install...
    call npm install
    if errorlevel 1 (
        echo [ERROR] npm install failed
        pause
        exit /b 1
    )
) else (
    echo       present
)

if "%QUICK%"=="1" goto run

echo [4/6] TypeScript type check...
call npx tsc --noEmit
if errorlevel 1 (
    echo.
    echo [FAIL] TypeScript errors found. Fix them before testing.
    pause
    exit /b 1
)
echo       types OK

echo [5/6] Rust test suite (sync, migration, anti-cheat whitelist)...
pushd src-tauri
call cargo test --quiet
if errorlevel 1 (
    popd
    echo.
    echo [FAIL] Rust tests failed. Fix them before testing.
    pause
    exit /b 1
)
popd
echo       all tests passed

echo [6/6] Frontend production build...
call npm run build
if errorlevel 1 (
    echo [FAIL] Frontend build failed
    pause
    exit /b 1
)
echo       build OK

echo.
echo ==========================================================
echo   All checks passed
echo ==========================================================
echo.

if "%NORUN%"=="1" (
    echo Skipping launch [--no-run].
    pause
    exit /b 0
)

:run
echo Starting launcher in DEV mode on http://localhost:14320
echo.
echo   Logs: RUST_LOG=debug, backtraces enabled
echo   Press Ctrl+C in this window to stop.
echo.

set "RUST_LOG=debug,NoteBuns=trace"
set "RUST_BACKTRACE=full"
set "NOTEBUNS_TEST_MODE=1"

call npx tauri dev
set "RC=%ERRORLEVEL%"

echo.
echo Launcher exited with code %RC%.
pause
exit /b %RC%
