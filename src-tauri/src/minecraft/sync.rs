// =============================================================================
// Модуль синхронизации V3 / V3 Synchronization Module
// =============================================================================
//
// V3: лаунчер больше НЕ использует статичный манифест. Сервер автоматически
// индексирует содержимое /cloud (index_v3.json: пути + SHA-256), а лаунчер
// выполняет истинный delta-sync:
//   - сверяет локальные файлы с деревом сервера по SHA-256;
//   - качает только новые/изменённые файлы (атомарно: .tmp -> rename);
//   - удаляет устаревшие файлы в управляемых папках (mods/, config/, ...);
//   - никогда не трогает пользовательские данные (saves/, screenshots/,
//     resourcepacks/, shaderpacks/, options.txt).
//
// V3: the launcher no longer uses a static manifest. The server auto-indexes
// /cloud (index_v3.json: paths + SHA-256) and the launcher performs a true
// delta-sync: SHA-256 comparison, atomic .tmp downloads, stale-file cleanup in
// managed dirs, and strict safeguarding of user data.
// =============================================================================

use crate::emit_launch;
use futures::future::join_all;
use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;
use tauri::AppHandle;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

// =============================================================================
// Структуры index_v3.json / index_v3.json structures
// =============================================================================

/// Динамическое дерево файлов сервера, генерируется авто-индексатором
/// (systemd-таймер на сервере пересобирает его каждые 2 минуты).
/// Dynamic server file tree, produced by the server-side auto-indexer.
#[derive(Deserialize, Debug, Clone)]
pub struct IndexV3 {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub generated: u64,
    #[serde(default)]
    pub launcher_version: Option<String>,
    #[serde(default)]
    pub minecraft_version: Option<String>,
    pub base_url: String,
    /// Папки, которыми управляет сервер (в них разрешено удаление устаревшего)
    /// Directories managed by the server (stale deletion is allowed inside)
    #[serde(default)]
    pub managed_dirs: Vec<String>,
    #[serde(default)]
    pub managed_files: Vec<String>,
    /// Файлы пользовательских настроек внутри управляемых папок.
    /// Сервер раздаёт их как начальные значения, но НИКОГДА не перезаписывает
    /// и не удаляет их после первой установки: это клавиши, выбор шейдера,
    /// графика и прочие личные настройки игрока.
    /// Поддерживаются точные пути ("config/iris.properties") и префиксы
    /// каталогов ("config/xaero/"), что позволяет менять классификацию
    /// на сервере без выпуска новой версии лаунчера.
    ///
    /// User-preference files living inside server-managed directories.
    /// The server ships them as initial values but NEVER overwrites or deletes
    /// them after first install: keybinds, shader selection, graphics and other
    /// personal player settings.
    /// Both exact paths ("config/iris.properties") and directory prefixes
    /// ("config/xaero/") are supported, so the classification can change
    /// server-side without shipping a new launcher build.
    #[serde(default)]
    pub user_owned: Vec<String>,
    /// Дерево файлов: относительный путь -> SHA-256 + размер
    /// File tree: relative path -> SHA-256 + size
    #[serde(default)]
    pub files: HashMap<String, FileMetaV3>,
    /// Сервисные ZIP-архивы (остаются архивами: assets, libraries, versions)
    /// Service ZIP archives (stay zipped: assets, libraries, versions)
    #[serde(default)]
    pub archives: HashMap<String, ArchiveMetaV3>,
    #[serde(default)]
    pub java: Option<JavaV3>,
    #[serde(default)]
    pub news_url: Option<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct FileMetaV3 {
    pub sha256: String,
    pub size: u64,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ArchiveMetaV3 {
    pub sha256: String,
    pub size: u64,
    #[serde(default)]
    pub extract_to: String,
}

#[derive(Deserialize, Debug, Clone)]
pub struct JavaV3 {
    pub version: String,
    pub release: String,
    #[serde(default)]
    pub windows: Option<JavaFileV3>,
    #[serde(default)]
    pub linux: Option<JavaFileV3>,
    #[serde(default)]
    pub macos: Option<JavaFileV3>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct JavaFileV3 {
    pub sha256: String,
    pub size: u64,
    pub file: String,
}

/// Пользовательские данные, которые лаунчер НИКОГДА не удаляет и не изменяет.
/// User data the launcher NEVER deletes or modifies.
pub const PROTECTED_PATHS: &[&str] = &[
    "saves",
    "screenshots",
    "resourcepacks",
    "shaderpacks",
    "options.txt",
    "logs",
    "crash-reports",
];

/// Записи верхнего уровня, которыми распоряжаются игра и лаунчер.
///
/// Нужны для сброса и переезда: удалять там можно ТОЛЬКО это, а всё
/// незнакомое оставлять нетронутым.
///
/// Поводом стал игрок, указавший папкой игры корень диска D. Сброс перебирал
/// содержимое папки игры и удалял всё подряд вместе с диском. Список
/// перечисляет то, что мы сами и создали, поэтому чужие файлы под удаление не
/// попадают ни при какой настройке.
///
/// Хвост из папок, которые заводят отдельные моды, здесь заведомо неполон, и
/// это осознанно: после сброса сборка скачивается заново, а лишняя папка от
/// мода куда меньшая беда, чем удалённые чужие файлы.
///
/// Top-level entries owned by the game and the launcher.
///
/// Needed by reset and relocation: only these may be deleted there, and
/// anything unfamiliar is left alone.
///
/// The reason was a player who pointed the game folder at the root of drive D.
/// Reset walked the game folder and deleted everything in it, the drive
/// included. This list names what we created ourselves, so someone else's files
/// cannot be caught by it under any setting.
///
/// The tail of folders created by individual mods is knowingly incomplete, and
/// deliberately so: after a reset the pack is downloaded again, and a leftover
/// mod folder is a far smaller problem than deleted foreign files.
pub const GAME_OWNED_ENTRIES: &[&str] = &[
    // Сборка и клиент / the pack and the client
    "mods",
    "config",
    "defaultconfigs",
    "versions",
    "libraries",
    "assets",
    "natives",
    "kubejs",
    "packmenu",
    "shaderpacks",
    "resourcepacks",
    // Java, которую лаунчер приносит с собой / the Java the launcher brings
    "jre-21",
    "java",
    "runtime",
    // Данные игрока / the player's own data
    "saves",
    "screenshots",
    "logs",
    "crash-reports",
    "schematics",
    "journeymap",
    "xaero",
    "voicechat",
    "emotes",
    "texturepacks",
    "resourcepacks-quarantine",
    "cache",
    "data",
    "debug",
    "downloads",
    "dynamic-resource-pack-cache",
    "easy_npc",
    "emojiful",
    "fancymenu_data",
    "farsightpreview",
    "moddata",
    "moonlight-global-datapacks",
    "notebuns",
    "spiffy_instance_data",
    "distant_horizons_server_data",
    // Отдельные файлы / individual files
    "options.txt",
    "optionsof.txt",
    "optionsshaders.txt",
    "servers.dat",
    "servers.dat_old",
    "usercache.json",
    "usernamecache.json",
    "realms_persistence.json",
    "hotbar.nbt",
    "command_history.txt",
    "ponders_watched.json",
    "launcher_debug_game.log",
    // Служебные отметки лаунчера / the launcher's own markers
    ".v3_migrated",
    ".v3_archives.json",
    ".v3_hash_cache.json",
    ".fabric",
    ".mixin.out",
    ".v3_index_signed.json",
];

const GAME_OWNED_PREFIXES: &[&str] = &["xaerowaypoints", "xaeroworldmap", "distant_horizons"];

/// Наша ли это запись в папке игры.
/// Whether this entry in the game folder is ours.
pub fn is_game_owned(name: &str) -> bool {
    let lower = name.to_lowercase();
    GAME_OWNED_ENTRIES.iter().any(|e| *e == lower)
        || GAME_OWNED_PREFIXES.iter().any(|p| lower.starts_with(p))
}

/// Корень диска или файловой системы: `D:\`, `C:/`, `/`.
///
/// Такой путь не может быть папкой игры, и любое удаление в нём затрагивает
/// чужое. Проверяем по отсутствию родителя, а не по длине строки: `D:\` и
/// `D:\\` и `/` описываются одним признаком.
///
/// A drive or filesystem root: `D:\`, `C:/`, `/`.
///
/// Such a path cannot be a game folder, and any deletion inside it touches
/// things that are not ours. Detected by having no parent rather than by string
/// length: `D:\`, `D:\\` and `/` all share that one property.
pub fn is_filesystem_root(dir: &std::path::Path) -> bool {
    match dir.parent() {
        None => true,
        Some(p) => p.as_os_str().is_empty() && dir.components().count() <= 1,
    }
}

/// Имя лок-файла успешной миграции v2 -> v3.
/// Lockfile name marking a successful v2 -> v3 migration.
pub const V3_LOCKFILE: &str = ".v3_migrated";
/// Маркеры распакованных архивов / Extracted archive markers
pub const ARCHIVE_MARKERS: &str = ".v3_archives.json";
/// Локальная таблица SHA-256 (кэш по size+mtime) / Local SHA-256 table (size+mtime cache)
pub const HASH_CACHE: &str = ".v3_hash_cache.json";

/// Точка входа за индексом. Кэш обходится параметром ?t=.
/// Index endpoint. Cache is bypassed via the ?t= parameter.
pub const INDEX_V3_URL: &str = "https://download.inflexus.world/cloud/index_v3.json";

pub fn is_protected(rel: &str) -> bool {
    let norm = rel.replace('\\', "/");
    let first = norm.split('/').next().unwrap_or("");
    PROTECTED_PATHS.contains(&first) || PROTECTED_PATHS.contains(&norm.as_str())
}

/// Файлы, которые лаунчер обязан сохранять всегда, даже если сервер
/// забыл добавить их в user_owned. Страховка на случай пустого индекса.
///
/// Здесь перечислены ТОЛЬКО клиентские файлы предпочтений: микрофон и громкость
/// голосового чата, набор эмодзи, выбор шейдера, настройки графики, раскладка
/// интерфейса. Сервер не имеет причин навязывать эти значения игроку, а их
/// перезапись как раз и выглядит для него как «сбросились настройки».
///
/// Сюда НЕЛЬЗЯ добавлять игровые/балансные конфиги модов: они управляются
/// сервером, и их обновление это штатный сценарий. Разделение именно
/// пофайловое, а не по каталогу `config/`: например у голосового чата рядом
/// лежат и клиентский, и серверный файлы.
///
/// Files the launcher must always preserve, even if the server forgot to list
/// them in user_owned. A safety net for an empty/stale index.
///
/// This lists ONLY client-side preference files: voice chat microphone and
/// volume, emoji set, shader selection, graphics settings, interface layout.
/// The server has no reason to force these values onto a player, and
/// overwriting them is precisely what looks to them like "settings reset".
///
/// Gameplay/balance mod configs must NOT be added here: those are server-managed
/// and updating them is the intended scenario. The split is deliberately
/// per-file rather than by the `config/` directory: voice chat, for example,
/// keeps a client file and a server file side by side.
pub const USER_OWNED_FALLBACK: &[&str] = &[
    // Ванильные настройки: клавиши, графика, звук
    // Vanilla settings: keybinds, graphics, sound
    "options.txt",
    "optionsof.txt",
    // Голосовой чат (Simple Voice Chat): микрофон, громкость, режим передачи
    // Voice chat (Simple Voice Chat): microphone, volume, transmission mode
    "config/voicechat/voicechat-client.properties",
    // Эмодзи / Emoji
    "config/emojiful-client.toml",
    // Выбор шейдера и его настройки / Shader selection and its settings
    "config/iris.properties",
    "config/oculus.properties",
    // Настройки рендера / Renderer settings
    "config/sodium-options.json",
    "config/embeddium-options.json",
    "config/rubidium-options.json",
    // Раскладка и предпочтения интерфейса / Interface layout and preferences
    "config/jei/jei-client.ini",
];

/// Проверка принадлежности пути к пользовательским настройкам.
/// Поддерживает точные совпадения и префиксы каталогов (запись с "/" на конце).
///
/// Checks whether a path belongs to user preferences.
/// Supports exact matches and directory prefixes (entries ending with "/").
pub fn is_user_owned(rel: &str, user_owned: &[String]) -> bool {
    let norm = normalize_path(rel).to_lowercase();

    if USER_OWNED_FALLBACK
        .iter()
        .any(|f| norm == f.to_lowercase())
    {
        return true;
    }

    user_owned.iter().any(|entry| {
        let e = normalize_path(entry).to_lowercase();
        if e.is_empty() {
            false
        } else if let Some(prefix) = e.strip_suffix('/') {
            // Префикс каталога: покрывает всё поддерево
            // Directory prefix: covers the whole subtree
            norm == prefix || norm.starts_with(&format!("{}/", prefix))
        } else {
            norm == e
        }
    })
}

/// Загружает индекс сборки, опрашивая все зеркала одновременно.
///
/// Раньше адрес был один и жёстко зашитый: недоступность домена означала, что
/// игрок не может запустить игру вообще, и починить это можно было только
/// выпуском новой версии лаунчера. Порядок зеркал задаётся в settings.json.
///
/// Loads the modpack index, querying every mirror in parallel.
///
/// The address used to be single and hardcoded: losing that domain meant players
/// could not launch the game at all, fixable only by shipping a new build. The
/// mirror order is configured in settings.json.
pub async fn fetch_index_v3_from(mirrors: &[String]) -> Result<IndexV3, String> {
    let client = crate::utils::fetchmanifest::build_client()?;
    let ts = crate::utils::mirrors::cache_buster();

    let list = crate::utils::mirrors::resolve_mirrors(mirrors, crate::utils::mirrors::INDEX_MIRRORS);

    let (source, body) = crate::utils::mirrors::fetch_first_available(&client, &list, ts)
        .await
        .ok_or_else(|| {
            "Ни одно зеркало индекса сборки не ответило. Проверьте подключение к интернету."
                .to_string()
        })?;

    tracing::info!("[Sync] Индекс сборки загружен с {}", source);

    serde_json::from_str::<IndexV3>(&body)
        .map_err(|e| format!("Ошибка парсинга index_v3.json с {}: {}", source, e))
}

pub async fn fetch_index_v3() -> Result<IndexV3, String> {
    fetch_index_v3_from(&[]).await
}

pub const SIGNED_INDEX_CACHE: &str = ".v3_index_signed.json";

#[derive(Serialize, Deserialize, Clone)]
struct SignedIndex {
    body: String,
    signature: String,
}

fn parse_signed_index(signed: &SignedIndex) -> Result<IndexV3, String> {
    crate::utils::signing::verify_detached(
        crate::utils::signing::CONTENT_KEYS,
        signed.body.as_bytes(),
        &signed.signature,
    )?;
    let index: IndexV3 = serde_json::from_str(&signed.body)
        .map_err(|e| format!("индекс не разобран: {}", e))?;
    let hashed = index.files.values().filter(|m| !m.sha256.is_empty()).count();
    if hashed < 50 {
        return Err(format!("в индексе {} файлов, это не сборка", hashed));
    }
    Ok(index)
}

pub enum IndexSource {
    Fresh,
    Cached,
}

pub async fn fetch_index_v3_verified(
    game_dir: &Path,
    mirrors: &[String],
) -> Result<(IndexV3, IndexSource), String> {
    let client = crate::utils::fetchmanifest::build_client()?;
    let list = crate::utils::mirrors::resolve_mirrors(mirrors, crate::utils::mirrors::INDEX_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();
    let cache_path = game_dir.join(SIGNED_INDEX_CACHE);

    if let Some(verified) = crate::utils::mirrors::fetch_first_verified(
        &client,
        &list,
        ts,
        crate::utils::signing::CONTENT_KEYS,
    )
    .await
    {
        let signed = SignedIndex { body: verified.body, signature: verified.signature };
        match parse_signed_index(&signed) {
            Ok(index) => {
                tracing::info!("[Sync] Индекс с {}, подпись {}", verified.source, verified.kid);
                let _ = fs::create_dir_all(game_dir).await;
                if let Ok(json) = serde_json::to_string(&signed) {
                    let tmp = cache_path.with_extension("json.tmp");
                    if fs::write(&tmp, json).await.is_ok() {
                        let _ = fs::rename(&tmp, &cache_path).await;
                    }
                }
                return Ok((index, IndexSource::Fresh));
            }
            Err(e) => tracing::warn!("[Sync] Подписанный индекс отвергнут: {}", e),
        }
    }

    let text = fs::read_to_string(&cache_path).await.map_err(|_| {
        "Сервер сборки недоступен, а проверенной копии индекса на этом компьютере нет. \
         Проверьте подключение к интернету."
            .to_string()
    })?;
    let signed: SignedIndex =
        serde_json::from_str(&text).map_err(|e| format!("копия индекса повреждена: {}", e))?;
    let index = parse_signed_index(&signed)
        .map_err(|e| format!("копия индекса не прошла проверку: {}", e))?;
    tracing::warn!("[Sync] Сервер сборки недоступен, работаем по проверенной копии индекса");
    Ok((index, IndexSource::Cached))
}

// =============================================================================
// Кэш SHA-256 / SHA-256 cache
// =============================================================================

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct HashCacheEntry {
    pub size: u64,
    pub mtime: u64,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Debug, Default)]
pub struct HashCache {
    #[serde(default)]
    pub entries: HashMap<String, HashCacheEntry>,
}

impl HashCache {
    pub async fn load(game_dir: &Path) -> Self {
        match fs::read_to_string(game_dir.join(HASH_CACHE)).await {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub async fn save(&self, game_dir: &Path) {
        if let Ok(json) = serde_json::to_string(self) {
            let tmp = game_dir.join(format!("{}.tmp", HASH_CACHE));
            if fs::write(&tmp, json).await.is_ok() {
                let _ = fs::rename(&tmp, game_dir.join(HASH_CACHE)).await;
            }
        }
    }
}

fn file_mtime(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Вычислить SHA-256 файла (потоково) / Compute file SHA-256 (streaming)
pub async fn compute_sha256(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    use tokio::io::AsyncReadExt;
    let mut file = fs::File::open(path).await?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buffer).await?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Публичная обёртка для миграции: захэшировать файл и записать в кэш.
/// Public wrapper for migration: hash a file and store it in the cache.
pub async fn compute_and_cache(
    game_dir: &Path,
    rel: &str,
    cache: &tokio::sync::Mutex<HashCache>,
) -> Option<String> {
    cached_sha256(game_dir, rel, cache).await
}

/// SHA-256 с кэшем по (size, mtime): избегаем повторного чтения неизменённых файлов.
/// SHA-256 with (size, mtime) cache: avoid re-reading unchanged files.
async fn cached_sha256(
    game_dir: &Path,
    rel: &str,
    cache: &tokio::sync::Mutex<HashCache>,
) -> Option<String> {
    let abs = game_dir.join(rel.replace('/', std::path::MAIN_SEPARATOR_STR));
    let meta = std::fs::metadata(&abs).ok()?;
    let (size, mtime) = (meta.len(), file_mtime(&meta));
    {
        let guard = cache.lock().await;
        if let Some(e) = guard.entries.get(rel) {
            if e.size == size && e.mtime == mtime {
                return Some(e.sha256.clone());
            }
        }
    }
    let digest = compute_sha256(&abs).await.ok()?;
    let mut guard = cache.lock().await;
    guard.entries.insert(
        rel.to_string(),
        HashCacheEntry { size, mtime, sha256: digest.clone() },
    );
    Some(digest)
}

// =============================================================================
// Прогресс загрузки / Download Progress
// =============================================================================

pub struct DownloadProgress<R: tauri::Runtime> {
    pub total_bytes: AtomicU64,
    pub downloaded_bytes: AtomicU64,
    pub start_time: Instant,
    pub last_emit: tokio::sync::Mutex<Instant>,
    pub status_text: tokio::sync::Mutex<String>,
    pub current_file: tokio::sync::Mutex<String>,
    pub app: AppHandle<R>,
}

impl<R: tauri::Runtime> DownloadProgress<R> {
    pub fn new(app: AppHandle<R>, total_bytes: u64) -> Self {
        Self {
            total_bytes: AtomicU64::new(total_bytes),
            downloaded_bytes: AtomicU64::new(0),
            start_time: Instant::now(),
            last_emit: tokio::sync::Mutex::new(Instant::now()),
            status_text: tokio::sync::Mutex::new("Проверка файлов...".to_string()),
            current_file: tokio::sync::Mutex::new(String::new()),
            app: app.clone(),
        }
    }

    pub async fn set_current_file(&self, name: &str) {
        *self.current_file.lock().await = name.to_string();
    }

    pub fn update(&self, chunk_len: u64) {
        let dl = self.downloaded_bytes.fetch_add(chunk_len, Ordering::Relaxed) + chunk_len;
        let total = self.total_bytes.load(Ordering::Relaxed);

        if let Ok(mut last) = self.last_emit.try_lock() {
            let now = Instant::now();
            if now.duration_since(*last).as_millis() > 200 {
                *last = now;
                let elapsed = now.duration_since(self.start_time).as_secs_f64();
                let speed = if elapsed > 0.0 { (dl as f64 / 1024.0 / 1024.0) / elapsed } else { 0.0 };
                let dl_mb = dl as f64 / 1024.0 / 1024.0;
                let total_mb = total as f64 / 1024.0 / 1024.0;
                let remaining_mb = (total_mb - dl_mb).max(0.0);
                let eta = if speed > 0.0 { (remaining_mb / speed) as u64 } else { 0 };
                let pct = if total > 0 {
                    let ratio = (dl as f64 / total as f64).clamp(0.0, 1.0);
                    (40.0 + ratio * 50.0) as u8
                } else {
                    90
                };

                let status = self
                    .status_text
                    .try_lock()
                    .map(|g| g.clone())
                    .unwrap_or_else(|_| "Загрузка файлов...".to_string());
                let file = self
                    .current_file
                    .try_lock()
                    .map(|g| g.clone())
                    .unwrap_or_default();

                crate::emit_launch_full(
                    &self.app,
                    &status,
                    pct.clamp(0, 100),
                    speed,
                    eta,
                    dl_mb,
                    total_mb,
                    &file,
                );
            }
        }
    }

    pub fn emit_status(&self, status: &str) {
        let dl = self.downloaded_bytes.load(Ordering::Relaxed);
        let total = self.total_bytes.load(Ordering::Relaxed);
        let dl_mb = dl as f64 / 1024.0 / 1024.0;
        let total_mb = total as f64 / 1024.0 / 1024.0;
        let pct = if total > 0 {
            let ratio = (dl as f64 / total as f64).clamp(0.0, 1.0);
            (40.0 + ratio * 50.0) as u8
        } else {
            40
        };
        crate::emit_launch_full(&self.app, status, pct.clamp(0, 100), 0.0, 0, dl_mb, total_mb, "");
    }
}

// =============================================================================
// Атомарное скачивание / Atomic downloading
// =============================================================================

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
}

/// Скачать URL в файл `.tmp`, проверить SHA-256 и атомарно заменить целевой файл.
/// Это защищает клиент от повреждения при обрыве сети (crash-safety).
/// Download a URL into a `.tmp` file, verify SHA-256 and atomically replace the
/// target. Protects the client from corruption when the network drops.
pub async fn download_atomic<R: tauri::Runtime>(
    client: &Client,
    url: &str,
    dest: &Path,
    expected_sha256: &str,
    progress: Option<&Arc<DownloadProgress<R>>>,
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }

    let file_name = dest
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let tmp = dest.with_file_name(format!("{}.tmp", file_name));

    let mut last_err = String::new();
    for attempt in 0u32..crate::launcher::tuning::sync().retries {
        if attempt > 0 {
            tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
        }

        let resp = match client.get(url).send().await {
            Ok(r) => r,
            Err(e) => {
                last_err = format!("GET {}: {}", url, e);
                continue;
            }
        };
        if resp.status() != StatusCode::OK {
            last_err = format!("HTTP {} для {}", resp.status(), url);
            continue;
        }

        let mut f = match fs::File::create(&tmp).await {
            Ok(f) => f,
            Err(e) => {
                last_err = format!("Создание {}: {}", tmp.display(), e);
                continue;
            }
        };

        use futures::StreamExt;
        let mut stream = resp.bytes_stream();
        let mut ok = true;
        let mut written: u64 = 0;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(chunk) => {
                    if let Err(e) = f.write_all(&chunk).await {
                        last_err = format!("Запись {}: {}", tmp.display(), e);
                        ok = false;
                        break;
                    }
                    written += chunk.len() as u64;
                    if let Some(p) = progress {
                        p.update(chunk.len() as u64);
                    }
                }
                Err(e) => {
                    last_err = format!("Чтение потока {}: {}", url, e);
                    ok = false;
                    break;
                }
            }
        }
        if !ok {
            // Откатываем частично засчитанный прогресс
            // Roll back partially counted progress
            if let Some(p) = progress {
                p.downloaded_bytes.fetch_sub(written, Ordering::Relaxed);
            }
            let _ = fs::remove_file(&tmp).await;
            continue;
        }
        if let Err(e) = f.flush().await {
            last_err = format!("Flush {}: {}", tmp.display(), e);
            let _ = fs::remove_file(&tmp).await;
            continue;
        }
        drop(f);

        // SHA-256 верификация ДО замены целевого файла
        // SHA-256 verification BEFORE replacing the target file
        if !expected_sha256.is_empty() {
            let actual = compute_sha256(&tmp).await.unwrap_or_default();
            if !actual.eq_ignore_ascii_case(expected_sha256.trim()) {
                last_err = format!("SHA-256 не совпал для {}", url);
                if let Some(p) = progress {
                    p.downloaded_bytes.fetch_sub(written, Ordering::Relaxed);
                }
                let _ = fs::remove_file(&tmp).await;
                continue;
            }
        }

        // Атомарная замена / Atomic replace
        if dest.exists() {
            let _ = fs::remove_file(dest).await;
        }
        fs::rename(&tmp, dest)
            .await
            .map_err(|e| format!("Переименование {} -> {}: {}", tmp.display(), dest.display(), e))?;
        return Ok(());
    }

    let _ = fs::remove_file(&tmp).await;
    Err(if last_err.is_empty() {
        format!("Не удалось скачать {}", url)
    } else {
        last_err
    })
}

// =============================================================================
// Распаковка ZIP / ZIP extraction
// =============================================================================

pub fn extract_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Открытие архива {}: {}", archive_path.display(), e))?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("Чтение zip {}: {}", archive_path.display(), e))?;

    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| format!("Запись #{}: {}", i, e))?;

