// =============================================================================
// Anti-Cheat Subsystem (Ресурспаки, Моды, Процессы, Блокировки)
// Anti-Cheat Engine (Resourcepacks, Mods, Process Scanner, Enforcement)
// =============================================================================

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;
use std::time::Duration;
use sysinfo::System;
use tauri::{AppHandle, Emitter};

use crate::minecraft::sync::IndexV3;
use crate::utils::crash_log_handler::report_security_event;

pub static KILLED_BY_ANTICHEAT: AtomicBool = AtomicBool::new(false);
static GUARD_RUNNING: AtomicBool = AtomicBool::new(false);

/// Глобальный индекс разрешенных файлов в ОЗУ клиента (In-Memory RAM Index)
/// Global allowed file index in Client RAM (Zero-Network Runtime Lookup)
pub static ALLOWED_RAM_INDEX: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// Известные имена процессов чит-клиентов и инжекторов
const PROHIBITED_PROCESSES: &[&str] = &[
    "cheatengine",
    "cheat engine",
    "processhacker",
    "process hacker",
    "x64dbg",
    "x32dbg",
    "extremeinjector",
    "injector",
    "vape",
    "wurst",
    "aristois",
    "liquidbounce",
    "meteor",
    "xray",
    "killaura",
    "jnativehook",
    "injex",
];

/// Нормализация пути для единообразного сравнения в In-Memory RAM Index
pub fn normalize_ram_path(path_str: &str) -> String {
    path_str.replace('\\', "/").trim_start_matches('/').to_lowercase()
}

/// Загрузка/обновление манифеста разрешенных файлов в RAM клиента при старте лаунчера
pub fn update_allowed_ram_index(index: &IndexV3) {
    let mut allowed = HashSet::new();

    // 1. Добавляем все явные файлы из серверного индекса (mods/, options.txt и т.д.)
    for rel_path in index.files.keys() {
        allowed.insert(normalize_ram_path(rel_path));
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.insert(file_name.to_lowercase());
        }
    }

    // 2. Добавляем управляемые файлы
    for rel_path in &index.managed_files {
        allowed.insert(normalize_ram_path(rel_path));
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.insert(file_name.to_lowercase());
        }
    }

    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        *lock = Some(allowed);
    }
    tracing::info!("[AntiCheat] In-Memory RAM Index обновлен в ОЗУ клиента");
}

/// Добавление разрешенного локального файла в RAM индекс (например, ресурспак/шейдер при старте)
pub fn register_allowed_ram_file(rel_path: &str) {
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        if let Some(ref mut set) = *lock {
            set.insert(normalize_ram_path(rel_path));
            if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
                set.insert(file_name.to_lowercase());
            }
        }
    }
}

/// Быстрая сверка файла с RAM индексом (Zero-Network, O(1) время)
pub fn is_allowed_in_ram(rel_path: &str, file_name: &str) -> bool {
    let norm_rel = normalize_ram_path(rel_path);
    let norm_name = file_name.to_lowercase();

    if let Ok(lock) = ALLOWED_RAM_INDEX.read() {
        if let Some(ref set) = *lock {
            return set.contains(&norm_rel) || set.contains(&norm_name);
        }
    }
    // Если RAM индекс еще не инициализирован, разрешаем запуск
    true
}

/// Исключение защищенных конфигурационных папок (config/, options.txt, shaderpacks/) из проверок
fn is_excluded_from_runtime_check(rel_path: &str) -> bool {
    let norm = normalize_ram_path(rel_path);
    norm.starts_with("config/")
        || norm.starts_with("options")
        || norm.starts_with("logs/")
        || norm.starts_with("saves/")
        || norm.starts_with("screenshots/")
        || norm.starts_with("crash-reports/")
        || norm.starts_with("shaderpacks/")
        || norm.contains("alltheleaks")
        || norm.ends_with(".tmp")
        || norm.starts_with(".")
}

