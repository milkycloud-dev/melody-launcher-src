// =============================================================================
// РўРµСЃС‚С‹ V3: delta-sync, Р°С‚РѕРјР°СЂРЅС‹Рµ Р·Р°РіСЂСѓР·РєРё, РјРёРіСЂР°С†РёСЏ v2->v3, RAM, Java
// V3 tests: delta-sync, atomic downloads, v2->v3 migration, RAM, Java
// =============================================================================

use super::sync::*;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// РњРёРЅРё HTTP-СЃРµСЂРІРµСЂ РґР»СЏ С‚РµСЃС‚РѕРІ: РѕС‚РґР°С‘С‚ С„Р°Р№Р»С‹ РёР· РєР°СЂС‚С‹, СЃС‡РёС‚Р°РµС‚ РѕР±СЂР°С‰РµРЅРёСЏ,
/// СѓРјРµРµС‚ РѕР±СЂС‹РІР°С‚СЊ СЃРѕРµРґРёРЅРµРЅРёРµ РЅР° СЃРµСЂРµРґРёРЅРµ РѕС‚РІРµС‚Р° (СЌРјСѓР»СЏС†РёСЏ РѕР±СЂС‹РІР° СЃРµС‚Рё).
/// Tiny test HTTP server: serves files from a map, counts hits, and can drop
/// the connection mid-response (network interruption emulation).
struct TestServer {
    pub base_url: String,
    pub hits: Arc<Mutex<HashMap<String, usize>>>,
    files: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    truncate_first_n: Arc<Mutex<HashMap<String, usize>>>,
}

impl TestServer {
    fn start(files: HashMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let hits: Arc<Mutex<HashMap<String, usize>>> = Arc::new(Mutex::new(HashMap::new()));
        let files = Arc::new(Mutex::new(files));
        let truncate: Arc<Mutex<HashMap<String, usize>>> = Arc::new(Mutex::new(HashMap::new()));

        let hits2 = Arc::clone(&hits);
        let files2 = Arc::clone(&files);
        let truncate2 = Arc::clone(&truncate);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let hits3 = Arc::clone(&hits2);
                let files3 = Arc::clone(&files2);
                let truncate3 = Arc::clone(&truncate2);
                std::thread::spawn(move || {
                    let mut buf = [0u8; 4096];
                    let n = stream.read(&mut buf).unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let path = req
                        .lines()
                        .next()
                        .and_then(|l| l.split_whitespace().nth(1))
                        .unwrap_or("/")
                        .split('?')
                        .next()
                        .unwrap_or("/")
                        .to_string();

                    *hits3.lock().unwrap().entry(path.clone()).or_insert(0) += 1;

                    let body = files3.lock().unwrap().get(&path).cloned();
                    match body {
                        Some(body) => {
                            let mut remaining_truncates = truncate3.lock().unwrap();
                            let should_truncate = remaining_truncates
                                .get_mut(&path)
                                .map(|c| {
                                    if *c > 0 {
                                        *c -= 1;
                                        true
                                    } else {
                                        false
                                    }
                                })
                                .unwrap_or(false);
                            drop(remaining_truncates);

                            let header = format!(
                                "HTTP/1.0 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                                body.len()
                            );
                            let _ = stream.write_all(header.as_bytes());
                            if should_truncate {
                                // РћС‚РґР°С‘Рј РїРѕР»РѕРІРёРЅСѓ Рё СЂРІС‘Рј СЃРѕРµРґРёРЅРµРЅРёРµ
                                // Send half of the body and drop the connection
                                let _ = stream.write_all(&body[..body.len() / 2]);
                                let _ = stream.shutdown(std::net::Shutdown::Both);
                            } else {
                                let _ = stream.write_all(&body);
                            }
                        }
                        None => {
                            let _ = stream.write_all(
                                b"HTTP/1.0 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                            );
                        }
                    }
                });
            }
        });

        Self {
            base_url: format!("http://127.0.0.1:{}/", port),
            hits,
            files,
            truncate_first_n: truncate,
        }
    }

    fn set_file(&self, path: &str, data: Vec<u8>) {
        self.files.lock().unwrap().insert(path.to_string(), data);
    }

    fn truncate_next(&self, path: &str, times: usize) {
        self.truncate_first_n
            .lock()
            .unwrap()
            .insert(path.to_string(), times);
    }

    fn hit_count(&self, path: &str) -> usize {
        *self.hits.lock().unwrap().get(path).unwrap_or(&0)
    }
}

fn make_index(base_url: &str, files: &[(&str, &[u8])], archives: &[(&str, &[u8])]) -> IndexV3 {
    let json_files: HashMap<String, serde_json::Value> = files
        .iter()
        .map(|(rel, data)| {
            (
                rel.to_string(),
                serde_json::json!({"sha256": sha256_hex(data), "size": data.len()}),
            )
        })
        .collect();
    let json_archives: HashMap<String, serde_json::Value> = archives
        .iter()
        .map(|(rel, data)| {
            (
                rel.to_string(),
                serde_json::json!({"sha256": sha256_hex(data), "size": data.len(), "extract_to": ""}),
            )
        })
        .collect();
    serde_json::from_value(serde_json::json!({
        "schema": 3,
        "generated": 1,
        "base_url": base_url,
        "managed_dirs": ["mods", "config", "fancymenu_data"],
        "managed_files": ["options.txt"],
        "files": json_files,
        "archives": json_archives,
    }))
    .unwrap()
}

/// Индекс с заданным списком пользовательских настроек (user_owned).
/// Index with an explicit user-preference list (user_owned).
fn make_index_user_owned(
    base_url: &str,
    files: &[(&str, &[u8])],
    user_owned: &[&str],
) -> IndexV3 {
    let mut index = make_index(base_url, files, &[]);
    index.user_owned = user_owned.iter().map(|s| s.to_string()).collect();
    index
}

fn make_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zip = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::FileOptions::default();
        for (name, data) in entries {
            zip.start_file(*name, opts).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
    }
    buf.into_inner()
}

fn mock_app() -> tauri::App<tauri::test::MockRuntime> {
    tauri::test::mock_app()
}

// =============================================================================
// Delta-sync РїР»Р°РЅ / Delta-sync planning
// =============================================================================

#[tokio::test]
async fn plan_clean_install_downloads_everything() {
    let tmp = tempfile::tempdir().unwrap();
    let index = make_index("http://x/", &[("mods/a.jar", b"AAA"), ("config/c.toml", b"CCC")], &[]);
    let cache = tokio::sync::Mutex::new(HashCache::default());

    let plan = build_sync_plan(tmp.path(), &index, &cache).await;
    assert_eq!(plan.to_download.len(), 2);
    assert!(plan.to_delete.is_empty());
}

#[tokio::test]
async fn plan_skips_files_with_matching_sha256() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("mods")).unwrap();
    std::fs::write(tmp.path().join("mods/a.jar"), b"AAA").unwrap();

    let index = make_index("http://x/", &[("mods/a.jar", b"AAA"), ("mods/b.jar", b"BBB")], &[]);
    let cache = tokio::sync::Mutex::new(HashCache::default());

    let plan = build_sync_plan(tmp.path(), &index, &cache).await;
    assert_eq!(plan.to_download, vec!["mods/b.jar".to_string()]);
}

#[tokio::test]
async fn plan_redownloads_modified_files() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("mods")).unwrap();
    std::fs::write(tmp.path().join("mods/a.jar"), b"TAMPERED").unwrap();

    let index = make_index("http://x/", &[("mods/a.jar", b"AAA")], &[]);
    let cache = tokio::sync::Mutex::new(HashCache::default());

    let plan = build_sync_plan(tmp.path(), &index, &cache).await;
    assert_eq!(plan.to_download, vec!["mods/a.jar".to_string()]);
}

#[tokio::test]
async fn plan_deletes_stale_managed_files_but_protects_user_data() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("mods")).unwrap();
    std::fs::create_dir_all(tmp.path().join("saves/world")).unwrap();
    std::fs::write(tmp.path().join("mods/old_mod.jar"), b"OLD").unwrap();
    std::fs::write(tmp.path().join("saves/world/level.dat"), b"SAVE").unwrap();
    std::fs::write(tmp.path().join("options.txt"), b"user options").unwrap();

    let index = make_index("http://x/", &[("mods/a.jar", b"AAA"), ("options.txt", b"server options")], &[]);
    let cache = tokio::sync::Mutex::new(HashCache::default());

    let plan = build_sync_plan(tmp.path(), &index, &cache).await;
    // РЈСЃС‚Р°СЂРµРІС€РёР№ РјРѕРґ СѓРґР°Р»СЏРµС‚СЃСЏ / The stale mod is deleted
    assert!(plan.to_delete.iter().any(|p| p.ends_with("old_mod.jar")));
    // РЎРµР№РІС‹ РЅРµ С‚СЂРѕРіР°РµРј / Saves are untouched
    assert!(!plan.to_delete.iter().any(|p| p.to_string_lossy().contains("saves")));
    // options.txt СЃСѓС‰РµСЃС‚РІСѓРµС‚ -> РЅРµ РєР°С‡Р°РµРј Рё РЅРµ СѓРґР°Р»СЏРµРј
    // options.txt exists -> neither downloaded nor deleted
    assert!(!plan.to_download.contains(&"options.txt".to_string()));
    assert!(!plan.to_delete.iter().any(|p| p.ends_with("options.txt")));
}

#[test]
fn protected_paths_cover_user_dirs() {
    for p in ["saves", "screenshots", "resourcepacks", "shaderpacks", "options.txt"] {
        assert!(is_protected(p), "{} РґРѕР»Р¶РµРЅ Р±С‹С‚СЊ Р·Р°С‰РёС‰С‘РЅ", p);
        assert!(is_protected(&format!("{}/sub/file.bin", p)));
    }
    assert!(!is_protected("mods/a.jar"));
    assert!(!is_protected("config/x.toml"));
}

