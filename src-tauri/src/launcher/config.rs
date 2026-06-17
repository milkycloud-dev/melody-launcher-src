use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct LauncherConfig {
    pub username: String,
    pub memory_mb: u32,
    pub width: u32,
    pub height: u32,
    pub game_dir: Option<String>,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub auto_connect: bool,
    pub server_ip: String,
    pub server_port: String,
    pub link_telegram: String,
    pub link_discord: String,
    pub link_shop: String,
    pub link_news: String,
    pub link_resources: String,
    #[serde(default = "default_true")]
    pub enable_vtubers: bool,
    #[serde(default = "default_true")]
    pub enable_news: bool,
    #[serde(default = "default_true")]
    pub gamelog: bool,
    pub launcher_bg: String,
    pub launcher_logo: String,
    pub java_args: String,
    pub manifest_url: String,
}

fn default_true() -> bool {
    true
}

impl Default for LauncherConfig {
    fn default() -> Self {
        Self {
            username: String::new(),
            memory_mb: 5120,
            width: 1280,
            height: 720,
            game_dir: None,
            fullscreen: false,
            auto_connect: false,
            server_ip: "212.41.30.76".to_string(),
            server_port: "25565".to_string(),
            link_telegram: "https://t.me/inflexus".to_string(),
            link_discord: "https://discord.gg/wH4Dz62fFD".to_string(),
            link_shop: "https://notebuns.inflexus.world".to_string(),
            link_news: "https://t.me/inflexus".to_string(),
            link_resources: "https://notebuns.inflexus.world/resources".to_string(),
            enable_vtubers: true,
            enable_news: true,
            gamelog: true,
            launcher_bg: "/images/note.jpg".to_string(),
            launcher_logo: "/images/bun.png".to_string(),
            java_args: "".to_string(),
            manifest_url: "https://download.inflexus.world/new/manifest.json".to_string(),
        }
    }
}

impl LauncherConfig {
    pub fn get_absolute_game_dir(&self, app: &AppHandle) -> PathBuf {
        if let Some(ref path) = self.game_dir {
            if !path.trim().is_empty() {
                return PathBuf::from(path);
            }
        }

        app.path()
            .home_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".NoteBuns")
    }

    pub fn normalize(&mut self) {
        self.memory_mb = self.memory_mb.clamp(5120, 12288);
        self.width = self.width.clamp(800, 1920);
        self.height = self.height.clamp(600, 1080);

        self.username = self
            .username
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();

        if self.username.len() > 16 {
            self.username.truncate(16);
        }

        if self.username.len() < 3 {
            let names = [
                "FluffyBunny", "CuteKitten", "SweetPaws", "MagicCloud", "StarDust", "ChocoBun",
                "SugarPlum", "SnowDrop", "LittleFox", "MoonLight", "DreamWalker", "SkyWhisper"
            ];
            let start = SystemTime::now();
            let since_the_epoch = start.duration_since(UNIX_EPOCH).unwrap_or_default();
            let ms = since_the_epoch.as_millis();
            let index = (ms % names.len() as u128) as usize;
            self.username = names[index].to_string();
        }
    }
}

fn get_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("config.json");
    Ok(path)
}

#[tauri::command]
pub fn get_config(app: AppHandle) -> LauncherConfig {
    let mut config = match get_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<LauncherConfig>(&data).ok())
            .unwrap_or_default(),
        _ => LauncherConfig::default(),
    };

    config.normalize();
    config
}

#[tauri::command]
pub fn save_config(app: AppHandle, mut config: LauncherConfig) -> Result<(), String> {
    config.normalize();
    let path = get_config_path(&app)?;
    let json_data = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;
    fs::write(path, json_data).map_err(|e| e.to_string())?;
    Ok(())
}
