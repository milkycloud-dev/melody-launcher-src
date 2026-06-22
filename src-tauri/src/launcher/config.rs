// =============================================================================
// Модуль конфигурации лаунчера / Launcher Configuration Module
// =============================================================================
//
// Конфигурация разделена на ДВА независимых файла:
// The configuration is split into TWO independent files:
//
// 1. UserConfig (config.json) — настройки, которые пользователь может менять:
//    User-editable settings: username, memory, resolution, game directory, etc.
//
// 2. RemoteConfig (remote_settings.json) — серверные настройки, read-only:
//    Server-controlled settings (read-only for user): links, backgrounds, logos.
//    Загружаются автоматически при запуске лаунчера через fetch_remote_settings().
//    Downloaded automatically on launcher start via fetch_remote_settings().
//
// Это решает проблемы:
// This solves the following issues:
//   - Пользователь не может подменить серверные ссылки / User can't tamper with server links
//   - Сохранение UserConfig не стирает серверные данные / Saving UserConfig doesn't erase server data
// =============================================================================

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

// =============================================================================
// UserConfig — пользовательские настройки / User-editable settings
// =============================================================================
// Сохраняется в config.json в директории конфигурации приложения.
// Stored in config.json in the app config directory.

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UserConfig {
    /// Игровой никнейм (3-16 символов, a-z, 0-9, _)
    /// In-game nickname (3-16 chars, a-z, 0-9, _)
    pub username: String,

    /// Объём выделяемой оперативной памяти в MB (5120-12288)
    /// Allocated RAM in MB (5120-12288)
    pub memory_mb: u32,

    /// Ширина окна игры при запуске (800-1920)
    /// Game window width on launch (800-1920)
    pub width: u32,

    /// Высота окна игры при запуске (600-1080)
    /// Game window height on launch (600-1080)
    pub height: u32,

    /// Пользовательская директория игры (None = ~/.NoteBuns)
    /// Custom game directory (None = ~/.NoteBuns)
    pub game_dir: Option<String>,

    /// Полноэкранный режим / Fullscreen mode
    #[serde(default)]
    pub fullscreen: bool,
}

impl Default for UserConfig {
    fn default() -> Self {
        Self {
            username: "".to_string(),
            memory_mb: 5120,
            width: 1280,
            height: 720,
            game_dir: None,
            fullscreen: false,
        }
    }
}

impl UserConfig {
    /// Возвращает абсолютный путь к игровой директории.
    /// Если game_dir не задан — используется ~/.NoteBuns.
    /// Returns the absolute path to the game directory.
    /// If game_dir is not set, defaults to ~/.NoteBuns.
    pub fn get_absolute_game_dir(&self, app: &AppHandle) -> PathBuf {
        if let Some(ref path) = self.game_dir {
            if !path.trim().is_empty() {
                return PathBuf::from(path);
            }
        }

        app.path()
            .home_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".NoteBuns")
    }

    /// Нормализация пользовательских данных: ограничение диапазонов, фильтрация символов.
    /// Normalizes user data: clamps ranges, filters invalid characters.
    pub fn normalize(&mut self) {
        // Ограничение памяти / Clamp memory
        self.memory_mb = self.memory_mb.clamp(5120, 12288);

        // Ограничение разрешения / Clamp resolution
        self.width = self.width.clamp(800, 1920);
        self.height = self.height.clamp(600, 1080);

        // Фильтрация никнейма: только ASCII буквы, цифры и _
        // Filter username: only ASCII alphanumeric and underscore
        self.username = self
            .username
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();

        // Обрезка до 16 символов / Truncate to 16 chars
        if self.username.len() > 16 {
            self.username.truncate(16);
        }

        // Если никнейм короче 3 символов — сбрасываем в пустую строку.
        // Это предотвращает баг "MissingName", когда пустой ник проходил в JVM аргументы.
        // If username is shorter than 3 chars, reset to empty string.
        // This prevents the "MissingName" bug where an empty nick leaked into JVM args.
        if self.username.len() < 3 {
            self.username = "".to_string();
        }
    }
}

// =============================================================================
// RemoteConfig — серверные настройки (read-only для пользователя)
// Server-controlled settings (read-only for the user)
// =============================================================================
// Сохраняется в remote_settings.json. Пользователь НЕ МОЖЕТ их менять.
// Загружаются только через fetch_remote_settings() из удалённого settings.json.
// Stored in remote_settings.json. User CANNOT modify these.
// Only loaded via fetch_remote_settings() from remote settings.json.

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RemoteConfig {
    /// Ссылка на Telegram канал / Telegram channel URL
    #[serde(default = "default_link_telegram")]
    pub link_telegram: String,

    /// Ссылка на Discord сервер / Discord server URL
    #[serde(default = "default_link_discord")]
    pub link_discord: String,

    /// Ссылка на магазин / Shop URL
    #[serde(default = "default_link_shop")]
    pub link_shop: String,

    /// Ссылка на новости / News URL
    #[serde(default = "default_link_news")]
    pub link_news: String,

    /// Включены ли новости в слайдере / Whether news slider is enabled
    #[serde(default = "default_true")]
    pub enable_news: bool,

    /// URL фонового изображения лаунчера / Launcher background image URL
    #[serde(default)]
    pub launcher_bg: String,

    /// URL логотипа лаунчера / Launcher logo URL
    #[serde(default)]
    pub launcher_logo: String,

    /// Дополнительные аргументы JVM / Extra JVM arguments
    #[serde(default)]
    pub java_args: String,
}

