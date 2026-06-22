// =============================================================================
// Модуль скачивания и парсинга манифестов / Manifest Fetching & Parsing Module
// =============================================================================
//
// Отвечает за:
// Responsible for:
//   - Загрузку основного манифеста (GitHub/Fallback)
//     Fetching main manifest (GitHub/Fallback)
//   - Парсинг индекса файлов клиента (index.json)
//     Parsing client files index (index.json)
//   - Проверку обновлений лаунчера через GitHub API
//     Checking for launcher updates via GitHub API
//   - Создание настроенных HTTP-клиентов
//     Building configured HTTP clients
// =============================================================================

use crate::error::set_global_error;
use crate::minecraft::sync::IndexManifest;
use reqwest::{
    header::{HeaderMap, HeaderName, HeaderValue},
    Client,
};
use serde::Deserialize;
use std::time::Duration;

// Секретные заголовки для проверки, что запрос пришел именно от нашего лаунчера, а не от скрипта
// Secret headers to verify the request comes strictly from our launcher, not from a script
pub const LAUNCHER_AUTH_HEADER: &str = "X-Launcher-Auth";
pub const LAUNCHER_AUTH_VALUE: &str = "NoteBuns-Authorized-Request-2026";

/// Создает базовые заголовки (headers) для запросов лаунчера.
/// Добавляет наш секретный токен `x-launcher-auth` к каждому HTTP запросу.
/// Creates base headers for launcher requests.
/// Adds our secret token `x-launcher-auth` to each HTTP request.
pub fn get_launcher_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-launcher-auth"),
        HeaderValue::from_static(LAUNCHER_AUTH_VALUE),
    );
    headers
}

/// Резервные пути для скачивания (fallbacks).
/// Используются, если основные сервера недоступны (например, блокировки РКН).
/// Fallback download paths.
/// Used if main servers are unavailable (e.g., due to ISP blocking).
#[derive(Deserialize, Debug, Clone)]
pub struct Fallbacks {
    /// Резервная ссылка на Java для Windows
    pub java_windows: Option<String>,
    /// Резервная ссылка на Java для Linux
    pub java_linux: Option<String>,
    /// Резервная ссылка на Java для MacOS
    pub java_macos: Option<String>,
    /// Резервный сервер для библиотек Minecraft
    pub libraries_base_url: Option<String>,
    /// Резервный сервер для ассетов (звуки, текстуры) Minecraft
    pub assets_base_url: Option<String>,
}

/// Манифест для загрузки Java.
/// Указывает ссылки на архивы (zip/tar.gz) и их SHA-256 хэш для проверки.
/// Manifest for Java downloading.
/// Specifies archive links (zip/tar.gz) and their SHA-256 hash for verification.
#[derive(Deserialize, Debug, Clone)]
pub struct JavaManifest {
    pub urls: Vec<String>, // Список ссылок (основная и зеркала)
    pub hash: String,      // SHA-256 хэш архива
}

/// Главный манифест приложения (`manifest.json`).
/// Содержит информацию о версиях, путях для обновлений и серверах скачивания файлов игры.
/// Main application manifest (`manifest.json`).
/// Contains version info, update paths, and game files download servers.
#[derive(Deserialize, Debug, Clone)]
pub struct Manifest {
    pub java_version: String,           // Требуемая версия Java (например, "21")
    pub java_windows: JavaManifest,     // Ссылки на Java для Windows
    pub java_linux: JavaManifest,       // Ссылки на Java для Linux
    pub minecraft_version: String,      // Версия Minecraft (например, "1.21.1")
    pub index_urls: Vec<String>,        // Ссылки на `index.json` (индекс всех файлов игры)
    pub files_base_url: String,         // Базовый URL, откуда качаются файлы модов и ядра
    pub launcher_version: String,       // Актуальная версия лаунчера (для автообновления)
    pub launcher_windows_url: String,   // Прямая ссылка на обновление для Windows (.exe)
    pub launcher_linux_url: String,     // Прямая ссылка на обновление для Linux (AppImage / tar.gz)
    
    // Новые поля — Option, чтобы не сломать старые манифесты, если их нет
    pub launcher_windows_hash: Option<String>, // SHA-256 нового .exe файла
    pub launcher_linux_hash: Option<String>,   // SHA-256 нового линукс-файла
    pub fallbacks: Option<Fallbacks>,          // Структура с резервными ссылками
}

