use reqwest;
use serde::Serialize;
use std::collections::HashMap;

// Для автоматической сериализации HashMap в JS-объект
#[derive(Serialize)]
struct TwitchStatus(HashMap<String, bool>);

#[tauri::command]
pub async fn check_broadcast(logins: Vec<String>) -> Result<HashMap<String, bool>, String> {
    let mut results = HashMap::new();

    for login in logins {
        let clean_login = login.trim().to_lowercase();
        if clean_login.is_empty() {
            continue;
        }

        // Используем decapi.me для точной проверки онлайна
        let url = format!("https://decapi.me/twitch/uptime/{}", clean_login);

        let is_live = match reqwest::get(&url).await {
            Ok(resp) => {
                match resp.text().await {
                    Ok(body) => {
                        // Если стрим оффлайн, decapi возвращает "username is offline"
                        !body.contains("offline") && !body.contains("Error") && !body.contains("User not found")
                    }
                    Err(_) => false
                }
            }
            Err(_) => false
        };

        results.insert(clean_login, is_live);
        // Небольшая задержка, чтобы не получить бан за частые запросы
        tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
    }

    Ok(results)
}
