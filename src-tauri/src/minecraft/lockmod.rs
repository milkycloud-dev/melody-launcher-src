use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

const JAR: &[u8] = include_bytes!("../../assets/NoteBunsLock.jar");
pub const JAR_NAME: &str = "notebuns_lock.jar";
const CONFIG_NAME: &str = "notebuns_lock.json";
pub const JAR_REL_PATH: &str = "mods/notebuns_lock.jar";

static JAR_SHA256: OnceLock<String> = OnceLock::new();

/// SHA-256 и размер вшитого мода. Античит держит их в индексе постоянно: файл
/// разрешён, но подмена содержимого во время игры ловится как рассинхрон.
pub fn fingerprint() -> (String, u64) {
    let digest = JAR_SHA256.get_or_init(|| {
        let mut hasher = Sha256::new();
        hasher.update(JAR);
        format!("{:x}", hasher.finalize())
    });
    (digest.clone(), JAR.len() as u64)
}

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

fn nbt_string(out: &mut Vec<u8>, name: &str, value: &str) {
    out.push(0x08);
    out.extend_from_slice(&(name.len() as u16).to_be_bytes());
    out.extend_from_slice(name.as_bytes());
    out.extend_from_slice(&(value.len() as u16).to_be_bytes());
    out.extend_from_slice(value.as_bytes());
}

/// Пишет servers.dat со единственным сервером, чтобы он был в списке для
/// повторного входа. Формат — несжатый NBT, как его пишет сам клиент.
pub fn write_servers_dat(game_dir: &Path, address: &str, name: &str) {
    let mut entry = Vec::new();
    nbt_string(&mut entry, "ip", address);
    nbt_string(&mut entry, "name", name);
    entry.push(0x00);

    let mut root = Vec::new();
    root.push(0x0A);
    root.extend_from_slice(&0u16.to_be_bytes());
    root.push(0x09);
    root.extend_from_slice(&(b"servers".len() as u16).to_be_bytes());
    root.extend_from_slice(b"servers");
    root.push(0x0A);
    root.extend_from_slice(&1i32.to_be_bytes());
    root.extend_from_slice(&entry);
    root.push(0x00);

    let path = game_dir.join("servers.dat");
    if let Err(e) = fs::write(&path, &root) {
        tracing::warn!("[Lock] servers.dat не записан: {}", e);
    } else {
        tracing::info!("[Lock] servers.dat: {} -> {}", name, address);
    }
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

    #[test]
    fn fingerprint_matches_embedded_jar() {
        let (sha, size) = fingerprint();
        assert_eq!(JAR.len() as u64, size);
        let mut hasher = Sha256::new();
        hasher.update(JAR);
        assert_eq!(format!("{:x}", hasher.finalize()), sha);
    }

    #[test]
    fn servers_dat_holds_play_address() {
        let dir = std::env::temp_dir().join(format!("notebuns_srv_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        write_servers_dat(&dir, "play.inflexus.world:25565", "NoteBuns");
        let bytes = fs::read(dir.join("servers.dat")).unwrap();
        assert_eq!(bytes[0], 0x0A);
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.contains("play.inflexus.world:25565"));
        assert!(text.contains("servers"));
        let _ = fs::remove_dir_all(&dir);
    }
}
