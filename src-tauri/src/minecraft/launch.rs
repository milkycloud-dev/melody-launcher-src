// =============================================================================
// Модуль запуска игры / Game Launch Module
// =============================================================================
//
// Отвечает за:
// - Чтение манифестов Minecraft (Vanilla) и NeoForge (JSON)
// - Построение правильного classpath из установленных библиотек и ядра игры
// - Формирование аргументов запуска JVM (включая подстановку переменных)
// - Распаковку нативных библиотек (natives - .dll, .so, .dylib)
// =============================================================================

use anyhow::{anyhow, Result};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

/// Перечисление поддерживаемых операционных систем
#[derive(Debug, Clone, Copy, PartialEq)]
enum Os {
    Windows,
    Linux,
    Mac,
}

/// Строит финальный список аргументов командной строки для запуска процесса `java`.
/// Собирает JVM аргументы и аргументы самой игры из JSON манифестов (vanilla + neoforge).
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
    java_args: &str,
) -> Result<Vec<String>> {
    // Определяем текущую ОС для применения правильных правил (rules) из JSON-манифеста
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
    let vanilla_path = game_dir.join("versions").join("1.21.1").join("1.21.1.json");
    
    // Динамический поиск папки и JSON файла NeoForge.
    // NeoForge может менять версию патча, поэтому мы ищем по префиксу "neoforge-"
    let mut neoforge_path = None;
    if let Ok(entries) = std::fs::read_dir(game_dir.join("versions")) {
        for entry in entries.flatten() {
            if let Ok(file_name) = entry.file_name().into_string() {
                if file_name.starts_with("neoforge-") {
                    let potential_json = entry.path().join(format!("{}.json", file_name));
                    if potential_json.exists() {
                        neoforge_path = Some(potential_json);
                        // Нашли валидный файл NeoForge, берём последний найденный (самый свежий)
                    }
                }
            }
        }
    }
    
    // Если NeoForge не установлен, играть нельзя — возвращаем ошибку
    let neoforge_path = neoforge_path.ok_or_else(|| anyhow!("Could not find neoforge version folder with valid json in versions/"))?;

    // Читаем манифесты в строки и парсим как JSON-объекты
    let vanilla_str = std::fs::read_to_string(&vanilla_path)
        .map_err(|e| anyhow!("Failed to read vanilla manifest: {}", e))?;
    let neoforge_str = std::fs::read_to_string(&neoforge_path)
        .map_err(|e| anyhow!("Failed to read neoforge manifest: {}", e))?;

    let neoforge: serde_json::Value = serde_json::from_str(&neoforge_str)?;
    let vanilla: serde_json::Value = serde_json::from_str(&vanilla_str)?;

    // Базовые пути для игры
    let library_dir = game_dir.join("libraries");
    let natives_dir = game_dir.join("versions").join("1.21.1").join("natives");
    let assets_root = game_dir.join("assets");
    
    // Получаем версию ассетов из ванильного манифеста (обычно "17" для 1.21.x)
    let assets_index_name = vanilla["assetIndex"]["id"]
        .as_str()
        .unwrap_or("17")
        .to_string();
        
    // Разделитель classpath отличается на Windows (;) и Unix (:)
    let cp_sep = if cfg!(target_os = "windows") {
        ";"
    } else {
        ":"
    };
    
    // Дефолтный (пиратский) UUID, если авторизация через сервер выключена
    let auth_uuid = uuid
        .unwrap_or("00000000-0000-0000-0000-000000000000")
        .to_string();

    let client_jar = game_dir.join("versions").join("1.21.1").join("1.21.1.jar");
    if !client_jar.exists() {
        return Err(anyhow!("Client JAR not found at {}", client_jar.display()));
    }

    // Собираем Classpath из обоих манифестов
    // В classpath_entries кладем пути к .jar файлам всех нужных библиотек
    let mut classpath_entries: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new(); // Для дедупликации
    
    // Сначала добавляем главный JAR-файл игры
    seen.insert(client_jar.to_string_lossy().to_string());
    classpath_entries.push(client_jar.clone());

    // Проходимся сначала по библиотекам NeoForge, затем по Vanilla
    for libs_json in [&neoforge["libraries"], &vanilla["libraries"]] {
        let Some(libs) = libs_json.as_array() else {
            continue;
        };
        for lib in libs {
            // Проверяем правила (rules) — например, библиотека нужна только под macOS
            if let Some(rules) = lib.get("rules") {
                if !should_include(rules, os, &HashMap::new())? {
                    continue;
                }
            }
            // Формируем путь и добавляем в список, если файл реально существует на диске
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
    prepare_natives(&vanilla, &neoforge, &library_dir, &natives_dir, os)?;

    // Поиск аргумента module-path (-p) в манифесте NeoForge. 
    // Начиная с 1.17, Forge/NeoForge загружает игру через Java Modules (Jigsaw)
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
    let classpath_str = classpath_entries
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(cp_sep);

    // Словарь переменных (подстановок) для замены ${переменная} в JSON-строках Mojang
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
    let substitute = |s: &str| -> String {
        let mut res = s.to_string();
        for (k, v) in &subs {
            res = res.replace(&format!("${{{}}}", k), v);
        }
        res
    };

    // Базовые аргументы JVM для оптимизации (Сборщик мусора ZGC)
    let mut jvm_args: Vec<String> = vec![
        format!("-Xmx{}M", ram_mb),         // Максимум ОЗУ
        "-Xms512M".into(),                  // Минимум ОЗУ
        "-XX:+UseZGC".into(),               // Современный GC для минимизации лагов
        "-XX:+ZGenerational".into(),        // Поколенческий ZGC (Java 21)
        "-XX:+UnlockExperimentalVMOptions".into(),
        "-XX:+DisableExplicitGC".into(),
        "-XX:+AlwaysPreTouch".into(),       // Выделяет всю память при старте
        "-XX:+ParallelRefProcEnabled".into(),
        "-XX:MaxInlineLevel=15".into(),
        "-Dfile.encoding=UTF-8".into(),     // Принудительно UTF-8
        "-Djava.rmi.server.useCodebaseOnly=true".into(),
        "-Dcom.sun.jndi.rmi.object.trustURLCodebase=false".into(),
        "-Dcom.sun.jndi.cosnaming.object.trustURLCodebase=false".into(),
        "-Dlog4j2.formatMsgNoLookups=true".into(), // Защита от Log4Shell (CVE-2021-44228)
        "-Djava.awt.headless=false".into(),
        "-Djava.net.preferIPv4Stack=true".into(), // Избегаем проблем с IPv6 серверами
        format!("-Dminecraft.client.jar={}", path_to_string(&client_jar)),
        "-Dfml.ignoreInvalidMinecraftCertificates=true".into(), // Отключаем проверку подписей Forge
        "-Dfml.ignorePatchDiscrepancies=true".into(),
        format!("-DlegacyClassPath={}", classpath_str), // Передаем classpath в Forge
        format!("-Djava.library.path={}", path_to_string(&natives_dir)), // Путь к распакованным нативам
        format!("-Dorg.lwjgl.librarypath={}", path_to_string(&natives_dir)),
    ];

    // Добавляем Module Path аргументы для NeoForge
    jvm_args.push("-p".into());
    jvm_args.push(substitute(&neoforge_module_path));

    // Добавляем оставшиеся JVM аргументы из манифеста NeoForge (исключая уже добавленный -p)
    if let Some(arr) = neoforge["arguments"]["jvm"].as_array() {
        let mut i = 0;
        while i < arr.len() {
            if let Some(s) = arr[i].as_str() {
                if s == "-p" || s == "--module-path" {
                    i += 2; // Пропускаем сам ключ и его значение
                    continue;
                }
                jvm_args.push(substitute(s));
            }
            i += 1;
        }
    }

    // Добавляем JVM аргументы из ванильного манифеста, применяя правила
    if let Some(arr) = vanilla["arguments"]["jvm"].as_array() {
        for arg in arr {
            match arg {
                serde_json::Value::String(s) => {
                    // Просто строка - добавляем
                    jvm_args.push(substitute(s));
                }
                serde_json::Value::Object(obj) => {
                    // Объект с правилами включения (например, специфичные флаги macOS)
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
    let mut game_args: Vec<String> = Vec::new();

    // Сначала NeoForge (например --launchTarget, --fml.neoforgeVersion)
    if let Some(arr) = neoforge["arguments"]["game"].as_array() {
        for arg in arr {
            if let Some(s) = arg.as_str() {
                game_args.push(substitute(s));
            }
        }
    }

    // Затем Vanilla (например --username, --version)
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
    let main_class = neoforge["mainClass"]
        .as_str()
        .unwrap_or("cpw.mods.bootstraplauncher.BootstrapLauncher")
        .to_string();

    // Применяем флаг полного экрана, если запрошено пользователем
    if fullscreen {
        game_args.push("--fullscreen".into());
    }

    // Сборка финального списка аргументов для std::process::Command
    // Формат: java [JVM_ARGS] MainClass [GAME_ARGS]
    let mut command = vec![java_path.to_string()];
    command.extend(jvm_args);
    command.push(main_class);
    command.extend(game_args);

    Ok(command)
}

// ─── Распаковка Нативов (Natives) ───────────────────────────────────────────

/// Подготавливает папку natives, удаляя старую и распаковывая .dll/.so/.dylib
/// файлы из JAR-архивов нужных библиотек для текущей ОС (LWJGL и т.д.).
fn prepare_natives(
    vanilla: &serde_json::Value,
    neoforge: &serde_json::Value,
    library_dir: &Path,
    natives_dir: &Path,
    os: Os,
) -> Result<()> {
    // Очищаем папку natives перед каждым запуском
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
    // Это важно, чтобы случайно не распаковать устаревшие версии библиотек,
    // лежащие в кеше libraries.
    // Пример словаря: "org.lwjgl:lwjgl" → "3.3.3"
    let mut allowed_versions: HashMap<String, String> = HashMap::new();

    for manifest in [vanilla, neoforge] {
        let Some(libs) = manifest["libraries"].as_array() else {
            continue;
        };
        for lib in libs {
            // Проверка: нужно ли использовать либу на этой ОС
            if let Some(rules) = lib.get("rules") {
                if !should_include(rules, os, &HashMap::new()).unwrap_or(false) {
                    continue;
                }
            }
            if let Some(name) = lib["name"].as_str() {
                // name имеет формат: "group:artifact:version"
                let parts: Vec<&str> = name.splitn(3, ':').collect();
                if parts.len() >= 3 {
                    // Запоминаем разрешенную версию по ключу "group:artifact"
                    let version = parts[2].split(':').next().unwrap_or(parts[2]).to_string();
                    let key = format!("{}:{}", parts[0], parts[1]);
                    allowed_versions.insert(key, version);
                }
            }
        }
    }

    // Шаг 2: сканируем все подпапки libraries/ и извлекаем нативы из JAR нужной версии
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
                if file_name.contains(os_tag) {
                    let mut allowed = false;
                    // Проверяем, является ли версия в имени файла разрешенной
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
/// включён для текущей ОС.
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