        // Zip-slip защита: enclosed_name() отбрасывает абсолютные пути, `..` и
        // корневые/UNC префиксы. Простая проверка на ".." недостаточна:
        // PathBuf::join отбрасывает базовый путь, если аргумент абсолютный.
        // Zip-slip protection: enclosed_name() rejects absolute paths, `..` and
        // root/UNC prefixes. A plain ".." check is not enough: PathBuf::join
        // discards the base path entirely when the argument is absolute.
        let safe_rel = match entry.enclosed_name() {
            Some(p) => p,
            None => {
                tracing::warn!(
                    "[Sync] Небезопасная запись в архиве {} пропущена: {:?}",
                    archive_path.display(),
                    entry.name()
                );
                continue;
            }
        };

        let out = dest_dir.join(&safe_rel);

        // Defense-in-depth: результат обязан остаться внутри dest_dir.
        // Defense-in-depth: the resolved path must stay inside dest_dir.
        if !out.starts_with(dest_dir) {
            tracing::warn!(
                "[Sync] Запись выходит за пределы каталога назначения, пропущена: {:?}",
                entry.name()
            );
            continue;
        }
        if entry.is_dir() {
            std::fs::create_dir_all(&out).map_err(|e| format!("mkdir {}: {}", out.display(), e))?;
        } else {
            if let Some(p) = out.parent() {
                std::fs::create_dir_all(p).map_err(|e| format!("mkdir {}: {}", p.display(), e))?;
            }
            let mut outfile = std::fs::File::create(&out)
                .map_err(|e| format!("Создание {}: {}", out.display(), e))?;
            let mut buf = std::io::BufWriter::new(&mut outfile);
            std::io::copy(&mut entry, &mut buf)
                .map_err(|e| format!("Копирование {}: {}", out.display(), e))?;
        }
    }
    Ok(())
}

