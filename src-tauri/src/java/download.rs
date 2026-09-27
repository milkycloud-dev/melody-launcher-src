// =============================================================================
// Модуль загрузки и установки Java / Java Download and Installation Module
// =============================================================================
//
// Этот модуль отвечает за:
// This module is responsible for:
// - Проверку наличия установленной Java (check_extracted_java)
//   Checking for installed Java (check_extracted_java)
// - Скачивание архива с Java (download_java) с поддержкой докачки
//   Downloading the Java archive (download_java) with resume support
// - Распаковку ZIP и TAR.GZ архивов (extract_java)
//   Extracting ZIP and TAR.GZ archives (extract_java)
// - Поиск исполняемого файла java (.exe) внутри распакованной папки (find_java_bin)
//   Finding the java executable (.exe) inside the extracted folder (find_java_bin)
// =============================================================================

use crate::error::set_global_error;
use crate::utils::fetchmanifest::build_download_client;
use crate::utils::hash::verify_hash;
use reqwest::header::CONTENT_LENGTH;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

// =============================================================================
// Изолированный Portable JRE — Temurin OpenJDK 21.0.11+10 LTS
// Isolated portable JRE — Temurin OpenJDK 21.0.11+10 LTS
// =============================================================================
// Runtime скачивается с /cloud и распаковывается в {game_dir}/runtime/jre-21,
// без системной установки. Имена файлов и хэши заданы явно как безопасный
// fallback на случай отсутствия блока java в index_v3.json.
// The runtime is fetched from /cloud and extracted into {game_dir}/runtime/jre-21
// with no system-wide install. File names and hashes are explicitly defined as a
// safe fallback in case index_v3.json is missing the java block.

/// Каталог изолированного JRE внутри папки игры / Isolated JRE folder inside the game dir
pub const JRE_DIR_NAME: &str = "jre-21";
/// Имя архива JRE для Windows / Windows JRE archive name
pub const JRE_WINDOWS_FILE: &str = "OpenJDK21U-jre_x64_windows_hotspot_21.0.11_10.zip";
/// Имя архива JRE для Linux / Linux JRE archive name
pub const JRE_LINUX_FILE: &str = "OpenJDK21U-jre_x64_linux_hotspot_21.0.11_10.tar.gz";
/// Имя архива JRE для macOS / macOS JRE archive name
pub const JRE_MACOS_FILE: &str = "OpenJDK21U-jre_x64_mac_hotspot_21.0.11_10.tar.gz";
/// SHA-256 архива JRE для Windows / Windows JRE archive SHA-256
pub const JRE_WINDOWS_SHA256: &str =
    "be26677aaa20b39a62edcaab4c8857a8b76673b0f45abc0b6143b142b62717e4";
/// SHA-256 архива JRE для Linux / Linux JRE archive SHA-256
pub const JRE_LINUX_SHA256: &str =
    "e5038aae3ca9ff670bc696496b0728dbd23d280026bad30291cb919221ecfdcb";
/// SHA-256 архива JRE для macOS / macOS JRE archive SHA-256
pub const JRE_MACOS_SHA256: &str =
    "e5038aae3ca9ff670bc696496b0728dbd23d280026bad30291cb919221ecfdcb";

// Точные строки вывода `java -version` данной сборки, снятые с реальных
// бинарников (Windows zip и Linux tar.gz дают идентичный вывод):
//   openjdk version "21.0.11" 2026-04-21 LTS
//   OpenJDK Runtime Environment Temurin-21.0.11+10 (build 21.0.11+10-LTS)
//   OpenJDK 64-Bit Server VM Temurin-21.0.11+10 (build 21.0.11+10-LTS, mixed mode, sharing)
// Exact `java -version` output strings of this build, captured from the real
// binaries (Windows zip and Linux tar.gz produce identical output).
pub const JAVA_VERSION_LINE: &str = "openjdk version \"21.0.11\" 2026-04-21 LTS";
pub const JAVA_RUNTIME_MARKER: &str = "Temurin-21.0.11+10";

