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
// Saved to config.json in the application's configuration directory.
// Эти настройки пользователь может свободно менять через интерфейс лаунчера.
// The user can freely change these settings through the launcher interface.

/// Структура пользовательской конфигурации (настройки игры)
/// User configuration structure (game settings)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UserConfig {
    /// Игровой никнейм (3-16 символов, a-z, 0-9, _)
    /// In-game nickname (3-16 chars, a-z, 0-9, _)
    pub username: String,

    /// Объём выделяемой оперативной памяти в MB (4096-12288, авто-дефолт 5120/6144)
    /// Allocated RAM size in MB (4096-12288, auto-default 5120/6144)
    /// Эта память будет передана Java машине через аргумент -Xmx
    /// This memory will be passed to the Java machine via the -Xmx argument
    pub memory_mb: u32,

    /// Ширина окна игры при запуске (800-1920)
    /// Game window width on launch (800-1920)
    pub width: u32,

    /// Высота окна игры при запуске (600-1080)
    /// Game window height on launch (600-1080)
    pub height: u32,

    /// Пользовательская директория игры (None = ~/.NoteBuns)
    /// User's custom game directory (None = ~/.NoteBuns)
    /// Позволяет пользователю выбрать другой диск для установки игры
    /// Allows the user to select a different drive for game installation
    pub game_dir: Option<String>,

    /// Полноэкранный режим (передает игре аргумент --fullscreen)
    /// Fullscreen mode (passes the --fullscreen argument to the game)
    #[serde(default)]
    pub fullscreen: bool,
}

// =============================================================================
// Лимиты выделяемой памяти / RAM allocation limits
// =============================================================================

/// Жёсткий пол RAM (MB) — ниже этого значения выбрать нельзя ни автоматически,
/// ни вручную через слайдер. Hard floor for RAM (MB) — nothing below this can be
/// selected, neither automatically nor manually via the slider.
pub const MEMORY_MIN_MB: u32 = 4096;
/// Максимально допустимый объём RAM (MB) / Maximum allowed RAM (MB)
pub const MEMORY_MAX_MB: u32 = 12288;
/// Стандартное значение RAM на системах с < 16 GB / Standard default RAM on < 16 GB systems
pub const MEMORY_DEFAULT_MB: u32 = 5120;
/// Порог «мощной» системы, при котором авто-дефолт повышается до 6 GB.
/// Threshold for a "high-end" system, above which the auto-default is raised to 6 GB.
pub const MEMORY_HIGH_SYSTEM_MB: u32 = 16384;
/// Авто-дефолт RAM на системах с ≥ 16 GB / Auto-default RAM on ≥ 16 GB systems
pub const MEMORY_HIGH_SYSTEM_DEFAULT_MB: u32 = 6144;
/// Оптимальный диапазон для модпака NoteBuns (NeoForge 1.21.1, ~97 модов) — используется
/// только как подсказка в UI, не влияет на авто-дефолт.
/// Optimal range for the NoteBuns modpack (NeoForge 1.21.1, ~97 mods) — used only
/// as a UI hint, does not affect the auto-default.
pub const MEMORY_OPTIMAL_MIN_MB: u32 = 6144;
pub const MEMORY_OPTIMAL_MAX_MB: u32 = 8192;

/// Определить дефолтное выделение RAM с учётом объёма памяти системы:
/// ≥ 16 GB системной RAM — 6144 MB, иначе — 5120 MB.
/// Лаунчер никогда не назначает меньше `MEMORY_MIN_MB` (4096) ни сам, ни по выбору
/// пользователя — слайдер физически не может уйти ниже этого порога.
/// Determine the default RAM allocation based on total system memory:
/// ≥ 16 GB of system RAM gets 6144 MB, otherwise 5120 MB.
/// The launcher never assigns less than `MEMORY_MIN_MB` (4096), neither by itself
/// nor via user choice — the slider physically cannot go below this floor.
pub fn default_memory_mb() -> u32 {
    let total_mb = total_system_memory_mb();
    if total_mb >= MEMORY_HIGH_SYSTEM_MB {
        MEMORY_HIGH_SYSTEM_DEFAULT_MB
    } else {
        MEMORY_DEFAULT_MB
    }
}

/// Общий объём физической RAM системы в MB (0, если определить не удалось).
/// Total physical system RAM in MB (0 if it could not be determined).
pub fn total_system_memory_mb() -> u32 {
    use sysinfo::{MemoryRefreshKind, RefreshKind, System};
    let sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    (sys.total_memory() / 1024 / 1024) as u32
}

