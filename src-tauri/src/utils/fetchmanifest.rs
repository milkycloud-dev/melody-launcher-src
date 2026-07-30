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

/// Запрашивает последний релиз лаунчера через GitHub API.
/// Используется для показа ченджлога (списка изменений) при обновлениях.
/// Fetches the latest launcher release via GitHub API.
/// Used to display the changelog during updates.
/// Источники сведений о свежем выпуске, в порядке доверия.
///
/// GitHub первым: он не зависит от нашей инфраструктуры и переживёт потерю
/// любого нашего сервера. Дальше — зеркала скачивания с файлом того же вида.
///
/// Несколько источников нужны не для скорости. Единственным был api.github.com,
/// и у игроков, у которых он недоступен, обновление не приходило никогда: такой
/// лаунчер оставался сломанным навсегда, потому что починка приходит
/// обновлением.
///
/// Release information sources, in order of trust.
///
/// GitHub first: it does not depend on our infrastructure and survives the loss
/// of any server of ours. Then the download mirrors carrying a file of the same
/// shape.
///
/// Several sources are not about speed. There used to be one, api.github.com,
/// and players for whom it is unreachable never received an update at all: such
/// a launcher stayed broken forever, because the fix arrives as an update.
const RELEASE_SOURCES: &[&str] = &[
    "https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest",
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/latest.json",
    "https://download.inflexus.world/latest.json",
    "https://download.milkycloud.online:2556/latest.json",
];

pub async fn fetch_github_release() -> Option<GithubRelease> {
    // Отдельный клиент с коротким пределом: проверка обновления не должна
    // задерживать запуск игры на минуты, если источник не отвечает.
    //
    // A separate client with a short limit: an update check must not delay the
    // game launch by minutes when a source does not answer.
    let client = reqwest::Client::builder()
        .user_agent("NoteBuns Launcher")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(20))
        .build()
        .ok()?;

    for url in RELEASE_SOURCES {
        // Метка времени обходит кэш CDN: без неё отдаётся старая копия, и
        // свежий выпуск остаётся невидимым.
        // A timestamp defeats CDN caching: without it a stale copy is served and
        // the fresh release stays invisible.
        let full = if url.contains("api.github.com") {
            url.to_string()
        } else {
            format!("{}?t={}", url, crate::utils::mirrors::cache_buster())
        };

        match client.get(&full).send().await {
            Ok(r) if r.status().is_success() => match r.json::<GithubRelease>().await {
                Ok(rel) if !rel.tag_name.is_empty() => {
                    tracing::info!("[Update] Сведения о выпуске получены с {}", url);
                    return Some(rel);
                }
                Ok(_) => tracing::warn!("[Update] Пустой ответ с {}", url),
                Err(e) => tracing::warn!("[Update] Неразбираемый ответ с {}: {}", url, e),
            },
            Ok(r) => tracing::warn!("[Update] {} ответил {}", url, r.status()),
            Err(e) => tracing::warn!("[Update] {} недоступен: {}", url, e),
        }
    }

    tracing::error!("[Update] Ни один источник сведений о выпуске не ответил");
    None
}

