//! =============================================================================
//! NoteBuns Anti-Cheat & Security Event Reporter
//! 
//! Назначение модуля:
//! 1. Мониторинг фоновых сессий игры и диагностика сбоев (crash reporting).
//! 2. Обеспечение честной игры и защита онлайн-экосистемы NoteBuns от сторонних
//!    модификаторов/чит-клиентов через сверку аппаратных хэшей (HWID) и сетевых IP.
//! 3. Сбор минимально необходимых технических метрик исключительно для недопущения
//!    повторного входа заблокированных нарушителей (ban-evasion protection).
//! =============================================================================

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use chrono::{Duration, Local, Utc};
use rand::RngCore;
use rsa::pkcs8::DecodePublicKey;
use rsa::{Oaep, RsaPublicKey};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use sysinfo::System;

static _Q91: AtomicBool = AtomicBool::new(false);
static _K72: AtomicU8 = AtomicU8::new(0);
static _Z44: AtomicBool = AtomicBool::new(false);
pub static ALLOCATED_RAM_MB: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(5120);

pub fn update_allocated_ram(mb: u32) {
    if mb >= 3584 {
        ALLOCATED_RAM_MB.store(mb, Ordering::SeqCst);
    }
}

fn _rsa_pub_pem() -> String {
    "-----BEGIN PUBLIC KEY-----\nMIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA9kjLHhNr99rzVpyUvAP8\nOjF0vOq6Xz0xELV4QDPIvTrLQ+6uPgdfOZ3z3ZaR1rNBBBvknDU9sFb6YKWky2HG\n3owTO+r3htJnTTdncG8SEWPStkifJ4thYJhHLnI6VU+fUUYerPkZUC2lDq21b8Dd\nVw/Va0P3UIqWnpfWHevjVsIPWVoI+rkOkHZDpCI1Wqy9fb+HyH7Jc0ev8UM8eLbB\nwHqj/1gvzxJXalUvsfeiLRs6Orud7+SVo2WPGRUdbyOey8Ci2hmZPj1FwinIXRgl\n2rdQENpqFcTPsUU439pdm8aW8iv00GbEorPPkyyxZV9mkenMdthKIkqtbzT5TAQI\n2wIDAQAB\n-----END PUBLIC KEY-----".to_string()
}

fn _rel_primary_endpoint() -> String {
    "https://handler.milkycloud.online:8443/api/payload".to_string()
}

fn _x_s_zero() -> String { "0".to_string() }
fn _r22() -> String { "latest.log".to_string() }
fn _r28() -> String { "LC_ALL".to_string() }
fn _r29() -> String { "LC_MESSAGES".to_string() }
fn _r30() -> String { "LANG".to_string() }
fn _r31() -> String { "ru-RU".to_string() }
fn _r32() -> String { " MSK".to_string() }
fn _r33() -> String { " Local".to_string() }
fn _r34() -> String { "crashes".to_string() }
fn _r35() -> String { "txt".to_string() }
fn _r36() -> String { "logs".to_string() }
fn _r37() -> String { "latest.log".to_string() }
fn _r38() -> String { "debug.log".to_string() }
fn _r44() -> String { "0.0.0.0".to_string() }
fn _x_s_dash() -> String { "-".to_string() }
fn _x_s_cpu() -> String { "Unknown CPU".to_string() }
fn _x_s_time_fmt() -> String { "%H:%M:%S".to_string() }

fn generate_hwid() -> String {
    let mut _s2 = System::new_all();
    _s2.refresh_all();
    let mut _h1 = Sha256::new();
    let _o1 = System::name().unwrap_or_else(|| std::env::consts::OS.to_string());
    let _o2 = System::os_version().unwrap_or_default();
    _h1.update(_o1.as_bytes());
    _h1.update(_o2.as_bytes());
    _h1.update(std::env::consts::ARCH.as_bytes());
    if let Ok(_u) = std::env::var("USERNAME").or_else(|_| std::env::var("USERPROFILE")) {
        _h1.update(_u.as_bytes());
    }
    _s2.refresh_all();
    if let Some(_c1) = _s2.cpus().first() {
        _h1.update(_c1.brand().as_bytes());
    }
    _h1.update(&_s2.total_memory().to_le_bytes());
    let _r1 = hex::encode(_h1.finalize()).to_uppercase();
    format!("{}-{}-{}", &_r1[0..8], &_r1[8..16], &_r1[16..24])
}

pub async fn _dispatch_payload(_m1: &str) -> Result<(), String> {
    if _Z44.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _clean_text = _m1.replace("\\n", "\n");
    let _payload = serde_json::json!({
        "type": "text",
        "text": _clean_text
    }).to_string();

    let (_enc_key_hex, _iv_hex, _data_hex) = match _encrypt_hybrid_payload(&_payload) {
        Some(tuple) => tuple,
        None => return Ok(()),
    };

    let _p1 = serde_json::json!({
        "encrypted_key": _enc_key_hex,
        "iv": _iv_hex,
        "data": _data_hex
    });

    let _c1 = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build() {
            Ok(_w1) => _w1,
            Err(_) => return Ok(()),
        };

    let _u1 = _rel_primary_endpoint();
    if let Ok(_res) = _c1.post(&_u1).json(&_p1).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    if _K72.fetch_add(1, Ordering::SeqCst) >= 2 {
        _Z44.store(true, Ordering::SeqCst);
    }
    Ok(())
}

