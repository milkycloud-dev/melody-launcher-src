// =============================================================================
// Модуль синхронизации файлов / File Synchronization Module
// =============================================================================
//
// Отвечает за скачивание и проверку файлов клиента Minecraft:
// Responsible for downloading and verifying Minecraft client files:
//   - Архивы (моды, шейдеры, ресурспаки) / Archives (mods, shaders, resource packs)
//   - Отдельные файлы (конфиги, библиотеки, ассеты) / Individual files (configs, libs, assets)
//   - Ванильные библиотеки из манифеста Mojang / Vanilla libraries from Mojang manifest
//
// Хэширование:
// Hashing:
//   - Кастомные файлы (моды, конфиги, архивы): BLAKE3 с префиксом "b3:"
//     Custom files (mods, configs, archives): BLAKE3 with "b3:" prefix
//   - Ванильные файлы (libraries/, assets/): SHA-1 (стандарт Mojang)
//     Vanilla files (libraries/, assets/): SHA-1 (Mojang standard)
//
// Скачивание:
// Downloading:
//   - Многопоточное с семафорами (2 архива / 8 файлов одновременно)
//     Multi-threaded with semaphores (2 archives / 8 files simultaneously)
//   - Прогресс-бар с ETA и скоростью / Progress bar with ETA and speed
//   - Поддержка fallback-серверов / Fallback server support
// =============================================================================

use crate::emit_launch;
use futures::future::join_all;
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::AppHandle;
use tokio::fs;
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

// =============================================================================
// Прогресс загрузки / Download Progress
// =============================================================================

/// Потокобезопасная структура для отслеживания прогресса загрузки.
/// Thread-safe structure for tracking download progress.
/// Разделяется между всеми задачами загрузки через Arc.
/// Shared between all download tasks via Arc.
pub struct DownloadProgress {
    /// Общий размер всех файлов в байтах / Total size of all files in bytes
    pub total_bytes: u64,
    /// Сколько байт уже скачано (атомарный счётчик) / Bytes downloaded so far (atomic counter)
    pub downloaded_bytes: AtomicU64,
    /// Время начала загрузки / Download start time
    pub start_time: Instant,
    /// Время последнего emit-события (для throttling) / Last emit time (for throttling)
    pub last_emit: tokio::sync::Mutex<Instant>,
    /// Текущий текстовый статус / Current status text
    pub status_text: tokio::sync::Mutex<String>,
    /// Handle приложения для отправки событий / App handle for emitting events
    pub app: AppHandle,
}

impl DownloadProgress {
    /// Обновить прогресс: добавить chunk_len байт и (возможно) отправить событие.
    /// Update progress: add chunk_len bytes and (possibly) emit an event.
    /// Событие отправляется не чаще чем раз в 200мс для экономии ресурсов.
    /// Events are emitted no more than once per 200ms to save resources.
    pub fn update(&self, chunk_len: u64) {
        let dl = self.downloaded_bytes.fetch_add(chunk_len, Ordering::Relaxed) + chunk_len;

        if let Ok(mut last) = self.last_emit.try_lock() {
            let now = Instant::now();
            // Throttling: не чаще 200мс / Throttle: no more than 200ms
            if now.duration_since(*last).as_millis() > 200 {
                *last = now;
                let elapsed = now.duration_since(self.start_time).as_secs_f64();
                let speed = if elapsed > 0.0 { (dl as f64 / 1024.0 / 1024.0) / elapsed } else { 0.0 };
                let dl_mb = dl as f64 / 1024.0 / 1024.0;
                let total_mb = self.total_bytes as f64 / 1024.0 / 1024.0;
                let remaining_mb = total_mb - dl_mb;
                let eta = if speed > 0.0 { (remaining_mb / speed) as u64 } else { 0 };

                let pct = if self.total_bytes > 0 {
                    (dl as f64 / self.total_bytes as f64 * 100.0) as u8
                } else {
                    0
                };

                let status = if let Ok(guard) = self.status_text.try_lock() {
                    guard.clone()
                } else {
                    "Проверка архивов...".to_string()
                };

                crate::emit_launch_ext(
                    &self.app,
                    &status,
                    pct.clamp(0, 100),
                    speed,
                    eta,
                    dl_mb,
                    total_mb,
                );
            }
        }
    }

