@echo off
chcp 65001 >nul
:: =============================================================================
:: Запуск NoteBuns Launcher (релизная portable-сборка)
:: Launch NoteBuns Launcher (release portable build)
::
:: Версия задаётся ОДНОЙ переменной ниже. Раньше она была продублирована в
:: четырёх местах, включая имя exe, и при выпуске новой версии скрипт молча
:: продолжал искать старый файл.
::
:: The version is set by the SINGLE variable below. It used to be duplicated in
:: four places, including the exe name, so on a new release this script silently
:: kept looking for the old file.
:: =============================================================================

set "VERSION=5.0.1"
set "LAUNCHER=releases\NoteBuns-Portable-V%VERSION%.exe"

echo [INFO] NoteBuns Launcher v%VERSION% · milkycloud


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
