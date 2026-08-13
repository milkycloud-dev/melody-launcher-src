// =============================================================================
// Главный модуль лаунчера NoteBuns / NoteBuns Launcher Main Module
// =============================================================================
//
// Точка входа приложения. Управляет:
// Application entry point. Manages:
//   - Регистрацией Tauri-команд / Tauri command registration
//   - Окном приложения (показ/скрытие) / Application window (show/hide)
//   - Пайплайном запуска игры / Game launch pipeline
//   - Обновлением лаунчера / Launcher self-update
//   - Фоновым мониторингом целостности модов / Background mod integrity monitoring
//   - Логированием / Logging
// =============================================================================

#![windows_subsystem = "windows"]

mod error;
mod java;
mod launcher;
mod minecraft;
mod utils;
mod twitch;

use crate::error::{set_global_error, GLOBAL_ERROR};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager,
};

#[cfg(target_os = "windows")]
#[allow(unused_imports)]
use std::os::windows::process::CommandExt;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub static ACTIVE_MINECRAFT_PID: AtomicU32 = AtomicU32::new(0);

/// Идёт ли прямо сейчас подготовка запуска.
///
/// Отдельно от PID игры: между нажатием и стартом JVM проходят минуты
/// синхронизации, и всё это время процесса игры ещё нет, а второй проход по тем
/// же файлам уже способен их испортить.
static LAUNCH_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

/// Пропуск на один проход пайплайна. Освобождается сам на любом выходе —
/// включая ранний возврат по ошибке, где `store(false)` легко забыть.
struct LaunchSlot;

impl LaunchSlot {
    fn take() -> Option<Self> {
        LAUNCH_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| LaunchSlot)
    }
}

impl Drop for LaunchSlot {
    fn drop(&mut self) {
        LAUNCH_IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

/// Жив ли процесс игры, за которым мы следим.
///
/// Записанный PID сам по себе не доказательство: наблюдающая задача может выйти
/// раньше, чем обнулит его, и тогда номер остался бы висеть до перезапуска
/// лаунчера, навсегда запретив запуск. Поэтому номер проверяется у системы, а
/// мёртвый — стирается.
pub fn game_is_running() -> bool {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let pid = ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst);
    if pid == 0 {
        return false;
    }

    let mut system = System::new();
    let watched = Pid::from_u32(pid);
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[watched]),
        true,
        ProcessRefreshKind::nothing(),
    );

    if system.process(watched).is_some() {
        true
    } else {
        ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
        false
    }
}

/// Идёт ли игра, запущенная мимо этого запуска лаунчера.
///
/// Свой номер процесса живёт только в памяти: если лаунчер перезапускали, пока
/// игра шла — обновлением или руками, — новый запуск о ней ничего не знает и
/// идёт писать в файлы, которые она держит. Поэтому спрашиваем систему: есть ли
/// java, работающая в нашей игровой папке.
fn foreign_game_running(app: &AppHandle) -> bool {
    let config = crate::launcher::config::get_config(app.clone());
    let game_dir = config.get_absolute_game_dir(app);
    match minecraft::session_probe::find_running_game(&game_dir) {
        Some(pid) => {
            tracing::warn!("[Launch] Игра уже работает мимо этой сессии (PID {})", pid);
            true
        }
        None => false,
    }
}

/// Почему второй запуск невозможен, если он невозможен.
///
/// Второй проход пайплайна пишет в те же файлы сборки, которые держит открытыми
/// работающая JVM. Запись падает с «Отказано в доступе», и игрок видел жалобу на
/// права там, где на самом деле нельзя запускать игру дважды.
fn second_launch_refusal(game_running: bool, launch_busy: bool) -> Option<&'static str> {
    if game_running {
        return Some("Игра уже запущена. Закройте её, прежде чем запускать снова.");
    }
    if launch_busy {
        return Some("Запуск уже идёт — дождитесь его окончания.");
    }
    None
}

/// Завершает процесс игры и его потомков.
///
/// Раньше здесь запускался `taskkill /F /T` (и `kill`/`pkill` на Unix). Запуск
/// внешней утилиты-убийцы процессов — классический признак вредоносного ПО для
/// эвристик антивирусов, из-за чего лаунчер попадал в ложные срабатывания.
/// Теперь завершение идёт через нативный API ОС (TerminateProcess/kill(2))
/// силами sysinfo: без порождения сторонних процессов и без консольных окон.
///
/// Область действия строго ограничена деревом процессов, которое породил сам
/// лаунчер: завершается только `root_pid` и его потомки. Чужие процессы этот
/// код тронуть не может даже при ошибке в вызывающем коде.
///
/// Terminates the game process and its descendants.
///
/// This used to shell out to `taskkill /F /T` (and `kill`/`pkill` on Unix).
/// Spawning an external process-killing utility is a classic malware signal for
/// antivirus heuristics, which is what put the launcher into false positives.
/// Termination now goes through the native OS API (TerminateProcess/kill(2)) via
/// sysinfo: no child processes spawned, no console windows.
///
/// The scope is strictly limited to the process tree the launcher itself
/// spawned: only `root_pid` and its descendants are terminated. This code cannot
/// touch unrelated processes even if the caller passes a wrong PID.
pub fn kill_process_by_pid(root_pid: u32) {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    if root_pid == 0 {
        return;
    }
    tracing::info!("[KILL_PROCESS] Завершение дерева процессов PID {}", root_pid);

    // Список процессов нужен только ради связей родитель-потомок, поэтому
    // запрашиваем минимум данных: без командных строк, окружения и памяти.
    // The process list is needed only for parent-child links, so we ask for the
    // bare minimum: no command lines, environment or memory statistics.
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing(),
    );

    // Обходим дерево вниз от корня, собирая только наших потомков.
    // Walk the tree downwards from the root, collecting only our descendants.
    let root = Pid::from_u32(root_pid);
    let mut targets = vec![root];
    let mut scan_index = 0;
    while scan_index < targets.len() {
        let parent = targets[scan_index];
        for (pid, process) in system.processes() {
            if process.parent() == Some(parent) && !targets.contains(pid) {
                targets.push(*pid);
            }
        }
        scan_index += 1;
    }

    // Потомки завершаются раньше корня, иначе они осиротеют и переживут вызов.
    // Children are terminated before the root, otherwise they get orphaned and
    // outlive this call.
    for pid in targets.iter().rev() {
        if let Some(process) = system.process(*pid) {
            if !process.kill() {
                tracing::warn!("[KILL_PROCESS] Не удалось завершить PID {}", pid);
            }
        }
    }
}

pub fn kill_active_game() {
    let pid = ACTIVE_MINECRAFT_PID.swap(0, Ordering::SeqCst);
    if pid > 0 {
        kill_process_by_pid(pid);
    }
}

// =============================================================================
// Структуры событий / Event Structures
// =============================================================================

/// Событие статуса запуска, транслируемое во фронтенд.
/// Launch status event, broadcast to the frontend.
#[derive(Serialize, Clone)]
pub struct LaunchEvent {
    /// Текстовый статус для отображения / Status text for display
    pub status: String,
    /// Прогресс в процентах (0-100) / Progress percentage (0-100)
    pub progress: u8,
    /// Скорость загрузки в MB/s / Download speed in MB/s
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_mb_s: Option<f64>,
    /// Оставшееся время в секундах / Remaining time in seconds
    #[serde(skip_serializing_if = "Option::is_none")]
    pub eta_seconds: Option<u64>,
    /// Скачано MB / Downloaded MB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub downloaded_mb: Option<f64>,
    /// Всего MB / Total MB
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_mb: Option<f64>,
    /// Имя текущего скачиваемого файла / Name of the file currently downloading
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_file: Option<String>,
}

/// Событие закрытия игры (с информацией о краше).
/// Game-closed event (with crash information).
#[derive(Serialize, Clone)]
pub struct GameClosedEvent {
    pub crashed: bool,
    pub exit_code: Option<i32>,
}

/// Один слайд внутри карточки-прокрута ("carousel").
/// A single slide inside a "carousel" card.
#[derive(Serialize, Deserialize, Clone, Default)]
pub struct NewsSlide {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub link: String,
}

/// Тип новостной карточки: обычная ("card", по умолчанию — для старых записей
/// без поля `type`) или горизонтальный прокрут из нескольких слайдов ("carousel").
/// News card type: a regular card ("card", the default — for legacy records
/// without a `type` field) or a horizontal scroll/carousel of multiple slides
/// ("carousel").
fn default_news_type() -> String {
    "card".to_string()
}

/// Структура новостной записи V3 (загружается из /cloud/news/news_v3.json).
/// `span` задаёт размер карточки в сетке: "1x1", "2x1", "1x2" или "2x2".
/// `type` = "carousel" превращает карточку в горизонтальный прокрут `slides`
/// (карточка занимает тот же span, `title`/`description`/`image`/`link`
/// верхнего уровня в этом случае игнорируются).
/// V3 news item structure (fetched from /cloud/news/news_v3.json).
/// `span` sets the card size in the grid: "1x1", "2x1", "1x2" or "2x2".
/// `type` = "carousel" turns the card into a horizontal scroll of `slides`
/// (the card still occupies the same span; the top-level `title`/`description`/
/// `image`/`link` are ignored in that case).
#[derive(Serialize, Deserialize, Clone)]
pub struct NewsItem {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_news_type", rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub image: String,
    #[serde(default)]
    pub link: String,
    #[serde(default)]
    pub span: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub slides: Vec<NewsSlide>,
}

// =============================================================================
// Глобальная ошибка / Global Error
// =============================================================================

/// Читает последнее сообщение об ошибке из глобального состояния
fn get_last_error_value() -> String {
    GLOBAL_ERROR.read().unwrap().clone().unwrap_or_default()
}

/// Записывает новую ошибку в глобальное состояние и возвращает её же
fn set_client_error(message: impl Into<String>) -> String {
    let message = message.into();
    set_global_error(message.clone());
    message
}

/// Возвращает текущую метку времени (Unix, секунды) для обхода кэша.
/// GitHub raw кэширует ответы ~5 минут; добавляя `?t=<ts>`, мы гарантированно
/// получаем свежую версию файла, а не устаревшую из CDN.
/// Returns the current Unix timestamp (seconds) for cache busting.
/// GitHub raw caches responses for ~5 minutes; by appending `?t=<ts>` we always
/// get a fresh version of the file instead of a stale one from the CDN.
fn cache_bust_ts() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// =============================================================================
// Эмиттеры событий / Event Emitters
// =============================================================================

/// Отправить простое событие статуса (без данных о скорости).
/// Emit a simple status event (without speed data).
pub fn emit_launch<R: tauri::Runtime>(app: &AppHandle<R>, status: impl Into<String>, progress: u8) {
    let _ = app.emit(
        "launch-status",
        LaunchEvent {
            status: status.into(),
            progress,
            speed_mb_s: None,
            eta_seconds: None,
            downloaded_mb: None,
            total_mb: None,
            current_file: None,
        },
    );
}