/// Значения по умолчанию для новых игроков, у которых еще нет config.json
/// Default values for new players who don't have a config.json yet
impl Default for UserConfig {
    fn default() -> Self {
        Self {
            username: "".to_string(),
            memory_mb: default_memory_mb(),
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
        // Ограничение памяти: пол 4096 MB, потолок 12288 MB.
        // Текущий UI физически не позволяет выбрать меньше MEMORY_MIN_MB, поэтому
        // ЛЮБОЕ сохранённое значение ниже пола (0 = не задано, либо легаси 1024/2048/3072
        // из версий < 3.0.1) не может быть осознанным выбором пользователя — такие
        // значения заменяются умным авто-дефолтом (5120/6144 по объёму системной RAM),
        // а не тупо поднимаются до пола 4096. Иначе у всех, кто уже запускал более
        // раннюю версию, "автоматически" выставлялось бы 4096 вместо ожидаемых 5/6 GB.
        // Clamp memory: floor 4096 MB, ceiling 12288 MB.
        // The current UI physically cannot select less than MEMORY_MIN_MB, so ANY saved
        // value below the floor (0 = unset, or legacy 1024/2048/3072 from versions < 3.0.1)
        // can't be a deliberate user choice — such values are replaced with the smart
        // auto-default (5120/6144 based on total system RAM), not dumbly raised to the
        // 4096 floor. Otherwise anyone who ran an older version would "automatically"
        // end up at 4096 instead of the expected 5/6 GB.
        if self.memory_mb < MEMORY_MIN_MB {
            self.memory_mb = default_memory_mb();
        }
        self.memory_mb = self.memory_mb.clamp(MEMORY_MIN_MB, MEMORY_MAX_MB);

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
// RemoteConfig — server settings (read-only for the user)
// =============================================================================
// Сохраняется в remote_settings.json. Пользователь НЕ МОЖЕТ их менять через UI или код.
// Saved to remote_settings.json. The user CANNOT change them via UI or code.
// Они нужны для динамического обновления ссылок, баннеров и логотипов без обновления лаунчера.
// They are needed for dynamic updates of links, banners, and logos without a launcher update.
// Загружаются только через функцию fetch_remote_settings() из удалённого URL.
// Loaded only via the fetch_remote_settings() function from a remote URL.

/// Структура серверной (глобальной) конфигурации
/// Server (global) configuration structure
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RemoteConfig {
    /// Ссылка на Telegram канал (открывается по кнопке в лаунчере)
    /// Link to the Telegram channel (opened via a button in the launcher)
    #[serde(default = "default_link_telegram")]
    pub link_telegram: String,

    /// Ссылка на Discord сервер проекта
    /// Link to the project's Discord server
    #[serde(default = "default_link_discord")]
    pub link_discord: String,

    /// Ссылка на магазин (донат-услуги)
    /// Link to the shop (donation services)
    #[serde(default = "default_link_shop")]
    pub link_shop: String,

    /// Ссылка на новости или группу
    /// Link to news or the group page
    #[serde(default = "default_link_news")]
    pub link_news: String,

    /// Включает или отключает блок с новостями в интерфейсе лаунчера
    /// Enables or disables the news block in the launcher interface
    #[serde(default = "default_true")]
    pub enable_news: bool,

    /// Прямая ссылка на картинку для фона лаунчера (.jpg / .png)
    /// Direct link to the launcher background image (.jpg / .png)
    #[serde(default)]
    pub launcher_bg: String,

    /// Прямая ссылка на логотип проекта (.png)
    /// Direct link to the project logo (.png)
    #[serde(default)]
    pub launcher_logo: String,

    /// Дополнительные глобальные аргументы JVM, которые будут добавлены ко всем клиентам
    /// Additional global JVM arguments that will be added to all clients
    #[serde(default)]
    pub java_args: String,
}

/// Функции для предоставления значений по умолчанию (для serde deserialization)
/// Functions providing default values (for serde deserialization)
fn default_link_telegram() -> String { "https://t.me/inflexus".to_string() }
fn default_link_discord() -> String { "https://discord.gg/KZhbk2UeQz".to_string() }
fn default_link_shop() -> String { "https://notebuns.easydonate.ru/".to_string() }
fn default_link_news() -> String { "https://t.me/inflexus".to_string() }
fn default_true() -> bool { true }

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
// Эти функции могут быть вызваны прямо из JavaScript (frontend'а) через invoke()
// These functions can be called directly from JavaScript (frontend) via invoke()

/// Запрашивает текущие пользовательские настройки (config.json)
/// Requests the current user settings (config.json)
/// Применяет нормализацию, чтобы исправить повреждённые значения
/// Applies normalization to fix any corrupted values
#[tauri::command]
pub fn get_config(app: AppHandle) -> UserConfig {
    let mut config = match get_user_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<UserConfig>(&data).ok())
            .unwrap_or_default(),
        _ => UserConfig::default(),
    };

    config.normalize(); // Фильтруем некорректные данные (память, плохие символы) / Filter invalid data
    config
}

/// Сохраняет пользовательские настройки (config.json)
/// Saves user settings (config.json)
/// Гарантированно НЕ затрагивает серверные настройки `RemoteConfig`
/// Guaranteed NOT to affect server settings `RemoteConfig`
#[tauri::command]
pub fn save_config(app: AppHandle, mut config: UserConfig) -> Result<(), String> {
    config.normalize(); // Обязательная нормализация перед сохранением на диск / Mandatory normalization before saving
    let path = get_user_config_path(&app)?;
    let json_data = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(path, json_data).map_err(|e| e.to_string())?;
    Ok(())
}

/// Запрашивает локально кэшированные серверные настройки (remote_settings.json)
/// Requests locally cached server settings (remote_settings.json)
/// У пользователя нет команды `save_remote_config`, что защищает файл от подмены из JS
/// There is no `save_remote_config` command for the user, protecting the file from tampering via JS
#[tauri::command]
pub fn get_remote_config(app: AppHandle) -> RemoteConfig {
    match get_remote_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<RemoteConfig>(&data).ok())
            .unwrap_or_default(),
        _ => RemoteConfig::default(), // Если файла нет, возвращаем дефолтные ссылки / If no file, return defaults
    }
}

