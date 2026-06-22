// =============================================================================
// Скрипт для тестирования поиска Java / Script for testing Java detection
// Этот скрипт помогает разработчику проверять правильность путей к исполняемым
// файлам Java после её распаковки.
// This script helps the developer test the correctness of paths to Java
// executables after it is unpacked.
// =============================================================================

use std::fs;
use std::path::{Path, PathBuf};

/// Функция ищет исполняемый файл java.exe в указанной папке и её подпапках.
/// В зависимости от архива (zip/tar) и версии JDK структура папок может отличаться.
/// The function searches for the java.exe executable in the specified folder and its subfolders.
/// Depending on the archive (zip/tar) and JDK version, the folder structure may vary.
fn find_java_bin(base: &Path) -> Option<PathBuf> {
    let bin_name = "java.exe"; // Имя исполняемого файла / Executable name
    
    // Стандартные пути проверки (прямо в корне распакованной папки)
    // Standard checking paths (directly in the root of the unpacked folder)
    let candidates = [
        base.join("bin").join(bin_name),
        base.join("jre").join("bin").join(bin_name),
        base.join("Contents").join("Home").join("bin").join(bin_name),
    ];
    
    // Проверка стандартных путей / Check standard paths
    for candidate in &candidates {
        if candidate.is_file() { return Some(candidate.clone()); }
    }
    
    // Если в корне не найдено, ищем внутри первой вложенной папки
    // Если архив распаковывается как my-jdk-21/bin/java.exe
    // If not found in root, search inside the first nested folder
    // If the archive is unpacked as my-jdk-21/bin/java.exe
    if let Ok(entries) = fs::read_dir(base) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() { continue; } // Игнорируем файлы / Ignore files
            
            let nested = [
                path.join("bin").join(bin_name),
                path.join("jre").join("bin").join(bin_name),
                path.join("Contents").join("Home").join("bin").join(bin_name),
            ];
            
            // Проверка путей внутри вложенной папки / Check paths inside the nested folder
            for candidate in &nested {
                if candidate.is_file() { return Some(candidate.clone()); }
            }
        }
    }
    None // Исполняемый файл не найден / Executable not found
}

fn main() {
    // Получаем путь к системной папке AppData (Windows)
    // Get the path to the system AppData folder (Windows)
    let app_data = std::env::var("APPDATA").unwrap();
    
    // Формируем путь к директории, куда лаунчер скачивает Java
    // Construct the path to the directory where the launcher downloads Java
    let dest_dir = Path::new(&app_data).join("NoteBuns").join("runtime").join("java");
    
    // Чтение маркера (хэша) установленной версии Java
    // Read the marker (hash) of the installed Java version
    let marker_file = dest_dir.join(".version_hash");
    let saved_hash = fs::read_to_string(&marker_file).unwrap_or_else(|_| "NOT_FOUND".to_string());
    println!("Saved hash (Сохраненный хэш): {}", saved_hash);
    
    // Поиск java.exe / Search for java.exe
    let java_bin = find_java_bin(&dest_dir);
    println!("Java bin (Путь к Java): {:?}", java_bin);
}