/// Проверить установленный JRE запуском `java -version` и сверкой точных строк.
/// Если бинарник отсутствует, не запускается или версия не совпадает — false,
/// и вызывающий код выполняет чистую переустановку.
/// Validate the installed JRE by running `java -version` and matching the exact
/// strings. If the binary is missing, fails to run, or the version mismatches —
/// returns false and the caller performs a clean re-install.
pub fn validate_jre(jre_dir: &Path) -> bool {
    let Some(bin) = find_java_bin(jre_dir) else {
        return false;
    };

    let mut cmd = std::process::Command::new(&bin);
    cmd.arg("-version");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }

    let output = match cmd.output() {
        Ok(o) => o,
        Err(e) => {
            tracing::warn!("java -version не запустился: {}", e);
            return false;
        }
    };

    // `java -version` пишет в stderr / `java -version` writes to stderr
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );

    let java = crate::launcher::tuning::java();
    let ok = text.contains(&java.version_line) && text.contains(&java.runtime_marker);
    if !ok {
        tracing::warn!(
            "Валидация Java не прошла. Ожидалось: '{}' + '{}'. Получено: {}",
            JAVA_VERSION_LINE,
            JAVA_RUNTIME_MARKER,
            text.trim()
        );
    }
    ok
}

/// Полное удаление старых версий Java, управлявшихся лаунчером.
/// Completely remove old launcher-managed Java installations.
pub fn remove_legacy_java(game_dir: &Path) {
    let legacy_dir = game_dir.join("runtime").join("java");
    if legacy_dir.is_dir() {
        tracing::info!("Удаление старой Java: {}", legacy_dir.display());
        let _ = fs::remove_dir_all(&legacy_dir);
    }
    for name in ["java.zip", "java.tar.gz", "java.zip.part", "java.tar.gz.part"] {
        let p = game_dir.join(name);
        if p.is_file() {
            let _ = fs::remove_file(&p);
        }
    }
}

