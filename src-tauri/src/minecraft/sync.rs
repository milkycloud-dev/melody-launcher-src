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
    pub status_text: tokio::sync::Mutex<String>,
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
                
                let status = if let Ok(guard) = self.status_text.try_lock() {
                    guard.clone()
                } else {
                    "Проверка файлов...".to_string()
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
        return Err(e);
    }

    let valid = crate::utils::hash::verify_hash(tmp.to_str().unwrap_or(""), &entry.hash)
        .await
        .unwrap_or(false);

    if !valid {
        let _ = fs::remove_file(&tmp).await;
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
    fallbacks: Option<&crate::utils::fetchmanifest::Fallbacks>,
) -> Result<(), String> {
    let dest = game_dir.join(normalize_path(&rel_path));
    let is_options = rel_path == "options.txt";

    if dest.exists() {
        if is_options {
            progress.update(entry.size);
            return Ok(());
        }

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
        return Err(e);
    }

    if !entry.hash.is_empty() {
        let ok = crate::utils::hash::verify_hash(dest.to_str().unwrap_or(""), &entry.hash)
            .await
            .unwrap_or(false);
        if !ok {
            let _ = fs::remove_file(&dest).await;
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
        status_text: tokio::sync::Mutex::new("Проверка файлов...".to_string()),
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
            )
        })
        .collect();

    for result in join_all(archive_tasks).await {
        result?;
    }

    emit_launch(app, "Загрузка и проверка файлов...", 80);

    *progress.status_text.try_lock().unwrap() = "Скачивание файлов...".to_string();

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

    Ok(())
}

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
                return false; // Found a tampered mod
            }
        } else {
            return false; // Error joining task
        }
    }
    true // All mods are intact
}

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
                        
                        // Download the file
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

