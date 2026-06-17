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

pub struct DownloadProgress {
    pub total_bytes: u64,
    pub downloaded_bytes: AtomicU64,
    pub start_time: Instant,
    pub last_emit: tokio::sync::Mutex<Instant>,
    pub app: AppHandle,
}

impl DownloadProgress {
    pub fn update(&self, chunk_len: u64) {
        let dl = self.downloaded_bytes.fetch_add(chunk_len, Ordering::Relaxed) + chunk_len;
        
        if let Ok(mut last) = self.last_emit.try_lock() {
            let now = Instant::now();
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
                
                crate::emit_launch_ext(
                    &self.app,
                    "Скачивание файлов...",
                    pct.clamp(0, 100),
                    speed,
                    eta,
                    dl_mb,
                    total_mb,
                );
            }
        }
    }

    pub fn emit_status(&self, status: &str) {
        let dl = self.downloaded_bytes.load(Ordering::Relaxed);
        let speed = 0.0;
        let dl_mb = dl as f64 / 1024.0 / 1024.0;
        let total_mb = self.total_bytes as f64 / 1024.0 / 1024.0;
        let remaining_mb = total_mb - dl_mb;
        let eta = 0;
        let pct = if self.total_bytes > 0 {
            (dl as f64 / self.total_bytes as f64 * 100.0) as u8
        } else {
            0
        };
        
        crate::emit_launch_ext(
            &self.app,
            status,
            pct.clamp(0, 100),
            speed,
            eta,
            dl_mb,
            total_mb,
        );
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct IndexManifest {
    #[serde(default)]
    pub archives: HashMap<String, ArchiveEntry>,
    #[serde(default)]
    pub files: HashMap<String, FileEntry>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct ArchiveEntry {
    pub hash: String,
    pub size: u64,
    pub url: String,
    #[serde(default)]
    pub extract_to: String,
    pub dir_size: Option<u64>,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Deserialize, Debug, Clone)]
pub struct FileEntry {
    pub hash: String,
    pub size: u64,
    pub url: String,
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
}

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

async fn download_file(client: &Client, url: &str, fallback_url: Option<&str>, dest: &Path, progress: Option<Arc<DownloadProgress>>) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .await
            .map_err(|e| format!("mkdir {}: {}", parent.display(), e))?;
    }

    let mut current_url = url.to_string();
    let mut resp = client.get(&current_url).send().await;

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