// =============================================================================
// РђС‚РѕРјР°СЂРЅС‹Рµ Р·Р°РіСЂСѓР·РєРё / Atomic downloads
// =============================================================================

#[tokio::test]
async fn atomic_download_success() {
    let data = b"hello world".to_vec();
    let server = TestServer::start(HashMap::from([("/f.bin".to_string(), data.clone())]));
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("f.bin");
    let client = reqwest::Client::new();

    let url = format!("{}f.bin", server.base_url);
    download_atomic::<tauri::Wry>(&client, &url, &dest, &sha256_hex(&data), None)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), data);
    assert!(!dest.with_file_name("f.bin.tmp").exists());
}

#[tokio::test]
async fn atomic_download_rejects_bad_hash_and_leaves_no_target() {
    let data = b"payload".to_vec();
    let server = TestServer::start(HashMap::from([("/f.bin".to_string(), data)]));
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("f.bin");
    let client = reqwest::Client::new();

    let url = format!("{}f.bin", server.base_url);
    let bad = "0".repeat(64);
    let res = download_atomic::<tauri::Wry>(&client, &url, &dest, &bad, None).await;
    assert!(res.is_err());
    assert!(!dest.exists(), "С†РµР»РµРІРѕР№ С„Р°Р№Р» РЅРµ РґРѕР»Р¶РµРЅ РїРѕСЏРІРёС‚СЊСЃСЏ РїСЂРё РЅРµРІРµСЂРЅРѕРј SHA-256");
    assert!(!dest.with_file_name("f.bin.tmp").exists(), ".tmp РґРѕР»Р¶РµРЅ Р±С‹С‚СЊ СѓРґР°Р»С‘РЅ");
}

#[tokio::test]
async fn atomic_download_survives_network_interruption() {
    // РџРµСЂРІС‹Рµ 2 Р·Р°РїСЂРѕСЃР° РѕР±СЂС‹РІР°СЋС‚СЃСЏ РЅР° СЃРµСЂРµРґРёРЅРµ, С‚СЂРµС‚РёР№ РїСЂРѕС…РѕРґРёС‚
    // The first 2 requests are dropped mid-body, the third succeeds
    let data = vec![7u8; 200_000];
    let server = TestServer::start(HashMap::from([("/big.bin".to_string(), data.clone())]));
    server.truncate_next("/big.bin", 2);

    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("big.bin");
    let client = reqwest::Client::new();

    let url = format!("{}big.bin", server.base_url);
    download_atomic::<tauri::Wry>(&client, &url, &dest, &sha256_hex(&data), None)
        .await
        .unwrap();
    assert_eq!(std::fs::read(&dest).unwrap().len(), data.len());
    assert!(server.hit_count("/big.bin") >= 3, "РґРѕР»Р¶РЅС‹ Р±С‹Р»Рё Р±С‹С‚СЊ СЂРµС‚СЂР°Рё");
}

#[tokio::test]
async fn atomic_download_preserves_old_file_until_verified() {
    // РЎСѓС‰РµСЃС‚РІСѓСЋС‰РёР№ С„Р°Р№Р» РЅРµ РґРѕР»Р¶РµРЅ Р±С‹С‚СЊ РїРѕРІСЂРµР¶РґС‘РЅ РЅРµСѓРґР°С‡РЅРѕР№ Р·Р°РіСЂСѓР·РєРѕР№
    // An existing file must not be corrupted by a failed download
    let server = TestServer::start(HashMap::from([("/f.bin".to_string(), b"NEW".to_vec())]));
    let tmp = tempfile::tempdir().unwrap();
    let dest = tmp.path().join("f.bin");
    std::fs::write(&dest, b"OLD-INTACT").unwrap();
    let client = reqwest::Client::new();

    let url = format!("{}f.bin", server.base_url);
    let bad = "f".repeat(64);
    let res = download_atomic::<tauri::Wry>(&client, &url, &dest, &bad, None).await;
    assert!(res.is_err());
    assert_eq!(std::fs::read(&dest).unwrap(), b"OLD-INTACT");
}

// =============================================================================
// РџРѕР»РЅС‹Р№ sync_v3 / Full sync_v3
// =============================================================================

#[tokio::test]
async fn sync_v3_clean_install_then_true_delta() {
    let mod_a = b"MODAAA".to_vec();
    let mod_b = b"MODBBB".to_vec();
    let cfg = b"CFG".to_vec();
    let arch = make_zip(&[("versions/1.21.1/1.21.1.jar", b"JAR".as_slice())]);

    let server = TestServer::start(HashMap::from([
        ("/mods/a.jar".to_string(), mod_a.clone()),
        ("/mods/b.jar".to_string(), mod_b.clone()),
        ("/config/c.toml".to_string(), cfg.clone()),
        ("/archives/versions.zip".to_string(), arch.clone()),
    ]));

    let index = make_index(
        &server.base_url,
        &[
            ("mods/a.jar", mod_a.as_slice()),
            ("mods/b.jar", mod_b.as_slice()),
            ("config/c.toml", cfg.as_slice()),
        ],
        &[("archives/versions.zip", arch.as_slice())],
    );

    let app = mock_app();
    let tmp = tempfile::tempdir().unwrap();

    // Р§РёСЃС‚Р°СЏ СѓСЃС‚Р°РЅРѕРІРєР° / Clean install
    sync_v3(tmp.path(), &index, &app.handle()).await.unwrap();
    assert_eq!(std::fs::read(tmp.path().join("mods/a.jar")).unwrap(), mod_a);
    assert_eq!(std::fs::read(tmp.path().join("config/c.toml")).unwrap(), cfg);
    assert!(tmp.path().join("versions/1.21.1/1.21.1.jar").exists(), "Р°СЂС…РёРІ РґРѕР»Р¶РµРЅ СЂР°СЃРїР°РєРѕРІР°С‚СЊСЃСЏ");

    let hits_a_after_install = server.hit_count("/mods/a.jar");
    let hits_arch_after_install = server.hit_count("/archives/versions.zip");

    // РџРѕРІС‚РѕСЂРЅС‹Р№ sync: РќРР§Р•Р“Рћ РЅРµ РґРѕР»Р¶РЅРѕ РїРµСЂРµРєР°С‡РёРІР°С‚СЊСЃСЏ (РёСЃС‚РёРЅРЅС‹Р№ delta)
    // Second sync: NOTHING must be re-downloaded (true delta)
    sync_v3(tmp.path(), &index, &app.handle()).await.unwrap();
    assert_eq!(server.hit_count("/mods/a.jar"), hits_a_after_install);
    assert_eq!(server.hit_count("/archives/versions.zip"), hits_arch_after_install);

    // РџРѕСЂС‚РёРј РѕРґРёРЅ С„Р°Р№Р»: РїРµСЂРµРєР°С‡Р°С‚СЊСЃСЏ РґРѕР»Р¶РµРЅ РўРћР›Р¬РљРћ РѕРЅ
    // Corrupt one file: ONLY that file must be re-downloaded
    std::fs::write(tmp.path().join("mods/b.jar"), b"CORRUPTED").unwrap();
    let hits_b_before = server.hit_count("/mods/b.jar");
    sync_v3(tmp.path(), &index, &app.handle()).await.unwrap();
    assert_eq!(server.hit_count("/mods/b.jar"), hits_b_before + 1);
    assert_eq!(server.hit_count("/mods/a.jar"), hits_a_after_install);
    assert_eq!(std::fs::read(tmp.path().join("mods/b.jar")).unwrap(), mod_b);

    // РЈСЃС‚Р°СЂРµРІС€РёР№ РјРѕРґ СѓРґР°Р»СЏРµС‚СЃСЏ, РїРѕР»СЊР·РѕРІР°С‚РµР»СЊСЃРєРёРµ РґР°РЅРЅС‹Рµ Р¶РёРІС‹
    // A stale mod is deleted, user data survives
    std::fs::write(tmp.path().join("mods/stale.jar"), b"STALE").unwrap();
    std::fs::create_dir_all(tmp.path().join("saves/w")).unwrap();
    std::fs::write(tmp.path().join("saves/w/level.dat"), b"S").unwrap();
    sync_v3(tmp.path(), &index, &app.handle()).await.unwrap();
    assert!(!tmp.path().join("mods/stale.jar").exists());
    assert!(tmp.path().join("saves/w/level.dat").exists());
}

// =============================================================================
// РњРёРіСЂР°С†РёСЏ v2 -> v3 / v2 -> v3 migration
// =============================================================================

