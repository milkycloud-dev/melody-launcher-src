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
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(600))
        .user_agent("NoteBuns Launcher")
        .build()
        .map_err(|e| format!("Не удалось создать HTTP клиент: {}", e))
}

pub const API_HOSTS: &[&str] = &["auth.inflexus.world", "api.inflexus.world"];

pub fn is_api_url(url: &str) -> bool {
    url::Url::parse(url)
        .ok()
        .filter(|u| u.scheme() == "https")
        .and_then(|u| u.host_str().map(|h| API_HOSTS.contains(&h)))
        .unwrap_or(false)
}

pub fn build_api_client() -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(600))
        .user_agent(concat!("NoteBuns Launcher/", env!("CARGO_PKG_VERSION")))
        .default_headers(get_launcher_headers())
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
/// любого нашего сервера. Дальше идут зеркала скачивания с файлом того же вида.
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
];

/// Узлы GitHub, без которых обновление до игрока не доедет.
///
/// Сведения о выпуске лаунчер умеет брать и с нашего зеркала, но сам файл
/// обновления лежит только в релизе на GitHub. Поэтому доступность проверяется
/// именно у GitHub, а не «есть ли вообще интернет».
const GITHUB_PROBES: &[&str] = &[
    "https://api.github.com/repos/milkycloud-dev/melody-launcher-minecraft/releases/latest",
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/latest.json",
];

/// Ответ сервера означает, что связь есть.
///
/// Код ответа тут ни при чём: 403 от превышенного лимита обращений и 404 от
/// переименованного файла означают «GitHub ответил», то есть путь до него
/// открыт. Недоступность означает отсутствие ответа вообще.
///
/// A server answer means the link is up.
///
/// The status code is beside the point: a 403 from a rate limit and a 404 from a
/// renamed file both mean "GitHub answered", so the path to it is open. Being
/// unreachable means no answer at all.
pub fn answer_means_reachable(status: Option<u16>) -> bool {
    status.is_some()
}

/// Сколько раз обойти весь список, прежде чем объявить путь закрытым.
///
/// Одной попытки мало. На плохой связи (а это ровно те игроки, ради которых
/// проверка и делается) первый запрос срывается по времени, а следующий через
/// секунду проходит. Объявлять такую машину заблокированной значило бы показать
/// окно тому, у кого всё работает.
///
/// Четыре обхода по двум узлам дают восемь попыток. Столько же раз надо промахнуться
/// подряд, чтобы лаунчер сказал «доступа нет».
const PROBE_ROUNDS: usize = 4;

/// Пауза между обходами: дать сорвавшемуся соединению шанс, а не ударить сразу.
const PROBE_RETRY_PAUSE_MS: u64 = 700;

/// Отвечает ли GitHub. Вторым значением идёт короткая причина отказа для окна.
pub async fn probe_github() -> (bool, String) {
    probe_hosts(GITHUB_PROBES).await
}

/// Опрашивает адреса по очереди и останавливается на первом ответившем.
///
/// Список отдельным параметром ради проверяемости: подсунув сюда закрытый порт
/// и живой локальный сервер, обе ветки можно пройти по-настоящему, а не поверив
/// на слово.
pub async fn probe_hosts(urls: &[&str]) -> (bool, String) {
    probe_hosts_rounds(urls, PROBE_ROUNDS).await
}

pub async fn probe_hosts_rounds(urls: &[&str], rounds: usize) -> (bool, String) {
    let client = match reqwest::Client::builder()
        .user_agent("NoteBuns Launcher")
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(e) => return (false, format!("HTTP клиент недоступен: {}", e)),
    };

    let mut last = String::from("нет ответа");
    for round in 0..rounds.max(1) {
        for url in urls {
            let host = url.split('/').nth(2).unwrap_or(url);
            match client.get(*url).send().await {
                Ok(r) => {
                    let status = r.status().as_u16();
                    if answer_means_reachable(Some(status)) {
                        tracing::info!("[Update] {} отвечает ({})", host, status);
                        return (true, String::new());
                    }
                    last = format!("{} ответил {}", host, status);
                }
                Err(e) => {
                    let reason = if e.is_timeout() {
                        "превышено время ожидания".to_string()
                    } else if e.is_connect() {
                        "соединение не установлено".to_string()
                    } else {
                        e.to_string()
                    };
                    tracing::warn!(
                        "[Update] {} не ответил (попытка {}): {}",
                        host,
                        round + 1,
                        reason
                    );
                    last = format!("{}: {}", host, reason);
                }
            }
        }
        if round + 1 < rounds {
            tokio::time::sleep(Duration::from_millis(PROBE_RETRY_PAUSE_MS)).await;
        }
    }

    (false, last)
}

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


#[cfg(test)]
mod probe_tests {
    use super::*;

