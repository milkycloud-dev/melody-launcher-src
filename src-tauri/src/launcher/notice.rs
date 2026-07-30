// =============================================================================
// Текст уведомления и соглашений / Notice and agreement text
// =============================================================================
//
// Текст живёт в GDPR.json на сервере, а не в бинарнике: юридическую
// формулировку нужно уметь править без выпуска новой версии лаунчера.
//
// При запуске запрашивается ТОЛЬКО когда окно ещё не показывали. Игрок, уже
// принявший уведомление, лишнего сетевого запроса не делает — но может открыть
// текст сам через «Условия использования», и тогда запрос выполняется по его
// действию.
//
// The text lives in GDPR.json on the server rather than in the binary: legal
// wording has to be editable without shipping a new launcher build.
//
// On startup it is fetched ONLY when the notice has not been shown yet. A player
// who already accepted it makes no extra request — but can open the text on
// their own via "Terms of use", and then the request happens on their action.
// =============================================================================

use serde::{Deserialize, Serialize};

/// Зеркала текста уведомления. GitHub первым — он не зависит от нашей
/// инфраструктуры и переживёт недоступность любого из серверов.
/// Notice text mirrors. GitHub first — it does not depend on our own
/// infrastructure and survives the loss of any of our servers.
const NOTICE_MIRRORS: &[&str] = &[
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/GDPR.json",
    "https://download.inflexus.world/GDPR.json",
    "https://download.milkycloud.online:2556/GDPR.json",
];

/// Правила сервера: нумерованный список запретов.
/// Server rules: a numbered list of prohibitions.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NoticeRules {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    #[serde(default)]
    pub items: Vec<String>,
}

/// Условия обработки данных: сплошные абзацы.
/// Data-processing terms: plain paragraphs.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NoticePrivacy {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub paragraphs: Vec<String>,
}

/// Куда писать о проблемах.
/// Where to report problems.
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct NoticeSupport {
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub url: String,
}

/// Подписи кнопок — правятся вместе с текстом, без пересборки.
/// Button labels — editable alongside the text, without a rebuild.
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct NoticeUi {
    #[serde(default = "default_accept")]
    pub accept_label: String,
    #[serde(default = "default_decline")]
    pub decline_label: String,
}

impl Default for NoticeUi {
    fn default() -> Self {
        Self {
            accept_label: default_accept(),
            decline_label: default_decline(),
        }
    }
}

fn default_accept() -> String {
    "Принимаю".to_string()
}

