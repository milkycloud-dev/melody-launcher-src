use serde::{Deserialize, Serialize};
use std::sync::RwLock;

pub const WATCHABLE_DIRS: &[&str] = &["mods", "resourcepacks", "texturepacks"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReservePack {
    pub sha256: String,
    #[serde(default)]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnticheatTuning {
    pub enabled: bool,
    pub startup_check: bool,
    pub runtime_check: bool,
    pub deep_check: bool,
    pub process_scan: bool,
    pub extra_processes: Vec<String>,
    pub ignored_processes: Vec<String>,
    pub watch_dirs: Vec<String>,
    pub interval_secs: u64,
    pub strikes: u32,
    pub grace_secs: u64,
    pub min_index_files: usize,
    pub quarantine_packs: bool,
    pub close_game: bool,
    pub report: bool,
    pub bypass_nicknames: Vec<String>,
    pub allowed_resourcepacks: Vec<ReservePack>,
    pub whitelist_cache_days: u64,
}

impl Default for AnticheatTuning {
    fn default() -> Self {
        Self {
            enabled: true,
            startup_check: true,
            runtime_check: true,
            deep_check: true,
            process_scan: true,
            extra_processes: Vec::new(),
            ignored_processes: Vec::new(),
            watch_dirs: vec!["mods".into(), "resourcepacks".into(), "texturepacks".into()],
            interval_secs: 5,
            strikes: crate::minecraft::anticheat::STRIKES_BEFORE_ENFORCING,
            grace_secs: crate::minecraft::anticheat::SESSION_GRACE.as_secs(),
            min_index_files: crate::minecraft::anticheat::MIN_FILES_FOR_REAL_PACK,
            quarantine_packs: true,
            close_game: true,
            report: true,
            bypass_nicknames: Vec::new(),
            allowed_resourcepacks: Vec::new(),
            whitelist_cache_days: 14,
        }
    }
}

impl AnticheatTuning {
    fn sanitized(mut self) -> Self {
        let nick = |n: &String| n.len() >= 3 && n.len() <= 16 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let process = |p: &String| {
            let p = p.trim();
            p.len() >= 3 && p.len() <= 64 && !p.contains(['/', '\\'])
        };
        let clean = |list: Vec<String>| -> Vec<String> {
            list.into_iter()
                .map(|p| p.trim().to_lowercase().trim_end_matches(".exe").to_string())
                .filter(process)
                .take(200)
                .collect()
        };
        self.extra_processes = clean(self.extra_processes);
        self.ignored_processes = clean(self.ignored_processes);
        self.watch_dirs.retain(|d| WATCHABLE_DIRS.contains(&d.as_str()));
        self.watch_dirs.dedup();
        self.interval_secs = self.interval_secs.clamp(2, 60);
        self.strikes = self.strikes.clamp(1, 20);
        self.grace_secs = self.grace_secs.min(600);
        self.min_index_files = self.min_index_files.clamp(10, 100_000);
        self.bypass_nicknames = self.bypass_nicknames.into_iter().filter(nick).take(500).collect();
        self.allowed_resourcepacks = self
            .allowed_resourcepacks
            .into_iter()
            .map(|p| ReservePack { sha256: p.sha256.trim().to_lowercase(), name: p.name })
            .filter(|p| p.sha256.len() == 64 && p.sha256.chars().all(|c| c.is_ascii_hexdigit()))
            .take(500)
            .collect();
        self.whitelist_cache_days = self.whitelist_cache_days.min(60);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GateTuning {
    pub enabled: bool,
    pub stop_on_refusal: bool,
    pub refusal_pause_secs: u64,
    pub heartbeat: bool,
    pub heartbeat_secs: u64,
    pub held_if_slower_secs: u64,
    pub timeout_secs: u64,
    pub session_probe: bool,
    pub close_game_on_kick: bool,
    pub close_game_on_ban: bool,
    pub revoke_on_exit: bool,
    pub device_ban_check: bool,
}

impl Default for GateTuning {
    fn default() -> Self {
        Self {
            enabled: true,
            stop_on_refusal: false,
            refusal_pause_secs: 4,
            heartbeat: true,
            heartbeat_secs: 45,
            held_if_slower_secs: 5,
            timeout_secs: 20,
            session_probe: true,
            close_game_on_kick: true,
            close_game_on_ban: true,
            revoke_on_exit: true,
            device_ban_check: true,
        }
    }
}

impl GateTuning {
    fn sanitized(mut self) -> Self {
        self.refusal_pause_secs = self.refusal_pause_secs.min(30);
        self.heartbeat_secs = self.heartbeat_secs.clamp(10, 600);
        self.held_if_slower_secs = self.held_if_slower_secs.clamp(1, 60);
        self.timeout_secs = self.timeout_secs.clamp(5, 120);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateTuning {
    pub auto_update: bool,
}

impl Default for UpdateTuning {
    fn default() -> Self {
        Self { auto_update: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TelemetryTuning {
    pub events: bool,
    pub security: bool,
    pub crash_reports: bool,
}

impl Default for TelemetryTuning {
    fn default() -> Self {
        Self { events: true, security: true, crash_reports: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemoryTuning {
    pub min_mb: u32,
    pub max_mb: u32,
    pub default_mb: u32,
    pub high_system_mb: u32,
    pub high_system_default_mb: u32,
    pub optimal_min_mb: u32,
    pub optimal_max_mb: u32,
}

impl Default for MemoryTuning {
    fn default() -> Self {
        use crate::launcher::config as c;
        Self {
            min_mb: c::MEMORY_MIN_MB,
            max_mb: c::MEMORY_MAX_MB,
            default_mb: c::MEMORY_DEFAULT_MB,
            high_system_mb: c::MEMORY_HIGH_SYSTEM_MB,
            high_system_default_mb: c::MEMORY_HIGH_SYSTEM_DEFAULT_MB,
            optimal_min_mb: c::MEMORY_OPTIMAL_MIN_MB,
            optimal_max_mb: c::MEMORY_OPTIMAL_MAX_MB,
        }
    }
}

impl MemoryTuning {
    fn sanitized(mut self) -> Self {
        self.min_mb = self.min_mb.clamp(1024, 16384);
        self.max_mb = self.max_mb.clamp(self.min_mb, 65536);
        self.default_mb = self.default_mb.clamp(self.min_mb, self.max_mb);
        self.high_system_default_mb = self.high_system_default_mb.clamp(self.min_mb, self.max_mb);
        self.optimal_min_mb = self.optimal_min_mb.clamp(self.min_mb, self.max_mb);
        self.optimal_max_mb = self.optimal_max_mb.clamp(self.optimal_min_mb, self.max_mb);
        self
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchTuning {
    pub blocked: bool,
    pub block_until: String,
    pub allow_nicks: Vec<String>,
    pub nick_min: usize,
    pub nick_max: usize,
    pub nick_chars: String,
    pub after_start: String,
    pub show_after_exit: bool,
    pub force_verify_id: String,
    pub emergency_start: bool,
    pub start_maximized: bool,
}

impl Default for LaunchTuning {
    fn default() -> Self {
        Self {
            blocked: false,
            block_until: String::new(),
            allow_nicks: Vec::new(),
            nick_min: 3,
            nick_max: 16,
            nick_chars: "A-Za-z0-9_".into(),
            after_start: "keep".into(),
            show_after_exit: true,
            force_verify_id: String::new(),
            emergency_start: false,
            start_maximized: false,
        }
    }
}

impl LaunchTuning {
    fn sanitized(mut self) -> Self {
        self.nick_min = self.nick_min.clamp(1, 16);
        self.nick_max = self.nick_max.clamp(self.nick_min, 32);
        let safe_class = !self.nick_chars.is_empty()
            && self.nick_chars.len() <= 40
            && self.nick_chars.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
        if !safe_class {
            self.nick_chars = "A-Za-z0-9_".into();
        }
        if self.after_start != "minimize" {
            self.after_start = "keep".into();
        }
        self.allow_nicks.retain(|n| !n.trim().is_empty() && n.len() <= 32);
        self.force_verify_id = self.force_verify_id.chars().filter(|c| c.is_ascii_alphanumeric() || "-_.".contains(*c)).take(64).collect();
        self
    }

    pub fn block_active(&self, now: chrono::DateTime<chrono::Utc>) -> bool {
        if !self.blocked {
            return false;
        }
        match chrono::DateTime::parse_from_rfc3339(self.block_until.trim()) {
            Ok(until) => now < until,
            Err(_) => true,
        }
    }

    pub fn blocks(&self, nick: &str, now: chrono::DateTime<chrono::Utc>) -> bool {
        self.block_active(now) && !self.allow_nicks.iter().any(|n| n.eq_ignore_ascii_case(nick.trim()))
    }

    pub fn nick_problem(&self, nick: &str) -> Option<String> {
        let len = nick.chars().count();
        if len < self.nick_min || len > self.nick_max {
            return Some(text_with(
                "nick.length",
                "Ник должен быть длиной от {min} до {max} символов",
                &[("min", &self.nick_min.to_string()), ("max", &self.nick_max.to_string())],
            ));
        }
        let pattern = format!("^[{}]+$", self.nick_chars);
        let ok = regex::Regex::new(&pattern).map(|r| r.is_match(nick)).unwrap_or(true);
        if !ok {
            return Some(text_with("nick.chars", "В нике допустимы только символы {chars}", &[("chars", &self.nick_chars)]));
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JreFile {
    pub file: String,
    pub sha256: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct JavaTuning {
    pub dir_name: String,
    pub version_line: String,
    pub runtime_marker: String,
    pub windows: Option<JreFile>,
    pub linux: Option<JreFile>,
    pub macos: Option<JreFile>,
}

impl Default for JavaTuning {
    fn default() -> Self {
        use crate::java::download as j;
        Self {
            dir_name: j::JRE_DIR_NAME.into(),
            version_line: j::JAVA_VERSION_LINE.into(),
            runtime_marker: j::JAVA_RUNTIME_MARKER.into(),
            windows: None,
            linux: None,
            macos: None,
        }
    }
}

impl JavaTuning {
    fn sanitized(mut self) -> Self {
        let base = Self::default();
        let dir_ok = self.dir_name.starts_with("jre-")
            && self.dir_name.len() <= 24
            && self.dir_name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c));
        if !dir_ok {
            self.dir_name = base.dir_name.clone();
        }
        if self.version_line.trim().is_empty() || self.version_line.len() > 200 {
            self.version_line = base.version_line.clone();
        }
        if self.runtime_marker.trim().is_empty() || self.runtime_marker.len() > 200 {
            self.runtime_marker = base.runtime_marker;
        }
        let valid = |f: &Option<JreFile>| {
            f.as_ref().is_some_and(|f| {
                let name_ok = f.file.starts_with("java/")
                    && !f.file.contains("..")
                    && f.file.len() <= 120
                    && f.file[5..].chars().all(|c| c.is_ascii_alphanumeric() || "-_.+".contains(c))
                    && (f.file.ends_with(".zip") || f.file.ends_with(".tar.gz"));
                name_ok && f.sha256.len() == 64 && f.sha256.chars().all(|c| c.is_ascii_hexdigit())
            })
        };
        if !valid(&self.windows) {
            self.windows = None;
        }
        if !valid(&self.linux) {
            self.linux = None;
        }
        if !valid(&self.macos) {
            self.macos = None;
        }
        self
    }

    pub fn for_this_os(&self) -> Option<JreFile> {
        #[cfg(target_os = "windows")]
        return self.windows.clone();
        #[cfg(target_os = "linux")]
        return self.linux.clone();
        #[cfg(target_os = "macos")]
        return self.macos.clone();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncTuning {
    pub parallel: usize,
    pub retries: u32,
}

impl Default for SyncTuning {
    fn default() -> Self {
        Self { parallel: 8, retries: 3 }
    }
}

impl SyncTuning {
    fn sanitized(mut self) -> Self {
        self.parallel = self.parallel.clamp(1, 32);
        self.retries = self.retries.clamp(1, 10);
        self
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Tuning {
    pub anticheat: AnticheatTuning,
    pub gate: GateTuning,
    pub update: UpdateTuning,
    pub telemetry: TelemetryTuning,
    pub memory: MemoryTuning,
    pub launch: LaunchTuning,
    pub java: JavaTuning,
    pub sync: SyncTuning,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchPlan {
    pub emergency: bool,
    pub apply_update: bool,
    pub request_permit: bool,
    pub stop_on_refusal: bool,
    pub heartbeat: bool,
    pub startup_check: bool,
    pub deep_check: bool,
    pub minimize_on_start: bool,
    pub show_after_exit: bool,
}

impl LaunchPlan {
    pub fn check_server_guard(&self, required_by_config: bool) -> bool {
        required_by_config && !self.emergency
    }

    pub fn may_start_without_index(&self, installed: bool) -> bool {
        self.emergency && installed
    }

    pub fn show_window_after_exit(&self, crashed: bool) -> bool {
        self.show_after_exit || crashed
    }
}

pub fn launch_plan(t: &Tuning) -> LaunchPlan {
    let emergency = t.launch.emergency_start;
    let gate = t.gate.enabled && !emergency;
    LaunchPlan {
        emergency,
        apply_update: t.update.auto_update && !emergency,
        request_permit: gate,
        stop_on_refusal: gate && t.gate.stop_on_refusal,
        heartbeat: gate && t.gate.heartbeat,
        startup_check: t.anticheat.enabled && t.anticheat.startup_check,
        deep_check: t.anticheat.enabled && t.anticheat.deep_check,
        minimize_on_start: t.launch.after_start == "minimize",
        show_after_exit: t.launch.show_after_exit,
    }
}

pub fn force_verify_due(launch: &LaunchTuning, done: &str) -> bool {
    !launch.force_verify_id.is_empty() && done.trim() != launch.force_verify_id
}

fn section<T: serde::de::DeserializeOwned + Default>(raw: &serde_json::Value, name: &str) -> T {
    match raw.get(name) {
        None | Some(serde_json::Value::Null) => T::default(),
        Some(value) => serde_json::from_value(value.clone()).unwrap_or_else(|e| {
            tracing::warn!("[Live] Раздел {} не разобран ({}), действуют значения по умолчанию", name, e);
            T::default()
        }),
    }
}

pub fn parse(raw: &serde_json::Value) -> Tuning {
    Tuning {
        anticheat: section::<AnticheatTuning>(raw, "anticheat").sanitized(),
        gate: section::<GateTuning>(raw, "gate").sanitized(),
        update: section(raw, "update"),
        telemetry: section(raw, "telemetry"),
        memory: section::<MemoryTuning>(raw, "memory").sanitized(),
        launch: section::<LaunchTuning>(raw, "launch").sanitized(),
        java: section::<JavaTuning>(raw, "java").sanitized(),
        sync: section::<SyncTuning>(raw, "sync").sanitized(),
    }
}

type Texts = std::collections::HashMap<String, String>;

#[cfg(not(test))]
static CURRENT: RwLock<Option<(Tuning, Texts)>> = RwLock::new(None);

#[cfg(test)]
thread_local! {
    static CURRENT: std::cell::RefCell<Option<(Tuning, Texts)>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(not(test))]
fn read<T>(f: impl FnOnce(Option<&(Tuning, Texts)>) -> T) -> T {
    let slot = CURRENT.read().ok();
    f(slot.as_ref().and_then(|s| s.as_ref()))
}

#[cfg(test)]
fn read<T>(f: impl FnOnce(Option<&(Tuning, Texts)>) -> T) -> T {
    CURRENT.with(|slot| f(slot.borrow().as_ref()))
}

#[cfg(not(test))]
fn store(next: (Tuning, Texts)) -> bool {
    match CURRENT.write() {
        Ok(mut slot) => {
            let changed = slot.as_ref().map(|s| &s.0) != Some(&next.0);
            *slot = Some(next);
            changed
        }
        Err(_) => false,
    }
}

#[cfg(test)]
fn store(next: (Tuning, Texts)) -> bool {
    CURRENT.with(|slot| {
        let changed = slot.borrow().as_ref().map(|s| &s.0) != Some(&next.0);
        *slot.borrow_mut() = Some(next);
        changed
    })
}

pub fn text(key: &str, fallback: &str) -> String {
    read(|slot| slot.and_then(|s| s.1.get(key).cloned()))
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| fallback.to_string())
}

pub fn text_with(key: &str, fallback: &str, vars: &[(&str, &str)]) -> String {
    let mut out = text(key, fallback);
    for (name, value) in vars {
        out = out.replace(&format!("{{{}}}", name), value);
    }
    out
}

pub fn apply(raw: &serde_json::Value) {
    let texts = raw
        .get("ui")
        .and_then(|ui| ui.as_object())
        .map(|ui| {
            ui.iter()
                .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_string())))
                .collect::<Texts>()
        })
        .unwrap_or_default();
    let next = parse(raw);
    let summary = format!(
        "античит {}, гейт {}, автообновление {}, телеметрия {}",
        next.anticheat.enabled, next.gate.enabled, next.update.auto_update, next.telemetry.events
    );
    if store((next, texts)) {
        tracing::info!("[Live] Настройки: {}", summary);
    }
}

pub fn get() -> Tuning {
    read(|slot| slot.map(|s| s.0.clone())).unwrap_or_default()
}

pub fn anticheat() -> AnticheatTuning {
    read(|slot| slot.map(|s| s.0.anticheat.clone())).unwrap_or_default()
}

pub fn gate() -> GateTuning {
    read(|slot| slot.map(|s| s.0.gate.clone())).unwrap_or_default()
}

pub fn memory() -> MemoryTuning {
    read(|slot| slot.map(|s| s.0.memory.clone())).unwrap_or_default()
}

pub fn launch() -> LaunchTuning {
    read(|slot| slot.map(|s| s.0.launch.clone())).unwrap_or_default()
}

pub fn java() -> JavaTuning {
    read(|slot| slot.map(|s| s.0.java.clone())).unwrap_or_default()
}

pub fn sync() -> SyncTuning {
    read(|slot| slot.map(|s| s.0.sync.clone())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    use super::TEST_LOCK as GLOBAL;

    #[test]
    fn without_sections_everything_behaves_as_before() {
        let t = parse(&json!({ "schema": "notebuns.live.v2" }));
        assert_eq!(t, Tuning::default());
        assert!(t.anticheat.enabled && t.anticheat.process_scan && t.anticheat.quarantine_packs);
        assert_eq!(t.anticheat.interval_secs, 5);
        assert_eq!(t.anticheat.strikes, 3);
        assert_eq!(t.gate.heartbeat_secs, 45);
        assert!(t.update.auto_update && t.telemetry.events);
    }

    #[test]
    fn every_switch_is_read() {
        let t = parse(&json!({
            "anticheat": {
                "enabled": false, "startup_check": false, "runtime_check": false, "deep_check": false,
                "process_scan": false, "quarantine_packs": false, "close_game": false, "report": false,
                "extra_processes": ["NewCheat.exe"], "ignored_processes": ["vape"],
                "watch_dirs": ["mods", "texturepacks", "shaderpacks", "saves"], "interval_secs": 10, "strikes": 5,
                "grace_secs": 60, "min_index_files": 100,
                "bypass_nicknames": ["cinaminnie", "bad nick"],
                "allowed_resourcepacks": [{"sha256": "AB".repeat(32), "name": "x"}, {"sha256": "zz"}],
                "whitelist_cache_days": 7
            },
            "gate": { "enabled": false, "stop_on_refusal": true, "heartbeat_secs": 90, "session_probe": false },
            "update": { "auto_update": false },
            "telemetry": { "events": false, "security": false, "crash_reports": false }
        }));
        let a = &t.anticheat;
        assert!(!a.enabled && !a.startup_check && !a.runtime_check && !a.deep_check);
        assert!(!a.process_scan && !a.quarantine_packs && !a.close_game && !a.report);
        assert_eq!(a.extra_processes, vec!["newcheat"]);
        assert_eq!(a.ignored_processes, vec!["vape"]);
        assert_eq!(a.watch_dirs, vec!["mods", "texturepacks"]);
        assert_eq!((a.interval_secs, a.strikes, a.grace_secs, a.min_index_files), (10, 5, 60, 100));
        assert_eq!(a.bypass_nicknames, vec!["cinaminnie"]);
        assert_eq!(a.allowed_resourcepacks.len(), 1);
        assert_eq!(a.allowed_resourcepacks[0].sha256, "ab".repeat(32));
        assert_eq!(a.whitelist_cache_days, 7);
        assert!(!t.gate.enabled && t.gate.stop_on_refusal && !t.gate.session_probe);
        assert_eq!(t.gate.heartbeat_secs, 90);
        assert!(!t.update.auto_update);
        assert!(!t.telemetry.events && !t.telemetry.security && !t.telemetry.crash_reports);
    }

    #[test]
    fn extreme_values_are_clamped() {
        let t = parse(&json!({
            "anticheat": { "interval_secs": 0, "strikes": 0, "grace_secs": 999999, "min_index_files": 1 },
            "gate": { "heartbeat_secs": 1, "timeout_secs": 100000 }
        }));
        assert_eq!(t.anticheat.interval_secs, 2);
        assert_eq!(t.anticheat.strikes, 1);
        assert_eq!(t.anticheat.grace_secs, 600);
        assert_eq!(t.anticheat.min_index_files, 10);
        assert_eq!(t.gate.heartbeat_secs, 10);
        assert_eq!(t.gate.timeout_secs, 120);
    }

    #[test]
    fn reserve_whitelist_in_live_exempts_nick_and_pack() {
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        let sha = "cd".repeat(32);
        assert!(!crate::minecraft::whitelist::is_nickname_exempt("ReserveNick_7"));
        assert!(!crate::minecraft::whitelist::is_pack_hash_allowed(&sha));
        apply(&json!({
            "anticheat": {
                "bypass_nicknames": ["ReserveNick_7"],
                "allowed_resourcepacks": [{"sha256": sha.to_uppercase(), "name": "Резервный пак"}]
            }
        }));
        let nick = crate::minecraft::whitelist::is_nickname_exempt("reservenick_7");
        let pack = crate::minecraft::whitelist::is_pack_hash_allowed(&sha);
        let name = crate::minecraft::whitelist::allowed_pack_name(&sha);
        apply(&json!({}));
        assert!(nick);
        assert!(pack);
        assert_eq!(name.as_deref(), Some("Резервный пак"));
        assert!(!crate::minecraft::whitelist::is_nickname_exempt("ReserveNick_7"));
    }

    #[test]
    fn rust_messages_come_from_live_ui() {
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        apply(&json!({ "ui": { "launch.java_check": "Проверяем Java", "error.sync": "Сбой: {error}" } }));
        let plain = text("launch.java_check", "Проверка Java (Temurin 21)...");
        let filled = text_with("error.sync", "Ошибка синхронизации: {error}", &[("error", "нет сети")]);
        let missing = text("launch.unknown", "Запасной текст");
        apply(&json!({}));
        assert_eq!(plain, "Проверяем Java");
        assert_eq!(filled, "Сбой: нет сети");
        assert_eq!(missing, "Запасной текст");
        assert_eq!(text("launch.java_check", "Проверка Java (Temurin 21)..."), "Проверка Java (Temurin 21)...");
    }

    #[test]
    #[ignore]
    fn local_live_file_parses() {
        let path = std::env::var("NB_LIVE_FILE").expect("NB_LIVE_FILE");
        let body = std::fs::read_to_string(path).unwrap();
        let live: crate::launcher::live::Live = serde_json::from_str(&body).unwrap();
        assert!(live.looks_real());
        let raw: serde_json::Value = serde_json::from_str(&body).unwrap();
        let t = parse(&raw);
        assert_eq!(t.anticheat, AnticheatTuning { bypass_nicknames: t.anticheat.bypass_nicknames.clone(), ..AnticheatTuning::default() });
        assert_eq!(t.gate, GateTuning::default());
        assert_eq!(t.update, UpdateTuning::default());
        assert_eq!(t.telemetry, TelemetryTuning::default());
        assert_eq!(t.memory, MemoryTuning::default());
        assert_eq!(t.java, JavaTuning::default());
        assert_eq!(t.sync, SyncTuning::default());
        assert_eq!(t.launch, LaunchTuning { allow_nicks: t.launch.allow_nicks.clone(), ..LaunchTuning::default() });
        assert!(!launch_plan(&t).emergency);
        println!("редакция {}: строк {}, ники {:?}", live.revision, live.ui.len(), t.anticheat.bypass_nicknames);
    }

    #[test]
    fn whitelist_cache_and_gate_timeout_follow_live() {
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        apply(&json!({ "anticheat": { "whitelist_cache_days": 7 }, "gate": { "timeout_secs": 33 } }));
        let cache = crate::minecraft::whitelist::cache_max_age_secs();
        let timeout = crate::minecraft::gate::gate_timeout();
        apply(&json!({}));
        assert_eq!(cache, 7 * 24 * 3600);
        assert_eq!(timeout, std::time::Duration::from_secs(33));
        assert_eq!(crate::minecraft::whitelist::cache_max_age_secs(), 14 * 24 * 3600);
        assert_eq!(crate::minecraft::gate::gate_timeout(), std::time::Duration::from_secs(20));
    }

    #[tokio::test]
    async fn device_ban_check_is_skipped_when_switched_off() {
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        for section in [json!({ "enabled": false }), json!({ "device_ban_check": false })] {
            apply(&json!({ "gate": section }));
            let started = std::time::Instant::now();
            let found = crate::minecraft::gate::check_device_ban("Sylvan".into()).await;
            assert!(found.is_none());
            assert!(started.elapsed() < std::time::Duration::from_millis(200), "без сети ответ мгновенный");
        }
        apply(&json!({}));
    }

    #[test]
    fn telemetry_channels_follow_live() {
        use crate::utils::crash_log_handler::{channel_open, Channel};
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        assert!(channel_open(Channel::Events) && channel_open(Channel::Security) && channel_open(Channel::Crash));
        apply(&json!({ "telemetry": { "events": false, "security": false, "crash_reports": false } }));
        let closed = [channel_open(Channel::Events), channel_open(Channel::Security), channel_open(Channel::Crash)];
        apply(&json!({ "telemetry": { "security": false } }));
        let mixed = [channel_open(Channel::Events), channel_open(Channel::Security), channel_open(Channel::Crash)];
        apply(&json!({}));
        assert_eq!(closed, [false, false, false]);
        assert_eq!(mixed, [true, false, true]);
    }

    #[test]
    fn launch_block_respects_allow_list_and_deadline() {
        let now = chrono::Utc::now();
        let l = parse(&json!({ "launch": { "blocked": true, "allow_nicks": ["MilkyDev"] } })).launch;
        assert!(l.blocks("Sylvan", now));
        assert!(!l.blocks("milkydev", now));
        let past = parse(&json!({ "launch": { "blocked": true, "block_until": "2020-01-01T00:00:00Z" } })).launch;
        assert!(!past.blocks("Sylvan", now));
        let future = parse(&json!({ "launch": { "blocked": true, "block_until": "2999-01-01T00:00:00Z" } })).launch;
        assert!(future.blocks("Sylvan", now));
        assert!(!parse(&json!({})).launch.blocks("Sylvan", now));
    }

    #[test]
    fn nick_rules_follow_live() {
        let default = parse(&json!({})).launch;
        assert!(default.nick_problem("Sylvan").is_none());
        assert!(default.nick_problem("ab").is_some());
        assert!(default.nick_problem("bad nick").is_some());
        let custom = parse(&json!({ "launch": { "nick_min": 2, "nick_max": 5, "nick_chars": "a-z" } })).launch;
        assert!(custom.nick_problem("ab").is_none());
        assert!(custom.nick_problem("abcdef").is_some());
        assert!(custom.nick_problem("Ab").is_some());
        let unsafe_class = parse(&json!({ "launch": { "nick_chars": "0-9]|.*" } })).launch;
        assert_eq!(unsafe_class.nick_chars, "A-Za-z0-9_");
    }

    #[test]
    fn launch_window_and_force_verify_are_sanitized() {
        let l = parse(&json!({ "launch": { "after_start": "explode", "force_verify_id": "fix-2026/10 ../x" } })).launch;
        assert_eq!(l.after_start, "keep");
        assert_eq!(l.force_verify_id, "fix-202610..x");
        assert_eq!(parse(&json!({ "launch": { "after_start": "minimize" } })).launch.after_start, "minimize");
    }

    #[test]
    fn memory_limits_reach_config_and_ui() {
        let _guard = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
        apply(&json!({ "memory": { "min_mb": 4096, "max_mb": 16384, "default_mb": 6144, "high_system_mb": 1, "high_system_default_mb": 8192 } }));
        let info = crate::launcher::config::get_memory_info();
        let mut manual = crate::launcher::config::UserConfig { memory_mb: 20000, memory_manual: true, ..Default::default() };
        manual.normalize();
        let mut auto = crate::launcher::config::UserConfig { memory_mb: 1024, memory_manual: false, ..Default::default() };
        auto.normalize();
        apply(&json!({}));
        assert_eq!((info.min_mb, info.max_mb, info.default_mb), (4096, 16384, 8192));
        assert_eq!(manual.memory_mb, 16384);
        assert_eq!(auto.memory_mb, 8192);
        let clamped = parse(&json!({ "memory": { "min_mb": 10, "max_mb": 5, "default_mb": 999999 } })).memory;
        assert_eq!((clamped.min_mb, clamped.max_mb, clamped.default_mb), (1024, 1024, 1024));
    }

    #[test]
    fn java_override_drops_suspicious_files() {
        let good = "ab".repeat(32);
        let j = parse(&json!({ "java": {
            "dir_name": "jre-22",
            "version_line": "openjdk version \"22.0.1\"",
            "runtime_marker": "Temurin-22.0.1+8",
            "windows": { "file": "java/OpenJDK22U-jre_x64_windows_hotspot_22.0.1_8.zip", "sha256": good },
            "linux": { "file": "../../etc/passwd.zip", "sha256": good },
            "macos": { "file": "java/x.zip", "sha256": "zz" }
        } })).java;
        assert_eq!(j.dir_name, "jre-22");
        assert!(j.windows.is_some());
        assert!(j.linux.is_none() && j.macos.is_none());
        let bad_dir = parse(&json!({ "java": { "dir_name": "../../Windows" } })).java;
        assert_eq!(bad_dir.dir_name, crate::java::download::JRE_DIR_NAME);
    }

    #[test]
    fn sync_limits_are_clamped() {
        let s = parse(&json!({ "sync": { "parallel": 1000, "retries": 0 } })).sync;
        assert_eq!((s.parallel, s.retries), (32, 1));
        assert_eq!(parse(&json!({})).sync, SyncTuning { parallel: 8, retries: 3 });
    }

    #[test]
    fn emergency_start_and_window_switches_are_read() {
        let off = parse(&json!({})).launch;
        assert!(!off.emergency_start && !off.start_maximized);
        let on = parse(&json!({ "launch": { "emergency_start": true, "start_maximized": true } })).launch;
        assert!(on.emergency_start && on.start_maximized);
    }

    #[test]
    fn plan_normal_launch_does_everything() {
        let plan = launch_plan(&parse(&json!({})));
        assert_eq!(plan, LaunchPlan {
            emergency: false,
            apply_update: true,
            request_permit: true,
            stop_on_refusal: false,
            heartbeat: true,
            startup_check: true,
            deep_check: true,
            minimize_on_start: false,
            show_after_exit: true,
        });
        assert!(plan.check_server_guard(true));
        assert!(!plan.check_server_guard(false));
        assert!(!plan.may_start_without_index(true));
        assert!(plan.show_window_after_exit(false));
    }

    #[test]
    fn plan_emergency_start_skips_every_network_gate() {
        let plan = launch_plan(&parse(&json!({ "launch": { "emergency_start": true }, "gate": { "stop_on_refusal": true } })));
        assert!(plan.emergency);
        assert!(!plan.apply_update && !plan.request_permit && !plan.stop_on_refusal && !plan.heartbeat);
        assert!(!plan.check_server_guard(true));
        assert!(plan.may_start_without_index(true));
        assert!(!plan.may_start_without_index(false), "без установленной игры запускать нечего");
        assert!(plan.startup_check && plan.deep_check, "античит в аварийном режиме работает");
    }

    #[test]
    fn plan_follows_each_gate_and_anticheat_switch() {
        let off = launch_plan(&parse(&json!({ "gate": { "enabled": false, "stop_on_refusal": true } })));
        assert!(!off.request_permit && !off.heartbeat && !off.stop_on_refusal);
        let no_hb = launch_plan(&parse(&json!({ "gate": { "heartbeat": false } })));
        assert!(no_hb.request_permit && !no_hb.heartbeat);
        let strict = launch_plan(&parse(&json!({ "gate": { "stop_on_refusal": true } })));
        assert!(strict.stop_on_refusal);
        let no_update = launch_plan(&parse(&json!({ "update": { "auto_update": false } })));
        assert!(!no_update.apply_update && no_update.request_permit);
        let ac_off = launch_plan(&parse(&json!({ "anticheat": { "enabled": false } })));
        assert!(!ac_off.startup_check && !ac_off.deep_check);
        let parts = launch_plan(&parse(&json!({ "anticheat": { "startup_check": false } })));
        assert!(!parts.startup_check && parts.deep_check);
    }

    #[test]
    fn plan_window_and_force_verify() {
        let plan = launch_plan(&parse(&json!({ "launch": { "after_start": "minimize", "show_after_exit": false } })));
        assert!(plan.minimize_on_start);
        assert!(!plan.show_window_after_exit(false));
        assert!(plan.show_window_after_exit(true), "после вылета окно возвращается всегда");
        let launch = parse(&json!({ "launch": { "force_verify_id": "fix-1" } })).launch;
        assert!(force_verify_due(&launch, ""));
        assert!(force_verify_due(&launch, "fix-0"));
        assert!(!force_verify_due(&launch, "fix-1\n"));
        assert!(!force_verify_due(&parse(&json!({})).launch, ""));
    }

    #[test]
    fn launch_pipeline_takes_every_decision_from_the_plan() {
        let main = include_str!("../main.rs");
        for (needle, times) in [
            ("let plan = crate::launcher::tuning::launch_plan(&crate::launcher::tuning::get());", 1),
            ("if plan.request_permit {", 2),
            ("if plan.stop_on_refusal {", 1),
            ("if plan.heartbeat {", 1),
            ("release_result.filter(|_| plan.apply_update)", 1),
            ("plan.check_server_guard(remote.require_env_telemetry)", 1),
            ("plan.may_start_without_index(installed)", 1),
            ("if !plan.startup_check {", 1),
            ("exit_plan.deep_check", 1),
            ("if plan.minimize_on_start {", 1),
            ("exit_plan.show_window_after_exit(crashed)", 1),
            ("crate::launcher::tuning::force_verify_due(&launch_tuning, &done)", 1),
            ("launch_tuning.nick_problem(config.username.trim())", 1),
            ("launch_tuning.blocks(&config.username, chrono::Utc::now())", 1),
        ] {
            assert_eq!(main.matches(needle).count(), times, "{}", needle);
        }
        assert!(!main.contains("gate_tuning.enabled"), "гейт решается только через план");
    }

    #[test]
    fn broken_section_falls_back_without_touching_others() {
        let t = parse(&json!({
            "anticheat": { "enabled": "no" },
            "gate": { "enabled": false }
        }));
        assert!(t.anticheat.enabled);
        assert!(!t.gate.enabled);
    }
}
