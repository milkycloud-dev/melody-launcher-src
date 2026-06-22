@echo off
chcp 65001 >nul
:: =============================================================================
:: Комплексный скрипт настройки и запуска лаунчера в режиме разработки
:: Comprehensive setup and launch script for Development Mode
:: =============================================================================

echo [INFO] Starting NoteBuns Launcher setup and diagnostic script...
echo [INFO] Запуск скрипта настройки и диагностики NoteBuns Launcher...
echo.

:: 1. Добавляем системные пути в PATH / Append system paths to PATH
:: Это предотвращает ошибку "command not found", если системные переменные сбиты
:: This prevents "command not found" errors if system environment variables are broken
set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

:: 2. Проверка NodeJS / Check for NodeJS
echo [1/4] Проверка зависимостей (Node.js/npm)... / Checking dependencies (Node.js/npm)...
where node >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] NodeJS не установлен или не найден в PATH! / NodeJS is not installed or not in PATH!
    echo [ERROR] Пожалуйста, скачайте NodeJS: https://nodejs.org/ / Please download NodeJS: https://nodejs.org/
    pause
    exit /b 1
)

:: 3. Проверка Rust и Cargo / Check for Rust and Cargo
echo [2/4] Проверка зависимостей (Rust/Cargo)... / Checking dependencies (Rust/Cargo)...
where cargo >nul 2>nul
if %ERRORLEVEL% neq 0 (
    echo [ERROR] Rust (Cargo) не установлен или не найден в PATH! / Rust (Cargo) is not installed or not in PATH!
    echo [ERROR] Установите Rust (rustup): https://rustup.rs/ / Install Rust (rustup): https://rustup.rs/
    pause
    exit /b 1
)
echo [OK] Системные зависимости (Node + Rust) найдены. / System dependencies (Node + Rust) found.

:: 4. Установка пакетов NPM / Install NPM packages
echo [3/4] Проверка локальных NPM зависимостей... / Checking local NPM dependencies...
if not exist "node_modules\" (
    echo [WARN] Папка node_modules не найдена. Начинаю автоматическую установку...
    echo [WARN] node_modules folder not found. Starting automatic installation...
    call npm install
    if %ERRORLEVEL% neq 0 (
        echo [ERROR] Ошибка при установке NPM пакетов! / Error installing NPM packages!
        pause
        exit /b 1
    )
    echo [OK] Пакеты успешно установлены. / Packages successfully installed.
) else (
    echo [OK] NPM пакеты уже установлены. / NPM packages are already installed.
)

:: 5. Запуск Tauri / Launch Tauri
echo.
echo [4/4] Все проверки пройдены! Запускаю процесс Tauri... / All checks passed! Starting Tauri process...
echo =============================================================================
npx tauri dev

:: Если процесс упал, оставляем окно открытым, чтобы прочитать ошибку
:: If the process crashes, keep the window open to read the error
if %ERRORLEVEL% neq 0 (
    echo.
    echo [ERROR] Процесс завершился с ошибкой (код %ERRORLEVEL%). / Process exited with an error (code %ERRORLEVEL%).
    pause
)