    /// Отправить событие статуса без обновления скорости.
    /// Emit a status event without updating speed.
    pub fn emit_status(&self, status: &str) {
        let dl = self.downloaded_bytes.load(Ordering::Relaxed);
        let dl_mb = dl as f64 / 1024.0 / 1024.0;
        let total_mb = self.total_bytes as f64 / 1024.0 / 1024.0;
        let pct = if self.total_bytes > 0 {
            (dl as f64 / self.total_bytes as f64 * 100.0) as u8
        } else {
            0
        };

        crate::emit_launch_ext(
            &self.app,
            status,
            pct.clamp(0, 100),
            0.0,
            0,
            dl_mb,
            total_mb,
        );
    }
}

// =============================================================================
// Структуры индекс-манифеста / Index Manifest Structures
// =============================================================================

/// Единый манифест V2.1: и метаданные (Java, версии, обновления), и списки файлов.
///
/// Раньше это было два файла: `manifest.json` (метаданные + `index_urls`) и
/// `index.json` (архивы + файлы). В V2.1 всё объединено в один зашифрованный файл
/// `/cloud/manifest.json`. Метаданные помечены `Option`, чтобы структура оставалась
/// совместимой со старым `index.json`, если вдруг встретится.
///
/// Unified V2.1 manifest: both metadata (Java, versions, updates) and file listings.
///
/// Previously this was two files: `manifest.json` (metadata + `index_urls`) and
/// `index.json` (archives + files). In V2.1 everything is merged into a single
/// encrypted file `/cloud/manifest.json`. Metadata fields are `Option` so the struct
/// stays compatible with the old `index.json` if one is ever encountered.
#[derive(Deserialize, Debug, Clone)]
pub struct IndexManifest {
    /// Архивы (ZIP-файлы с модами, шейдерами, etc.)
    /// Archives (ZIP files with mods, shaders, etc.)
    #[serde(default)]
    pub archives: HashMap<String, ArchiveEntry>,

    /// Отдельные файлы (конфиги, библиотеки, ассеты)
    /// Individual files (configs, libraries, assets)
    #[serde(default)]
    pub files: HashMap<String, FileEntry>,

    // --- Метаданные (перенесены из старого manifest.json) / Metadata (moved from the old manifest.json) ---
    /// Требуемая версия Java (например, "21") / Required Java version (e.g. "21")
    #[serde(default)]
    pub java_version: Option<String>,
    /// Ссылки и хэш Java для Windows / Java links and hash for Windows
    #[serde(default)]
    pub java_windows: Option<crate::utils::fetchmanifest::JavaManifest>,
    /// Ссылки и хэш Java для Linux / Java links and hash for Linux
    #[serde(default)]
    pub java_linux: Option<crate::utils::fetchmanifest::JavaManifest>,
    /// Версия Minecraft (например, "1.21.1") / Minecraft version (e.g. "1.21.1")
    #[serde(default)]
    pub minecraft_version: Option<String>,
    /// Актуальная версия лаунчера / Current launcher version
    #[serde(default)]
    pub launcher_version: Option<String>,
    /// Резервные ссылки (Java, библиотеки, ассеты) / Fallback links (Java, libraries, assets)
    #[serde(default)]
    pub fallbacks: Option<crate::utils::fetchmanifest::Fallbacks>,
}

/// Запись архива в индекс-манифесте.
/// Archive entry in the index manifest.
#[derive(Deserialize, Debug, Clone)]
pub struct ArchiveEntry {
    /// Хэш архива (BLAKE3 с "b3:" или SHA-256) / Archive hash (BLAKE3 with "b3:" or SHA-256)
    pub hash: String,
    /// Размер архива в байтах / Archive size in bytes
    pub size: u64,
    /// URL для скачивания / Download URL
    pub url: String,
    /// Куда распаковывать (относительно game_dir) / Where to extract (relative to game_dir)
    #[serde(default)]
    pub extract_to: String,
    /// Ожидаемый размер распакованных данных / Expected size of extracted data
    pub dir_size: Option<u64>,
    /// Список файлов/папок внутри архива / List of files/folders inside the archive
    #[serde(default)]
    pub items: Vec<String>,
}

