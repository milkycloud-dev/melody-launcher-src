// =============================================================================
// Зеркала источников данных / Data source mirrors
// =============================================================================
//
// Лаунчер получает три файла с сервера: настройки, новости и индекс сборки.
// Раньше индекс и новости были жёстко привязаны к одному домену: если он падал,
// игрок не мог запустить игру вообще. Теперь у каждого файла есть список
// зеркал, а порядок задаётся в settings.json — то есть его можно изменить без
// выпуска новой версии лаунчера.
//
// The launcher fetches three files from the server: settings, news and the
// modpack index. The index and news used to be pinned to a single domain: if it
// went down, players could not launch the game at all. Each file now has a
// mirror list whose order is set in settings.json, so it can be changed without
// shipping a new launcher build.
//
// ЗАПРОСЫ ИДУТ ПАРАЛЛЕЛЬНО, А ВЫБОР — ПО ПРИОРИТЕТУ.
// Последовательный перебор означал ожидание таймаута каждого мёртвого зеркала
// по очереди: три недоступных домена по 5 секунд — это 15 секунд ожидания на
// пустом месте. Здесь все зеркала опрашиваются одновременно, а из ответивших
// берётся то, что стоит выше в списке приоритета.
//
// REQUESTS RUN IN PARALLEL, SELECTION FOLLOWS PRIORITY.
// Sequential probing meant waiting out each dead mirror's timeout in turn:
// three unreachable domains at 5 seconds each is 15 seconds of dead waiting.
// Here every mirror is queried at once and the winner is the highest-priority
// one that answered.
// =============================================================================

use futures::future::join_all;
use reqwest::Client;
use std::time::Duration;

/// Предел на один запрос к зеркалу для мелких файлов (индекс, настройки, новости).
///
/// У общего клиента таймаут ответа — 10 минут: он рассчитан на большие загрузки.
/// Для манифеста это слишком: одно зеркало, которое приняло соединение и молчит,
/// держало лаунчер на «получении списка файлов» до десяти минут. Здесь запрос
/// обрывается быстро, и опрос переходит к следующему зеркалу.
const MIRROR_REQUEST_TIMEOUT: Duration = Duration::from_secs(12);

/// Зеркала настроек. GitHub первым: он не зависит от нашей инфраструктуры и
/// переживёт отключение любого из серверов.
/// Settings mirrors. GitHub first: it does not depend on our infrastructure and
/// survives the loss of any of our servers.
pub const SETTINGS_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/settings.json",
    "https://download.milkycloud.online:2556/settings.json",
    "https://download.inflexus.world/settings.json",
];

/// Зеркала новостей. Новости живут на сайте и должны раздаваться оттуда;
/// milkycloud — первый резерв, GitHub — аварийный последний.
/// News mirrors. News lives on the site and should be served from there;
/// milkycloud is the first fallback, GitHub the last-resort one.
pub const NEWS_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/cloud/news/news_v3.json",
    "https://download.milkycloud.online:2556/cloud/news/news_v3.json",
    "https://download.inflexus.world/cloud/news/news_v3.json",
];

/// Зеркала индекса сборки. Основной сайт первым: индекс большой, меняется часто
/// и генерируется на сервере автоматически, поэтому GitHub здесь — аварийный
/// вариант, а не рабочий источник.
/// Modpack index mirrors. The main site first: the index is large, changes often
/// and is generated on the server automatically, so GitHub is an emergency path
/// here rather than a working source.
pub const INDEX_MIRRORS: &[&str] = &[
    "https://download.inflexus.world/cloud/index_v3.json",
    "https://download.milkycloud.online:2556/cloud/index_v3.json",
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/cloud/index_v3.json",
];

/// Собирает итоговый список зеркал: сначала заданные сервером, затем встроенные.
///
/// Серверный порядок имеет приоритет, но встроенные адреса всегда добавляются в
/// хвост. Без этого опечатка в settings.json оставила бы лаунчер вообще без
/// рабочего источника, и починить это можно было бы только новым релизом.
/// Дубликаты отбрасываются, чтобы не опрашивать один адрес дважды.
///
/// Builds the final mirror list: server-provided first, then the built-ins.
///
/// The server order wins, but the built-in addresses are always appended. Without
/// that, a typo in settings.json would leave the launcher with no working source
/// at all, fixable only by shipping a new build. Duplicates are dropped so the
/// same address is not queried twice.
pub fn resolve_mirrors(from_settings: &[String], builtin: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();

    for url in from_settings {
        let trimmed = url.trim();
        if trimmed.starts_with("https://") && !out.iter().any(|u| u == trimmed) {
            out.push(trimmed.to_string());
        }
    }

    for url in builtin {
        if !out.iter().any(|u| u == url) {
            out.push((*url).to_string());
        }
    }

    out
}