/// Структура файла релиза на GitHub.
/// GitHub release asset structure.
#[derive(Deserialize, Debug, Clone)]
pub struct GithubAsset {
    pub name: String,
    pub browser_download_url: String,
}

/// Релиз лаунчера на GitHub.
/// Launcher release on GitHub.
#[derive(Deserialize, Debug, Clone)]
pub struct GithubRelease {
    pub tag_name: String,
    pub assets: Vec<GithubAsset>,
}

/// Создает обычный HTTP-клиент для небольших API-запросов (таймаут 10 минут).
/// Creates a standard HTTP client for small API requests (10 min timeout).
pub fn build_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5)) // Ждем соединения 5 секунд
        .timeout(Duration::from_secs(600))       // Ждем ответа до 10 минут
        .user_agent("NoteBuns Launcher")
        .default_headers(get_launcher_headers()) // Прикрепляем токен X-Launcher-Auth
        .build()
        .map_err(|e| format!("Не удалось создать HTTP клиент: {}", e))
}

/// Создает оптимизированный клиент для массового скачивания файлов (таймаут 2 часа).
/// Настроен на долгие загрузки модов и библиотек при слабом интернете.
/// Creates an optimized client for mass file downloading (2 hours timeout).
/// Configured for long downloads of mods and libraries on slow connections.
pub fn build_download_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(7200)) // 2 часа на скачивание больших файлов
        .pool_idle_timeout(Duration::from_secs(120)) // Держим соединение открытым 2 минуты
        .pool_max_idle_per_host(32) // До 32 параллельных соединений к одному серверу
        .tcp_keepalive(Duration::from_secs(30))
        .user_agent("NoteBuns Launcher")
        .default_headers(get_launcher_headers())
        .no_gzip()    // Отключаем сжатие, чтобы сэкономить CPU (архивы и jar и так сжаты)
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| format!("Не удалось создать download клиент: {}", e))
}

/// Скачивает и парсит `manifest.json` по указанному URL.
/// Возвращает None в случае ошибки, записывая текст ошибки в глобальный статус.
/// Fetches and parses `manifest.json` at the specified URL.
/// Returns None in case of an error, logging the error text to the global status.
pub async fn fetch_manifest(url: &str) -> Option<Manifest> {
    let client = match build_client() {
        Ok(c) => c,
        Err(e) => {
            set_global_error(e);
            return None;
        }
    };
    
    // Пытаемся получить файл манифеста по HTTP(S)
    let response = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => {
            set_global_error(format!("Ошибка соединения (manifest): {}", e));
            return None;
        }
    };
    
    // Проверка статуса (200 OK)
    if !response.status().is_success() {
        set_global_error(format!("Сервер вернул ошибку: {}", response.status()));
        return None;
    }
    
    // Парсинг JSON
    match response.json::<Manifest>().await {
        Ok(m) => Some(m),
        Err(e) => {
            set_global_error(format!("Ошибка парсинга manifest.json: {}", e));
            None
        }
    }
}

/// Запрашивает последний релиз лаунчера через GitHub API.
/// Используется для показа ченджлога (списка изменений) при обновлениях.
/// Fetches the latest launcher release via GitHub API.
/// Used to display the changelog during updates.
pub async fn fetch_github_release() -> Option<GithubRelease> {
    let client = reqwest::Client::builder()
        .user_agent("NoteBuns Launcher")
        .build()
        .ok()?;
        
    // Обращение к GitHub REST API
    let url = "https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest";
    let response = client.get(url).send().await.ok()?;
    
    if response.status().is_success() {
        response.json::<GithubRelease>().await.ok()
    } else {
        None
    }
}

/// Скачивает и парсит индекс всех файлов игры (`index.json`).
/// Этот файл содержит список всех модов, библиотек и ассетов с их хэшами.
/// Fetches and parses the index of all game files (`index.json`).
/// This file contains a list of all mods, libraries, and assets with their hashes.
pub async fn fetch_index(url: &str) -> Result<IndexManifest, String> {
    let client = build_client()?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Ошибка соединения (index): {}", e))?;
        
    if !response.status().is_success() {
        return Err(format!("Сервер вернул ошибку: {}", response.status()));
    }
    
    response
        .json::<IndexManifest>()
        .await
        .map_err(|e| format!("Ошибка парсинга index.json: {}", e))
}
