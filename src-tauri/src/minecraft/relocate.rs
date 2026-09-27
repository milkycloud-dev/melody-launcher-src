// =============================================================================
// Перенос игровой папки / Game directory relocation
// =============================================================================
//
// Исправляет баг v2: смена папки установки приводила к «вечной загрузке»,
// потому что файлы никуда не переносились, а следующий запуск начинал
// перекачивать весь клиент в новое место.
//
// V3: перенос выполняется в фоновой задаче (не блокирует UI):
//   1. Подсчёт файлов и байтов;
//   2. Глубокое копирование с потоковым SHA-256 источника;
//   3. Верификация целостности: SHA-256 каждой копии сверяется с источником;
//   4. Переключение config.json и внутреннего состояния на новую папку;
//   5. Безопасное удаление старой папки (только после успешной верификации).
//
// Прогресс транслируется во фронтенд событиями `relocate-status`.
//
// Fixes the v2 bug where changing the install folder froze the UI. V3 runs the
// move as a non-blocking background task: enumerate -> deep copy with streaming
// source SHA-256 -> verify each copy's SHA-256 -> switch launcher state to the
// new folder -> safely delete the old folder. Progress is emitted via
// `relocate-status` events.
// =============================================================================

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter};

/// Глобальный флаг «идёт перенос» блокирует параллельный запуск игры/переноса.
/// Global "relocation in progress" flag that blocks parallel game launch/relocation.
pub static RELOCATING: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Clone)]
pub struct RelocateEvent {
    pub phase: String,
    pub progress: u8,
    pub detail: String,
    pub done: bool,
    pub error: Option<String>,
}

fn emit<R: tauri::Runtime>(app: &AppHandle<R>, phase: &str, progress: u8, detail: impl Into<String>) {
    let _ = app.emit(
        "relocate-status",
        RelocateEvent {
            phase: phase.to_string(),
            progress,
            detail: detail.into(),
            done: false,
            error: None,
        },
    );
}

fn emit_done<R: tauri::Runtime>(app: &AppHandle<R>, new_dir: &str) {
    let _ = app.emit(
        "relocate-status",
        RelocateEvent {
            phase: "done".to_string(),
            progress: 100,
            detail: new_dir.to_string(),
            done: true,
            error: None,
        },
    );
}

fn emit_error<R: tauri::Runtime>(app: &AppHandle<R>, err: &str) {
    let _ = app.emit(
        "relocate-status",
        RelocateEvent {
            phase: "error".to_string(),
            progress: 0,
            detail: String::new(),
            done: true,
            error: Some(err.to_string()),
        },
    );
}

fn enumerate_files(root: &Path) -> Result<(Vec<PathBuf>, u64), String> {
    let mut files = Vec::new();
    let mut total: u64 = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let rd = std::fs::read_dir(&dir).map_err(|e| format!("Чтение {}: {}", dir.display(), e))?;
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.is_file() {
                total += e.metadata().map(|m| m.len()).unwrap_or(0);
                files.push(p);
            }
        }
    }
    Ok((files, total))
}

