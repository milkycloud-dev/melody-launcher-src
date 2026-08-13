// =============================================================================
// Модуль запуска игры / Game Launch Module
// =============================================================================
//
// Отвечает за:
// Responsible for:
// - Чтение манифестов Minecraft (Vanilla) и NeoForge (JSON)
//   Reading Minecraft (Vanilla) and NeoForge manifests (JSON)
// - Построение правильного classpath из установленных библиотек и ядра игры
//   Building the correct classpath from installed libraries and the game core
// - Формирование аргументов запуска JVM (включая подстановку переменных)
//   Generating JVM launch arguments (including variable substitution)
// - Распаковку нативных библиотек (natives - .dll, .so, .dylib)
//   Extracting native libraries (natives - .dll, .so, .dylib)
// =============================================================================

use anyhow::{anyhow, Result};
use md5::{Digest, Md5};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Генерирует детерминированный официальный Java OfflinePlayer UUID по никнейму игрока.
/// Generates a deterministic official Java OfflinePlayer UUID for the player's nickname.
/// Совпадает с реализацией Java: UUID.nameUUIDFromBytes(("OfflinePlayer:" + username).getBytes(UTF_8))
pub fn generate_offline_player_uuid(username: &str) -> String {
    let mut hasher = Md5::new();
    hasher.update(format!("OfflinePlayer:{}", username).as_bytes());
    let mut hash = hasher.finalize();

    // Разряд версии 3 (MD5-based UUID)
    hash[6] = (hash[6] & 0x0f) | 0x30;
    // Разряд варианта RFC 4122
    hash[8] = (hash[8] & 0x3f) | 0x80;

    let hex = hex::encode(hash);
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

/// Перечисление поддерживаемых операционных систем
/// Enum for supported operating systems
#[derive(Debug, Clone, Copy, PartialEq)]
enum Os {
    Windows,
    Linux,
    Mac,
}

/// Строит финальный список аргументов командной строки для запуска процесса `java`.
/// Builds the final list of command-line arguments to launch the `java` process.
/// Собирает JVM аргументы и аргументы самой игры из JSON манифестов (vanilla + neoforge).
/// Assembles JVM arguments and game arguments from JSON manifests (vanilla + neoforge).
pub fn build_launch_command(
    java_path: &str,
    game_dir: &Path,
    username: &str,
    uuid: Option<&str>,
    launcher_name: &str,
    launcher_version: &str,
    ram_mb: usize,
    width: u32,
    height: u32,
    fullscreen: bool,
    _java_args: &str,
    jvm_ipv4_setting: &str,
) -> Result<Vec<String>> {
    // Определяем текущую ОС для применения правильных правил (rules) из JSON-манифеста
    // Determine the current OS to apply the correct rules from the JSON manifest
    let os = if cfg!(target_os = "windows") {
        Os::Windows
    } else if cfg!(target_os = "linux") {
        Os::Linux
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        return Err(anyhow!("Unsupported OS"));
    };

    // Путь к оригинальному JSON файлу Minecraft 1.21.1
    // Path to the original Minecraft 1.21.1 JSON file
    let vanilla_path = game_dir.join("versions").join("1.21.1").join("1.21.1.json");
    
    // Динамический поиск папки и JSON файла NeoForge.
    // Dynamic search for the NeoForge folder and JSON file.
    // NeoForge может менять версию патча, поэтому мы ищем по префиксу "neoforge-"
    // NeoForge can change patch versions, so we search by the "neoforge-" prefix
    let mut neoforge_path = None;
    if let Ok(entries) = std::fs::read_dir(game_dir.join("versions")) {
        for entry in entries.flatten() {
            if let Ok(file_name) = entry.file_name().into_string() {
                if file_name.starts_with("neoforge-") {
                    let potential_json = entry.path().join(format!("{}.json", file_name));
                    if potential_json.exists() {
                        neoforge_path = Some(potential_json);
                        // Нашли валидный файл NeoForge, берём последний найденный (самый свежий)
                        // Found a valid NeoForge file, taking the last one found (the newest)
                    }
                }
            }
        }
    }
    
    // Если NeoForge не установлен, играть нельзя — возвращаем ошибку
    // If NeoForge is not installed, the game cannot be played — return an error
    let neoforge_path = neoforge_path.ok_or_else(|| anyhow!("Could not find neoforge version folder with valid json in versions/"))?;

    // Читаем манифесты в строки и парсим как JSON-объекты
    // Read manifests into strings and parse them as JSON objects
    let vanilla_str = std::fs::read_to_string(&vanilla_path)
        .map_err(|e| anyhow!("Failed to read vanilla manifest: {}", e))?;
    let neoforge_str = std::fs::read_to_string(&neoforge_path)
        .map_err(|e| anyhow!("Failed to read neoforge manifest: {}", e))?;

    let neoforge: serde_json::Value = serde_json::from_str(&neoforge_str)?;
    let vanilla: serde_json::Value = serde_json::from_str(&vanilla_str)?;

    // Базовые пути для игры
    // Base paths for the game
    let library_dir = game_dir.join("libraries");
    let natives_dir = game_dir.join("versions").join("1.21.1").join("natives");
    let assets_root = game_dir.join("assets");
    
    // Получаем версию ассетов из ванильного манифеста (обычно "17" для 1.21.x)
    // Get the assets version from the vanilla manifest (usually "17" for 1.21.x)
    let assets_index_name = vanilla["assetIndex"]["id"]
        .as_str()
        .unwrap_or("17")
        .to_string();
        
    // Разделитель classpath отличается на Windows (;) и Unix (:)
    // The classpath separator differs between Windows (;) and Unix (:)
    let cp_sep = if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    };
    
    // Официальный Java OfflinePlayer UUID по никнейму игрока для работы скинов
    // Official Java OfflinePlayer UUID for skin restoration mods & plugins
    let generated_offline = generate_offline_player_uuid(username);
    let auth_uuid = uuid
        .unwrap_or(&generated_offline)
        .to_string();

    let client_jar = game_dir.join("versions").join("1.21.1").join("1.21.1.jar");
    if !client_jar.exists() {
        return Err(anyhow!("Client JAR not found at {}", client_jar.display()));
    }

    // Собираем Classpath из обоих манифестов
    // Build Classpath from both manifests
    // В classpath_entries кладем пути к .jar файлам всех нужных библиотек
    // Add paths to .jar files of all required libraries into classpath_entries
    let mut classpath_entries: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new(); // Для дедупликации
    
    // Сначала добавляем главный JAR-файл игры
    // First, add the main game JAR file
    seen.insert(client_jar.to_string_lossy().to_string());
    classpath_entries.push(client_jar.clone());

    // Проходимся сначала по библиотекам NeoForge, затем по Vanilla
    // Iterate first over NeoForge libraries, then Vanilla
    for libs_json in [&neoforge["libraries"], &vanilla["libraries"]] {
        let Some(libs) = libs_json.as_array() else {
            continue;
        };
        for lib in libs {
            // Проверяем правила (rules) — например, библиотека нужна только под macOS
            // Check rules — e.g., a library might only be needed on macOS
            if let Some(rules) = lib.get("rules") {
                if !should_include(rules, os, &HashMap::new())? {
                    continue;
                }
            }
            // Формируем путь и добавляем в список, если файл реально существует на диске
            // Construct the path and add it to the list if the file actually exists on disk
            if let Some(path) = lib
                .get("downloads")
                .and_then(|d| d.get("artifact"))
                .and_then(|a| a.get("path"))
                .and_then(|p| p.as_str())
            {
                let full = library_dir.join(path);
                if full.exists() {
                    let s = full.to_string_lossy().to_string();
                    if seen.insert(s) {
                        classpath_entries.push(full);
                    }
                }
            }
        }
    }

    // Распаковываем нативные библиотеки (DLL, SO) из JAR-архивов в отдельную папку
    // Extract native libraries (DLL, SO) from JAR archives into a separate folder
    prepare_natives(&vanilla, &neoforge, &library_dir, &natives_dir, os)?;

    // Поиск аргумента module-path (-p) в манифесте NeoForge. 
    // Search for the module-path argument (-p) in the NeoForge manifest.
    // Начиная с 1.17, Forge/NeoForge загружает игру через Java Modules (Jigsaw)
    // Starting with 1.17, Forge/NeoForge loads the game via Java Modules (Jigsaw)
    let mut neoforge_module_path = None;
    if let Some(arr) = neoforge["arguments"]["jvm"].as_array() {
        let mut i = 0;
        while i < arr.len() {
            if let Some(s) = arr[i].as_str() {
                if s == "-p" || s == "--module-path" {
                    if i + 1 < arr.len() {
                        if let Some(v) = arr[i + 1].as_str() {
                            neoforge_module_path = Some(v.to_string());
                        }
                    }
                    i += 2;
                    continue;
                }
            }
            i += 1;
        }
    }
    let neoforge_module_path = neoforge_module_path
        .ok_or_else(|| anyhow!("Could not find -p argument in NeoForge manifest"))?;

    // Склеиваем список путей classpath в одну строку (через ';' или ':')
    // Concatenate the list of classpath paths into a single string (using ';' or ':')
    let classpath_str = classpath_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(cp_sep);

    // Словарь переменных (подстановок) для замены ${переменная} в JSON-строках Mojang
    // Dictionary of variables (substitutions) to replace ${variable} in Mojang JSON strings
    let mut subs = HashMap::new();
    subs.insert("library_directory".to_string(), path_to_string(&library_dir));
    subs.insert("classpath_separator".to_string(), cp_sep.to_string());
    subs.insert("version_name".to_string(), "1.21.1".to_string());
    tracing::info!("[LAUNCHER] Natives directory: {}", path_to_string(&natives_dir));
    subs.insert("natives_directory".to_string(), path_to_string(&natives_dir));
    subs.insert("game_directory".to_string(), path_to_string(game_dir));
    subs.insert("assets_root".to_string(), path_to_string(&assets_root));
    subs.insert("assets_index_name".to_string(), assets_index_name);
    subs.insert("auth_player_name".to_string(), username.to_string());
    subs.insert("auth_uuid".to_string(), auth_uuid);
    // Токен для оффлайн аккаунта равен 0
    subs.insert("auth_access_token".to_string(), "0".to_string());
    subs.insert("clientid".to_string(), String::new());
    subs.insert("auth_xuid".to_string(), String::new());
    subs.insert("user_type".to_string(), "mojang".to_string()); // Тип аккаунта
    subs.insert("version_type".to_string(), "release".to_string());
    subs.insert("launcher_name".to_string(), launcher_name.to_string());
    subs.insert("launcher_version".to_string(), launcher_version.to_string());
    subs.insert("classpath".to_string(), classpath_str.clone());
    subs.insert("resolution_width".to_string(), width.to_string());
    subs.insert("resolution_height".to_string(), height.to_string());

    // Функция-замыкание, которая заменяет все ${key} в строке на значения из словаря `subs`
    // Closure function that replaces all ${key} in a string with values from the `subs` dictionary
    let substitute = |s: &str| -> String {
        let mut res = s.to_string();
        for (k, v) in &subs {
            res = res.replace(&format!("${{{}}}", k), v);
        }
        res
    };

    // Точно настроенные JVM аргументы для Java 21 (Temurin 21.0.11) + NeoForge 1.21.1
    // Динамические `_java_args` из серверных настроек полностью ИГНОРИРУЮТСЯ,
    // чтобы предотвратить конфликты с устаревшими флагами.
    let mut jvm_args: Vec<String> = vec![
        format!("-Xmx{}M", ram_mb), // Максимум ОЗУ в мегабайтах
        format!("-Xms{}M", ram_mb), // Выделение стартовой памяти равным объемом
    ];

    if ram_mb < 4096 {
        // 3 ГБ (Экстремальная экономия — Shenandoah GC)
        jvm_args.extend(vec![
            "-XX:+UseShenandoahGC".into(),
            "-XX:+UnlockExperimentalVMOptions".into(),
            "-XX:+AlwaysPreTouch".into(),
            "-XX:+DisableExplicitGC".into(),
            "-XX:+PerfDisableSharedMem".into(),
            "-XX:ShenandoahGCHeuristics=adaptive".into(),
            "-XX:ShenandoahAllocationThreshold=20".into(),
        ]);
    } else if ram_mb < 5120 {
        // 4 ГБ (Жесткие ограничения — Агрессивный G1GC)
        jvm_args.extend(vec![
            "-XX:+UseG1GC".into(),
            "-XX:+ParallelRefProcEnabled".into(),
            "-XX:MaxGCPauseMillis=150".into(),
            "-XX:+UnlockExperimentalVMOptions".into(),
            "-XX:+DisableExplicitGC".into(),
            "-XX:+AlwaysPreTouch".into(),
            "-XX:G1NewSizePercent=20".into(),
            "-XX:G1MaxNewSizePercent=30".into(),
            "-XX:G1HeapRegionSize=4M".into(),
            "-XX:G1ReservePercent=10".into(),
            "-XX:InitiatingHeapOccupancyPercent=15".into(),
            "-XX:SurvivorRatio=32".into(),
            "-XX:+PerfDisableSharedMem".into(),
        ]);
    } else if ram_mb < 6144 {
        // 5 ГБ (Золотой стандарт — Модернизированный G1GC Aikar)
        jvm_args.extend(vec![
            "-XX:+UseG1GC".into(),
            "-XX:+ParallelRefProcEnabled".into(),
            "-XX:MaxGCPauseMillis=200".into(),
            "-XX:+UnlockExperimentalVMOptions".into(),
            "-XX:+DisableExplicitGC".into(),
            "-XX:+AlwaysPreTouch".into(),
            "-XX:G1NewSizePercent=30".into(),
            "-XX:G1MaxNewSizePercent=40".into(),
            "-XX:G1HeapRegionSize=8M".into(),
            "-XX:G1ReservePercent=20".into(),
            "-XX:G1HeapWastePercent=5".into(),
            "-XX:G1MixedGCCountTarget=4".into(),
            "-XX:InitiatingHeapOccupancyPercent=15".into(),
            "-XX:G1MixedGCLiveThresholdPercent=90".into(),
            "-XX:G1RSetUpdatingPauseTimePercent=5".into(),
            "-XX:SurvivorRatio=32".into(),
            "-XX:+PerfDisableSharedMem".into(),
            "-XX:MaxTenuringThreshold=1".into(),
        ]);
    } else {
        // 6 ГБ и выше (Высокая производительность — Generational ZGC)
        jvm_args.extend(vec![
            "-XX:+UseZGC".into(),
            "-XX:+ZGenerational".into(),
            "-XX:+AlwaysPreTouch".into(),
            "-XX:+DisableExplicitGC".into(),
            "-XX:+PerfDisableSharedMem".into(),
        ]);
    }

    // Общие оптимизации системных свойств Java 21 и защита от инжекторов для всех профилей RAM
    jvm_args.extend(vec![
        "-XX:+UseStringDeduplication".into(), // Экономия 10-15% ОЗУ на повторяющихся строках
        "-Dfile.encoding=UTF-8".into(),      // Принудительный UTF-8
        "-Dio.netty.allocator.type=pooled".into(), // Пулирование сетевых буферов Netty
        "-Dsun.rmi.dgc.client.gcInterval=3600000".into(),
        "-Dsun.rmi.dgc.server.gcInterval=3600000".into(),
        "-Djava.rmi.server.useCodebaseOnly=true".into(),
        "-Dcom.sun.jndi.rmi.object.trustURLCodebase=false".into(),
        "-Dcom.sun.jndi.cosnaming.object.trustURLCodebase=false".into(),
        "-Dlog4j2.formatMsgNoLookups=true".into(), // Защита Log4Shell
        "-Djava.awt.headless=false".into(),
        "-Dcom.sun.management.jmxremote=false".into(), // Отключение JMX удаленного управления
        format!("-Dminecraft.client.jar={}", path_to_string(&client_jar)),
        "-Dfml.ignoreInvalidMinecraftCertificates=true".into(),
        "-Dfml.ignorePatchDiscrepancies=true".into(),
        format!("-DlegacyClassPath={}", classpath_str),
        format!("-Djava.library.path={}", path_to_string(&natives_dir)),
        format!("-Dorg.lwjgl.librarypath={}", path_to_string(&natives_dir)),
    ]);

    if let Some(flag) = crate::minecraft::net_stack::prefer_ipv4_flag(jvm_ipv4_setting) {
        jvm_args.push(flag);
    }

    // Добавляем Module Path аргументы для NeoForge
    // Add Module Path arguments for NeoForge
    jvm_args.push("-p".into());
    jvm_args.push(substitute(&neoforge_module_path));

    // Добавляем оставшиеся JVM аргументы из манифеста NeoForge (исключая уже добавленный -p)
    // Add the remaining JVM arguments from the NeoForge manifest (excluding the already added -p)
    if let Some(arr) = neoforge["arguments"]["jvm"].as_array() {
        let mut i = 0;
        while i < arr.len() {
            if let Some(s) = arr[i].as_str() {
                if s == "-p" || s == "--module-path" {
                    i += 2; // Пропускаем сам ключ и его значение / Skip the key and its value
                    continue;
                }
                jvm_args.push(substitute(s));
            }
            i += 1;
        }
    }

    // Добавляем JVM аргументы из ванильного манифеста, применяя правила
    // Add JVM arguments from the vanilla manifest, applying rules
    if let Some(arr) = vanilla["arguments"]["jvm"].as_array() {
        for arg in arr {
            match arg {
                serde_json::Value::String(s) => {
                    // Просто строка - добавляем
                    // Just a string - add it
                    jvm_args.push(substitute(s));
                }
                serde_json::Value::Object(obj) => {
                    // Объект с правилами включения (например, специфичные флаги macOS)
                    // Object with inclusion rules (e.g., macOS-specific flags)
                    if let (Some(rules), Some(value)) = (obj.get("rules"), obj.get("value")) {
                        if should_include(rules, os, &HashMap::new())? {
                            match value {
                                serde_json::Value::String(s) => {
                                    jvm_args.push(substitute(s));
                                }
                                serde_json::Value::Array(arr) => {
                                    for v in arr {
                                        if let serde_json::Value::String(s) = v {
                                            jvm_args.push(substitute(s));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Подключение XML-конфига для логирования log4j2 (если есть в манифесте)
    // Include the XML config for log4j2 logging (if present in the manifest)
    if let Some(logging) = vanilla.get("logging") {
        if let Some(client) = logging.get("client") {
            if let Some(arg) = client.get("argument").and_then(|a| a.as_str()) {
                if let Some(file_id) = client
                    .get("file")
                    .and_then(|f| f.get("id"))
                    .and_then(|id| id.as_str())
                {
                    let log_config = assets_root.join("log_configs").join(file_id);
                    jvm_args.push(arg.replace("${path}", &path_to_string(&log_config)));
                }
            }
        }
    }

    // Собираем аргументы для самой игры (Game Arguments)
    // Collect arguments for the game itself (Game Arguments)
    let mut game_args: Vec<String> = Vec::new();

    // Сначала NeoForge (например --launchTarget, --fml.neoforgeVersion)
    // First NeoForge (e.g., --launchTarget, --fml.neoforgeVersion)
    if let Some(arr) = neoforge["arguments"]["game"].as_array() {
        for arg in arr {
            if let Some(s) = arg.as_str() {
                game_args.push(substitute(s));
            }
        }
    }

    // Затем Vanilla (например --username, --version)
    // Then Vanilla (e.g., --username, --version)
    if let Some(arr) = vanilla["arguments"]["game"].as_array() {
        for arg in arr {
            match arg {
                serde_json::Value::String(s) => {
                    game_args.push(substitute(s));
                }
                serde_json::Value::Object(obj) => {
                    if let (Some(rules), Some(value)) = (obj.get("rules"), obj.get("value")) {
                        if should_include(rules, os, &HashMap::new())? {
                            match value {
                                serde_json::Value::String(s) => game_args.push(substitute(s)),
                                serde_json::Value::Array(arr) => {
                                    for v in arr {
                                        if let serde_json::Value::String(s) = v {
                                            game_args.push(substitute(s));
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }

    // Получаем класс входа (Main Class). Для NeoForge это BootstrapLauncher
    // Get the entry class (Main Class). For NeoForge this is BootstrapLauncher
    let main_class = neoforge["mainClass"]
        .as_str()
        .unwrap_or("cpw.mods.bootstraplauncher.BootstrapLauncher")
        .to_string();

    // Применяем флаг полного экрана, если запрошено пользователем
    // Apply the fullscreen flag if requested by the user
    if fullscreen {
        game_args.push("--fullscreen".into());
    }

    // Сборка финального списка аргументов для std::process::Command
    // Build the final list of arguments for std::process::Command
    // Формат: java [JVM_ARGS] MainClass [GAME_ARGS]
    // Format: java [JVM_ARGS] MainClass [GAME_ARGS]
    let mut command = vec![java_path.to_string()];
    command.extend(jvm_args);
    command.push(main_class);
    command.extend(game_args);

    Ok(command)
}

// ─── Распаковка Нативов (Natives) ───────────────────────────────────────────

/// Подготавливает папку natives, удаляя старую и распаковывая .dll/.so/.dylib
/// Prepares the natives folder by removing the old one and extracting .dll/.so/.dylib
/// файлы из JAR-архивов нужных библиотек для текущей ОС (LWJGL и т.д.).
/// files from JAR archives of required libraries for the current OS (LWJGL, etc.).
fn prepare_natives(
    vanilla: &serde_json::Value,
    neoforge: &serde_json::Value,
    library_dir: &Path,
    natives_dir: &Path,
    os: Os,
) -> Result<()> {
    // Очищаем папку natives перед каждым запуском
    // Clear the natives folder before each launch
    if natives_dir.exists() {
        std::fs::remove_dir_all(natives_dir)?;
    }
    std::fs::create_dir_all(natives_dir)?;

    let os_tag = match os {
        Os::Linux => "natives-linux",
        Os::Windows => "natives-windows",
        Os::Mac => "natives-macos",
    };

    // Шаг 1: собираем разрешённые версии нативов из манифестов.
    // Step 1: collect allowed native versions from the manifests.
    // Это важно, чтобы случайно не распаковать устаревшие версии библиотек,
    // This is important to avoid accidentally extracting outdated versions of libraries
    // лежащие в кеше libraries.
    // sitting in the libraries cache.
    // Пример словаря: "org.lwjgl:lwjgl" → "3.3.3"
    // Dictionary example: "org.lwjgl:lwjgl" → "3.3.3"
    let mut allowed_versions: HashMap<String, String> = HashMap::new();

    for manifest in [vanilla, neoforge] {
        let Some(libs) = manifest["libraries"].as_array() else {
            continue;
        };
        for lib in libs {
            // Проверка: нужно ли использовать либу на этой ОС
            // Check: should the library be used on this OS
            if let Some(rules) = lib.get("rules") {
                if !should_include(rules, os, &HashMap::new()).unwrap_or(false) {
                    continue;
                }
            }
            if let Some(name) = lib["name"].as_str() {
                // name имеет формат: "group:artifact:version"
                // name is in the format: "group:artifact:version"
                let parts: Vec<&str> = name.splitn(3, ':').collect();
                if parts.len() >= 3 {
                    // Запоминаем разрешенную версию по ключу "group:artifact"
                    // Remember the allowed version by the "group:artifact" key
                    let version = parts[2].split(':').next().unwrap_or(parts[2]).to_string();
                    let key = format!("{}:{}", parts[0], parts[1]);
                    allowed_versions.insert(key, version);
                }
            }
        }
    }

    // Шаг 2: сканируем все подпапки libraries/ и извлекаем нативы из JAR нужной версии
    // Step 2: scan all subfolders in libraries/ and extract natives from the JAR of the required version
    scan_and_extract_all_natives(
        library_dir,
        natives_dir,
        os_tag,
        &allowed_versions,
    )?;

    tracing::info!("[LAUNCHER] natives dir after extraction:");
    if let Ok(entries) = std::fs::read_dir(natives_dir) {
        for e in entries.flatten() {
            tracing::info!("  {}", e.file_name().to_string_lossy());
        }
    }

    Ok(())
}

/// Рекурсивно проходит по папке libraries/ и ищет JAR файлы, содержащие "natives-{os}".
/// Recursively iterates through the libraries/ folder and looks for JAR files containing "natives-{os}".
fn scan_and_extract_all_natives(
    root: &Path,
    natives_dir: &Path,
    os_tag: &str,
    allowed_versions: &HashMap<String, String>,
) -> Result<()> {
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let _ = scan_and_extract_all_natives(&path, natives_dir, os_tag, allowed_versions);
            } else if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some("jar") {
                let file_name = path.file_name().unwrap_or_default().to_string_lossy();
                // Если имя JAR'ника указывает, что он содержит нативы для нашей ОС
                // If the JAR's name indicates that it contains natives for our OS
                if file_name.contains(os_tag) {
                    let mut allowed = false;
                    // Проверяем, является ли версия в имени файла разрешенной
                    // Check if the version in the filename is allowed
                    for version in allowed_versions.values() {
                        if file_name.contains(version) {
                            allowed = true;
                            break;
                        }
                    }
                    if allowed || allowed_versions.is_empty() {
                        tracing::info!("[LAUNCHER] Извлечение нативов из {}", file_name);
                        match extract_native_jar(&path, natives_dir) {
                            Ok(n) => tracing::info!("[LAUNCHER]   -> Распаковано {} файлов", n),
                            Err(e) => tracing::error!("[LAUNCHER]   -> ОШИБКА: {}", e),
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

/// Распаковывает .dll, .so и .dylib файлы из ZIP (JAR) архива в папку natives.
/// Extracts .dll, .so, and .dylib files from a ZIP (JAR) archive to the natives folder.
fn extract_native_jar(jar_path: &Path, natives_dir: &Path) -> Result<usize> {
    let file = File::open(jar_path)?;
    let mut archive = zip::ZipArchive::new(file)?;
    let mut count = 0;

    for i in 0..archive.len() {
        let mut entry = match archive.by_index(i) {
            Ok(e) => e,
            Err(_) => continue,
        };
        if entry.is_dir() {
            continue;
        }

        let name = entry.name().replace('\\', "/");
        // Распаковываем только бинарные динамические библиотеки
        // Extract only binary dynamic libraries
        if !name.ends_with(".so") && !name.ends_with(".dll") && !name.ends_with(".dylib") {
            continue;
        }

        let file_name = match name.rsplit('/').next() {
            Some(n) if !n.is_empty() => n,
            _ => continue,
        };

        let out_path = natives_dir.join(file_name);
        let mut out = File::create(&out_path)?;
        io::copy(&mut entry, &mut out)?;
        count += 1;

        // Даем права на исполнение библиотекам на Unix системах
        // Grant execution permissions to libraries on Unix systems
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&out_path, std::fs::Permissions::from_mode(0o755));
        }
    }

    Ok(count)
}

// ─── Вспомогательные функции (Helpers) ───────────────────────────────────────

/// Проверяет правила Mojang (rules). Возвращает true, если элемент должен быть 
/// Checks Mojang rules. Returns true if the element should be
/// включён для текущей ОС.
/// included for the current OS.
fn should_include(
    rules: &serde_json::Value,
    os: Os,
    features: &HashMap<String, bool>,
) -> Result<bool> {
    let rules = rules.as_array().ok_or_else(|| anyhow!("rules not array"))?;
    let mut allowed = false;

    for rule_val in rules {
        let rule = rule_val
            .as_object()
            .ok_or_else(|| anyhow!("rule not object"))?;
        let action = rule
            .get("action")
            .and_then(|a| a.as_str())
            .unwrap_or("allow");
        let mut matches = true;

        if let Some(os_rule) = rule.get("os") {
            let os_obj = os_rule
                .as_object()
                .ok_or_else(|| anyhow!("os rule not object"))?;
            if let Some(name_v) = os_obj.get("name").and_then(|n| n.as_str()) {
                matches &= match os {
                    Os::Windows => name_v == "windows",
                    Os::Linux => name_v == "linux",
                    Os::Mac => name_v == "osx",
                };
            }
            if let Some(arch) = os_obj.get("arch").and_then(|a| a.as_str()) {
                let current_arch = if cfg!(target_arch = "x86") {
                    "x86"
                } else if cfg!(target_arch = "x86_64") {
                    "x86_64"
                } else {
                    std::env::consts::ARCH
                };
                matches &= current_arch == arch;
            }
        }

        if let Some(feat_rule) = rule.get("features") {
            let feat_obj = feat_rule
                .as_object()
                .ok_or_else(|| anyhow!("features not object"))?;
            for (feat, required) in feat_obj {
                let required = required.as_bool().unwrap_or(false);
                let has = features.get(feat).copied().unwrap_or(false);
                matches &= has == required;
            }
        }

        if matches {
            allowed = action == "allow";
        }
    }

    Ok(allowed)
}

fn path_to_string(path: &Path) -> String {
    path.to_str().unwrap_or("").to_string()
}

#[cfg(test)]
mod jvm_flag_tests {
    use crate::minecraft::net_stack::{prefer_ipv4_flag, PREFER_IPV4_FLAG};

    #[test]
    fn command_builder_never_hardcodes_the_stack_flag() {
        let source = include_str!("launch.rs");
        assert!(
            !source.contains("\"-Djava.net.preferIPv4Stack=true\""),
            "флаг стека должен приходить только из net_stack::prefer_ipv4_flag"
        );
        assert!(source.contains("net_stack::prefer_ipv4_flag(jvm_ipv4_setting)"));
    }

    #[test]
    fn default_setting_keeps_the_flag_on_a_machine_with_ipv4() {
        assert_eq!(prefer_ipv4_flag(""), Some(PREFER_IPV4_FLAG.to_string()));
    }
}
