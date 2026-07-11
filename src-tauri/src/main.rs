// =============================================================================
// Главный модуль лаунчера NoteBuns / NoteBuns Launcher Main Module
// =============================================================================
//
// Точка входа приложения. Управляет:
// Application entry point. Manages:
//   - Регистрацией Tauri-команд / Tauri command registration
//   - Окном приложения (показ/скрытие) / Application window (show/hide)
//   - Пайплайном запуска игры / Game launch pipeline
//   - Обновлением лаунчера / Launcher self-update
//   - Фоновым мониторингом целостности модов / Background mod integrity monitoring
//   - Логированием / Logging
// =============================================================================

#![windows_subsystem = "windows"]

mod error;
mod java;
mod launcher;
mod minecraft;
mod utils;
mod twitch;

use crate::error::{set_global_error, GLOBAL_ERROR};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager,
};

#[cfg(target_os = "windows")]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt;

// =============================================================================
// Структуры событий / Event Structures
// =============================================================================

/// Событие статуса запуска, транслируемое во фронтенд.
/// Launch status event, broadcast to the frontend.
#[derive(Serialize, Clone)]
pub struct LaunchEvent {
    /// Текстовый статус для отображения / Status text for display
    pub status: String,
    /// Прогресс в процентах (0-100) / Progress percentage (0-100)
    pub progress: u8,
    /// Скорость загрузки в MB/s / Download speed in MB/s
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_mb_s: Option<f64>,
    /// Оставшееся время в секундах / Remaining time in seconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    /// Скачано MB / Downloaded MB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded_mb: Option<f64>,
    /// Всего MB / Total MB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_mb: Option<f64>,
}

/// Структура новостной записи.
/// News item structure.
#[derive(Serialize, Deserialize, Clone)]
pub struct NewsItem {
    pub title: String,
    pub description: String,
    pub image: String,
    pub link: String,
}

// =============================================================================
// Глобальная ошибка / Global Error
// =============================================================================

/// Читает последнее сообщение об ошибке из глобального состояния
fn get_last_error_value() -> String {
    GLOBAL_ERROR.read().unwrap().clone().unwrap_or_default()
}

/// Записывает новую ошибку в глобальное состояние и возвращает её же
fn set_client_error(message: impl Into<String>) -> String {
    let message = message.into();
    set_global_error(message.clone());
    message
}

/// Возвращает текущую метку времени (Unix, секунды) для обхода кэша.
/// GitHub raw кэширует ответы ~5 минут; добавляя `?t=<ts>`, мы гарантированно
/// получаем свежую версию файла, а не устаревшую из CDN.
/// Returns the current Unix timestamp (seconds) for cache busting.
/// GitHub raw caches responses for ~5 minutes; by appending `?t=<ts>` we always
/// get a fresh version of the file instead of a stale one from the CDN.
fn cache_bust_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// =============================================================================
// Эмиттеры событий / Event Emitters
// =============================================================================

/// Отправить простое событие статуса (без данных о скорости).
/// Emit a simple status event (without speed data).
pub fn emit_launch(app: &AppHandle, status: impl Into<String>, progress: u8) {
    let _ = app.emit(
        "launch-status",
        LaunchEvent {
            status: status.into(),
            progress,
            speed_mb_s: None,
            eta_seconds: None,
            downloaded_mb: None,
            total_mb: None,
        },
    );
}

/// Отправить расширенное событие статуса (с данными о скорости, ETA, объёме).
/// Emit an extended status event (with speed, ETA, volume data).
pub fn emit_launch_ext(app: &AppHandle, status: impl Into<String>, progress: u8, speed: f64, eta: u64, dl: f64, total: f64) {
    let _ = app.emit(
        "launch-status",
        LaunchEvent {
            status: status.into(),
            progress,
            speed_mb_s: Some(speed),
            eta_seconds: Some(eta),
            downloaded_mb: Some(dl),
            total_mb: Some(total),
        },
    );
}

// =============================================================================
// Управление окном / Window Management
// =============================================================================

/// Показать главное окно лаунчера.
/// Show the main launcher window.
fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Скрыть главное окно лаунчера.
/// Hide the main launcher window.
fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

// =============================================================================
// Tauri-команды / Tauri Commands
// =============================================================================

