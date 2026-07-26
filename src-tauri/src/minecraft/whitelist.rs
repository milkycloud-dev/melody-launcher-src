// =============================================================================
// Подписанный вайтлист античита / Signed anti-cheat whitelist
// =============================================================================
//
// Вайтлист — это канал ОБХОДА античита, поэтому он обязан быть подписан.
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
// Подпись считается по СЫРЫМ байтам payload (не по base64) — та же схема,
// что использовалась для manifest V2.1.
// The signature covers the RAW payload bytes (not the base64) — the same scheme
// that was used for the V2.1 manifest.
//
// ВАЖНО: при любой ошибке (нет сети, битая подпись, истёк срок) вайтлист
// считается ПУСТЫМ, то есть античит работает в полную силу. Fail-closed.
// IMPORTANT: on any error (no network, bad signature, expired) the whitelist is
// treated as EMPTY, i.e. the anti-cheat stays fully enforced. Fail-closed.
// =============================================================================

use std::sync::RwLock;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

/// Публичный ключ проверки подписи вайтлиста (base64, 32 байта raw).
/// Приватная половина живёт ТОЛЬКО на сервере в /etc/notebuns/keys/ (chmod 600).
///
/// Whitelist signature verification public key (base64, 32 raw bytes).
/// The private half lives ONLY on the server in /etc/notebuns/keys/ (chmod 600).
pub const WHITELIST_PUBLIC_KEY_B64: &str = "1373BxWd3wFtH8mH5hfMGqMY+cPTc3OEfFqLUU1di5c=";

/// Точка входа за вайтлистом. Кэш обходится параметром ?t=.
/// Whitelist endpoint. Cache is bypassed via the ?t= parameter.
pub const WHITELIST_URL: &str =
    "https://download.inflexus.world/cloud/anticheat_whitelist.json";

/// Внешняя оболочка с подписью / Outer signed envelope
#[derive(Deserialize)]
struct SignedEnvelope {
    #[serde(default)]
    alg: String,
    sig: String,
    payload: String,
}

/// Полезная нагрузка вайтлиста / Whitelist payload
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

/// Разбирает и проверяет подпись вайтлиста.
/// Parses and verifies the whitelist signature.
///
/// Выделено в отдельную функцию без сети, чтобы полностью покрыть тестами.
/// Split out as a network-free function so it can be fully unit-tested.
pub fn verify_and_parse(body: &str, now_unix: u64) -> Result<WhitelistPayload, String> {
    let envelope: SignedEnvelope =
        serde_json::from_str(body).map_err(|e| format!("Некорректный JSON вайтлиста: {}", e))?;

    if !envelope.alg.is_empty() && envelope.alg != "ed25519" {
        return Err(format!("Неподдерживаемый алгоритм подписи: {}", envelope.alg));
    }

    let key_bytes = B64
        .decode(WHITELIST_PUBLIC_KEY_B64)
        .map_err(|e| format!("Некорректный встроенный публичный ключ: {}", e))?;
    let key_arr: [u8; 32] = key_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Публичный ключ должен быть длиной 32 байта".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&key_arr)
        .map_err(|e| format!("Некорректный публичный ключ: {}", e))?;

    let raw = B64
        .decode(&envelope.payload)
        .map_err(|e| format!("Некорректный base64 payload: {}", e))?;
    let sig_bytes = B64
        .decode(&envelope.sig)
        .map_err(|e| format!("Некорректный base64 подписи: {}", e))?;
    let sig_arr: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Подпись должна быть длиной 64 байта".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);

    // Подпись считается по сырым байтам payload / Signature covers raw payload bytes
    verifying_key
        .verify_strict(&raw, &signature)
        .map_err(|_| "Подпись вайтлиста неверна — файл подменён".to_string())?;

    let payload: WhitelistPayload = serde_json::from_slice(&raw)
        .map_err(|e| format!("Некорректная структура вайтлиста: {}", e))?;

    // Срок действия защищает от повторного проигрывания старого вайтлиста,
    // в котором ник ещё был разрешён (rollback-атака).
    // The expiry guards against replaying an old whitelist in which a nickname
    // was still allowed (rollback attack).
    if payload.expires > 0 && now_unix > payload.expires {
        return Err(format!(
            "Срок действия вайтлиста истёк ({} < {})",
            payload.expires, now_unix
        ));
    }

    Ok(payload)
}

/// Загружает вайтлист с сервера. Любая ошибка -> пустой вайтлист (fail-closed).
/// Loads the whitelist from the server. Any error -> empty whitelist (fail-closed).
pub async fn load_whitelist() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let url = format!("{}?t={}", WHITELIST_URL, now);

    let result = async {
        let client = crate::utils::fetchmanifest::build_client()?;
        let resp = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("Соединение с сервером вайтлиста: {}", e))?;
        if !resp.status().is_success() {
            return Err(format!("Сервер вернул {}", resp.status()));
        }
        let body = resp
            .text()
            .await
            .map_err(|e| format!("Чтение вайтлиста: {}", e))?;
        verify_and_parse(&body, now)
    }
    .await;

    match result {
        Ok(payload) => {
            tracing::info!(
                "[AntiCheat] Вайтлист проверен (подписан {}): {} ников без античита, {} разрешённых ресурспаков",
                payload.generated,
                payload.bypass_nicknames.len(),
                payload.allowed_resourcepacks.len()
            );
            if let Ok(mut lock) = WHITELIST.write() {
                *lock = Some(payload);
            }
        }
        Err(e) => {
            // Не откатываемся на старое значение: строгий режим безопаснее.
            // Do not fall back to a previous value: strict mode is safer.
            tracing::warn!(
                "[AntiCheat] Вайтлист не загружен ({}). Античит работает в строгом режиме.",
                e
            );
            if let Ok(mut lock) = WHITELIST.write() {
                *lock = Some(WhitelistPayload::default());
            }
        }
    }
}

/// Отключён ли античит для этого ника.
/// Whether the anti-cheat is disabled for this nickname.
pub fn is_nickname_exempt(username: &str) -> bool {
    let needle = username.trim().to_lowercase();
    if needle.is_empty() {
        return false;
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

/// Имя разрешённого ресурспака по хэшу — для понятных записей в логе.
/// Name of an allowed resourcepack by hash — for readable log entries.
pub fn allowed_pack_name(sha256: &str) -> Option<String> {
    let needle = sha256.trim().to_lowercase();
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