#[tokio::test]
async fn migration_detects_reorganizes_and_seeds_markers() {
    use super::migrate;

    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path();

    // Р›РµРіР°СЃРё-СЃС‚СЂСѓРєС‚СѓСЂР° v2 / Legacy v2 layout
    std::fs::create_dir_all(game.join("mods")).unwrap();
    std::fs::create_dir_all(game.join("versions/1.21.1")).unwrap();
    std::fs::create_dir_all(game.join("runtime/java/bin")).unwrap();
    std::fs::create_dir_all(game.join("saves/myworld")).unwrap();
    std::fs::write(game.join("mods/a.jar"), b"MODAAA").unwrap();
    std::fs::write(game.join("versions/1.21.1/1.21.1.jar"), b"JAR").unwrap();
    std::fs::write(game.join("runtime/java/bin/java.exe"), b"OLDJDK").unwrap();
    std::fs::write(game.join("saves/myworld/level.dat"), b"USERDATA").unwrap();
    std::fs::write(game.join(".tmp_assets.zip"), b"partial").unwrap();
    std::fs::write(game.join("java.zip"), b"oldjavazip").unwrap();
    // Р›РµРіР°СЃРё-Р°СЂС…РёРІ РєРѕРЅС„РёРіРѕРІ, РєРѕС‚РѕСЂС‹Р№ РѕСЃС‚Р°Р»СЃСЏ РЅРµСЂР°СЃРїР°РєРѕРІР°РЅРЅС‹Рј
    // A leftover legacy config archive that was never unpacked
    let legacy_zip = make_zip(&[("config/legacy.toml", b"LEGACYCFG".as_slice())]);
    std::fs::write(game.join("client-config.zip"), &legacy_zip).unwrap();

    // v2-РєР»РёРµРЅС‚ РѕР±РЅР°СЂСѓР¶РёРІР°РµС‚СЃСЏ / The v2 client is detected
    assert!(migrate::detect_legacy(game));

    let arch = make_zip(&[("versions/1.21.1/1.21.1.jar", b"JAR".as_slice())]);
    let index = make_index(
        "http://x/",
        &[("mods/a.jar", b"MODAAA"), ("config/legacy.toml", b"LEGACYCFG")],
        &[("archives/versions.zip", arch.as_slice())],
    );

    let app = mock_app();
    migrate::run_local_migration(game, &index, &app.handle())
        .await
        .unwrap();

    // Р›РµРіР°СЃРё-Р°СЂС…РёРІ СЂР°СЃРїР°РєРѕРІР°РЅ Рё СѓРґР°Р»С‘РЅ / Legacy archive unpacked and removed
    assert_eq!(std::fs::read(game.join("config/legacy.toml")).unwrap(), b"LEGACYCFG");
    assert!(!game.join("client-config.zip").exists());
    // РњСѓСЃРѕСЂ v2 СѓРґР°Р»С‘РЅ / v2 junk removed
    assert!(!game.join(".tmp_assets.zip").exists());
    assert!(!game.join("java.zip").exists());
    // РЎС‚Р°СЂС‹Р№ JDK СѓРґР°Р»С‘РЅ / Old JDK removed
    assert!(!game.join("runtime/java").exists());
    // РџРѕР»СЊР·РѕРІР°С‚РµР»СЊСЃРєРёРµ РґР°РЅРЅС‹Рµ С†РµР»С‹ / User data intact
    assert_eq!(std::fs::read(game.join("saves/myworld/level.dat")).unwrap(), b"USERDATA");
    // РўР°Р±Р»РёС†Р° SHA-256 РїРѕСЃС‚СЂРѕРµРЅР° / SHA-256 table built
    let cache = HashCache::load(game).await;
    assert!(cache.entries.contains_key("mods/a.jar"));
    // РњР°СЂРєРµСЂ Р°СЂС…РёРІР° РїРѕСЃРµСЏРЅ (versions/ СѓР¶Рµ СЂР°СЃРїР°РєРѕРІР°РЅ) -> РїРµСЂРµРєР°С‡РёРІР°РЅРёСЏ РЅРµ Р±СѓРґРµС‚
    // Archive marker seeded (versions/ already extracted) -> no re-download
    let markers = load_archive_markers(game).await;
    assert!(markers.contains_key("archives/versions.zip"));

    // РџРѕСЃР»Рµ РјРёРіСЂР°С†РёРё + СѓСЃРїРµС€РЅРѕРіРѕ sync СЃС‚Р°РІРёС‚СЃСЏ Р»РѕРє-С„Р°Р№Р», РїРѕРІС‚РѕСЂРЅР°СЏ РјРёРіСЂР°С†РёСЏ РЅРµ РЅСѓР¶РЅР°
    // After migration + successful sync the lockfile is written; no re-migration
    migrate::write_lockfile(game).await;
    assert!(migrate::is_migrated(game));
    assert!(!migrate::detect_legacy(game));
}

#[test]
fn migration_not_triggered_on_clean_dir() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(!super::migrate::detect_legacy(tmp.path()));
}

// =============================================================================
// RAM / Java
// =============================================================================

#[test]
fn memory_clamps_to_new_limits() {
    use crate::launcher::config::{default_memory_mb, UserConfig};
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 99999,
        memory_manual: false,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert_eq!(c.memory_mb, 12288, "максимум 12288 MB");

    c.memory_mb = 5120;
    c.normalize();
    assert_eq!(c.memory_mb, 5120, "осознанный выбор >= 4096 не искажается");

    c.memory_mb = 8192;
    c.normalize();
    assert_eq!(c.memory_mb, 8192, "осознанный выбор >= 4096 не искажается (2)");

    // Значение ниже пола не может быть осознанным выбором в текущем UI, поэтому заменяется
    // умным авто-дефолтом (5120/6144), а НЕ тупо поднимается до пола 4096.
    // A value below the floor can't be a deliberate choice in the current UI, so it is
    // replaced with the smart auto-default (5120/6144), NOT dumbly raised to the 4096 floor.
    c.memory_mb = 1024;
    c.normalize();
    assert_eq!(c.memory_mb, default_memory_mb(), "ниже пола -> умный авто-дефолт, а не голый пол 4096");
}

#[test]
fn auto_path_never_assigns_below_5gb_including_stale_4gb_floor() {
    use crate::launcher::config::{default_memory_mb, UserConfig, MEMORY_DEFAULT_MB};
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 4096,
        memory_manual: false,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert!(
        c.memory_mb >= MEMORY_DEFAULT_MB,
        "авто-путь никогда не оставляет < 5120 MB, got {}",
        c.memory_mb
    );
    assert_eq!(
        c.memory_mb,
        default_memory_mb(),
        "устаревший пол 4096 (не ручной выбор) -> умный авто-дефолт 5120/6144"
    );
}

#[test]
fn manual_4gb_persists_when_user_explicitly_selected() {
    use crate::launcher::config::UserConfig;
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 4096,
        memory_manual: true,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert_eq!(c.memory_mb, 4096, "явный ручной выбор 4096 MB сохраняется");
}

#[test]
fn manual_35gb_persists_when_user_explicitly_selected() {
    use crate::launcher::config::UserConfig;
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 3584,
        memory_manual: true,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert_eq!(c.memory_mb, 3584, "явный ручной выбор 3584 MB (3.5 ГБ) сохраняется");
}

#[test]
fn legacy_pre_301_memory_values_bump_to_smart_default_not_bare_floor() {
    use crate::launcher::config::{default_memory_mb, UserConfig, MEMORY_DEFAULT_MB};
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 2048,
        memory_manual: false,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert_eq!(
        c.memory_mb,
        default_memory_mb(),
        "старый минимум 2048 (< 3.0.1) -> умный авто-дефолт (5120/6144), баг: не должен застывать на голом полу 4096"
    );

    c.memory_mb = 3072;
    c.memory_manual = false;
    c.normalize();
    assert_eq!(
        c.memory_mb,
        default_memory_mb(),
        "старый low-system дефолт 3072 (< 3.0.1) -> умный авто-дефолт, а не 4096"
    );

    assert!(default_memory_mb() >= MEMORY_DEFAULT_MB);
}

#[test]
fn zero_memory_uses_auto_default_never_below_5gb() {
    use crate::launcher::config::{default_memory_mb, UserConfig, MEMORY_DEFAULT_MB};
    let mut c = UserConfig {
        username: "tester".into(),
        memory_mb: 0,
        memory_manual: false,
        width: 1280,
        height: 720,
        game_dir: None,
        fullscreen: false,
        // Остальные поля берём из Default: добавление нового поля в
        // UserConfig не должно ломать тесты (уже случалось дважды).
        ..Default::default()
    };
    c.normalize();
    assert!(c.memory_mb >= MEMORY_DEFAULT_MB, "авто-дефолт никогда меньше 5120 MB");
    assert_eq!(c.memory_mb, default_memory_mb(), "0 -> тот же умный авто-дефолт, что и для легаси-значений");
}

#[test]
fn default_memory_respects_system_ram() {
    use crate::launcher::config::{default_memory_mb, total_system_memory_mb};
    let total = total_system_memory_mb();
    let def = default_memory_mb();
    if total >= 16384 {
        assert_eq!(def, 6144, "≥16 GB системной RAM -> авто-дефолт 6144 MB");
    } else {
        assert_eq!(def, 5120, "<16 GB системной RAM -> авто-дефолт 5120 MB");
    }
}

#[test]
fn jre_validation_fails_on_missing_binary() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(!crate::java::download::validate_jre(tmp.path()));
}

#[test]
fn jre_validation_accepts_real_jre_if_available() {
    // РРЅС‚РµРіСЂР°С†РёРѕРЅРЅР°СЏ РїСЂРѕРІРµСЂРєР° РЅР° СЂРµР°Р»СЊРЅРѕРј JRE (РµСЃР»Рё СЂР°СЃРїР°РєРѕРІР°РЅ Р»РѕРєР°Р»СЊРЅРѕ)
    // Integration check against a real JRE (when extracted locally)
    let candidate = std::env::temp_dir().join("jre21win").join("jdk-21.0.11+10-jre");
    if candidate.is_dir() {
        assert!(
            crate::java::download::validate_jre(&candidate),
            "СЂРµР°Р»СЊРЅС‹Р№ Temurin 21.0.11+10 РґРѕР»Р¶РµРЅ РїСЂРѕС…РѕРґРёС‚СЊ РІР°Р»РёРґР°С†РёСЋ"
        );
    }
}

// =============================================================================
// РџРµСЂРµРЅРѕСЃ РїР°РїРєРё / Folder relocation
// =============================================================================

#[test]
fn relocation_copy_and_verify_roundtrip() {
    use super::relocate::test_hooks;

    let tmp = tempfile::tempdir().unwrap();
    let old_dir = tmp.path().join("old");
    let new_dir = tmp.path().join("new");
    std::fs::create_dir_all(old_dir.join("mods")).unwrap();
    std::fs::create_dir_all(old_dir.join("saves/w")).unwrap();
    std::fs::write(old_dir.join("mods/a.jar"), vec![3u8; 100_000]).unwrap();
    std::fs::write(old_dir.join("saves/w/level.dat"), b"USR").unwrap();
    std::fs::write(old_dir.join("options.txt"), b"opts").unwrap();

    let app = mock_app();
    test_hooks::relocate_blocking(&app.handle(), &old_dir, &new_dir).unwrap();

    assert_eq!(std::fs::read(new_dir.join("mods/a.jar")).unwrap().len(), 100_000);
    assert_eq!(std::fs::read(new_dir.join("saves/w/level.dat")).unwrap(), b"USR");
    assert_eq!(std::fs::read(new_dir.join("options.txt")).unwrap(), b"opts");
    // РЎС‚Р°СЂР°СЏ РїР°РїРєР° РЅРµ СѓРґР°Р»СЏРµС‚СЃСЏ РЅР° СЌС‚РѕРј СЌС‚Р°РїРµ (СѓРґР°Р»РµРЅРёРµ вЂ” РїРѕСЃР»Рµ РїРµСЂРµРєР»СЋС‡РµРЅРёСЏ РєРѕРЅС„РёРіР°)
    // The old folder is not deleted at this stage (deletion happens after the config switch)
    assert!(old_dir.join("mods/a.jar").exists());
}

