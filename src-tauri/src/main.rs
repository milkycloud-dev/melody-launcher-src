#![windows_subsystem = "windows"]

mod error;
mod java;
mod launcher;
mod minecraft;
mod twitch;
mod utils;

use crate::{
    error::{set_global_error, GLOBAL_ERROR},
    twitch::status,
};
use serde::{Deserialize, Serialize};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};

#[cfg(target_os = "windows")]
use std::ffi::OsString;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Serialize, Clone)]
pub struct LaunchEvent {
    pub status: String,
    pub progress: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_mb_s: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded_mb: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_mb: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct NewsItem {
    pub title: String,
    pub description: String,
    pub image: String,
    pub link: String,
}

fn get_last_error_value() -> String {
    GLOBAL_ERROR.read().unwrap().clone().unwrap_or_default()
}

fn set_client_error(message: impl Into<String>) -> String {
    let message = message.into();
    set_global_error(message.clone());
    message
}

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

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

#[tauri::command]
fn get_last_error() -> String {
    get_last_error_value()
}

/// Проверяет наличие обновления лаунчера, сравнивая локальную версию с удаленным `manifest.json`.
/// Checks for a launcher update by comparing the local version with the remote `manifest.json`.
#[tauri::command]
async fn check_launcher_update(app: AppHandle) -> Result<Option<String>, String> {    let config = crate::launcher::config::get_config(app.clone());
    let mut manifest_result = utils::fetchmanifest::fetch_manifest(&config.manifest_url).await;
    if manifest_result.is_none() {
        manifest_result = utils::fetchmanifest::fetch_manifest("https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/manifest.json").await;
    }

    let manifest = match manifest_result {
        Some(m) => m,
        _ => return Ok(None),
    };

    let current = app.package_info().version.to_string();
    let remote = manifest.launcher_version.trim().to_string();
    if current != remote {
        Ok(Some(remote))
    } else {
        Ok(None)
    }
}

/// Загружает и устанавливает обновление лаунчера (Windows/Linux), после чего перезапускает его.
/// Downloads and installs the launcher update (Windows/Linux), then restarts the application.
async fn perform_launcher_update(
    app: &AppHandle,    manifest: &utils::fetchmanifest::Manifest,
) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let (update_url, expected_sha) = (
        manifest.launcher_windows_url.clone(),
        manifest.launcher_windows_sha256.clone(),
    );
    #[cfg(target_os = "linux")]
    let (update_url, expected_sha) = (
        manifest.launcher_linux_url.clone(),
        manifest.launcher_linux_sha256.clone(),
    );

    if update_url.is_empty() {
        return Err("В manifest отсутствует ссылка на обновление лаунчера".to_string());
    }

    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к лаунчеру: {}", e))?;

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

