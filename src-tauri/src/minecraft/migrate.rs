// =============================================================================
// Умная миграция v2.0.0/v2.1.0 -> v3.0.0 / Smart v2 -> v3 migration
// =============================================================================
//
// Вместо полного перекачивания клиента лаунчер:
//   1. Определяет легаси-установку (старые маркеры, runtime/java, .tmp_*-архивы,
//      отсутствие лок-файла .v3_migrated);
//   2. Локально распаковывает оставшиеся легаси-архивы модов/конфигов;
//   3. Переорганизует структуру под v3 (удаляет устаревший JDK runtime/java);
//   4. Строит локальную таблицу SHA-256 (кэш .v3_hash_cache.json);
//   5. Сеет маркеры архивов, чтобы существующие assets/libraries/versions
//      НЕ перекачивались, а дальше сработал обычный delta-sync;
//   6. Пользовательские папки (saves/, screenshots/, resourcepacks/,
//      shaderpacks/, options.txt) строго исключены из любых операций.
//
// Лок-файл .v3_migrated записывается ПОСЛЕ первого успешного полного sync
// (см. main.rs), чтобы прерванная миграция повторилась при следующем запуске.
//
// Instead of a full re-download the launcher detects a legacy install, unpacks
// leftover legacy archives locally, reorganizes into the v3 layout, builds a
// local SHA-256 table, seeds archive markers so existing assets/libraries/
// versions are NOT re-downloaded, then lets the normal delta-sync take over.
// User folders are strictly excluded. The .v3_migrated lockfile is written
// only after the first fully successful sync.
// =============================================================================

use crate::minecraft::sync::{
    extract_zip, is_protected, load_archive_markers, save_archive_markers, HashCache, IndexV3,
    V3_LOCKFILE,
};
use std::path::Path;
use tauri::AppHandle;
use tokio::fs;

/// Легаси-архивы, которые старые версии лаунчера могли оставить в корне игры.
/// Legacy archives older launcher versions could leave in the game root.
const LEGACY_ARCHIVES: &[&str] = &[
    "client-config.zip",
    "config.zip",
    "mods.zip",
];

/// Ключевые элементы для сеяния маркеров архивов: если каталог уже распакован
/// старым лаунчером, повторная загрузка не нужна.
/// Key items for archive marker seeding: if the folder was already extracted by
/// the old launcher, no re-download is needed.
fn archive_seed_probe(name: &str) -> Option<&'static [&'static str]> {
    match name.rsplit('/').next().unwrap_or(name) {
        "assets.zip" => Some(&["assets/indexes", "assets/objects"]),
        "libraries.zip" => Some(&["libraries/com", "libraries/org"]),
        "versions.zip" => Some(&["versions/1.21.1/1.21.1.jar"]),
        "shaderpacks.zip" => Some(&["shaderpacks"]),
        _ => None,
    }
}

/// Проверка: установлен ли лок-файл v3.
/// Check: is the v3 lockfile present.
pub fn is_migrated(game_dir: &Path) -> bool {
    game_dir.join(V3_LOCKFILE).is_file()
}

/// Записать лок-файл успешной миграции.
/// Write the successful-migration lockfile.
pub async fn write_lockfile(game_dir: &Path) {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let content = format!("v3.0.0\nmigrated_at={}\n", ts);
    let _ = fs::write(game_dir.join(V3_LOCKFILE), content).await;
}

/// Определить легаси-установку v2: есть игровые файлы, но нет лок-файла v3.
/// Признаки v2: маркер Java `.version_hash`, папка runtime/java (старый JDK),
/// временные архивы `.tmp_*`, либо просто существующие mods/versions.
/// Detect a legacy v2 install: game files exist but no v3 lockfile. v2 markers:
/// the `.version_hash` Java marker, runtime/java (old JDK), `.tmp_*` archives,
/// or simply existing mods/versions folders.
pub fn detect_legacy(game_dir: &Path) -> bool {
    if is_migrated(game_dir) {
        return false;
    }
    let has_game_content = game_dir.join("mods").is_dir()
        || game_dir.join("versions").is_dir()
        || game_dir.join("assets").is_dir();
    if !has_game_content {
        return false;
    }
    true
}

