@echo off
chcp 65001 >nul
:: =============================================================================
:: NoteBuns Admin Newsmaker & Live Launcher Preview Starter
:: =============================================================================

echo [INFO] Starting NoteBuns News Redactor v3.0.1 (Vite Emerald Engine)...
echo.

set "SCRIPT_DIR=%~dp0"
cd /d "%SCRIPT_DIR%"

python --version >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Python is not installed or not in PATH!
    pause
    exit /b 1
)

python news_redactor.py
if %ERRORLEVEL% neq 0 (
    echo [ERROR] News Redactor exited with error code %ERRORLEVEL%.
    pause
    exit /b %ERRORLEVEL%
)

exit /b 0