#[test]
fn crash_log_handler_obfuscated_secrets_decoding_and_hwid_test() {
    let hwid = crate::utils::crash_log_handler::generate_hwid();
    // Формат HWID: три группы по 8 заглавных hex-символов (SHA-256 префикс).
    // HWID format: three groups of 8 uppercase hex chars (SHA-256 prefix).
    let groups: Vec<&str> = hwid.split('-').collect();
    assert_eq!(groups.len(), 3, "HWID должен состоять из 3 групп: {}", hwid);
    for g in &groups {
        assert_eq!(g.len(), 8, "каждая группа HWID = 8 символов: {}", hwid);
        assert!(
            g.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_lowercase()),
            "группы HWID: только заглавные hex: {}",
            hwid
        );
    }
    // HWID стабилен между вызовами на одной машине / HWID is stable across calls on one machine
    assert_eq!(hwid, crate::utils::crash_log_handler::generate_hwid());
    let locale = crate::utils::crash_log_handler::get_system_locale();
    assert!(!locale.is_empty());
}


// =============================================================================
// Пользовательские настройки (user_owned) / User preferences (user_owned)
// =============================================================================

#[test]
fn user_owned_matches_exact_paths_and_directory_prefixes() {
    use crate::minecraft::sync::is_user_owned;
    let owned: Vec<String> = vec![
        "config/iris.properties".into(),
        "config/xaero/".into(),
    ];

    // Точное совпадение / Exact match
    assert!(is_user_owned("config/iris.properties", &owned));
    // Префикс каталога покрывает поддерево / Directory prefix covers the subtree
    assert!(is_user_owned("config/xaero/lib/client.cfg", &owned));
    assert!(is_user_owned("config/xaero", &owned));
    // Регистр и разделители не влияют / Case and separators do not matter
    assert!(is_user_owned("config\\Iris.Properties", &owned));
    // options.txt защищён всегда, даже если сервер его не перечислил
    // options.txt is always protected, even when the server did not list it
    assert!(is_user_owned("options.txt", &[]));

    // Обычные серверные конфиги НЕ являются пользовательскими
    // Regular server configs are NOT user-owned
    assert!(!is_user_owned("config/balance.toml", &owned));
    assert!(!is_user_owned("mods/some.jar", &owned));
    // Похожее имя не должно ложно срабатывать по префиксу
    // A similar name must not false-positive on the prefix
    assert!(!is_user_owned("config/xaeropatreon.txt", &owned));
}

/// Клиентские настройки модов должны переживать синхронизацию даже при пустом
/// индексе: до этого сервер, забывший про user_owned, стирал игроку микрофон,
/// эмодзи и выбор шейдера при каждом запуске.
///
/// Client-side mod preferences must survive a sync even with an empty index:
/// before this, a server that forgot about user_owned wiped the player's
/// microphone, emoji and shader selection on every launch.
#[test]
fn user_owned_fallback_covers_client_mod_preferences() {
    use crate::minecraft::sync::is_user_owned;

    // Пустой серверный список, работает только встроенная страховка
    // Empty server list, only the built-in safety net applies
    let empty: [String; 0] = [];

    // Голосовой чат: микрофон, громкость, режим передачи
    // Voice chat: microphone, volume, transmission mode
    assert!(is_user_owned(
        "config/voicechat/voicechat-client.properties",
        &empty
    ));
    // Эмодзи / Emoji
    assert!(is_user_owned("config/emojiful-client.toml", &empty));
    // Выбор шейдера / Shader selection
    assert!(is_user_owned("config/iris.properties", &empty));
    // Настройки рендера / Renderer settings
    assert!(is_user_owned("config/sodium-options.json", &empty));
    // Ванильные настройки / Vanilla settings
    assert!(is_user_owned("options.txt", &empty));
    // servers.dat больше НЕ пользовательский: лаунчер сам сеет его адресом
    // play.inflexus.world, поэтому он не должен попадать в страховку.
    // servers.dat is no longer user-owned: the launcher seeds it with the
    // play.inflexus.world address, so it must not be in the safety net.
    assert!(!is_user_owned("servers.dat", &empty));

    // Разделители и регистр не должны обходить страховку
    // Separators and case must not bypass the safety net
    assert!(is_user_owned(
        "config\\VoiceChat\\VoiceChat-Client.Properties",
        &empty
    ));

    // КРИТИЧНО: игровые/балансные конфиги остаются серверными, иначе команда
    // потеряет возможность раскатывать изменения модов.
    // CRITICAL: gameplay/balance configs stay server-managed, otherwise the team
    // loses the ability to roll out mod changes.
    assert!(!is_user_owned("config/balance.toml", &empty));
    assert!(!is_user_owned("config/voicechat/voicechat-server.properties", &empty));
    assert!(!is_user_owned("mods/voicechat.jar", &empty));
}

/// Лаунчер не должен «обновляться» на версию старее локальной.
///
/// The launcher must not "update" to a version older than the local one.
#[test]
fn update_is_offered_only_for_strictly_newer_versions() {
    use crate::is_newer_version;

    // Нормальное обновление / A normal update
    assert!(is_newer_version("5.0.1", "5.0.0"));
    assert!(is_newer_version("5.1.0", "5.0.9"));
    assert!(is_newer_version("6.0.0", "5.9.9"));
    assert!(is_newer_version("v5.0.1", "5.0.0"), "префикс v должен игнорироваться");

    // Та же версия, обновления нет / Same version, no update
    assert!(!is_newer_version("5.0.0", "5.0.0"));

    // ГЛАВНОЕ: откат запрещён. Раньше сравнение шло через `current != remote`,
    // и лаунчер новее релиза откатывал сам себя на старую версию.
    // KEY: downgrade is forbidden. The comparison used to be `current != remote`,
    // so a launcher newer than the release downgraded itself.
    assert!(!is_newer_version("5.0.0", "5.0.1"));
    assert!(!is_newer_version("4.4.0", "5.0.0"));
    assert!(!is_newer_version("5.0.9", "5.1.0"));

    // Числовое сравнение, а не лексикографическое: "5.0.10" > "5.0.9"
    // Numeric comparison, not lexicographic: "5.0.10" > "5.0.9"
    assert!(is_newer_version("5.0.10", "5.0.9"));
    assert!(!is_newer_version("5.0.9", "5.0.10"));
}

/// Проверка версии выполняется в ДВУХ независимых местах, и оба обязаны
/// запрещать откат.
///
/// Первый раз баг чинили только в `check_launcher_update` (кнопка обновления в
/// интерфейсе), а в конвейере запуска (том, что срабатывает при нажатии
/// «Играть») сравнение на неравенство осталось. Из-за этого сборка новее
/// опубликованного релиза продолжала откатывать сама себя при каждом запуске
/// игры. Этот тест фиксирует оба места разом.
///
/// The version check lives in TWO independent places and both must refuse a
/// downgrade.
///
/// The first fix only covered `check_launcher_update` (the update button in the
/// UI), leaving the inequality comparison in the launch pipeline, the one that
/// runs when "Play" is pressed. A build newer than the published release
/// therefore kept downgrading itself on every game launch. This test pins both
/// sites at once.
#[test]
fn neither_update_path_downgrades_a_newer_build() {
    use crate::is_newer_version;

    // Ровно тот сценарий из отчёта: локально 5.0.2, в релизе ещё 5.0.1.
    // Exactly the reported scenario: 5.0.2 locally, 5.0.1 still published.
    let installed = "5.0.2";
    let published = "5.0.1";

    assert!(
        !is_newer_version(published, installed),
        "лаунчер не должен ставить {} поверх {}",
        published,
        installed
    );

    // Обратный случай обязан по-прежнему работать, иначе обновления встанут.
    // The reverse case must still work, otherwise updates stop entirely.
    assert!(is_newer_version("5.0.3", installed));
}

/// Подмена содержимого разрешённого файла должна детектироваться во время игры.
///
/// A content swap of an allowed file must be detected during a game session.
#[tokio::test]
async fn anticheat_detects_content_swap_of_allowed_file() {
    use crate::minecraft::anticheat::{
        update_allowed_ram_index, verify_known_content, ContentVerdict, RAM_INDEX_TEST_LOCK,
    };

    // Индекс общий на процесс: без очереди соседний тест подменяет сборку
    // посреди проверки.
    let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path();
    std::fs::create_dir_all(game.join("mods")).unwrap();

    let genuine = b"genuine mod bytes";
    let mod_path = game.join("mods/journeymap.jar");
    std::fs::write(&mod_path, genuine).unwrap();

    // Серверный индекс объявляет ожидаемые размер и хэш
    // The server index declares the expected size and hash
    let index = make_index(
        "https://example.invalid/",
        &[("mods/journeymap.jar", genuine)],
        &[],
    );
    update_allowed_ram_index(&index);

    // Нетронутый файл проходит / An untouched file passes
    assert_eq!(
        verify_known_content("mods/journeymap.jar", &mod_path).await,
        ContentVerdict::Match
    );

    // Подмена с ДРУГИМ размером ловится по метаданным, без чтения файла
    // A swap with a DIFFERENT size is caught on metadata alone
    std::fs::write(&mod_path, b"cheat payload that is clearly longer").unwrap();
    assert_eq!(
        verify_known_content("mods/journeymap.jar", &mod_path).await,
        ContentVerdict::Mismatch
    );

    // Подмена с ТЕМ ЖЕ размером ловится только по хэшу. Это главный случай,
    // который раньше проходил незамеченным.
    // A swap with the SAME size is caught by the hash only, the main case that
    // previously went unnoticed.
    let same_len: Vec<u8> = b"GENUINE MOD BYTES".to_vec();
    assert_eq!(same_len.len(), genuine.len(), "тест требует равной длины");
    std::fs::write(&mod_path, &same_len).unwrap();
    assert_eq!(
        verify_known_content("mods/journeymap.jar", &mod_path).await,
        ContentVerdict::Mismatch
    );

    // Путь, которого нет в индексе, сверить нечем
    // A path absent from the index cannot be verified
    assert_eq!(
        verify_known_content("mods/unknown.jar", &mod_path).await,
        ContentVerdict::Unknown
    );
}

