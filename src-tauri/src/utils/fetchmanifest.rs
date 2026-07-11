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

/// Скачивает единый зашифрованный `manifest.json` (V2.1), проверяет подпись,
/// расшифровывает и парсит его в `IndexManifest`.
///
/// В отличие от старой схемы (manifest.json -> index_urls[0] -> index.json),
/// теперь всё лежит в одном файле в /cloud: и метаданные (Java, версии, ссылки
/// на обновления), и списки файлов/архивов игры. Файл зашифрован AES-256-GCM
/// и подписан Ed25519 — ключи вшиты в лаунчер (см. utils::crypto).
///
/// Downloads the unified encrypted `manifest.json` (V2.1), verifies the signature,
/// decrypts and parses it into an `IndexManifest`.
///
/// Unlike the old scheme (manifest.json -> index_urls[0] -> index.json), everything
/// now lives in a single file in /cloud: metadata (Java, versions, update links)
/// AND the game file/archive listings. The file is AES-256-GCM encrypted and
/// Ed25519 signed — the keys are embedded into the launcher (see utils::crypto).
pub async fn fetch_encrypted_manifest(url: &str) -> Result<IndexManifest, String> {
    let client = build_client()?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Ошибка соединения (manifest): {}", e))?;

    if !response.status().is_success() {
        return Err(format!("Сервер вернул ошибку: {}", response.status()));
    }

    // Забираем «сырые» байты конверта, затем расшифровываем.
    // Fetch the raw envelope bytes, then decrypt.
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения манифеста: {}", e))?;

    let plaintext = crate::utils::crypto::open_manifest_envelope(&bytes)?;

    serde_json::from_slice::<IndexManifest>(&plaintext)
        .map_err(|e| format!("Ошибка парсинга manifest.json: {}", e))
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