/// Копирование файла с потоковым SHA-256 источника.
/// Copy a file while streaming the source SHA-256.
fn copy_with_hash(src: &Path, dst: &Path) -> Result<String, String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }
    let mut input =
        std::fs::File::open(src).map_err(|e| format!("Открытие {}: {}", src.display(), e))?;
    let mut output =
        std::fs::File::create(dst).map_err(|e| format!("Создание {}: {}", dst.display(), e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let n = input
            .read(&mut buffer)
            .map_err(|e| format!("Чтение {}: {}", src.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
        output
            .write_all(&buffer[..n])
            .map_err(|e| format!("Запись {}: {}", dst.display(), e))?;
    }
    output.flush().map_err(|e| format!("Flush {}: {}", dst.display(), e))?;
    Ok(hex::encode(hasher.finalize()))
}

fn hash_file(path: &Path) -> Result<String, String> {
    let mut input =
        std::fs::File::open(path).map_err(|e| format!("Открытие {}: {}", path.display(), e))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 1024 * 1024];
    loop {
        let n = input
            .read(&mut buffer)
            .map_err(|e| format!("Чтение {}: {}", path.display(), e))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Синхронная (блокирующая) часть переноса, выполняется в spawn_blocking.
/// The synchronous (blocking) part of the move, runs inside spawn_blocking.
fn relocate_blocking_impl<R: tauri::Runtime>(
    app: &AppHandle<R>,
    old_dir: &Path,
    new_dir: &Path,
) -> Result<(), String> {
    emit(app, "scan", 1, crate::launcher::tuning::text("move.scan", "Подсчёт файлов..."));
    let (files, total_bytes) = enumerate_files(old_dir)?;
    let total_files = files.len();
    if total_files == 0 {
        return Err(crate::launcher::tuning::text("move.empty", "Старая папка пуста, переносить нечего"));
    }

    // Проверка свободного места косвенно не выполняем: ошибки записи обработаны ниже.
    std::fs::create_dir_all(new_dir).map_err(|e| format!("mkdir {}: {}", new_dir.display(), e))?;

    // --- Фаза копирования (1-70%) / Copy phase (1-70%) ---
    let mut copied_bytes: u64 = 0;
    let mut src_hashes: Vec<(PathBuf, String)> = Vec::with_capacity(total_files);
    for (i, src) in files.iter().enumerate() {
        let rel = src
            .strip_prefix(old_dir)
            .map_err(|_| "Некорректный путь при копировании".to_string())?;
        let dst = new_dir.join(rel);
        let digest = copy_with_hash(src, &dst)?;
        src_hashes.push((dst, digest));
        copied_bytes += std::fs::metadata(src).map(|m| m.len()).unwrap_or(0);

        if i % 25 == 0 || i + 1 == total_files {
            let pct = 1 + ((copied_bytes as f64 / total_bytes.max(1) as f64) * 69.0) as u8;
            emit(
                app,
                "copy",
                pct.min(70),
                crate::launcher::tuning::text_with(
                    "move.copy",
                    "Копирование: {done} / {total} файлов",
                    &[("done", &(i + 1).to_string()), ("total", &total_files.to_string())],
                ),
            );
        }
    }

    // --- Фаза верификации (70-95%) / Verification phase (70-95%) ---
    for (i, (dst, expected)) in src_hashes.iter().enumerate() {
        let actual = hash_file(dst)?;
        if !actual.eq_ignore_ascii_case(expected) {
            return Err(format!(
                "Верификация не прошла: {} повреждён при копировании",
                dst.display()
            ));
        }
        if i % 50 == 0 || i + 1 == total_files {
            let pct = 70 + ((i as f64 / total_files.max(1) as f64) * 25.0) as u8;
            emit(
                app,
                "verify",
                pct.min(95),
                crate::launcher::tuning::text_with(
                    "move.verify",
                    "Проверка целостности: {done} / {total}",
                    &[("done", &(i + 1).to_string()), ("total", &total_files.to_string())],
                ),
            );
        }
    }

    Ok(())
}

/// Доступ к внутренностям для тестов / Internals access for tests
#[cfg(test)]
pub mod test_hooks {
    use std::path::Path;

    pub fn relocate_blocking<R: tauri::Runtime>(
        app: &tauri::AppHandle<R>,
        old_dir: &Path,
        new_dir: &Path,
    ) -> Result<(), String> {
        super::relocate_blocking_impl(app, old_dir, new_dir)
    }
}

/// Запустить фоновый перенос игровой папки.
/// Start the background game folder relocation.
pub async fn relocate_game_dir_task(app: AppHandle, new_dir_str: String) -> Result<(), String> {
    if RELOCATING.swap(true, Ordering::SeqCst) {
        return Err("Перенос уже выполняется".to_string());
    }

    let result = relocate_inner(&app, new_dir_str).await;
    RELOCATING.store(false, Ordering::SeqCst);
    if let Err(ref e) = result {
        emit_error(&app, e);
    }
    result
}

async fn relocate_inner(app: &AppHandle, new_dir_str: String) -> Result<(), String> {
    let config = crate::launcher::config::get_config(app.clone());
    let old_dir = config.get_absolute_game_dir(app);
    let new_dir = PathBuf::from(new_dir_str.trim());

    if new_dir.as_os_str().is_empty() {
        return Err("Не выбрана новая папка".to_string());
    }
    let old_canon = old_dir.canonicalize().unwrap_or_else(|_| old_dir.clone());
    if !old_canon.is_dir() {
        // Старой папки нет, просто переключаем конфиг (нечего переносить)
        // No old folder, just switch the config (nothing to move)
        let mut cfg = config.clone();
        cfg.game_dir = Some(new_dir.to_string_lossy().to_string());
        crate::launcher::config::save_config(app.clone(), cfg)?;
        emit_done(app, &new_dir.to_string_lossy());
        return Ok(());
    }
    let new_canon = if new_dir.exists() {
        new_dir.canonicalize().unwrap_or_else(|_| new_dir.clone())
    } else {
        new_dir.clone()
    };
    if new_canon == old_canon {
        return Err("Новая папка совпадает с текущей".to_string());
    }
    if new_canon.starts_with(&old_canon) {
        return Err("Новая папка не может находиться внутри текущей".to_string());
    }
    if old_canon.starts_with(&new_canon) {
        return Err("Текущая папка не может находиться внутри новой".to_string());
    }

    // Тяжёлая работа в отдельном блокирующем потоке, чтобы UI не зависал
    // Heavy lifting in a dedicated blocking thread so the UI never freezes
    let app2 = app.clone();
    let old2 = old_canon.clone();
    let new2 = new_dir.clone();
    tokio::task::spawn_blocking(move || relocate_blocking_impl(&app2, &old2, &new2))
        .await
        .map_err(|e| format!("Задача переноса упала: {}", e))??;

    // --- Переключение состояния лаунчера (95%) / Switch launcher state (95%) ---
    emit(app, "switch", 96, "Переключение на новую папку...");
    let mut cfg = crate::launcher::config::get_config(app.clone());
    cfg.game_dir = Some(new_dir.to_string_lossy().to_string());
    crate::launcher::config::save_config(app.clone(), cfg)?;

    // --- Удаление старой папки (96-100%) / Delete the old folder (96-100%) ---
    emit(app, "cleanup", 98, "Удаление старой папки...");
    // Старую папку сносим целиком только тогда, когда она наша целиком.
    //
    // Если игрок указал папкой игры корень диска, то рядом с игрой лежит всё
    // остальное, что на этом диске есть. Снести корень после переезда значит
    // забрать с собой чужое, поэтому там удаляются только наши записи.
    //
    // The old folder is removed wholesale only when the whole of it is ours.
    //
    // If the player pointed the game folder at a drive root, everything else on
    // that drive sits next to the game. Removing the root after a move would
    // take those along, so there only our own entries are deleted.
    let old3 = old_canon.clone();
    let at_root = crate::minecraft::sync::is_filesystem_root(&old3);
    let removal = tokio::task::spawn_blocking(move || {
        if !at_root {
            return std::fs::remove_dir_all(&old3);
        }
        for entry in std::fs::read_dir(&old3)?.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if !crate::minecraft::sync::is_game_owned(&name) {
                continue;
            }
            let path = entry.path();
            let _ = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };
        }
        Ok(())
    })
    .await
    .map_err(|e| format!("Задача удаления упала: {}", e))?;
    if let Err(e) = removal {
        // Некритично: файлы уже перенесены и верифицированы, конфиг переключён
        // Non-critical: files are moved and verified, config already switched
        tracing::warn!("Не удалось полностью удалить старую папку: {}", e);
    }

    tracing::info!(
        "Перенос завершён: {} -> {}",
        old_canon.display(),
        new_dir.display()
    );
    emit_done(app, &new_dir.to_string_lossy());
    Ok(())
}
