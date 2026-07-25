@echo off
chcp 65001 >nul
:: =============================================================================
:: Запуск NoteBuns Launcher v4.2.3 (релизная portable-сборка)
:: Launch NoteBuns Launcher v4.2.3 (release portable build)
:: =============================================================================

set "LAUNCHER=releases\NoteBuns-Portable-V4.2.3.exe"

echo [INFO] NoteBuns Launcher v4.2.3 · milkycloud


echo [INFO] Путь / Path: %~dp0%LAUNCHER%
echo.

if not exist "%LAUNCHER%" (
    echo [ERROR] Релизный exe не найден: %LAUNCHER%
    echo [ERROR] Release executable not found: %LAUNCHER%
    echo.
    echo [HINT] Соберите через: npx tauri build --no-bundle --ci
    echo [HINT] НЕ используйте cargo build --release — он включает cfg^(dev^) и localhost:1420
    echo [HINT] Затем скопируйте src-tauri\target\release\NoteBuns.exe в %LAUNCHER%
    echo [HINT] Build with: npx tauri build --no-bundle --ci  ^(NOT cargo build --release^)
    pause
    exit /b 1
)

start "" "%~dp0%LAUNCHER%"
exit /b 0
