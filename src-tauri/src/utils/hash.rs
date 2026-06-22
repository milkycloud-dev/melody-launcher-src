// =============================================================================
// Модуль хэширования / Hashing Module
// =============================================================================
//
// Поддерживает несколько алгоритмов хэширования для разных целей:
// Supports multiple hashing algorithms for different purposes:
//
// | Алгоритм / Algorithm | Длина hex | Применение / Usage                       |
// |----------------------|-----------|------------------------------------------|
// | SHA-1                | 40        | Ванильные файлы Minecraft (Mojang стандарт)|
// | SHA-256              | 64        | Java archive, launcher update (сторонние) |
// | BLAKE3 (b3:...)      | 67+       | Кастомные файлы (моды, конфиги, архивы)  |
//
// BLAKE3 в ~5-10x быстрее SHA-256 и криптостойкий — идеально для античита.
// BLAKE3 is ~5-10x faster than SHA-256 and cryptographically secure — ideal for anti-cheat.
//
// Формат BLAKE3 хэша: "b3:<64 hex chars>"
// BLAKE3 hash format: "b3:<64 hex chars>"
// =============================================================================

use sha1::{Digest as Sha1Digest, Sha1};
use sha2::{Digest as Sha256Digest, Sha256};
use std::path::Path;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

/// Проверяет хэш файла по пути. Алгоритм определяется автоматически:
/// Verifies a file's hash at the given path. Algorithm is auto-detected:
///   - Префикс "b3:" → BLAKE3 (64 hex после префикса)
///   - Prefix "b3:" → BLAKE3 (64 hex after prefix)
///   - 40 hex chars → SHA-1
///   - 64 hex chars → SHA-256
pub async fn verify_hash(path: &str, expected_hash: &str) -> std::io::Result<bool> {
    let path = Path::new(path);
    if !path.exists() {
        return Ok(false);
    }

    let expected = expected_hash.trim();

    // Определяем алгоритм / Detect algorithm
    if let Some(blake3_hex) = expected.strip_prefix("b3:") {
        // BLAKE3: для кастомных файлов (моды, конфиги, архивы)
        // BLAKE3: for custom files (mods, configs, archives)
        return verify_blake3(path, blake3_hex).await;
    }

    let expected_lower = expected.to_lowercase();
    let mut file = File::open(path).await?;
    let mut buffer = vec![0u8; 256 * 1024]; // 256 KB buffer (увеличен для скорости)

    let hash_string = match expected_lower.len() {
        // SHA-1: 40 hex chars — ванильные файлы Minecraft (стандарт Mojang)
        // SHA-1: 40 hex chars — vanilla Minecraft files (Mojang standard)
        40 => {
            let mut hasher = Sha1::new();
            loop {
                let n = file.read(&mut buffer).await?;
                if n == 0 { break; }
                hasher.update(&buffer[..n]);
            }
            hex::encode(hasher.finalize())
        }
        // SHA-256: 64 hex chars — Java archive, launcher update
        // SHA-256: 64 hex chars — Java archive, launcher update
        64 => {
            let mut hasher = Sha256::new();
            loop {
                let n = file.read(&mut buffer).await?;
                if n == 0 { break; }
                hasher.update(&buffer[..n]);
            }
            hex::encode(hasher.finalize())
        }
        // Неизвестный алгоритм / Unknown algorithm
        _ => return Ok(false),
    };

    Ok(hash_string == expected_lower)
}

/// Проверяет BLAKE3 хэш файла (без префикса "b3:").
/// Verifies a file's BLAKE3 hash (without the "b3:" prefix).
async fn verify_blake3(path: &Path, expected_hex: &str) -> std::io::Result<bool> {
    let expected_lower = expected_hex.trim().to_lowercase();
    let mut file = File::open(path).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 256 * 1024]; // 256 KB buffer

    loop {
        let n = file.read(&mut buffer).await?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }

    let hash_string = hasher.finalize().to_hex().to_string();
    Ok(hash_string == expected_lower)
}

/// Вычисляет BLAKE3 хэш файла и возвращает строку с префиксом "b3:".
/// Computes the BLAKE3 hash of a file and returns a string with "b3:" prefix.
#[allow(dead_code)]
pub async fn compute_blake3(path: &str) -> std::io::Result<String> {
    let path = Path::new(path);
    let mut file = File::open(path).await?;
    let mut hasher = blake3::Hasher::new();
    let mut buffer = vec![0u8; 256 * 1024];

    loop {
        let n = file.read(&mut buffer).await?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }

    Ok(format!("b3:{}", hasher.finalize().to_hex()))
}