/// Отправить полное событие статуса (скорость, ETA, объём, текущий файл).
/// Emit a full status event (speed, ETA, volume, current file).
pub fn emit_launch_full<R: tauri::Runtime>(
    app: &AppHandle<R>,
    status: impl Into<String>,
    progress: u8,
    speed: f64,
    eta: u64,
    dl: f64,
    total: f64,
    current_file: &str,
) {
    let _ = app.emit(
        "launch-status",
        LaunchEvent {
            status: status.into(),
            progress,
            speed_mb_s: Some(speed),
            eta_seconds: Some(eta),
            downloaded_mb: Some(dl),
            total_mb: Some(total),
            current_file: if current_file.is_empty() {
                None
            } else {
                Some(current_file.to_string())
            },
        },
    );
}

// =============================================================================
// Управление окном / Window Management
// =============================================================================

/// Показать главное окно лаунчера.
/// Show the main launcher window.

pub fn shutdown_launcher(app: &AppHandle) {
    let nick = crate::launcher::config::get_config(app.clone()).username;
    let had_game = ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst) > 0;
    let (done_tx, done_rx) = std::sync::mpsc::channel::<()>();

    tauri::async_runtime::spawn(async move {
        let _ = utils::crash_log_handler::on_app_exit(&nick).await;
        if had_game {
            let hwid = utils::crash_log_handler::generate_hwid();
            if let Err(e) = minecraft::gate::revoke_entry_permit(&nick, &hwid).await {
                tracing::warn!("[Gate] Отзыв при закрытии не удался: {}", e);
            }
        }
        let _ = done_tx.send(());
    });

    let _ = done_rx.recv_timeout(std::time::Duration::from_secs(4));
    kill_active_game();
    std::process::exit(0);
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = window.eval("window.dispatchEvent(new Event('resize'));");
    }
}

/// Свернуть главное окно лаунчера в трей/панель при запуске игры.
/// Minimize the main launcher window to preserve the WebView2 DirectX swapchain surface.
pub fn hide_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.minimize();
    }
}

/// Полностью убрать окно из панели задач — только по явной команде из трея.
///
/// Обычное сворачивание оставляет лаунчер в панели задач, как любое приложение.
/// Прятать его туда самому нельзя: человек ищет окно там, где привык, а не в
/// углу у часов.
pub fn stash_to_tray(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.hide();
    }
}

// =============================================================================
// Tauri-команды / Tauri Commands
// =============================================================================

/// Получить последнюю ошибку (для отображения в UI).
/// Get the last error (for UI display).
#[tauri::command]
fn get_last_error() -> String {
    get_last_error_value()
}

/// Что лаунчер знает о своей способности обновиться.
///
/// Отдельно от самой проверки обновления: та отвечает «есть ли новая версия», а
/// эта — «сможем ли мы вообще её получить». Разница важна для игрока, у которого
/// доступ к GitHub закрыт: он годами сидит на старой сборке и не понимает, что
/// обновления просто не доезжают.
#[derive(serde::Serialize, Clone, Default)]
pub struct UpdateAccess {
    /// GitHub отвечает. Файл обновления лежит только там.
    pub github: bool,
    /// Версию выпуска удалось узнать (с GitHub или с нашего зеркала).
    pub known: bool,
    pub latest: String,
    pub current: String,
    /// Известная версия строго новее установленной.
    pub newer: bool,
    /// Короткая причина отказа — для журнала и окна.
    pub detail: String,
}

/// Проверяет, дойдёт ли до игрока обновление.
#[tauri::command]
async fn check_update_access(app: AppHandle) -> UpdateAccess {
    let current = app.package_info().version.to_string();

    // Обе проверки идут разом, а не по очереди. Порознь на мёртвой связи они
    // складывают свои ожидания, и окно появляется через минуту с лишним — когда
    // человек уже нажал «Играть» и решил, что лаунчер сломался.
    let ((github, detail), release) = tokio::join!(
        utils::fetchmanifest::probe_github(),
        utils::fetchmanifest::fetch_github_release()
    );

    let latest = release
        .map(|r| {
            r.tag_name
                .trim_start_matches(|c| c == 'v' || c == 'V')
                .trim()
                .to_string()
        })
        .unwrap_or_default();

    let newer = !latest.is_empty() && is_newer_version(&latest, &current);
    if !github {
        tracing::warn!("[Update] GitHub недоступен: {}", detail);
    }

    UpdateAccess {
        github,
        known: !latest.is_empty(),
        latest,
        current,
        newer,
        detail,
    }
}

/// Проверить наличие обновления лаунчера через GitHub API.
/// Check for a launcher update via GitHub API.
#[tauri::command]
async fn check_launcher_update(app: AppHandle) -> Result<Option<String>, String> {
    let release = utils::fetchmanifest::fetch_github_release().await;

    let release = match release {
        Some(r) => r,
        _ => return Ok(None),
    };

    let current = app.package_info().version.to_string();
    let remote = release.tag_name.trim_start_matches(|c| c == 'v' || c == 'V').trim().to_string();

    // Обновляемся ТОЛЬКО когда серверная версия строго новее локальной.
    //
    // Раньше здесь стояло `current != remote`, то есть обновлением считалось
    // любое расхождение. Если на машине уже стоит сборка новее той, что лежит
    // в релизе на GitHub (у тестировщика, или после отката релиза), лаунчер
    // предлагал «обновиться» на старую версию и откатывал сам себя.
    //
    // Update ONLY when the server version is strictly newer than the local one.
    //
    // This used to be `current != remote`, treating any difference as an update.
    // If the machine already runs a build newer than the GitHub release (a
    // tester, or after a release rollback), the launcher offered an "update" to
    // the older version and downgraded itself.
    if !remote.is_empty() && is_newer_version(&remote, &current) {
        Ok(Some(remote))
    } else {
        Ok(None)
    }
}