    /// 403 приходит при исчерпанном лимите обращений к API, 404 при
    /// переименованном файле. Оба означают, что до GitHub мы достучались, и
    /// считать их блокировкой значит пугать окном тех, у кого всё в порядке.
    #[test]
    fn any_answer_counts_as_reachable() {
        for code in [200u16, 301, 403, 404, 429, 500] {
            assert!(answer_means_reachable(Some(code)), "код {} означает ответ", code);
        }
    }

    /// Молчание: единственный признак закрытого пути: ни соединения, ни ответа.
    #[test]
    fn silence_counts_as_unreachable() {
        assert!(!answer_means_reachable(None));
    }

    /// Проверять надо именно GitHub и не один узел: блокировки часто накрывают
    /// api.github.com, оставляя raw доступным, и наоборот.
    #[test]
    fn probes_cover_more_than_one_github_host() {
        assert!(GITHUB_PROBES.len() >= 2);
        assert!(GITHUB_PROBES
            .iter()
            .all(|u| u.starts_with("https://") && u.contains("github")));

        let hosts: std::collections::HashSet<&str> = GITHUB_PROBES
            .iter()
            .filter_map(|u| u.split('/').nth(2))
            .collect();
        assert!(hosts.len() >= 2, "оба адреса ведут на один узел");
    }

    /// Сведения о выпуске берутся и мимо GitHub: иначе закрытый доступ означал
    /// бы, что лаунчер даже не знает, какая версия вышла.
    #[test]
    fn release_sources_include_our_own_mirror() {
        assert!(RELEASE_SOURCES.iter().any(|u| !u.contains("github")));
    }

    /// Поднимает одноразовый сервер, отвечающий заданным кодом, и возвращает
    /// его адрес. Нужен, чтобы пройти ветку «узел ответил» по-настоящему.
    fn one_shot_server(code: u16) -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut scratch = [0u8; 1024];
                let _ = stream.read(&mut scratch);
                let body = "проверка";
                let response = format!(
                    "HTTP/1.1 {} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    code,
                    body.len(),
                    body
                );
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://127.0.0.1:{}/latest", port)
    }

    /// Сервер, который первое соединение молча роняет, а второму отвечает.
    /// Так выглядит плохая связь: не отказ, а сорвавшаяся попытка.
    fn flaky_server() -> String {
        use std::io::{Read, Write};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut served = 0;
            while served < 2 {
                if let Ok((mut stream, _)) = listener.accept() {
                    let mut scratch = [0u8; 1024];
                    let _ = stream.read(&mut scratch);
                    if served > 0 {
                        let _ = stream.write_all(
                            b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                        );
                    }
                    served += 1;
                }
            }
        });
        format!("http://127.0.0.1:{}/latest", port)
    }

    /// Сорвавшееся соединение не блокировка. С одной попытки их не различить,
    /// и игрок с плохой связью получал бы окно при каждом запуске.
    #[tokio::test]
    async fn a_flaky_link_gets_a_second_chance() {
        let single = flaky_server();
        let (once, _) = probe_hosts_rounds(&[&single], 1).await;
        assert!(!once, "одна попытка не должна считаться проверкой");

        let retried = flaky_server();
        let (twice, detail) = probe_hosts_rounds(&[&retried], 2).await;
        assert!(twice, "вторая попытка обязана пройти: {}", detail);
    }

    /// Закрытый порт значит то же, что заблокированный узел: соединение не встаёт.
    #[tokio::test]
    async fn closed_door_is_reported_with_a_reason() {
        let (ok, detail) = probe_hosts(&["http://127.0.0.1:1/latest"]).await;
        assert!(!ok);
        assert!(!detail.is_empty(), "причина отказа обязана попасть в окно");
        assert!(detail.contains("127.0.0.1"), "в причине нет адреса: {}", detail);
    }

    /// Одного живого узла достаточно: блокировки часто накрывают только один.
    #[tokio::test]
    async fn one_living_host_out_of_two_is_enough() {
        let alive = one_shot_server(200);
        let (ok, detail) = probe_hosts(&["http://127.0.0.1:1/latest", &alive]).await;
        assert!(ok, "живой узел не засчитан: {}", detail);
        assert!(detail.is_empty());
    }

    /// Ошибка на стороне GitHub не блокировка: путь до него открыт, и окно
    /// про «проверьте подключение» тут только запутает.
    #[tokio::test]
    async fn server_error_still_counts_as_reachable() {
        let grumpy = one_shot_server(500);
        let (ok, _) = probe_hosts(&[&grumpy]).await;
        assert!(ok);
    }

    /// Пустой список означает, что проверять нечем: молча считать это успехом
    /// нельзя: окно тогда не покажется никогда.
    #[tokio::test]
    async fn empty_list_is_not_success() {
        let (ok, detail) = probe_hosts(&[]).await;
        assert!(!ok);
        assert!(!detail.is_empty());
    }

    /// Живая проверка. Запускается вручную:
    /// cargo test github_is_reachable_now -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn github_is_reachable_now() {
        let (ok, detail) = probe_github().await;
        println!("github: {} {}", ok, detail);
        assert!(ok, "GitHub не ответил: {}", detail);
    }
}