/// Запись файла в индекс-манифесте.
/// File entry in the index manifest.
#[derive(Deserialize, Debug, Clone)]
pub struct FileEntry {
    /// Хэш файла (BLAKE3 "b3:", SHA-1 40 hex, или SHA-256 64 hex)
    /// File hash (BLAKE3 "b3:", SHA-1 40 hex, or SHA-256 64 hex)
    pub hash: String,
    /// Размер файла в байтах / File size in bytes
    pub size: u64,
    /// URL для скачивания / Download URL
    pub url: String,
}

// =============================================================================
// Вспомогательные функции / Utility Functions
// =============================================================================

/// Нормализация пути: замена обратных слешей на прямые.
/// Path normalization: replace backslashes with forward slashes.
fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
}

/// Подсчёт суммарного размера файлов по списку items.
/// Calculate total size of files by items list.
/// Используется для проверки необходимости обновления архива.
/// Used to check if an archive needs updating.
async fn dir_items_size(base: &Path, items: &[String]) -> u64 {
    let base = base.to_path_buf();
    let items = items.to_vec();
    tokio::task::spawn_blocking(move || {
        let mut total = 0u64;
        for item in &items {
            let p = base.join(normalize_path(item));
            if p.is_file() {
                total += std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            } else if p.is_dir() {
                let mut stack = vec![p];
                while let Some(dir) = stack.pop() {
                    let Ok(rd) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    for e in rd.flatten() {
                        let cp = e.path();
                        if cp.is_dir() {
                            stack.push(cp);
                        } else {
                            total += e.metadata().map(|m| m.len()).unwrap_or(0);
                        }
                    }
                }
            }
        }
        total
    })
    .await
    .unwrap_or(0)
}

// =============================================================================
// Скачивание файлов / File Downloading
// =============================================================================

/// Скачать файл по URL с поддержкой fallback-источника.
/// Download a file from URL with fallback source support.
/// Если основной URL недоступен и есть fallback_url — пробуем его.
/// If the primary URL is unavailable and a fallback_url exists — try it.
async fn download_file(client: &Client, url: &str, fallback_url: Option<&str>, dest: &Path, progress: Option<Arc<DownloadProgress>>) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }

    let mut current_url = url.to_string();
    let mut resp = client.get(&current_url).send().await;

    // Если основной URL не сработал — пробуем fallback
    // If primary URL failed — try fallback
    if resp.is_err() || resp.as_ref().unwrap().status() != StatusCode::OK {
        if let Some(fallback) = fallback_url {
            tracing::warn!("Не удалось скачать {}. Пробуем резервный источник: {}", current_url, fallback);
            if let Some(ref p) = progress {
                p.emit_status(&format!("Используется резервный источник для файла..."));
            }
            current_url = fallback.to_string();
            resp = client.get(&current_url).send().await;
        }
    }

    let resp = resp.map_err(|e| format!("GET {}: {}", current_url, e))?;

    if resp.status() != StatusCode::OK {
        return Err(format!("HTTP {} для {}", resp.status(), current_url));
    }

    let mut f = fs::File::create(dest)
        .await
        .map_err(|e| format!("Создание файла {}: {}", dest.display(), e))?;

    use futures::StreamExt;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| format!("Чтение чанка {}: {}", url, e))?;
        f.write_all(&chunk)
            .await
            .map_err(|e| format!("Запись {}: {}", dest.display(), e))?;

        if let Some(ref p) = progress {
            p.update(chunk.len() as u64);
        }
    }

    f.flush()
        .await
        .map_err(|e| format!("Flush {}: {}", dest.display(), e))?;

    Ok(())
}

// =============================================================================
// Распаковка архивов / Archive Extraction
// =============================================================================