    #[cfg(target_os = "windows")]
    {
        let upd = update_path.to_string_lossy().to_string();
        let exe = current_exe.to_string_lossy().to_string();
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

#[tauri::command]
async fn do_launcher_update(app: AppHandle) -> Result<(), String> {
    let config = crate::launcher::config::get_config(app.clone());
    let mut manifest_result = utils::fetchmanifest::fetch_manifest(&config.manifest_url).await;
    if manifest_result.is_none() {
        println!("Первичный сервер недоступен, пробуем резервный...");
        manifest_result = utils::fetchmanifest::fetch_manifest("https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/manifest.json").await;
    }
    
    let manifest = manifest_result
        .ok_or_else(|| "Не удалось получить manifest.json с обоих серверов".to_string())?;
    perform_launcher_update(&app, &manifest).await
}

#[tauri::command]
async fn fetch_news() -> Result<Vec<NewsItem>, String> {
    let client = crate::utils::fetchmanifest::build_client().map_err(|e| e.to_string())?;
    let response = client
        .get("https://download.inflexus.world/new/news.json")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let news: Vec<NewsItem> = response.json().await.map_err(|e| e.to_string())?;
    Ok(news)
}


fn insert_or_replace_jvm_property(command: &mut Vec<String>, key: &str, value: &str) {
    let prefix = format!("-D{}=", key);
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

/// Главная функция запуска игры. 
/// Выполняет синхронизацию файлов, скачивает Java, генерирует аргументы JVM и запускает Minecraft.
/// The main game launch function. 
/// Performs file synchronization, downloads Java, generates JVM arguments, and launches Minecraft.
#[tauri::command]
async fn start_game(app: AppHandle) -> Result<(), String> {    match execute_launch_pipeline(&app).await {
        Ok(_) => Ok(()),
        Err(e) => {
            let e = set_client_error(e);
            let _ = app.emit("launch-error", &e);
            show_main_window(&app);
            Err(e)
        }
    }
}

async fn execute_launch_pipeline(app: &AppHandle) -> Result<(), String> {
    let config = crate::launcher::config::get_config(app.clone());
    let app_version = app.package_info().version.to_string();
    let game_dir = config.get_absolute_game_dir(app);

    emit_launch(app, "Получение манифеста...", 5);

    let mut manifest_result = utils::fetchmanifest::fetch_manifest(&config.manifest_url).await;
    if manifest_result.is_none() {
        manifest_result = utils::fetchmanifest::fetch_manifest("https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/manifest.json").await;
    }

    let manifest_data = manifest_result
        .ok_or_else(|| {
            let err = get_last_error_value();
            if err.is_empty() {
                set_client_error("Не удалось получить manifest.json")
            } else {
                set_client_error(err)
            }
        })?;

    let remote_version = manifest_data.launcher_version.trim();
    if app_version.as_str() != remote_version {
        emit_launch(app, "Загрузка обновления лаунчера...", 7);
        if let Err(e) = perform_launcher_update(app, &manifest_data).await {
            eprintln!("Обновление лаунчера не удалось: {}", e);
        } else {
            return Ok(());
        }
    }

    #[cfg(target_os = "windows")]
    let (java_url, java_hash, archive_name) = (
        manifest_data
            .java_windows
            .urls
            .first()
            .cloned()
            .ok_or_else(|| set_client_error("В manifest отсутствует ссылка на Java для Windows"))?,
        manifest_data.java_windows.sha256.clone(),
        "java.zip",
    );

    #[cfg(target_os = "linux")]
    let (java_url, java_hash, archive_name) = (
        manifest_data
            .java_linux
            .urls
            .first()
            .cloned()
            .ok_or_else(|| set_client_error("В manifest отсутствует ссылка на Java для Linux"))?,
        manifest_data.java_linux.sha256.clone(),
        "java.tar.gz",
    );

    let java_archive_path = game_dir.join(archive_name);
    let java_dest_dir = game_dir.join("runtime").join("java");
    let java_dest_str = java_dest_dir
        .to_str()
        .ok_or_else(|| set_client_error("Некорректный путь распаковки Java"))?;

    emit_launch(app, "Проверка Java...", 15);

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

    emit_launch(app, "Получение списка файлов...", 45);

    let index_url = manifest_data
        .index_urls
        .first()
        .cloned()
        .ok_or_else(|| set_client_error("В manifest отсутствует index_urls[0]"))?;

    let index_manifest = utils::fetchmanifest::fetch_index(&index_url)
        .await
        .map_err(|e| set_client_error(e.to_string()))?;

    emit_launch(app, "Синхронизация файлов...", 55);

    minecraft::sync::sync_and_download_game(&game_dir, &index_manifest, app, &config, manifest_data.fallbacks.as_ref())
        .await
        .map_err(|e| set_client_error(format!("Ошибка синхронизации: {}", e)))?;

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
        config.auto_connect,
        &config.server_ip,
        &config.server_port,
        &config.java_args,
    )
    .map_err(|e| set_client_error(format!("Ошибка построения команды: {}", e)))?;


    emit_launch(app, "Запуск Minecraft...", 100);


    hide_main_window(app);

    let mut cmd = tokio::process::Command::new(&command[0]);
    cmd.args(&command[1..]);
    cmd.current_dir(&game_dir);

    #[cfg(target_os = "windows")]
    {
        cmd.creation_flags(0x08000000);
    }

    let output = cmd
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .await
        .map_err(|e| {
            show_main_window(app);
            set_client_error(format!("Не удалось запустить игру: {}", e))
        })?;

    show_main_window(app);

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        tracing::error!("=== Minecraft stdout ===\n{}", stdout);
        tracing::error!("=== Minecraft stderr ===\n{}", stderr);
        return Err(set_client_error(format!(
            "Игра завершилась с ошибкой (код {:?}):\n{}",
            output.status.code(),
            if stderr.is_empty() { stdout } else { stderr }
        )));
    }

    Ok(())
}

fn build_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Открыть", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Скрыть", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Выход", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &quit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .expect("Иконка приложения не найдена в tauri.conf.json");

    let _tray = TrayIconBuilder::with_id("main-tray")
        .icon(icon)
        .tooltip("Minecraft Launcher")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => show_main_window(app),
            "hide" => hide_main_window(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event: TrayIconEvent| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(&tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

#[tauri::command]
fn open_folder(folder: String) -> Result<(), String> {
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

fn main() {
    #[cfg(target_os = "linux")]
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");

    // Initialize logging
    let log_dir = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns");
    let _ = std::fs::create_dir_all(&log_dir);
    let file_appender = tracing_appender::rolling::never(log_dir, "launcher.log");
    // Store _guard in a static or just leak it so it flushes until process ends
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
    // Leak the guard so we don't drop it and lose logs at the end, or store it.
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

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_single_instance::init(
            |app: &AppHandle, _args: Vec<String>, _cwd: String| {
                show_main_window(app);
            },
        ))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            build_tray(app)?;

            if let Some(window) = app.get_webview_window("main") {
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        hide_main_window(&app_handle);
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
            fetch_news,
            status::check_broadcast,
            crate::launcher::config::get_config,
            crate::launcher::config::save_config,
            open_folder,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

