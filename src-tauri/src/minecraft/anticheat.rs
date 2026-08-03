// =============================================================================
// Anti-Cheat Subsystem (Ресурспаки, Моды, Процессы, Блокировки)
// Anti-Cheat Engine (Resourcepacks, Mods, Process Scanner, Enforcement)
// =============================================================================

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;
use std::time::Duration;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use tauri::{AppHandle, Emitter};

use crate::minecraft::sync::IndexV3;
use crate::minecraft::whitelist;
use crate::utils::crash_log_handler::report_security_event;

pub static KILLED_BY_ANTICHEAT: AtomicBool = AtomicBool::new(false);
static GUARD_RUNNING: AtomicBool = AtomicBool::new(false);

/// Ожидаемые характеристики файла из серверного индекса.
/// Expected characteristics of a file from the server index.
#[derive(Debug, Clone)]
pub struct ExpectedFile {
    pub sha256: String,
    pub size: u64,
}

/// Индекс разрешённого в ОЗУ клиента.
///
/// Раньше это было просто множество строк — имена и пути. Проверялось только
/// НАЗВАНИЕ файла, но не его содержимое, поэтому во время игры можно было
/// подменить содержимое любого разрешённого мода, сохранив имя, и античит
/// этого не замечал до следующей синхронизации.
///
/// The index of what is allowed, in client RAM.
///
/// This used to be a plain set of strings — names and paths. Only the file NAME
/// was checked, never its content, so during a game session the content of any
/// allowed mod could be swapped while keeping the name, and the anti-cheat did
/// not notice until the next sync.
#[derive(Debug, Default)]
pub struct AllowedIndex {
    /// Нормализованный путь -> ожидаемые размер и SHA-256 (для сверки содержимого)
    /// Normalized path -> expected size and SHA-256 (for content verification)
    pub by_path: std::collections::HashMap<String, ExpectedFile>,
    /// Пути без известного хэша (managed_files, локально одобренные ресурспаки)
    /// Paths with no known hash (managed_files, locally approved resourcepacks)
    pub paths: HashSet<String>,
    /// Разрешённые имена файлов без привязки к каталогу
    /// Allowed file names, not bound to a directory
    pub names: HashSet<String>,
}

/// Глобальный индекс разрешенных файлов в ОЗУ клиента (In-Memory RAM Index)
/// Global allowed file index in Client RAM (Zero-Network Runtime Lookup)
pub static ALLOWED_RAM_INDEX: RwLock<Option<AllowedIndex>> = RwLock::new(None);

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
    let mut allowed = AllowedIndex::default();

    // 1. Файлы из серверного индекса — вместе с ожидаемым размером и SHA-256,
    // чтобы во время игры можно было ловить подмену содержимого.
    // 1. Files from the server index — together with the expected size and
    // SHA-256, so a content swap can be caught during a game session.
    for (rel_path, meta) in &index.files {
        let norm = normalize_ram_path(rel_path);
        allowed.by_path.insert(
            norm,
            ExpectedFile {
                sha256: meta.sha256.to_lowercase(),
                size: meta.size,
            },
        );
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.names.insert(file_name.to_lowercase());
        }
    }

    // 2. Управляемые файлы: хэш сервер не сообщает, поэтому только путь.
    // 2. Managed files: the server publishes no hash, so path only.
    for rel_path in &index.managed_files {
        allowed.paths.insert(normalize_ram_path(rel_path));
        if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
            allowed.names.insert(file_name.to_lowercase());
        }
    }

    insert_lock_mod(&mut allowed);

    let with_hash = allowed.by_path.len();
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        *lock = Some(allowed);
    }
    tracing::info!(
        "[AntiCheat] In-Memory RAM Index обновлён: {} файлов со сверкой содержимого",
        with_hash
    );
}

