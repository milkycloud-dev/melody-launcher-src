// =============================================================================
// Тексты и адреса интерфейса / Interface strings and addresses
// =============================================================================
//
// Каждая надпись в лаунчере и каждая ссылка, по которой он ходит, должны
// меняться без пересборки. Причина не в переводах: домены и площадки могут
// смениться разом, а обновление до людей доезжает неделями, и всё это время
// лаунчер отправлял бы их по адресам, которых уже нет.
//
// Работает как подмена: файл присылает только то, что надо изменить, а всё
// остальное берётся из встроенных значений. Пустой или недоступный файл
// означает ровно то, что было до него, а не пустой интерфейс.
//
// Every caption in the launcher and every link it follows must be changeable
// without a rebuild. The reason is not translation: domains and platforms can
// change all at once, while an update takes weeks to reach people, and all
// that time the launcher would be sending them to addresses that no longer
// exist.
//
// It works as an overlay: the file sends only what needs changing, everything
// else comes from the built-in values. An empty or unreachable file means
// exactly what was there before it, not an empty interface.
// =============================================================================

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UiText {
    /// Номер редакции нужен только для журнала, на поведение не влияет.
    /// The revision number is for the log only, it affects no behaviour.
    #[serde(default)]
    pub version: u32,

    /// Надписи по ключам. Ключа нет, тогда берётся встроенный текст.
    /// Captions by key. A missing key falls back to the built-in text.
    #[serde(default, alias = "ui")]
    pub strings: HashMap<String, String>,

    /// Адреса, по которым лаунчер отправляет игрока: магазин, Discord, сайт.
    ///
    /// Отдельно от строк, потому что проверяются иначе: подменённая надпись
    /// всего лишь косметика, а подменённый адрес уводит человека неизвестно куда.
    ///
    /// Addresses the launcher sends the player to: the shop, Discord, the site.
    ///
    /// Kept apart from the strings because they are validated differently: a
    /// swapped caption is cosmetic, a swapped address takes the person
    /// somewhere unknown.
    #[serde(default)]
    pub links: HashMap<String, String>,

    #[serde(default)]
    pub endpoints: HashMap<String, String>,

    #[serde(default)]
    pub mirrors: HashMap<String, Vec<String>>,

    #[serde(default)]
    pub settings: HashMap<String, serde_json::Value>,
}

impl From<crate::launcher::live::Live> for UiText {
    fn from(live: crate::launcher::live::Live) -> Self {
        let mut settings = live.settings;
        settings.extend(live.conditions);
        UiText {
            version: live.revision,
            strings: live.ui,
            links: live.links,
            endpoints: live.endpoints,
            mirrors: live.mirrors,
            settings,
        }
    }
}

#[tauri::command]
pub async fn fetch_ui_text(app: tauri::AppHandle) -> UiText {
    match crate::launcher::live::current(&app, true).await {
        Some((live, _)) => live.into(),
        None => {
            tracing::info!("[UI] Проверенного live.json нет, встроенные тексты");
            UiText::default()
        }
    }
}
