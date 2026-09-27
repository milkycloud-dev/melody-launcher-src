// =============================================================================
// Gate: авторизация входа на сервер / Server entry authorisation
// =============================================================================
//
// Перед запуском игры лаунчер запрашивает у сервера краткоживущее разрешение
// на вход. Плагин на игровом сервере ищет это разрешение, когда игрок
// подключается: нет разрешения, игрок не заходит.
//
// Так сервер отличает запуск через фирменный лаунчер от стороннего клиента.
//
// Before starting the game the launcher requests a short-lived entry permit
// from the server. The plugin on the game server looks that permit up when the
// player connects: no permit, no entry.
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
const GATE_BUILTIN_BASE: &str = "https://auth.inflexus.world";

/// Основание адреса, присланное сервером. Пусто значит встроенное.
///
/// Хранится отдельно от настроек, потому что запросы Gate уходят из мест, где
/// конфига под рукой нет: из задачи подтверждения сессии и из проверки при
/// открытии лаунчера.
///
/// Base address supplied by the server. Empty means the built-in one is used.
///
/// Kept apart from the config because Gate requests originate where the config
/// is not at hand: the session-confirmation task and the check at launcher start.
static GATE_BASE: std::sync::RwLock<String> = std::sync::RwLock::new(String::new());

/// Запоминает основание адреса из серверных настроек.
///
/// Встроенный адрес остаётся страховкой: пустое или неверное значение не должно
/// оставить лаунчер вообще без точки входа, а это чинилось бы только новой
/// сборкой.
///
/// Remembers the base address from the server settings.
///
/// The built-in address stays as a safety net: an empty or malformed value must
/// not leave the launcher with no entry point at all, which would be fixable
/// only by a new build.
pub fn set_gate_base(base: &str) {
    let trimmed = base.trim().trim_end_matches('/');
    if !trimmed.starts_with("https://") {
        return;
    }
    if let Ok(mut w) = GATE_BASE.write() {
        if *w != trimmed {
            tracing::info!("[Gate] Адрес службы разрешений: {}", trimmed);
            *w = trimmed.to_string();
        }
    }
}

pub(crate) fn gate_url(path: &str) -> String {
    let base = GATE_BASE
        .read()
        .ok()
        .map(|b| b.clone())
        .filter(|b| !b.is_empty())
        .unwrap_or_else(|| GATE_BUILTIN_BASE.to_string());
    format!("{}{}", base, path)
}

/// Предел ожидания для запросов Gate.
///
/// Общий HTTP-клиент настроен на десять минут. Это разумно для скачивания
/// сборки, но не для подтверждения сессии, которое повторяется каждые 45
/// секунд. Один зависший запрос с таким пределом останавливал подтверждения на
/// девять минут, разрешение протухало, и игрока выбрасывало.
///
/// Timeout for Gate requests.
///
/// The shared HTTP client is set to ten minutes, which is sensible for
/// downloading the modpack but not for a session confirmation repeated every 45
/// seconds. One hung request at that limit stalled confirmations for nine
/// minutes, the permit expired, and the player was dropped.
pub(crate) fn gate_timeout() -> std::time::Duration {
    std::time::Duration::from_secs(crate::launcher::tuning::gate().timeout_secs)
}

/// Метка, по которой вызывающий код отличает блокировку устройства от
/// обычной ошибки. Текстом, а не отдельным типом ошибки: тип потребовал бы
/// переписать все места, которые сейчас работают со строкой.
///
/// Marker telling the caller a device block apart from an ordinary error.
/// A string rather than a dedicated error type: a type would mean rewriting
/// every place that currently works with the string.
pub const BAN_MARKER: &str = "__HWID_BANNED__";
pub const UPDATE_MARKER: &str = "__UPDATE_REQUIRED__";

async fn signed_post(
    client: &reqwest::Client,
    path: &str,
    body: &[u8],
) -> Result<reqwest::Response, reqwest::Error> {
    let url = gate_url(path);
    let builder = client
        .post(&url)
        .timeout(gate_timeout())
        .header("Content-Type", "application/json")
        .body(body.to_vec());
    crate::utils::install_key::apply(builder, "POST", &url, body).send().await
}