/// Распаковать ZIP-архив в указанную директорию.
/// Extract a ZIP archive to the specified directory.
fn extract_zip(archive_path: &Path, dest_dir: &Path) -> Result<(), String> {
    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("Открытие архива {}: {}", archive_path.display(), e))?;

    let mut zip = zip::ZipArchive::new(file)
        .map_err(|e| format!("Чтение zip {}: {}", archive_path.display(), e))?;

    for i in 0..zip.len() {
        let mut entry = zip
            .by_index(i)
            .map_err(|e| format!("Запись #{}: {}", i, e))?;

        let rel = normalize_path(entry.name());
        // Защита от path traversal (zip-slip)
        // Protection against path traversal (zip-slip)
        if rel.contains("..") {
            continue;
        }

        let out = dest_dir.join(&rel);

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
// Обработка архивов / Archive Processing
// =============================================================================

/// Обработать один архив: проверить необходимость обновления, скачать, проверить хэш, распаковать.
/// Process one archive: check if update needed, download, verify hash, extract.
async fn process_archive(
    client: Arc<Client>,
    game_dir: PathBuf,
    name: String,
    entry: ArchiveEntry,
    dl_sem: Arc<Semaphore>,
    progress: Arc<DownloadProgress>,
) -> Result<(), String> {
    let extract_dir = if entry.extract_to.is_empty() {
        game_dir.clone()
    } else {
        game_dir.join(normalize_path(&entry.extract_to))
    };

    // Шейдеры и ресурспаки — проверяем только наличие, не пересчитываем размер.
    // Shaders and resource packs — check existence only, don't recalculate size.
    // Это позволяет пользователю добавлять свои ресурспаки без конфликтов.
    // This allows users to add their own resource packs without conflicts.
    let is_preserve = name == "shaderpacks.zip" || name == "resourcepacks.zip";

    let needs_update = if is_preserve {
        !entry
            .items
            .iter()
            .all(|item| extract_dir.join(normalize_path(item)).exists())
    } else {
        match entry.dir_size {
            Some(expected) => {
                let actual = dir_items_size(&extract_dir, &entry.items).await;
                actual < expected
            }
            None => !entry
                .items
                .iter()
                .all(|item| extract_dir.join(normalize_path(item)).exists()),
        }
    };

    if !needs_update {
        progress.update(entry.size);
        return Ok(());
    }

    let _permit = dl_sem.acquire().await.map_err(|e| e.to_string())?;

    let tmp = game_dir.join(format!(".tmp_{}", name));

    if let Err(e) = download_file(&client, &entry.url, None, &tmp, Some(Arc::clone(&progress))).await {
        return Err(e);
    }

    // Проверка хэша скачанного архива (BLAKE3 или SHA-256)
    // Verify downloaded archive hash (BLAKE3 or SHA-256)
    let valid = crate::utils::hash::verify_hash(tmp.to_str().unwrap_or(""), &entry.hash)
        .await
        .unwrap_or(false);

    if !valid {
        let _ = fs::remove_file(&tmp).await;
        return Err(format!("Хэш архива {} не совпал", name));
    }

    fs::create_dir_all(&extract_dir)
        .await
        .map_err(|e| format!("mkdir {}: {}", extract_dir.display(), e))?;

    let tmp2 = tmp.clone();
    let ed2 = extract_dir.clone();
    tokio::task::spawn_blocking(move || extract_zip(&tmp2, &ed2))
        .await
        .map_err(|e| format!("Spawn распаковки: {}", e))??;

    let _ = fs::remove_file(&tmp).await;
    Ok(())
}

// =============================================================================
// Обработка файлов / File Processing
// =============================================================================

/// Обработать один файл: проверить хэш, скачать если нужно.
/// Process one file: verify hash, download if needed.
async fn process_file(
    client: Arc<Client>,
    game_dir: PathBuf,
    rel_path: String,
    entry: FileEntry,
    dl_sem: Arc<Semaphore>,
    progress: Arc<DownloadProgress>,
    fallbacks: Option<&crate::utils::fetchmanifest::Fallbacks>,
) -> Result<(), String> {
    let dest = game_dir.join(normalize_path(&rel_path));

    // options.txt — пользовательский файл, не перезаписываем если существует
    // options.txt — user file, don't overwrite if exists
    let is_options = rel_path == "options.txt";

    if dest.exists() {
        if is_options {
            progress.update(entry.size);
            return Ok(());
        }

        // Проверяем хэш существующего файла
        // Verify hash of existing file
        let ok = crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &entry.hash)
            .await
            .unwrap_or(false);
        if ok {
            progress.update(entry.size);
            return Ok(());
        } else {
            // Хэш не совпал — удаляем и перескачиваем
            // Hash mismatch — delete and redownload
            let _ = fs::remove_file(&dest).await;
        }
    }

    let _permit = dl_sem.acquire().await.map_err(|e| e.to_string())?;

    // Формируем fallback-URL для ванильных файлов Minecraft
    // Build fallback URL for vanilla Minecraft files
    let fallback_url = if rel_path.starts_with("libraries/") {
        // Ванильные библиотеки → Mojang/Maven зеркало
        // Vanilla libraries → Mojang/Maven mirror
        let base = fallbacks
            .and_then(|f| f.libraries_base_url.as_deref())
            .unwrap_or("https://libraries.minecraft.net/");
        Some(format!("{}{}", base, &rel_path["libraries/".len()..]))
    } else if rel_path.starts_with("assets/objects/") {
        // Ванильные ассеты → Mojang CDN
        // Vanilla assets → Mojang CDN
        let base = fallbacks
            .and_then(|f| f.assets_base_url.as_deref())
            .unwrap_or("https://resources.download.minecraft.net/");
        Some(format!("{}{}", base, &rel_path["assets/objects/".len()..]))
    } else {
        None
    };

    if let Err(e) = download_file(&client, &entry.url, fallback_url.as_deref(), &dest, Some(Arc::clone(&progress))).await {
        return Err(e);
    }

    // Проверка хэша после скачивания
    // Verify hash after download
    if !entry.hash.is_empty() {
        let ok = crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &entry.hash)
            .await
            .unwrap_or(false);
        if !ok {
            let _ = fs::remove_file(&dest).await;
            return Err(format!("Хэш файла {} не совпал после загрузки", rel_path));
        }
    }

    Ok(())
}
// =============================================================================
// Очистка старых/лишних файлов / Cleanup old/extra files
// =============================================================================