/// Выполнить локальную часть миграции (без сети).
/// Perform the local (offline) part of the migration.
pub async fn run_local_migration<R: tauri::Runtime>(
    game_dir: &Path,
    index: &IndexV3,
    app: &AppHandle<R>,
) -> Result<(), String> {
    crate::emit_launch(app, crate::launcher::tuning::text("launch.migrate", "Миграция клиента v2 на v3..."), 40);
    tracing::info!("Запуск миграции v2 -> v3 в {}", game_dir.display());

    // --- Шаг 1: распаковка легаси-архивов / Step 1: unpack legacy archives ---
    for name in LEGACY_ARCHIVES {
        let p = game_dir.join(name);
        if p.is_file() {
            crate::emit_launch(app, &format!("Распаковка легаси-архива {}...", name), 42);
            let p2 = p.clone();
            let dir2 = game_dir.to_path_buf();
            let res = tokio::task::spawn_blocking(move || extract_zip(&p2, &dir2))
                .await
                .map_err(|e| format!("Spawn распаковки: {}", e))?;
            match res {
                Ok(()) => {
                    let _ = fs::remove_file(&p).await;
                    tracing::info!("Легаси-архив {} распакован и удалён", name);
                }
                Err(e) => {
                    tracing::warn!("Легаси-архив {} повреждён ({}), удаляем", name, e);
                    let _ = fs::remove_file(&p).await;
                }
            }
        }
    }

    // --- Шаг 2: очистка легаси-мусора / Step 2: clean legacy junk ---
    // Обрывки загрузок v2 (.tmp_*), недокачанные архивы Java
    // v2 download remnants (.tmp_*), partial Java archives
    if let Ok(mut rd) = fs::read_dir(game_dir).await {
        while let Ok(Some(e)) = rd.next_entry().await {
            let name = e.file_name().to_string_lossy().to_string();
            if is_protected(&name) {
                continue;
            }
            let p = e.path();
            if p.is_file()
                && (name.starts_with(".tmp_")
                    || name == "java.zip"
                    || name == "java.tar.gz"
                    || name == "java.zip.part"
                    || name == "java.tar.gz.part")
            {
                tracing::info!("Миграция: удаление легаси-файла {}", name);
                let _ = fs::remove_file(&p).await;
            }
        }
    }

    // --- Шаг 3: удаление устаревшего JDK / Step 3: remove the deprecated JDK ---
    // v3 использует изолированный Portable JRE в runtime/jre-21;
    // старый runtime/java (JDK 21.0.9) больше не нужен.
    // v3 uses an isolated portable JRE in runtime/jre-21; the old runtime/java
    // (JDK 21.0.9) is no longer needed.
    let old_java = game_dir.join("runtime").join("java");
    if old_java.is_dir() {
        crate::emit_launch(app, crate::launcher::tuning::text("launch.migrate_java", "Удаление устаревшей Java (v2)..."), 44);
        let p = old_java.clone();
        let _ = tokio::task::spawn_blocking(move || std::fs::remove_dir_all(&p)).await;
        tracing::info!("Старый runtime/java удалён");
    }

    // --- Шаг 4: локальная таблица SHA-256 / Step 4: local SHA-256 table ---
    crate::emit_launch(app, crate::launcher::tuning::text("launch.migrate_hashes", "Построение локальной таблицы SHA-256..."), 46);
    let cache = tokio::sync::Mutex::new(HashCache::load(game_dir).await);
    let mut hashed = 0usize;
    for rel in index.files.keys() {
        let rel_norm = rel.replace('\\', "/");
        if is_protected(&rel_norm) {
            continue;
        }
        let abs = game_dir.join(&rel_norm);
        if abs.is_file() {
            let _ = super::sync::compute_and_cache(game_dir, &rel_norm, &cache).await;
            hashed += 1;
        }
    }
    cache.lock().await.save(game_dir).await;
    tracing::info!("Локальная таблица SHA-256 построена: {} файлов", hashed);

    // --- Шаг 5: сеяние маркеров архивов / Step 5: seed archive markers ---
    // Если ключевые элементы архива уже на диске (клиент v2 их распаковал),
    // помечаем архив как актуальный — истинный delta-sync не будет его качать.
    // If the archive's key items are already on disk (extracted by the v2
    // client), mark it as up-to-date — the true delta-sync will skip it.
    let mut markers = load_archive_markers(game_dir).await;
    for (name, meta) in &index.archives {
        if markers.contains_key(name) {
            continue;
        }
        if let Some(probes) = archive_seed_probe(name) {
            let all_present = probes.iter().all(|rel| game_dir.join(rel).exists());
            if all_present {
                tracing::info!("Миграция: архив {} уже распакован, пропускаем загрузку", name);
                markers.insert(name.clone(), meta.sha256.clone());
            }
        }
    }
    save_archive_markers(game_dir, &markers).await;

    crate::emit_launch(app, crate::launcher::tuning::text("launch.migrate_done", "Миграция подготовлена, сверка с сервером..."), 50);
    Ok(())
}

