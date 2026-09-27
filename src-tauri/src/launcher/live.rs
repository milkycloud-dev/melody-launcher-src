// =============================================================================
// live.json: единый источник всего, что лаунчер узнаёт от сервера
// live.json: the single source of everything the launcher learns from the server
// =============================================================================
//
// До него настройки приезжали двумя файлами: settings.json со ссылками и
// зеркалами и config-v6.json с надписями, адресами и своим собственным разделом
// settings. Одно и то же поле жило в двух местах, и какое из них победит,
// зависело от порядка наложения, в этом и был источник путаницы.
//
// Правило здесь одно: если live.json прочитан, он единственный. Старые файлы в
// этом случае не читаются вовсе, поэтому спорить им не с чем. Они остаются
// только на случай, когда live.json недоступен, и для сборок, которые о нём
// ещё не знают.
//
// Before it, settings arrived in two files: settings.json with links and mirrors
// and config-v6.json with captions, addresses and a settings section of its own.
// The same field lived in two places, and which one won depended on the overlay
// order, and that was the source of the confusion.
//
// There is one rule here: if live.json was read, it is the only source. The old
// files are then not read at all, so there is nothing for them to contradict.
// They remain only for the case when live.json is unreachable, and for builds
// that do not know about it yet.
// =============================================================================

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const LIVE_MIRRORS: &[&str] = &[
    "https://download.inflexus.world/live.json",
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/live.json",
];

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Live {
    #[serde(default)]
    pub schema: String,

    #[serde(default)]
    pub revision: u32,

    #[serde(default)]
    pub generated: String,

    #[serde(default)]
    pub settings: HashMap<String, serde_json::Value>,

    #[serde(default)]
    pub conditions: HashMap<String, serde_json::Value>,

    #[serde(default)]
    pub endpoints: HashMap<String, String>,

    #[serde(default)]
    pub mirrors: HashMap<String, Vec<String>>,

    #[serde(default)]
    pub links: HashMap<String, String>,

    #[serde(default, alias = "strings")]
    pub ui: HashMap<String, String>,

    #[serde(default)]
    pub backdrops: Vec<serde_json::Value>,

    #[serde(default)]
    pub notice: serde_json::Value,
}

impl Live {
    /// Пригоден ли файл к использованию.
    ///
    /// Пустой объект разбирается без ошибки (все поля необязательные) и без
    /// этой проверки такой ответ зеркала стёр бы настройки в ноль.
    pub fn looks_real(&self) -> bool {
        !self.settings.is_empty() || !self.ui.is_empty() || !self.mirrors.is_empty()
    }

    pub fn mirror_list(&self, key: &str) -> Vec<String> {
        self.mirrors.get(key).cloned().unwrap_or_default()
    }
}

/// Отсеивает адреса, которые ведут не к live.json.
///
/// В сохранённых настройках лежат зеркала СТАРЫХ файлов, а config-v6.json
/// разбирается этой же структурой без ошибки. Без отбора он оказался бы первым
/// в очереди и навсегда заслонил бы единый файл, ради которого всё и затевалось.
fn only_live_urls(mirrors: &[String]) -> Vec<String> {
    mirrors
        .iter()
        .filter(|url| {
            url.split('?')
                .next()
                .unwrap_or_default()
                .to_lowercase()
                .ends_with("/live.json")
        })
        .cloned()
        .collect()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SignedLive {
    pub body: String,
    pub signature: String,
}

impl SignedLive {
    pub fn verify(&self) -> Option<(Live, serde_json::Value)> {
        crate::utils::signing::verify_detached(
            crate::utils::signing::CONTENT_KEYS,
            self.body.as_bytes(),
            &self.signature,
        )
        .ok()?;
        let live = serde_json::from_str::<Live>(&self.body).ok()?;
        if !live.looks_real() {
            return None;
        }
        let raw = serde_json::from_str::<serde_json::Value>(&self.body).ok()?;
        Some((live, raw))
    }
}

static CURRENT: std::sync::Mutex<Option<(std::time::Instant, SignedLive)>> =
    std::sync::Mutex::new(None);
const REFRESH_REUSE: std::time::Duration = std::time::Duration::from_secs(60);

fn cache_path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    use tauri::Manager;
    let dir = app.path().app_config_dir().ok()?;
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("live_signed.json"))
}

fn revision_path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    cache_path(app).map(|p| p.with_file_name("live_max_revision"))
}