/// Удалить файлы из папки `mods`, которых нет в `index.json`.
/// Delete files from `mods` folder that are not present in `index.json`.
async fn cleanup_obsolete_mods(game_dir: &Path, manifest: &IndexManifest, progress: Arc<DownloadProgress>) {
    let mods_dir = game_dir.join("mods");
    if !mods_dir.exists() {
        return;
    }

    // Собираем все пути ожидаемых модов из манифеста
    // Collect all expected mod paths from the manifest
    let mut expected_mods = std::collections::HashSet::new();
    for rel_path in manifest.files.keys() {
        if rel_path.starts_with("mods/") {
            expected_mods.insert(game_dir.join(normalize_path(rel_path)));
        }
    }

    // Сканируем папку mods/ и удаляем всё, чего нет в expected_mods
    // Scan mods/ folder and delete everything not in expected_mods
    let mut stack = vec![mods_dir];
    while let Some(dir) = stack.pop() {
        if let Ok(mut entries) = tokio::fs::read_dir(&dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let p = entry.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.is_file() && p.extension().map_or(false, |ext| ext == "jar") {
                    if !expected_mods.contains(&p) {
                        progress.emit_status(&format!("Удаление старого мода: {}", p.file_name().unwrap_or_default().to_string_lossy()));
                        let _ = tokio::fs::remove_file(&p).await;
                    }
                }
            }
        }
    }
}

// =============================================================================
// Главная функция синхронизации / Main Synchronization Function
// =============================================================================