async fn process_archive(
    client: Arc<Client>,
    game_dir: PathBuf,
    name: String,
    entry: ArchiveEntry,
    dl_sem: Arc<Semaphore>,
    progress: Arc<DownloadProgress>,
    allow_missing: bool,
) -> Result<(), String> {
    let extract_dir = if entry.extract_to.is_empty() {
        game_dir.clone()
    } else {
        game_dir.join(normalize_path(&entry.extract_to))
    };

    let is_preserve = name == "shaderpacks.zip" || name == "resourcepacks.zip";

    let needs_update = if is_preserve {
        // Проверяем только наличие самой папки, игнорируем хэши и размеры
        !entry
            .items
            .iter()
            .all(|item| extract_dir.join(normalize_path(item)).exists())
    } else {
        match entry.dir_size {
            Some(expected) => {
                let actual = dir_items_size(&extract_dir, &entry.items).await;
                actual != expected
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
    
    // For archives (like natives, resourcepacks), if they are standard Minecraft libraries, we don't have a direct Mojang fallback because they are zipped.
    // For vanilla things we could provide fallback, but let's stick to simple None for custom zip archives unless we know it's a specific library.
    if let Err(e) = download_file(&client, &entry.url, None, &tmp, Some(Arc::clone(&progress))).await {
        if allow_missing {
            tracing::warn!("Warning: Skipping archive {}: {}", name, e);
            progress.update(entry.size);
            return Ok(());
        } else {
            return Err(e);
        }
    }

    let valid = crate::utils::hash::verify_hash(tmp.to_str().unwrap_or(""), &entry.hash)
        .await
        .unwrap_or(false);

    if !valid {
        let _ = fs::remove_file(&tmp).await;
        if allow_missing {
            tracing::warn!("Warning: Invalid hash for archive {}", name);
            progress.update(entry.size);
            return Ok(());
        }
        return Err(format!("SHA256 архива {} не совпал", name));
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

async fn process_file(
    client: Arc<Client>,
    game_dir: PathBuf,
    rel_path: String,
    entry: FileEntry,
    dl_sem: Arc<Semaphore>,
    progress: Arc<DownloadProgress>,
    allow_missing: bool,
    fallbacks: Option<&crate::utils::fetchmanifest::Fallbacks>,
) -> Result<(), String> {
    let dest = game_dir.join(normalize_path(&rel_path));
    let is_options = rel_path == "options.txt";

    if dest.exists() {
        if is_options {
            progress.update(entry.size);
            return Ok(());
        }

        // Если хэш пустой (динамические файлы из Apache AutoIndex)
        if entry.hash.is_empty() {
            let metadata = std::fs::metadata(&dest).map_err(|e| e.to_string())?;
            // Отправляем HEAD запрос чтобы узнать реальный размер на сервере (или полагаемся на 0 если не можем)
            let head_resp = client.head(&entry.url).send().await;
            let remote_size = match head_resp {
                Ok(r) => r.content_length().unwrap_or(0),
                Err(_) => 0,
            };
            
            if remote_size > 0 && metadata.len() == remote_size {
                progress.update(entry.size);
                return Ok(());
            } else if remote_size == 0 && entry.size > 0 && metadata.len() == entry.size {
                progress.update(entry.size);
                return Ok(());
            } else {
                let _ = fs::remove_file(&dest).await;
            }
        } else {
            // Существующая логика хэширования
            let ok = crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &entry.hash)
                .await
                .unwrap_or(false);
            if ok {
                progress.update(entry.size);
                return Ok(());
            } else {
                let _ = fs::remove_file(&dest).await;
            }
        }
    }

    let _permit = dl_sem.acquire().await.map_err(|e| e.to_string())?;

    // Create an owned string to hold the fallback URL if we need it
    let fallback_url = if rel_path.starts_with("libraries/") {
        let base = fallbacks
            .and_then(|f| f.libraries_base_url.as_deref())
            .unwrap_or("https://libraries.minecraft.net/");
        Some(format!("{}{}", base, &rel_path["libraries/".len()..]))
    } else if rel_path.starts_with("assets/objects/") {
        let base = fallbacks
            .and_then(|f| f.assets_base_url.as_deref())
            .unwrap_or("https://resources.download.minecraft.net/");
        Some(format!("{}{}", base, &rel_path["assets/objects/".len()..]))
    } else {
        None
    };

    if let Err(e) = download_file(&client, &entry.url, fallback_url.as_deref(), &dest, Some(Arc::clone(&progress))).await {
        if allow_missing {
            tracing::warn!("Warning: Skipping file {}: {}", rel_path, e);
            progress.update(entry.size);
            return Ok(());
        } else {
            return Err(e);
        }
    }

    if !entry.hash.is_empty() {
        let ok = crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &entry.hash)
            .await
            .unwrap_or(false);
        if !ok {
            let _ = fs::remove_file(&dest).await;
            if allow_missing {
                tracing::warn!("Warning: Invalid hash for file {}", rel_path);
                progress.update(entry.size);
                return Ok(());
            }
            return Err(format!("SHA1 файла {} не совпал после загрузки", rel_path));
        }
    }

    Ok(())
}

pub async fn sync_and_download_game(
    game_dir: &Path,
    manifest: &IndexManifest,
    app: &AppHandle,
    config: &crate::launcher::config::LauncherConfig,
    fallbacks: Option<&crate::utils::fetchmanifest::Fallbacks>,
) -> Result<(), String> {
    let client = Arc::new(crate::utils::fetchmanifest::build_download_client()?);

    fs::create_dir_all(game_dir)
        .await
        .map_err(|e| format!("mkdir game_dir: {}", e))?;

    let archive_sem = Arc::new(Semaphore::new(2));
    let file_sem = Arc::new(Semaphore::new(8));

    let total_bytes: u64 = manifest.archives.values().map(|a| a.size).sum::<u64>() +
                           manifest.files.values().map(|f| f.size).sum::<u64>();

    let progress = Arc::new(DownloadProgress {
        total_bytes,
        downloaded_bytes: AtomicU64::new(0),
        start_time: Instant::now(),
        last_emit: tokio::sync::Mutex::new(Instant::now()),
        app: app.clone(),
    });

    emit_launch(app, "Проверка архивов...", 56);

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
                config.allow_launch_on_missing_files,
            )
        })
        .collect();

    for result in join_all(archive_tasks).await {
        result?;
    }

    emit_launch(app, "Получение списка файлов...", 70);

    let base_url = "https://download.inflexus.world/";
    let scraped = crate::utils::scraper::scrape_all(Arc::clone(&client), base_url)
        .await
        .map_err(|e| format!("Ошибка получения списка модов: {}", e))?;

    let mut dynamic_files = std::collections::HashMap::new();
    for f in scraped {
        dynamic_files.insert(f.rel_path.clone(), f);
    }

    emit_launch(app, "Очистка старых модов...", 75);
    let dynamic_dirs = ["mods", "config", "resourcepacks", "shaderpacks", "fancymenu_data"];
    for dir_name in &dynamic_dirs {
        let local_dir = game_dir.join(dir_name);
        if local_dir.exists() {
            let mut stack = vec![local_dir];
            while let Some(d) = stack.pop() {
                if let Ok(entries) = std::fs::read_dir(&d) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            stack.push(path);
                        } else {
                            if let Ok(rel) = path.strip_prefix(game_dir) {
                                let rel_str = rel.to_string_lossy().replace('\\', "/");
                                if !dynamic_files.contains_key(&rel_str) {
                                    let _ = std::fs::remove_file(&path);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    let mut tasks_data = Vec::new();

    for (rel, entry) in &manifest.files {
        let is_dynamic = dynamic_dirs.iter().any(|d| rel.starts_with(&format!("{}/", d)));
        if !is_dynamic {
            tasks_data.push((rel.clone(), entry.clone()));
        }
    }

    for (rel, sf) in &dynamic_files {
        tasks_data.push((rel.clone(), FileEntry {
            hash: "".to_string(),
            size: sf.size,
            url: sf.url.clone(),
        }));
    }

    emit_launch(app, "Загрузка и проверка файлов...", 80);

    let file_tasks: Vec<_> = tasks_data
        .iter()
        .map(|(rel, entry)| {
            process_file(
                Arc::clone(&client),
                game_dir.to_path_buf(),
                rel.clone(),
                entry.clone(),
                Arc::clone(&file_sem),
                Arc::clone(&progress),
                config.allow_launch_on_missing_files,
                fallbacks,
            )
        })
        .collect();

    for result in join_all(file_tasks).await {
        result?;
    }

    Ok(())
}
