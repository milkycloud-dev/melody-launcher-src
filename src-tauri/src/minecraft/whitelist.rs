// =============================================================================
// Подписанный вайтлист античита / Signed anti-cheat whitelist
// =============================================================================
//
// Вайтлист это канал ОБХОДА античита, поэтому он обязан быть подписан.
// Без подписи любой игрок мог бы подменить файл через hosts/локальный прокси
// и отключить античит себе: TLS от этого не защищает, так как перенаправление
// происходит на машине самого игрока.
//
// The whitelist is an anti-cheat BYPASS channel, so it must be signed.
// Without a signature any player could swap the file via hosts/local proxy and
// disable the anti-cheat for themselves: TLS does not help, because the
// redirect happens on the player's own machine.
//
// Формат файла на сервере / Server-side file format:
//   {"v":1,"alg":"ed25519","sig":"<b64 подпись по raw payload>","payload":"<b64 json>"}
//
// Подпись считается по СЫРЫМ байтам payload (не по base64), та же схема,
// что использовалась для manifest V2.1.
// The signature covers the RAW payload bytes (not the base64), the same scheme
// that was used for the V2.1 manifest.
//
// ВАЖНО: при любой ошибке (нет сети, битая подпись, истёк срок) вайтлист
// считается ПУСТЫМ, то есть античит работает в полную силу. Fail-closed.
// IMPORTANT: on any error (no network, bad signature, expired) the whitelist is
// treated as EMPTY, i.e. the anti-cheat stays fully enforced. Fail-closed.
// =============================================================================

use std::sync::RwLock;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};

pub const WHITELIST_URL: &str =
    "https://download.inflexus.world/cloud/anticheat_whitelist.json";

pub(crate) fn cache_max_age_secs() -> u64 {
    crate::launcher::tuning::anticheat().whitelist_cache_days * 24 * 3600
}

#[derive(Deserialize)]
struct SignedEnvelope {
    #[serde(default)]
    alg: String,
    #[serde(default)]
    kid: String,
    sig: String,
    payload: String,
}

