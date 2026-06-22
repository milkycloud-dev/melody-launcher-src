#!/bin/bash
# =============================================================================
# Комплексный скрипт настройки и запуска лаунчера в режиме разработки (Linux/macOS)
# Comprehensive setup and launch script for Development Mode (Linux/macOS)
# =============================================================================

echo -e "\033[1;34m[INFO]\033[0m Starting NoteBuns Launcher setup and diagnostic script..."
echo -e "\033[1;34m[INFO]\033[0m Запуск скрипта настройки и диагностики NoteBuns Launcher..."
echo ""

# 1. Добавляем Cargo в PATH (стандартный путь установки)
# Append Cargo to PATH (standard installation path)
export PATH="$PATH:$HOME/.cargo/bin"

# 2. Проверка NodeJS и npm / Check for NodeJS and npm
echo -e "[1/4] Проверка зависимостей (Node.js/npm)... / Checking dependencies (Node.js/npm)..."
if ! command -v node &> /dev/null; then
    echo -e "\033[1;31m[ERROR]\033[0m NodeJS не установлен или не найден в PATH! / NodeJS is not installed or not in PATH!"
    echo -e "\033[1;31m[ERROR]\033[0m Установите NodeJS (например: sudo apt install nodejs npm) / Install NodeJS (e.g., sudo apt install nodejs npm)"
    exit 1
fi

if ! command -v npm &> /dev/null; then
    echo -e "\033[1;31m[ERROR]\033[0m npm не найден! / npm not found!"
    exit 1
fi
echo -e "\033[1;32m[OK]\033[0m NodeJS и npm найдены. / NodeJS and npm found."

# 3. Проверка Rust и Cargo / Check for Rust and Cargo
echo -e "[2/4] Проверка зависимостей (Rust/Cargo)... / Checking dependencies (Rust/Cargo)..."
if ! command -v cargo &> /dev/null; then
    echo -e "\033[1;31m[ERROR]\033[0m Rust (Cargo) не установлен или не найден в PATH! / Rust (Cargo) is not installed or not in PATH!"
    echo -e "\033[1;31m[ERROR]\033[0m Выполните команду / Run the command: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi
echo -e "\033[1;32m[OK]\033[0m Системные зависимости (Node + Rust) найдены. / System dependencies (Node + Rust) found."

# 4. Установка пакетов NPM / Install NPM packages
echo -e "[3/4] Проверка локальных NPM зависимостей... / Checking local NPM dependencies..."
if [ ! -d "node_modules" ]; then
    echo -e "\033[1;33m[WARN]\033[0m Папка node_modules не найдена. Начинаю автоматическую установку..."
    echo -e "\033[1;33m[WARN]\033[0m node_modules folder not found. Starting automatic installation..."
    npm install
    if [ $? -ne 0 ]; then
        echo -e "\033[1;31m[ERROR]\033[0m Ошибка при установке NPM пакетов! / Error installing NPM packages!"
        exit 1
    fi
    echo -e "\033[1;32m[OK]\033[0m Пакеты успешно установлены. / Packages successfully installed."
else
    echo -e "\033[1;32m[OK]\033[0m NPM пакеты уже установлены. / NPM packages are already installed."
fi

# 5. Запуск Tauri / Launch Tauri
echo ""
echo -e "[4/4] Все проверки пройдены! Запускаю процесс Tauri... / All checks passed! Starting Tauri process..."
echo "============================================================================="
npx tauri dev

# Если процесс упал, выводим ошибку
# If the process crashes, output the error
if [ $? -ne 0 ]; then
    echo ""
    echo -e "\033[1;31m[ERROR]\033[0m Процесс завершился с ошибкой. / Process exited with an error."
fi