/// Разбирает версию вида "5.0.1" в сравнимый кортеж. Нечисловые хвосты
/// (например "-beta") отбрасываются: сравниваются только числовые компоненты.
/// Parses a version like "5.0.1" into a comparable tuple. Non-numeric suffixes
/// (e.g. "-beta") are dropped: only the numeric components are compared.
fn parse_version(value: &str) -> (u32, u32, u32) {
    let mut parts = value
        .trim()
        .trim_start_matches(|c| c == 'v' || c == 'V')
        .split('.')
        .map(|part| {
            part.chars()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .parse::<u32>()
                .unwrap_or(0)
        });
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

/// Строго ли `candidate` новее `current`.
/// Whether `candidate` is strictly newer than `current`.
pub(crate) fn is_newer_version(candidate: &str, current: &str) -> bool {
    parse_version(candidate) > parse_version(current)
}

/// Скачать и установить обновление лаунчера (Windows/Linux).
/// Эта функция запускается, когда версия в манифесте GitHub новее локальной версии.
/// После успешного скачивания, лаунчер создает временный скрипт (.bat или .sh)
/// который закрывает старый лаунчер, заменяет файл и запускает новый лаунчер.
async fn perform_launcher_update(
    app: &AppHandle, release: &utils::fetchmanifest::GithubRelease,
) -> Result<(), String> {
    // Определяем суффикс исполняемого файла для текущей ОС
    // Determine file suffix for the current OS
    #[cfg(target_os = "windows")]
    let suffix = ".exe";
    #[cfg(target_os = "macos")]
    let suffix = ".zip";
    #[cfg(target_os = "linux")]
    let suffix = "AppImage";

    let update_asset = release
        .assets
        .iter()
        .find(|a| a.name.ends_with(suffix))
        .ok_or_else(|| "В релизе на GitHub отсутствует файл для вашей ОС".to_string())?;

    let update_url = update_asset.browser_download_url.clone();

    // Контрольная сумма релиза публикуется CI как sidecar-ассет "<имя>.sha256".
    // Если он есть — проверка обязательна и несовпадение прерывает обновление.
    // Старые релизы без sidecar продолжают обновляться (с предупреждением в логе),
    // иначе клиенты на старых версиях потеряли бы возможность обновиться.
    //
    // The release checksum is published by CI as a "<name>.sha256" sidecar asset.
    // When present, verification is mandatory and a mismatch aborts the update.
    // Legacy releases without the sidecar still update (with a logged warning),
    // otherwise clients on old versions could never update again.
    let sha_asset_name = format!("{}.sha256", update_asset.name);
    let expected_sha: Option<String> = match release
        .assets
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(&sha_asset_name))
    {
        Some(sha_asset) => {
            let client = utils::fetchmanifest::build_client()?;
            let text = client
                .get(&sha_asset.browser_download_url)
                .send()
                .await
                .map_err(|e| format!("Ошибка загрузки контрольной суммы: {}", e))?
                .text()
                .await
                .map_err(|e| format!("Ошибка чтения контрольной суммы: {}", e))?;

            // Формат sha256sum: "<hex>  <имя файла>" либо просто "<hex>".
            // sha256sum format: "<hex>  <filename>" or a bare "<hex>".
            let digest = text
                .split_whitespace()
                .next()
                .unwrap_or("")
                .trim()
                .to_lowercase();

            if digest.len() != 64 || !digest.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err("Некорректный формат контрольной суммы обновления".to_string());
            }
            Some(digest)
        }
        None => {
            tracing::warn!(
                "[Update] Релиз {} не содержит {} — обновление устанавливается без проверки целостности",
                release.tag_name,
                sha_asset_name
            );
            None
        }
    };

    // Получаем абсолютный путь к текущему исполняемому файлу лаунчера
    let current_exe = std::env::current_exe()
        .map_err(|e| format!("Не удалось определить путь к лаунчеру: {}", e))?;

    // Новый файл кладём РЯДОМ с текущим лаунчером, а не в системный Temp.
    // Переименование атомарно только в пределах одного тома, а Temp часто живёт
    // на другом диске — тогда «атомарная» замена молча превращается в копирование.
    //
    // The new file is staged NEXT TO the current launcher, not in the system
    // Temp directory. A rename is atomic only within one volume, and Temp often
    // lives on a different drive, which silently turns the "atomic" swap into a
    // copy.
    let install_dir = current_exe
        .parent()
        .ok_or_else(|| "Не удалось определить папку лаунчера".to_string())?
        .to_path_buf();
    let update_path = install_dir.join("NoteBuns.update.new");
    let backup_path = install_dir.join("NoteBuns.update.old");

    emit_launch(app, "Скачивание обновления...", 10);

    let client = utils::fetchmanifest::build_download_client()?;
    let resp = client
        .get(&update_url)
        .send()
        .await
        .map_err(|e| format!("Ошибка загрузки обновления: {}", e))?;

    if !resp.status().is_success() {
        return Err(format!("Сервер вернул ошибку: {}", resp.status()));
    }

    let bytes = resp
        .bytes()
        .await
        .map_err(|e| format!("Ошибка чтения обновления: {}", e))?;

    tokio::fs::write(&update_path, &bytes)
        .await
        .map_err(|e| format!("Ошибка сохранения обновления: {}", e))?;

    // Проверка SHA-256 обновления (если доступна)
    // Verify SHA-256 of the update (if available)
    if let Some(sha) = expected_sha {
        if !sha.is_empty() {
            emit_launch(app, "Проверка обновления...", 12);
            let valid = crate::utils::hash::verify_hash(update_path.to_str().unwrap_or(""), &sha)
                .await
                .unwrap_or(false);

            if !valid {
                let _ = tokio::fs::remove_file(&update_path).await;
                return Err("Контрольная сумма обновления лаунчера не совпала".to_string());
            }
        }
    }

    emit_launch(app, "Применение обновления...", 14);

    // На macOS ассет релиза — это .zip с бандлом NoteBuns.app, а current_exe()
    // указывает внутрь бандла (NoteBuns.app/Contents/MacOS/NoteBuns).
    // Переименовать ZIP-архив поверх исполняемого файла — значит уничтожить
    // установку: бандл останется на месте, но внутри будет лежать архив.
    // Подмена бандла целиком требует отдельной логики (распаковка, замена
    // директории, снятие карантина), которой здесь нет.
    //
    // On macOS the release asset is a .zip containing the NoteBuns.app bundle,
    // while current_exe() points inside the bundle
    // (NoteBuns.app/Contents/MacOS/NoteBuns). Renaming a ZIP archive over the
    // executable would destroy the installation: the bundle would remain in
    // place with an archive inside it. Replacing the whole bundle needs separate
    // logic (unpack, swap the directory, clear quarantine) which does not exist
    // here.
    #[cfg(target_os = "macos")]
    {
        let _ = std::fs::remove_file(&update_path);
        return Err(
            "Автообновление на macOS пока не поддерживается — скачайте новую версию вручную со страницы релизов"
                .to_string(),
        );
    }

    // Исполняемый бит нужен до подмены, иначе новый лаунчер не запустится.
    // The executable bit must be set before the swap, otherwise the new launcher
    // will not start.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&update_path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("Ошибка установки прав на обновление: {}", e))?;
    }

    // Атомарная подмена методом «rename-swap».
    //
    // Раньше здесь создавался временный .bat/.sh, который запускался через
    // `cmd /C`. Связка «скачать файл -> записать скрипт в Temp -> запустить его
    // интерпретатором -> подменить свой собственный .exe» — это в точности
    // поведение дроппера, и именно она давала антивирусные ложные срабатывания.
    //
    // Windows не даёт перезаписать запущенный .exe, но РАЗРЕШАЕТ его
    // переименовать: дескриптор остаётся валидным, а имя освобождается. Этого
    // достаточно, чтобы обойтись без скриптов и сторонних интерпретаторов.
    //
    // Atomic swap via the "rename-swap" pattern.
    //
    // This used to write a temporary .bat/.sh and run it through `cmd /C`. The
    // chain "download a file -> write a script to Temp -> run it through an
    // interpreter -> replace your own .exe" is exactly dropper behaviour, and it
    // is what produced the antivirus false positives.
    //
    // Windows refuses to overwrite a running .exe but DOES allow renaming it:
    // the open handle stays valid while the name is freed. That is enough to do
    // the swap without any scripts or external interpreters.
    let _ = std::fs::remove_file(&backup_path);

    std::fs::rename(&current_exe, &backup_path)
        .map_err(|e| format!("Не удалось освободить файл лаунчера: {}", e))?;

    if let Err(e) = std::fs::rename(&update_path, &current_exe) {
        // Откат: возвращаем прежний лаунчер на место, иначе установка
        // останется без исполняемого файла.
        // Roll back: put the previous launcher back, otherwise the installation
        // is left with no executable at all.
        let _ = std::fs::rename(&backup_path, &current_exe);
        return Err(format!("Не удалось установить обновление: {}", e));
    }

    // Новому процессу передаётся PID текущего, чтобы он дождался его смерти.
    //
    // Без этого срабатывает плагин single-instance: новый лаунчер стартует,
    // видит ещё живой старый процесс, передаёт ему аргументы и немедленно
    // завершается. Следом старый делает app.exit(0) — и у игрока не остаётся
    // ни одного запущенного лаунчера. Обновление на диске при этом применено,
    // поэтому баг выглядит как «кнопка обновления просто закрывает программу».
    // В прежнем .bat ту же роль играл `timeout /t 2`.
    //
    // The new process receives the current PID so it can wait for it to die.
    //
    // Without this the single-instance plugin kicks in: the new launcher starts,
    // sees the still-running old process, forwards its arguments to it and exits
    // immediately. The old one then calls app.exit(0) — leaving the player with
    // no running launcher at all. The update is applied on disk, so the bug
    // looks like "the update button just closes the program". The old .bat used
    // `timeout /t 2` for the same purpose.
    std::process::Command::new(&current_exe)
        .current_dir(&install_dir)
        .arg(format!("{}{}", UPDATED_FROM_ARG, std::process::id()))
        .spawn()
        .map_err(|e| format!("Не удалось запустить обновлённый лаунчер: {}", e))?;

    app.exit(0);
    Ok(())
}

/// Префикс аргумента, которым обновлённый лаунчер получает PID предшественника.
/// Argument prefix carrying the predecessor PID to the updated launcher.
const UPDATED_FROM_ARG: &str = "--updated-from=";

/// Максимальное ожидание завершения старого лаунчера после обновления.
/// Maximum wait for the old launcher to exit after an update.
const UPDATE_HANDOVER_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// Ждёт завершения процесса-предшественника после самообновления.
///
/// Вызывается ДО сборки Tauri, то есть до инициализации плагина single-instance:
/// к моменту его проверки старый процесс уже мёртв и конфликта экземпляров нет.
/// Таймаут страхует от зависшего предшественника — лучше показать второе окно,
/// чем не запуститься вовсе.
///
/// Waits for the predecessor process to exit after a self-update.
///
/// Called BEFORE building Tauri, i.e. before the single-instance plugin
/// initialises: by the time it runs its check the old process is already gone
/// and there is no instance conflict. The timeout guards against a hung
/// predecessor — showing a second window beats failing to start at all.
fn await_predecessor_exit() {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

    let Some(pid) = std::env::args().find_map(|arg| {
        arg.strip_prefix(UPDATED_FROM_ARG)
            .and_then(|raw| raw.parse::<u32>().ok())
    }) else {
        return;
    };

    tracing::info!("[Update] Ожидание завершения предыдущего лаунчера (PID {})", pid);

    let target = Pid::from_u32(pid);
    let deadline = std::time::Instant::now() + UPDATE_HANDOVER_TIMEOUT;
    let mut system = System::new();

    while std::time::Instant::now() < deadline {
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[target]),
            true,
            ProcessRefreshKind::nothing(),
        );
        if system.process(target).is_none() {
            tracing::info!("[Update] Предыдущий лаунчер завершился, продолжаем запуск");
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }

    tracing::warn!(
        "[Update] Предыдущий лаунчер (PID {}) не завершился за {} с — запускаемся всё равно",
        pid,
        UPDATE_HANDOVER_TIMEOUT.as_secs()
    );
}

/// Создаёт ярлык лаунчера на рабочем столе, если его там ещё нет.
///
/// Ярлык создаётся ОДИН раз: если файл уже существует, функция ничего не делает.
/// Пересоздавать его при каждом запуске нельзя — игрок, удаливший ярлык
/// намеренно, получал бы его обратно после каждого старта.
///
/// Формат `.url` выбран сознательно вместо `.lnk`. Полноценный ярлык Windows
/// требует COM-интерфейса IShellLink, то есть блоков `unsafe`, либо вызова
/// PowerShell. Запуск интерпретатора ради создания файла на рабочем столе — как
/// раз тот приём, по которому эвристики антивирусов опознают нежелательное ПО,
/// и мы его специально убрали из процедуры обновления. `.url` — это обычный
/// текстовый файл в формате INI, он не требует ни того, ни другого.
///
/// Creates a desktop shortcut for the launcher when one is not there yet.
///
/// The shortcut is created ONCE: if the file already exists the function does
/// nothing. Recreating it on every start is not acceptable — a player who
/// deliberately deleted the shortcut would get it back after each launch.
///
/// The `.url` format is a deliberate choice over `.lnk`. A full Windows shortcut
/// requires the IShellLink COM interface, meaning `unsafe` blocks, or a call to
/// PowerShell. Spawning an interpreter just to create a file on the desktop is
/// precisely the pattern antivirus heuristics use to identify unwanted software,
/// and we removed it from the update procedure on purpose. A `.url` is a plain
/// INI text file and needs neither.
#[cfg(target_os = "windows")]
fn write_desktop_shortcut() -> Result<std::path::PathBuf, String> {
    let desktop = dirs::desktop_dir().ok_or("Не удалось найти рабочий стол")?;
    let shortcut = desktop.join("Minecraft NoteBuns.url");
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_path = exe.to_string_lossy().replace('\\', "/");

    let content = format!(
        "[InternetShortcut]\r\nURL=file:///{}\r\nIconFile={}\r\nIconIndex=0\r\n",
        exe_path,
        exe.to_string_lossy()
    );
    std::fs::write(&shortcut, content).map_err(|e| e.to_string())?;
    Ok(shortcut)
}

#[cfg(not(target_os = "windows"))]
fn write_desktop_shortcut() -> Result<std::path::PathBuf, String> {
    Err("Ярлыки поддерживаются только в Windows".to_string())
}

/// Создаёт ярлык по кнопке в настройках.
///
/// Отдельная команда нужна потому, что при запуске ярлык больше не
/// восстанавливается: удаливший его игрок не должен получать ярлык обратно
/// каждый раз. Кнопка возвращает ярлык тем, кому он действительно нужен.
///
/// Creates the shortcut from the settings button.
///
/// A separate command is needed because the shortcut is no longer restored on
/// start: a player who deleted it must not get it back every time. The button
/// brings it back for those who actually want it.
#[tauri::command]
fn create_desktop_shortcut() -> Result<String, String> {
    let path = write_desktop_shortcut()?;
    tracing::info!("[Shortcut] Ярлык создан по запросу: {:?}", path);
    Ok(path.to_string_lossy().to_string())
}

#[cfg(target_os = "windows")]
fn ensure_desktop_shortcut() {
    let Some(desktop) = dirs::desktop_dir() else {
        return;
    };
    let shortcut = desktop.join("Minecraft NoteBuns.url");
    if shortcut.exists() {
        return;
    }

    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe_path = exe.to_string_lossy().replace('\\', "/");

    let content = format!(
        "[InternetShortcut]\r\nURL=file:///{}\r\nIconFile={}\r\nIconIndex=0\r\n",
        exe_path,
        exe.to_string_lossy()
    );

    // Неудача не критична: отсутствие ярлыка не мешает пользоваться лаунчером.
    // A failure is not critical: a missing shortcut does not prevent using the launcher.
    match std::fs::write(&shortcut, content) {
        Ok(()) => tracing::info!("[Shortcut] Ярлык создан: {:?}", shortcut),
        Err(e) => tracing::debug!("[Shortcut] Не удалось создать ярлык: {}", e),
    }
}

