@echo off
echo Starting NoteBuns Launcher (Dev Mode)...
set "PATH=%PATH%;C:\Program Files\nodejs\;%USERPROFILE%\AppData\Roaming\npm;%USERPROFILE%\.cargo\bin;"
npm.cmd run tauri dev
pause