/// Вшитый мод авто-подключения всегда в индексе — с эталонным хэшем.
///
/// Файл пишется лаунчером в mods/ перед запуском и отсутствует в серверном
/// манифесте, поэтому перестройка индекса из манифеста выбрасывала его и античит
/// жаловался. Его отпечаток берётся из самой сборки: файл разрешён, но подмена
/// на другой jar под тем же именем во время игры ловится как рассинхрон.
fn insert_lock_mod(allowed: &mut AllowedIndex) {
    let (sha256, size) = crate::minecraft::lockmod::fingerprint();
    allowed
        .by_path
        .insert(crate::minecraft::lockmod::JAR_REL_PATH.to_string(), ExpectedFile { sha256, size });
    allowed.names.insert(crate::minecraft::lockmod::JAR_NAME.to_lowercase());
}

/// Добавление разрешенного локального файла в RAM индекс (например, ресурспак/шейдер при старте)
pub fn register_allowed_ram_file(rel_path: &str) {
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        if let Some(ref mut index) = *lock {
            index.paths.insert(normalize_ram_path(rel_path));
            if let Some(file_name) = Path::new(rel_path).file_name().and_then(|n| n.to_str()) {
                index.names.insert(file_name.to_lowercase());
            }
        }
    }
}

/// Ожидаемые размер и хэш для пути, если сервер их публикует.
/// Expected size and hash for a path, when the server publishes them.
pub fn expected_file(rel_path: &str) -> Option<ExpectedFile> {
    let norm = normalize_ram_path(rel_path);
    ALLOWED_RAM_INDEX
        .read()
        .ok()
        .and_then(|lock| lock.as_ref().and_then(|i| i.by_path.get(&norm).cloned()))
}

/// Итог сверки содержимого известного файла.
/// Outcome of verifying the content of a known file.
#[derive(Debug, PartialEq, Eq)]
pub enum ContentVerdict {
    /// Содержимое совпадает с серверным / Content matches the server
    Match,
    /// Сервер не публикует хэш для этого пути / The server publishes no hash for this path
    Unknown,
    /// Содержимое подменено / Content has been swapped
    Mismatch,
}

/// Сверяет содержимое файла с серверным индексом.
///
/// Сначала сравнивается размер — это дешёвая проверка по метаданным, которая
/// ловит большинство подмен без чтения файла. Хэш считается только когда размер
/// совпал: полное хэширование всех модов каждые 5 секунд было бы слишком
/// дорогим для горячего пути.
///
/// Verifies a file's content against the server index.
///
/// The size is compared first — a cheap metadata-only check that catches most
/// swaps without reading the file. The hash is computed only when the size
/// matches: fully hashing every mod every 5 seconds would be far too expensive
/// for the hot path.
pub async fn verify_known_content(rel_path: &str, full_path: &Path) -> ContentVerdict {
    let Some(expected) = expected_file(rel_path) else {
        return ContentVerdict::Unknown;
    };
    if expected.sha256.len() != 64 {
        return ContentVerdict::Unknown;
    }

    match std::fs::metadata(full_path) {
        Ok(meta) if meta.len() != expected.size => return ContentVerdict::Mismatch,
        Ok(_) => {}
        Err(_) => return ContentVerdict::Unknown,
    }

    match crate::utils::hash::compute_sha256(full_path).await {
        Ok(digest) if digest.to_lowercase() == expected.sha256 => ContentVerdict::Match,
        Ok(_) => ContentVerdict::Mismatch,
        Err(_) => ContentVerdict::Unknown,
    }
}

