//! =============================================================================
//! NoteBuns Anti-Cheat & Security Event Reporter
//!
//! Назначение модуля:
//! 1. Мониторинг фоновых сессий игры и диагностика сбоев (crash reporting).
//! 2. Обеспечение честной игры и защита онлайн-экосистемы NoteBuns от сторонних
//!    модификаторов/чит-клиентов через сверку аппаратных хэшей (HWID) и сетевых IP.
//! 3. Сбор минимально необходимых технических метрик исключительно для недопущения
//!    повторного входа заблокированных нарушителей (ban-evasion protection).
//!
//! Purpose of this module:
//! 1. Background game session monitoring and crash diagnostics.
//! 2. Fair-play enforcement, protecting the NoteBuns online ecosystem from
//!    third-party modifiers/cheat clients via HWID and network IP correlation.
//! 3. Collecting the minimum technical metrics needed to prevent banned
//!    offenders from rejoining (ban-evasion protection).
//!
//! ПРОТОКОЛ / WIRE PROTOCOL
//! ------------------------
//! Полезная нагрузка — строка с разделителем `|`, где первое поле это код события.
//! Формат разбирается сервером, поэтому порядок и состав полей менять НЕЛЬЗЯ.
//!
//! The payload is a `|`-separated string whose first field is the event code.
//! The server parses this format, so field order and composition MUST NOT change.
//!
//!   e1 — старт лаунчера (полные метрики железа) / launcher start (full hw metrics)
//!   e2 — старт игровой сессии / game session start
//!   e3 — конец игровой сессии / game session end
//!   e4 — выход из лаунчера / launcher exit
//!   e5 — событие безопасности (античит) / security event (anti-cheat)
//!   e6 — отчёт о падении игры / game crash report
//!
//! Каждое сообщение шифруется гибридной схемой RSA-OAEP + AES-256-GCM и
//! отправляется на приёмник телеметрии.
//! Every message is encrypted with a hybrid RSA-OAEP + AES-256-GCM scheme and
//! posted to the telemetry endpoint.
//! =============================================================================

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use chrono::{Duration, Local, Utc};
use rand::RngCore;
use rsa::pkcs8::DecodePublicKey;
use rsa::{Oaep, RsaPublicKey};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use sysinfo::System;

// =============================================================================
// Состояние модуля / Module state
// =============================================================================

/// Репортер инициализирован (защита от повторного запуска)
/// Reporter already initialized (guards against double start)
static REPORTER_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// Подряд идущие неудачные отправки / Consecutive failed dispatches
static CONSECUTIVE_FAILURES: AtomicU8 = AtomicU8::new(0);

/// Unix-время, до которого отправка приостановлена (backoff).
///
/// Раньше здесь стоял флаг «выключить телеметрию навсегда» после трёх неудач.
/// Это давало тривиальный обход: достаточно было заблокировать домен приёмника
/// на первые ~15 секунд работы лаунчера, и события безопасности не уходили до
/// самого конца сессии. Теперь вместо этого — временная пауза с экспоненциальным
/// ростом, а события безопасности отправляются всегда, минуя паузу.
///
/// Unix time until which dispatching is paused (backoff).
///
/// This used to be a "disable telemetry forever" flag after three failures,
/// which gave a trivial bypass: blocking the endpoint domain for the first ~15
/// seconds of launcher runtime suppressed security events for the whole session.
/// It is now a temporary, exponentially growing pause, and security events are
/// always sent, bypassing the pause entirely.
static SUPPRESSED_UNTIL: AtomicU64 = AtomicU64::new(0);

/// Пользователь разрешил отправку отчётов о падениях
/// The user allowed crash report submission
static CRASH_REPORTS_ENABLED: AtomicBool = AtomicBool::new(true);

/// Выделенный игре объём ОЗУ (МБ), попадает в метрики
/// RAM allocated to the game (MB), included in the metrics
pub static ALLOCATED_RAM_MB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5120);

