// =============================================================================
// Модуль конфигурации лаунчера / Launcher Configuration Module
// =============================================================================
//
// Конфигурация разделена на ДВА независимых файла:
// The configuration is split into TWO independent files:
//
// 1. UserConfig (config.json) — настройки, которые пользователь может менять:
//    User-editable settings: username, memory, resolution, game directory, etc.
//
// 2. RemoteConfig (remote_settings.json) — серверные настройки, read-only:
//    Server-controlled settings (read-only for user): links, backgrounds, logos.
//    Загружаются автоматически при запуске лаунчера через fetch_remote_settings().
//    Downloaded automatically on launcher start via fetch_remote_settings().
//
// Это решает проблемы:
// This solves the following issues:
//   - Пользователь не может подменить серверные ссылки / User can't tamper with server links
//   - Сохранение UserConfig не стирает серверные данные / Saving UserConfig doesn't erase server data
// =============================================================================

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

// =============================================================================
// UserConfig — пользовательские настройки / User-editable settings
// =============================================================================
// Сохраняется в config.json в директории конфигурации приложения.
// Saved to config.json in the application's configuration directory.
// Эти настройки пользователь может свободно менять через интерфейс лаунчера.
// The user can freely change these settings through the launcher interface.

/// Структура пользовательской конфигурации (настройки игры)
/// User configuration structure (game settings)
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct UserConfig {
    /// Игровой никнейм (3-16 символов, a-z, 0-9, _)
    /// In-game nickname (3-16 chars, a-z, 0-9, _)
    pub username: String,

    /// Объём выделяемой оперативной памяти в MB (4096-12288, авто-дефолт 5120/6144)
    /// Allocated RAM size in MB (4096-12288, auto-default 5120/6144)
    /// Эта память будет передана Java машине через аргумент -Xmx
    /// This memory will be passed to the Java machine via the -Xmx argument
    pub memory_mb: u32,

    /// true = пользователь явно выбрал RAM слайдером (в т.ч. 4096 MB).
    /// false = авто-путь: лаунчер сам назначает значение и никогда не ставит < 5120 MB.
    /// true = the user explicitly chose RAM via the slider (including 4096 MB).
    /// false = auto path: the launcher assigns RAM itself and never sets < 5120 MB.
    #[serde(default)]
    pub memory_manual: bool,

    /// Ширина окна игры при запуске (800-1920)
    /// Game window width on launch (800-1920)
    pub width: u32,

    /// Высота окна игры при запуске (600-1080)
    /// Game window height on launch (600-1080)
    pub height: u32,

    /// Пользовательская директория игры (None = ~/.NoteBuns)
    /// User's custom game directory (None = ~/.NoteBuns)
    /// Позволяет пользователю выбрать другой диск для установки игры
    /// Allows the user to select a different drive for game installation
    pub game_dir: Option<String>,

    /// Полноэкранный режим (передает игре аргумент --fullscreen)
    /// Fullscreen mode (passes the --fullscreen argument to the game)
    #[serde(default)]
    pub fullscreen: bool,

    /// Разрешить автоматическую отправку отчётов о крашах
    /// Allow automatic sending of crash reports
    #[serde(default = "default_true")]
    pub send_crash_reports: bool,

    /// Игрок ознакомился с уведомлением об обработке данных.
    ///
    /// Окно показывается РОВНО ОДИН РАЗ за всё время и не привязано к номеру
    /// версии: иначе каждое обновление снова показывало бы его тем, кто уже
    /// прочитал.
    ///
    /// The player has acknowledged the data-processing notice.
    ///
    /// The window is shown EXACTLY ONCE ever and is not tied to a version
    /// number: otherwise every update would show it again to people who had
    /// already read it.
    #[serde(default)]
    pub security_notice_accepted: bool,

    /// Ярлык на рабочем столе уже создавали.
    ///
    /// Отметка нужна именно в конфиге, а не по наличию файла. Проверка файла
    /// означала, что удалённый игроком ярлык возвращается при каждом запуске —
    /// на это и жаловались. Удаление ярлыка это решение игрока, и уважать его
    /// можно только запомнив, что предложение уже было сделано.
    ///
    /// The desktop shortcut has already been created once.
    ///
    /// The flag belongs in the config rather than being inferred from the file
    /// existing. Checking the file meant a shortcut the player deleted came back
    /// on every start — which is what they complained about. Deleting it is the
    /// player's decision, and respecting it is only possible by remembering that
    /// the offer was already made.
    #[serde(default)]
    pub shortcut_created: bool,
}

// =============================================================================
// Лимиты выделяемой памяти / RAM allocation limits
// =============================================================================