/// Информация о лимитах RAM для фронтенда (слайдер настроек).
/// RAM limit info for the frontend (settings slider).
#[derive(Serialize, Clone)]
pub struct MemoryInfo {
    pub min_mb: u32,
    pub optimal_min_mb: u32,
    pub optimal_max_mb: u32,
    pub max_mb: u32,
    pub default_mb: u32,
    pub system_total_mb: u32,
}

/// Возвращает лимиты выделяемой памяти и объём RAM системы.
/// Returns RAM allocation limits and total system memory.
#[tauri::command]
pub fn get_memory_info() -> MemoryInfo {
    MemoryInfo {
        min_mb: MEMORY_MIN_MB,
        optimal_min_mb: MEMORY_OPTIMAL_MIN_MB,
        optimal_max_mb: MEMORY_OPTIMAL_MAX_MB,
        max_mb: MEMORY_MAX_MB,
        default_mb: default_memory_mb(),
        system_total_mb: total_system_memory_mb(),
    }
}

/// Адреса для получения серверных настроек (основной - GitHub, резервный - сервер Inflexus)
/// URLs for fetching server settings (primary - GitHub, fallback - Inflexus server)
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

    // Метка времени для обхода кэша GitHub (CDN кэширует raw-файлы ~5 минут).
    // Timestamp to bypass GitHub cache (the CDN caches raw files for ~5 minutes).
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);

    // Попытка 1: GitHub (основной источник) / Attempt 1: GitHub (primary)
    let mut remote: Option<RemoteConfig> = None;

    let primary_url = format!("{}?t={}", REMOTE_SETTINGS_PRIMARY, ts);
    if let Ok(resp) = client.get(&primary_url).send().await {
        if resp.status().is_success() {
            if let Ok(config) = resp.json::<RemoteConfig>().await {
                remote = Some(config);
                tracing::info!("Remote settings загружены с GitHub / Remote settings loaded from GitHub");
            }
        }
    }

    // Попытка 2: Сервер (резервный) / Attempt 2: Server (fallback)
    if remote.is_none() {
        tracing::warn!("GitHub недоступен для settings, пробуем сервер... / GitHub unavailable for settings, trying server...");
        let fallback_url = format!("{}?t={}", REMOTE_SETTINGS_FALLBACK, ts);
        if let Ok(resp) = client.get(&fallback_url).send().await {
            if resp.status().is_success() {
                if let Ok(config) = resp.json::<RemoteConfig>().await {
                    remote = Some(config);
                    tracing::info!("Remote settings загружены с резервного сервера / Remote settings loaded from fallback server");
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