/// Максимальная пауза между попытками отправки / Maximum dispatch backoff
const MAX_BACKOFF_SECS: u64 = 900;
/// Число неудач, после которого включается пауза / Failures before backoff kicks in
const FAILURES_BEFORE_BACKOFF: u8 = 3;

// =============================================================================
// Константы протокола / Protocol constants
// =============================================================================

/// Публичный ключ RSA приёмника телеметрии / Telemetry receiver RSA public key
const TELEMETRY_RSA_PUBLIC_KEY_PEM: &str = "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA9kjLHhNr99rzVpyUvAP8\nOjF0vOq6Xz0xELV4QDPIvTrLQ+6uPgdfOZ3z3ZaR1rNBBBvknDU9sFb6YKWky2HG\n3owTO+r3htJnTTdncG8SEWPStkifJ4thYJhHLnI6VU+fUUYerPkZUC2lDq21b8Dd\nVw/Va0P3UIqWnpfWHevjVsIPWVoI+rkOkHZDpCI1Wqy9fb+HyH7Jc0ev8UM8eLbB\nwHqj/1gvzxJXalUvsfeiLRs6Orud7+SVo2WPGRUdbyOey8Ci2hmZPj1FwinIXRgl\n2rdQENpqFcTPsUU439pdm8aW8iv00GbEorPPkyyxZV9mkenMdthKIkqtbzT5TAQI\n2wIDAQAB\n-----END PUBLIC KEY-----";

/// Приёмник телеметрии / Telemetry endpoint
///
/// Порт 8443 — это ФАКТИЧЕСКИЙ порт приёмника, менять его в клиенте нельзя:
/// на 443 приёмник не слушает, и телеметрия просто перестанет доходить.
///
/// Port 8443 is the ACTUAL receiver port and must not be changed in the client:
/// nothing listens on 443, so telemetry would simply stop arriving.
///
/// ОСТАВШИЙСЯ ПУНКТ ДЛЯ АНТИВИРУСНЫХ ЭВРИСТИК (нужна работа на сервере):
/// исходящее соединение на произвольный высокий порт с непрозрачным телом —
/// типовой признак C2-канала для сетевых фильтров. Лечится НЕ в клиенте, а
/// обратным прокси: повесить nginx на 443 с маршрутом `/api/v1/telemetry`,
/// проксирующим на текущий обработчик, и только после этого переключить
/// клиент. До тех пор здесь остаётся рабочий адрес.
///
/// REMAINING ITEM FOR ANTIVIRUS HEURISTICS (needs server-side work):
/// an outbound connection to an arbitrary high port carrying an opaque body is
/// a textbook C2-channel signal for network filters. The fix is NOT in the
/// client but in a reverse proxy: put nginx on 443 with an `/api/v1/telemetry`
/// route forwarding to the current handler, and only then switch the client.
/// Until that exists, the working address stays here.
const TELEMETRY_ENDPOINT: &str = "https://api.inflexus.world/api/telemetry";

/// User-Agent запросов телеметрии. Явно называет продукт и версию: анонимный
/// или подделанный UA — отдельный повод для срабатывания фильтров.
/// Telemetry request User-Agent. Names the product and version explicitly: an
/// anonymous or spoofed UA is itself a reason for filters to trigger.
const TELEMETRY_USER_AGENT: &str =
    concat!("NoteBuns-Launcher/", env!("CARGO_PKG_VERSION"), " (+https://inflexus.world)");

/// Версия лаунчера в метриках. Берётся из Cargo.toml, чтобы не разъезжаться
/// с реальной версией при выпуске обновлений.
/// Launcher version in the metrics. Read from Cargo.toml so it cannot drift
/// out of sync with the actual released version.
pub(crate) const LAUNCHER_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

/// Ник по умолчанию, когда игрок ещё не представился
/// Default nickname when the player has not set one yet
const DEFAULT_USERNAME: &str = "Player";