#[derive(Serialize)]
struct SessionRequest<'a> {
    nick: &'a str,
    hwid: &'a str,
    version: &'a str,

    /// Состояние игровой сессии. Отсутствует в первом запросе: игра тогда ещё
    /// не запущена, и проверять нечего.
    /// Game session state. Absent on the first request: the game is not running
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
/// Подробности блокировки, как их видит игрок.
///
/// Причина, автор и срок нужны в самом окне: без них игрок идёт выяснять это в
/// чат, а модератор отвечает то же самое вручную.
///
/// Block details as the player sees them.
///
/// Reason, author and expiry belong in the window itself: without them the
/// player goes to ask in chat and a moderator repeats the same answer by hand.
#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct BanInfo {
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub nicks: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub actor: String,
    /// Метка времени окончания в миллисекундах. Пусто значит, что бан бессрочный.
    /// End timestamp in milliseconds. Empty means the ban is permanent.
    #[serde(default)]
    pub date_end: String,
    #[serde(default)]
    pub permanent: i32,
}

/// Пометка о кике живым модератором.
///
/// Приходит в УСПЕШНОМ ответе, а не отказом: кик не запрещает вернуться, и
/// отказ означал бы блокировку входа тому, кому вход разрешён.
///
/// A notice about a kick by a live moderator.
///
/// It arrives in a SUCCESSFUL reply rather than a refusal: a kick does not
/// forbid returning, and a refusal would block entry for somebody who is
/// allowed in.
#[derive(Deserialize, Serialize, Debug, Clone, Default)]
pub struct KickNotice {
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Deserialize, Debug, Clone, Default)]
pub struct SessionReply {
    #[serde(default)]
    pub watch_host: String,
    #[serde(default)]
    pub watch_port: u16,

    /// Пометка о кике, если она была. Отдаётся сервером ровно один раз.
    /// The kick notice, if there was one. The server hands it over exactly once.
    #[serde(default)]
    pub kick: Option<KickNotice>,
}

