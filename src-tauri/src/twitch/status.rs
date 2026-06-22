// =============================================================================
// Модуль интеграции с Twitch / Twitch Integration Module
// =============================================================================
//
// Отвечает за проверку статуса трансляций (онлайн/оффлайн) стримеров
// без необходимости авторизации и использования официального Twitch API.
// =============================================================================

use reqwest;
use serde::Serialize;
use std::collections::HashMap;

/// Обёртка для автоматической сериализации HashMap в JS-объект.
#[derive(Serialize)]
struct TwitchStatus(HashMap<String, bool>);

/// Tauri-команда для проверки статуса нескольких стримеров.
/// Принимает массив логинов Twitch (например, ["inflexus", "milkycloud"]).
/// Возвращает словарь (HashMap), где ключ - это логин, а значение - статус (true = онлайн).
#[tauri::command]
pub async fn check_broadcast(logins: Vec<String>) -> Result<HashMap<String, bool>, String> {
    let mut results = HashMap::new();

    for login in logins {
        let clean_login = login.trim().to_lowercase();
        // Пропускаем пустые логины
        if clean_login.is_empty() {
            continue;
        }

        // Используем открытое API decapi.me для точной проверки онлайна без токенов
        let url = format!("https://decapi.me/twitch/uptime/{}", clean_login);

        // Отправляем HTTP GET запрос
        let is_live = match reqwest::get(&url).await {
            Ok(resp) => {
                match resp.text().await {
                    Ok(body) => {
                        // Если стрим оффлайн, decapi возвращает строку "username is offline".
                        // Если стрим онлайн, возвращается время аптайма (например, "2 hours, 10 mins").
                        // Если канала не существует, возвращается "User not found".
                        !body.contains("offline") && !body.contains("Error") && !body.contains("User not found")
                    }
                    Err(_) => false // В случае ошибки чтения тела считаем оффлайн
                }
            }
            Err(_) => false // В случае ошибки запроса считаем оффлайн
        };

        // Записываем результат проверки в итоговый словарь
        results.insert(clean_login, is_live);
        
        // Небольшая задержка между запросами, чтобы избежать блокировки (Rate Limit)
        // со стороны API decapi.me за слишком частые запросы (спам).
        tokio::time::sleep(tokio::time::Duration::from_millis(300)).await;
    }

    // Возвращаем результат во фронтенд
    Ok(results)
}
