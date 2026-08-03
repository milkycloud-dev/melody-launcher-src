use serde::{Deserialize, Serialize};
use std::time::Duration;

// Источники состояния сервера, от самого свежего к самому живучему.
//
// Первый — сама служба разрешений: она отвечает мгновенно и точно. Но до неё
// добираются не все: у части игроков VPN, и запрос туда просто не доходит —
// статус вечно оставался «проверяем». Остальные адреса это её снимок, который
// раз в пять минут раскладывает сервер milkycloud, и лежит он на других доменах.
const STATUS_SOURCES: &[&str] = &[
    "https://auth.inflexus.world/api/v1/server",
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/server-status.json",
    "https://download.milkycloud.online:2556/server-status.json",
    "https://download.inflexus.world/server-status.json",
];

// Короткий предел на источник. Ждать долго нечего: адресов несколько, и лучше
// быстро перейти к следующему, чем держать человека перед надписью «загрузка».
const SOURCE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ServerState {
    pub state: String,
    pub players: u32,
    pub max: u32,
    pub mode: String,
    pub note: String,
    pub guard: bool,
    #[serde(default)]
    pub source: String,
}

impl Default for ServerState {
    fn default() -> Self {
        Self {
            state: "checking".to_string(),
            players: 0,
            max: 0,
            mode: "on".to_string(),
            note: String::new(),
            guard: false,
            source: String::new(),
        }
    }
}

fn parse(body: &serde_json::Value, source: &str) -> ServerState {
    let mode = body["mode"].as_str().unwrap_or("on").to_string();
    ServerState {
        state: body["state"].as_str().unwrap_or("checking").to_string(),
        players: body["players"].as_u64().unwrap_or(0) as u32,
        max: body["max"].as_u64().unwrap_or(0) as u32,
        mode: if matches!(mode.as_str(), "on" | "tech" | "off") {
            mode
        } else {
            "on".to_string()
        },
        note: body["note"].as_str().unwrap_or("").to_string(),
        guard: body["guard"].as_bool().unwrap_or(false),
        source: source.to_string(),
    }
}

#[tauri::command]
pub async fn server_status(sources: Vec<String>) -> ServerState {
    let client = match crate::utils::fetchmanifest::build_client() {
        Ok(c) => c,
        Err(_) => return ServerState::default(),
    };

    let mut list: Vec<String> = Vec::new();
    for url in sources.iter().map(|u| u.trim()) {
        if url.starts_with("https://") && !list.iter().any(|u| u == url) {
            list.push(url.to_string());
        }
    }
    let gate = crate::minecraft::gate::gate_url("/api/v1/server");
    if !list.iter().any(|u| *u == gate) {
        list.insert(0, gate);
    }
    for url in STATUS_SOURCES {
        if !list.iter().any(|u| u == url) {
            list.push((*url).to_string());
        }
    }

    // Все источники опрашиваются РАЗОМ, а не по очереди.
    //
    // По очереди недоступный первый адрес отъедал бы свой таймаут у каждого
    // следующего, и на плохой связи статус приезжал бы через десятки секунд.
    let ts = crate::utils::mirrors::cache_buster();
    let mut tasks = Vec::with_capacity(list.len());
    for url in list {
        let client = client.clone();
        let full = if url.contains('?') {
            format!("{}&t={}", url, ts)
        } else {
            format!("{}?t={}", url, ts)
        };
        tasks.push(tokio::spawn(async move {
            let response = client.get(&full).timeout(SOURCE_TIMEOUT).send().await.ok()?;
            if !response.status().is_success() {
                return None;
            }
            let body = response.json::<serde_json::Value>().await.ok()?;
            Some(parse(&body, &url))
        }));
    }

    // Ответы принимаются в порядке списка: живая служба точнее снимка, поэтому
    // её ответ предпочитается, даже если зеркало ответило раньше.
    for task in tasks {
        if let Ok(Some(state)) = task.await {
            tracing::debug!("[Server] состояние с {}", state.source);
            return state;
        }
    }

    tracing::info!("[Server] ни один источник состояния не ответил");
    ServerState::default()
}