/// Синхронизировать все файлы клиента: архивы и отдельные файлы.
/// Synchronize all client files: archives and individual files.
/// Запускает многопоточную загрузку с ограничением параллелизма.
/// Launches multi-threaded download with concurrency limits.
pub async fn sync_and_download_game(
    game_dir: &Path,
    manifest: &IndexManifest,
    app: &AppHandle,
    _config: &crate::launcher::config::UserConfig,
    fallbacks: Option<&crate::utils::fetchmanifest::Fallbacks>,
) -> Result<(), String> {
    let client = Arc::new(crate::utils::fetchmanifest::build_download_client()?);

    fs::create_dir_all(game_dir)
        .await
        .map_err(|e| format!("mkdir game_dir: {}", e))?;

    // Семафоры для ограничения параллельных загрузок
    // Semaphores to limit concurrent downloads
    let archive_sem = Arc::new(Semaphore::new(2));  // Макс 2 архива одновременно
    let file_sem = Arc::new(Semaphore::new(8));      // Макс 8 файлов одновременно

    // Подсчёт общего объёма для прогресс-бара
    // Calculate total size for progress bar
    let total_bytes: u64 = manifest.archives.values().map(|a| a.size).sum::<u64>() +
                           manifest.files.values().map(|f| f.size).sum::<u64>();

    let progress = Arc::new(DownloadProgress {
        total_bytes,
        downloaded_bytes: AtomicU64::new(0),
        start_time: Instant::now(),
        last_emit: tokio::sync::Mutex::new(Instant::now()),
        status_text: tokio::sync::Mutex::new("Проверка архивов...".to_string()),
        app: app.clone(),
    });

    emit_launch(app, "Проверка архивов...", 56);

    // Фаза 1: Обработка архивов (моды, шейдеры, ресурспаки)
    // Phase 1: Process archives (mods, shaders, resource packs)
    let archive_tasks: Vec<_> = manifest
        .archives
        .iter()
        .map(|(name, entry)| {
            process_archive(
                Arc::clone(&client),
                game_dir.to_path_buf(),
                name.clone(),
                entry.clone(),
                Arc::clone(&archive_sem),
                Arc::clone(&progress),
            )
        })
        .collect();

    for result in join_all(archive_tasks).await {
        result?;
    }

    // Фаза 2: Обработка отдельных файлов (конфиги, библиотеки, ассеты)
    // Phase 2: Process individual files (configs, libraries, assets)
    let file_tasks: Vec<_> = manifest.files
        .iter()
        .map(|(rel, entry)| {
            process_file(
                Arc::clone(&client),
                game_dir.to_path_buf(),
                rel.clone(),
                entry.clone(),
                Arc::clone(&file_sem),
                Arc::clone(&progress),
                fallbacks,
            )
        })
        .collect();

    for result in join_all(file_tasks).await {
        result?;
    }

    // Фаза 3: Очистка старых/лишних модов
    // Phase 3: Cleanup old/obsolete mods
    progress.emit_status("Очистка старых модов...");
    cleanup_obsolete_mods(game_dir, manifest, progress.clone()).await;

    Ok(())
}

// =============================================================================
// Проверка целостности модов (античит) / Mod Integrity Verification (Anti-cheat)
// =============================================================================

/// Проверить целостность файлов модов во время игры.
/// Verify mod file integrity while the game is running.
/// Вызывается каждые 60 секунд из фоновой задачи в main.rs.
/// Called every 60 seconds from the background task in main.rs.
/// Возвращает false если хотя бы один мод был изменён.
/// Returns false if any mod was modified.
pub async fn verify_mods_integrity(game_dir: &Path, manifest: &IndexManifest) -> bool {
    let mut tasks = Vec::new();

    for (rel, entry) in &manifest.files {
        if rel.starts_with("mods/") && !entry.hash.is_empty() {
            let dest = game_dir.join(crate::minecraft::sync::normalize_path(rel));
            let hash = entry.hash.clone();
            tasks.push(tokio::task::spawn(async move {
                if !dest.exists() {
                    return false;
                }
                crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &hash).await.unwrap_or(false)
            }));
        }
    }

    for result in join_all(tasks).await {
        if let Ok(valid) = result {
            if !valid {
                return false; // Обнаружен изменённый мод / Tampered mod detected
            }
        } else {
            return false; // Ошибка задачи / Task error
        }
    }
    true // Все моды целы / All mods intact
}

// =============================================================================
// Скачивание ванильных библиотек / Vanilla Library Download
// =============================================================================

/// Скачать недостающие ванильные библиотеки из манифеста Minecraft 1.21.1.
/// Download missing vanilla libraries from the Minecraft 1.21.1 manifest.
/// Хэши ванильных файлов — SHA-1 (стандарт Mojang).
/// Vanilla file hashes are SHA-1 (Mojang standard).
pub async fn download_missing_vanilla_libraries(game_dir: &Path, app: &AppHandle) -> anyhow::Result<()> {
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
                        crate::emit_launch(app, &format!("Скачивание библиотеки: {}", path_str.split('/').last().unwrap_or("library")), 60);
                        if let Some(parent) = path.parent() {
                            tokio::fs::create_dir_all(parent).await?;
                        }

                        // Скачиваем библиотеку из Mojang CDN
                        // Download library from Mojang CDN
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