/// Асинхронно скачивает архив с Java по переданному URL.
/// Asynchronously downloads the Java archive from the given URL.
/// Поддерживает докачку (Range requests), проверку хэша (BLAKE3) и автоматический переход 
/// на резервный URL (fallback_url или Adoptium API), если основной источник недоступен.
/// Supports resume (Range requests), hash verification (BLAKE3), and automatic fallback
/// to a backup URL (fallback_url or Adoptium API) if the primary source is unavailable.
pub async fn download_java(url: &str, path: &str, expected_hash: &str, fallback_url: Option<&str>) -> bool {
    let target_path = PathBuf::from(path);
    let tmp_path = target_path.with_extension("part"); // Временный файл для докачки

    // Если целевой архив уже существует, проверяем его хэш.
    // If the target archive already exists, check its hash.
    if target_path.exists() {
        if verify_hash(path, expected_hash).await.unwrap_or(false) {
            return true; // Файл корректен, загрузка не требуется
        }
        // Если хэш не совпадает, удаляем повреждённый файл
        // If the hash does not match, delete the corrupted file
        let _ = tokio::fs::remove_file(&target_path).await;
    }

    // Создаём HTTP-клиент, настроенный на скачивание больших файлов
    // Create an HTTP client configured for downloading large files
    let client = match build_download_client() {
        Ok(c) => c,
        Err(e) => {
            set_global_error(e);
            return false;
        }
    };

    // Создаём родительские директории, если их нет
    // Create parent directories if they don't exist
    if let Some(parent) = target_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            set_global_error(format!("Не удалось создать директорию: {}", e));
            return false;
        }
    }

    let mut current_url = url.to_string();
    let mut fallback_used = false;

    // Цикл по источникам (0 - основной, 1 - резервный)
    // Loop through sources (0 - primary, 1 - fallback)
    for source_attempt in 0..2 {
        if source_attempt == 1 {
            tracing::warn!("Используем резервный источник Java...");
            if let Some(fb) = fallback_url {
                current_url = fb.to_string();
            } else {
                // Если резервный URL не передан, используем публичное API Adoptium
                // If a fallback URL is not provided, use the public Adoptium API
                #[cfg(target_os = "windows")]
                { current_url = "https://api.adoptium.net/v3/binary/latest/21/ga/windows/x64/jre/normal/eclipse".to_string(); }
                #[cfg(target_os = "linux")]
                { current_url = "https://api.adoptium.net/v3/binary/latest/21/ga/linux/x64/jre/normal/eclipse".to_string(); }
                #[cfg(target_os = "macos")]
                { current_url = "https://api.adoptium.net/v3/binary/latest/21/ga/mac/x64/jre/normal/eclipse".to_string(); }
            }
            fallback_used = true;
        }

        let mut success = false;
        // До 3 попыток скачивания для текущего источника (retry logic)
        // Up to 3 download attempts for the current source (retry logic)
        for attempt in 0u32..3 {
            let mut start_byte = 0u64;
            // Проверяем размер временного файла для возможной докачки
            // Check the size of the temporary file for possible resume
            if let Ok(meta) = tokio::fs::metadata(&tmp_path).await {
                start_byte = meta.len();
            }

            let mut req = client.get(&current_url);
            // Если часть файла уже есть, запрашиваем остаток
            // If part of the file already exists, request the remainder
            if start_byte > 0 {
                req = req.header("Range", format!("bytes={}-", start_byte));
            }

            let response = match req.send().await {
                Ok(r) => r,
                Err(e) => {
                    tracing::error!("Ошибка соединения Java (попытка {}): {}", attempt + 1, e);
                    // Экспоненциальная задержка перед следующей попыткой
                    // Exponential backoff before the next attempt
                    tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                    continue;
                }
            };

            let is_partial = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
            if !response.status().is_success() && !is_partial {
                tracing::error!("Сервер Java вернул ошибку: {}", response.status());
                break; // Прерываем попытки и переходим к резервному источнику
                       // Abort attempts and switch to the fallback source
            }

            // Получаем ожидаемый размер из заголовка Content-Length
            // Get the expected size from the Content-Length header
            let expected_size = response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());

            let mut file_opts = tokio::fs::OpenOptions::new();
            file_opts.create(true).write(true);
            if is_partial {
                file_opts.append(true); // Дописываем в конец файла (Append to the end of the file)
            } else {
                file_opts.truncate(true); // Перезаписываем файл (Overwrite the file)
            }

            let mut file = match file_opts.open(&tmp_path).await {
                Ok(f) => f,
                Err(e) => {
                    tracing::error!("Ошибка создания файла Java: {}", e);
                    break;
                }
            };

            let mut downloaded = 0u64;
            let mut response = response;
            let mut write_ok = true;

            // Читаем тело ответа чанками и пишем в файл
            // Read the response body in chunks and write to the file
            loop {
                match response.chunk().await {
                    Ok(Some(chunk)) => {
                        if file.write_all(&chunk).await.is_err() {
                            write_ok = false;
                            break;
                        }
                        downloaded += chunk.len() as u64;
                    }
                    Ok(None) => break, // Чтение завершено (Reading complete)
                    Err(e) => {
                        tracing::error!("Ошибка чтения потока Java: {}", e);
                        write_ok = false;
                        break;
                    }
                }
            }

            // Сбрасываем буферы на диск
            // Flush buffers to disk
            let _ = file.flush().await;
            let _ = file.sync_all().await;
            drop(file);

            // Если во время записи была ошибка, пробуем снова
            // If an error occurred during writing, try again
            if !write_ok {
                tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                continue;
            }

            // Проверка: совпадает ли фактический размер с ожидаемым
            // Verification: does the actual size match the expected size
            if let Some(expected) = expected_size {
                let actual = if is_partial { start_byte + downloaded } else { downloaded };
                if expected > 0 && actual < expected {
                    // Файл скачан не полностью
                    // The file is not fully downloaded
                    tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                    continue;
                }
            }

            // Проверяем хэш файла (только если мы скачивали с основного источника)
            // Verify the file hash (only if we downloaded from the primary source)
            if !fallback_used {
                if !verify_hash(tmp_path.to_str().unwrap_or(""), expected_hash).await.unwrap_or(false) {
                    tracing::error!("Проверка контрольной суммы Java не прошла");
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    break; // Переходим к резервному источнику (Switch to the fallback source)
                }
            }

            // Загрузка успешна, переименовываем временный файл в целевой
            // Download successful, rename the temporary file to the target
            let _ = tokio::fs::remove_file(&target_path).await;
            if tokio::fs::rename(&tmp_path, &target_path).await.is_ok() {
                success = true;
                break;
            }
        }
        
        if success {
            return true;
        }
    }

    // Удаляем временный файл в случае неудачи
    // Delete the temporary file in case of failure
    let _ = tokio::fs::remove_file(&tmp_path).await;
    set_global_error("Не удалось загрузить Java даже с резервного источника".to_string());
    false
}