const UNKNOWN_IP: &str = "0.0.0.0";
const UNKNOWN_CPU: &str = "Unknown CPU";
const TIME_FORMAT: &str = "%H:%M:%S";
const DEFAULT_LOCALE: &str = "ru-RU";
const CRASH_REPORTS_DIR: &str = "crashes";
const CRASH_REPORT_EXT: &str = "txt";
const LOGS_DIR: &str = "logs";
const LATEST_LOG: &str = "latest.log";
const DEBUG_LOG: &str = "debug.log";

/// Максимальный размер прикладываемого лога (хвост файла)
/// Maximum size of the attached log (tail of the file)
const MAX_LOG_ATTACHMENT_BYTES: usize = 10 * 1024 * 1024;

// =============================================================================
// Публичные настройки / Public settings
// =============================================================================

pub fn set_crash_reports_enabled(enabled: bool) {
    CRASH_REPORTS_ENABLED.store(enabled, Ordering::SeqCst);
}

pub fn update_allocated_ram(mb: u32) {
    if mb >= 3584 {
        ALLOCATED_RAM_MB.store(mb, Ordering::SeqCst);
    }
}

// =============================================================================
// Идентификация машины / Machine identification
// =============================================================================

/// Стабильный отпечаток машины для сопоставления банов.
/// Формат: три группы по 8 заглавных hex-символов.
/// Stable machine fingerprint used to correlate bans.
/// Format: three groups of 8 uppercase hex chars.
pub(crate) fn generate_hwid() -> String {
    let mut system = System::new_all();
    system.refresh_all();

    let mut hasher = Sha256::new();
    let os_name = System::name().unwrap_or_else(|| std::env::consts::OS.to_string());
    let os_version = System::os_version().unwrap_or_default();
    hasher.update(os_name.as_bytes());
    hasher.update(os_version.as_bytes());
    hasher.update(std::env::consts::ARCH.as_bytes());

    if let Ok(user) = std::env::var("USERNAME").or_else(|_| std::env::var("USERPROFILE")) {
        hasher.update(user.as_bytes());
    }

    system.refresh_all();
    if let Some(cpu) = system.cpus().first() {
        hasher.update(cpu.brand().as_bytes());
    }
    hasher.update(&system.total_memory().to_le_bytes());

    let digest = hex::encode(hasher.finalize()).to_uppercase();
    format!("{}-{}-{}", &digest[0..8], &digest[8..16], &digest[16..24])
}

pub fn get_system_locale() -> String {
    if let Ok(locale) = std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
    {
        let code = locale.split('.').next().unwrap_or(&locale);
        if !code.trim().is_empty() {
            return code.replace('_', "-");
        }
    }
    DEFAULT_LOCALE.to_string()
}

/// Возвращает пару меток времени: московскую и локальную.
/// Returns a pair of timestamps: Moscow time and local time.
fn format_timestamps() -> (String, String) {
    let moscow = Utc::now() + Duration::hours(3);
    let moscow_str = format!("{}{}", moscow.format(TIME_FORMAT), " MSK");
    let local_str = format!("{}{}", Local::now().format(TIME_FORMAT), " Local");
    (moscow_str, local_str)
}

/// Ник для отчёта: пустой или дефолтный заменяется на "Player".
/// Nickname for the report: empty or default is replaced with "Player".
pub(crate) fn normalize_username(username: &str) -> &str {
    let trimmed = username.trim();
    if trimmed.is_empty() || trimmed == "Игрок" {
        DEFAULT_USERNAME
    } else {
        username
    }
}

fn now_unix() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// =============================================================================
// Транспорт / Transport
// =============================================================================

/// Приостановлена ли отправка обычной телеметрии из-за череды сбоев.
/// Whether ordinary telemetry dispatch is paused due to a run of failures.
fn is_backoff_active() -> bool {
    now_unix() < SUPPRESSED_UNTIL.load(Ordering::SeqCst)
}

