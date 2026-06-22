// =============================================================================
// Модуль загрузки и установки Java / Java Download and Installation Module
// =============================================================================
//
// Этот модуль отвечает за:
// - Проверку наличия установленной Java (check_extracted_java)
// - Скачивание архива с Java (download_java) с поддержкой докачки
// - Распаковку ZIP и TAR.GZ архивов (extract_java)
// - Поиск исполняемого файла java (.exe) внутри распакованной папки (find_java_bin)
// =============================================================================

use crate::error::set_global_error;
use crate::utils::fetchmanifest::build_download_client;
use crate::utils::hash::verify_hash;
use reqwest::header::CONTENT_LENGTH;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

/// Проверяет, была ли уже распакована Java и готов ли её бинарник к работе.
/// Принимает путь к папке назначения (`dest_path`) и ожидаемый хэш архива (`expected_hash`).
pub fn check_extracted_java(dest_path: &str, expected_hash: &str) -> bool {
    let dest_dir = Path::new(dest_path);
    let marker_file = dest_dir.join(".version_hash");
    
    // Если бинарник Java не найден в папке назначения, нужно качать и распаковывать заново
    if find_java_bin(dest_dir).is_none() {
        return false;
    }

    // Если бинарник есть, проверяем хэш
    if let Ok(saved_hash) = fs::read_to_string(&marker_file) {
        if saved_hash.trim().eq_ignore_ascii_case(expected_hash.trim()) {
            return true;
        }
    }

    // Если хэш не совпал (или файла нет), но бинарник есть — 
    // просто обновляем маркер и не заставляем клиента перекачивать Java
    let _ = fs::write(&marker_file, expected_hash);
    
    true
}