// =============================================================================
// Маркеры архивов / Archive markers
// =============================================================================

pub async fn load_archive_markers(game_dir: &Path) -> HashMap<String, String> {
    match fs::read_to_string(game_dir.join(ARCHIVE_MARKERS)).await {
        Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
        Err(_) => HashMap::new(),
    }
}

pub async fn save_archive_markers(game_dir: &Path, markers: &HashMap<String, String>) {
    if let Ok(json) = serde_json::to_string_pretty(markers) {
        let _ = fs::write(game_dir.join(ARCHIVE_MARKERS), json).await;
    }
}

// =============================================================================
// Delta-sync: план / Delta-sync: planning
// =============================================================================

/// Результат сверки локального клиента с деревом сервера.
/// Result of comparing the local client with the server tree.
#[derive(Debug, Default)]
pub struct SyncPlan {
    pub to_download: Vec<String>,
    pub to_delete: Vec<PathBuf>,
    pub archives_to_fetch: Vec<String>,
    pub download_bytes: u64,
}

/// Построить план delta-sync: что качать, что удалять.
/// Build the delta-sync plan: what to download, what to delete.
pub async fn build_sync_plan(
    game_dir: &Path,
    index: &IndexV3,
    cache: &tokio::sync::Mutex<HashCache>,
) -> SyncPlan {
    let mut plan = SyncPlan::default();

    // 1. Файлы: сравнение SHA-256 / Files: SHA-256 comparison
    for (rel, meta) in &index.files {
        let rel_norm = normalize_path(rel);
        // Пользовательские настройки (options.txt, выбор шейдера, графика, клавиши модов):
        // скачиваем только если файл отсутствует, никогда не перезаписываем поверх.
        // Именно это не давало сохраняться настройкам между запусками.
        //
        // User preferences (options.txt, shader selection, graphics, mod keybinds):
        // download only when the file is missing, never overwrite on top.
        // This is exactly what prevented settings from persisting between launches.
        if is_user_owned(&rel_norm, &index.user_owned) {
            if !game_dir.join(&rel_norm).exists() {
                plan.to_download.push(rel.clone());
                plan.download_bytes += meta.size;
            }
            continue;
        }
        match cached_sha256(game_dir, &rel_norm, cache).await {
            Some(local) if local.eq_ignore_ascii_case(&meta.sha256) => {}
            _ => {
                plan.to_download.push(rel.clone());
                plan.download_bytes += meta.size;
            }
        }
    }

    // 2. Устаревшие файлы в управляемых папках / Stale files in managed dirs
    let expected: HashSet<String> = index.files.keys().map(|k| normalize_path(k)).collect();
    for dir in &index.managed_dirs {
        if is_protected(dir) {
            continue;
        }
        let root = game_dir.join(dir);
        if !root.is_dir() {
            continue;
        }
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.is_file() {
                    let rel = match p.strip_prefix(game_dir) {
                        Ok(r) => normalize_path(&r.to_string_lossy()),
                        Err(_) => continue,
                    };
                    if rel.ends_with(".tmp") || is_protected(&rel) {
                        if rel.ends_with(".tmp") {
                            plan.to_delete.push(p);
                        }
                        continue;
                    }
                    // Пользовательские настройки не считаются "устаревшими" никогда:
                    // игрок мог создать собственный профиль/конфиг, которого нет на сервере.
                    // User preferences are never treated as "stale": the player may have
                    // created their own profile/config that does not exist on the server.
                    if is_user_owned(&rel, &index.user_owned) {
                        continue;
                    }
                    if !expected.contains(&rel) {
                        plan.to_delete.push(p);
                    }
                }
            }
        }
    }

    // 3. Архивы: сверка маркеров / Archives: marker comparison
    let markers = load_archive_markers(game_dir).await;
    for (name, meta) in &index.archives {
        let up_to_date = markers
            .get(name)
            .map(|h| h.eq_ignore_ascii_case(&meta.sha256))
            .unwrap_or(false);
        if !up_to_date {
            plan.archives_to_fetch.push(name.clone());
            plan.download_bytes += meta.size;
        }
    }

    plan
}