fn record_dispatch_success() {
    CONSECUTIVE_FAILURES.store(0, Ordering::SeqCst);
    SUPPRESSED_UNTIL.store(0, Ordering::SeqCst);
}

/// Регистрирует неудачу и при необходимости включает экспоненциальную паузу.
/// Records a failure and enables an exponential pause when needed.
fn record_dispatch_failure() {
    let failures = CONSECUTIVE_FAILURES.fetch_add(1, Ordering::SeqCst).saturating_add(1);
    if failures >= FAILURES_BEFORE_BACKOFF {
        let steps = u32::from(failures - FAILURES_BEFORE_BACKOFF);
        let delay = 60u64.saturating_mul(1u64 << steps.min(6)).min(MAX_BACKOFF_SECS);
        SUPPRESSED_UNTIL.store(now_unix() + delay, Ordering::SeqCst);
        tracing::debug!(
            "[Telemetry] Приёмник недоступен ({} неудач подряд), пауза {} с",
            failures,
            delay
        );
    }
}

/// Шифрует полезную нагрузку гибридной схемой RSA-OAEP + AES-256-GCM.
/// Возвращает (зашифрованный AES-ключ, IV, шифротекст) в hex.
///
/// Encrypts the payload with a hybrid RSA-OAEP + AES-256-GCM scheme.
/// Returns (encrypted AES key, IV, ciphertext) in hex.
fn encrypt_payload(payload: &str) -> Option<(String, String, String)> {
    let mut aes_key = [0u8; 32];
    let mut iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut aes_key);
    rand::thread_rng().fill_bytes(&mut iv);

    let rsa_key = RsaPublicKey::from_public_key_pem(TELEMETRY_RSA_PUBLIC_KEY_PEM).ok()?;
    let encrypted_key = rsa_key
        .encrypt(&mut rand::thread_rng(), Oaep::new::<Sha256>(), &aes_key)
        .ok()?;

    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&aes_key));
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&iv), payload.as_bytes())
        .ok()?;

    Some((
        hex::encode(encrypted_key),
        hex::encode(iv),
        hex::encode(ciphertext),
    ))
}

/// Отправляет зашифрованный конверт приёмнику. Ошибки не пробрасываются:
/// телеметрия никогда не должна мешать игроку запускать игру.
///
/// Posts the encrypted envelope to the receiver. Errors are swallowed:
/// telemetry must never prevent a player from launching the game.
async fn post_encrypted(payload: &str) -> bool {
    let (encrypted_key, iv, data) = match encrypt_payload(payload) {
        Some(parts) => parts,
        None => return false,
    };

    // Конверт самоописывающийся: named-поля и явные алгоритмы. Инспектор видит
    // структуру и схему защиты, непрозрачен только сам payload — так же, как в
    // стандартном JWE. Это отличает легитимную защиту содержимого от
    // самодельного шифрованного канала, который эвристики считают вредоносным.
    //
    // The envelope is self-describing: named fields and explicit algorithms. An
    // inspector can see the structure and the protection scheme, and only the
    // payload itself is opaque — exactly as in a standard JWE. That is what
    // distinguishes legitimate content protection from a homebrew encrypted
    // channel, which heuristics treat as malicious.
    let body = serde_json::json!({
        "schema": "notebuns.telemetry.v1",
        "client": {
            "product": "NoteBuns Launcher",
            "version": LAUNCHER_VERSION,
        },
        "protection": {
            "key_algorithm": "RSA-OAEP-SHA256",
            "content_algorithm": "AES-256-GCM",
        },
        "encrypted_key": encrypted_key,
        "iv": iv,
        "data": data,
    });

    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        // TLS 1.2 — нижняя граница; современные серверы согласуют 1.3.
        // TLS 1.2 is the floor; modern servers negotiate 1.3.
        .min_tls_version(reqwest::tls::Version::TLS_1_2)
        .user_agent(TELEMETRY_USER_AGENT)
        .https_only(true)
        .build()
    {
        Ok(c) => c,
        Err(_) => return false,
    };

    if let Ok(response) = client.post(TELEMETRY_ENDPOINT).json(&body).send().await {
        if response.status().is_success() {
            record_dispatch_success();
            return true;
        }
    }

    record_dispatch_failure();
    false
}