/// Жёсткий пол RAM (MB) — ниже этого значения выбрать нельзя ни автоматически,
/// ни вручную через слайдер. Hard floor for RAM (MB) — nothing below this can be
/// selected, neither automatically nor manually via the slider.
pub const MEMORY_MIN_MB: u32 = 3584;
/// Максимально допустимый объём RAM (MB) / Maximum allowed RAM (MB)
pub const MEMORY_MAX_MB: u32 = 12288;
/// Стандартное значение RAM на системах с < 16 GB / Standard default RAM on < 16 GB systems
pub const MEMORY_DEFAULT_MB: u32 = 5120;
/// Порог «мощной» системы, при котором авто-дефолт повышается до 6 GB.
/// Threshold for a "high-end" system, above which the auto-default is raised to 6 GB.
pub const MEMORY_HIGH_SYSTEM_MB: u32 = 16384;
/// Авто-дефолт RAM на системах с ≥ 16 GB / Auto-default RAM on ≥ 16 GB systems
pub const MEMORY_HIGH_SYSTEM_DEFAULT_MB: u32 = 6144;
/// Оптимальный диапазон для модпака NoteBuns (NeoForge 1.21.1, ~97 модов) — используется
/// только как подсказка в UI, не влияет на авто-дефолт.
/// Optimal range for the NoteBuns modpack (NeoForge 1.21.1, ~97 mods) — used only
/// as a UI hint, does not affect the auto-default.
pub const MEMORY_OPTIMAL_MIN_MB: u32 = 6144;
pub const MEMORY_OPTIMAL_MAX_MB: u32 = 8192;

/// Определить дефолтное выделение RAM с учётом объёма памяти системы:
/// ≥ 16 GB системной RAM — 6144 MB, иначе — 5120 MB.
/// Авто-путь никогда не возвращает меньше MEMORY_DEFAULT_MB (5120).
/// Determine the default RAM allocation based on total system memory:
/// ≥ 16 GB of system RAM gets 6144 MB, otherwise 5120 MB.
/// The auto path never returns less than MEMORY_DEFAULT_MB (5120).
pub fn default_memory_mb() -> u32 {
    let total_mb = total_system_memory_mb();
    if total_mb >= MEMORY_HIGH_SYSTEM_MB {
        MEMORY_HIGH_SYSTEM_DEFAULT_MB
    } else {
        MEMORY_DEFAULT_MB
    }
}

/// Общий объём физической RAM системы в MB (0, если определить не удалось).
/// Total physical system RAM in MB (0 if it could not be determined).
pub fn total_system_memory_mb() -> u32 {
    use sysinfo::{MemoryRefreshKind, RefreshKind, System};
    let sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    (sys.total_memory() / 1024 / 1024) as u32
}

/// Значения по умолчанию для новых игроков, у которых еще нет config.json
/// Default values for new players who don't have a config.json yet
impl Default for UserConfig {
    fn default() -> Self {
        Self {
            username: "".to_string(),
            memory_mb: default_memory_mb(),
            memory_manual: false,
            width: 1280,
            height: 720,
            game_dir: None,
            fullscreen: false,
            send_crash_reports: true,
            security_notice_accepted: false,
            shortcut_created: false,
        }
    }
}

impl UserConfig {
    /// Возвращает абсолютный путь к игровой директории.
    /// Если game_dir не задан — используется ~/.NoteBuns.
    /// Returns the absolute path to the game directory.
    /// If game_dir is not set, defaults to ~/.NoteBuns.
    pub fn get_absolute_game_dir(&self, app: &AppHandle) -> PathBuf {
        if let Some(ref path) = self.game_dir {
            if !path.trim().is_empty() {
                let chosen = PathBuf::from(path);
                // Корень диска папкой игры быть не может.
                //
                // Выбрав в диалоге «D:\», игрок раскладывал сборку прямо по
                // диску вперемешку со своими файлами — и сброс потом сносил
                // диск целиком. Здесь путь молча углубляется на одну папку:
                // объяснять это в диалоге поздно, а починить можно тихо.
                //
                // A drive root cannot be the game folder.
                //
                // Picking "D:\" in the dialog scattered the pack across the
                // drive among the player's own files — and a reset then wiped
                // the drive. The path is quietly nested one folder deeper:
                // explaining it in the dialog would be too late, while fixing it
                // silently works.
                if crate::minecraft::sync::is_filesystem_root(&chosen) {
                    return chosen.join("NoteBuns");
                }
                return chosen;
            }
        }

        app.path()
            .home_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(".NoteBuns")
    }