/// Разрешён ли файл: сперва RAM индекс (O(1)), затем подписанный вайтлист по SHA-256.
/// Хэш считается только для файлов, не найденных в индексе, — на горячем пути
/// (каждые 5 секунд) лишнего чтения с диска не возникает.
///
/// Whether a file is allowed: RAM index first (O(1)), then the signed whitelist
/// by SHA-256. The hash is computed only for files missing from the index, so the
/// hot path (every 5 seconds) performs no extra disk reads.
async fn is_allowed_with_whitelist(rel_path: &str, file_name: &str, full_path: &Path) -> bool {
    if is_allowed_in_ram(rel_path, file_name) {
        return true;
    }
    if full_path.is_dir() {
        return false;
    }
    match crate::utils::hash::compute_sha256(full_path).await {
        Ok(digest) => {
            let allowed = whitelist::is_pack_hash_allowed(&digest);
            if allowed {
                let pack_name =
                    whitelist::allowed_pack_name(&digest).unwrap_or_else(|| "?".to_string());
                tracing::info!(
                    "[AntiCheat] Файл разрешён подписанным вайтлистом: {} = '{}' ({}...)",
                    file_name,
                    pack_name,
                    &digest[..16.min(digest.len())]
                );
            }
            allowed
        }
        Err(e) => {
            tracing::warn!("[AntiCheat] Не удалось вычислить SHA-256 для {}: {}", file_name, e);
            false
        }
    }
}

/// Быстрая сверка файла с RAM индексом (Zero-Network, O(1) время)
pub fn is_allowed_in_ram(rel_path: &str, file_name: &str) -> bool {
    let norm_rel = normalize_ram_path(rel_path);
    let norm_name = file_name.to_lowercase();

    if let Ok(lock) = ALLOWED_RAM_INDEX.read() {
        if let Some(ref index) = *lock {
            return index.by_path.contains_key(&norm_rel)
                || index.paths.contains(&norm_rel)
                || index.names.contains(&norm_name);
        }
    }
    // Если RAM индекс еще не инициализирован, разрешаем запуск
    true
}

/// Исключение защищенных конфигурационных папок (config/, options.txt, shaderpacks/) из проверок
pub(crate) fn is_excluded_from_runtime_check(rel_path: &str) -> bool {
    let norm = normalize_ram_path(rel_path);
    norm.starts_with("config/")
        || norm.starts_with("options")
        || norm.starts_with("logs/")
        || norm.starts_with("saves/")
        || norm.starts_with("screenshots/")
        || norm.starts_with("crash-reports/")
        || norm.starts_with("shaderpacks/")
        // Раньше здесь стояло `norm.contains("alltheleaks")` — подстрока в ЛЮБОМ
        // месте пути. Достаточно было назвать чит `alltheleaks_bypass.jar`,
        // чтобы он полностью выпал из проверок античита. Теперь совпадение
        // только по имени файла целиком.
        //
        // This used to be `norm.contains("alltheleaks")` — a substring match
        // ANYWHERE in the path. Naming a cheat `alltheleaks_bypass.jar` was
        // enough to drop it out of the anti-cheat checks entirely. The match is
        // now against the complete file name.
        || norm
            .rsplit('/')
            .next()
            .is_some_and(|name| name == "alltheleaks.jar" || name == "alltheleaks")
        || norm.ends_with(".tmp")
        || norm.starts_with(".")
}