/// Получить последнюю ошибку (для отображения в UI).
/// Get the last error (for UI display).
#[tauri::command]
fn get_last_error() -> String {
    get_last_error_value()
}

/// Проверить наличие обновления лаунчера через GitHub API.
/// Check for a launcher update via GitHub API.
#[tauri::command]
async fn check_launcher_update(app: AppHandle) -> Result<Option<String>, String> {
    let release = utils::fetchmanifest::fetch_github_release().await;

    let release = match release {
        Some(r) => r,
        _ => return Ok(None),
    };

    let current = app.package_info().version.to_string();
    let remote = release.tag_name.trim_start_matches(|c| c == 'v' || c == 'V').trim().to_string();
    if !remote.is_empty() && current != remote {
        Ok(Some(remote))
    } else {
        Ok(None)
    }
}

/// Скачать и установить обновление лаунчера (Windows/Linux).
/// Эта функция запускается, когда версия в манифесте GitHub новее локальной версии.
/// После успешного скачивания, лаунчер создает временный скрипт (.bat или .sh)
/// который закрывает старый лаунчер, заменяет файл и запускает новый лаунчер.
async fn perform_launcher_update(
    app: &AppHandle, release: &utils::fetchmanifest::GithubRelease,
) -> Result<(), String> {
    // В будущем здесь можно добавить SHA-256 проверку файла обновления
    let expected_sha: Option<String> = None;

    // Определяем суффикс исполняемого файла для текущей ОС
    // Determine file suffix for the current OS
    #[cfg(target_os = "windows")]
    let suffix = ".exe";
    #[cfg(target_os = "linux")]
    let suffix = "AppImage";

    let update_url = release.assets.iter()
        .find(|a| a.name.ends_with(suffix))
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();

    if update_url.is_empty() {
        return Err("В релизе на GitHub отсутствует файл для вашей ОС".to_string());
    }

    // Получаем абсолютный путь к текущему исполняемому файлу лаунчера
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к лаунчеру: {}", e))?;

    // Путь к папке временных файлов ОС (Temp / /tmp)
    let tmp_dir = std::env::temp_dir();
    let update_path = tmp_dir.join("NoteBuns.update");

    emit_launch(app, "Скачивание обновления...", 10);

    let client = utils::fetchmanifest::build_download_client()?;
    let resp = client
        .get(&update_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки обновления: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер вернул ошибку: {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения обновления: {}", e))?;

    tokio::fs::write(&update_path, &bytes)
        .await
        .map_err(|e| format!("Ошибка сохранения обновления: {}", e))?;

    // Проверка SHA-256 обновления (если доступна)
    // Verify SHA-256 of the update (if available)
    if let Some(sha) = expected_sha {
        if !sha.is_empty() {
            emit_launch(app, "Проверка обновления...", 12);
            let valid = crate::utils::hash::verify_hash(update_path.to_str().unwrap_or(""), &sha)
                .await
                .unwrap_or(false);

            if !valid {
                let _ = tokio::fs::remove_file(&update_path).await;
                return Err("Контрольная сумма обновления лаунчера не совпала".to_string());
            }
        }
    }

    emit_launch(app, "Применение обновления...", 14);

    // Создаём скрипт для замены исполняемого файла после закрытия лаунчера.
    // Это необходимо, т.к. запущенный .exe нельзя перезаписать на Windows (файл заблокирован ОС).
    #[cfg(target_os = "windows")]
    {
        let upd = update_path.to_string_lossy().to_string(); // Новый скачанный лаунчер
        let exe = current_exe.to_string_lossy().to_string(); // Текущий запущенный лаунчер
        let bat = format!(
            "@echo off\r\ntimeout /t 2 /nobreak >nul\r\nmove /y \"{}\" \"{}\"\r\nstart \"\" \"{}\"\r\n",
            upd, exe, exe
        );
        let bat_path = tmp_dir.join("NoteBuns_update.bat");
        std::fs::write(&bat_path, bat).map_err(|e| format!("Ошибка создания скрипта: {}", e))?;
        tokio::process::Command::new("cmd")
            .args(["/C", bat_path.to_str().unwrap_or("")])
            .spawn()
            .map_err(|e| format!("Ошибка запуска скрипта: {}", e))?;
    }

    #[cfg(target_os = "linux")]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&update_path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Ошибка прав: {}", e))?;
        let upd = update_path.to_string_lossy().to_string();
        let exe = current_exe.to_string_lossy().to_string();
        let sh = format!(
            "#!/bin/sh\nsleep 2\nmv -f \"{}\" \"{}\"\nexec \"{}\"\n",
            upd, exe, exe
        );
        let sh_path = tmp_dir.join("NoteBuns_update.sh");
        std::fs::write(&sh_path, &sh).map_err(|e| format!("Ошибка создания скрипта: {}", e))?;
        std::fs::set_permissions(&sh_path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Ошибка прав на скрипт: {}", e))?;
        tokio::process::Command::new("sh")
            .arg(sh_path.to_str().unwrap_or(""))
            .spawn()
            .map_err(|e| format!("Ошибка запуска скрипта: {}", e))?;
    }

    app.exit(0);
    Ok(())
}

/// Tauri-команда для запуска обновления лаунчера.
/// Tauri command to trigger a launcher update.
#[tauri::command]
async fn do_launcher_update(app: AppHandle) -> Result<(), String> {
    let release = utils::fetchmanifest::fetch_github_release().await
        .ok_or_else(|| "Не удалось получить информацию о релизе с GitHub".to_string())?;

    perform_launcher_update(&app, &release).await
}

/// Вставить или заменить JVM-свойство (-D...) в массив аргументов.
/// Если свойство уже существует, оно удаляется и заменяется новым.
fn insert_or_replace_jvm_property(command: &mut Vec<String>, key: &str, value: &str) {
    let prefix = format!("-D{}=", key);
    // Удаляем все старые аргументы с таким ключом
    command.retain(|arg| !arg.starts_with(&prefix));

    let arg = format!("{}{}", prefix, value);
    let pos = command
        .iter()
        .position(|arg| arg == "-cp" || arg == "-classpath")
        .unwrap_or(1);

    if pos <= command.len() {
        command.insert(pos, arg);
    } else {
        command.push(arg);
    }
}

// =============================================================================
// Пайплайн запуска игры / Game Launch Pipeline
// =============================================================================

/// Главная Tauri-команда запуска игры. Вызывается из фронтенда при нажатии на кнопку "Играть".
/// Обёртка над `execute_launch_pipeline`, которая перехватывает ошибки 
/// и показывает их пользователю, а также возвращает окно лаунчера обратно в случае падения игры.
#[tauri::command]
async fn start_game(app: AppHandle) -> Result<(), String> {
    match execute_launch_pipeline(&app).await {
        Ok(_) => Ok(()),
        Err(e) => {
            let e = set_client_error(e);
            let _ = app.emit("launch-error", &e);
            show_main_window(&app);
            Err(e)
        }
    }
}

/// Основной пайплайн запуска игры. Последовательность:
/// Main game launch pipeline. Sequence:
///
/// 1. Загрузка конфигурации и проверка никнейма
///    Load configuration and validate username
/// 2. Получение манифеста (GitHub → сервер fallback)
///    Fetch manifest (GitHub → server fallback)
/// 3. Проверка обновлений лаунчера
///    Check for launcher updates
/// 4. Проверка/скачивание Java
///    Check/download Java
/// 5. Синхронизация файлов клиента
///    Synchronize client files
/// 6. Проверка ванильных библиотек
///    Check vanilla libraries
/// 7. Построение JVM-команды и запуск Minecraft
///    Build JVM command and launch Minecraft
/// 8. Фоновый мониторинг целостности модов
///    Background mod integrity monitoring
async fn execute_launch_pipeline(app: &AppHandle) -> Result<(), String> {
    // --- Шаг 1: Загрузка конфигурации / Step 1: Load configuration ---
    let config = crate::launcher::config::get_config(app.clone());
    let remote_config = crate::launcher::config::get_remote_config(app.clone());
    let app_version = app.package_info().version.to_string();
    let game_dir = config.get_absolute_game_dir(app);

    // Проверка никнейма. Предотвращает баг "MissingName" —
    // когда пустой username проходил в JVM аргументы.
    // Username validation. Prevents the "MissingName" bug —
    // when an empty username leaked into JVM args.
    if config.username.len() < 3 {
        return Err("Введите никнейм (минимум 3 символа)".to_string());
    }

    // --- Шаг 2: Получение манифеста / Step 2: Fetch manifest ---
    emit_launch(app, "Получение манифеста...", 5);

    // Единый зашифрованный манифест из /cloud. Основной источник — сервер,
    // резервный — GitHub raw. К URL добавляем метку времени `?t=<ts>`, чтобы
    // обойти 5-минутный CDN-кэш GitHub и промежуточные кэши.
    // Unified encrypted manifest from /cloud. Primary source — server, fallback —
    // GitHub raw. We append a timestamp `?t=<ts>` to bypass GitHub's 5-minute CDN
    // cache and any intermediate caches.
    let manifest_future = async {
        let ts = cache_bust_ts();
        // Попытка 1: сервер /cloud (основной) / Attempt 1: server /cloud (primary)
        let primary = format!("https://download.inflexus.world/cloud/manifest.json?t={}", ts);
        let mut res = utils::fetchmanifest::fetch_encrypted_manifest(&primary).await;

        // Попытка 2: GitHub raw (резервный) / Attempt 2: GitHub raw (fallback)
        if res.is_err() {
            tracing::warn!("Основной манифест недоступен, пробуем GitHub...");
            let fallback = format!(
                "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/cloud/manifest.json?t={}",
                ts
            );
            res = utils::fetchmanifest::fetch_encrypted_manifest(&fallback).await;
        }
        res
    };

    let release_future = utils::fetchmanifest::fetch_github_release();

    let (manifest_result, release_result) = tokio::join!(manifest_future, release_future);

    let manifest_data = manifest_result.map_err(|e| set_client_error(e))?;

    // --- Шаг 3: Проверка обновлений лаунчера / Step 3: Check launcher updates ---
    if let Some(release) = release_result {
        let remote_version = release.tag_name.trim_start_matches(|c| c == 'v' || c == 'V').trim().to_string();
        if !remote_version.is_empty() && app_version.as_str() != remote_version {
            emit_launch(app, "Загрузка обновления лаунчера...", 7);
            if let Err(e) = perform_launcher_update(app, &release).await {
                eprintln!("Обновление лаунчера не удалось: {}", e);
            } else {
                return Ok(());
            }
        }
    }

    // --- Шаг 4: Проверка/скачивание Java / Step 4: Check/download Java ---
    #[cfg(target_os = "windows")]
    let (java_url, java_hash, archive_name) = {
        let jm = manifest_data
            .java_windows
            .as_ref()
            .ok_or_else(|| set_client_error("В manifest отсутствует блок Java для Windows"))?;
        (
            jm.urls
                .first()
                .cloned()
                .ok_or_else(|| set_client_error("В manifest отсутствует ссылка на Java для Windows"))?,
            jm.hash.clone(),
            "java.zip",
        )
    };

    #[cfg(target_os = "linux")]
    let (java_url, java_hash, archive_name) = {
        let jm = manifest_data
            .java_linux
            .as_ref()
            .ok_or_else(|| set_client_error("В manifest отсутствует блок Java для Linux"))?;
        (
            jm.urls
                .first()
                .cloned()
                .ok_or_else(|| set_client_error("В manifest отсутствует ссылка на Java для Linux"))?,
            jm.hash.clone(),
            "java.tar.gz",
        )
    };

    let java_archive_path = game_dir.join(archive_name);
    let java_dest_dir = game_dir.join("runtime").join("java");
    let java_dest_str = java_dest_dir
        .to_str()
        .ok_or_else(|| set_client_error("Некорректный путь распаковки Java"))?;

    emit_launch(app, "Проверка Java...", 15);

    // Проверяем, есть ли уже распакованная Java с правильным хэшем
    // Check if Java is already extracted with the correct hash
    if !java::download::check_extracted_java(java_dest_str, &java_hash) {
        emit_launch(app, "Загрузка Java...", 18);
        if !java::download::download_java(
            &java_url,
            java_archive_path
                .to_str()
                .ok_or_else(|| set_client_error("Некорректный путь к архиву Java"))?,
            &java_hash,
            manifest_data.fallbacks.as_ref().and_then(|f| {
                #[cfg(target_os = "windows")]
                { f.java_windows.as_deref() }
                #[cfg(target_os = "linux")]
                { f.java_linux.as_deref() }
                #[cfg(target_os = "macos")]
                { f.java_macos.as_deref() }
            }),
        )
        .await
        {
            let err = get_last_error_value();
            return Err(if err.is_empty() {
                set_client_error("Не удалось загрузить Java")
            } else {
                set_client_error(err)
            });
        }

        emit_launch(app, "Распаковка Java...", 30);
        java::download::extract_java(
            java_archive_path
                .to_str()
                .ok_or_else(|| set_client_error("Некорректный путь к архиву Java"))?,
            java_dest_str,
            &java_hash,
        )
        .map_err(|e| set_client_error(format!("Ошибка распаковки Java: {}", e)))?;
    }

    let java_bin = java::download::find_java_bin(&java_dest_dir)
        .ok_or_else(|| set_client_error("Не удалось найти бинарник Java после распаковки"))?;

    // --- Шаг 5: Синхронизация файлов клиента / Step 5: Synchronize client files ---
    // Списки архивов и файлов теперь лежат прямо в едином манифесте (manifest_data),
    // отдельного запроса за index.json больше нет.
    // Archive and file listings now live directly in the unified manifest
    // (manifest_data); there is no longer a separate request for index.json.
    emit_launch(app, "Синхронизация файлов...", 55);

    minecraft::sync::sync_and_download_game(&game_dir, &manifest_data, app, &config, manifest_data.fallbacks.as_ref())
        .await
        .map_err(|e| set_client_error(format!("Ошибка синхронизации: {}", e)))?;

    // --- Шаг 6: Проверка ванильных библиотек / Step 6: Check vanilla libraries ---
    emit_launch(app, "Проверка ванильных библиотек...", 90);
    crate::minecraft::sync::download_missing_vanilla_libraries(&game_dir, app).await
        .map_err(|e| set_client_error(format!("Ошибка докачки библиотек: {}", e)))?;

    // --- Шаг 7: Построение JVM-команды / Step 7: Build JVM command ---
    emit_launch(app, "Подготовка запуска...", 92);

    let command = minecraft::launch::build_launch_command(
        java_bin
            .to_str()
            .ok_or_else(|| set_client_error("Некорректный путь к бинарнику Java"))?,
        &game_dir,
        &config.username,
        None,
        "NoteBuns",
        &app_version,
        config.memory_mb as usize,
        config.width,
        config.height,
        config.fullscreen,
        &remote_config.java_args,
    )
    .map_err(|e| set_client_error(format!("Ошибка построения команды: {}", e)))?;

    emit_launch(app, "Запуск Minecraft...", 100);

    // --- Шаг 8: Запуск игры и мониторинг / Step 8: Launch game and monitor ---
    // Скрываем окно лаунчера — он работает в фоне, пока игра запущена
    // Hide the launcher window — it runs in the background while the game is running
    hide_main_window(app);

    // Инициализация процесса Minecraft (Java)
    let mut cmd = tokio::process::Command::new(&command[0]);
    cmd.args(&command[1..]); // Добавляем все JVM и Game аргументы
    cmd.current_dir(&game_dir); // Рабочая папка - директория игры

    // CREATE_NO_WINDOW (0x08000000) — скрыть консольное окно на Windows
    // CREATE_NO_WINDOW (0x08000000) — hide console window on Windows
    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000);
    }

    // Перенаправление stdout/stderr игры в файл для диагностики
    // Redirect game stdout/stderr to a file for diagnostics
    let log_path = game_dir.join("launcher_debug_game.log");
    let log_file = std::fs::File::create(&log_path).unwrap_or_else(|_| {
        std::fs::File::create("launcher_debug_game_fallback.log").unwrap()
    });

    let mut child = cmd
        .stdout(log_file.try_clone().unwrap()) // Пишем стандартный вывод (system.out)
        .stderr(log_file)                      // Пишем поток ошибок (system.err)
        .spawn()                               // Запускаем процесс не блокируя лаунчер
        .map_err(|e| {
            show_main_window(app);
            set_client_error(format!("Не удалось запустить игру: {}", e))
        })?;

    tracing::info!("Minecraft запущен. Переход в фоновый режим ожидания...");

    // Фоновая задача: мониторинг процесса игры.
    // Background task: game process monitoring.
    // - Каждые 2 секунды проверяем, жив ли процесс
    //   Every 2 seconds, check if the process is alive
    // - Каждые 60 секунд (30 тиков × 2 сек) — проверка целостности модов
    //   Every 60 seconds (30 ticks × 2 sec) — mod integrity check
    // - При закрытии игры — показываем окно лаунчера (НЕ выход!)
    //   On game close — show launcher window (NOT exit!)
    let app_handle = app.clone();
    let game_dir_clone = game_dir.clone();
    let manifest_clone = manifest_data.clone();

    tokio::spawn(async move {
        let mut checks = 0;
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;

            match child.try_wait() {
                Ok(Some(_status)) => {
                    // Игра закрыта нормально — показываем лаунчер обратно
                    // Game closed normally — show the launcher window again
                    tracing::info!("Игра закрыта. Показываем лаунчер.");
                    show_main_window(&app_handle);
                    // Уведомляем фронтенд что игра закрылась
                    // Notify frontend that the game has closed
                    let _ = app_handle.emit("game-closed", ());
                    break;
                }
                Ok(None) => {
                    // Игра ещё работает / Game still running
                    checks += 1;
                    if checks >= 30 {
                        checks = 0;
                        // Проверка целостности модов (античит)
                        // Mod integrity verification (anti-cheat)
                        // Если файлы модов были изменены во время игры —
                        // принудительно закрываем игру и показываем ошибку.
                        // If mod files were modified while the game is running —
                        // force-close the game and show an error.
                        let intact = crate::minecraft::sync::verify_mods_integrity(&game_dir_clone, &manifest_clone).await;
                        if !intact {
                            tracing::error!("Обнаружена подмена ресурсов модов! Принудительное закрытие игры.");
                            let _ = child.kill().await;

                            use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
                            app_handle.dialog()
                                .message("Моды были изменены во время игры. Это запрещено. Игра будет закрыта.")
                                .title("Ошибка безопасности")
                                .kind(MessageDialogKind::Error)
                                .show(move |_| {
                                    app_handle.exit(0);
                                });
                            break;
                        }
                    }
                }
                Err(e) => {
                    tracing::error!("Ошибка ожидания процесса игры: {}", e);
                    show_main_window(&app_handle);
                    let _ = app_handle.emit("game-closed", ());
                    break;
                }
            }
        }
    });

    Ok(())
}