/// Асинхронно скачивает архив с Java по переданному URL.
/// Поддерживает докачку (Range requests), проверку хэша (BLAKE3) и автоматический переход 
/// на резервный URL (fallback_url или Adoptium API), если основной источник недоступен.
pub async fn download_java(url: &str, path: &str, expected_hash: &str, fallback_url: Option<&str>) -> bool {
    let target_path = PathBuf::from(path);
    let tmp_path = target_path.with_extension("part"); // Временный файл для докачки

    // Если целевой архив уже существует, проверяем его хэш.
    if target_path.exists() {
        if verify_hash(path, expected_hash).await.unwrap_or(false) {
            return true; // Файл корректен, загрузка не требуется
        }
        // Если хэш не совпадает, удаляем повреждённый файл
        let _ = tokio::fs::remove_file(&target_path).await;
    }

    // Создаём HTTP-клиент, настроенный на скачивание больших файлов
    let client = match build_download_client() {
        Ok(c) => c,
        Err(e) => {
            set_global_error(e);
            return false;
        }
    };

    // Создаём родительские директории, если их нет
    if let Some(parent) = target_path.parent() {
        if let Err(e) = tokio::fs::create_dir_all(parent).await {
            set_global_error(format!("Не удалось создать директорию: {}", e));
            return false;
        }
    }

    let mut current_url = url.to_string();
    let mut fallback_used = false;

    // Цикл по источникам (0 - основной, 1 - резервный)
    for source_attempt in 0..2 {
        if source_attempt == 1 {
            tracing::warn!("Используем резервный источник Java...");
            if let Some(fb) = fallback_url {
                current_url = fb.to_string();
            } else {
                // Если резервный URL не передан, используем публичное API Adoptium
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
        for attempt in 0u32..3 {
            let mut start_byte = 0u64;
            // Проверяем размер временного файла для возможной докачки
            if let Ok(meta) = tokio::fs::metadata(&tmp_path).await {
                start_byte = meta.len();
            }

            let mut req = client.get(&current_url);
            // Если часть файла уже есть, запрашиваем остаток
            if start_byte > 0 {
                req = req.header("Range", format!("bytes={}-", start_byte));
            }

            let response = match req.send().await {
                Ok(r) => r,
                Err(e) => {
                    tracing::error!("Ошибка соединения Java (попытка {}): {}", attempt + 1, e);
                    // Экспоненциальная задержка перед следующей попыткой
                    tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                    continue;
                }
            };

            let is_partial = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
            if !response.status().is_success() && !is_partial {
                tracing::error!("Сервер Java вернул ошибку: {}", response.status());
                break; // Прерываем попытки и переходим к резервному источнику
            }

            // Получаем ожидаемый размер из заголовка Content-Length
            let expected_size = response
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());

            let mut file_opts = tokio::fs::OpenOptions::new();
            file_opts.create(true).write(true);
            if is_partial {
                file_opts.append(true); // Дописываем в конец файла
            } else {
                file_opts.truncate(true); // Перезаписываем файл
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
            loop {
                match response.chunk().await {
                    Ok(Some(chunk)) => {
                        if file.write_all(&chunk).await.is_err() {
                            write_ok = false;
                            break;
                        }
                        downloaded += chunk.len() as u64;
                    }
                    Ok(None) => break, // Чтение завершено
                    Err(e) => {
                        tracing::error!("Ошибка чтения потока Java: {}", e);
                        write_ok = false;
                        break;
                    }
                }
            }

            // Сбрасываем буферы на диск
            let _ = file.flush().await;
            let _ = file.sync_all().await;
            drop(file);

            // Если во время записи была ошибка, пробуем снова
            if !write_ok {
                tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                continue;
            }

            // Проверка: совпадает ли фактический размер с ожидаемым
            if let Some(expected) = expected_size {
                let actual = if is_partial { start_byte + downloaded } else { downloaded };
                if expected > 0 && actual < expected {
                    // Файл скачан не полностью
                    tokio::time::sleep(std::time::Duration::from_secs(2u64.pow(attempt))).await;
                    continue;
                }
            }

            // Проверяем хэш файла (только если мы скачивали с основного источника)
            if !fallback_used {
                if !verify_hash(tmp_path.to_str().unwrap_or(""), expected_hash).await.unwrap_or(false) {
                    tracing::error!("Проверка контрольной суммы Java не прошла");
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    break; // Переходим к резервному источнику
                }
            }

            // Загрузка успешна, переименовываем временный файл в целевой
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
    let _ = tokio::fs::remove_file(&tmp_path).await;
    set_global_error("Не удалось загрузить Java даже с резервного источника".to_string());
    false
}

/// Распаковывает скачанный архив с Java в целевую директорию.
/// Поддерживает форматы `.zip` и `.tar.gz`. После распаковки проверяет наличие бинарника 
/// и создает файл-маркер `.version_hash`. Архив удаляется после успешной распаковки.
pub fn extract_java(
    archive_path: &str,
    dest_path: &str,
    expected_hash: &str,
) -> Result<(), String> {
    // Получаем абсолютный и канонический путь к архиву
    let archive_path = PathBuf::from(archive_path)
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(archive_path));
    let dest_dir = Path::new(dest_path);

    // Очищаем целевую директорию перед распаковкой
    if dest_dir.exists() {
        fs::remove_dir_all(dest_dir)
            .map_err(|e| format!("Не удалось очистить директорию Java: {}", e))?;
    }
    fs::create_dir_all(dest_dir).map_err(|e| format!("Не удалось создать папку Java: {}", e))?;

    let file = File::open(&archive_path).map_err(|e| format!("Не удалось открыть архив: {}", e))?;
    let reader = BufReader::with_capacity(1024 * 1024, file);
    let archive_name = archive_path.to_string_lossy().to_lowercase();

    // Обработка ZIP-архивов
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
            if entry.is_dir() {
                fs::create_dir_all(&out_path)
                    .map_err(|e| format!("Ошибка создания директории: {}", e))?;
                continue;
            }
            
            // Создаём родительские папки для файла
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Ошибка создания директории: {}", e))?;
            }
            let mut out_file =
                File::create(&out_path).map_err(|e| format!("Ошибка создания файла: {}", e))?;
            std::io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Ошибка распаковки ZIP: {}", e))?;
                
            // На UNIX системах восстанавливаем права доступа (chmod)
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
    if find_java_bin(dest_dir).is_none() {
        return Err("После распаковки не найден бинарник Java".to_string());
    }

    // Сохраняем маркерный файл с хэшем
    let marker_file = dest_dir.join(".version_hash");
    fs::write(&marker_file, expected_hash)
        .map_err(|e| format!("Не удалось сохранить маркер Java: {}", e))?;
        
    // Удаляем архив за ненадобностью
    let _ = fs::remove_file(&archive_path);
    Ok(())
}

/// Ищет исполняемый файл Java в указанной директории (и её подпапках первого уровня).
/// Возвращает путь к `java.exe` (на Windows) или `java` (на Linux/macOS).
pub fn find_java_bin(base: &Path) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    let bin_name = "java.exe";
    #[cfg(not(target_os = "windows"))]
    let bin_name = "java";

    // Сначала ищем по стандартным путям прямо в корневой папке
    let candidates = [
        base.join("bin").join(bin_name),
        base.join("jre").join("bin").join(bin_name),
        base.join("Contents") // macOS структура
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