/// Автономный 5-секундный мониторинг в RAM (Zero-Network, Без PING сервера)
pub fn start_inmemory_runtime_guard<R: tauri::Runtime>(
    app: AppHandle<R>,
    game_dir: PathBuf,
    username: String,
) {
    if GUARD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    tauri::async_runtime::spawn(async move {
        // Экземпляр переиспользуется между тиками: пересоздание на каждой
        // итерации заново аллоцировало таблицу всех процессов системы.
        // Reused across ticks: rebuilding it every iteration re-allocated the
        // table of every process on the system.
        let mut system = System::new();

        // Время модификации файлов, содержимое которых уже сверено. Позволяет
        // не пересчитывать SHA-256 для нетронутых файлов на каждом тике.
        // Modification times of files whose content is already verified. Avoids
        // recomputing SHA-256 for untouched files on every tick.
        let mut verified_mtimes: std::collections::HashMap<String, std::time::SystemTime> =
            std::collections::HashMap::new();

        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let active_pid = crate::ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst);
            if active_pid == 0 {
                continue;
            }

            // Ник берётся из конфига, а не подставляется заглушкой: иначе все
            // отчёты безопасности из фонового монитора уходили под именем "Player".
            // The nickname comes from the config instead of a stub: otherwise every
            // security report from the background guard was sent as "Player".
            let username = username.as_str();

            // Ники из подписанного вайтлиста полностью освобождены от проверок
            // Nicknames from the signed whitelist are fully exempt from checks
            if whitelist::is_nickname_exempt(username) {
                continue;
            }

            // 1. Быстрое сканирование процессов на наличие инжекторов
            if let Some(bad_proc) = scan_cheat_processes_in(&mut system) {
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

                        // 1. Разрешён ли файл вообще (RAM индекс, затем вайтлист по SHA-256)
                        // 1. Is the file allowed at all (RAM index, then whitelist by SHA-256)
                        let allowed = is_allowed_with_whitelist(&rel_path, file_name, &path).await;

                        // 2. Если разрешён — не подменили ли содержимое.
                        //
                        // Хэшируем только когда изменилось время модификации: без
                        // этого пришлось бы пересчитывать SHA-256 для всех модов
                        // каждые 5 секунд. Файл, который никто не трогал с прошлой
                        // проверки, пропускаем по метаданным.
                        //
                        // 2. If allowed — check the content was not swapped.
                        //
                        // Hash only when the modification time changed: otherwise
                        // SHA-256 would be recomputed for every mod every 5
                        // seconds. A file untouched since the last check is
                        // skipped on metadata alone.
                        // Расхождение содержимого файла СБОРКИ во время игры —
                        // повод починить сборку, а не обвинять игрока.
                        //
                        // Жалобы приходили именно на это: античит забирал мод,
                        // который пришёл с сервера и до того работал. Причина
                        // почти всегда одна — на диске лежит не та версия, что в
                        // индексе: обновление докачалось наполовину, зеркала
                        // разошлись, файл побился.
                        //
                        // Удалять его посреди сессии бессмысленно вдвойне. JVM
                        // держит jar открытым: подменённый файл в эту игру уже
                        // не загрузится, а удаление чаще всего не проходит —
                        // и игрок получает «сторонний файл заблокирован» и
                        // закрытую игру за то, чего не делал.
                        //
                        // Поэтому здесь только запись в журнал. Файл приводится
                        // в порядок при следующем запуске, где сверка со сборкой
                        // и докачка и происходят — до старта JVM, когда файл
                        // ещё свободен.
                        //
                        // Чужие файлы это не касается: незнакомый мод по-прежнему
                        // удаляется и поднимает тревогу, потому что его в сборке
                        // нет вовсе.
                        //
                        // A content mismatch of a PACK file during a session is a
                        // reason to repair the pack, not to accuse the player.
                        //
                        // This is exactly what the complaints were about: the
                        // anti-cheat took away a mod that came from the server
                        // and had worked until then. The cause is nearly always
                        // the same — the version on disk is not the one in the
                        // index: a half-finished update, mirrors out of step, a
                        // damaged file.
                        //
                        // Deleting it mid-session is doubly pointless. The JVM
                        // holds the jar open: a swapped file will not be loaded
                        // in this session anyway, and the deletion usually fails
                        // — leaving the player with "a foreign file is locked"
                        // and a closed game over something they did not do.
                        //
                        // So this only writes to the log. The file is put right
                        // on the next launch, where verification against the pack
                        // and re-download already happen — before the JVM starts,
                        // while the file is still free.
                        //
                        // Foreign files are untouched by this: an unfamiliar mod
                        // is still removed and still raises an alarm, because it
                        // is not part of the pack at all.
                        if allowed {
                            let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                            let key = normalize_ram_path(&rel_path);
                            if verified_mtimes.get(&key) != mtime.as_ref() {
                                match verify_known_content(&rel_path, &path).await {
                                    ContentVerdict::Mismatch => {
                                        // Мод авто-подключения — исключение из
                                        // мягкого правила. Он вшит в лаунчер, а
                                        // не качается с сервера, поэтому у него
                                        // нет оправданий недокачки или разошедшихся
                                        // зеркал: несовпадение означает подмену.
                                        if key == crate::minecraft::lockmod::JAR_REL_PATH {
                                            trigger_anticheat_ban(
                                                &app, active_pid, username, file_name,
                                                "Подмена защищённого файла подключения",
                                            )
                                            .await;
                                            break;
                                        }
                                        tracing::warn!(
                                            "[AntiCheat] {} не совпадает со сборкой — \
                                             будет восстановлен при следующем запуске",
                                            rel_path
                                        );
                                        if let Some(m) = mtime {
                                            verified_mtimes.insert(key, m);
                                        }
                                    }
                                    ContentVerdict::Match | ContentVerdict::Unknown => {
                                        if let Some(m) = mtime {
                                            verified_mtimes.insert(key, m);
                                        }
                                    }
                                }
                            }
                        }

                        if !allowed {
                            tracing::error!("[AntiCheat] Вредоносный файл в {}: {}", dir_name, file_name);
                            let remove_res = if path.is_dir() {
                                std::fs::remove_dir_all(&path)
                            } else {
                                std::fs::remove_file(&path)
                            };
                            verified_mtimes.remove(&normalize_ram_path(&rel_path));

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

/// Сканирование активных процессов ПК на наличие чит-клиентов.
///
/// Раньше здесь на каждом тике создавался `System::new_all()` с последующим
/// `refresh_all()`. Это читало для КАЖДОГО процесса в системе командную строку,
/// окружение, диск и память — то есть лаунчер каждые 5 секунд открывал хэндлы к
/// чужим процессам. Для эвристик антивирусов это неотличимо от разведки
/// вредоносного ПО и было одной из причин ложных срабатываний.
///
/// Теперь запрашиваются ТОЛЬКО имена процессов (`ProcessRefreshKind::nothing()`),
/// а экземпляр `System` переиспользуется между тиками. Набор детектируемых
/// процессов не изменился — поведение античита прежнее.
///
/// Scans running processes for cheat clients.
///
/// This used to build a `System::new_all()` and `refresh_all()` on every tick,
/// reading the command line, environment, disk and memory of EVERY process on
/// the machine — meaning the launcher opened handles into unrelated processes
/// every 5 seconds. To antivirus heuristics that is indistinguishable from
/// malware reconnaissance, and it was one cause of the false positives.
///
/// Only process NAMES are requested now (`ProcessRefreshKind::nothing()`), and
/// the `System` instance is reused across ticks. The detected process set is
/// unchanged — anti-cheat behaviour is identical.
pub fn scan_cheat_processes_in(system: &mut System) -> Option<String> {
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );

    for process in system.processes().values() {
        let proc_name = process.name().to_string_lossy().to_lowercase();
        for &bad in PROHIBITED_PROCESSES {
            if proc_name.contains(bad) {
                return Some(proc_name);
            }
        }
    }
    None
}

/// Разовое сканирование со своим экземпляром `System` (для старта игры).
/// One-shot scan with its own `System` instance (for game start).
pub fn scan_cheat_processes() -> Option<String> {
    let mut system = System::new();
    scan_cheat_processes_in(&mut system)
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

    // 1.5. Подписанный вайтлист: ники администраторов/тестеров полностью
    // освобождаются от проверок. Подпись Ed25519 проверяется вшитым публичным
    // ключом, поэтому подменить список локально (hosts/прокси) невозможно.
    //
    // Signed whitelist: admin/tester nicknames are fully exempt from checks.
    // The Ed25519 signature is verified with an embedded public key, so the list
    // cannot be spoofed locally (hosts/proxy).
    if whitelist::is_nickname_exempt(username) {
        tracing::info!(
            "[AntiCheat] Ник '{}' в подписанном вайтлисте — проверки пропущены",
            username
        );
        return true;
    }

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
                    if !is_allowed_with_whitelist(&rel_path, name, &path).await {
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