    /// Нормализация пользовательских данных: ограничение диапазонов, фильтрация символов.
    /// Normalizes user data: clamps ranges, filters invalid characters.
    pub fn normalize(&mut self) {
        // Авто-путь (memory_manual=false): лаунчер сам назначает RAM и НИКОГДА не
        // ставит меньше MEMORY_DEFAULT_MB (5120). Сюда попадают новые конфиги,
        // memory_mb==0, легаси 1024/2048/3072 и устаревший «пол» 4096, оставшийся
        // после старого clamp'а — всё это не считается ручным выбором.
        // Ручной путь (memory_manual=true): пользователь явно двигал слайдер —
        // разрешён пол MEMORY_MIN_MB (4096) с UI-предупреждением.
        // Auto path (memory_manual=false): the launcher assigns RAM itself and NEVER
        // sets less than MEMORY_DEFAULT_MB (5120). Covers new configs, memory_mb==0,
        // legacy 1024/2048/3072, and the stale 4096 floor left by the old clamp —
        // none of those count as a deliberate user choice.
        // Manual path (memory_manual=true): the user moved the slider — the
        // MEMORY_MIN_MB (4096) floor is allowed (with a UI warning).
        if self.memory_manual {
            self.memory_mb = self.memory_mb.clamp(MEMORY_MIN_MB, MEMORY_MAX_MB);
        } else if self.memory_mb < MEMORY_DEFAULT_MB {
            self.memory_mb = default_memory_mb();
        } else {
            self.memory_mb = self.memory_mb.clamp(MEMORY_DEFAULT_MB, MEMORY_MAX_MB);
        }

        // Ограничение разрешения / Clamp resolution
        self.width = self.width.clamp(800, 1920);
        self.height = self.height.clamp(600, 1080);

        // Фильтрация никнейма: только ASCII буквы, цифры и _
        // Filter username: only ASCII alphanumeric and underscore
        self.username = self
            .username
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect();

        // Обрезка до 16 символов / Truncate to 16 chars
        if self.username.len() > 16 {
            self.username.truncate(16);
        }

        // Если никнейм короче 3 символов — сбрасываем в пустую строку.
        // Это предотвращает баг "MissingName", когда пустой ник проходил в JVM аргументы.
        // If username is shorter than 3 chars, reset to empty string.
        // This prevents the "MissingName" bug where an empty nick leaked into JVM args.
        if self.username.len() < 3 {
            self.username = "".to_string();
        }
    }
}

// =============================================================================
// RemoteConfig — серверные настройки (read-only для пользователя)
// RemoteConfig — server settings (read-only for the user)
// =============================================================================
// Сохраняется в remote_settings.json. Пользователь НЕ МОЖЕТ их менять через UI или код.
// Saved to remote_settings.json. The user CANNOT change them via UI or code.
// Они нужны для динамического обновления ссылок, баннеров и логотипов без обновления лаунчера.
// They are needed for dynamic updates of links, banners, and logos without a launcher update.
// Загружаются только через функцию fetch_remote_settings() из удалённого URL.
// Loaded only via the fetch_remote_settings() function from a remote URL.

