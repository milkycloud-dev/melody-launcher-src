// =============================================================================
// Тексты и адреса интерфейса / Interface strings and addresses
// =============================================================================
//
// Каждая надпись в лаунчере и каждая ссылка, по которой он ходит, должны
// меняться без пересборки. Причина не в переводах: домены и площадки могут
// смениться разом, а обновление до людей доезжает неделями — и всё это время
// лаунчер отправлял бы их по адресам, которых уже нет.
//
// Работает как подмена: файл присылает только то, что надо изменить, а всё
// остальное берётся из встроенных значений. Пустой или недоступный файл
// означает ровно то, что было до него, а не пустой интерфейс.
//
// Every caption in the launcher and every link it follows must be changeable
// without a rebuild. The reason is not translation: domains and platforms can
// change all at once, while an update takes weeks to reach people — and all
// that time the launcher would be sending them to addresses that no longer
// exist.
//
// It works as an overlay: the file sends only what needs changing, everything
// else comes from the built-in values. An empty or unreachable file means
// exactly what was there before it, not an empty interface.
// =============================================================================

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Зеркала файла с текстами. GitHub первым — он не зависит от нашей
/// инфраструктуры и переживёт потерю любого из серверов.
/// Mirrors of the text file. GitHub first — it does not depend on our own
/// infrastructure and survives the loss of any of our servers.
pub const UI_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/config-v6.json",
    "https://download.inflexus.world/config-v6.json",
];

#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct UiText {
    /// Номер редакции — только для журнала, на поведение не влияет.
    /// The revision number — for the log only, it affects no behaviour.
    #[serde(default)]
    pub version: u32,

    /// Надписи по ключам. Ключа нет — берётся встроенный текст.
    /// Captions by key. A missing key falls back to the built-in text.
    #[serde(default, alias = "ui")]
    pub strings: HashMap<String, String>,

    /// Адреса, по которым лаунчер отправляет игрока: магазин, Discord, сайт.
    ///
    /// Отдельно от строк, потому что проверяются иначе: подменённая надпись —
    /// косметика, подменённый адрес уводит человека неизвестно куда.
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

/// Загружает тексты с зеркал.
///
/// Ошибок не возвращает: недоступный файл значит «менять нечего», и лаунчер
/// продолжает работать на встроенных значениях. Обратное поведение — пустой
/// интерфейс при обрыве связи — как раз то, чего надо избежать.
///
/// Loads the strings from the mirrors.
///
/// Returns no errors: an unreachable file means "nothing to change" and the
/// launcher carries on with its built-in values. The opposite behaviour — a
/// blank interface when the connection drops — is exactly what to avoid.
#[tauri::command]
pub async fn fetch_ui_text(mirrors: Vec<String>) -> UiText {
    // Единый файл читается первым и, если он есть, отменяет старый: два
    // источника одних и тех же настроек и создавали расхождения.
    if let Some(live) = crate::launcher::live::fetch_live(&mirrors).await {
        let ui: UiText = live.into();
        if let Some(gate) = ui.endpoints.get("gate") {
            crate::minecraft::gate::set_gate_base(gate);
        }
        return ui;
    }

    let client = match crate::utils::fetchmanifest::build_client() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("[UI] HTTP клиент недоступен ({}), встроенные тексты", e);
            return UiText::default();
        }
    };

    let list = crate::utils::mirrors::resolve_mirrors(&mirrors, UI_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();

    match crate::utils::mirrors::fetch_first_available(&client, &list, ts).await {
        Some((source, body)) => match serde_json::from_str::<UiText>(&body) {
            Ok(ui) => {
                if let Some(gate) = ui.endpoints.get("gate") {
                    crate::minecraft::gate::set_gate_base(gate);
                }
                tracing::info!(
                    "[UI] Тексты загружены с {} · редакция {} · строк {} · адресов {}",
                    source,
                    ui.version,
                    ui.strings.len(),
                    ui.links.len()
                );
                ui
            }
            Err(e) => {
                tracing::warn!("[UI] Некорректный ui.json с {}: {}", source, e);
                UiText::default()
            }
        },
        None => {
            tracing::info!("[UI] Зеркала недоступны, встроенные тексты");
            UiText::default()
        }
    }
}