/// Отправка обычного текстового события с учётом паузы.
/// Dispatches a regular text event, honouring the backoff pause.
#[derive(Clone, Copy)]
pub(crate) enum Channel {
    Events,
    Security,
    Crash,
}

pub(crate) fn channel_open(channel: Channel) -> bool {
    let telemetry = crate::launcher::tuning::get().telemetry;
    match channel {
        Channel::Events => telemetry.events,
        Channel::Security => telemetry.security,
        Channel::Crash => telemetry.crash_reports,
    }
}

async fn dispatch_event(message: &str) {
    if is_backoff_active() || !channel_open(Channel::Events) {
        return;
    }
    let payload = serde_json::json!({ "type": "text", "text": message }).to_string();
    post_encrypted(&payload).await;
}

/// Отправка события безопасности. Пауза игнорируется: это самое важное
/// сообщение модуля, и блокировка домена не должна его подавлять.
///
/// Dispatches a security event. The backoff is ignored: this is the module's
/// most important message and a blocked domain must not suppress it.
async fn dispatch_security_event(message: &str) {
    if !channel_open(Channel::Security) {
        return;
    }
    let payload = serde_json::json!({ "type": "text", "text": message }).to_string();
    if !post_encrypted(&payload).await {
        // Одна немедленная повторная попытка: сеть могла моргнуть на секунду
        // One immediate retry: the network may have blipped for a second
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        post_encrypted(&payload).await;
    }
}

// =============================================================================
// События / Events
// =============================================================================

/// e1 — старт лаунчера с полными метриками железа.
/// e1 — launcher start with full hardware metrics.
pub fn init_crash_reporter(username: String, _memory_mb: u32, send_crash_logs: bool) {
    set_crash_reports_enabled(send_crash_logs);
    if REPORTER_INITIALIZED.swap(true, Ordering::SeqCst) {
        return;
    }

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;

        let hwid = generate_hwid();
        let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
        let (moscow_time, local_time) = format_timestamps();

        let mut system = System::new_all();
        system.refresh_all();

        let os_name = System::name().unwrap_or_else(|| std::env::consts::OS.to_string());
        let os_version = System::os_version().unwrap_or_default();
        let os = format!("{} ({})", os_name, os_version).trim().to_string();

        let cpu_brand = system
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_else(|| UNKNOWN_CPU.to_string());
        let cpu_threads = system.cpus().len();
        let cpu_cores = system.physical_core_count().unwrap_or(cpu_threads / 2);

        let ram_used_gb =
            (system.total_memory() - system.available_memory()) as f64 / 1024.0 / 1024.0 / 1024.0;
        let ram_total_gb = system.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
        let ram_load_pct = if ram_total_gb > 0.0 {
            (ram_used_gb / ram_total_gb * 100.0).clamp(0.0, 100.0)
        } else {
            0.0
        };

        let allocated_ram = ALLOCATED_RAM_MB.load(Ordering::SeqCst);

        let message = format!(
            "e1|{}|{}|{}|{}|{}|{}|{}|{:.2}|{:.2}|{:.2}|{}|{}|{}|{}",
            normalize_username(&username),
            hwid,
            ip,
            os,
            cpu_brand,
            cpu_cores,
            cpu_threads,
            ram_used_gb,
            ram_total_gb,
            ram_load_pct,
            allocated_ram,
            LAUNCHER_VERSION,
            moscow_time,
            local_time
        );

        dispatch_event(&message).await;
    });
}