fn max_seen_revision(app: &tauri::AppHandle) -> u32 {
    revision_path(app)
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

pub(crate) fn accept_revision(max_seen: u32, candidate: u32) -> bool {
    candidate >= max_seen
}

pub fn cached(app: &tauri::AppHandle) -> Option<SignedLive> {
    if let Some((_, signed)) = CURRENT.lock().ok()?.as_ref() {
        return Some(signed.clone());
    }
    let text = std::fs::read_to_string(cache_path(app)?).ok()?;
    let signed: SignedLive = serde_json::from_str(&text).ok()?;
    let (live, _) = signed.verify()?;
    if !accept_revision(max_seen_revision(app), live.revision) {
        tracing::warn!("[Live] Сохранённая редакция {} старше уже виденной, не принята", live.revision);
        return None;
    }
    Some(signed)
}

fn remember(app: &tauri::AppHandle, signed: &SignedLive) {
    let revision = signed.verify().map(|(live, _)| live.revision).unwrap_or(0);
    let max_seen = max_seen_revision(app);
    if !accept_revision(max_seen, revision) {
        tracing::warn!("[Live] Редакция {} старше уже виденной {}, откат не принят", revision, max_seen);
        return;
    }
    if let Ok(mut slot) = CURRENT.lock() {
        *slot = Some((std::time::Instant::now(), signed.clone()));
    }
    if let Some(path) = cache_path(app) {
        let _ = crate::launcher::config::write_json_atomic(&path, signed);
    }
    if revision > max_seen {
        if let Some(path) = revision_path(app) {
            let _ = std::fs::write(path, revision.to_string());
        }
    }
}

async fn fetch_signed(extra_mirrors: &[String]) -> Option<SignedLive> {
    let client = crate::utils::fetchmanifest::build_client().ok()?;
    let list = crate::utils::mirrors::resolve_mirrors(&only_live_urls(extra_mirrors), LIVE_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();
    let verified = crate::utils::mirrors::fetch_first_verified(
        &client,
        &list,
        ts,
        crate::utils::signing::CONTENT_KEYS,
    )
    .await?;
    let signed = SignedLive { body: verified.body, signature: verified.signature };
    let (live, _) = signed.verify()?;
    tracing::info!(
        "[Live] live.json с {} · ключ {} · редакция {} · строк {} · настроек {}",
        verified.source,
        verified.kid,
        live.revision,
        live.ui.len(),
        live.settings.len()
    );
    Some(signed)
}

pub async fn current(app: &tauri::AppHandle, network: bool) -> Option<(Live, serde_json::Value)> {
    if network {
        let fresh_enough = CURRENT
            .lock()
            .ok()
            .and_then(|slot| slot.as_ref().map(|(at, _)| at.elapsed() < REFRESH_REUSE))
            .unwrap_or(false);
        if !fresh_enough {
            let known = cached(app)
                .and_then(|s| s.verify())
                .map(|(live, _)| live.mirror_list("live"))
                .unwrap_or_default();
            if let Some(signed) = fetch_signed(&known).await {
                remember(app, &signed);
            }
        }
    }
    let signed = cached(app)?;
    let result = signed.verify()?;
    crate::launcher::tuning::apply(&result.1);
    if let Some(gate) = result.0.endpoints.get("gate") {
        crate::minecraft::gate::set_gate_base(gate);
    }
    Some(result)
}

#[tauri::command]
pub fn get_live(app: tauri::AppHandle) -> serde_json::Value {
    apply_cached(&app).unwrap_or(serde_json::Value::Null)
}

pub fn apply_cached(app: &tauri::AppHandle) -> Option<serde_json::Value> {
    let (_, raw) = cached(app)?.verify()?;
    crate::launcher::tuning::apply(&raw);
    Some(raw)
}

#[tauri::command]
pub async fn refresh_live(app: tauri::AppHandle) -> serde_json::Value {
    current(&app, true)
        .await
        .map(|(_, raw)| raw)
        .unwrap_or(serde_json::Value::Null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_revision_never_replaces_a_newer_one() {
        assert!(accept_revision(0, 5));
        assert!(accept_revision(5, 5));
        assert!(accept_revision(5, 6));
        assert!(!accept_revision(6, 5));
    }

    const SAMPLE: &str = r#"{
        "schema": "notebuns.live.v1",
        "revision": 7,
        "settings": { "enable_news": true, "server_port": 25565 },
        "conditions": { "lock_to_server": true, "server_port": 25566 },
        "mirrors": { "live": ["https://a/live.json"], "news": ["https://b/news.json"] },
        "endpoints": { "gate": "https://auth.example" },
        "links": { "discord": "https://d" },
        "ui": { "dock.play.idle": "Запустить" }
    }"#;

    /// Живой файл с зеркала. Запускается вручную: сеть в обычном прогоне не
    /// нужна, но перед выпуском полезно убедиться, что опубликованное и правда
    /// разбирается этой сборкой.
    ///
    /// cargo test live_file_on_mirror_parses -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_file_on_mirror_parses() {
        let body = std::process::Command::new("curl")
            .args(["-s", "--max-time", "20", "https://download.inflexus.world/live.json"])
            .output()
            .expect("curl не запустился");
        let text = String::from_utf8(body.stdout).expect("не UTF-8");
        let live: Live = serde_json::from_str(&text).expect("живой live.json не разобрался");

        assert!(live.looks_real());
        assert!(live.schema.starts_with("notebuns.live."));
        assert!(!live.mirror_list("live").is_empty());
        assert!(live.endpoints.contains_key("gate"));
        println!(
            "живой файл: редакция {}, строк {}, настроек {}",
            live.revision,
            live.ui.len(),
            live.settings.len()
        );
    }

    #[test]
    fn empty_file_is_refused() {
        let live: Live = serde_json::from_str("{}").unwrap();
        assert!(!live.looks_real());
    }

    #[test]
    fn sections_are_read() {
        let live: Live = serde_json::from_str(SAMPLE).unwrap();
        assert!(live.looks_real());
        assert_eq!(live.revision, 7);
        assert_eq!(live.mirror_list("live"), vec!["https://a/live.json".to_string()]);
        assert!(live.mirror_list("отсутствует").is_empty());
        assert_eq!(live.endpoints.get("gate").unwrap(), "https://auth.example");
        assert_eq!(live.ui.get("dock.play.idle").unwrap(), "Запустить");
    }

    /// Условия сильнее настроек: одно и то же имя в двух разделах должно
    /// доезжать до интерфейса в редакции из условий.
    #[test]
    fn conditions_outrank_settings() {
        let live: Live = serde_json::from_str(SAMPLE).unwrap();
        let ui: crate::launcher::uitext::UiText = live.into();

        assert_eq!(ui.settings.get("server_port").unwrap(), &serde_json::json!(25566));
        assert_eq!(ui.settings.get("enable_news").unwrap(), &serde_json::json!(true));
    }

    /// Сценарий: файл побит и типы не те. Разбор обязан провалиться целиком, а
    /// не подставить половину настроек.
    #[test]
    fn wrong_types_are_refused() {
        assert!(serde_json::from_str::<Live>(r#"{"mirrors":{"live":"строка"}}"#).is_err());
        assert!(serde_json::from_str::<Live>(r#"{"ui":{"ключ":7}}"#).is_err());
        assert!(serde_json::from_str::<Live>(r#"{"links":[]}"#).is_err());
    }

    /// Сценарий: в файле появилось поле, о котором эта сборка не знает.
    /// Обновление конфига не должно требовать обновления лаунчера.
    #[test]
    fn unknown_fields_do_not_break_anything() {
        let live: Live = serde_json::from_str(
            r#"{"settings":{"enable_news":true},"будущее_поле":{"a":1},"revision":3}"#,
        )
        .unwrap();
        assert!(live.looks_real());
        assert_eq!(live.revision, 3);
    }

    /// Сценарий: в сохранённых настройках лежат адреса старых файлов. Они не
    /// должны попадать в очередь за единым конфигом.
    #[test]
    fn old_config_urls_are_filtered_out() {
        let kept = only_live_urls(&[
            "https://a.example/config-v6.json".to_string(),
            "https://a.example/settings.json".to_string(),
            "https://a.example/live.json".to_string(),
            "https://b.example/live.json?t=12".to_string(),
            "https://c.example/notlive.json".to_string(),
        ]);
        assert_eq!(
            kept,
            vec![
                "https://a.example/live.json".to_string(),
                "https://b.example/live.json?t=12".to_string(),
            ]
        );
    }

    /// Сценарий: файл только с текстами интерфейса тоже настоящий.
    #[test]
    fn ui_only_file_is_real() {
        let live: Live = serde_json::from_str(r#"{"ui":{"dock.play.idle":"Вперёд"}}"#).unwrap();
        assert!(live.looks_real());
        assert!(live.settings.is_empty());
    }

    #[test]
    fn strings_is_accepted_as_ui() {
        let live: Live =
            serde_json::from_str(r#"{"strings":{"a":"б"}}"#).unwrap();
        assert!(live.looks_real());
        assert_eq!(live.ui.get("a").unwrap(), "б");
    }
}