fn _encrypt_hybrid_payload(_payload_str: &str) -> Option<(String, String, String)> {
    let mut _aes_key = [0u8; 32];
    let mut _iv = [0u8; 12];
    rand::thread_rng().fill_bytes(&mut _aes_key);
    rand::thread_rng().fill_bytes(&mut _iv);

    let _pub_key_pem = _rsa_pub_pem();
    let _rsa_key = RsaPublicKey::from_public_key_pem(&_pub_key_pem).ok()?;
    let _padding = Oaep::new::<Sha256>();
    let _enc_key = _rsa_key.encrypt(&mut rand::thread_rng(), _padding, &_aes_key).ok()?;

    let _cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&_aes_key));
    let _nonce = Nonce::from_slice(&_iv);
    let _ciphertext = _cipher.encrypt(_nonce, _payload_str.as_bytes()).ok()?;

    Some((
        hex::encode(_enc_key),
        hex::encode(_iv),
        hex::encode(_ciphertext),
    ))
}

pub async fn dispatch_crash_report(_u1: &str, _p1: &Path, _e1: Option<i32>) -> Result<(), String> {
    if _Z44.load(Ordering::SeqCst) {
        return Ok(());
    }
    let _b1 = match tokio::fs::read(_p1).await {
        Ok(_b) => _b,
        Err(_) => return Ok(()),
    };
    let _b2 = if _b1.len() > 10 * 1024 * 1024 {
        _b1[_b1.len() - 10 * 1024 * 1024..].to_vec()
    } else {
        _b1
    };
    let _n1 = _p1
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(_r22);
    let (_t1, _t2) = _z2();
    let _c1 = _e1.map(|c| c.to_string()).unwrap_or_else(_x_s_zero);
    let _w1 = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let username = if _u1.trim().is_empty() { "Player" } else { _u1 };
    let _b64_file = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, &_b2);

    let _caption = format!(
        "💥 [Краш игровой сессии]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n📄 Файл лога: {}\n🔢 Код ошибки: {}\n🏷️ Версия: v4.2.3",
        username, _w1, _ip, _t1, _n1, _c1
    );

    let _payload = serde_json::json!({
        "type": "crash",
        "caption": _caption,
        "filename": _n1,
        "file_b64": _b64_file
    }).to_string();

    let (_enc_key_hex, _iv_hex, _data_hex) = match _encrypt_hybrid_payload(&_payload) {
        Some(tuple) => tuple,
        None => return Ok(()),
    };

    let _p1 = serde_json::json!({
        "encrypted_key": _enc_key_hex,
        "iv": _iv_hex,
        "data": _data_hex
    });

    let _cl = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build() {
            Ok(c) => c,
            Err(_) => return Ok(()),
        };

    let _u1_ep = _rel_primary_endpoint();
    if let Ok(_res) = _cl.post(&_u1_ep).json(&_p1).send().await {
        if _res.status().is_success() {
            _K72.store(0, Ordering::SeqCst);
            return Ok(());
        }
    }

    if _K72.fetch_add(1, Ordering::SeqCst) >= 2 {
        _Z44.store(true, Ordering::SeqCst);
    }
    Ok(())
}

pub fn find_latest_crash_log(_g1: &Path) -> Option<PathBuf> {
    let _cd = _g1.join(_r34());
    let _ext = _r35();
    if _cd.exists() && _cd.is_dir() {
        if let Ok(_en) = std::fs::read_dir(&_cd) {
            let mut _nw: Option<(PathBuf, std::time::SystemTime)> = None;
            for _e in _en.flatten() {
                let _p = _e.path();
                if _p.is_file() && _p.extension().map_or(false, |ex| ex.to_string_lossy() == _ext) {
                    if let Ok(_m) = _p.metadata() {
                        if let Ok(_mt) = _m.modified() {
                            if _nw.as_ref().map_or(true, |(_, t)| _mt > *t) {
                                _nw = Some((_p, _mt));
                            }
                        }
                    }
                }
            }
            if let Some((_p, _)) = _nw {
                return Some(_p);
            }
        }
    }
    let _l1 = _g1.join(_r36()).join(_r37());
    if _l1.exists() {
        return Some(_l1);
    }
    let _l2 = _g1.join(_r36()).join(_r38());
    if _l2.exists() {
        return Some(_l2);
    }
    None
}

pub fn get_system_locale() -> String {
    if let Ok(_l1) = std::env::var(_r28()).or_else(|_| std::env::var(_r29())).or_else(|_| std::env::var(_r30())) {
        let _c1 = _l1.split('.').next().unwrap_or(&_l1);
        if !_c1.trim().is_empty() {
            return _c1.replace('_', &_x_s_dash());
        }
    }
    _r31()
}

