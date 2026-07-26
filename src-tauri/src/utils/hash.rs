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
#[allow(unused_imports)]
use sha2::{Digest as Sha256Digest, Sha256};
use std::path::Path;
use tokio::fs::File;
use tokio::io::AsyncReadExt;

/// Проверяет хэш файла по пути. Алгоритм определяется автоматически:
/// - Префикс "b3:" → Используется быстрый BLAKE3 (64 hex после префикса)
/// - Строка из 40 символов → Используется SHA-1
/// - Строка из 64 символов → Используется SHA-256
///
/// Verifies a file hash by path. Algorithm is auto-detected:
/// - Prefix "b3:" → Uses ultrafast BLAKE3 (64 hex chars after prefix)
/// - 40 chars string → Uses SHA-1
/// - 64 chars string → Uses SHA-256
pub async fn verify_hash(path: &str, expected_hash: &str) -> std::io::Result<bool> {
    let path = Path::new(path);
    // Если файла нет, хэш точно не совпадает
    if !path.exists() {
        return Ok(false);
    }

    let expected = expected_hash.trim();

    // Быстрое определение алгоритма BLAKE3 по префиксу
    if let Some(blake3_hex) = expected.strip_prefix("b3:") {
        // BLAKE3: используется для кастомных файлов (моды, конфиги, архивы)
        // Он невероятно быстрый и обеспечивает криптографическую защиту от подмены
        return verify_blake3(path, blake3_hex).await;
    }

    let expected_lower = expected.to_lowercase();
    let mut file = File::open(path).await?;
    // Чтение происходит блоками по 256 КБ для экономии памяти и максимизации скорости IO
    let mut buffer = vec![0u8; 256 * 1024];

    let hash_string = match expected_lower.len() {
        // SHA-1 (40 символов) — используется для ванильных файлов Minecraft (стандарт Mojang)
        40 => {
            let mut hasher = Sha1::new();
            loop {
                let n = file.read(&mut buffer).await?;
                if n == 0 { break; } // Конец файла
                hasher.update(&buffer[..n]);
            }
            hex::encode(hasher.finalize())
        }
        // SHA-256 (64 символа) — используется для Java архивов и обновлений самого лаунчера
        64 => {
            let mut hasher = Sha256::new();
            loop {
                let n = file.read(&mut buffer).await?;
                if n == 0 { break; } // Конец файла
                hasher.update(&buffer[..n]);
            }
            hex::encode(hasher.finalize())
        }
        // Если длина хэша не распознана, возвращаем false (неизвестный алгоритм)
        _ => return Ok(false),
    };

    Ok(hash_string == expected_lower)
}

/// Проверяет BLAKE3 хэш файла (ожидает строку без префикса "b3:").
/// Оптимизирован для проверки больших файлов модов.
/// Verifies BLAKE3 hash of a file (expects string without "b3:" prefix).
/// Optimized for checking large mod files.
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

/// Вычисляет SHA-256 хэш файла и возвращает hex-строку в нижнем регистре.
/// Используется античитом для сверки ресурспаков с подписанным вайтлистом.
/// Computes the SHA-256 hash of a file and returns a lowercase hex string.
/// Used by the anti-cheat to match resourcepacks against the signed whitelist.
pub async fn compute_sha256(path: &Path) -> std::io::Result<String> {
    let mut file = File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];

    loop {
        let n = file.read(&mut buffer).await?;
        if n == 0 { break; }
        hasher.update(&buffer[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Вычисляет BLAKE3 хэш файла и возвращает строку с префиксом "b3:".
/// (Используется для генерации manifest-файлов и скриптов администрирования)
/// Computes the BLAKE3 hash of a file and returns a string with "b3:" prefix.
/// (Used for generating manifest files and admin scripts)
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
