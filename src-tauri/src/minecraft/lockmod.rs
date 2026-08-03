use std::fs;
use std::path::Path;

const JAR: &[u8] = include_bytes!("../../assets/NoteBunsLock.jar");
const JAR_NAME: &str = "notebuns_lock.jar";
const CONFIG_NAME: &str = "notebuns_lock.json";

pub struct LockSettings {
    pub enabled: bool,
    pub address: String,
    pub name: String,
}

pub fn apply(game_dir: &Path, settings: &LockSettings) {
    let mods = game_dir.join("mods");
    let jar_path = mods.join(JAR_NAME);
    let config_dir = game_dir.join("config");
    let config_path = config_dir.join(CONFIG_NAME);

    if !settings.enabled || settings.address.trim().is_empty() {
        let _ = fs::remove_file(&jar_path);
        let _ = fs::remove_file(&config_path);
        return;
    }

    if let Err(e) = fs::create_dir_all(&mods) {
        tracing::warn!("[Lock] Папка модов недоступна: {}", e);
        return;
    }
    let _ = fs::create_dir_all(&config_dir);

    let needs_write = match fs::read(&jar_path) {
        Ok(current) => current != JAR,
        Err(_) => true,
    };
    if needs_write {
        if let Err(e) = fs::write(&jar_path, JAR) {
            tracing::warn!("[Lock] Мод не записан: {}", e);
            return;
        }
        tracing::info!("[Lock] Мод авто-подключения установлен ({} байт)", JAR.len());
    }

    let payload = serde_json::json!({
        "enabled": true,
        "address": settings.address.trim(),
        "name": settings.name,
    });
    match serde_json::to_string_pretty(&payload) {
        Ok(text) => {
            if let Err(e) = fs::write(&config_path, text) {
                tracing::warn!("[Lock] Адрес не записан: {}", e);
            } else {
                tracing::info!("[Lock] Адрес подключения: {}", settings.address.trim());
            }
        }
        Err(e) => tracing::warn!("[Lock] Настройки не собраны: {}", e),
    }

    crate::minecraft::anticheat::register_allowed_ram_file(&format!("mods/{}", JAR_NAME));
    crate::minecraft::anticheat::register_allowed_ram_file(&format!("config/{}", CONFIG_NAME));
}

pub fn remove(game_dir: &Path) {
    let jar_path = game_dir.join("mods").join(JAR_NAME);
    let config_path = game_dir.join("config").join(CONFIG_NAME);
    if jar_path.exists() {
        let _ = fs::remove_file(&jar_path);
        tracing::info!("[Lock] Мод авто-подключения убран после игры");
    }
    let _ = fs::remove_file(&config_path);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installs_and_removes_with_address() {
        let dir = std::env::temp_dir().join(format!("notebuns_lock_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        apply(&dir, &LockSettings {
            enabled: true,
            address: "play.inflexus.world:25565".to_string(),
            name: "NoteBuns".to_string(),
        });

        let jar = dir.join("mods").join(JAR_NAME);
        let cfg = dir.join("config").join(CONFIG_NAME);
        assert!(jar.exists());
        let text = fs::read_to_string(&cfg).unwrap();
        assert!(text.contains("play.inflexus.world:25565"));

        remove(&dir);
        assert!(!jar.exists());
        assert!(!cfg.exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
