// =============================================================================
// Anti-Cheat Subsystem (Ресурспаки, Моды, Процессы, Блокировки)
// Anti-Cheat Engine (Resourcepacks, Mods, Process Scanner, Enforcement)
// =============================================================================

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use sysinfo::System;

use crate::minecraft::sync::IndexV3;
use crate::utils::crash_log_handler::report_security_event;

pub static KILLED_BY_ANTICHEAT: AtomicBool = AtomicBool::new(false);
static GUARD_RUNNING: AtomicBool = AtomicBool::new(false);

/// Известные имена процессов чит-клиентов и инжекторов
const PROHIBITED_PROCESSES: &[&str] = &[
    "cheatengine",
    "cheat engine",
    "wurst",
    "aristois",
    "liquidbounce",
    "meteor",
    "xray",
    "killaura",
    "jnativehook",
    "injex",
];

/// Фоновый мониторинг папки resourcepacks/ каждые 5 секунд
pub fn start_resourcepack_guard<R: tauri::Runtime>(app: AppHandle<R>, game_dir: PathBuf) {
    if GUARD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let active_pid = crate::ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst);
            let username = "Player";
            enforce_resourcepack_rules(&app, &game_dir, username, active_pid).await;
        }
    });
}

/// Проверка и очистка кастомных ресурспаков с немедленным баном/киллом
pub async fn enforce_resourcepack_rules<R: tauri::Runtime>(
    app: &AppHandle<R>,
    game_dir: &Path,
    username: &str,
    minecraft_pid: u32,
) -> bool {
    let rp_dir = game_dir.join("resourcepacks");
    if !rp_dir.is_dir() {
        return true;
    }

    if let Ok(entries) = std::fs::read_dir(&rp_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            if name.starts_with('.') || name == "README.txt" {
                continue;
            }
            
            // Кастомный ресурспак / текстурпак обнаружен
            tracing::warn!("[AntiCheat] Обнаружен кастомный ресурспак: {:?}", path);
            let remove_res = if path.is_dir() {
                std::fs::remove_dir_all(&path)
            } else {
                std::fs::remove_file(&path)
            };

            let is_still_present = path.exists();
            let reason = if is_still_present || remove_res.is_err() {
                "Кастомный ресурспак заблокирован архиватором/системой и не может быть удален"
            } else {
                "Модификация сборки запрещена (кастомный ресурспак/текстурпак)"
            };

            trigger_anticheat_ban(app, minecraft_pid, username, name, reason).await;
            return false;
        }
    }

    true
}

/// Сканирование активных процессов ПК на наличие чит-клиентов
pub fn scan_cheat_processes() -> Option<String> {
    let mut sys = System::new_all();
    sys.refresh_all();

    for process in sys.processes().values() {
        let proc_name = process.name().to_string_lossy().to_lowercase();
        for &bad in PROHIBITED_PROCESSES {
            if proc_name.contains(bad) {
                return Some(proc_name);
            }
        }
    }
    None
}

/// Полная проверка модов и ресурспаков с немедленным киллом и отказом запуска
pub async fn check_and_enforce_integrity<R: tauri::Runtime>(
    app: &AppHandle<R>,
    game_dir: &Path,
    index: &IndexV3,
    username: &str,
    minecraft_pid: u32,
) -> bool {
    // 1. Проверка ресурспаков
    if !enforce_resourcepack_rules(app, game_dir, username, minecraft_pid).await {
        return false;
    }

    // 2. Проверка процессов
    if let Some(bad_proc) = scan_cheat_processes() {
        tracing::error!("[AntiCheat] Обнаружен запрещенный процесс: {}", bad_proc);
        trigger_anticheat_ban(app, minecraft_pid, username, &bad_proc, "Запущен запрещенный процесс/инжектор").await;
        return false;
    }

    // 3. Проверка модов в mods/
    let mods_dir = game_dir.join("mods");
    if mods_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&mods_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if file_name.starts_with('.') {
                        continue;
                    }

                    // Проверяем, есть ли этот файл в managed_files или index.files
                    let is_managed = index.files.keys().any(|k| k.ends_with(file_name))
                        || index.managed_files.iter().any(|k| k.ends_with(file_name));

                    if !is_managed {
                        tracing::error!("[AntiCheat] Сторонняя модификация в mods/: {}", file_name);
                        let remove_res = std::fs::remove_file(&path);
                        let is_still_present = path.exists();

                        let reason = if is_still_present || remove_res.is_err() {
                            "Файл мода заблокирован архиватором/системой и не может быть удален"
                        } else {
                            "Сторонняя модификация в папке mods/"
                        };

                        trigger_anticheat_ban(app, minecraft_pid, username, file_name, reason).await;
                        return false;
                    }
                }
            }
        }
    }

    true
}

/// Завершение майнкрафта, отправка Red Alert в Telegram и блокировка UI
pub async fn trigger_anticheat_ban<R: tauri::Runtime>(
    app: &AppHandle<R>,
    minecraft_pid: u32,
    username: &str,
    file_or_proc: &str,
    reason: &str,
) {
    // 1. Флаг подавления обычного диалога краша
    KILLED_BY_ANTICHEAT.store(true, Ordering::SeqCst);

    // 2. Жесткое принудительное уничтожение процесса Minecraft
    if minecraft_pid > 0 {
        crate::kill_process_by_pid(minecraft_pid);
    }

    // 3. Отправка URGENT RED ALERT в Telegram
    report_security_event(username, file_or_proc, reason).await;

    // 4. Отправка события в React UI для показа модального окна бан-предупреждения
    let _ = app.emit(
        "anticheat-violation",
        serde_json::json!({
            "username": username,
            "file": file_or_proc,
            "reason": reason,
        }),
    );
}
