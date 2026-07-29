// =============================================================================
// Gate — авторизация входа на сервер / Server entry authorisation
// =============================================================================
//
// Перед запуском игры лаунчер запрашивает у сервера краткоживущее разрешение
// на вход. Плагин на игровом сервере ищет это разрешение, когда игрок
// подключается: нет разрешения — игрок не заходит.
//
// Так сервер отличает запуск через фирменный лаунчер от стороннего клиента.
//
// Before starting the game the launcher requests a short-lived entry permit
// from the server. The plugin on the game server looks that permit up when the
// player connects: no permit — no entry.
//
// This is how the server tells a launch through the official launcher from a
// third-party client.
// =============================================================================

use serde::{Deserialize, Serialize};

use crate::minecraft::session_probe::SessionState;

/// Точка выдачи разрешения. Домен, а не IP: адрес сервера может смениться,
/// и зашитый в бинарник IP сломал бы вход у всех разом.
/// Permit endpoint. A domain rather than an IP: the server address can change,
/// and a hardcoded IP would break entry for everyone at once.
const GATE_SESSION_URL: &str = "https://auth.inflexus.world/api/v1/session";
const GATE_REVOKE_URL: &str = "https://auth.inflexus.world/api/v1/session/revoke";

#[derive(Serialize)]
struct SessionRequest<'a> {
    nick: &'a str,
    hwid: &'a str,
    version: &'a str,

    /// Состояние игровой сессии. Отсутствует в первом запросе — игра тогда ещё
    /// не запущена, и проверять нечего.
    /// Game session state. Absent on the first request — the game is not running
    /// yet and there is nothing to check.
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<SessionState>,
}

/// Ответ сервера авторизации.
///
/// Адрес игрового сервера приходит отсюда, а не зашит в лаунчер: за каким
/// узлом наблюдать, решает сервер, и сменить его можно без новой сборки.
///
/// Reply from the auth server.
///
/// The game server address comes from here rather than being hardcoded: the
/// server decides which endpoint to watch, and it can change without a new build.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct SessionReply {
    #[serde(default)]
    pub watch_host: String,
    #[serde(default)]
    pub watch_port: u16,
}

/// Запрашивает разрешение на вход.
///
/// Возвращает `Ok(())`, когда сервер разрешение выдал. Любая ошибка сети или
/// отказ сервера возвращаются как `Err` с текстом, понятным игроку, —
/// вызывающий код решает, прерывать запуск или пустить дальше.
///
/// Requests an entry permit.
///
/// Returns `Ok(())` once the server has issued the permit. Any network error or
/// server refusal comes back as `Err` carrying player-readable text — the
/// caller decides whether to abort the launch or continue.
pub async fn request_entry_permit(nick: &str, hwid: &str) -> Result<SessionReply, String> {
    request_entry_permit_with(nick, hwid, None).await
}