// =============================================================================
// Главная функция синхронизации V3 / Main V3 synchronization function
// =============================================================================

const STALE_REMOVE_ATTEMPTS: usize = 3;
const STALE_RETRY_DELAY_MS: u64 = 400;

async fn remove_stale_file(path: &Path) -> bool {
    for attempt in 0..STALE_REMOVE_ATTEMPTS {
        let outcome = if path.is_dir() {
            fs::remove_dir_all(path).await
        } else {
            fs::remove_file(path).await
        };
        match outcome {
            Ok(()) => return true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return true,
            Err(e) => {
                tracing::debug!(
                    "[Sync] Попытка {} удалить {:?} не удалась: {}",
                    attempt + 1,
                    path.file_name().unwrap_or_default(),
                    e
                );
                if attempt + 1 < STALE_REMOVE_ATTEMPTS {
                    tokio::time::sleep(std::time::Duration::from_millis(STALE_RETRY_DELAY_MS))
                        .await;
                }
            }
        }
    }
    move_aside_for_next_launch(path).await
}

async fn move_aside_for_next_launch(path: &Path) -> bool {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("stale");
    let parked = path.with_file_name(format!("{}.{}.tmp", name, stamp));
    match fs::rename(path, &parked).await {
        Ok(()) => {
            tracing::info!("[Sync] {} занят, отложен до следующего запуска", name);
            true
        }
        Err(_) => false,
    }
}

