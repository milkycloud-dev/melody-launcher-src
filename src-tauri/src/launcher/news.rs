use serde::{Deserialize, Serialize};
use std::time::Duration;

const NEWS_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/news-v6.json",
    "https://download.inflexus.world/news-v6.json",
];

const PUBLISH_ENDPOINT: &str = "https://api.inflexus.world/api/news/publish";
const PUBLISH_TIMEOUT: Duration = Duration::from_secs(90);

const UPLOAD_ENDPOINT: &str = "https://api.inflexus.world/api/pics/upload";
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(120);
const UPLOAD_MAX_BYTES: u64 = 6 * 1024 * 1024;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NewsCard {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub tag: String,
}

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NewsV6 {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub updated_by: String,
    #[serde(default)]
    pub cards: Vec<NewsCard>,
}

#[tauri::command]
pub async fn fetch_news_v6(mirrors: Vec<String>) -> NewsV6 {
    let client = match crate::utils::fetchmanifest::build_client() {
        Ok(c) => c,
        Err(_) => return NewsV6::default(),
    };
    let list = crate::utils::mirrors::resolve_mirrors(&mirrors, NEWS_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();

    match crate::utils::mirrors::fetch_first_available(&client, &list, ts).await {
        Some((source, body)) => match serde_json::from_str::<NewsV6>(&body) {
            Ok(news) => {
                tracing::info!("[News] v{} с {} · карточек {}", news.version, source, news.cards.len());
                news
            }
            Err(e) => {
                tracing::warn!("[News] Некорректный news-v6.json с {}: {}", source, e);
                NewsV6::default()
            }
        },
        None => NewsV6::default(),
    }
}

#[tauri::command]
pub async fn is_news_editor() -> bool {
    let client = match crate::utils::fetchmanifest::build_api_client() {
        Ok(c) => c,
        Err(_) => return false,
    };
    let hwid = crate::utils::crash_log_handler::generate_hwid();
    let url = format!(
        "{}/api/v1/news/editor?hwid={}",
        crate::minecraft::gate::gate_url(""),
        urlencoding_lite(&hwid)
    );
    let request = crate::utils::install_key::apply(
        client.get(&url).timeout(Duration::from_secs(12)),
        "GET",
        &url,
        b"",
    );
    match request.send().await {
        Ok(r) => match r.json::<serde_json::Value>().await {
            Ok(v) => v["editor"].as_bool().unwrap_or(false),
            Err(_) => false,
        },
        Err(_) => false,
    }
}

fn urlencoding_lite(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') {
                c.to_string()
            } else {
                format!("%{:02X}", c as u32)
            }
        })
        .collect()
}

#[derive(Serialize, Debug, Clone)]
pub struct PublishResult {
    pub ok: bool,
    pub status: String,
    pub detail: String,
}

#[tauri::command]
pub async fn publish_news_v6(
    endpoint: String,
    nick: String,
    news: NewsV6,
) -> PublishResult {
    let client = match crate::utils::fetchmanifest::build_api_client() {
        Ok(c) => c,
        Err(e) => {
            return PublishResult {
                ok: false,
                status: "no_client".into(),
                detail: e,
            }
        }
    };

    let url = if crate::utils::fetchmanifest::is_api_url(endpoint.trim()) {
        endpoint.trim().to_string()
    } else {
        PUBLISH_ENDPOINT.to_string()
    };

    let hwid = crate::utils::crash_log_handler::generate_hwid();
    let mut payload = news;
    payload.version = 6;

    let body = match serde_json::to_vec(&payload) {
        Ok(b) => b,
        Err(e) => {
            return PublishResult { ok: false, status: "bad_payload".into(), detail: e.to_string() }
        }
    };
    let request = client
        .post(&url)
        .timeout(PUBLISH_TIMEOUT)
        .header("X-Editor-Hwid", hwid)
        .header("X-Editor-Nick", nick)
        .header("Content-Type", "application/json")
        .body(body.clone());
    let response = crate::utils::install_key::apply(request, "POST", &url, &body).send().await;

    match response {
        Ok(r) => {
            let code = r.status();
            let body = r.text().await.unwrap_or_default();
            let status = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v["status"].as_str().map(|s| s.to_string()))
                .unwrap_or_else(|| code.as_u16().to_string());
            let pending = code.as_u16() == 409 && status.contains("подтвержд");
            PublishResult {
                ok: code.is_success() || pending,
                status: if pending { "pending".to_string() } else { status },
                detail: body.chars().take(400).collect(),
            }
        }
        Err(e) => PublishResult {
            ok: false,
            status: "network".into(),
            detail: e.to_string(),
        },
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct UploadResult {
    pub ok: bool,
    pub status: String,
    pub url: String,
    pub detail: String,
}

fn upload_failed(status: &str, detail: impl Into<String>) -> UploadResult {
    UploadResult {
        ok: false,
        status: status.into(),
        url: String::new(),
        detail: detail.into(),
    }
}

#[tauri::command]
pub async fn upload_news_image(endpoint: String, nick: String, path: String) -> UploadResult {
    let file = std::path::PathBuf::from(&path);
    let size = match tokio::fs::metadata(&file).await {
        Ok(m) => m.len(),
        Err(e) => return upload_failed("no_file", e.to_string()),
    };
    if size == 0 || size > UPLOAD_MAX_BYTES {
        return upload_failed(
            "too_big",
            format!("{} МиБ, предел {} МиБ", size / 1048576, UPLOAD_MAX_BYTES / 1048576),
        );
    }

    let bytes = match tokio::fs::read(&file).await {
        Ok(b) => b,
        Err(e) => return upload_failed("no_file", e.to_string()),
    };

    let client = match crate::utils::fetchmanifest::build_api_client() {
        Ok(c) => c,
        Err(e) => return upload_failed("no_client", e),
    };

    let url = if crate::utils::fetchmanifest::is_api_url(endpoint.trim()) {
        endpoint.trim().to_string()
    } else {
        UPLOAD_ENDPOINT.to_string()
    };

    let hwid = crate::utils::crash_log_handler::generate_hwid();
    let request = client
        .post(&url)
        .timeout(UPLOAD_TIMEOUT)
        .header("X-Editor-Hwid", hwid)
        .header("X-Editor-Nick", nick)
        .header("Content-Type", "application/octet-stream")
        .body(bytes.clone());
    let response = crate::utils::install_key::apply(request, "POST", &url, &bytes).send().await;

    match response {
        Ok(r) => {
            let code = r.status();
            let body = r.text().await.unwrap_or_default();
            let parsed = serde_json::from_str::<serde_json::Value>(&body).ok();
            let status = parsed
                .as_ref()
                .and_then(|v| v["status"].as_str().map(|s| s.to_string()))
                .unwrap_or_else(|| code.as_u16().to_string());
            let link = parsed
                .as_ref()
                .and_then(|v| v["url"].as_str().map(|s| s.to_string()))
                .unwrap_or_default();
            if code.is_success() && !link.is_empty() {
                tracing::info!("[News] картинка загружена: {}", link);
            }
            UploadResult {
                ok: code.is_success() && !link.is_empty(),
                status,
                url: link,
                detail: body.chars().take(300).collect(),
            }
        }
        Err(e) => upload_failed("network", e.to_string()),
    }
}
