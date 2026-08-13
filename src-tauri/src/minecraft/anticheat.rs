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

static INDEX_LOOKS_LIKE_REAL_PACK: AtomicBool = AtomicBool::new(false);

const MIN_FILES_FOR_REAL_PACK: usize = 50;
const STRIKES_BEFORE_ENFORCING: u32 = 3;
const SESSION_GRACE: Duration = Duration::from_secs(30);

pub fn enforcement_allowed() -> bool {
    INDEX_LOOKS_LIKE_REAL_PACK.load(Ordering::SeqCst)
}

fn index_looks_like_pack(files_with_hash: usize) -> bool {
    files_with_hash >= MIN_FILES_FOR_REAL_PACK
}

/// Единственное место, где решается судьба файла.
///
/// Мера применяется только когда сошлось всё: файл действительно чужой, он
/// выглядит таким несколько проверок подряд, игра уже устоялась после запуска и
/// индекс сборки похож на настоящий. Любое одиночное совпадение — повод для
/// записи в журнал, а не для закрытия игры.
fn should_enforce(
    verdict: FileVerdict,
    strikes: u32,
    session_settled: bool,
    index_ok: bool,
) -> bool {
    verdict == FileVerdict::Foreign
        && session_settled
        && index_ok
        && strikes >= STRIKES_BEFORE_ENFORCING
}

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

/// Индекс один на весь процесс, а тесты идут параллельно: без общей очереди
/// один тест затирал бы сборку другого.
#[cfg(test)]
pub static RAM_INDEX_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

    if let Ok(lock) = LOCALLY_APPROVED.read() {
        if let Some(ref approved) = *lock {
            for rel in approved {
                allowed.paths.insert(rel.clone());
                if let Some(file_name) = Path::new(rel).file_name().and_then(|n| n.to_str()) {
                    allowed.names.insert(file_name.to_lowercase());
                }
            }
        }
    }

    let with_hash = allowed.by_path.len();
    let real_pack = index_looks_like_pack(with_hash);
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        *lock = Some(allowed);
    }
    INDEX_LOOKS_LIKE_REAL_PACK.store(real_pack, Ordering::SeqCst);
    if real_pack {
        tracing::info!(
            "[AntiCheat] In-Memory RAM Index обновлён: {} файлов со сверкой содержимого",
            with_hash
        );
    } else {
        tracing::warn!(
            "[AntiCheat] Индекс сборки содержит всего {} файлов — меры не применяются, \
             только журнал",
            with_hash
        );
    }
}

fn insert_lock_mod(allowed: &mut AllowedIndex) {
    let (sha256, size) = crate::minecraft::lockmod::fingerprint();
    allowed
        .by_path
        .insert(crate::minecraft::lockmod::JAR_REL_PATH.to_string(), ExpectedFile { sha256, size });
    allowed.names.insert(crate::minecraft::lockmod::JAR_NAME.to_lowercase());
}

/// Локально одобренные файлы переживают пересборку индекса: она происходит
/// каждые 4.5 секунды, и без этого одобренный ресурспак на мгновение снова
/// становился чужим.
static LOCALLY_APPROVED: RwLock<Option<HashSet<String>>> = RwLock::new(None);