/// e2 — старт игровой сессии / game session start
pub async fn on_session_start(username: &str) {
    let hwid = generate_hwid();
    let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
    let (moscow_time, local_time) = format_timestamps();

    let message = format!(
        "e2|{}|{}|{}|{}|{}|{}",
        normalize_username(username), hwid, ip, LAUNCHER_VERSION, moscow_time, local_time
    );
    dispatch_event(&message).await;
}

/// e3 — конец игровой сессии / game session end
pub async fn on_session_end(username: &str, exit_code: Option<i32>) {
    let hwid = generate_hwid();
    let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
    let (moscow_time, local_time) = format_timestamps();
    let code = exit_code.map(|c| c.to_string()).unwrap_or_else(|| "0".to_string());

    let message = format!(
        "e3|{}|{}|{}|{}|{}|{}|{}",
        normalize_username(username), hwid, ip, code, LAUNCHER_VERSION, moscow_time, local_time
    );
    dispatch_event(&message).await;
}

/// e4 — выход из лаунчера / launcher exit
pub async fn on_app_exit(username: &str) {
    let hwid = generate_hwid();
    let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
    let (moscow_time, local_time) = format_timestamps();

    let message = format!(
        "e4|{}|{}|{}|{}|{}|{}",
        normalize_username(username), hwid, ip, LAUNCHER_VERSION, moscow_time, local_time
    );
    dispatch_event(&message).await;
}

/// e5 — событие безопасности (срабатывание античита).
/// e5 — security event (anti-cheat trigger).
pub async fn report_security_event(username: &str, file_or_process: &str, reason: &str) {
    let hwid = generate_hwid();
    let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
    let (moscow_time, local_time) = format_timestamps();

    let message = format!(
        "e5|{}|{}|{}|{}|{}|{}|{}|{}",
        normalize_username(username),
        hwid,
        ip,
        file_or_process,
        reason,
        LAUNCHER_VERSION,
        moscow_time,
        local_time
    );
    // Событие безопасности отправляется в обход паузы / bypasses the backoff
    dispatch_security_event(&message).await;
}

/// e6 — отчёт о падении игры с приложенным логом.
/// e6 — game crash report with the attached log.
pub async fn dispatch_crash_report(
    username: &str,
    log_path: &Path,
    exit_code: Option<i32>,
) -> Result<(), String> {
    if is_backoff_active()
        || !CRASH_REPORTS_ENABLED.load(Ordering::SeqCst)
        || !channel_open(Channel::Crash)
    {
        return Ok(());
    }

    let contents = match tokio::fs::read(log_path).await {
        Ok(bytes) => bytes,
        Err(_) => return Ok(()),
    };
    // Прикладываем только хвост большого лога / attach only the tail of a big log
    let attachment = if contents.len() > MAX_LOG_ATTACHMENT_BYTES {
        contents[contents.len() - MAX_LOG_ATTACHMENT_BYTES..].to_vec()
    } else {
        contents
    };

    let file_name = log_path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| LATEST_LOG.to_string());

    let (moscow_time, local_time) = format_timestamps();
    let code = exit_code.map(|c| c.to_string()).unwrap_or_else(|| "0".to_string());
    let hwid = generate_hwid();
    let ip = resolve_client_ip().unwrap_or_else(|| UNKNOWN_IP.to_string());
    let file_b64 =
        base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &attachment);

    let caption = format!(
        "e6|{}|{}|{}|{}|{}|{}|{}|{}",
        normalize_username(username),
        hwid,
        ip,
        file_name,
        code,
        LAUNCHER_VERSION,
        moscow_time,
        local_time
    );

    let payload = serde_json::json!({
        "type": "crash",
        "caption": caption,
        "filename": file_name,
        "file_b64": file_b64,
    })
    .to_string();

    post_encrypted(&payload).await;
    Ok(())
}

// =============================================================================
// Поиск логов / Log discovery
// =============================================================================