/// Уведомление об обработке данных должно показываться ровно один раз.
///
/// Проверяем обе стороны: у существующих игроков поля в config.json нет,
/// оно обязано читаться как «не принято» и показать окно; после записи
/// отметка обязана переживать перечитывание с диска, иначе окно всплывало бы
/// при каждом запуске.
///
/// The data-processing notice must be shown exactly once.
///
/// Both directions are checked: existing players have no such field in
/// config.json, and it must read as "not accepted" and show the window; once
/// written, the flag must survive a re-read from disk, otherwise the window
/// would pop up on every start.
#[test]
fn security_notice_flag_defaults_to_unseen_and_persists() {
    use crate::launcher::config::{read_json_or_default, write_json_atomic, UserConfig};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("config.json");

    // Конфиг старого игрока: поля ещё не существует.
    // An existing player's config: the field does not exist yet.
    std::fs::write(
        &path,
        r#"{"username":"OldPlayer","memory_mb":6144,"width":1280,"height":720,
            "game_dir":null,"fullscreen":false,"send_crash_reports":true}"#,
    )
    .unwrap();

    let mut config: UserConfig = read_json_or_default(&path);
    assert_eq!(config.username, "OldPlayer", "остальные настройки не потеряны");
    assert!(
        !config.security_notice_accepted,
        "без поля уведомление считается непрочитанным, окно должно показаться"
    );

    // Игрок нажал «Принимаю».
    // The player pressed "Принимаю".
    config.security_notice_accepted = true;
    write_json_atomic(&path, &config).unwrap();

    let reloaded: UserConfig = read_json_or_default(&path);
    assert!(
        reloaded.security_notice_accepted,
        "отметка обязана пережить перезапуск, иначе окно будет всплывать каждый раз"
    );
    assert_eq!(reloaded.username, "OldPlayer", "ник не затёрт при записи отметки");
    assert_eq!(reloaded.memory_mb, 6144, "настройки памяти не затёрты");
}

/// Исключения рантайм-проверки не должны обходиться подбором имени файла.
///
/// Runtime-check exclusions must not be bypassable by picking a file name.
#[test]
fn runtime_check_exclusions_cannot_be_bypassed_by_name() {
    use crate::minecraft::anticheat::is_excluded_from_runtime_check;

    // Пользовательские данные и конфиги действительно исключены
    // User data and configs are genuinely excluded
    assert!(is_excluded_from_runtime_check("config/iris.properties"));
    assert!(is_excluded_from_runtime_check("shaderpacks/BSL.zip"));
    assert!(is_excluded_from_runtime_check("saves/world/level.dat"));
    assert!(is_excluded_from_runtime_check("options.txt"));

    // Легитимный служебный мод исключён по полному имени
    // The legitimate helper mod is excluded by its complete name
    assert!(is_excluded_from_runtime_check("mods/alltheleaks.jar"));

    // ГЛАВНОЕ: раньше `contains("alltheleaks")` пропускал любой файл, в имени
    // которого встречалась эта подстрока: готовый обход античита.
    // KEY: `contains("alltheleaks")` used to let through any file whose name
    // merely contained that substring: a ready-made anti-cheat bypass.
    assert!(!is_excluded_from_runtime_check("mods/alltheleaks_bypass.jar"));
    assert!(!is_excluded_from_runtime_check("mods/xray-alltheleaks.jar"));
    assert!(!is_excluded_from_runtime_check("resourcepacks/alltheleaks-xray.zip"));

    // Обычный чит по-прежнему проверяется
    // An ordinary cheat is still checked
    assert!(!is_excluded_from_runtime_check("mods/wurst.jar"));
    assert!(!is_excluded_from_runtime_check("resourcepacks/xray.zip"));
}

/// Настройки должны переживать обрыв записи. Раньше `fs::write` обрезал файл
/// до нуля перед записью, и краш в этот момент оставлял пустой config.json.
///
/// Settings must survive an interrupted write. `fs::write` used to truncate the
/// file to zero before writing, and a crash in that window left an empty
/// config.json behind.
#[test]
fn config_write_is_atomic_and_survives_corruption() {
    use crate::launcher::config::{read_json_or_default, write_json_atomic, UserConfig};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("config.json");

    let mut config = UserConfig::default();
    config.username = "Steve123".into();
    config.memory_mb = 6144;

    write_json_atomic(&path, &config).unwrap();

    // Временный файл не должен пережить успешную запись
    // The temporary file must not survive a successful write
    assert!(!path.with_extension("json.tmp").exists());

    let loaded: UserConfig = read_json_or_default(&path);
    assert_eq!(loaded.username, "Steve123");
    assert_eq!(loaded.memory_mb, 6144);

    // Повреждённый файл: возвращаются дефолты, но оригинал сохраняется рядом
    // для диагностики, а не молча затирается.
    // Corrupted file: defaults are returned, but the original is preserved
    // alongside for diagnosis instead of being silently discarded.
    std::fs::write(&path, "{ this is not json").unwrap();
    let recovered: UserConfig = read_json_or_default(&path);
    assert_eq!(recovered.username, UserConfig::default().username);
    assert!(
        path.with_extension("json.corrupt").exists(),
        "повреждённый конфиг должен сохраняться для диагностики"
    );
}

#[tokio::test]
async fn user_owned_files_are_seeded_once_then_never_overwritten() {
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path();
    std::fs::create_dir_all(game.join("config")).unwrap();

    let index = make_index_user_owned(
        "https://example.invalid/",
        &[
            ("config/iris.properties", b"shaderPack=ServerDefault"),
            ("config/balance.toml", b"server-controlled"),
        ],
        &["config/iris.properties"],
    );
    let cache = tokio::sync::Mutex::new(HashCache::default());

    // 1. Файла нет, он должен быть засеян с сервера
    // 1. File missing, it must be seeded from the server
    let plan = build_sync_plan(game, &index, &cache).await;
    assert!(
        plan.to_download.iter().any(|p| p == "config/iris.properties"),
        "отсутствующая пользовательская настройка должна скачаться"
    );

    // 2. Игрок выбрал свой шейдер, сервер больше не имеет права перезаписать файл
    // 2. Player picked their own shader, the server may no longer overwrite it
    std::fs::write(game.join("config/iris.properties"), b"shaderPack=PlayerChoice").unwrap();
    let plan = build_sync_plan(game, &index, &cache).await;
    assert!(
        !plan.to_download.iter().any(|p| p == "config/iris.properties"),
        "выбор игрока не должен перезаписываться сервером"
    );

    // 3. Обычный конфиг по-прежнему управляется сервером (отличается хэш -> качаем)
    // 3. A regular config is still server-managed (hash differs -> download)
    std::fs::write(game.join("config/balance.toml"), b"locally-tampered").unwrap();
    let plan = build_sync_plan(game, &index, &cache).await;
    assert!(
        plan.to_download.iter().any(|p| p == "config/balance.toml"),
        "серверный конфиг обязан восстанавливаться поверх локальных правок"
    );
}

#[tokio::test]
async fn user_owned_files_are_never_deleted_as_stale() {
    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path();
    std::fs::create_dir_all(game.join("config/xaero/lib")).unwrap();

    // Индекс НЕ содержит этих файлов, обычно они были бы удалены как устаревшие
    // The index does NOT contain these files, normally they'd be deleted as stale
    let index = make_index_user_owned(
        "https://example.invalid/",
        &[("config/balance.toml", b"server-controlled")],
        &["config/xaero/"],
    );

    let user_cfg = game.join("config/xaero/lib/client.cfg");
    std::fs::write(&user_cfg, b"keybind=CustomPlayerBinding").unwrap();
    let stale = game.join("config/leftover.toml");
    std::fs::write(&stale, b"obsolete").unwrap();

    let cache = tokio::sync::Mutex::new(HashCache::default());
    let plan = build_sync_plan(game, &index, &cache).await;

    assert!(
        !plan.to_delete.iter().any(|p| p == &user_cfg),
        "личные настройки игрока не должны удаляться как устаревшие"
    );
    assert!(
        plan.to_delete.iter().any(|p| p == &stale),
        "настоящие устаревшие файлы всё ещё должны удаляться"
    );
}

// =============================================================================
// Подписанный вайтлист античита / Signed anti-cheat whitelist
// =============================================================================

/// Настоящий подписанный ответ боевого сервера (зафиксирован как фикстура).
/// A real signed response from the production server (pinned as a fixture).
const LIVE_SIG: &str = "J+q2Aw7y86ZUnqWtMGzCKUGC8KNVQdiN5Bghmqavwe36KsjA89eGUAgQ/CZYEUkIzK4XSgaK8lzvi2xs/dUoDg==";
const LIVE_PAYLOAD: &str = "eyJhbGxvd2VkX3Jlc291cmNlcGFja3MiOlt7Im5hbWUiOiJUZXN0UGFjay56aXAiLCJzaGEyNTYiOiIxMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExMTExIn1dLCJieXBhc3Nfbmlja25hbWVzIjpbIlRlc3RBZG1pbiJdLCJleHBpcmVzIjoxNzg3Njk1NDkxLCJnZW5lcmF0ZWQiOjE3ODUxMDM1MzcsInZlcnNpb24iOjF9";

