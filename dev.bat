@echo off
chcp 65001 >nul
:: =============================================================================
:: Режим разработки — Tauri dev (Node + Rust + hot reload)
:: Development mode — Tauri dev (Node + Rust + hot reload)
:: =============================================================================

echo [INFO] Starting NoteBuns Launcher DEV setup...
echo [INFO] Запуск скрипта настройки NoteBuns Launcher (DEV)...
echo.

set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

echo [1/4] Проверка Node.js / Checking Node.js...
where node >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] NodeJS не установлен или не найден в PATH!
    pause
    exit /b 1
)

echo [2/4] Проверка Rust/Cargo / Checking Rust/Cargo...
where cargo >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Rust (Cargo) не установлен или не найден в PATH!
    pause
    exit /b 1
)

echo [3/4] Проверка NPM зависимостей / Checking NPM dependencies...
if not exist "node_modules\" (
    echo [WARN] Устанавливаю npm install...
    call npm install
    if %ERRORLEVEL% neq 0 (
        pause
        exit /b 1
    )
)

echo [4/4] Запуск Tauri dev / Starting Tauri dev...
echo =============================================================================
npx tauri dev

if %ERRORLEVEL% neq 0 (
    echo.
    echo [ERROR] Процесс завершился с ошибкой (код %ERRORLEVEL%).
    pause
)