/// Прежние адреса сервера, под которыми моды сохраняли данные игрока.
///
/// Xaero и JEI раскладывают карту, точки и закладки по папкам с адресом
/// сервера в имени. После переезда адрес сменился, моды завели пустые папки, и
/// у игрока «сбросились» исследованные территории и закладки — хотя всё
/// осталось на диске под старым именем.
const PREVIOUS_HOSTS: &[&str] = &["auth.inflexus.world"];

fn rename_if_absent(from: &Path, to: &Path) -> bool {
    if !from.is_dir() || to.exists() {
        return false;
    }
    if let Some(parent) = to.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    match std::fs::rename(from, to) {
        Ok(()) => {
            tracing::info!("Перенос данных мода: {:?} -> {:?}", from, to);
            true
        }
        Err(e) => {
            tracing::warn!("Не удалось перенести {:?}: {}", from, e);
            false
        }
    }
}

/// Переносит данные модов со старого адреса сервера на текущий.
///
/// Работает только когда папки нового адреса ещё нет: если игрок уже наиграл
/// что-то на новом адресе, его данные важнее старых и не перетираются.
pub fn carry_over_server_data(game_dir: &Path, host: &str) -> usize {
    if host.is_empty() {
        return 0;
    }
    let mut moved = 0;

    for old in PREVIOUS_HOSTS {
        if *old == host {
            continue;
        }

        // Xaero: имя папки содержит адрес — Multiplayer_<адрес>.
        for root in ["XaeroWorldMap", "XaeroWaypoints"] {
            let base = game_dir.join(root);
            let Ok(entries) = std::fs::read_dir(&base) else { continue };
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.contains(old) {
                    continue;
                }
                let target = base.join(name.replace(old, host));
                if rename_if_absent(&entry.path(), &target) {
                    moved += 1;
                }
            }
        }

        // JEI: закладки и история поиска лежат под config/jei/world/<адрес>.
        let jei = game_dir.join("config").join("jei").join("world");
        if let Ok(entries) = std::fs::read_dir(&jei) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.contains(old) {
                    let target = jei.join(name.replace(old, host));
                    if rename_if_absent(&entry.path(), &target) {
                        moved += 1;
                    }
                }
            }
        }
    }

    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn carries_data_from_previous_host() {
        let dir = std::env::temp_dir().join(format!("nb_carry_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let old_map = dir.join("XaeroWorldMap").join("Multiplayer_auth.inflexus.world");
        std::fs::create_dir_all(&old_map).unwrap();
        std::fs::write(old_map.join("region.zip"), b"map").unwrap();

        let old_jei = dir.join("config").join("jei").join("world")
            .join("server_auth.inflexus.world");
        std::fs::create_dir_all(&old_jei).unwrap();
        std::fs::write(old_jei.join("bookmarks.json"), b"[]").unwrap();

        let moved = carry_over_server_data(&dir, "play.inflexus.world");
        assert_eq!(moved, 2);

        let new_map = dir.join("XaeroWorldMap").join("Multiplayer_play.inflexus.world");
        assert!(new_map.join("region.zip").exists());
        assert!(!old_map.exists());

        let new_jei = dir.join("config").join("jei").join("world")
            .join("server_play.inflexus.world");
        assert!(new_jei.join("bookmarks.json").exists());

        // Повторный запуск ничего не портит и не дублирует.
        assert_eq!(carry_over_server_data(&dir, "play.inflexus.world"), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_existing_new_host_data() {
        let dir = std::env::temp_dir().join(format!("nb_keep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let base = dir.join("XaeroWorldMap");
        let old = base.join("Multiplayer_auth.inflexus.world");
        let new = base.join("Multiplayer_play.inflexus.world");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();
        std::fs::write(old.join("a.txt"), b"old").unwrap();
        std::fs::write(new.join("a.txt"), b"new").unwrap();

        assert_eq!(carry_over_server_data(&dir, "play.inflexus.world"), 0);
        assert_eq!(std::fs::read(new.join("a.txt")).unwrap(), b"new");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