/// Добавление разрешенного локального файла в RAM индекс (например, ресурспак/шейдер при старте)
pub fn register_allowed_ram_file(rel_path: &str) {
    let norm = normalize_ram_path(rel_path);
    if let Ok(mut lock) = LOCALLY_APPROVED.write() {
        lock.get_or_insert_with(HashSet::new).insert(norm.clone());
    }
    if let Ok(mut lock) = ALLOWED_RAM_INDEX.write() {
        if let Some(ref mut index) = *lock {
            index.paths.insert(norm);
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
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum FileVerdict {
    Allowed,
    Undecided,
    Foreign,
}

async fn classify_file(rel_path: &str, file_name: &str, full_path: &Path) -> FileVerdict {
    if is_allowed_in_ram(rel_path, file_name) {
        return FileVerdict::Allowed;
    }
    if full_path.is_dir() {
        return FileVerdict::Foreign;
    }
    match crate::utils::hash::compute_sha256(full_path).await {
        Ok(digest) => {
            if whitelist::is_pack_hash_allowed(&digest) {
                let pack_name =
                    whitelist::allowed_pack_name(&digest).unwrap_or_else(|| "?".to_string());
                tracing::info!(
                    "[AntiCheat] Файл разрешён подписанным вайтлистом: {} = '{}' ({}...)",
                    file_name,
                    pack_name,
                    &digest[..16.min(digest.len())]
                );
                FileVerdict::Allowed
            } else {
                FileVerdict::Foreign
            }
        }
        Err(e) => {
            tracing::warn!(
                "[AntiCheat] {} не прочитан ({}) — вердикт отложен",
                file_name,
                e
            );
            FileVerdict::Undecided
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

        let mut strikes: std::collections::HashMap<String, u32> = std::collections::HashMap::new();
        let mut watched_pid: u32 = 0;
        let mut session_started = std::time::Instant::now();

        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            let active_pid = crate::ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst);
            if active_pid == 0 {
                watched_pid = 0;
                strikes.clear();
                continue;
            }

            if active_pid != watched_pid {
                watched_pid = active_pid;
                session_started = std::time::Instant::now();
                strikes.clear();
                verified_mtimes.clear();
            }

            let session_settled = session_started.elapsed() >= SESSION_GRACE;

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
                let key = format!("proc:{}", bad_proc);
                let seen = strikes.entry(key).and_modify(|c| *c += 1).or_insert(1);
                if *seen >= STRIKES_BEFORE_ENFORCING {
                    tracing::error!(
                        "[AntiCheat] Обнаружен чит-процесс во время игры: {}",
                        bad_proc
                    );
                    trigger_anticheat_ban(&app, active_pid, username, &bad_proc, "Запущен запрещенный процесс/инжектор во время игры").await;
                } else {
                    tracing::warn!(
                        "[AntiCheat] Подозрительный процесс {} ({}/{}) — ждём подтверждения",
                        bad_proc,
                        seen,
                        STRIKES_BEFORE_ENFORCING
                    );
                }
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
                        let verdict = classify_file(&rel_path, file_name, &path).await;
                        let allowed = verdict == FileVerdict::Allowed;
                        if allowed {
                            strikes.remove(&normalize_ram_path(&rel_path));
                        }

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
                                        if key == crate::minecraft::lockmod::JAR_REL_PATH
                                            && session_settled
                                        {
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

                        if verdict == FileVerdict::Foreign {
                            let key = normalize_ram_path(&rel_path);
                            let seen = *strikes
                                .entry(key.clone())
                                .and_modify(|c| *c += 1)
                                .or_insert(1);

                            if !should_enforce(verdict, seen, session_settled, enforcement_allowed())
                            {
                                tracing::warn!(
                                    "[AntiCheat] Незнакомый файл {} ({}/{}) — мер пока нет",
                                    rel_path,
                                    seen,
                                    STRIKES_BEFORE_ENFORCING
                                );
                                continue;
                            }

                            tracing::error!("[AntiCheat] Вредоносный файл в {}: {}", dir_name, file_name);
                            let removed = remove_with_retries(&path);
                            verified_mtimes.remove(&key);
                            strikes.remove(&key);

                            let reason = if !removed {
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
        if PROHIBITED_PROCESSES
            .iter()
            .any(|&bad| process_name_matches(&proc_name, bad))
        {
            return Some(proc_name);
        }
    }
    None
}

/// Совпадает ли имя процесса с запрещённым.
///
/// Раньше проверялось вхождение подстроки где угодно, и под «vape» попадал
/// любой `vaporizer.exe`, под «wurst» — немецкое приложение, под «meteor» —
/// чужая игра. Теперь совпадение считается только по началу или концу имени и
/// только на границе слова, поэтому `vape-v4.exe` и `Meteor Client.exe` ловятся
/// по-прежнему, а посторонние имена — нет.
fn process_name_matches(proc_name: &str, bad: &str) -> bool {
    let stem = proc_name
        .rsplit_once('.')
        .map(|(head, _)| head)
        .unwrap_or(proc_name)
        .trim();

    if stem == bad {
        return true;
    }
    let boundary = |c: char| !c.is_alphanumeric();
    if let Some(rest) = stem.strip_prefix(bad) {
        if rest.starts_with(boundary) {
            return true;
        }
    }
    if let Some(head) = stem.strip_suffix(bad) {
        if head.ends_with(boundary) {
            return true;
        }
    }
    false
}

/// Разовое сканирование со своим экземпляром `System` (для старта игры).
/// One-shot scan with its own `System` instance (for game start).
pub fn scan_cheat_processes() -> Option<String> {
    let mut system = System::new();
    scan_cheat_processes_in(&mut system)
}

fn remove_with_retries(path: &Path) -> bool {
    for attempt in 0..3 {
        let outcome = if path.is_dir() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        };
        match outcome {
            Ok(()) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(_) if attempt < 2 => std::thread::sleep(Duration::from_millis(200)),
            Err(_) => {}
        }
    }
    false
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
                    match classify_file(&rel_path, name, &path).await {
                        FileVerdict::Allowed => register_allowed_ram_file(&rel_path),
                        FileVerdict::Undecided => {
                            tracing::warn!(
                                "[AntiCheat] {} не удалось прочитать — пропущен без мер",
                                rel_path
                            );
                        }
                        FileVerdict::Foreign => {
                            if !enforcement_allowed() {
                                tracing::warn!(
                                    "[AntiCheat] {} незнаком, но индекс сборки неполон — мер нет",
                                    rel_path
                                );
                                continue;
                            }
                            if !remove_with_retries(&path) {
                                trigger_anticheat_ban(app, minecraft_pid, username, name, "Неавторизованный ресурспак/текстурпак не может быть удален").await;
                                return false;
                            }
                        }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::minecraft::sync::{FileMetaV3, IndexV3};

    fn pack_index(files: &[(&str, &str)]) -> IndexV3 {
        let mut map = std::collections::HashMap::new();
        for (path, body) in files {
            map.insert(
                (*path).to_string(),
                FileMetaV3 {
                    sha256: hex::encode(<sha2::Sha256 as sha2::Digest>::digest(body.as_bytes())),
                    size: body.len() as u64,
                },
            );
        }
        serde_json::from_value::<IndexV3>(serde_json::json!({
            "base_url": "https://example.invalid/",
            "managed_dirs": ["mods"],
            "files": map.iter().map(|(k, v)| {
                (k.clone(), serde_json::json!({"sha256": v.sha256, "size": v.size}))
            }).collect::<serde_json::Map<_, _>>(),
        }))
        .unwrap()
    }

    fn full_pack() -> IndexV3 {
        let names: Vec<String> = (0..MIN_FILES_FOR_REAL_PACK + 10)
            .map(|i| format!("mods/pack_mod_{}.jar", i))
            .collect();
        let pairs: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "содержимое")).collect();
        pack_index(&pairs)
    }

    /// Сценарий: обычная игра на настоящей сборке. Чужого нет — мер нет.
    #[test]
    fn scenario_pack_file_is_never_touched() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        update_allowed_ram_index(&full_pack());

        assert!(enforcement_allowed());
        assert!(is_allowed_in_ram("mods/pack_mod_3.jar", "pack_mod_3.jar"));
        assert!(is_allowed_in_ram("mods\\PACK_MOD_3.JAR", "PACK_MOD_3.JAR"));
        assert!(!should_enforce(FileVerdict::Allowed, 99, true, true));
    }

    /// Сценарий: зеркало отдало валидный, но пустой индекс. Своя же сборка
    /// целиком выглядит чужой — мер быть не должно ни при каких страйках.
    #[test]
    fn scenario_empty_index_disarms_enforcement() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        let empty: IndexV3 = serde_json::from_value(
            serde_json::json!({ "base_url": "https://example.invalid/" }),
        )
        .unwrap();
        update_allowed_ram_index(&empty);

        assert!(!enforcement_allowed());
        assert!(!should_enforce(FileVerdict::Foreign, 99, true, false));
    }

    /// Сценарий: обрезанный индекс — десяток файлов вместо сотен.
    #[test]
    fn scenario_truncated_index_disarms_enforcement() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        let names: Vec<String> = (0..10).map(|i| format!("mods/m{}.jar", i)).collect();
        let pairs: Vec<(&str, &str)> = names.iter().map(|n| (n.as_str(), "x")).collect();
        update_allowed_ram_index(&pack_index(&pairs));

        assert!(!enforcement_allowed());
    }

    /// Сценарий: файл занят антивирусом и не читается. Улики нет — страйк не
    /// ставится, мер нет никогда, сколько бы проверок ни прошло.
    #[tokio::test]
    async fn scenario_unreadable_file_is_never_evidence() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        update_allowed_ram_index(&full_pack());

        let missing = std::env::temp_dir().join("nb_unreadable_never_here.jar");
        let _ = std::fs::remove_file(&missing);

        let verdict = classify_file("mods/unreadable.jar", "unreadable.jar", &missing).await;
        assert_eq!(verdict, FileVerdict::Undecided);
        assert!(!should_enforce(verdict, 100, true, true));
    }

    /// Сценарий: настоящий чужой мод. Первые проверки только предупреждают,
    /// мера приходит лишь после подтверждения.
    #[tokio::test]
    async fn scenario_foreign_mod_needs_confirmation_then_is_caught() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        update_allowed_ram_index(&full_pack());

        let dir = std::env::temp_dir().join("nb_foreign_scenario");
        std::fs::create_dir_all(&dir).unwrap();
        let cheat = dir.join("killaura_bypass.jar");
        std::fs::write(&cheat, b"cheat bytes").unwrap();

        let verdict = classify_file("mods/killaura_bypass.jar", "killaura_bypass.jar", &cheat).await;
        assert_eq!(verdict, FileVerdict::Foreign);

        assert!(!should_enforce(verdict, 1, true, true));
        assert!(!should_enforce(verdict, 2, true, true));
        assert!(should_enforce(verdict, 3, true, true));

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Сценарий: первые секунды сессии, JVM ещё открывает jar-ы.
    #[test]
    fn scenario_startup_grace_blocks_everything() {
        assert!(!should_enforce(FileVerdict::Foreign, 99, false, true));
        assert!(SESSION_GRACE >= Duration::from_secs(20));
    }

    /// Сценарий: ресурспак одобрен подписанным вайтлистом, а индекс
    /// пересобирается каждые 4.5 секунды. Одобрение обязано пережить пересборку.
    #[test]
    fn scenario_local_approval_survives_index_rebuild() {
        let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();
        update_allowed_ram_index(&full_pack());

        register_allowed_ram_file("resourcepacks/players_own_pack.zip");
        assert!(is_allowed_in_ram(
            "resourcepacks/players_own_pack.zip",
            "players_own_pack.zip"
        ));

        update_allowed_ram_index(&full_pack());
        assert!(
            is_allowed_in_ram("resourcepacks/players_own_pack.zip", "players_own_pack.zip"),
            "одобренный ресурспак стал чужим после пересборки индекса"
        );
    }

    /// Сценарий: отложенный до следующего запуска файл лежит рядом с модами.
    /// Он не должен попадать под проверки, иначе мы сами себе создали улику.
    #[test]
    fn scenario_parked_stale_mod_is_out_of_scope() {
        assert!(is_excluded_from_runtime_check("mods/aero_cam_sync-1.3.4.jar.1770000000.tmp"));
    }

    /// Сценарий: у игрока открыты обычные программы, в названии которых
    /// случайно встречается запрещённое слово. Это не чит.
    #[test]
    fn scenario_ordinary_programs_are_not_cheats() {
        for innocent in [
            "vaporizer.exe",
            "vapemail.exe",
            "bratwurst.exe",
            "meteorologist.exe",
            "disinfector.exe",
            "injectorless.exe",
            "meteorite launcher.exe",
        ] {
            assert!(
                !PROHIBITED_PROCESSES
                    .iter()
                    .any(|&bad| process_name_matches(innocent, bad)),
                "{} принят за чит",
                innocent
            );
        }
    }

    /// Сценарий: настоящие чит-клиенты и инжекторы обязаны ловиться.
    #[test]
    fn scenario_real_cheats_are_still_caught() {
        for cheat in [
            "vape.exe",
            "vape-v4.exe",
            "vape_lite.exe",
            "wurst.exe",
            "meteor client.exe",
            "liquidbounce.exe",
            "extremeinjector.exe",
            "cheatengine.exe",
            "x64dbg.exe",
            "killaura.jar",
        ] {
            assert!(
                PROHIBITED_PROCESSES
                    .iter()
                    .any(|&bad| process_name_matches(cheat, bad)),
                "{} пропущен",
                cheat
            );
        }
    }

    #[test]
    fn empty_or_tiny_index_never_enforces() {
        assert!(!index_looks_like_pack(0));
        assert!(!index_looks_like_pack(1));
        assert!(!index_looks_like_pack(MIN_FILES_FOR_REAL_PACK - 1));
    }

    #[test]
    fn real_pack_enforces() {
        assert!(index_looks_like_pack(MIN_FILES_FOR_REAL_PACK));
        assert!(index_looks_like_pack(558));
    }

    #[test]
    fn temp_and_service_paths_stay_out_of_checks() {
        assert!(is_excluded_from_runtime_check("mods/old.jar.1700000000.tmp"));
        assert!(is_excluded_from_runtime_check("shaderpacks/anything.zip"));
        assert!(!is_excluded_from_runtime_check("mods/cheat.jar"));
    }
}