// =============================================================================
// Открытие папок / Folder Opening
// =============================================================================

/// Открыть системную папку пользователя в файловом менеджере ОС (Проводник, Nautilus, Finder)
/// Например: папка со скриншотами, модами или ресурсами.
#[tauri::command]
fn open_folder(folder: String) -> Result<(), String> {
    // Получаем путь к AppData/Local или ~/.local/share
    let base = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns");
    let target = base.join(folder);
    if !target.exists() {
        return Err("Папка еще не существует (игра не установлена)".into());
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// =============================================================================
// Точка входа / Entry Point
// =============================================================================

fn main() {
    // Фикс для WebKitGTK на некоторых конфигурациях Linux
    // Fix for WebKitGTK on some Linux configurations
    #[cfg(target_os = "linux")]
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");

    // Инициализация логирования в файл launcher.log
    // Initialize logging to launcher.log file
    let log_dir = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns");
    let _ = std::fs::create_dir_all(&log_dir);
    let file_appender = tracing_appender::rolling::never(log_dir, "launcher.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
    // Leak the guard so logging continues until process exits
    Box::leak(Box::new(_guard));

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing::Level::INFO.into())
                .from_env_lossy(),
        )
        .with_writer(non_blocking)
        .with_ansi(false)
        .init();

    tracing::info!("NoteBuns Launcher started");

    // Сборка Tauri-приложения с регистрацией всех плагинов и команд
    // Build the Tauri application with all plugins and commands registered
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        // Защита от запуска нескольких копий лаунчера
        // Prevent running multiple launcher instances
        .plugin(tauri_plugin_single_instance::init(
            |app: &AppHandle, _args: Vec<String>, _cwd: String| {
                show_main_window(app);
            },
        ))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api: _, .. } = event {
                        std::process::exit(0);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_last_error,
            start_game,
            check_launcher_update,
            do_launcher_update,
            // Пользовательские настройки / User settings
            crate::launcher::config::get_config,
            crate::launcher::config::save_config,
            // Серверные настройки / Server settings (read-only)
            crate::launcher::config::get_remote_config,
            crate::launcher::config::fetch_remote_settings,
            open_folder,
            twitch::status::check_broadcast,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
