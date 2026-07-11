// =============================================================================
// Криптография единого манифеста / Unified Manifest Cryptography
// =============================================================================
//
// Единый `manifest.json` в /cloud хранится в зашифрованном и подписанном виде.
// Здесь мы:
//   1. Де-обфусцируем встроенные ключи (их «зашил» build.rs, XOR-маской).
//   2. Проверяем подпись Ed25519 (защита от подмены манифеста).
//   3. Расшифровываем содержимое AES-256-GCM (скрытие списка модов/ссылок).
//
// The unified `manifest.json` in /cloud is stored encrypted and signed.
// Here we:
//   1. De-obfuscate the embedded keys (build.rs "sewed" them in with an XOR mask).
//   2. Verify the Ed25519 signature (protection against manifest tampering).
//   3. Decrypt the content with AES-256-GCM (hides the mod list / links).
//
// Формат конверта (см. admin-panel/manifest_crypto.py — обе стороны совместимы):
// Envelope format (see admin-panel/manifest_crypto.py — both sides are compatible):
//   { "v":1, "alg":"aesgcm+ed25519", "sig":"<base64 ed25519(raw)>",
//     "payload":"<base64 raw>" }
// где / where: raw = nonce(12) + ciphertext_с_GCM_тегом / ciphertext_with_GCM_tag
// =============================================================================

use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Key, Nonce,
};
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

// Ключи, обфусцированные на этапе сборки (SYM_OBF, PUB_OBF, KEY_MASK).
// Keys obfuscated at build time (SYM_OBF, PUB_OBF, KEY_MASK).
include!(concat!(env!("OUT_DIR"), "/embedded_keys.rs"));

const NONCE_LEN: usize = 12;

/// Конверт зашифрованного манифеста.
/// Encrypted manifest envelope.
#[derive(Deserialize)]
struct Envelope {
    sig: String,
    payload: String,
}

/// Снимает XOR-маску с обфусцированного ключа, восстанавливая исходные байты.
/// Removes the XOR mask from an obfuscated key, restoring the original bytes.
fn deobfuscate(obf: &[u8]) -> Vec<u8> {
    obf.iter()
        .enumerate()
        .map(|(i, b)| b ^ KEY_MASK[i % KEY_MASK.len()])
        .collect()
}

/// Возвращает true, если ключ является нулевым плейсхолдером
/// (сборка без реального ключа — например, без GitHub Secret).
/// Returns true if the key is a zero placeholder
/// (a build without a real key — e.g., without the GitHub Secret).
fn is_placeholder(key: &[u8]) -> bool {
    key.iter().all(|&b| b == 0)
}

fn b64(input: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::STANDARD
        .decode(input.trim())
        .map_err(|e| format!("base64 декодирование не удалось: {}", e))
}

/// Проверяет подпись и расшифровывает конверт манифеста, возвращая исходный JSON (байты).
/// Verifies the signature and decrypts the manifest envelope, returning the original JSON (bytes).
pub fn open_manifest_envelope(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let sym = deobfuscate(&SYM_OBF);
    let pubk = deobfuscate(&PUB_OBF);

    // Если ключи не встроены — сразу понятная ошибка, а не «мусорная» ошибка дешифровки.
    // If keys are not embedded — a clear error right away, not a "garbage" decryption error.
    if is_placeholder(&sym) || is_placeholder(&pubk) {
        return Err("Ключ шифрования не встроен в сборку лаунчера".to_string());
    }

    let envelope: Envelope = serde_json::from_slice(bytes)
        .map_err(|e| format!("Неверный формат зашифрованного манифеста: {}", e))?;

    let raw = b64(&envelope.payload)?;
    let sig_bytes = b64(&envelope.sig)?;

    // --- Проверка подписи Ed25519 / Ed25519 signature verification ---
    let pub_arr: [u8; 32] = pubk
        .as_slice()
        .try_into()
        .map_err(|_| "Некорректный публичный ключ".to_string())?;
    let verifying_key = VerifyingKey::from_bytes(&pub_arr)
        .map_err(|e| format!("Некорректный публичный ключ: {}", e))?;
    let sig_arr: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "Некорректная длина подписи".to_string())?;
    let signature = Signature::from_bytes(&sig_arr);
    verifying_key
        .verify_strict(&raw, &signature)
        .map_err(|_| "Подпись манифеста недействительна".to_string())?;

    // --- Расшифровка AES-256-GCM / AES-256-GCM decryption ---
    if raw.len() <= NONCE_LEN {
        return Err("Зашифрованный манифест повреждён (нет данных)".to_string());
    }
    let (nonce_bytes, ciphertext) = raw.split_at(NONCE_LEN);
    let key = Key::<Aes256Gcm>::from_slice(&sym);
    let cipher = Aes256Gcm::new(key);
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| "Не удалось расшифровать манифест (неверный ключ?)".to_string())?;

    Ok(plaintext)
}