pub async fn sync_v3<R: tauri::Runtime>(
    game_dir: &Path,
    index: &IndexV3,
    app: &AppHandle<R>,
) -> Result<(), String> {
    fs::create_dir_all(game_dir)
        .await
        .map_err(|e| format!("mkdir game_dir: {}", e))?;

    emit_launch(app, crate::launcher::tuning::text("launch.sync_compare", "Сверка файлов с сервером..."), 56);

    let cache = tokio::sync::Mutex::new(HashCache::load(game_dir).await);
    let plan = build_sync_plan(game_dir, index, &cache).await;

    tracing::info!(
        "V3 delta-sync: {} скачать, {} удалить, {} архивов, {:.1} MB",
        plan.to_download.len(),
        plan.to_delete.len(),
        plan.archives_to_fetch.len(),
        plan.download_bytes as f64 / 1024.0 / 1024.0
    );

    let client = Arc::new(crate::utils::fetchmanifest::build_download_client()?);
    let progress = Arc::new(DownloadProgress::new(app.clone(), plan.download_bytes));

    // Фаза 1: архивы (последовательно, они большие) / Phase 1: archives (sequential, they are big)
    let mut markers = load_archive_markers(game_dir).await;
    for name in &plan.archives_to_fetch {
        let meta = &index.archives[name];
        let url = format!("{}{}", index.base_url, name);
        let short = name.rsplit('/').next().unwrap_or(name);
        {
            *progress.status_text.lock().await = format!("Загрузка архива {}", short);
        }
        progress.set_current_file(short).await;
        progress.emit_status(&format!("Загрузка архива {}", short));

        let local_zip = game_dir.join(format!(".dl_{}", short));
        download_atomic(&client, &url, &local_zip, &meta.sha256, Some(&progress)).await?;

        let extract_dir = if meta.extract_to.is_empty() {
            game_dir.to_path_buf()
        } else {
            game_dir.join(normalize_path(&meta.extract_to))
        };
        progress.emit_status(&format!("Распаковка {}", short));
        let zip_clone = local_zip.clone();
        let dir_clone = extract_dir.clone();
        tokio::task::spawn_blocking(move || extract_zip(&zip_clone, &dir_clone))
            .await
            .map_err(|e| format!("Spawn распаковки: {}", e))??;
        let _ = fs::remove_file(&local_zip).await;

        markers.insert(name.clone(), meta.sha256.clone());
        save_archive_markers(game_dir, &markers).await;
    }

    // Фаза 2: файлы (параллельно, 8 потоков) / Phase 2: files (parallel, 8 workers)
    {
        *progress.status_text.lock().await = "Загрузка файлов...".to_string();
    }
    let sem = Arc::new(Semaphore::new(crate::launcher::tuning::sync().parallel));
    let tasks: Vec<_> = plan
        .to_download
        .iter()
        .map(|rel| {
            let client = Arc::clone(&client);
            let sem = Arc::clone(&sem);
            let progress = Arc::clone(&progress);
            let game_dir = game_dir.to_path_buf();
            let rel = rel.clone();
            let meta = index.files[&rel].clone();
            let url = format!("{}{}", index.base_url, rel);
            async move {
                let _permit = sem.acquire().await.map_err(|e| e.to_string())?;
                let short = rel.rsplit('/').next().unwrap_or(&rel).to_string();
                progress.set_current_file(&short).await;
                let dest = game_dir.join(normalize_path(&rel));
                download_atomic(&client, &url, &dest, &meta.sha256, Some(&progress))
                    .await
                    .map_err(|e| format!("{}: {}", rel, e))
            }
        })
        .collect();

    for result in join_all(tasks).await {
        result?;
    }

    // Фаза 3: бесшумное очищение устаревших файлов с блокировкой запуска при залоченном моде
    // Phase 3: silent cleanup of stale files with launch block on locked mod files
    if !plan.to_delete.is_empty() {
        progress.emit_status("Очистка устаревших файлов...");
        for p in &plan.to_delete {
            if remove_stale_file(p).await {
                continue;
            }
            if p.to_string_lossy().replace('\\', "/").contains("/mods/") {
                let file_name = p.file_name().and_then(|n| n.to_str()).unwrap_or("мод");
                tracing::warn!("[Sync] Устаревший мод занят и не удаляется: {}", file_name);
                return Err(format!(
                    "Файл сборки {} занят другой программой и не может быть обновлён. \
                     Закройте игру, лаунчер-обновлятор или антивирусную проверку и \
                     повторите запуск.",
                    file_name
                ));
            }
        }
    }


    cache.lock().await.save(game_dir).await;

    Ok(())
}