/// Структура серверной (глобальной) конфигурации
/// Server (global) configuration structure
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct RemoteConfig {
    /// Ссылка на Telegram канал (открывается по кнопке в лаунчере)
    /// Link to the Telegram channel (opened via a button in the launcher)
    #[serde(default = "default_link_telegram")]
    pub link_telegram: String,

    /// Ссылка на Discord сервер проекта
    /// Link to the project's Discord server
    #[serde(default = "default_link_discord")]
    pub link_discord: String,

    /// Ссылка на магазин (донат-услуги)
    /// Link to the shop (donation services)
    #[serde(default = "default_link_shop")]
    pub link_shop: String,

    /// Ссылка на новости или группу
    /// Link to news or the group page
    #[serde(default = "default_link_news")]
    pub link_news: String,

    /// Включает или отключает блок с новостями в интерфейсе лаунчера
    /// Enables or disables the news block in the launcher interface
    #[serde(default = "default_true")]
    pub enable_news: bool,

    /// Требовать телеметрию окружения перед синхронизацией.
    ///
    /// Название нейтральное намеренно. На деле это требование живого плагина
    /// защиты: при true лаунчер не запускает игру, если сервер не подтверждает
    /// свежий маркер плагина. Так отключение плагина злоумышленником ради
    /// обхода Gate не открывает вход, а закрывает его.
    #[serde(default)]
    pub require_env_telemetry: bool,

    #[serde(default)]
    pub server_host: String,

    #[serde(default)]
    pub server_port: u16,

    #[serde(default)]
    pub lock_to_server: bool,

    /// Зеркала файла с надписями и адресами интерфейса.
    ///
    /// Пусто — используются встроенные. Список именно здесь, а не в самом
    /// ui.json: файл, который сообщает, где искать сам себя, бесполезен, когда
    /// его адрес и перестал работать.
    ///
    /// Mirrors of the file with interface captions and addresses.
    ///
    /// Empty means the built-in ones. The list lives here rather than inside
    /// ui.json itself: a file that says where to find itself is useless exactly
    /// when its own address stopped working.
    #[serde(default)]
    pub ui_mirrors: Vec<String>,

    /// Прямая ссылка на картинку для фона лаунчера (.jpg / .png)
    /// Direct link to the launcher background image (.jpg / .png)
    #[serde(default)]
    pub launcher_bg: String,

    /// Прямая ссылка на логотип проекта (.png)
    /// Direct link to the project logo (.png)
    #[serde(default)]
    pub launcher_logo: String,

    /// Дополнительные глобальные аргументы JVM, которые будут добавлены ко всем клиентам
    /// Additional global JVM arguments that will be added to all clients
    #[serde(default)]
    pub java_args: String,

    /// Выбор сетевого стека JVM: `auto` (по умолчанию), `on`, `off`.
    ///
    /// `auto` ставит `-Djava.net.preferIPv4Stack=true`, если у машины есть
    /// исходящий IPv4-адрес, и снимает флаг, если его нет. Переключатель нужен
    /// на случай, когда у части игроков верна ровно противоположная настройка:
    /// поправка приезжает файлом настроек, без выпуска новой сборки.
    ///
    /// JVM network stack choice: `auto` (default), `on`, `off`.
    ///
    /// `auto` adds `-Djava.net.preferIPv4Stack=true` when the machine has an
    /// outgoing IPv4 address and drops the flag when it has none. The switch
    /// exists because for some players the opposite setting is the correct one:
    /// the fix then ships as a settings file rather than a new build.
    #[serde(default)]
    pub jvm_ipv4: String,

    // =========================================================================
    // Зеркала источников / Source mirrors
    // =========================================================================
    // Порядок задаётся здесь, поэтому переезд на другой домен не требует
    // выпуска новой версии лаунчера. Встроенные адреса всегда дописываются в
    // конец списка как страховка, см. utils::mirrors::resolve_mirrors.
    //
    // The order is set here, so moving to a different domain does not require
    // shipping a new launcher build. The built-in addresses are always appended
    // as a safety net, see utils::mirrors::resolve_mirrors.
    /// Основание адреса службы разрешений, например `https://auth.example.com`.
    ///
    /// Пусто — берётся встроенный. Нужно на случай, когда домен сменился:
    /// при включённом enforce недоступная служба означает, что на сервер не
    /// попадёт никто, а починка приходит обновлением, которое тоже надо откуда-то
    /// скачать.
    ///
    /// Base address of the permit service, e.g. `https://auth.example.com`.
    ///
    /// Empty means the built-in one is used. Needed when the domain changes: with
    /// enforce on, an unreachable service means nobody gets onto the server at
    /// all, while the fix arrives as an update that also has to be downloaded
    /// from somewhere.
    #[serde(default)]
    pub gate_base: String,

    /// Зеркала настроек / Settings mirrors
    #[serde(default)]
    pub settings_mirrors: Vec<String>,

    /// Зеркала новостей / News mirrors
    #[serde(default)]
    pub news_mirrors: Vec<String>,

    /// Зеркала индекса сборки / Modpack index mirrors
    #[serde(default)]
    pub index_mirrors: Vec<String>,
}

/// Функции для предоставления значений по умолчанию (для serde deserialization)
/// Functions providing default values (for serde deserialization)
fn default_link_telegram() -> String { "https://t.me/inflexus".to_string() }
fn default_link_discord() -> String { "https://discord.gg/KZhbk2UeQz".to_string() }
fn default_link_shop() -> String { "https://notebuns.easydonate.ru/".to_string() }
fn default_link_news() -> String { "https://t.me/inflexus".to_string() }
fn default_true() -> bool { true }

impl Default for RemoteConfig {
    fn default() -> Self {
        Self {
            link_telegram: default_link_telegram(),
            link_discord: default_link_discord(),
            link_shop: default_link_shop(),
            link_news: default_link_news(),
            enable_news: true,
            require_env_telemetry: false,
            server_host: String::new(),
            server_port: 0,
            lock_to_server: false,
            ui_mirrors: Vec::new(),
            launcher_bg: "".to_string(),
            launcher_logo: "".to_string(),
            java_args: "".to_string(),
            jvm_ipv4: "".to_string(),
            // Пустые списки: встроенные зеркала подставит resolve_mirrors.
            // Empty lists: resolve_mirrors supplies the built-in mirrors.
            gate_base: String::new(),
            settings_mirrors: Vec::new(),
            news_mirrors: Vec::new(),
            index_mirrors: Vec::new(),
        }
    }
}