/// То же, но с состоянием игровой сессии: подключена ли наша игра к серверу и
/// нет ли рядом чужих соединений к нему. Используется продлением во время игры.
///
/// The same, carrying the game session state: whether our game is connected to
/// the server and whether foreign connections to it sit alongside. Used by the
/// in-game renewal.
pub async fn request_entry_permit_with(
    nick: &str,
    hwid: &str,
    session: Option<SessionState>,
) -> Result<SessionReply, String> {
    if nick.trim().is_empty() {
        return Err("Не указан игровой ник".to_string());
    }

    let client = crate::utils::fetchmanifest::build_client()?;
    let body = SessionRequest {
        nick: nick.trim(),
        hwid,
        version: env!("CARGO_PKG_VERSION"),
        session,
    };

    // Обрыв сети повторяем, отказ сервера — нет.
    //
    // Одна неудачная попытка раньше означала запуск игры без разрешения, а на
    // сервере это выглядит ровно как сторонний клиент: игрок с настоящим
    // лаунчером получал кик «войдите через официальный лаунчер». Моргнувший
    // Wi-Fi не должен так выглядеть, поэтому сетевые ошибки перезапрашиваем.
    // Осмысленный ответ сервера (отказ по нику, лимит) повторять бессмысленно —
    // он не изменится, и лишние попытки только задержат запуск.
    //
    // A network drop is retried, a server refusal is not.
    //
    // A single failed attempt used to mean launching the game with no permit,
    // which on the server looks exactly like a third-party client: a player on
    // the real launcher got kicked with "use the official launcher". A blinking
    // Wi-Fi must not look like that, so network errors are re-requested. A
    // meaningful server answer (bad nick, rate limit) is pointless to repeat —
    // it will not change, and extra attempts only delay the launch.
    const ATTEMPTS: u32 = 3;
    let mut last_network_error = String::new();
    let mut response = None;

    for attempt in 1..=ATTEMPTS {
        match client.post(GATE_SESSION_URL).json(&body).send().await {
            Ok(r) => {
                response = Some(r);
                break;
            }
            Err(e) => {
                last_network_error = e.to_string();
                tracing::warn!(
                    "[Gate] Попытка {}/{} не удалась: {}",
                    attempt,
                    ATTEMPTS,
                    last_network_error
                );
                if attempt < ATTEMPTS {
                    tokio::time::sleep(std::time::Duration::from_millis(
                        1200 * attempt as u64,
                    ))
                    .await;
                }
            }
        }
    }

    let response = match response {
        Some(r) => r,
        None => {
            return Err(format!(
                "Сервер авторизации недоступен ({} попытки): {}",
                ATTEMPTS, last_network_error
            ))
        }
    };

    let status = response.status();
    if status.is_success() {
        tracing::info!("[Gate] Разрешение на вход получено для {}", nick);
        // Разбор ответа не обязан удаться: старый сервер адреса наблюдения не
        // присылает, и это не причина считать разрешение неполученным.
        // Parsing the reply may fail: an older server sends no watch address,
        // and that is no reason to treat the permit as not issued.
        let reply = response.json::<SessionReply>().await.unwrap_or_default();
        return Ok(reply);
    }

    // Разбираем ответ, чтобы показать игроку причину, а не голый код HTTP.
    // Parse the response so the player sees a reason rather than a bare HTTP code.
    let text = response.text().await.unwrap_or_default();
    let reason = if text.contains("bad_nick") {
        "Ник не соответствует требованиям сервера (3-16 символов, латиница, цифры, _)"
    } else if text.contains("bad_hwid") {
        "Не удалось определить идентификатор устройства"
    } else if text.contains("rate_limited") {
        "Слишком много попыток входа. Подождите минуту и попробуйте снова"
    } else if status.as_u16() == 403 {
        "Сервер отклонил запрос авторизации"
    } else {
        "Сервер авторизации вернул ошибку"
    };

    tracing::warn!("[Gate] Отказ: HTTP {} {}", status, text);
    Err(reason.to_string())
}

/// Отзывает разрешение: игра закрыта, сессия окончена.
///
/// Без отзыва после выхода из игры разрешение остаётся действительным до конца
/// своего срока, хотя сессии уже нет.
///
/// Ошибку не считаем важной: если отзыв не дошёл, разрешение всё равно истечёт
/// само, а подтверждения уже прекратились.
///
/// Revokes the permit: the game is closed, the session is over.
///
/// Without it, closing the game leaves the permit valid for the rest of its
/// lifetime even though the session is over.
///
/// A failure here is not important: an un-revoked permit still expires on its
/// own, and renewals have already stopped.
pub async fn revoke_entry_permit(nick: &str, hwid: &str) -> Result<(), String> {
    let client = crate::utils::fetchmanifest::build_client()?;
    let body = SessionRequest {
        nick: nick.trim(),
        hwid,
        version: env!("CARGO_PKG_VERSION"),
        session: None,
    };

    let response = client
        .post(GATE_REVOKE_URL)
        .json(&body)
        .send()
        .await
        .map_err(|e| format!("сеть: {}", e))?;

    if response.status().is_success() {
        tracing::info!("[Gate] Разрешение отозвано для {}", nick);
        Ok(())
    } else {
        Err(format!("HTTP {}", response.status()))
    }
}