#[cfg(not(target_os = "windows"))]
fn ensure_desktop_shortcut() {}

/// Удаляет файлы, оставшиеся от предыдущего обновления.
///
/// Старый лаунчер нельзя удалить, пока он выполняется, поэтому обновление
/// оставляет его рядом под именем `NoteBuns.update.old`. К моменту следующего
/// старта процесс уже завершён и файл освобождён.
///
/// Removes leftovers from a previous update.
///
/// The old launcher cannot be deleted while it is still running, so the update
/// leaves it alongside as `NoteBuns.update.old`. By the next start that process
/// has exited and the file is free.
fn cleanup_update_leftovers() {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let Some(install_dir) = current_exe.parent() else {
        return;
    };

    for name in ["NoteBuns.update.old", "NoteBuns.update.new"] {
        let path = install_dir.join(name);
        if path.exists() {
            match std::fs::remove_file(&path) {
                Ok(()) => tracing::info!("[Update] Удалён остаток обновления: {}", name),
                // Не критично: удалим при следующем запуске.
                // Not critical: it will be removed on the next start.
                Err(e) => tracing::debug!("[Update] {} пока занят ({})", name, e),
            }
        }
    }
}

/// Tauri-команда для запуска обновления лаунчера.
/// Tauri command to trigger a launcher update.
#[tauri::command]
async fn do_launcher_update(app: AppHandle) -> Result<(), String> {
    let release = utils::fetchmanifest::fetch_github_release().await
        .ok_or_else(|| "Не удалось получить информацию о релизе с GitHub".to_string())?;

    perform_launcher_update(&app, &release).await
}

// =============================================================================
// Пайплайн запуска игры / Game Launch Pipeline
// =============================================================================

/// Главная Tauri-команда запуска игры. Вызывается из фронтенда при нажатии на кнопку "Играть".
/// Обёртка над `execute_launch_pipeline`, которая перехватывает ошибки 
/// и показывает их пользователю, а также возвращает окно лаунчера обратно в случае падения игры.
#[tauri::command]
async fn start_game(app: AppHandle) -> Result<(), String> {
    // Пропуск берётся до всего остального и живёт до конца команды.
    let slot = LaunchSlot::take();
    let running = game_is_running() || foreign_game_running(&app);
    if let Some(reason) = second_launch_refusal(running, slot.is_none()) {
        tracing::warn!("[Launch] Повторный запуск отклонён: {}", reason);
        show_main_window(&app);
        return Err(reason.to_string());
    }

    match execute_launch_pipeline(&app).await {
        Ok(_) => Ok(()),
        Err(e) => {
            let e = set_client_error(e);
            let _ = app.emit("launch-error", &e);
            show_main_window(&app);
            Err(e)
        }
    }
}