// =============================================================================
// Пути к файлам конфигурации / Config file paths
// =============================================================================

/// Возвращает путь к config.json (пользовательские настройки).
/// Returns the path to config.json (user settings).
fn get_user_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("config.json");
    Ok(path)
}

/// Возвращает путь к remote_settings.json (серверные настройки).
/// Returns the path to remote_settings.json (server settings).
fn get_remote_config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push("remote_settings.json");
    Ok(path)
}

fn notice_marker_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app.path().app_config_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    path.push(".notice_accepted");
    Ok(path)
}

#[tauri::command]
pub fn is_notice_accepted(app: AppHandle) -> bool {
    if notice_marker_path(&app).map(|p| p.exists()).unwrap_or(false) {
        return true;
    }
    if get_config(app.clone()).security_notice_accepted {
        let _ = mark_notice_accepted(app);
        return true;
    }
    false
}

#[tauri::command]
pub fn mark_notice_accepted(app: AppHandle) -> Result<(), String> {
    let path = notice_marker_path(&app)?;
    fs::write(&path, b"1").map_err(|e| e.to_string())
}

// =============================================================================
// Tauri-команды / Tauri commands
// =============================================================================
// Атомарная запись настроек / Atomic settings persistence
// =============================================================================

/// Записывает JSON атомарно: во временный файл рядом, затем переименование.
///
/// `fs::write` сначала обрезает файл до нуля и только потом пишет содержимое.
/// Если процесс умрёт в этом промежутке — выключение питания, краш, завершение
/// антивирусом — на диске останется пустой или обрезанный config.json, и все
/// настройки игрока будут потеряны. Это одна из причин жалоб на «сброс
/// настроек».
///
/// Переименование в пределах одной папки атомарно: файл виден либо полностью
/// старым, либо полностью новым, промежуточного состояния не существует.
///
/// Writes JSON atomically: to a temporary file alongside, then renames.
///
/// `fs::write` first truncates the file to zero and only then writes the
/// content. If the process dies in that window — power loss, crash, termination
/// by antivirus — a zero-length or truncated config.json is left on disk and all
/// of the player's settings are gone. This is one cause of "settings reset"
/// complaints.
///
/// A rename within one directory is atomic: the file is visible as either fully
/// old or fully new, with no intermediate state.
pub(crate) fn write_json_atomic<T: Serialize>(
    path: &std::path::Path,
    value: &T,
) -> Result<(), String> {
    let json = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // Временный файл обязан лежать в той же папке: переименование между томами
    // не атомарно и деградирует до копирования.
    // The temporary file must live in the same directory: a cross-volume rename
    // is not atomic and degrades into a copy.
    let tmp_path = path.with_extension("json.tmp");
    fs::write(&tmp_path, json).map_err(|e| e.to_string())?;

    // Windows не заменяет существующий файл через rename, поэтому убираем цель.
    // Windows will not replace an existing file via rename, so drop the target.
    #[cfg(target_os = "windows")]
    let _ = fs::remove_file(path);

    fs::rename(&tmp_path, path).map_err(|e| {
        let _ = fs::remove_file(&tmp_path);
        e.to_string()
    })
}

/// Читает JSON, переживая повреждённый файл.
///
/// Прежний код глотал ошибку разбора через `.ok()` и молча возвращал значения
/// по умолчанию — то есть повреждённый файл выглядел для игрока как «настройки
/// сбросились сами», без следов в логе и без возможности восстановления.
/// Теперь повреждённый файл сохраняется рядом как `.corrupt` и пишется warning.
///
/// Reads JSON, surviving a corrupted file.
///
/// The previous code swallowed parse errors via `.ok()` and silently returned
/// defaults — so to the player a corrupted file looked like "settings reset
/// themselves", with nothing in the log and no way to recover. The corrupted
/// file is now preserved alongside as `.corrupt` and a warning is logged.
pub(crate) fn read_json_or_default<T: serde::de::DeserializeOwned + Default>(
    path: &std::path::Path,
) -> T {
    if !path.exists() {
        return T::default();
    }

    let Ok(data) = fs::read_to_string(path) else {
        tracing::warn!("[Config] Не удалось прочитать {:?}, берутся значения по умолчанию", path);
        return T::default();
    };

    match serde_json::from_str::<T>(&data) {
        Ok(value) => value,
        Err(e) => {
            let backup = path.with_extension("json.corrupt");
            let _ = fs::rename(path, &backup);
            tracing::warn!(
                "[Config] {:?} повреждён ({}). Копия сохранена в {:?}, применены значения по умолчанию",
                path,
                e,
                backup
            );
            T::default()
        }
    }
}