/// Распаковывает скачанный архив с Java в целевую директорию.
/// Extracts the downloaded Java archive into the target directory.
/// Поддерживает форматы `.zip` и `.tar.gz`. После распаковки проверяет наличие бинарника 
/// и создает файл-маркер `.version_hash`. Архив удаляется после успешной распаковки.
/// Supports `.zip` and `.tar.gz` formats. After extraction, it checks for the binary
/// and creates a `.version_hash` marker file. The archive is deleted after successful extraction.
pub fn extract_java(
    archive_path: &str,
    dest_path: &str,
    expected_hash: &str,
) -> Result<(), String> {
    // Получаем абсолютный и канонический путь к архиву
    // Get the absolute and canonical path to the archive
    let archive_path = PathBuf::from(archive_path)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(archive_path));
    let dest_dir = Path::new(dest_path);

    // Очищаем целевую директорию перед распаковкой
    // Clear the target directory before extraction
    if dest_dir.exists() {
        fs::remove_dir_all(dest_dir)
            .map_err(|e| format!("Не удалось очистить директорию Java: {}", e))?;
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("Не удалось создать папку Java: {}", e))?;

    let file = File::open(&archive_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
    let reader = BufReader::with_capacity(1024 * 1024, file);
    let archive_name = archive_path.to_string_lossy().to_lowercase();

    // Обработка ZIP-архивов
    // Processing ZIP archives
    if archive_name.ends_with(".zip") {
        let mut archive = zip::ZipArchive::new(reader).map_err(|e| format!("Ошибка ZIP: {}", e))?;
        for index in 0..archive.len() {
            let mut entry = archive
                .by_index(index)
                .map_err(|e| format!("Ошибка ZIP entry: {}", e))?;
            let enclosed = match entry.enclosed_name() {
                Some(p) => p.to_owned(),
                None => continue,
            };
            let out_path = dest_dir.join(enclosed);
            
            // Если это папка, создаём её
            // If it's a folder, create it
            if entry.is_dir() {
                fs::create_dir_all(&out_path)
                    .map_err(|e| format!("Ошибка создания директории: {}", e))?;
                continue;
            }
            
            // Создаём родительские папки для файла
            // Create parent folders for the file
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Ошибка создания директории: {}", e))?;
            }
            let mut out_file =
                File::create(&out_path).map_err(|e| format!("Ошибка создания файла: {}", e))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Ошибка распаковки ZIP: {}", e))?;
                
            // На UNIX системах восстанавливаем права доступа (chmod)
            // On UNIX systems, restore file permissions (chmod)
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Some(mode) = entry.unix_mode() {
                    let _ = fs::set_permissions(&out_path, fs::Permissions::from_mode(mode));
                }
            }
        }
    } 
    // Обработка TAR.GZ-архивов
    // Processing TAR.GZ archives
    else if archive_name.ends_with(".tar.gz") {
        let tar = flate2::read::GzDecoder::new(reader);
        let mut archive = tar::Archive::new(tar);
        let entries = archive
            .entries()
            .map_err(|e| format!("Ошибка TAR: {}", e))?;
        for entry in entries {
            let mut entry = entry.map_err(|e| format!("Ошибка TAR entry: {}", e))?;
            entry
                .unpack_in(dest_dir)
                .map_err(|e| format!("Ошибка распаковки TAR: {}", e))?;
        }
    } else {
        return Err("Неподдерживаемый формат архива".to_string());
    }

    // Проверяем, появился ли бинарник после распаковки
    // Check if the binary exists after extraction
    if find_java_bin(dest_dir).is_none() {
        return Err("После распаковки не найден бинарник Java".to_string());
    }

    // Сохраняем маркерный файл с хэшем
    // Save the marker file with the hash
    let marker_file = dest_dir.join(".version_hash");
    fs::write(&marker_file, expected_hash)
        .map_err(|e| format!("Не удалось сохранить маркер Java: {}", e))?;
        
    // Удаляем архив за ненадобностью
    // Delete the archive as it's no longer needed
    let _ = fs::remove_file(&archive_path);
    Ok(())
}

/// Ищет исполняемый файл Java в указанной директории (и её подпапках первого уровня).
/// Searches for the Java executable in the specified directory (and its first-level subfolders).
/// Возвращает путь к `java.exe` (на Windows) или `java` (на Linux/macOS).
/// Returns the path to `java.exe` (on Windows) or `java` (on Linux/macOS).
pub fn find_java_bin(base: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let bin_name = "java.exe";
    #[cfg(not(target_os = "windows"))]
    let bin_name = "java";

    // Сначала ищем по стандартным путям прямо в корневой папке
    // First, search standard paths directly in the root folder
    let candidates = [
        base.join("bin").join(bin_name),
        base.join("jre").join("bin").join(bin_name),
        base.join("Contents") // macOS структура (macOS structure)
            .join("Home")
            .join("bin")
            .join(bin_name),
    ];
    
    for candidate in &candidates {
        if candidate.is_file() {
            return Some(candidate.clone());
        }
    }
    
    // Если не нашли, заходим во все вложенные папки первого уровня (например jdk-21.0.9+10/)
    // If not found, check all first-level nested folders (e.g., jdk-21.0.9+10/)
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let nested = [
                path.join("bin").join(bin_name),
                path.join("jre").join("bin").join(bin_name),
                path.join("Contents")
                    .join("Home")
                    .join("bin")
                    .join(bin_name),
            ];
            for candidate in &nested {
                if candidate.is_file() {
                    return Some(candidate.clone());
                }
            }
        }
    }
    None
}