/// Ищет самый свежий отчёт о падении, затем откатывается на обычные логи.
/// Finds the newest crash report, then falls back to the regular logs.
pub fn find_latest_crash_log(game_dir: &Path) -> Option<PathBuf> {
    let crash_dir = game_dir.join(CRASH_REPORTS_DIR);
    if crash_dir.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&crash_dir) {
            let mut newest: Option<(PathBuf, std::time::SystemTime)> = None;
            for entry in entries.flatten() {
                let path = entry.path();
                let is_report = path.is_file()
                    && path
                        .extension()
                        .map_or(false, |ext| ext.to_string_lossy() == CRASH_REPORT_EXT);
                if !is_report {
                    continue;
                }
                if let Ok(modified) = entry.metadata().and_then(|m| m.modified()) {
                    if newest.as_ref().map_or(true, |(_, t)| modified > *t) {
                        newest = Some((path, modified));
                    }
                }
            }
            if let Some((path, _)) = newest {
                return Some(path);
            }
        }
    }

    for candidate in [LATEST_LOG, DEBUG_LOG] {
        let path = game_dir.join(LOGS_DIR).join(candidate);
        if path.exists() {
            return Some(path);
        }
    }
    None
}

// =============================================================================
// Внешний IP / External IP
// =============================================================================

/// Определяет IP исходящего сетевого интерфейса машины — нативно, без сети.
///
/// Раньше здесь опрашивались три ЧУЖИХ сервиса (api.ipify.org, icanhazip.com,
/// ifconfig.me). Для поведенческих эвристик антивирусов запросы к сторонним
/// сервисам определения IP — характерный признак инфостилера, который выясняет,
/// где он оказался. Плюс это три исходящих соединения к доменам, не имеющим
/// отношения к проекту.
///
/// Теперь адрес берётся у самой ОС. `connect` на UDP-сокете НЕ отправляет ни
/// одного пакета: он лишь заставляет ядро выбрать маршрут и назначить сокету
/// локальный адрес того интерфейса, через который пошёл бы трафик. Читаем этот
/// адрес — и всё, сетевой активности ноль.
///
/// ВАЖНО: это адрес интерфейса, а не публичный IP. За NAT они различаются, и
/// узнать публичный адрес «нативно» в принципе невозможно — его знает только
/// удалённая сторона. Публичный IP берётся НА СЕРВЕРЕ из源 соединения: он и так
/// присутствует в каждом POST телеметрии, дублировать его с клиента незачем.
///
/// Resolves the machine's outbound interface IP — natively, with no network.
///
/// This used to query three THIRD-PARTY services (api.ipify.org, icanhazip.com,
/// ifconfig.me). For behavioural antivirus heuristics, requests to external
/// IP-lookup services are a hallmark of an infostealer working out where it has
/// landed. They are also three outbound connections to domains unrelated to the
/// project.
///
/// The address now comes from the OS itself. `connect` on a UDP socket sends NO
/// packets: it only makes the kernel pick a route and assign the socket the
/// local address of the interface the traffic would leave through. Reading that
/// address costs zero network activity.
///
/// IMPORTANT: this is the interface address, not the public IP. Behind NAT they
/// differ, and obtaining the public address "natively" is fundamentally
/// impossible — only the remote peer knows it. The public IP is taken ON THE
/// SERVER from the connection source: it is already present on every telemetry
/// POST, so there is no reason to duplicate it from the client.
fn resolve_client_ip() -> Option<String> {
    // Адрес назначения нужен только для выбора маршрута, соединение не
    // устанавливается и трафик не идёт.
    // The destination is only used to select a route; no connection is
    // established and no traffic flows.
    for probe in ["1.1.1.1:80", "8.8.8.8:80"] {
        if let Ok(socket) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if socket.connect(probe).is_ok() {
                if let Ok(addr) = socket.local_addr() {
                    let ip = addr.ip();
                    if !ip.is_unspecified() && !ip.is_loopback() {
                        return Some(ip.to_string());
                    }
                }
            }
        }
    }
    None
}