// =============================================================================
// Эти функции могут быть вызваны прямо из JavaScript (frontend'а) через invoke()
// These functions can be called directly from JavaScript (frontend) via invoke()

/// Запрашивает текущие пользовательские настройки (config.json)
/// Requests the current user settings (config.json)
/// Применяет нормализацию, чтобы исправить повреждённые значения
/// Applies normalization to fix any corrupted values
#[tauri::command]
pub fn get_config(app: AppHandle) -> UserConfig {
    let path = get_user_config_path(&app).ok();
    let mut config = match path.as_ref() {
        Some(p) => read_json_or_default::<UserConfig>(p),
        None => UserConfig::default(),
    };

    let before_mb = config.memory_mb;
    config.normalize(); // Фильтруем некорректные данные (память, плохие символы) / Filter invalid data
    // Если авто-путь поднял устаревший 4 GB (или легаси) до 5/6 GB — сразу
    // записываем на диск, чтобы следующий запуск не «видел» старое значение.
    // If the auto path raised a stale 4 GB (or legacy) value to 5/6 GB — persist
    // immediately so the next launch does not still "see" the old value.
    if config.memory_mb != before_mb {
        if let Some(p) = path {
            let _ = write_json_atomic(&p, &config);
        }
    }
    config
}

/// Сохраняет пользовательские настройки (config.json)
/// Saves user settings (config.json)
/// Гарантированно НЕ затрагивает серверные настройки `RemoteConfig`
/// Guaranteed NOT to affect server settings `RemoteConfig`
#[tauri::command]
pub fn save_config(app: AppHandle, mut config: UserConfig) -> Result<(), String> {
    config.normalize(); // Обязательная нормализация перед сохранением на диск / Mandatory normalization before saving
    let path = get_user_config_path(&app)?;
    write_json_atomic(&path, &config)?;
    crate::utils::crash_log_handler::update_allocated_ram(config.memory_mb);
    Ok(())
}

/// Запрашивает локально кэшированные серверные настройки (remote_settings.json)
/// Requests locally cached server settings (remote_settings.json)
/// У пользователя нет команды `save_remote_config`, что защищает файл от подмены из JS
/// There is no `save_remote_config` command for the user, protecting the file from tampering via JS
#[tauri::command]
pub fn get_remote_config(app: AppHandle) -> RemoteConfig {
    match get_remote_config_path(&app) {
        Ok(path) if path.exists() => fs::read_to_string(&path)
            .ok()
            .and_then(|data| serde_json::from_str::<RemoteConfig>(&data).ok())
            .unwrap_or_default(),
        _ => RemoteConfig::default(), // Если файла нет, возвращаем дефолтные ссылки / If no file, return defaults
    }
}

/// Информация о лимитах RAM для фронтенда (слайдер настроек).
/// RAM limit info for the frontend (settings slider).
#[derive(Serialize, Clone)]
pub struct MemoryInfo {
    pub min_mb: u32,
    pub optimal_min_mb: u32,
    pub optimal_max_mb: u32,
    pub max_mb: u32,
    pub default_mb: u32,
    pub system_total_mb: u32,
}

/// Возвращает лимиты выделяемой памяти и объём RAM системы.
/// Returns RAM allocation limits and total system memory.
#[tauri::command]
pub fn get_memory_info() -> MemoryInfo {
    MemoryInfo {
        min_mb: MEMORY_MIN_MB,
        optimal_min_mb: MEMORY_OPTIMAL_MIN_MB,
        optimal_max_mb: MEMORY_OPTIMAL_MAX_MB,
        max_mb: MEMORY_MAX_MB,
        default_mb: default_memory_mb(),
        system_total_mb: total_system_memory_mb(),
    }
}

/// Адреса для получения серверных настроек (основной - GitHub, резервный - сервер Inflexus)
/// URLs for fetching server settings (primary - GitHub, fallback - Inflexus server)
const REMOTE_SETTINGS_PRIMARY: &str =
    "https://raw.githubusercontent.com/milkycloud-dev/melody-launcher-minecraft/main/settings.json";
const REMOTE_SETTINGS_FALLBACK: &str =
    "https://download.inflexus.world/settings.json";

