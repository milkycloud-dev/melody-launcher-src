// =============================================================================
// live.json — единый источник всего, что лаунчер узнаёт от сервера
// live.json — the single source of everything the launcher learns from the server
// =============================================================================
//
// До него настройки приезжали двумя файлами: settings.json со ссылками и
// зеркалами и config-v6.json с надписями, адресами и своим собственным разделом
// settings. Одно и то же поле жило в двух местах, и какое из них победит,
// зависело от порядка наложения — в этом и был источник путаницы.
//
// Правило здесь одно: если live.json прочитан, он единственный. Старые файлы в
// этом случае не читаются вовсе, поэтому спорить им не с чем. Они остаются
// только на случай, когда live.json недоступен, и для сборок, которые о нём
// ещё не знают.
//
// Before it, settings arrived in two files: settings.json with links and mirrors
// and config-v6.json with captions, addresses and a settings section of its own.
// The same field lived in two places, and which one won depended on the overlay
// order — that was the source of the confusion.
//
// There is one rule here: if live.json was read, it is the only source. The old
// files are then not read at all, so there is nothing for them to contradict.
// They remain only for the case when live.json is unreachable, and for builds
// that do not know about it yet.
// =============================================================================

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const LIVE_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/live.json",
    "https://download.inflexus.world/live.json",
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
    /// Пустой объект разбирается без ошибки — все поля необязательные, — и без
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

/// Читает live.json с зеркал. Ошибок не возвращает: недоступный файл означает
/// «работаем на прежних источниках», а не пустой лаунчер.
pub async fn fetch_live(extra_mirrors: &[String]) -> Option<Live> {
    let client = crate::utils::fetchmanifest::build_client().ok()?;
    let list = crate::utils::mirrors::resolve_mirrors(&only_live_urls(extra_mirrors), LIVE_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();

    let (source, body) =
        crate::utils::mirrors::fetch_first_available(&client, &list, ts).await?;

    match serde_json::from_str::<Live>(&body) {
        Ok(live) if live.looks_real() => {
            tracing::info!(
                "[Live] Единый конфиг с {} · редакция {} · строк {} · настроек {}",
                source,
                live.revision,
                live.ui.len(),
                live.settings.len()
            );
            Some(live)
        }
        Ok(_) => {
            tracing::warn!("[Live] Пустой live.json с {} — игнорируем", source);
            None
        }
        Err(e) => {
            tracing::warn!("[Live] Некорректный live.json с {}: {}", source, e);
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "schema": "notebuns.live.v1",
        "revision": 7,
        "settings": { "enable_news": true, "server_port": 25565 },
        "conditions": { "lock_to_server": true, "server_port": 25566 },
        "mirrors": { "live": ["https://a/live.json"], "news": ["https://b/news.json"] },
        "endpoints": { "gate": "https://auth.example" },
        "links": { "discord": "https://d" },
        "ui": { "dock.play.idle": "Играть" }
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
        assert_eq!(live.schema, "notebuns.live.v1");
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
        assert_eq!(live.ui.get("dock.play.idle").unwrap(), "Играть");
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

    /// Сценарий: файл только с текстами интерфейса — тоже настоящий.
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