#[derive(Deserialize, Debug, Default, Clone)]
pub struct WhitelistPayload {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub generated: u64,
    #[serde(default)]
    pub expires: u64,
    /// Ники, которым античит полностью отключён
    /// Nicknames for which the anti-cheat is fully disabled
    #[serde(default)]
    pub bypass_nicknames: Vec<String>,
    /// Разрешённые ресурспаки, сверяются по SHA-256
    /// Allowed resourcepacks, matched by SHA-256
    #[serde(default)]
    pub allowed_resourcepacks: Vec<AllowedPack>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct AllowedPack {
    pub sha256: String,
    #[serde(default)]
    pub name: String,
}

/// Проверенный вайтлист в ОЗУ. None = ещё не загружен, античит по умолчанию строгий.
/// Verified whitelist in RAM. None = not loaded yet, anti-cheat defaults to strict.
pub static WHITELIST: RwLock<Option<WhitelistPayload>> = RwLock::new(None);

#[derive(Serialize, Clone, Debug, Default)]
pub struct WhitelistStatus {
    pub state: String,
    pub reason: String,
    pub generated: u64,
    pub expires: u64,
    pub nicknames: usize,
    pub packs: usize,
}

pub static STATUS: RwLock<Option<WhitelistStatus>> = RwLock::new(None);

#[derive(Serialize, Deserialize)]
struct CachedWhitelist {
    body: String,
    fetched_at: u64,
}

pub fn verify_and_parse_with(
    keys: &[(&str, &str)],
    body: &str,
    now_unix: u64,
) -> Result<WhitelistPayload, String> {
    let envelope: SignedEnvelope =
        serde_json::from_str(body).map_err(|e| format!("файл не разобран: {}", e))?;
    if !envelope.alg.is_empty() && envelope.alg != "ed25519" {
        return Err(format!("алгоритм {} не поддерживается", envelope.alg));
    }
    let raw = B64
        .decode(&envelope.payload)
        .map_err(|e| format!("содержимое не base64: {}", e))?;
    crate::utils::signing::verify(keys, &raw, &envelope.kid, &envelope.sig)
        .map_err(|e| format!("подпись: {}", e))?;
    let payload: WhitelistPayload = serde_json::from_slice(&raw)
        .map_err(|e| format!("содержимое не разобрано: {}", e))?;
    if payload.expires > 0 && now_unix > payload.expires {
        return Err(format!("истёк срок действия ({})", payload.expires));
    }
    Ok(payload)
}

pub fn verify_and_parse(body: &str, now_unix: u64) -> Result<WhitelistPayload, String> {
    verify_and_parse_with(crate::utils::signing::WHITELIST_KEYS, body, now_unix)
}

fn cache_path() -> Option<std::path::PathBuf> {
    let dir = dirs::data_local_dir()?.join("NoteBuns");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("whitelist_signed.json"))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn apply(payload: WhitelistPayload, state: &str, reason: String) {
    let status = WhitelistStatus {
        state: state.to_string(),
        reason,
        generated: payload.generated,
        expires: payload.expires,
        nicknames: payload.bypass_nicknames.len(),
        packs: payload.allowed_resourcepacks.len(),
    };
    if let Ok(mut lock) = WHITELIST.write() {
        *lock = Some(payload);
    }
    if let Ok(mut lock) = STATUS.write() {
        *lock = Some(status);
    }
}

pub async fn load_whitelist() {
    let now = unix_now();
    let url = format!("{}?t={}", WHITELIST_URL, now);

    let fetched: Result<(String, WhitelistPayload), String> = async {
        let client = crate::utils::fetchmanifest::build_client()?;
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("сервер недоступен: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("сервер ответил {}", resp.status()));
        }
        let body = resp.text().await.map_err(|e| format!("чтение: {}", e))?;
        let payload = verify_and_parse(&body, now)?;
        Ok((body, payload))
    }
    .await;

    match fetched {
        Ok((body, payload)) => {
            tracing::info!(
                "[AntiCheat] Вайтлист проверен: {} ников без античита, {} ресурспаков",
                payload.bypass_nicknames.len(),
                payload.allowed_resourcepacks.len()
            );
            if let Some(path) = cache_path() {
                let cached = CachedWhitelist { body, fetched_at: now };
                if let Ok(json) = serde_json::to_string(&cached) {
                    let _ = std::fs::write(path, json);
                }
            }
            apply(payload, "ok", String::new());
        }
        Err(reason) => {
            let from_cache = cache_path()
                .and_then(|p| std::fs::read_to_string(p).ok())
                .and_then(|t| serde_json::from_str::<CachedWhitelist>(&t).ok())
                .filter(|c| now.saturating_sub(c.fetched_at) <= cache_max_age_secs())
                .and_then(|c| verify_and_parse(&c.body, now).ok());
            match from_cache {
                Some(payload) => {
                    tracing::warn!("[AntiCheat] Вайтлист не загружен ({}), взята проверенная копия", reason);
                    apply(payload, "cached", reason);
                }
                None => {
                    tracing::warn!("[AntiCheat] Вайтлист не принят ({}), строгий режим", reason);
                    apply(WhitelistPayload::default(), "rejected", reason);
                }
            }
        }
    }
}

pub fn has_verified_whitelist() -> bool {
    STATUS
        .read()
        .ok()
        .and_then(|s| s.as_ref().map(|s| s.state == "ok" || s.state == "cached"))
        .unwrap_or(false)
}

#[tauri::command]
pub fn whitelist_status() -> WhitelistStatus {
    STATUS.read().ok().and_then(|s| s.clone()).unwrap_or_else(|| WhitelistStatus {
        state: "unknown".to_string(),
        ..Default::default()
    })
}

/// Отключён ли античит для этого ника.
/// Whether the anti-cheat is disabled for this nickname.
pub fn is_nickname_exempt(username: &str) -> bool {
    let needle = username.trim().to_lowercase();
    if needle.is_empty() {
        return false;
    }
    if crate::launcher::tuning::anticheat()
        .bypass_nicknames
        .iter()
        .any(|n| n.to_lowercase() == needle)
    {
        return true;
    }
    WHITELIST
        .read()
        .ok()
        .and_then(|lock| {
            lock.as_ref().map(|w| {
                w.bypass_nicknames
                    .iter()
                    .any(|n| n.trim().to_lowercase() == needle)
            })
        })
        .unwrap_or(false)
}

/// Разрешён ли ресурспак с таким SHA-256.
/// Whether a resourcepack with this SHA-256 is allowed.
pub fn is_pack_hash_allowed(sha256: &str) -> bool {
    let needle = sha256.trim().to_lowercase();
    if needle.len() != 64 {
        return false;
    }
    if crate::launcher::tuning::anticheat()
        .allowed_resourcepacks
        .iter()
        .any(|p| p.sha256 == needle)
    {
        return true;
    }
    WHITELIST
        .read()
        .ok()
        .and_then(|lock| {
            lock.as_ref().map(|w| {
                w.allowed_resourcepacks
                    .iter()
                    .any(|p| p.sha256.trim().to_lowercase() == needle)
            })
        })
        .unwrap_or(false)
}

/// Имя разрешённого ресурспака по хэшу, для понятных записей в логе.
/// Name of an allowed resourcepack by hash, for readable log entries.
pub fn allowed_pack_name(sha256: &str) -> Option<String> {
    let needle = sha256.trim().to_lowercase();
    if let Some(p) = crate::launcher::tuning::anticheat()
        .allowed_resourcepacks
        .into_iter()
        .find(|p| p.sha256 == needle)
    {
        return Some(if p.name.is_empty() { "(без имени)".to_string() } else { p.name });
    }
    WHITELIST.read().ok().and_then(|lock| {
        lock.as_ref().and_then(|w| {
            w.allowed_resourcepacks
                .iter()
                .find(|p| p.sha256.trim().to_lowercase() == needle)
                .map(|p| {
                    if p.name.is_empty() {
                        "(без имени)".to_string()
                    } else {
                        p.name.clone()
                    }
                })
        })
    })
}
