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

pub const LAUNCHER_AUTH_HEADER: &str = "X-Launcher-Auth";
pub const LAUNCHER_AUTH_VALUE: &str = "NoteBuns-Authorized-Request-2026";

/// Создает базовые заголовки для запросов лаунчера.
/// Creates base headers for launcher requests.
pub fn get_launcher_headers() -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(
        HeaderName::from_static("x-launcher-auth"),
        HeaderValue::from_static(LAUNCHER_AUTH_VALUE),
    );
    headers
}

/// Резервные пути для скачивания (fallbacks).
/// Fallback paths for downloads.
#[derive(Deserialize, Debug, Clone)]
pub struct Fallbacks {
    pub java_windows: Option<String>,
    pub java_linux: Option<String>,
    pub java_macos: Option<String>,
    pub libraries_base_url: Option<String>,
    pub assets_base_url: Option<String>,
}

/// Манифест для загрузки Java.
/// Manifest for Java downloads.
#[derive(Deserialize, Debug, Clone)]
pub struct JavaManifest {
    pub urls: Vec<String>,
    pub hash: String,
}

/// Главный манифест приложения.
/// Main application manifest.
#[derive(Deserialize, Debug, Clone)]
pub struct Manifest {
    pub java_version: String,
    pub java_windows: JavaManifest,
    pub java_linux: JavaManifest,
    pub minecraft_version: String,
    pub index_urls: Vec<String>,
    pub files_base_url: String,
    pub launcher_version: String,
    pub launcher_windows_url: String,
    pub launcher_linux_url: String,
    // Новые поля — Option, чтобы не сломать старые манифесты
    // New fields — Option to avoid breaking old manifests
    pub launcher_windows_hash: Option<String>,
    pub launcher_linux_hash: Option<String>,
    pub fallbacks: Option<Fallbacks>,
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

/// Создает обычный HTTP-клиент для API-запросов (таймаут 10 минут).
/// Creates a standard HTTP client for API requests (10 min timeout).
pub fn build_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(600)) // 10 минут суммарно для больших файлов
        .user_agent("NoteBuns Launcher")
        .default_headers(get_launcher_headers())
        .build()
        .map_err(|e| format!("Не удалось создать HTTP клиент: {}", e))
}

/// Создает оптимизированный клиент для массового скачивания файлов (таймаут 2 часа).
/// Creates an optimized client for bulk file downloads (2 hour timeout).
pub fn build_download_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(7200)) // Большой таймаут для медленного интернета
        .pool_idle_timeout(Duration::from_secs(120))
        .pool_max_idle_per_host(32)
        .tcp_keepalive(Duration::from_secs(30))
        .user_agent("NoteBuns Launcher")
        .default_headers(get_launcher_headers())
        .no_gzip()    // Отключение сжатия для ускорения
        .no_brotli()
        .no_deflate()
        .build()
        .map_err(|e| format!("Не удалось создать download клиент: {}", e))
}

/// Скачивает и парсит `manifest.json` по указанному URL.
/// Fetches and parses `manifest.json` from the given URL.
pub async fn fetch_manifest(url: &str) -> Option<Manifest> {
    let client = match build_client() {
        Ok(c) => c,
        Err(e) => {
            set_global_error(e);
            return None;
        }
    };
    let response = match client.get(url).send().await {
        Ok(r) => r,
        Err(e) => {
            set_global_error(format!("Ошибка соединения (manifest): {}", e));
            return None;
        }
    };
    if !response.status().is_success() {
        set_global_error(format!("Сервер вернул ошибку: {}", response.status()));
        return None;
    }
    match response.json::<Manifest>().await {
        Ok(m) => Some(m),
        Err(e) => {
            set_global_error(format!("Ошибка парсинга manifest.json: {}", e));
            None
        }
    }
}

/// Запрашивает последний релиз лаунчера через GitHub API.
/// Fetches the latest launcher release via GitHub API.
pub async fn fetch_github_release() -> Option<GithubRelease> {
    let client = reqwest::Client::builder()
        .user_agent("NoteBuns Launcher")
        .build()
        .ok()?;
    let url = "https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest";
    let response = client.get(url).send().await.ok()?;
    if response.status().is_success() {
        response.json::<GithubRelease>().await.ok()
    } else {
        None
    }
}

/// Скачивает и парсит индекс файлов клиента (`index.json`).
/// Fetches and parses the client files index (`index.json`).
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