/// Основной пайплайн запуска игры. Последовательность:
/// Main game launch pipeline. Sequence:
///
/// 1. Загрузка конфигурации и проверка никнейма
///    Load configuration and validate username
/// 2. Получение манифеста (GitHub → сервер fallback)
///    Fetch manifest (GitHub → server fallback)
/// 3. Проверка обновлений лаунчера
///    Check for launcher updates
/// 4. Проверка/скачивание Java
///    Check/download Java
/// 5. Синхронизация файлов клиента
///    Synchronize client files
/// 6. Проверка ванильных библиотек
///    Check vanilla libraries
/// 7. Построение JVM-команды и запуск Minecraft
///    Build JVM command and launch Minecraft
/// 8. Фоновый мониторинг целостности модов
///    Background mod integrity monitoring
async fn execute_launch_pipeline(app: &AppHandle) -> Result<(), String> {
    // --- Шаг 1: Загрузка конфигурации / Step 1: Load configuration ---
    let config = crate::launcher::config::get_config(app.clone());
    let remote_config = crate::launcher::config::get_remote_config(app.clone());
    let app_version = app.package_info().version.to_string();
    let game_dir = config.get_absolute_game_dir(app);

    // Синхронизация выделенной памяти для точной телеметрии
    utils::crash_log_handler::update_allocated_ram(config.memory_mb);

    // Проверка никнейма. Предотвращает баг "MissingName" —
    // когда пустой username проходил в JVM аргументы.
    // Username validation. Prevents the "MissingName" bug —
    // when an empty username leaked into JVM args.
    if config.username.len() < 3 {
        return Err("Введите никнейм (минимум 3 символа)".to_string());
    }

    // Защита от параллельного переноса папки / Guard against a concurrent relocation
    if minecraft::relocate::RELOCATING.load(std::sync::atomic::Ordering::SeqCst) {
        return Err("Дождитесь завершения переноса игровой папки".to_string());
    }

    // --- Шаг 2: Получение динамического дерева файлов / Step 2: Fetch the dynamic file tree ---
    // V3: статичного манифеста больше нет. Сервер сам индексирует /cloud
    // (index_v3.json: пути + SHA-256), лаунчер сверяется с ним в реальном времени.
    // V3: no static manifest anymore. The server auto-indexes /cloud
    // (index_v3.json: paths + SHA-256) and the launcher diffs against it live.
    emit_launch(app, "Получение дерева файлов сервера...", 5);

    let index_future = minecraft::sync::fetch_index_v3();
    let release_future = utils::fetchmanifest::fetch_github_release();
    let (index_result, release_result) = tokio::join!(index_future, release_future);

    // Оффлайн-режим: если сервер недоступен, но клиент уже полностью
    // синхронизирован (есть лок-файл v3 и файлы игры) — запускаем без sync.
    // Offline mode: if the server is unreachable but the client is already fully
    // synchronized (v3 lockfile + game files present) — launch without syncing.
    let index_data: Option<minecraft::sync::IndexV3> = match index_result {
        Ok(idx) => Some(idx),
        Err(e) => {
            let can_offline = minecraft::migrate::is_migrated(&game_dir)
                && game_dir.join("versions").is_dir()
                && game_dir.join("mods").is_dir();
            if can_offline {
                tracing::warn!("Сервер недоступен ({}), оффлайн-запуск", e);
                emit_launch(app, "Сервер недоступен — оффлайн-запуск...", 10);
                None
            } else {
                return Err(set_client_error(format!(
                    "Сервер недоступен, а клиент ещё не установлен: {}",
                    e
                )));
            }
        }
    };

    // --- Шаг 3: Проверка обновлений лаунчера / Step 3: Check launcher updates ---
    if let Some(release) = release_result {
        let remote_version = release.tag_name.trim_start_matches(|c| c == 'v' || c == 'V').trim().to_string();
        // Как и в check_launcher_update — обновляемся ТОЛЬКО вверх.
        //
        // Здесь тоже стояло `app_version != remote_version`, и это второе,
        // независимое место проверки: оно срабатывает при нажатии «Играть», а не
        // из кнопки обновления в интерфейсе. Пока сравнение было на неравенство,
        // сборка новее опубликованного релиза откатывала сама себя при каждом
        // запуске игры.
        //
        // As in check_launcher_update — only ever update upwards.
        //
        // This was also `app_version != remote_version`, and it is a second,
        // independent check site: it runs when "Play" is pressed rather than from
        // the update button in the UI. While the comparison tested inequality, a
        // build newer than the published release downgraded itself on every
        // game launch.
        if !remote_version.is_empty() && is_newer_version(&remote_version, &app_version) {
            emit_launch(app, "Загрузка обновления лаунчера...", 7);
            if let Err(e) = perform_launcher_update(app, &release).await {
                eprintln!("Обновление лаунчера не удалось: {}", e);
            } else {
                return Ok(());
            }
        }
    }

    // --- Шаг 3.5: Разрешение на вход / Step 3.5: Server entry permit ---
    //
    // Запрашивается ДО подготовки Java и синхронизации: если сервер вход не
    // разрешил, нет смысла качать гигабайты, чтобы упереться в кик на подходе.
    //
    // Requested BEFORE Java setup and sync: if the server refuses entry there is
    // no point downloading gigabytes only to be kicked at the door.
    emit_launch(app, "Авторизация на сервере...", 8);
    {
        let hwid = utils::crash_log_handler::generate_hwid();
        if let Err(reason) = minecraft::gate::request_entry_permit(&config.username, &hwid).await {
            // Недоступность сервера авторизации не должна запирать игру: сеть
            // может моргнуть, а сервер — временно лежать. Плагин на игровом
            // сервере всё равно вынесет окончательное решение при подключении.
            //
            // Но молча продолжать нельзя. Без разрешения сервер видит вход как
            // сторонний клиент и выбрасывает с текстом «войдите через
            // официальный лаунчер» — игроку, который именно через него и зашёл.
            // Причина должна быть видна ДО того, как он упрётся в этот кик.
            //
            // An unreachable auth server must not lock the game out: the network
            // can blip and the server can be briefly down. The plugin on the game
            // server makes the final call at connection time anyway.
            //
            // Continuing silently is not acceptable though. Without a permit the
            // server sees the join as a third-party client and kicks with "use
            // the official launcher" — at a player who did exactly that. The
            // reason must be visible BEFORE they hit that kick.
            tracing::warn!("[Gate] Продолжаем запуск без разрешения: {}", reason);
            emit_launch(
                app,
                &format!("Не удалось авторизоваться: {}. Вход на сервер может быть отклонён", reason),
                8,
            );
            // Пауза, иначе следующий шаг перетрёт сообщение мгновенно.
            // A pause, otherwise the next step overwrites the message instantly.
            tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        }
    }

    // --- Шаг 4: Изолированный Portable JRE 21 / Step 4: Isolated portable JRE 21 ---
    // Temurin OpenJDK 21.0.11+10 распаковывается в {game_dir}/runtime/jre-21.
    // На каждом запуске выполняется `java -version` и сверка точных строк сборки;
    // при несовпадении — чистая переустановка. Старые Java (runtime/java) удаляются.
    // Temurin OpenJDK 21.0.11+10 is extracted into {game_dir}/runtime/jre-21.
    // Every launch runs `java -version` and matches the exact build strings;
    // on mismatch a clean re-install is performed. Old Java (runtime/java) is removed.
    emit_launch(app, "Проверка Java (Temurin 21)...", 15);

    java::download::remove_legacy_java(&game_dir);

    let jre_dir = game_dir.join("runtime").join(java::download::JRE_DIR_NAME);

    #[cfg(target_os = "windows")]
    let (jre_file_default, jre_sha_default) = (
        java::download::JRE_WINDOWS_FILE,
        java::download::JRE_WINDOWS_SHA256,
    );
    #[cfg(target_os = "linux")]
    let (jre_file_default, jre_sha_default) = (
        java::download::JRE_LINUX_FILE,
        java::download::JRE_LINUX_SHA256,
    );
    #[cfg(target_os = "macos")]
    let (jre_file_default, jre_sha_default) = (
        java::download::JRE_MACOS_FILE,
        java::download::JRE_MACOS_SHA256,
    );

    // Данные Java из index_v3 (если доступен), иначе — вшитые константы
    // Java data from index_v3 (when available), otherwise embedded constants
    let (jre_rel_path, jre_sha256) = index_data
        .as_ref()
        .and_then(|idx| idx.java.as_ref())
        .and_then(|j| {
            #[cfg(target_os = "windows")]
            let f = j.windows.as_ref();
            #[cfg(target_os = "linux")]
            let f = j.linux.as_ref();
            #[cfg(target_os = "macos")]
            let f = j.macos.as_ref();
            f.map(|f| (f.file.clone(), f.sha256.clone()))
        })
        .unwrap_or_else(|| {
            (
                format!("java/{}", jre_file_default),
                jre_sha_default.to_string(),
            )
        });

    if !java::download::validate_jre(&jre_dir) {
        if index_data.is_none() {
            return Err(set_client_error(
                "Java повреждена, а сервер недоступен для переустановки",
            ));
        }
        tracing::info!("JRE отсутствует или не прошёл валидацию — чистая установка");
        emit_launch(app, "Загрузка Java (Temurin 21.0.11)...", 18);

        // Чистая переустановка: сносим каталог JRE целиком
        // Clean re-install: wipe the whole JRE directory
        if jre_dir.exists() {
            let _ = std::fs::remove_dir_all(&jre_dir);
        }

        let base_url = index_data
            .as_ref()
            .map(|i| i.base_url.clone())
            .unwrap_or_else(|| "https://download.inflexus.world/cloud/".to_string());
        let jre_url = format!("{}{}", base_url, jre_rel_path);
        let jre_archive = game_dir.join(
            jre_rel_path
                .rsplit('/')
                .next()
                .unwrap_or(jre_file_default),
        );

        if !java::download::download_java(
            &jre_url,
            jre_archive
                .to_str()
                .ok_or_else(|| set_client_error("Некорректный путь к архиву Java"))?,
            &jre_sha256,
            None,
        )
        .await
        {
            let err = get_last_error_value();
            return Err(if err.is_empty() {
                set_client_error("Не удалось загрузить Java")
            } else {
                set_client_error(err)
            });
        }

        emit_launch(app, "Распаковка Java...", 30);
        java::download::extract_java(
            jre_archive
                .to_str()
                .ok_or_else(|| set_client_error("Некорректный путь к архиву Java"))?,
            jre_dir
                .to_str()
                .ok_or_else(|| set_client_error("Некорректный путь распаковки Java"))?,
            &jre_sha256,
        )
        .map_err(|e| set_client_error(format!("Ошибка распаковки Java: {}", e)))?;

        // Пост-установочная валидация точных строк версии
        // Post-install validation of the exact version strings
        if !java::download::validate_jre(&jre_dir) {
            return Err(set_client_error(
                "Java установлена, но вывод `java -version` не совпал с ожидаемым (Temurin-21.0.11+10)",
            ));
        }
    }

    let java_bin = java::download::find_java_bin(&jre_dir)
        .ok_or_else(|| set_client_error("Не удалось найти бинарник Java после распаковки"))?;

    // --- Шаг 5: Миграция v2 -> v3 и delta-sync / Step 5: v2 -> v3 migration & delta-sync ---
    if let Some(ref index) = index_data {
        // Умная миграция: без полного перекачивания — локальная реорганизация,
        // затем истинный delta-sync по SHA-256.
        // Smart migration: no full re-download — local reorganization followed by
        // a true SHA-256 delta-sync.
        let needs_migration = minecraft::migrate::detect_legacy(&game_dir);
        if needs_migration {
            minecraft::migrate::run_local_migration(&game_dir, index, app)
                .await
                .map_err(|e| set_client_error(format!("Ошибка миграции v2→v3: {}", e)))?;
        }

        emit_launch(app, "Синхронизация файлов...", 55);
        minecraft::sync::sync_v3(&game_dir, index, app)
            .await
            .map_err(|e| set_client_error(format!("Ошибка синхронизации: {}", e)))?;

        // Лок-файл пишем только после первого ПОЛНОГО успешного sync
        // Write the lockfile only after the first FULLY successful sync
        if !minecraft::migrate::is_migrated(&game_dir) {
            minecraft::migrate::write_lockfile(&game_dir).await;
        }

        // --- Шаг 6: Проверка ванильных библиотек / Step 6: Check vanilla libraries ---
        emit_launch(app, "Проверка ванильных библиотек...", 90);
        crate::minecraft::sync::download_missing_vanilla_libraries(&game_dir, app)
            .await
            .map_err(|e| set_client_error(format!("Ошибка докачки библиотек: {}", e)))?;
    }

    // --- Шаг 7: Построение JVM-команды / Step 7: Build JVM command ---
    emit_launch(app, "Подготовка запуска...", 92);

    let command = minecraft::launch::build_launch_command(
        java_bin
            .to_str()
            .ok_or_else(|| set_client_error("Некорректный путь к бинарнику Java"))?,
        &game_dir,
        &config.username,
        None,
        "NoteBuns",
        &app_version,
        config.memory_mb as usize,
        config.width,
        config.height,
        config.fullscreen,
        &remote_config.java_args,
        &remote_config.jvm_ipv4,
    )
    .map_err(|e| set_client_error(format!("Ошибка построения команды: {}", e)))?;

    // --- Шаг 7.5: Предпусковая проверка безопасности (Античит) ---
    // Обновляем вайтлист непосредственно перед проверкой: администратор мог
    // добавить или убрать ник, пока лаунчер уже был открыт.
    // Refresh the whitelist right before the check: an admin may have added or
    // removed a nickname while the launcher was already open.
    minecraft::whitelist::load_whitelist().await;

    if let Some(ref index) = index_data {
        if !minecraft::anticheat::check_and_enforce_integrity(app, &game_dir, index, &config.username, 0).await {
            show_main_window(app);
            return Err(set_client_error(
                "Запуск игры отклонен: обнаружена модификация сборки или кастомный ресурспак.",
            ));
        }
    }

    emit_launch(app, "Запуск Minecraft...", 100);

    // --- Шаг 8: Запуск игры и мониторинг / Step 8: Launch game and monitor ---

    // Инициализация процесса Minecraft (Java)
    let mut cmd = tokio::process::Command::new(&command[0]);
    cmd.args(&command[1..]); // Добавляем все JVM и Game аргументы
    cmd.current_dir(&game_dir); // Рабочая папка - директория игры

    // Очищаем внешние переменные окружения для предотвращения глобального инжекта DLL/Jar
    cmd.env_remove("JAVA_TOOL_OPTIONS");
    cmd.env_remove("_JAVA_OPTIONS");
    cmd.env_remove("JAVA_OPTIONS");
    cmd.env_remove("CLASSPATH");

    // CREATE_NO_WINDOW (0x08000000) — скрыть консольное окно на Windows
    #[cfg(target_os = "windows")]
    {
      cmd.creation_flags(0x08000000);
    }

    // Перенаправление stdout/stderr игры в файл для диагностики.
    // Лог — вспомогательная функция: если файл создать нельзя (нет прав на папку игры,
    // отключён внешний диск, диск заполнен, блокировка антивирусом), игра всё равно
    // должна запуститься. Поэтому — каскад: папка игры -> временная папка -> без лога.
    //
    // stdout/stderr redirection for diagnostics. Logging is auxiliary: if the file
    // cannot be created (no permission on the game dir, external drive removed, disk
    // full, AV lock), the game must still launch. Hence the cascade:
    // game dir -> temp dir -> no log at all.
    let log_path = game_dir.join("launcher_debug_game.log");
    let log_file = std::fs::File::create(&log_path)
        .or_else(|first_err| {
            let fallback = std::env::temp_dir().join("launcher_debug_game.log");
            tracing::warn!(
                "[Launch] Не удалось создать лог игры в {}: {}. Пробуем {}",
                log_path.display(),
                first_err,
                fallback.display()
            );
            std::fs::File::create(&fallback)
        })
        .ok();

    match log_file {
        Some(f) => {
            // try_clone может не сработать при исчерпании дескрипторов — тогда пишем без лога
            // try_clone can fail on descriptor exhaustion — then run without a log
            match f.try_clone() {
                Ok(out) => {
                    cmd.stdout(out).stderr(f);
                }
                Err(e) => {
                    tracing::warn!("[Launch] Дублирование дескриптора лога не удалось: {}", e);
                    cmd.stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null());
                }
            }
        }
        None => {
            tracing::warn!("[Launch] Логирование вывода игры отключено — файл лога недоступен");
            cmd.stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
        }
    }

    let mut child = cmd
        .spawn() // Запускаем процесс не блокируя лаунчер
        .map_err(|e| {
            show_main_window(app);
            set_client_error(format!("Не удалось запустить игру: {}", e))
        })?;

    let child_pid = child.id().unwrap_or(0);
    ACTIVE_MINECRAFT_PID.store(child_pid, Ordering::SeqCst);
    tracing::info!("Minecraft запущен (PID {}). Переход в фоновый режим ожидания...", child_pid);

    // Разрешение на вход обновляем ПЕРЕД самим стартом игры.
    //
    // Первый запрос уходит на шаге 3.5, до скачивания и синхронизации, чтобы не
    // качать гигабайты ради отказа на пороге. Но синхронизация занимает минуты,
    // и к моменту запуска то разрешение уже просрочено. Дальше срок держит
    // подтверждение жизни в цикле ниже.
    //
    // The entry permit is refreshed right BEFORE the game starts.
    //
    // The first request goes out at step 3.5, before downloading and syncing, so
    // we do not fetch gigabytes only to be refused at the door. But syncing takes
    // minutes, and by launch time that permit has expired. From here on the
    // heartbeat below keeps it alive.
    // Адрес, за которым лаунчер следит во время игры, называет сам сервер:
    // зашивать его в сборку значило бы менять адрес только новым релизом.
    // The address the launcher watches during play is named by the server:
    // hardcoding it would mean a new release for every address change.
    // Мод авто-подключения ставится перед стартом, а адрес ему пишется из
    // серверных настроек: переезд сервера не должен требовать нового мода.
    // The auto-connect mod is installed before the start and its address is
    // written from the server settings: a server move must not require a new mod.
    let remote = crate::launcher::config::get_remote_config(app.clone());
    {
        let host = if remote.server_host.trim().is_empty() {
            "play.inflexus.world".to_string()
        } else {
            remote.server_host.trim().to_string()
        };
        let port = if remote.server_port == 0 { 25565 } else { remote.server_port };
        let address = format!("{}:{}", host, port);
        minecraft::lockmod::apply(
            &game_dir,
            &minecraft::lockmod::LockSettings {
                enabled: true,
                address: address.clone(),
                name: "NoteBuns".to_string(),
            },
        );
        minecraft::lockmod::write_servers_dat(&game_dir, &address, "NoteBuns");

        // Карта и закладки хранятся модами по адресу сервера. После переезда
        // игрок видел пустую карту и потерянные закладки: данные остались под
        // прежним адресом. Переносим их под текущий, пока новых ещё нет.
        let carried = minecraft::migrate::carry_over_server_data(&game_dir, &host);
        if carried > 0 {
            tracing::info!("Перенесено папок модов под новый адрес: {}", carried);
        }
    }

    // Требование живого плагина защиты. При включённой скрытой настройке игру
    // нельзя запустить, пока сервер не подтвердит свежий маркер плагина: иначе
    // отключение плагина ради обхода Gate открывало бы вход, а не закрывало.
    if remote.require_env_telemetry {
        let status = minecraft::server_ping::server_status(Vec::new()).await;
        if !status.guard {
            show_main_window(app);
            return Err(set_client_error(
                "Сервер сейчас недоступен для входа. Подождите пару минут и                  попробуйте снова — идёт обслуживание."
                    .to_string(),
            ));
        }
    }

    let mut watch_ips: Vec<std::net::Ipv4Addr> = Vec::new();
    let mut watch_port: u16 = 0;
    {
        let nick = config.username.clone();
        let hwid = utils::crash_log_handler::generate_hwid();
        match minecraft::gate::request_entry_permit(&nick, &hwid).await {
            Ok(reply) => {
                if !reply.watch_host.is_empty() && reply.watch_port != 0 {
                    watch_ips = minecraft::session_probe::resolve(&reply.watch_host, reply.watch_port);
                    watch_port = reply.watch_port;
                    tracing::info!(
                        "[Gate] Наблюдаем за {}:{} ({} адресов)",
                        reply.watch_host, reply.watch_port, watch_ips.len()
                    );
                }
            }
            Err(reason) => {
                // Блокировка устройства прерывает запуск. Продолжать нечего:
                // сервер всё равно не пустит, а игрок потратит время на
                // загрузку и упрётся в отказ у самой двери.
                //
                // A device block aborts the launch. There is nothing to continue
                // for: the server will refuse anyway, and the player would spend
                // the loading time only to be turned away at the door.
                if let Some(payload) = reason.strip_prefix(minecraft::gate::BAN_MARKER) {
                    let _ = app.emit("hwid-banned", payload.to_string());
                    show_main_window(app);
                    return Err(set_client_error("Доступ заблокирован".to_string()));
                }
                tracing::warn!("[Gate] Разрешение перед стартом не обновлено: {}", reason);
            }
        }
    }

    // 🎮 Отправка короткого уведомления: Игрок зашел в игру
    let username_for_telemetry = config.username.clone();
    tauri::async_runtime::spawn(async move {
        let _ = crate::utils::crash_log_handler::on_session_start(&username_for_telemetry).await;
    });

    // Фоновая задача: мониторинг процесса игры и защита Anti-Cheat
    let app_handle = app.clone();
    let game_dir_clone = game_dir.clone();
    let index_clone = index_data.clone();
    let username_clone = config.username.clone();

    // Подтверждение жизни лаунчера — ОТДЕЛЬНОЙ задачей по настенным часам.
    //
    // Раньше оно отсчитывалось тиками цикла наблюдения. В том же цикле
    // ожидается проверка целостности, а на медленном диске её проход занимает
    // десятки секунд: тики шли редко, и подтверждение уходило раз в несколько
    // минут вместо сорока пяти секунд. Разрешение протухало, и игрока, ничего
    // не нарушавшего, выбрасывало с сообщением про закрытый лаунчер.
    //
    // Своя задача с собственным интервалом делает срок подтверждений
    // независимым от того, насколько долго идёт сканирование.
    //
    // Launcher liveness heartbeat — its OWN task, on wall-clock time.
    //
    // It used to be counted in ticks of the monitoring loop. That same loop
    // awaits the integrity check, and on a slow disk one pass takes tens of
    // seconds: ticks came rarely and the confirmation went out once every few
    // minutes instead of every forty-five seconds. The permit expired and a
    // player who did nothing wrong was dropped with a message about a closed
    // launcher.
    //
    // A dedicated task with its own interval makes the confirmation schedule
    // independent of how long scanning takes.
    let hb_alive = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
    {
        let alive = hb_alive.clone();
        let app_hb = app.clone();
        let nick = config.username.clone();
        let ips = watch_ips.clone();
        let port = watch_port;
        tauri::async_runtime::spawn(async move {
            // Шаг подтверждений и порог, по которому видно, что сервер держит
            // запрос открытым.
            //
            // Сервер не отвечает на подтверждение сразу: он держит его и следит
            // за блокировками, чтобы отказ ушёл в ту же секунду, когда выдан
            // бан. Пока запрос висит, лаунчер слушает сервер непрерывно —
            // значит после ответа спрашивать снова надо тут же, а не ждать
            // сорок пять секунд, оставляя дыру, в которой бан не доходит.
            //
            // Порог отличает такой сервер от обычного. Ответ за доли секунды
            // означает, что нас не держат — тогда возвращаемся к прежнему шагу,
            // иначе откат сервера превратил бы лаунчер в источник постоянного
            // потока запросов.
            //
            // The confirmation period, and the threshold that reveals a server
            // holding the request open.
            //
            // The server does not answer a confirmation at once: it holds it and
            // watches the blocklist so a refusal goes out the moment a ban is
            // issued. While the request hangs, the launcher is listening
            // continuously — so once it returns the next one should go out right
            // away rather than after forty-five seconds, which would leave a gap
            // where a ban does not arrive.
            //
            // The threshold tells such a server from an ordinary one. An answer
            // within a fraction of a second means nobody is holding us, and then
            // the old period applies — otherwise a rolled-back server would turn
            // the launcher into a steady stream of requests.
            const HEARTBEAT_PERIOD: std::time::Duration = std::time::Duration::from_secs(45);
            const HELD_IF_SLOWER_THAN: std::time::Duration = std::time::Duration::from_secs(5);

            // Первое подтверждение не сразу: разрешение только что обновлено
            // перед стартом игры.
            let mut wait = HEARTBEAT_PERIOD;
            while alive.load(Ordering::SeqCst) {
                if !wait.is_zero() {
                    tokio::time::sleep(wait).await;
                }
                if !alive.load(Ordering::SeqCst) {
                    break;
                }
                let started = std::time::Instant::now();
                // Смотрим не «жив ли процесс», а «подключён ли он к серверу».
                // Живой процесс ничего не говорит о том, идёт ли игра.
                //
                // We look not at "is the process alive" but at "is it connected
                // to the server". A live process says nothing about whether play
                // is actually happening.
                let session = crate::minecraft::session_probe::probe(child_pid, &ips, port);
                if let Some(st) = session {
                    if st.foreign_connections > 0 {
                        tracing::warn!(
                            "[Gate] К серверу подключены посторонние процессы: {}",
                            st.foreign_connections
                        );
                    }
                }
                let hwid = crate::utils::crash_log_handler::generate_hwid();
                match crate::minecraft::gate::request_entry_permit_with(&nick, &hwid, session).await
                {
                    Ok(reply) => {
                        // Кик закрывает игру и поднимает лаунчер, но НЕ
                        // блокирует: окно остаётся жёлтым и закрывается, кнопка
                        // «Играть» работает.
                        //
                        // Одного уведомления мало. Игрока в этот момент уже
                        // выбросило на экран отключения, лаунчер стоит за окном
                        // игры, и сообщение о том, кто и за что его кикнул, он
                        // просто не видит — выглядит это как «ничего не
                        // произошло».
                        //
                        // A kick closes the game and raises the launcher, but
                        // does NOT block: the window stays amber and dismissible
                        // and the "Play" button keeps working.
                        //
                        // A notice alone is not enough. By then the player is
                        // already on the disconnect screen with the launcher
                        // behind the game window, and never sees who kicked them
                        // or why — it looks like nothing happened.
                        if let Some(k) = reply.kick {
                            if let Ok(js) = serde_json::to_string(&k) {
                                let _ = app_hb.emit("player-kicked", js);
                            }
                            tracing::info!("[Gate] Кик модератором — закрываем игру");
                            kill_active_game();
                            show_main_window(&app_hb);
                            break;
                        }
                    }
                    Err(e) => {
                    // Бан, выданный во время игры, применяем немедленно.
                    //
                    // Ответ на подтверждение сессии — единственное место, где
                    // лаунчер узнаёт о блокировке, не дожидаясь следующего
                    // запуска. Оставить игрока в мире после бана значит, что
                    // модератор видит его онлайн и банит второй раз.
                    //
                    // A ban issued mid-game is applied at once.
                    //
                    // The reply to a session confirmation is the only place the
                    // launcher learns about a block without waiting for the next
                    // start. Leaving the player in the world after a ban means a
                    // moderator sees them online and bans them again.
                    if let Some(payload) = e.strip_prefix(crate::minecraft::gate::BAN_MARKER) {
                        tracing::warn!("[Gate] Бан во время игры — закрываем игру");
                        let _ = app_hb.emit("hwid-banned", payload.to_string());
                        kill_active_game();
                        show_main_window(&app_hb);
                        break;
                    }
                    tracing::warn!("[Gate] Продление разрешения не удалось: {}", e);
                    }
                }

                // Держал ли нас сервер — видно по тому, сколько шёл ответ.
                //
                // Держал: спрашиваем снова немедленно, и тогда лаунчер слушает
                // сервер без перерывов, а бан доходит за секунды в любой момент,
                // а не только когда попал в открытое окно.
                //
                // Не держал: старое поведение, шаг в сорок пять секунд.
                //
                // Whether the server held us shows in how long the answer took.
                //
                // It did: ask again at once, and the launcher then listens
                // without gaps — a ban arrives within seconds at any moment
                // rather than only when it happens to fall into an open window.
                //
                // It did not: the old behaviour, a forty-five second period.
                let spent = started.elapsed();
                wait = if spent >= HELD_IF_SLOWER_THAN {
                    std::time::Duration::ZERO
                } else {
                    HEARTBEAT_PERIOD.saturating_sub(spent)
                };
            }
        });
    }

    tauri::async_runtime::spawn(async move {
        let mut checks = 0;

        loop {
            tokio::time::sleep(std::time::Duration::from_millis(1500)).await;

            match child.try_wait() {
                Ok(Some(status)) => {
                    ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
                    minecraft::lockmod::remove(&game_dir_clone);

                    let exit_code = status.code();
                    let crashed = !status.success();

                    // 🚪 Отправка короткого уведомления: Игрок покинул игру
                    let u_close = username_clone.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::utils::crash_log_handler::on_session_end(&u_close, exit_code).await;
                    });

                    // 💥 При падении/краше игры отправляем файл лога краша
                    if crashed {
                        let u_crash = username_clone.clone();
                        let g_dir = game_dir_clone.clone();
                        tauri::async_runtime::spawn(async move {
                            if let Some(crash_log) = crate::utils::crash_log_handler::find_latest_crash_log(&g_dir) {
                                let _ = crate::utils::crash_log_handler::dispatch_crash_report(&u_crash, &crash_log, exit_code).await;
                            }
                        });
                    }

                    // Проверяем, не была ли игра принудительно убита античитом
                    // Окно краша не показываем, но о конце игры сказать обязаны:
                    // без этого лаунчер навсегда оставался в состоянии «В игре»
                    // и следующий запуск был невозможен без перезапуска.
                    if crate::minecraft::anticheat::KILLED_BY_ANTICHEAT.swap(false, Ordering::SeqCst) {
                        tracing::info!("Игра закрыта античитом — пропуск стандартного окна краша.");
                        show_main_window(&app_handle);
                        let _ = app_handle.emit(
                            "game-closed",
                            GameClosedEvent { crashed: false, exit_code },
                        );
                        break;
                    }

                    tracing::info!("Игра завершилась (код {:?}, crashed={})", exit_code, crashed);
                    show_main_window(&app_handle);
                    let _ = app_handle.emit("game-closed", GameClosedEvent { crashed, exit_code });
                    break;
                }
                Ok(None) => {
                    // Окно НЕ прячем при старте игры.
                    //
                    // Раньше лаунчер сворачивался сам, и человек терял его из
                    // виду: чтобы вернуть, приходилось искать в панели задач.
                    // Сворачивать окно — решение игрока, а не программы.
                    checks += 1;

                    // Каждые 4.5 секунды (3 тика по 1.5 сек) — детальный мониторинг античита
                    if checks % 3 == 0 {
                        if let Some(idx) = index_clone.as_ref() {
                            let intact = crate::minecraft::anticheat::check_and_enforce_integrity(
                                &app_handle,
                                &game_dir_clone,
                                idx,
                                &username_clone,
                                child_pid,
                            )
                            .await;

                            if !intact {
                                tracing::error!("[AntiCheat] Подмена модов/ресурсов! Игра принудительно убита.");
                                // Выход отсюда шёл мимо всей уборки: номер
                                // процесса оставался занятым, событие о конце
                                // игры не уходило, и лаунчер до перезапуска
                                // считал, что игра идёт.
                                ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
                                crate::minecraft::anticheat::KILLED_BY_ANTICHEAT
                                    .store(false, Ordering::SeqCst);
                                minecraft::lockmod::remove(&game_dir_clone);
                                show_main_window(&app_handle);
                                let _ = app_handle.emit(
                                    "game-closed",
                                    GameClosedEvent { crashed: false, exit_code: None },
                                );
                                break;
                            }
                        }
                    }
                }
                Err(e) => {
                    ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
                    tracing::error!("Ошибка ожидания процесса игры: {}", e);
                    show_main_window(&app_handle);
                    let _ = app_handle.emit(
                        "game-closed",
                        GameClosedEvent { crashed: true, exit_code: None },
                    );
                    break;
                }
            }
        }

        // Игра кончилась — останавливаем подтверждения до отзыва, иначе
        // задача успела бы выдать новое разрешение сразу после отзыва.
        //
        // The game is over — stop confirmations before revoking, otherwise the
        // task could issue a fresh permit right after the revoke.
        hb_alive.store(false, Ordering::SeqCst);

        // Отзыв разрешения — ЗА циклом, а не в одной из его веток.
        //
        // Выходов из цикла четыре: обычное завершение игры, убийство игры
        // античитом, провал проверки целостности и ошибка ожидания процесса.
        // Через отзыв должен проходить каждый из них, иначе разрешение
        // переживает сессию.
        //
        // The permit is revoked AFTER the loop rather than inside one of its
        // branches.
        //
        // The loop has four exits: normal game end, the game being killed by the
        // anti-cheat, an integrity failure, and a process-wait error. Every one of
        // them must pass through the revoke, otherwise the permit outlives the
        // session.
        {
            let nick = username_clone.clone();
            let hwid = crate::utils::crash_log_handler::generate_hwid();
            if let Err(e) = crate::minecraft::gate::revoke_entry_permit(&nick, &hwid).await {
                tracing::warn!("[Gate] Отзыв разрешения не удался: {}", e);
            }
        }
    });

    Ok(())
}