/// Автономный 5-секундный мониторинг в RAM (Zero-Network, Без PING сервера)
pub fn start_inmemory_runtime_guard<R: tauri::Runtime>(app: AppHandle<R>, game_dir: PathBuf) {
    if GUARD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let active_pid = crate::ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst);
            if active_pid == 0 {
                continue;
            }

            let username = "Player";
            
            // 1. Быстрое сканирование процессов на наличие инжекторов
            if let Some(bad_proc) = scan_cheat_processes() {
                tracing::error!("[AntiCheat] Обнаружен чит-процесс во время игры: {}", bad_proc);
                trigger_anticheat_ban(&app, active_pid, username, &bad_proc, "Запущен запрещенный процесс/инжектор во время игры").await;
                continue;
            }

            // 2. Автономная сверка папок mods/, resourcepacks/, texturepacks/ с RAM индексом (шейдеры разрешены!)
            let check_dirs = ["mods", "resourcepacks", "texturepacks"];
            for dir_name in &check_dirs {
                let folder = game_dir.join(dir_name);
                if !folder.is_dir() {
                    continue;
                }

                if let Ok(entries) = std::fs::read_dir(&folder) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        let file_name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                        if file_name.starts_with('.') || file_name == "README.txt" {
                            continue;
                        }

                        let rel_path = match path.strip_prefix(&game_dir) {
                            Ok(r) => r.to_string_lossy().to_string(),
                            Err(_) => format!("{}/{}", dir_name, file_name),
                        };

                        if is_excluded_from_runtime_check(&rel_path) {
                            continue;
                        }

                        // Сверка с RAM индексом без обращения к сети
                        if !is_allowed_in_ram(&rel_path, file_name) {
                            tracing::error!("[AntiCheat] Вредоносный файл в {}: {}", dir_name, file_name);
                            let remove_res = if path.is_dir() {
                                std::fs::remove_dir_all(&path)
                            } else {
                                std::fs::remove_file(&path)
                            };

                            let reason = if path.exists() || remove_res.is_err() {
                                "Сторонний файл заблокирован системой и не может быть удален"
                            } else {
                                "Обнаружен сторонний модификатор/ресурспак во время игры"
                            };

                            trigger_anticheat_ban(&app, active_pid, username, file_name, reason).await;
                            break;
                        }
                    }
                }
            }
        }
    });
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

/// Стартовая проверка целостности сборки и инициализация RAM индекса
pub async fn check_and_enforce_integrity<R: tauri::Runtime>(
    app: &AppHandle<R>,
    game_dir: &Path,
    index: &IndexV3,
    username: &str,
    minecraft_pid: u32,
) -> bool {
    // 1. Инициализация In-Memory RAM индекса разрешенных файлов
    update_allowed_ram_index(index);

    // 2. Сканирование процессов при запуске
    if let Some(bad_proc) = scan_cheat_processes() {
        tracing::error!("[AntiCheat] Обнаружен запрещенный процесс: {}", bad_proc);
        trigger_anticheat_ban(app, minecraft_pid, username, &bad_proc, "Запущен запрещенный процесс/инжектор").await;
        return false;
    }

    // 3. Сканирование ресурпаков и текстурпаков при старте (Алерт ТОЛЬКО для них, шейдеры и конфиги молча разрешены!)
    let rp_dirs = ["resourcepacks", "texturepacks"];
    for rp_name in &rp_dirs {
        let rp_dir = game_dir.join(rp_name);
        if rp_dir.is_dir() {
            if let Ok(entries) = std::fs::read_dir(&rp_dir) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
                    if name.starts_with('.') || name == "README.txt" {
                        continue;
                    }
                    let rel_path = format!("{}/{}", rp_name, name);
                    if !is_allowed_in_ram(&rel_path, name) {
                        let _ = if path.is_dir() {
                            std::fs::remove_dir_all(&path)
                        } else {
                            std::fs::remove_file(&path)
                        };
                        if path.exists() {
                            trigger_anticheat_ban(app, minecraft_pid, username, name, "Неавторизованный ресурспак/текстурпак не может быть удален").await;
                            return false;
                        }
                    } else {
                        register_allowed_ram_file(&rel_path);
                    }
                }
            }
        }
    }

    true
}

/// Завершение майнкрафта, отправка отчета безопасности и модальное окно бана
pub async fn trigger_anticheat_ban<R: tauri::Runtime>(
    app: &AppHandle<R>,
    minecraft_pid: u32,
    username: &str,
    file_or_proc: &str,
    reason: &str,
) {
    // 1. Флаг подавления обычного диалога краша
    KILLED_BY_ANTICHEAT.store(true, Ordering::SeqCst);

    // 2. Принудительное уничтожение процесса Minecraft
    if minecraft_pid > 0 {
        crate::kill_process_by_pid(minecraft_pid);
    }

    // 3. Отправка отчета безопасности
    report_security_event(username, file_or_proc, reason).await;

    // 4. Отправка события в React UI
    let _ = app.emit(
        "anticheat-violation",
        serde_json::json!({
            "username": username,
            "file": file_or_proc,
            "reason": reason,
        }),
    );
}