/// Опрашивает все зеркала одновременно и возвращает тело ответа с самого
/// приоритетного из тех, что ответили успешно.
///
/// Возвращает `(адрес, тело)`, чтобы вызывающий код мог записать в лог, какое
/// зеркало сработало — это единственный способ заметить, что основной источник
/// молча лежит уже неделю.
///
/// Queries every mirror at once and returns the body from the highest-priority
/// one that responded successfully.
///
/// Returns `(url, body)` so the caller can log which mirror served the request —
/// the only way to notice that the primary source has been quietly down for a
/// week.
pub async fn fetch_first_available(
    client: &Client,
    mirrors: &[String],
    cache_buster: u64,
) -> Option<(String, String)> {
    if mirrors.is_empty() {
        return None;
    }

    let requests = mirrors.iter().map(|url| {
        let client = client.clone();
        let separator = if url.contains('?') { '&' } else { '?' };
        let full = format!("{}{}t={}", url, separator, cache_buster);
        let original = url.clone();
        async move {
            let attempt = async {
                match client.get(&full).send().await {
                    Ok(resp) if resp.status().is_success() => {
                        resp.text().await.ok().map(|body| (original.clone(), body))
                    }
                    Ok(resp) => {
                        tracing::debug!("[Mirrors] {} вернул {}", original, resp.status());
                        None
                    }
                    Err(e) => {
                        tracing::debug!("[Mirrors] {} недоступен: {}", original, e);
                        None
                    }
                }
            };
            match tokio::time::timeout(MIRROR_REQUEST_TIMEOUT, attempt).await {
                Ok(result) => result,
                Err(_) => {
                    tracing::debug!("[Mirrors] {} не ответил за {:?}", url, MIRROR_REQUEST_TIMEOUT);
                    None
                }
            }
        }
    });

    // join_all сохраняет порядок исходного списка, поэтому первый Some — это
    // самое приоритетное успешное зеркало.
    // join_all preserves the input order, so the first Some is the
    // highest-priority successful mirror.
    join_all(requests).await.into_iter().flatten().next()
}

/// Текущее время в секундах — используется для обхода кэша CDN.
/// Current time in seconds — used to bypass CDN caching.
pub fn cache_buster() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_order_wins_and_builtins_are_appended() {
        let from_settings = vec![
            "https://download.milkycloud.online:2556/settings.json".to_string(),
        ];
        let resolved = resolve_mirrors(from_settings.as_slice(), SETTINGS_MIRRORS);

        // Заданное сервером зеркало становится первым
        // The server-provided mirror comes first
        assert_eq!(
            resolved[0],
            "https://download.milkycloud.online:2556/settings.json"
        );

        // Встроенные адреса никуда не деваются — страховка от опечатки в настройках
        // The built-ins remain — insurance against a typo in the settings
        assert!(resolved.iter().any(|u| u.contains("raw.githubusercontent.com")));
        assert!(resolved.iter().any(|u| u.contains("download.inflexus.world")));

        // Дубликат не появляется дважды / No duplicate appears twice
        let milky = resolved
            .iter()
            .filter(|u| u.contains("download.milkycloud.online"))
            .count();
        assert_eq!(milky, 1);
    }

    #[test]
    fn non_https_entries_are_rejected() {
        let from_settings = vec![
            "http://insecure.example/settings.json".to_string(),
            "ftp://legacy.example/settings.json".to_string(),
            "not a url".to_string(),
        ];
        let resolved = resolve_mirrors(from_settings.as_slice(), SETTINGS_MIRRORS);

        // Остаются только встроенные https-адреса
        // Only the built-in https addresses survive
        assert_eq!(resolved.len(), SETTINGS_MIRRORS.len());
        assert!(resolved.iter().all(|u| u.starts_with("https://")));
    }

    #[test]
    fn empty_settings_falls_back_to_builtins_in_order() {
        let resolved = resolve_mirrors(&[], INDEX_MIRRORS);
        assert_eq!(resolved.len(), INDEX_MIRRORS.len());
        // Основной сайт остаётся первым для индекса
        // The main site stays first for the index
        assert!(resolved[0].contains("download.inflexus.world"));
    }
}