// =============================================================================
// Новости V3 / V3 News
// =============================================================================

/// Загрузить новости из /cloud/news/news_v3.json.
/// Пустой список или ошибка => фронтенд активирует две дефолтные карточки.
/// Fetch news from /cloud/news/news_v3.json.
/// Empty list or an error => the frontend activates the two default cards.
#[tauri::command]
async fn fetch_news(app: AppHandle) -> Result<Vec<NewsItem>, String> {
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(5))
        .timeout(std::time::Duration::from_secs(15))
        .user_agent("NoteBuns Launcher")
        .build()
        .map_err(|e| format!("HTTP client error: {}", e))?;

    // Порядок зеркал берётся из настроек, встроенные адреса дописываются в хвост.
    // Раньше адрес был один: падение домена означало отсутствие новостей.
    // The mirror order comes from the settings, the built-ins are appended.
    // The address used to be single: losing that domain meant no news at all.
    let cached = launcher::config::get_remote_config(app);
    let mirrors = utils::mirrors::resolve_mirrors(
        &cached.news_mirrors,
        utils::mirrors::NEWS_MIRRORS,
    );

    let (source, body) =
        utils::mirrors::fetch_first_available(&client, &mirrors, utils::mirrors::cache_buster())
            .await
            .ok_or_else(|| "Новости недоступны: ни одно зеркало не ответило".to_string())?;

    tracing::info!("[News] Новости загружены с {}", source);

    serde_json::from_str::<Vec<NewsItem>>(&body)
        .map_err(|e| format!("Ошибка парсинга новостей с {}: {}", source, e))
}