fn default_decline() -> String {
    "Не принимаю".to_string()
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct SecurityNotice {
    /// Показывать ли обязательное окно при запуске.
    ///
    /// По умолчанию выключено: окно поднимается, только если в GDPR.json явно
    /// стоит `true`. Умолчание именно такое, потому что молчание источника —
    /// недоступное зеркало, урезанный файл — не повод показывать окно, которое
    /// решили не показывать; текст условий всё равно открывается из бокового
    /// меню, где выключатель не проверяется.
    ///
    /// Whether to show the mandatory window on startup.
    ///
    /// Off by default: the window appears only if GDPR.json explicitly says
    /// `true`. That default is deliberate — a silent source (an unreachable
    /// mirror, a truncated file) is no reason to show a window that was turned
    /// off; the terms text is still reachable from the sidebar, where this
    /// switch is not consulted.
    #[serde(default)]
    pub enabled: bool,

    #[serde(default)]
    pub version: u32,

    #[serde(default)]
    pub title: String,

    #[serde(default)]
    pub rules: NoticeRules,

    #[serde(default)]
    pub privacy: NoticePrivacy,

    #[serde(default)]
    pub support: NoticeSupport,

    #[serde(default)]
    pub ui: NoticeUi,
}

impl Default for SecurityNotice {
    /// Встроенный текст на случай, когда ни одно зеркало не ответило.
    ///
    /// Нужен для бокового меню: открывший «Условия использования» должен
    /// увидеть текст, а не пустоту, даже без сети. Обязательное окно при этом
    /// не поднимается — `enabled` здесь false, и включить его может только
    /// явное `true` из GDPR.json.
    ///
    /// Built-in text for when no mirror answered.
    ///
    /// It exists for the sidebar: someone who opens "Terms of use" must see the
    /// text rather than nothing, even with no network. The mandatory window is
    /// not raised by it — `enabled` is false here, and only an explicit `true`
    /// from GDPR.json can turn it on.
    fn default() -> Self {
        Self {
            enabled: false,
            version: 2,
            title: "Уведомление и соглашения".to_string(),
            rules: NoticeRules {
                title: "Согласие с условиями использования".to_string(),
                subtitle: "На сервере запрещено:".to_string(),
                items: vec![
                    "1. Использование сторонних лаунчеров для доступа к серверу.".to_string(),
                    "2. Гриферство в любом виде, а также создание механизмов, снижающих TPS сервера."
                        .to_string(),
                    "3. Использование любых игровых багов и уязвимостей в свою пользу.".to_string(),
                    "4. ЛЮБЫЕ проявления вредоносного поведения в чатах проекта.".to_string(),
                    "⚠️ Администрация в лице Cinaminnie, Melody Note, разработчиков и модераторов \
                     вправе ограничить доступ к серверу в любой момент без объяснения причин."
                        .to_string(),
                    "⚠️ Выданные наказания пояснению или обжалованию не подлежат.".to_string(),
                ],
            },
            privacy: NoticePrivacy {
                title: "Условия обработки персональных данных".to_string(),
                paragraphs: vec![
                    "В целях защиты игрового сообщества лаунчер собирает техническую информацию ПК."
                        .to_string(),
                    "Данные используются для блокировки повторного входа заблокированных игроков и \
                     использования сторонних клиентов."
                        .to_string(),
                    "Администратором данных выступает частное лицо. Обработка и хранение \
                     осуществляются в соответствии с требованиями законодательства Европейского \
                     Союза."
                        .to_string(),
                ],
            },
            support: NoticeSupport {
                text: "В случае возникновения проблем или ошибок, пожалуйста, обращайтесь в канал \
                       баг-репортов:"
                    .to_string(),
                url: "https://discord.gg/ATrVAemPtA".to_string(),
            },
            ui: NoticeUi::default(),
        }
    }
}

/// Загружает текст уведомления с зеркал.
///
/// При запуске вызывается только когда окно ещё не показывали; по нажатию на
/// «Условия использования» — по требованию игрока.
///
/// Loads the notice text from the mirrors.
///
/// On startup it is called only when the notice has not been shown yet; from the
/// "Terms of use" entry it is called on the player's request.
#[tauri::command]
pub async fn fetch_security_notice() -> SecurityNotice {
    let client = match crate::utils::fetchmanifest::build_client() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("[Notice] HTTP клиент недоступен ({}), встроенный текст", e);
            return SecurityNotice::default();
        }
    };

    let mirrors: Vec<String> = NOTICE_MIRRORS.iter().map(|s| s.to_string()).collect();
    let ts = crate::utils::mirrors::cache_buster();

    match crate::utils::mirrors::fetch_first_available(&client, &mirrors, ts).await {
        Some((source, body)) => match serde_json::from_str::<SecurityNotice>(&body) {
            Ok(notice) => {
                // Состояние выключателя пишем в лог: по жалобе «окно снова
                // выскакивает» иначе не отличить забытую настройку от отставшей
                // копии на зеркале.
                //
                // The switch state goes to the log: on a "the window is back"
                // report there is otherwise no way to tell a forgotten setting
                // from a stale copy on a mirror.
                tracing::info!(
                    "[Notice] Текст уведомления загружен с {} · окно при запуске: {}",
                    source,
                    if notice.enabled { "показывается" } else { "выключено" }
                );
                notice
            }
            Err(e) => {
                tracing::warn!("[Notice] Некорректный GDPR.json с {}: {}", source, e);
                SecurityNotice::default()
            }
        },
        None => {
            tracing::warn!("[Notice] Зеркала недоступны, показываем встроенный текст");
            SecurityNotice::default()
        }
    }
}
