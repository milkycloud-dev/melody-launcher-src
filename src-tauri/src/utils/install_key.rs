use base64::{engine::general_purpose::STANDARD as B64, engine::general_purpose::URL_SAFE_NO_PAD as B64URL, Engine};
use ed25519_dalek::{Signer, SigningKey};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

#[derive(Serialize, Deserialize)]
struct StoredKey {
    seed: String,
    created: u64,
}

static KEY: OnceLock<SigningKey> = OnceLock::new();

fn key_path() -> Option<std::path::PathBuf> {
    let dir = dirs::data_local_dir()?.join("NoteBuns");
    std::fs::create_dir_all(&dir).ok()?;
    Some(dir.join("install_key.json"))
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn load_or_create() -> SigningKey {
    let path = key_path();
    if let Some(stored) = path
        .as_ref()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|t| serde_json::from_str::<StoredKey>(&t).ok())
    {
        if let Ok(bytes) = B64.decode(stored.seed.trim()) {
            if let Ok(seed) = <[u8; 32]>::try_from(bytes.as_slice()) {
                return SigningKey::from_bytes(&seed);
            }
        }
    }

    let mut seed = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut seed);
    let key = SigningKey::from_bytes(&seed);
    if let Some(path) = path {
        let stored = StoredKey { seed: B64.encode(seed), created: unix_now() };
        if let Ok(json) = serde_json::to_string(&stored) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(&tmp, &path);
            }
        }
    }
    tracing::info!("[Install] Создан ключ установки");
    key
}

fn key() -> &'static SigningKey {
    KEY.get_or_init(load_or_create)
}

pub fn public_key() -> String {
    B64URL.encode(key().verifying_key().to_bytes())
}

pub fn signed_message(method: &str, path_and_query: &str, ts: u64, nonce: &str, body: &[u8]) -> String {
    format!(
        "nb-v1\n{}\n{}\n{}\n{}\n{}",
        method.to_uppercase(),
        path_and_query,
        ts,
        nonce,
        hex::encode(Sha256::digest(body))
    )
}

pub fn headers_for(method: &str, url: &str, body: &[u8]) -> Vec<(&'static str, String)> {
    let path_and_query = match url::Url::parse(url) {
        Ok(u) => match u.query() {
            Some(q) => format!("{}?{}", u.path(), q),
            None => u.path().to_string(),
        },
        Err(_) => return Vec::new(),
    };
    let ts = unix_now();
    let mut nonce_bytes = [0u8; 16];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = hex::encode(nonce_bytes);
    let message = signed_message(method, &path_and_query, ts, &nonce, body);
    let signature = B64URL.encode(key().sign(message.as_bytes()).to_bytes());
    vec![
        ("X-NB-Key", public_key()),
        ("X-NB-Ts", ts.to_string()),
        ("X-NB-Nonce", nonce),
        ("X-NB-Sig", signature),
    ]
}

pub fn apply(builder: reqwest::RequestBuilder, method: &str, url: &str, body: &[u8]) -> reqwest::RequestBuilder {
    headers_for(method, url, body)
        .into_iter()
        .fold(builder, |b, (name, value)| b.header(name, value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signature, VerifyingKey};

    #[test]
    fn headers_verify_against_public_key() {
        let body = br#"{"nick":"Tester"}"#;
        let url = "https://auth.inflexus.world/api/v1/session?x=1";
        let headers = headers_for("post", url, body);
        let get = |name: &str| headers.iter().find(|(n, _)| *n == name).unwrap().1.clone();

        let public = B64URL.decode(get("X-NB-Key")).unwrap();
        let key = VerifyingKey::from_bytes(&public.try_into().unwrap()).unwrap();
        let sig = B64URL.decode(get("X-NB-Sig")).unwrap();
        let signature = Signature::from_bytes(&sig.try_into().unwrap());
        let message = signed_message(
            "POST",
            "/api/v1/session?x=1",
            get("X-NB-Ts").parse().unwrap(),
            &get("X-NB-Nonce"),
            body,
        );
        assert!(key.verify_strict(message.as_bytes(), &signature).is_ok());
        assert!(key
            .verify_strict(signed_message("POST", "/api/v1/session/revoke?x=1", 0, "n", body).as_bytes(), &signature)
            .is_err());
    }

    #[test]
    fn nonce_changes_every_request() {
        let a = headers_for("GET", "https://auth.inflexus.world/x", b"");
        let b = headers_for("GET", "https://auth.inflexus.world/x", b"");
        assert_ne!(a[2].1, b[2].1);
    }
}

#[cfg(test)]
mod cross_check {
    #[test]
    #[ignore]
    fn dump_signed_request_for_gate_check() {
        let body = br#"{"nick":"Tester","hwid":"ABCD-1234","version":"7.0.0"}"#;
        let url = "https://auth.inflexus.world/api/v1/session";
        let headers = super::headers_for("POST", url, body);
        let map: std::collections::HashMap<&str, String> = headers.into_iter().collect();
        let out = serde_json::json!({ "headers": map, "body": String::from_utf8_lossy(body), "path": "/api/v1/session" });
        let path = std::env::temp_dir().join("nb_signed_request.json");
        std::fs::write(&path, out.to_string()).unwrap();
        println!("{}", path.display());
    }
}