// =============================================================================
// Перенос игровой папки / Game folder relocation
// =============================================================================

/// Запустить фоновый перенос игровой папки (копия -> верификация -> удаление).
/// Прогресс идёт событиями `relocate-status`; UI не блокируется.
/// Start the background game folder relocation (copy -> verify -> delete).
/// Progress is streamed via `relocate-status` events; the UI never blocks.
#[tauri::command]
async fn relocate_game_dir(app: AppHandle, new_dir: String) -> Result<(), String> {
    minecraft::relocate::relocate_game_dir_task(app, new_dir).await
}

// =============================================================================
// Обслуживание и целостность / Maintenance & Integrity
// =============================================================================

/// Принудительная сверка хэшей и целостности всех управляемых файлов с сервером.
#[tauri::command]
async fn force_verify_integrity(app: AppHandle) -> Result<String, String> {
    let config = crate::launcher::config::get_config(app.clone());
    let game_dir = config.get_absolute_game_dir(&app);

    let index_v3 = crate::minecraft::sync::fetch_index_v3().await?;
    let intact = crate::minecraft::sync::verify_mods_integrity(&game_dir, &index_v3).await;

    if intact {
        Ok("Все файлы клиента и модов проверены. Поврежденных файлов не обнаружено ✓".to_string())
    } else {
        crate::minecraft::sync::sync_v3(&game_dir, &index_v3, &app).await?;
        Ok("Поврежденные или измененные файлы успешно восстановлены с сервера ✓".to_string())
    }
}

/// Принудительный сброс: полная очистка папки игры и внутриигровых настроек с мгновенной перекачкой всей сборки с сервера.
#[tauri::command]
async fn reset_game_data(app: AppHandle) -> Result<String, String> {
    let config = crate::launcher::config::get_config(app.clone());
    let game_dir = config.get_absolute_game_dir(&app);

    // 1. Очистка — только того, что принадлежит игре.
    //
    // Раньше здесь перебиралось всё содержимое папки и удалялось подряд. Игрок,
    // указавший папкой игры корень диска D, получил очищенный диск целиком,
    // вместе с тем, что к игре не относилось.
    //
    // Теперь удаляются только наши записи, а корень диска не обслуживается
    // вовсе: там нечего сбрасывать, зато есть что потерять.
    //
    // Cleanup — only of what belongs to the game.
    //
    // This used to walk the whole folder and delete everything in it. A player
    // who pointed the game folder at the root of drive D got the entire drive
    // wiped, including things that had nothing to do with the game.
    //
    // Now only our own entries are removed, and a drive root is not served at
    // all: there is nothing to reset there and plenty to lose.
    if crate::minecraft::sync::is_filesystem_root(&game_dir) {
        return Err(format!(
            "Папка игры указана как корень диска ({}). Сброс отменён: \
             в корне лежат и посторонние файлы. Выберите отдельную папку \
             в настройках и повторите.",
            game_dir.display()
        ));
    }

    let mut removed = 0usize;
    let mut kept = 0usize;
    if game_dir.exists() {
        if let Ok(entries) = std::fs::read_dir(&game_dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !crate::minecraft::sync::is_game_owned(&name) {
                    kept += 1;
                    continue;
                }
                let path = entry.path();
                let done = if path.is_dir() {
                    std::fs::remove_dir_all(&path).is_ok()
                } else {
                    std::fs::remove_file(&path).is_ok()
                };
                if done {
                    removed += 1;
                }
            }
        }
    }
    tracing::info!(
        "[RESET] Удалено записей игры: {}, чужого не тронуто: {}",
        removed,
        kept
    );
    let _ = std::fs::create_dir_all(&game_dir);

    // 2. Мгновенная принудительная перекачка файлов сборки с сервера во время выполнения сброса
    let index_v3 = crate::minecraft::sync::fetch_index_v3().await?;
    crate::minecraft::sync::sync_v3(&game_dir, &index_v3, &app).await?;

    Ok("Папка игры и внутриигровые настройки полностью очищены. Сборка заново загружена с сервера ✓".to_string())
}

// =============================================================================
// Диагностика крашей / Crash diagnostics
// =============================================================================

fn tail_of_file(path: &std::path::Path, max_lines: usize) -> String {
    match std::fs::read_to_string(path) {
        Ok(content) => {
            let lines: Vec<&str> = content.lines().collect();
            let start = lines.len().saturating_sub(max_lines);
            lines[start..].join("\n")
        }
        Err(_) => String::new(),
    }
}