/// Запрашивает разрешение на вход.
///
/// Возвращает `Ok(())`, когда сервер разрешение выдал. Любая ошибка сети или
/// отказ сервера возвращаются как `Err` с текстом, понятным игроку,
/// вызывающий код решает, прерывать запуск или пустить дальше.
///
/// Requests an entry permit.
///
/// Returns `Ok(())` once the server has issued the permit. Any network error or
/// server refusal comes back as `Err` carrying player-readable text; the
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

    let client = crate::utils::fetchmanifest::build_api_client()?;
    let body = SessionRequest {
        nick: nick.trim(),
        hwid,
        version: env!("CARGO_PKG_VERSION"),
        session,
    };
    let body = serde_json::to_vec(&body).map_err(|e| e.to_string())?;

    // Обрыв сети повторяем, отказ сервера нет.
    //
    // Одна неудачная попытка раньше означала запуск игры без разрешения, а на
    // сервере это выглядит ровно как сторонний клиент: игрок с настоящим
    // лаунчером получал кик «войдите через официальный лаунчер». Моргнувший
    // Wi-Fi не должен так выглядеть, поэтому сетевые ошибки перезапрашиваем.
    // Осмысленный ответ сервера (отказ по нику, лимит) повторять бессмысленно:
    // он не изменится, и лишние попытки только задержат запуск.
    //
    // A network drop is retried, a server refusal is not.
    //
    // A single failed attempt used to mean launching the game with no permit,
    // which on the server looks exactly like a third-party client: a player on
    // the real launcher got kicked with "use the official launcher". A blinking
    // Wi-Fi must not look like that, so network errors are re-requested. A
    // meaningful server answer (bad nick, rate limit) is pointless to repeat:
    // it will not change, and extra attempts only delay the launch.
    const ATTEMPTS: u32 = 3;
    let mut last_network_error = String::new();
    let mut response = None;

    for attempt in 1..=ATTEMPTS {
        match signed_post(&client, "/api/v1/session", &body).await {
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
            return Err(crate::launcher::tuning::text_with(
                "gate.unreachable",
                "Сервер авторизации недоступен ({attempts} попытки): {error}",
                &[("attempts", &ATTEMPTS.to_string()), ("error", &last_network_error)],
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

    // Блокировка устройства это единственный отказ, который обязан ОСТАНОВИТЬ
    // запуск. Остальные причины лаунчер переживает и пускает игрока дальше:
    // окончательное решение принимает сервер. Здесь же смысла продолжать нет:
    // игра всё равно не пустит, а игрок потратит время на загрузку.
    //
    // A device block is the only refusal that must STOP the launch. Every other
    // reason is survivable and the launcher proceeds: the server makes the final
    // call. Here there is no point continuing: the game will refuse anyway and
    // the player would waste time loading.
    if text.contains("_banned") {
        // Подробности передаём как есть, разбирает их фронтенд: добавить поле
        // на сервере тогда можно будет без правки лаунчера.
        //
        // Details are passed through verbatim and parsed by the frontend: a new
        // field on the server then needs no launcher change.
        return Err(format!("{}{}", BAN_MARKER, text));
    }

    if text.contains("update_required") {
        return Err(format!("{}{}", UPDATE_MARKER, text));
    }

    let reason = if text.contains("bad_nick") {
        crate::launcher::tuning::text("gate.bad_nick", "Ник не соответствует требованиям сервера (3-16 символов, латиница, цифры, _)")
    } else if text.contains("bad_hwid") {
        crate::launcher::tuning::text("gate.bad_hwid", "Не удалось определить идентификатор устройства")
    } else if text.contains("rate_limited") {
        crate::launcher::tuning::text("gate.rate_limited", "Слишком много попыток входа. Подождите минуту и попробуйте снова")
    } else if text.contains("install_limit") {
        crate::launcher::tuning::text("gate.install_limit", "С этого адреса сегодня уже зарегистрировано много новых установок. Попробуйте завтра или напишите администрации")
    } else if text.contains("install_") {
        crate::launcher::tuning::text("gate.install_rejected", "Сервер не принял подпись этой установки лаунчера. Перезапустите лаунчер; если не поможет, напишите администрации")
    } else if status.as_u16() == 403 {
        crate::launcher::tuning::text("gate.refused", "Сервер отклонил запрос авторизации")
    } else {
        crate::launcher::tuning::text("gate.error", "Сервер авторизации вернул ошибку")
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
    let client = crate::utils::fetchmanifest::build_api_client()?;
    let body = SessionRequest {
        nick: nick.trim(),
        hwid,
        version: env!("CARGO_PKG_VERSION"),
        session: None,
    };
    let body = serde_json::to_vec(&body).map_err(|e| e.to_string())?;

    let response = signed_post(&client, "/api/v1/session/revoke", &body)
        .await
        .map_err(|e| format!("сеть: {}", e))?;

    if response.status().is_success() {
        tracing::info!("[Gate] Разрешение отозвано для {}", nick);
        Ok(())
    } else {
        Err(format!("HTTP {}", response.status()))
    }
}

/// Проверяет, не заблокировано ли устройство, ДО запуска игры.
///
/// Вызывается при открытии лаунчера. Игрок должен узнать о блокировке сразу, а
/// не после того, как дождётся загрузки и упрётся в отказ у самой двери.
///
/// Возвращает `Ok(Some(ники))`, когда устройство заблокировано, `Ok(None)`,
/// когда нет. Ошибка сети тоже даёт `Ok(None)`: недоступный сервер не повод
/// объявлять человека забаненным.
///
/// Checks whether the device is blocked BEFORE the game starts.
///
/// Called when the launcher opens. A player must learn about a block right away
/// rather than after waiting through the download only to be turned away.
///
/// Returns `Ok(Some(nicknames))` when the device is blocked, `Ok(None)` when it
/// is not. A network error is also `Ok(None)`: an unreachable server is no
/// reason to declare somebody banned.
#[tauri::command]
pub async fn check_device_ban(nick: String) -> Option<BanInfo> {
    let tuning = crate::launcher::tuning::gate();
    if !tuning.enabled || !tuning.device_ban_check {
        return None;
    }
    let hwid = crate::utils::crash_log_handler::generate_hwid();
    let client = crate::utils::fetchmanifest::build_api_client().ok()?;

    let body = SessionRequest {
        nick: if nick.trim().is_empty() { "probe" } else { nick.trim() },
        hwid: &hwid,
        version: env!("CARGO_PKG_VERSION"),
        session: None,
    };
    let body = serde_json::to_vec(&body).ok()?;

    // Отдельная точка проверки, а не выдача разрешения: открытие лаунчера не
    // должно создавать сессию: разрешение выдаётся только по кнопке «Запустить».
    //
    // A dedicated probe endpoint rather than issuing a permit: opening the
    // launcher must not create a session: a permit is issued only on "Launch".
    let response = signed_post(&client, "/api/v1/session/check", &body).await.ok()?;

    if response.status().as_u16() != 403 {
        return None;
    }
    let text = response.text().await.ok()?;
    if !text.contains("_banned") {
        return None;
    }
    serde_json::from_str::<BanInfo>(&text).ok()
}