/// Собирает серверные настройки из live.json.
///
/// Ключи раскладываются по тем же именам, что и в старом settings.json, поэтому
/// структура RemoteConfig не меняется, а недостающее берётся из значений по
/// умолчанию.
fn remote_config_from_live(live: &crate::launcher::live::Live) -> RemoteConfig {
    let mut map = serde_json::Map::new();

    for (key, value) in live.settings.iter().chain(live.conditions.iter()) {
        map.insert(key.clone(), value.clone());
    }

    for (from, to) in [
        ("telegram", "link_telegram"),
        ("discord", "link_discord"),
        ("shop", "link_shop"),
        ("news", "link_news"),
    ] {
        if let Some(url) = live.links.get(from) {
            map.insert(to.to_string(), serde_json::Value::String(url.clone()));
        }
    }
    if !map.contains_key("link_news") {
        if let Some(url) = live.links.get("telegram") {
            map.insert("link_news".to_string(), serde_json::Value::String(url.clone()));
        }
    }

    if let Some(gate) = live.endpoints.get("gate") {
        map.insert("gate_base".to_string(), serde_json::Value::String(gate.clone()));
    }

    let self_mirrors = live.mirror_list("live");
    for (list, field) in [
        (self_mirrors.clone(), "settings_mirrors"),
        (self_mirrors, "ui_mirrors"),
        (live.mirror_list("news"), "news_mirrors"),
        (live.mirror_list("index"), "index_mirrors"),
    ] {
        if !list.is_empty() {
            map.insert(
                field.to_string(),
                serde_json::Value::Array(
                    list.into_iter().map(serde_json::Value::String).collect(),
                ),
            );
        }
    }

    serde_json::from_value::<RemoteConfig>(serde_json::Value::Object(map)).unwrap_or_default()
}

/// Накладывает раздел settings единого конфига поверх старого settings.json.
///
/// Старый файл остаётся источником для сборок до 5.1.3 и потому продолжает
/// жить, но спорить с новым ему нельзя: иначе переключатель, выставленный в
/// config-v6.json, не доехал бы до людей, а именно ради этого он там и лежит.
///
/// Недоступный единый конфиг ничего не ломает — остаются значения старого
/// файла.
async fn overlay_unified_settings(
    client: &reqwest::Client,
    cached: &RemoteConfig,
    ts: u64,
    target: &mut serde_json::Value,
) -> bool {
    let mirrors = crate::utils::mirrors::resolve_mirrors(
        &cached.ui_mirrors,
        crate::launcher::uitext::UI_MIRRORS,
    );
    let Some((_, body)) =
        crate::utils::mirrors::fetch_first_available(client, &mirrors, ts).await
    else {
        return false;
    };
    let Ok(unified) = serde_json::from_str::<serde_json::Value>(&body) else {
        return false;
    };
    let Some(settings) = unified.get("settings").and_then(|v| v.as_object()) else {
        return false;
    };
    let Some(map) = target.as_object_mut() else {
        return false;
    };
    for (key, value) in settings {
        map.insert(key.clone(), value.clone());
    }
    true
}