/// Собрать диагностический пакет: latest.log, свежайший crash-report,
/// логи лаунчера и вывод игры. Возвращается текстом — UI копирует в буфер.
/// Bundle diagnostics: latest.log, the newest crash-report, launcher logs and
/// game output. Returned as text — the UI copies it to the clipboard.
#[tauri::command]
fn get_crash_diagnostics(app: AppHandle) -> Result<String, String> {
    let config = crate::launcher::config::get_config(app.clone());
    let game_dir = config.get_absolute_game_dir(&app);
    let mut report = String::new();

    report.push_str(&format!(
        "=== NoteBuns Diagnostics (launcher v{}) ===\nGame dir: {}\nOS: {}\nGenerated: {}\n",
        app.package_info().version,
        game_dir.display(),
        std::env::consts::OS,
        cache_bust_ts(),
    ));

    // Свежайший crash-report / The newest crash report
    let crash_dir = game_dir.join("crash-reports");
    if let Ok(rd) = std::fs::read_dir(&crash_dir) {
        let newest = rd
            .flatten()
            .filter(|e| e.path().is_file())
            .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok());
        if let Some(e) = newest {
            report.push_str(&format!(
                "\n=== crash-reports/{} ===\n{}\n",
                e.file_name().to_string_lossy(),
                tail_of_file(&e.path(), 400)
            ));
        }
    }

    let latest_log = game_dir.join("logs").join("latest.log");
    if latest_log.is_file() {
        report.push_str(&format!(
            "\n=== logs/latest.log (последние 300 строк) ===\n{}\n",
            tail_of_file(&latest_log, 300)
        ));
    }

    let game_out = game_dir.join("launcher_debug_game.log");
    if game_out.is_file() {
        report.push_str(&format!(
            "\n=== launcher_debug_game.log (последние 150 строк) ===\n{}\n",
            tail_of_file(&game_out, 150)
        ));
    }

    let launcher_log = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns")
        .join("launcher.log");
    if launcher_log.is_file() {
        report.push_str(&format!(
            "\n=== launcher.log (последние 150 строк) ===\n{}\n",
            tail_of_file(&launcher_log, 150)
        ));
    }

    if report.lines().count() <= 5 {
        report.push_str("\n(Логи не найдены — игра ещё не запускалась из этой папки.)\n");
    }

    Ok(report)
}

// =============================================================================
// Открытие папок / Folder Opening
// =============================================================================

/// Открыть системную папку пользователя в файловом менеджере ОС (Проводник, Nautilus, Finder)
/// Например: папка со скриншотами, модами или ресурсами.
#[tauri::command]
fn open_folder(folder: String) -> Result<(), String> {
    // Получаем путь к AppData/Local или ~/.local/share
    let base = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns");
    let target = base.join(folder);
    if !target.exists() {
        return Err("Папка еще не существует (игра не установлена)".into());
    }

    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(target)
            .spawn()
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

// =============================================================================
// Точка входа / Entry Point
// =============================================================================

fn main() {
    // Фикс для WebKitGTK на некоторых конфигурациях Linux
    // Fix for WebKitGTK on some Linux configurations
    #[cfg(target_os = "linux")]
    std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");

    // Инициализация логирования в файл launcher.log
    // Initialize logging to launcher.log file
    let log_dir = dirs::data_local_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join("NoteBuns");
    let _ = std::fs::create_dir_all(&log_dir);
    let file_appender = tracing_appender::rolling::never(log_dir, "launcher.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);
    // Leak the guard so logging continues until process exits
    Box::leak(Box::new(_guard));

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::builder()
                .with_default_directive(tracing::Level::INFO.into())
                .from_env_lossy(),
        )
        .with_writer(non_blocking)
        .with_ansi(false)
        .init();

    tracing::info!("NoteBuns Launcher started");

    // Сборка Tauri-приложения с регистрацией всех плагинов и команд
    // Если процесс запущен обновлённым лаунчером — дожидаемся смерти предка
    // ДО инициализации плагина single-instance, иначе он нас немедленно закроет.
    // When started by the updated launcher, wait for the predecessor to die
    // BEFORE the single-instance plugin initialises, or it will close us at once.
    await_predecessor_exit();

    // Build the Tauri application with all plugins and commands registered
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        // Защита от запуска нескольких копий лаунчера
        // Prevent running multiple launcher instances
        .plugin(tauri_plugin_single_instance::init(
            |app: &AppHandle, _args: Vec<String>, _cwd: String| {
                show_main_window(app);
            },
        ))
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            // 0. Уборка файлов, оставшихся от предыдущего обновления.
            // Cleanup of files left over from a previous update.
            cleanup_update_leftovers();

            // Инициализация конфигурации пользователя
            let config = launcher::config::get_config(app.handle().clone());

            // 0.5. Ярлык на рабочем столе — ровно один раз за всё время.
            //
            // Отметка хранится в конфиге, а не выводится из наличия файла.
            // Раньше проверялся файл, и удалённый игроком ярлык возвращался при
            // каждом запуске — на это и жаловались. Удаление это решение
            // игрока; вернуть ярлык можно кнопкой в настройках.
            //
            // Desktop shortcut — exactly once, ever.
            //
            // The flag lives in the config rather than being inferred from the
            // file. The file used to be checked, so a shortcut the player
            // deleted came back on every start — which is what they complained
            // about. Deleting it is the player's decision; the settings button
            // brings it back.
            if !config.shortcut_created {
                ensure_desktop_shortcut();
                let mut updated = config.clone();
                updated.shortcut_created = true;
                if let Err(e) = launcher::config::save_config(app.handle().clone(), updated) {
                    tracing::warn!("[Shortcut] Не удалось запомнить отметку: {}", e);
                }
            }
            let game_dir = config.get_absolute_game_dir(app.handle());

            // 1. Асинхронный фоновый запуск обработки логов при открытии лаунчера
            utils::crash_log_handler::init_crash_reporter(config.username.clone(), config.memory_mb, config.send_crash_reports);

            // 1.5. Загрузка подписанного вайтлиста античита в фоне.
            // При любой ошибке вайтлист остаётся пустым — античит строгий (fail-closed).
            // Background load of the signed anti-cheat whitelist.
            // On any error the whitelist stays empty — anti-cheat strict (fail-closed).
            tauri::async_runtime::spawn(async {
                minecraft::whitelist::load_whitelist().await;
            });

            // 2. Фоновый 5-секундный автономный In-Memory мониторинг (Zero-Network)
            minecraft::anticheat::start_inmemory_runtime_guard(
                app.handle().clone(),
                game_dir,
                config.username.clone(),
            );

            // 3. Автоматическое принудительное завершение майнкрафта при выходе из лаунчера
            let u_exit = config.username.clone();
            let app_for_close = app.handle().clone();
            if let Err(e) = utils::tray::install(app.handle()) {
                tracing::warn!("[Tray] Значок в трее не создан: {}", e);
            }
            if let Some(window) = app.get_webview_window("main") {
                window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api: _, .. } = event {
                        let u_exit_inner = u_exit.clone();

                        // Закрытие лаунчера — такое же событие сессии, как выход
                        // из игры, и Gate обязан его получить: иначе разрешение
                        // переживает сессию.
                        //
                        // Отправку ДОЖИДАЕМСЯ, а не просто планируем: сразу за
                        // этим блоком процесс завершается, и запланированная
                        // задача не успела бы уйти. По этой же причине раньше
                        // терялась и телеметрия выхода.
                        //
                        // Closing the launcher is the same kind of session event
                        // as leaving the game, and Gate must receive it: otherwise
                        // the permit outlives the session.
                        //
                        // The send is AWAITED rather than merely scheduled: the
                        // process exits right after this block and a scheduled
                        // task would never get out. Exit telemetry used to be
                        // lost for the same reason.
                        let _ = &u_exit_inner;
                        shutdown_launcher(&app_for_close);
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_last_error,
            start_game,
            create_desktop_shortcut,
            minecraft::gate::check_device_ban,
            minecraft::server_ping::server_status,
            launcher::uitext::fetch_ui_text,
            launcher::news::fetch_news_v6,
            launcher::news::is_news_editor,
            launcher::news::publish_news_v6,
            launcher::news::upload_news_image,
            check_launcher_update,
            check_update_access,
            do_launcher_update,
            // Пользовательские настройки / User settings
            crate::launcher::config::get_config,
            crate::launcher::config::save_config,
            crate::launcher::config::is_notice_accepted,
            crate::launcher::config::mark_notice_accepted,
            // Серверные настройки / Server settings (read-only)
            crate::launcher::config::get_remote_config,
            crate::launcher::config::fetch_remote_settings,
            crate::launcher::config::get_memory_info,
            fetch_news,
            launcher::notice::fetch_security_notice,
            relocate_game_dir,
            get_crash_diagnostics,
            open_folder,
            force_verify_integrity,
            reset_game_data,
            twitch::status::check_broadcast,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod launch_guard_tests {
    use super::*;

    /// Номер активного процесса — один на всю программу, а тесты идут
    /// параллельно: без общей очереди они перебивали бы друг другу состояние.
    static PID_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Работающая игра держит файлы сборки открытыми. Второй проход пайплайна
    /// падал на записи в них и показывал игроку «Недостаточно прав» — жалобу,
    /// по которой причину не найти.
    #[test]
    fn running_game_refuses_second_launch() {
        let reason = second_launch_refusal(true, false).expect("отказ обязателен");
        assert!(reason.contains("уже запущена"));
    }

    #[test]
    fn ongoing_preparation_refuses_second_launch() {
        let reason = second_launch_refusal(false, true).expect("отказ обязателен");
        assert!(reason.contains("Запуск уже идёт"));
    }

    /// Игра важнее подготовки: обе причины сразу — говорим про игру, потому что
    /// закрыть надо именно её.
    #[test]
    fn running_game_outranks_preparation() {
        assert!(second_launch_refusal(true, true).unwrap().contains("уже запущена"));
    }

    #[test]
    fn idle_launcher_starts_the_game() {
        assert!(second_launch_refusal(false, false).is_none());
    }

    /// Пропуск занят ровно одним проходом и освобождается сам на выходе из
    /// области видимости — включая ранний возврат по ошибке.
    #[test]
    fn slot_is_exclusive_and_self_releasing() {
        {
            let first = LaunchSlot::take();
            assert!(first.is_some());
            assert!(LaunchSlot::take().is_none());
        }
        let after = LaunchSlot::take();
        assert!(after.is_some());
    }

    /// Мёртвый номер процесса не должен запирать запуск навсегда: номер, за
    /// которым нет процесса, стирается при первой же проверке. Обе проверки
    /// живут в одном тесте — статик один на весь процесс, и врозь они бы
    /// перебивали друг другу состояние.
    #[test]
    fn pid_check_survives_a_stale_number() {
        let _queue = PID_TEST_LOCK.lock().unwrap();
        ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
        assert!(!game_is_running());

        ACTIVE_MINECRAFT_PID.store(u32::MAX - 1, Ordering::SeqCst);
        assert!(!game_is_running());
        assert_eq!(ACTIVE_MINECRAFT_PID.load(Ordering::SeqCst), 0);
    }

    /// Свой же процесс жив всегда — на нём видно, что проверка не отвечает
    /// «мертво» на что угодно.
    #[test]
    fn living_pid_counts_as_running() {
        let _queue = PID_TEST_LOCK.lock().unwrap();
        ACTIVE_MINECRAFT_PID.store(std::process::id(), Ordering::SeqCst);
        assert!(game_is_running());
        ACTIVE_MINECRAFT_PID.store(0, Ordering::SeqCst);
    }
}