#[derive(Serialize, Debug, Default)]
pub struct IntegrityReport {
    pub checked: usize,
    pub restored: Vec<String>,
    pub removed: Vec<String>,
    pub archives: Vec<String>,
    pub java_reinstall: bool,
}

pub async fn verify_and_repair<R: tauri::Runtime>(
    game_dir: &Path,
    index: &IndexV3,
    app: &AppHandle<R>,
) -> Result<IntegrityReport, String> {
    emit_launch(app, crate::launcher::tuning::text("launch.verify_hashes", "Пересчёт контрольных сумм всех файлов сборки..."), 20);

    let mut markers = load_archive_markers(game_dir).await;
    let mut archive_dir_missing = Vec::new();
    for (name, meta) in &index.archives {
        let target = if meta.extract_to.is_empty() {
            game_dir.to_path_buf()
        } else {
            game_dir.join(normalize_path(&meta.extract_to))
        };
        let empty = std::fs::read_dir(&target).map(|mut d| d.next().is_none()).unwrap_or(true);
        if empty && markers.remove(name).is_some() {
            archive_dir_missing.push(name.clone());
        }
    }
    if !archive_dir_missing.is_empty() {
        save_archive_markers(game_dir, &markers).await;
    }

    let fresh = tokio::sync::Mutex::new(HashCache::default());
    let plan = build_sync_plan(game_dir, index, &fresh).await;
    fresh.lock().await.save(game_dir).await;

    let mut report = IntegrityReport {
        checked: index.files.len(),
        restored: plan.to_download.clone(),
        removed: plan
            .to_delete
            .iter()
            .filter_map(|p| p.strip_prefix(game_dir).ok())
            .map(|p| normalize_path(&p.to_string_lossy()))
            .collect(),
        archives: plan.archives_to_fetch.clone(),
        java_reinstall: false,
    };

    if !plan.to_download.is_empty() || !plan.to_delete.is_empty() || !plan.archives_to_fetch.is_empty() {
        sync_v3(game_dir, index, app).await?;
    }

    let jre_dir = game_dir.join("runtime").join(crate::launcher::tuning::java().dir_name);
    if jre_dir.exists() && !crate::java::download::validate_jre(&jre_dir) {
        let _ = std::fs::remove_dir_all(&jre_dir);
        report.java_reinstall = true;
    }

    emit_launch(app, crate::launcher::tuning::text("launch.verify_libraries", "Проверка ванильных библиотек..."), 95);
    download_missing_vanilla_libraries(game_dir, app)
        .await
        .map_err(|e| format!("библиотеки не докачаны: {}", e))?;

    Ok(report)
}