fn default_true() -> bool { true }
fn default_link_telegram() -> String { "https://t.me/inflexus".to_string() }
fn default_link_discord() -> String { "https://discord.gg/wH4Dz62fFD".to_string() }
fn default_link_shop() -> String { "https://notebuns.easydonate.ru/".to_string() }
fn default_link_news() -> String { "https://t.me/inflexus".to_string() }

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            link_telegram: default_link_telegram(),
            link_discord: default_link_discord(),
            link_shop: default_link_shop(),
            link_news: default_link_news(),
            enable_news: true,
            launcher_bg: "".to_string(),
            launcher_logo: "".to_string(),
            java_args: "".to_string(),
        }
    }
}

// =============================================================================
// Пути к файлам конфигурации / Config file paths
// =============================================================================

/// Возвращает путь к config.json (пользовательские настройки).
/// Returns the path to config.json (user settings).
fn get_user_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("config.json");
    Ok(path)
}

/// Возвращает путь к remote_settings.json (серверные настройки).
/// Returns the path to remote_settings.json (server settings).
fn get_remote_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("remote_settings.json");
    Ok(path)
}

// =============================================================================
// Tauri-команды / Tauri commands
// =============================================================================

/// Получить пользовательские настройки из config.json.
/// Get user settings from config.json.
#[tauri::command]
pub fn get_config(app: AppHandle) -> UserConfig {
    let mut config = match get_user_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<UserConfig>(&data).ok())
            .unwrap_or_default(),
        _ => UserConfig::default(),
    };

    config.normalize();
    config
}

/// Сохранить пользовательские настройки в config.json.
/// Сохраняет ТОЛЬКО UserConfig — серверные настройки не затрагиваются.
/// Save user settings to config.json.
/// Saves ONLY UserConfig — server settings are not affected.
#[tauri::command]
pub fn save_config(app: AppHandle, mut config: UserConfig) -> Result<(), String> {
    config.normalize();
    let path = get_user_config_path(&app)?;
    let json_data = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(path, json_data).map_err(|e| e.to_string())?;
    Ok(())
}

/// Получить серверные настройки из remote_settings.json.
/// Пользователь не имеет команды для их записи — только чтение.
/// Get server settings from remote_settings.json.
/// User has no write command — read-only access.
#[tauri::command]
pub fn get_remote_config(app: AppHandle) -> RemoteConfig {
    match get_remote_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<RemoteConfig>(&data).ok())
            .unwrap_or_default(),
        _ => RemoteConfig::default(),
    }
}

/// URL-ы для загрузки remote settings (основной и резервный).
/// URLs for fetching remote settings (primary and fallback).
const REMOTE_SETTINGS_PRIMARY: &str =
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/settings.json";
const REMOTE_SETTINGS_FALLBACK: &str =
    "https://download.inflexus.world/settings.json";

/// Загрузить серверные настройки из удалённого settings.json и сохранить локально.
/// Вызывается при старте лаунчера. Пользователь НЕ может вызвать запись напрямую.
/// Fetch server settings from remote settings.json and save locally.
/// Called on launcher start. User CANNOT trigger a direct write.
#[tauri::command]
pub async fn fetch_remote_settings(app: AppHandle) -> Result<RemoteConfig, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("NoteBuns Launcher")
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    // Попытка 1: GitHub (основной источник) / Attempt 1: GitHub (primary)
    let mut remote: Option<RemoteConfig> = None;

    if let Ok(resp) = client.get(REMOTE_SETTINGS_PRIMARY).send().await {
        if resp.status().is_success() {
            if let Ok(config) = resp.json::<RemoteConfig>().await {
                remote = Some(config);
                tracing::info!("Remote settings загружены с GitHub");
            }
        }
    }

    // Попытка 2: Сервер (резервный) / Attempt 2: Server (fallback)
    if remote.is_none() {
        tracing::warn!("GitHub недоступен для settings, пробуем сервер...");
        if let Ok(resp) = client.get(REMOTE_SETTINGS_FALLBACK).send().await {
            if resp.status().is_success() {
                if let Ok(config) = resp.json::<RemoteConfig>().await {
                    remote = Some(config);
                    tracing::info!("Remote settings загружены с резервного сервера");
                }
            }
        }
    }

    let config = remote.unwrap_or_else(|| {
        tracing::warn!("Не удалось загрузить remote settings, используем локальный кэш / дефолты");
        // Пытаемся вернуть кэшированные / Try to return cached
        get_remote_config(app.clone())
    });

    // Сохраняем в remote_settings.json (кэш для оффлайн-режима)
    // Save to remote_settings.json (cache for offline mode)
    if let Ok(path) = get_remote_config_path(&app) {
        let json = serde_json::to_string_pretty(&config).unwrap_or_default();
        let _ = fs::write(path, json);
    }

    Ok(config)
}