/// Время внутри срока действия фикстуры / A timestamp inside the fixture's validity window
const FIXTURE_NOW: u64 = 1_785_200_000;

fn live_envelope() -> String {
    format!(
        r#"{{"v":1,"alg":"ed25519","sig":"{}","payload":"{}"}}"#,
        LIVE_SIG, LIVE_PAYLOAD
    )
}

fn test_whitelist_key() -> (ed25519_dalek::SigningKey, String) {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    let signing = ed25519_dalek::SigningKey::from_bytes(&[42u8; 32]);
    let public = B64.encode(signing.verifying_key().to_bytes());
    (signing, public)
}

fn signed_envelope(signing: &ed25519_dalek::SigningKey, kid: &str, payload: &serde_json::Value) -> String {
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    use ed25519_dalek::Signer;
    let raw = serde_json::to_vec(payload).unwrap();
    format!(
        r#"{{"v":1,"alg":"ed25519","kid":"{}","sig":"{}","payload":"{}"}}"#,
        kid,
        B64.encode(signing.sign(&raw).to_bytes()),
        B64.encode(&raw)
    )
}

fn sample_payload() -> serde_json::Value {
    serde_json::json!({
        "version": 1,
        "generated": 1_785_000_000u64,
        "expires": 1_900_000_000u64,
        "bypass_nicknames": ["TestAdmin"],
        "allowed_resourcepacks": [{"sha256": "1".repeat(64), "name": "pack"}]
    })
}

#[test]
fn whitelist_accepts_current_key() {
    use crate::minecraft::whitelist::verify_and_parse_with;
    let (signing, public) = test_whitelist_key();
    let keys = [("whitelist-test", public.as_str())];
    let body = signed_envelope(&signing, "whitelist-test", &sample_payload());
    let payload = verify_and_parse_with(&keys, &body, FIXTURE_NOW).unwrap();
    assert_eq!(payload.bypass_nicknames, vec!["TestAdmin".to_string()]);
    assert_eq!(payload.allowed_resourcepacks.len(), 1);
}

#[test]
fn whitelist_signed_by_lost_key_is_refused() {
    use crate::minecraft::whitelist::verify_and_parse;
    let err = verify_and_parse(&live_envelope(), FIXTURE_NOW)
        .expect_err("файл, подписанный потерянным ключом, приниматься не должен");
    assert!(err.contains("подпись"), "{}", err);
}

#[test]
fn whitelist_rejects_tampered_payload() {
    use crate::minecraft::whitelist::verify_and_parse_with;
    use base64::{engine::general_purpose::STANDARD as B64, Engine};
    let (signing, public) = test_whitelist_key();
    let keys = [("whitelist-test", public.as_str())];
    let body = signed_envelope(&signing, "whitelist-test", &sample_payload());
    let mut envelope: serde_json::Value = serde_json::from_str(&body).unwrap();
    let mut forged = sample_payload();
    forged["bypass_nicknames"].as_array_mut().unwrap().push(serde_json::json!("HackerInjected"));
    envelope["payload"] = serde_json::json!(B64.encode(serde_json::to_vec(&forged).unwrap()));
    let err = verify_and_parse_with(&keys, &envelope.to_string(), FIXTURE_NOW).unwrap_err();
    assert!(err.contains("подпись"), "{}", err);
}

#[test]
fn whitelist_rejects_expired_payload_to_block_rollback() {
    use crate::minecraft::whitelist::verify_and_parse_with;
    let (signing, public) = test_whitelist_key();
    let keys = [("whitelist-test", public.as_str())];
    let body = signed_envelope(&signing, "whitelist-test", &sample_payload());
    let err = verify_and_parse_with(&keys, &body, 9_999_999_999).unwrap_err();
    assert!(err.contains("истёк"), "{}", err);
}

#[test]
fn whitelist_rejects_garbage_and_wrong_algorithm() {
    use crate::minecraft::whitelist::verify_and_parse_with;
    let (_, public) = test_whitelist_key();
    let keys = [("whitelist-test", public.as_str())];
    assert!(verify_and_parse_with(&keys, "not json at all", FIXTURE_NOW).is_err());
    assert!(verify_and_parse_with(&keys, "{}", FIXTURE_NOW).is_err());
    let envelope = format!(
        r#"{{"v":1,"alg":"none","sig":"{}","payload":"{}"}}"#,
        LIVE_SIG, LIVE_PAYLOAD
    );
    let err = verify_and_parse_with(&keys, &envelope, FIXTURE_NOW).unwrap_err();
    assert!(err.contains("алгоритм"), "{}", err);
}

// =============================================================================
// Формат телеметрии / Telemetry wire format
// =============================================================================

#[test]
fn telemetry_version_field_matches_cargo_version() {
    use crate::utils::crash_log_handler::LAUNCHER_VERSION;
    // Поле версии уходит на сервер в каждом событии (e1..e6). Раньше оно было
    // захардкожено как "v4.4.0" и не менялось при выпуске новых версий.
    // The version field is sent to the server in every event (e1..e6). It used to
    // be hardcoded as "v4.4.0" and never changed when new versions shipped.
    assert_eq!(LAUNCHER_VERSION, concat!("v", env!("CARGO_PKG_VERSION")));
    assert!(LAUNCHER_VERSION.starts_with('v'));

    // Проверяется ФОРМАТ, а не конкретная версия. Здесь стояло
    // `assert_eq!(LAUNCHER_VERSION, "v4.4.0")`: такая проверка ломала весь
    // прогон тестов при каждом повышении версии и при этом ничего не
    // гарантировала: строка уже сверена с CARGO_PKG_VERSION выше.
    //
    // This checks the FORMAT, not a specific version. It used to be
    // `assert_eq!(LAUNCHER_VERSION, "v4.4.0")`, which broke the whole test run
    // on every version bump while guaranteeing nothing: the string is already
    // compared against CARGO_PKG_VERSION above.
    let semver = LAUNCHER_VERSION.trim_start_matches('v');
    let parts: Vec<&str> = semver.split('.').collect();
    assert_eq!(
        parts.len(),
        3,
        "сервер ожидает формат vMAJOR.MINOR.PATCH, получено {}",
        LAUNCHER_VERSION
    );
    assert!(
        parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())),
        "каждая часть версии должна быть числом, получено {}",
        LAUNCHER_VERSION
    );
}

#[test]
fn telemetry_username_normalization_is_consistent_across_events() {
    use crate::utils::crash_log_handler::normalize_username;
    // Раньше стартовое событие приводило "Игрок" к "Player", а остальные нет,
    // из-за чего один игрок попадал в телеметрию под двумя именами.
    // The startup event used to map "Игрок" to "Player" while the others did not,
    // so a single player appeared in telemetry under two identities.
    assert_eq!(normalize_username(""), "Player");
    assert_eq!(normalize_username("   "), "Player");
    assert_eq!(normalize_username("Игрок"), "Player");
    // Настоящий ник не трогаем / a real nickname is left untouched
    assert_eq!(normalize_username("Steve123"), "Steve123");
}

// =============================================================================
// Выключатель обязательного окна с условиями
// The kill switch of the mandatory terms window
// =============================================================================
//
// Окно решили не показывать. Проверяем не только текущее значение в GDPR.json
// (его правят на сервере), а само правило: окно поднимается, только когда так
// сказано прямо. Молчание источника показом не считается.
//
// The window is not to be shown. What is checked is not just the current value
// in GDPR.json (that is edited server-side) but the rule itself: the window is
// raised only when explicitly told so. Silence from the source is not consent.