// =============================================================================
// Проверка целостности модов (античит) / Mod integrity verification (anti-cheat)
// =============================================================================

pub async fn verify_mods_integrity(game_dir: &Path, index: &IndexV3) -> bool {
    let mut tasks = Vec::new();
    for (rel, meta) in &index.files {
        if rel.starts_with("mods/") && !meta.sha256.is_empty() {
            let dest = game_dir.join(normalize_path(rel));
            let expected = meta.sha256.clone();
            tasks.push(tokio::task::spawn(async move {
                match compute_sha256(&dest).await {
                    Ok(actual) => actual.eq_ignore_ascii_case(&expected),
                    Err(_) => false,
                }
            }));
        }
    }
    for result in join_all(tasks).await {
        match result {
            Ok(true) => {}
            _ => return false,
        }
    }
    true
}

// =============================================================================
// Ванильные библиотеки Mojang / Mojang vanilla libraries
// =============================================================================

pub async fn download_missing_vanilla_libraries<R: tauri::Runtime>(
    game_dir: &Path,
    app: &AppHandle<R>,
) -> anyhow::Result<()> {
    let vanilla_path = game_dir.join("versions").join("1.21.1").join("1.21.1.json");
    if !vanilla_path.exists() {
        return Ok(());
    }

    let vanilla_str = tokio::fs::read_to_string(&vanilla_path).await?;
    let vanilla: serde_json::Value = serde_json::from_str(&vanilla_str)?;

    let library_dir = game_dir.join("libraries");
    let client = reqwest::Client::new();

    if let Some(libs) = vanilla["libraries"].as_array() {
        for lib in libs {
            if let Some(artifact) = lib["downloads"]["artifact"].as_object() {
                if let (Some(path_str), Some(url)) = (artifact["path"].as_str(), artifact["url"].as_str()) {
                    let path = library_dir.join(path_str);
                    if !path.exists() {
                        crate::emit_launch(
                            app,
                            &format!(
                                "Скачивание библиотеки: {}",
                                path_str.split('/').last().unwrap_or("library")
                            ),
                            60,
                        );
                        if let Some(parent) = path.parent() {
                            tokio::fs::create_dir_all(parent).await?;
                        }
                        let mut resp = client.get(url).send().await?.error_for_status()?;
                        let mut file = tokio::fs::File::create(&path).await?;
                        while let Some(chunk) = resp.chunk().await? {
                            file.write_all(&chunk).await?;
                        }
                    }
                }
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod cleanup_tests {
    use super::*;

    #[tokio::test]
    async fn missing_file_counts_as_removed() {
        let dir = std::env::temp_dir().join(format!("nb_stale_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let ghost = dir.join("never_existed.jar");

        assert!(remove_stale_file(&ghost).await);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn existing_file_is_removed() {
        let dir = std::env::temp_dir().join(format!("nb_stale_ok_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let victim = dir.join("old_mod.jar");
        std::fs::write(&victim, b"stale").unwrap();

        assert!(remove_stale_file(&victim).await);
        assert!(!victim.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Сценарий: устаревшим оказался целый каталог, а не файл.
    #[tokio::test]
    async fn stale_directory_is_removed() {
        let dir = std::env::temp_dir().join(format!("nb_stale_dir_{}", std::process::id()));
        let doomed = dir.join("old_pack");
        std::fs::create_dir_all(doomed.join("assets")).unwrap();
        std::fs::write(doomed.join("assets/pack.mcmeta"), b"{}").unwrap();

        assert!(remove_stale_file(&doomed).await);
        assert!(!doomed.exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Сценарий: отложенный файл должен убраться сам на следующем запуске:
    /// иначе `.tmp` копились бы в mods/ вечно.
    #[tokio::test]
    async fn parked_file_is_planned_for_deletion_next_time() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path();
        std::fs::create_dir_all(game.join("mods")).unwrap();
        let parked = game.join("mods/aero_cam_sync-1.3.4.jar.1770000000.tmp");
        std::fs::write(&parked, "занятый мод".as_bytes()).unwrap();

        let index: IndexV3 = serde_json::from_value(serde_json::json!({
            "base_url": "https://example.invalid/",
            "managed_dirs": ["mods"],
            "files": {}
        }))
        .unwrap();

        let cache = tokio::sync::Mutex::new(HashCache::load(game).await);
        let plan = build_sync_plan(game, &index, &cache).await;

        assert!(
            plan.to_delete.iter().any(|p| p == &parked),
            "отложенный файл не попал в план очистки"
        );
    }

    #[tokio::test]
    async fn parked_file_is_renamed_to_tmp() {
        let dir = std::env::temp_dir().join(format!("nb_park_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let busy = dir.join("busy_mod.jar");
        std::fs::write(&busy, b"busy").unwrap();

        assert!(move_aside_for_next_launch(&busy).await);
        assert!(!busy.exists());

        let parked: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        assert!(parked.iter().any(|n| n.starts_with("busy_mod.jar.") && n.ends_with(".tmp")));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
