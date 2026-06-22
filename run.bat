@echo off
:: Запуск лаунчера в режиме разработки (Dev Mode)
:: Starts the launcher in Development Mode
echo Starting NoteBuns Launcher (Dev Mode)...

:: Добавляем пути NodeJS, npm и Cargo в PATH, чтобы предотвратить ошибки "command not found"
:: Append NodeJS, npm and Cargo paths to PATH to prevent "command not found" errors
set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"

:: Запускаем Tauri / Launch Tauri
npx tauri dev
pause