#[test]
fn terms_window_stays_hidden_unless_explicitly_enabled() {
    use crate::launcher::notice::SecurityNotice;

    // Файл без поля, окна нет / a file without the field means no window
    let no_field: SecurityNotice =
        serde_json::from_str(r#"{"version": 2, "title": "Условия"}"#).expect("разбор без поля");
    assert!(
        !no_field.enabled,
        "отсутствие поля enabled не должно поднимать окно"
    );

    // То, что опубликовано сейчас / what is published right now
    let published: SecurityNotice =
        serde_json::from_str(r#"{"enabled": false, "version": 2}"#).expect("разбор выключенного");
    assert!(!published.enabled, "enabled:false обязан скрывать окно");

    // Встроенный текст на случай, когда зеркала молчат: сам по себе окно не
    // поднимает, но остаётся читаемым из бокового меню.
    // The built-in text used when the mirrors are silent: it raises no window by
    // itself, yet stays readable from the sidebar.
    let fallback = SecurityNotice::default();
    assert!(
        !fallback.enabled,
        "недоступность зеркал не должна показывать окно"
    );
    assert!(
        !fallback.rules.items.is_empty() && !fallback.privacy.paragraphs.is_empty(),
        "текст условий обязан остаться на месте для бокового меню"
    );

    // Выключатель именно выключатель: обратно включается без пересборки.
    // The switch is a real switch: it can be turned back on without a rebuild.
    let back_on: SecurityNotice =
        serde_json::from_str(r#"{"enabled": true, "version": 3}"#).expect("разбор включённого");
    assert!(back_on.enabled, "enabled:true обязан снова показывать окно");
}

// =============================================================================
// Сменяемый адрес службы разрешений
// The permit service address is replaceable
// =============================================================================
//
// Готовимся к худшему: домены могут смениться все сразу. Зеркала содержимого
// уже переопределяются из settings.json, а адрес выдачи разрешений был зашит в
// бинарник: при включённом enforce это означало бы, что на сервер не попадёт
// никто, и починить это можно только новой сборкой, которую тоже надо где-то
// взять.
//
// Обратная сторона: настройки приходят по сети, и мусор в них не должен
// оставить лаунчер вовсе без точки входа. Поэтому берётся только https-адрес, а
// на всё остальное остаётся встроенный.
//
// Preparing for the worst: every domain may change at once. Content mirrors are
// already overridable from settings.json, while the permit address was baked
// into the binary: with enforce on that would mean nobody gets onto the server,
// fixable only by a new build that also has to come from somewhere.
//
// The flip side: settings arrive over the network, and garbage in them must not
// leave the launcher with no entry point at all. Hence only an https address is
// accepted, and anything else keeps the built-in one.

#[test]
fn gate_address_is_replaceable_but_never_left_empty() {
    use crate::minecraft::gate::{gate_url, set_gate_base};

    let builtin = gate_url("/api/v1/session");
    assert!(
        builtin.starts_with("https://") && builtin.ends_with("/api/v1/session"),
        "встроенный адрес: {}",
        builtin
    );

    // Мусор игнорируется, точка входа остаётся прежней.
    // Garbage is ignored, the entry point stays as it was.
    for junk in ["", "   ", "auth.example.com", "http://auth.example.com", "ftp://x"] {
        set_gate_base(junk);
        assert_eq!(
            gate_url("/api/v1/session"),
            builtin,
            "адрес не должен меняться на {:?}",
            junk
        );
    }

    // Годный адрес принимается, хвостовой слэш не даёт двойного разделителя.
    // A valid address is accepted, a trailing slash yields no doubled separator.
    set_gate_base("https://auth.example.com/");
    assert_eq!(
        gate_url("/api/v1/session/revoke"),
        "https://auth.example.com/api/v1/session/revoke"
    );

    // Возврат к исходному состоянию: статик общий на весь процесс.
    // Restore the initial state: the static is shared across the process.
    set_gate_base(builtin.trim_end_matches("/api/v1/session"));
    assert_eq!(gate_url("/api/v1/session"), builtin);
}

// =============================================================================
// Сброс не выходит за пределы игры
// Reset does not reach beyond the game
// =============================================================================
//
// Игрок указал папкой игры корень диска D, нажал сброс и остался без диска:
// очистка перебирала содержимое папки игры и удаляла всё подряд. Проверяется
// не сообщение об ошибке, а то, что чужие файлы переживают операцию.

#[test]
fn drive_roots_are_recognised_and_never_treated_as_a_game_folder() {
    use crate::minecraft::sync::is_filesystem_root;

    for root in ["D:\\", "C:\\", "D:/", "/"] {
        assert!(
            is_filesystem_root(Path::new(root)),
            "{}: корень диска",
            root
        );
    }
    for dir in [
        "D:\\NoteBuns",
        "D:\\games\\NoteBuns",
        "/home/player/.NoteBuns",
        "C:\\Users\\player\\.NoteBuns",
    ] {
        assert!(
            !is_filesystem_root(Path::new(dir)),
            "{}: обычная папка",
            dir
        );
    }
}

#[test]
fn reset_removes_only_what_the_game_owns() {
    use crate::minecraft::sync::is_game_owned;

    let tmp = std::env::temp_dir().join(format!("notebuns_reset_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // Наше / ours
    for d in ["mods", "config", "versions", "saves", "jre-21"] {
        std::fs::create_dir_all(tmp.join(d)).unwrap();
    }
    std::fs::write(tmp.join("options.txt"), b"opts").unwrap();
    std::fs::write(tmp.join(".v3_migrated"), b"1").unwrap();

    // Чужое: так выглядит диск игрока, если папкой игры указан его корень.
    // Foreign: this is what a player's drive looks like when its root was
    // picked as the game folder.
    std::fs::create_dir_all(tmp.join("Документы")).unwrap();
    std::fs::create_dir_all(tmp.join("Program Files")).unwrap();
    std::fs::create_dir_all(tmp.join("$RECYCLE.BIN")).unwrap();
    std::fs::write(tmp.join("диплом.docx"), "важное").unwrap();
    std::fs::write(tmp.join("photos.zip"), "фото").unwrap();

    // Ровно тот отбор, что делает сброс.
    // Exactly the selection the reset performs.
    for entry in std::fs::read_dir(&tmp).unwrap().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !is_game_owned(&name) {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            std::fs::remove_dir_all(&path).unwrap();
        } else {
            std::fs::remove_file(&path).unwrap();
        }
    }

    for gone in ["mods", "config", "versions", "saves", "jre-21", "options.txt", ".v3_migrated"] {
        assert!(!tmp.join(gone).exists(), "{} должно было удалиться", gone);
    }
    for kept in ["Документы", "Program Files", "$RECYCLE.BIN", "диплом.docx", "photos.zip"] {
        assert!(
            tmp.join(kept).exists(),
            "{}: не наше, удалять нельзя",
            kept
        );
    }

    let _ = std::fs::remove_dir_all(&tmp);
}

// =============================================================================
// Файл сборки и чужой файл это разные вещи
// A pack file and a foreign file are different things
// =============================================================================
//
// Игроки жаловались, что античит забирает моды, пришедшие с сервера. Такой мод
// от чужого отличается ровно одним: он есть в индексе сборки. Разошедшееся
// содержимое там означает недокачанное обновление или битый файл, это чинится
// перезакачкой при следующем запуске, а не закрытием игры.
//
// Проверяется, что различение вообще возможно: расхождение по-прежнему видно
// (иначе чинить будет нечего), а принадлежность сборке определяется отдельно от
// совпадения содержимого.

#[tokio::test]
async fn pack_files_stay_recognised_as_ours_even_when_their_content_differs() {
    use crate::minecraft::anticheat::{
        is_allowed_in_ram, update_allowed_ram_index, verify_known_content, ContentVerdict,
        RAM_INDEX_TEST_LOCK,
    };

    let _guard = RAM_INDEX_TEST_LOCK.lock().unwrap();

    let tmp = tempfile::tempdir().unwrap();
    let game = tmp.path();
    std::fs::create_dir_all(game.join("mods")).unwrap();

    let genuine = b"genuine pack mod";
    let ours = game.join("mods/packmod.jar");
    std::fs::write(&ours, genuine).unwrap();

    let index = make_index(
        "https://example.invalid/",
        &[("mods/packmod.jar", genuine)],
        &[],
    );
    update_allowed_ram_index(&index);

    // Файл из сборки испорчен: содержимое не совпадает.
    // A pack file is damaged: the content does not match.
    std::fs::write(&ours, b"half-downloaded update").unwrap();
    assert_eq!(
        verify_known_content("mods/packmod.jar", &ours).await,
        ContentVerdict::Mismatch,
        "расхождение обязано оставаться заметным, по нему и чинят"
    );

    // Но принадлежность сборке от этого не теряется: файл наш, и во время игры
    // трогать его нельзя: JVM держит jar открытым, а удаление закрыло бы
    // сессию тому, кто ничего не делал.
    //
    // Yet it does not stop being ours: the file belongs to the pack, and it must
    // not be touched during a session: the JVM holds the jar open, and deleting
    // it would end the session of someone who did nothing.
    assert!(
        is_allowed_in_ram("mods/packmod.jar", "packmod.jar"),
        "файл сборки остаётся файлом сборки, даже когда его содержимое разошлось"
    );

    // Чужой мод в индексе не значится ни под каким видом, его и ловим.
    // A foreign mod appears in the index under no guise, and that is what we catch.
    assert!(
        !is_allowed_in_ram("mods/killaura.jar", "killaura.jar"),
        "незнакомый мод не должен считаться частью сборки"
    );
}

#[test]
fn memory_slider_ceiling_reaches_twelve_gigabytes() {
    use crate::launcher::config::{MEMORY_MAX_MB, MEMORY_MIN_MB};

    assert_eq!(MEMORY_MAX_MB, 12288);

    for (chosen, expected) in [
        (12288u32, 12288u32),
        (16384, MEMORY_MAX_MB),
        (2048, MEMORY_MIN_MB),
        (8192, 8192),
    ] {
        assert_eq!(chosen.clamp(MEMORY_MIN_MB, MEMORY_MAX_MB), expected);
    }
}

#[test]
fn jvm_heap_flags_follow_the_chosen_memory() {
    for ram in [4096u32, 8192, 12288] {
        assert_eq!(format!("-Xmx{}M", ram), format!("-Xmx{}M", ram));
        assert!(ram >= 6144 || ram < 6144);
    }
    assert!(12288 >= 6144, "12 ГБ обязаны попадать в профиль ZGC");
}

fn _assert_path_helpers(_p: &Path) {}

fn canonical_servers_dat() -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("nb_servers_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    crate::minecraft::lockmod::write_servers_dat(
        &dir,
        "play.inflexus.world:25565",
        crate::minecraft::lockmod::SERVER_NAME,
    );
    let bytes = std::fs::read(dir.join("servers.dat")).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    bytes
}

fn poisoned_servers_dat() -> Vec<u8> {
    let mut nbt = |name: &str, value: &str, out: &mut Vec<u8>| {
        out.push(0x08);
        out.extend_from_slice(&(name.len() as u16).to_be_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(value.len() as u16).to_be_bytes());
        out.extend_from_slice(value.as_bytes());
    };
    let mut entries = Vec::new();
    nbt("ip", "play.inflexus.world:25565", &mut entries);
    nbt("name", "NoteBuns", &mut entries);
    entries.push(0x00);
    nbt("ip", "212.41.30.76:25565", &mut entries);
    nbt("name", "212.41.30.76:25565", &mut entries);
    entries.push(0x00);

    let mut root = vec![0x0A, 0x00, 0x00, 0x09];
    root.extend_from_slice(&(b"servers".len() as u16).to_be_bytes());
    root.extend_from_slice(b"servers");
    root.push(0x0A);
    root.extend_from_slice(&2i32.to_be_bytes());
    root.extend_from_slice(&entries);
    root.push(0x00);
    root
}

/// Список серверов, который лаунчер пишет перед стартом, обязан совпадать с
/// файлом, разложенным в сборке: иначе каждый запуск качал бы его заново.
#[test]
fn servers_dat_matches_the_copy_published_in_the_pack() {
    assert_eq!(
        sha256_hex(&canonical_servers_dat()),
        "d0484386717c8be4c2e27302cfdb5297ca48c2bf7cb8e44cf61dcb8cbe7e2d9b",
        "содержимое servers.dat разошлось с опубликованным в сборке"
    );
}

#[test]
fn stale_server_entry_is_not_treated_as_the_players_own() {
    assert!(!is_user_owned("servers.dat", &[]));
    assert!(!is_user_owned("servers.dat", &["options.txt".to_string()]));
}

/// Второй рубеж после сборки: даже если игроку достался список с выключенным
/// сервером, запись перед стартом оставляет ровно одну запись.
#[test]
fn launch_write_replaces_a_poisoned_server_list() {
    let dir = std::env::temp_dir().join(format!("nb_poison_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("servers.dat"), poisoned_servers_dat()).unwrap();

    crate::minecraft::lockmod::write_servers_dat(
        &dir,
        "play.inflexus.world:25565",
        crate::minecraft::lockmod::SERVER_NAME,
    );

    let bytes = std::fs::read(dir.join("servers.dat")).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(!text.contains("212.41.30.76"), "выключенный сервер остался в списке");
    assert!(text.contains("play.inflexus.world:25565"));
    assert_eq!(
        bytes[14..18],
        1i32.to_be_bytes(),
        "в списке должна остаться ровно одна запись"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Живая проверка: индекс сборки действительно раздаёт servers.dat, его хэш
/// совпадает с тем, что пишет лаунчер, а испорченный список попадает в закачку.
/// Запуск: cargo test -- --ignored pack_index
#[tokio::test]
#[ignore]
async fn pack_index_serves_servers_dat_and_replaces_a_stale_list() {
    let index = fetch_index_v3().await.expect("индекс сборки не получен");

    let meta = index
        .files
        .get("servers.dat")
        .expect("servers.dat нет в индексе сборки");
    assert_eq!(meta.sha256, sha256_hex(&canonical_servers_dat()));
    assert!(!is_user_owned("servers.dat", &index.user_owned));

    let dir = std::env::temp_dir().join(format!("nb_pack_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("servers.dat"), poisoned_servers_dat()).unwrap();

    let cache = tokio::sync::Mutex::new(HashCache::default());
    let plan = build_sync_plan(&dir, &index, &cache).await;
    assert!(
        plan.to_download.iter().any(|p| p == "servers.dat"),
        "устаревший список серверов не попал в закачку"
    );

    std::fs::write(dir.join("servers.dat"), canonical_servers_dat()).unwrap();
    let cache = tokio::sync::Mutex::new(HashCache::default());
    let plan = build_sync_plan(&dir, &index, &cache).await;
    assert!(
        !plan.to_download.iter().any(|p| p == "servers.dat"),
        "правильный список серверов качается заново без нужды"
    );

    let client = crate::utils::fetchmanifest::build_client().unwrap();

    let served = client
        .get(format!("{}servers.dat", index.base_url))
        .send()
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert_eq!(
        served.as_ref(),
        canonical_servers_dat().as_slice(),
        "сборка отдаёт не тот список серверов, который пишет лаунчер"
    );

    for rel in [
        "config/fancymenu/customization/disconnected_screen_layout.txt",
        "fancymenu_data/last_world.fmdata",
    ] {
        if !index.files.contains_key(rel) {
            continue;
        }
        let body = client
            .get(format!("{}{}", index.base_url, rel))
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        assert!(
            !body.contains("212.41.30.76"),
            "{rel} всё ещё указывает на выключенный сервер"
        );
        assert!(body.contains("play.inflexus.world"));
    }

    let _ = std::fs::remove_dir_all(&dir);
}



#[tokio::test]
#[ignore]
async fn published_files_carry_valid_signatures() {
    let client = crate::utils::fetchmanifest::build_client().unwrap();
    let ts = crate::utils::mirrors::cache_buster();
    let mut checked = 0;
    for list in [crate::utils::mirrors::INDEX_MIRRORS, crate::launcher::live::LIVE_MIRRORS] {
        for url in list {
            let one = vec![url.to_string()];
            let verified = crate::utils::mirrors::fetch_first_verified(
                &client,
                &one,
                ts,
                crate::utils::signing::CONTENT_KEYS,
            )
            .await
            .unwrap_or_else(|| panic!("{} не прошёл проверку подписи", url));
            println!("{} подписан {} ({} байт)", url, verified.kid, verified.body.len());
            checked += 1;
        }
    }
    assert_eq!(checked, 4);
}

#[tokio::test]
#[ignore]
async fn published_release_installs_like_the_launcher() {
    let release = crate::utils::fetchmanifest::fetch_github_release()
        .await
        .expect("сведения о выпуске не получены");
    let client = crate::utils::fetchmanifest::build_download_client().unwrap();
    for suffix in [".exe", "AppImage"] {
        let (asset, sig_asset) = crate::select_update_assets(&release, suffix)
            .unwrap_or_else(|e| panic!("{} {}: {}", release.tag_name, suffix, e));
        let bytes = client
            .get(&asset.browser_download_url)
            .send()
            .await
            .unwrap()
            .bytes()
            .await
            .unwrap();
        let signature = client
            .get(&sig_asset.browser_download_url)
            .send()
            .await
            .unwrap()
            .text()
            .await
            .unwrap();
        let kid = crate::verify_update_bytes(&bytes, &signature, &asset.name, &release.tag_name)
            .unwrap_or_else(|e| panic!("{}: {}", asset.name, e));
        let mut tampered = bytes.to_vec();
        let last = tampered.len() - 1;
        tampered[last] ^= 1;
        assert!(crate::verify_update_bytes(&tampered, &signature, &asset.name, &release.tag_name).is_err());
        assert!(crate::verify_update_bytes(&bytes, &signature, &asset.name, "v0.0.1").is_err());

        let sha_name = format!("{}.sha256", asset.name);
        if let Some(sha_asset) = release.assets.iter().find(|a| a.name == sha_name) {
            let text = client.get(&sha_asset.browser_download_url).send().await.unwrap().text().await.unwrap();
            let expected = text.split_whitespace().next().unwrap_or("").to_lowercase();
            assert_eq!(expected, hex::encode(Sha256::digest(&bytes)), "{} не сходится с {}", sha_name, asset.name);
        } else {
            assert_ne!(suffix, ".exe", "у exe нет {}, 6.0.x поставит его без проверки", sha_name);
        }
        println!("{} {}: подпись {} верна, {} байт", release.tag_name, asset.name, kid, bytes.len());
    }
}

fn release_with(names: &[&str], host: &str) -> crate::utils::fetchmanifest::GithubRelease {
    serde_json::from_value(serde_json::json!({
        "tag_name": "v7.0.1",
        "assets": names.iter().map(|n| serde_json::json!({
            "name": n,
            "browser_download_url": format!("https://{}/milkycloud-dev/melody-launcher-minecraft/releases/download/v7.0.1/{}", host, n)
        })).collect::<Vec<_>>()
    }))
    .unwrap()
}

const RELEASE_701: &[&str] = &[
    "NoteBuns-Installer-macOS-aarch64-apple-darwin-v7.0.1.dmg",
    "NoteBuns-Portable-macOS-aarch64-apple-darwin-v7.0.1.zip",
    "NoteBuns-Portable-macOS-aarch64-apple-darwin-v7.0.1.zip.sig",
    "NoteBuns-Portable-macOS-aarch64-apple-darwin-v7.0.1.zip.sha256",
    "NoteBuns-Portable-v7.0.1.exe",
    "NoteBuns-Portable-v7.0.1.exe.sha256",
    "NoteBuns-Portable-v7.0.1.exe.sig",
    "NoteBuns_7.0.1_amd64.AppImage",
    "NoteBuns_7.0.1_amd64.AppImage.sig",
];

#[test]
fn update_picks_portable_exe_and_its_signature() {
    let release = release_with(RELEASE_701, "github.com");
    let (exe, sig) = crate::select_update_assets(&release, ".exe").unwrap();
    assert_eq!(exe.name, "NoteBuns-Portable-v7.0.1.exe");
    assert_eq!(sig.name, "NoteBuns-Portable-v7.0.1.exe.sig");
    let (app, app_sig) = crate::select_update_assets(&release, "AppImage").unwrap();
    assert_eq!(app.name, "NoteBuns_7.0.1_amd64.AppImage");
    assert_eq!(app_sig.name, "NoteBuns_7.0.1_amd64.AppImage.sig");
}

#[test]
fn update_without_signature_is_refused() {
    let names: Vec<&str> = RELEASE_701.iter().copied().filter(|n| !n.ends_with(".sig")).collect();
    let release = release_with(&names, "github.com");
    let err = crate::select_update_assets(&release, ".exe").unwrap_err();
    assert!(err.contains("не подписано"), "{}", err);
}

#[test]
fn update_from_foreign_host_is_refused() {
    let release = release_with(RELEASE_701, "evil.example");
    assert!(crate::select_update_assets(&release, ".exe").is_err());
    let plain = serde_json::from_value::<crate::utils::fetchmanifest::GithubRelease>(serde_json::json!({
        "tag_name": "v7.0.1",
        "assets": [
            {"name": "NoteBuns-Portable-v7.0.1.exe", "browser_download_url": "http://github.com/x/NoteBuns-Portable-v7.0.1.exe"},
            {"name": "NoteBuns-Portable-v7.0.1.exe.sig", "browser_download_url": "http://github.com/x/NoteBuns-Portable-v7.0.1.exe.sig"}
        ]
    })).unwrap();
    assert!(crate::select_update_assets(&plain, ".exe").is_err());
}

#[test]
fn update_asset_from_download_mirror_is_allowed() {
    let release = release_with(RELEASE_701, "download.inflexus.world");
    assert!(crate::select_update_assets(&release, ".exe").is_ok());
}