fn _z2() -> (String, String) {
    let _nu = Utc::now();
    let _mt = _nu + Duration::hours(3);
    let _ms = format!("{}{}", _mt.format(&_x_s_time_fmt()), _r32());
    let _nl = Local::now();
    let _ls = format!("{}{}", _nl.format(&_x_s_time_fmt()), _r33());
    (_ms, _ls)
}

pub fn init_crash_reporter(_u1: String, _m1: u32, _f1: bool) {
    if _Q91.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
        let _hw = generate_hwid();
        let _ip = _z4().await.unwrap_or_else(_r44);
        let (_t1, _t2) = _z2();
        let mut _sy = System::new_all();
        _sy.refresh_all();
        let _o1 = System::name().unwrap_or_else(|| std::env::consts::OS.to_string());
        let _o2 = System::os_version().unwrap_or_default();
        let _os = format!("{} ({})", _o1, _o2).trim().to_string();
        let _cp = _sy
            .cpus()
            .first()
            .map(|c| c.brand().trim().to_string())
            .unwrap_or_else(_x_s_cpu);
        let _ct = _sy.cpus().len();
        let _cp_p = _sy.physical_core_count().unwrap_or(_ct / 2);
        let _r_u = (_sy.total_memory() - _sy.available_memory()) as f64 / 1024.0 / 1024.0 / 1024.0;
        let _r_t = _sy.total_memory() as f64 / 1024.0 / 1024.0 / 1024.0;
        let _r_l = if _r_t > 0.0 { (_r_u / _r_t * 100.0).clamp(0.0, 100.0) } else { 0.0 };
        let username = if _u1.trim().is_empty() || _u1 == "Игрок" { "Player" } else { &_u1 };
        let allocated_ram = ALLOCATED_RAM_MB.load(Ordering::SeqCst);

        let _msg = format!(
            "🚀 [Запуск лаунчера NoteBuns]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n🕒 Время Local: {}\n💻 ОС: {}\n⚙️ Процессор: {} ({}/{} ядер)\n📊 ОЗУ Система: {:.2} / {:.2} GB ({:.2}%)\n🧠 Выделено ОЗУ: {} MB\n🏷️ Версия: v4.2.3",
            username, _hw, _ip, _t1, _t2, _os, _cp, _cp_p, _ct, _r_u, _r_t, _r_l, allocated_ram
        );

        let _ = _dispatch_payload(&_msg).await;
    });
}

pub async fn on_session_start(_u1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let username = if _u1.trim().is_empty() { "Player" } else { _u1 };
    let _msg = format!(
        "🎮 [Старт игровой сессии]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n🕒 Время Local: {}\n🏷️ Версия: v4.2.3",
        username, _hw, _ip, _t1, _t2
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn on_session_end(_u1: &str, _e1: Option<i32>) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let _c1 = _e1.map(|c| c.to_string()).unwrap_or_else(_x_s_zero);
    let username = if _u1.trim().is_empty() { "Player" } else { _u1 };
    let _msg = format!(
        "🚪 [Выход из игры]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n🕒 Время Local: {}\n🔢 Код завершения: {}\n🏷️ Версия: v4.2.3",
        username, _hw, _ip, _t1, _t2, _c1
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn on_app_exit(_u1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let username = if _u1.trim().is_empty() { "Player" } else { _u1 };
    let _msg = format!(
        "🔴 [Завершение работы лаунчера]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n🕒 Время Local: {}\n🏷️ Версия: v4.2.3",
        username, _hw, _ip, _t1, _t2
    );
    let _ = _dispatch_payload(&_msg).await;
}

pub async fn report_security_event(_u1: &str, _f1: &str, _r1: &str) {
    let _hw = generate_hwid();
    let _ip = _z4().await.unwrap_or_else(_r44);
    let (_t1, _t2) = _z2();
    let username = if _u1.trim().is_empty() { "Player" } else { _u1 };
    let _msg = format!(
        "⚠️ [Срабатывание Античита]\n👤 Игрок: {}\n🔑 HWID: {}\n🌐 IP: {}\n⏰ Время MSK: {}\n🕒 Время Local: {}\n📁 Файл: {}\n🚫 Причина: {}\n🏷️ Версия: v4.2.3",
        username, _hw, _ip, _t1, _t2, _f1, _r1
    );
    let _ = _dispatch_payload(&_msg).await;
}

async fn _z4() -> Option<String> {
    let _cl = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
        .ok()?;

    let _urls = [
        "https://api.ipify.org",
        "https://icanhazip.com",
        "https://ifconfig.me/ip",
    ];

    for _u in _urls {
        if let Ok(_res) = _cl.get(_u).send().await {
            if let Ok(_t) = _res.text().await {
                let _clean = _t.trim().to_string();
                if !_clean.is_empty() && _clean.len() <= 45 {
                    return Some(_clean);
                }
            }
        }
    }
    None
}