/// Загрузить серверные настройки из удалённого settings.json и сохранить локально.
/// Вызывается при старте лаунчера. Пользователь НЕ может вызвать запись напрямую.
/// Fetch server settings from remote settings.json and save locally.
/// Called on launcher start. User CANNOT trigger a direct write.
#[tauri::command]
pub async fn fetch_remote_settings(app: AppHandle) -> Result<RemoteConfig, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("NoteBuns Launcher")
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    let ts = crate::utils::mirrors::cache_buster();

    // Единый live.json — первый и единственный, когда он доступен. Старая пара
    // файлов читается только если его нет, поэтому спорить им не с чем.
    {
        let cached = get_remote_config(app.clone());
        if let Some(live) = crate::launcher::live::fetch_live(&cached.settings_mirrors).await {
            let config = remote_config_from_live(&live);
            crate::minecraft::gate::set_gate_base(&config.gate_base);
            if let Ok(path) = get_remote_config_path(&app) {
                let _ = write_json_atomic(&path, &config);
            }
            return Ok(config);
        }
    }

    // Зеркала берутся из уже сохранённых настроек: если сервер в прошлый раз
    // сообщил новый адрес, он будет опрошен и в этот раз — даже когда GitHub
    // недоступен. Встроенные адреса всегда дописываются в хвост.
    //
    // The mirror list comes from the settings already on disk: if the server
    // announced a new address last time, it is queried this time too — even when
    // GitHub is unreachable. The built-ins are always appended.
    let cached = get_remote_config(app.clone());
    let mirrors = crate::utils::mirrors::resolve_mirrors(
        &cached.settings_mirrors,
        crate::utils::mirrors::SETTINGS_MIRRORS,
    );

    let mut remote: Option<RemoteConfig> = None;
    if let Some((source, body)) =
        crate::utils::mirrors::fetch_first_available(&client, &mirrors, ts).await
    {
        match serde_json::from_str::<serde_json::Value>(&body) {
            Ok(mut value) => {
                let overlaid = overlay_unified_settings(&client, &cached, ts, &mut value).await;
                match serde_json::from_value::<RemoteConfig>(value) {
                    Ok(config) => {
                        tracing::info!(
                            "Remote settings загружены с {}{}",
                            source,
                            if overlaid { " + единый конфиг" } else { "" }
                        );
                        remote = Some(config);
                    }
                    Err(e) => tracing::warn!("Некорректный settings.json с {}: {}", source, e),
                }
            }
            Err(e) => {
                tracing::warn!("Некорректный settings.json с {}: {}", source, e);
            }
        }
    }

    let config = remote.unwrap_or_else(|| {
        tracing::warn!("Не удалось загрузить remote settings, используем локальный кэш / дефолты");
        // Пытаемся вернуть кэшированные / Try to return cached
        get_remote_config(app.clone())
    });

    // Адрес службы разрешений применяем сразу, ещё до сохранения кэша.
    //
    // Он берётся и из кэша тоже: если сеть недоступна, а домен когда-то менялся,
    // лаунчер должен пользоваться последним известным адресом, а не встроенным,
    // который уже мог перестать существовать.
    //
    // The permit service address is applied at once, before the cache is saved.
    //
    // It also comes from the cache: if the network is down and the domain has
    // changed at some point, the launcher must use the last known address rather
    // than the built-in one, which may no longer exist.
    crate::minecraft::gate::set_gate_base(&config.gate_base);

    // Сохраняем в remote_settings.json (кэш для оффлайн-режима)
    // Save to remote_settings.json (cache for offline mode)
    if let Ok(path) = get_remote_config_path(&app) {
        let _ = write_json_atomic(&path, &config);
    }

    Ok(config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::launcher::live::Live;

    fn live_from(json: &str) -> Live {
        serde_json::from_str::<Live>(json).unwrap()
    }

    #[test]
    fn live_fills_links_gate_and_mirrors() {
        let live = live_from(
            r#"{
                "settings": { "enable_news": false, "java_args": "-Xmx{RAM}m" },
                "conditions": { "lock_to_server": true, "require_env_telemetry": true },
                "endpoints": { "gate": "https://auth.example" },
                "links": { "discord": "https://d", "telegram": "https://t", "shop": "https://s" },
                "mirrors": {
                    "live": ["https://a/live.json"],
                    "news": ["https://a/news.json"],
                    "index": ["https://a/index.json"]
                }
            }"#,
        );

        let config = remote_config_from_live(&live);

        assert_eq!(config.gate_base, "https://auth.example");
        assert_eq!(config.link_discord, "https://d");
        assert_eq!(config.link_telegram, "https://t");
        assert_eq!(config.link_shop, "https://s");
        assert_eq!(config.link_news, "https://t");
        assert!(!config.enable_news);
        assert!(config.lock_to_server);
        assert!(config.require_env_telemetry);
        assert_eq!(config.java_args, "-Xmx{RAM}m");
        assert_eq!(config.settings_mirrors, vec!["https://a/live.json".to_string()]);
        assert_eq!(config.ui_mirrors, vec!["https://a/live.json".to_string()]);
        assert_eq!(config.news_mirrors, vec!["https://a/news.json".to_string()]);
        assert_eq!(config.index_mirrors, vec!["https://a/index.json".to_string()]);
    }

    #[test]
    fn network_stack_switch_reaches_the_launch_command() {
        use crate::minecraft::net_stack::{parse_ipv4_mode, prefer_ipv4_flag, Ipv4Mode, PREFER_IPV4_FLAG};

        let config = remote_config_from_live(&live_from(
            r#"{"settings": {"jvm_ipv4": "off"}}"#,
        ));
        assert_eq!(config.jvm_ipv4, "off");
        assert_eq!(parse_ipv4_mode(&config.jvm_ipv4), Ipv4Mode::ForceOff);
        assert_eq!(prefer_ipv4_flag(&config.jvm_ipv4), None);

        let silent = remote_config_from_live(&live_from(r#"{"settings": {}}"#));
        assert!(silent.jvm_ipv4.is_empty());
        assert_eq!(parse_ipv4_mode(&silent.jvm_ipv4), Ipv4Mode::Auto);
        assert_eq!(
            prefer_ipv4_flag(&silent.jvm_ipv4),
            Some(PREFER_IPV4_FLAG.to_string()),
            "молчание настроек не должно снимать флаг на машине с IPv4"
        );
    }

    #[test]
    fn missing_sections_fall_back_to_defaults() {
        let config = remote_config_from_live(&live_from(r#"{"ui":{"a":"b"}}"#));
        let plain = RemoteConfig::default();

        assert_eq!(config.link_discord, plain.link_discord);
        assert_eq!(config.enable_news, plain.enable_news);
        assert!(config.settings_mirrors.is_empty());
        assert!(config.gate_base.is_empty());
    }
}
