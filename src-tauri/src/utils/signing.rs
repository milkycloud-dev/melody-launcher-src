use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, VerifyingKey};
use serde::Deserialize;

pub type TrustedKeys = [(&'static str, &'static str)];

pub const CONTENT_KEYS: &TrustedKeys = &[
    ("content-2026-09", "AxuEDEgNS1koC9Pje0NKNgKmYJjp8sj4CUpf6nEY+j4="),
    ("content-reserve", "yjy+4QGP1dDqLTtJdYlhj/DP9I3Qsj7NCYHueHVrZ5E="),
];

pub const WHITELIST_KEYS: &TrustedKeys = &[
    ("whitelist-2026-09", "PUyeIUNqHb3Tc7mBrqTVLTF79wP0sWOwylIG1nRGhEs="),
    ("whitelist-reserve", "1ijwImx6O9fLx+iAPjO82aNoI4M83UvhX0hAKSNy3tU="),
];

pub const RELEASE_KEYS: &TrustedKeys = &[
    ("release-2026-09", "YUreqwbH0FglNDG5ghGNKelZqEZVbYUP2ny2kEwBMus="),
    ("release-reserve", "INnIH9r3Sakby5Nk4TJ+sIALdZX88eJKWoGTWua8GeY="),
];

#[derive(Deserialize, Debug)]
pub struct DetachedSignature {
    #[serde(default)]
    pub alg: String,
    #[serde(default)]
    pub kid: String,
    pub sig: String,
}

fn verifying_key(public_b64: &str) -> Result<VerifyingKey, String> {
    let bytes = B64
        .decode(public_b64.trim())
        .map_err(|e| format!("ключ не base64: {}", e))?;
    let raw: [u8; 32] = bytes
        .as_slice()
        .try_into()
        .map_err(|_| "ключ должен быть 32 байта".to_string())?;
    VerifyingKey::from_bytes(&raw).map_err(|e| format!("ключ не разобран: {}", e))
}
pub fn verify(
    keys: &[(&str, &str)],
    message: &[u8],
    kid: &str,
    sig_b64: &str,
) -> Result<String, String> {
    let sig_bytes = B64
        .decode(sig_b64.trim())
        .map_err(|e| format!("подпись не base64: {}", e))?;
    let sig_raw: [u8; 64] = sig_bytes
        .as_slice()
        .try_into()
        .map_err(|_| "подпись должна быть 64 байта".to_string())?;
    let signature = Signature::from_bytes(&sig_raw);

    let wanted = kid.trim();
    let mut tried = 0;
    for (name, public) in keys {
        if !wanted.is_empty() && *name != wanted {
            continue;
        }
        tried += 1;
        let Ok(key) = verifying_key(public) else { continue };
        if key.verify_strict(message, &signature).is_ok() {
            return Ok((*name).to_string());
        }
    }

    if tried == 0 {
        Err(format!("неизвестный ключ подписи «{}»", wanted))
    } else {
        Err("подпись не сошлась".to_string())
    }
}
pub fn verify_detached(
    keys: &[(&str, &str)],
    message: &[u8],
    signature_file: &str,
) -> Result<String, String> {
    let parsed: DetachedSignature = serde_json::from_str(signature_file)
        .map_err(|e| format!("файл подписи не разобран: {}", e))?;
    if !parsed.alg.is_empty() && parsed.alg != "ed25519" {
        return Err(format!("алгоритм {} не поддерживается", parsed.alg));
    }
    verify(keys, message, &parsed.kid, &parsed.sig)
}
#[derive(Deserialize, Debug)]
struct ReleaseSignature {
    #[serde(default)]
    alg: String,
    #[serde(default)]
    kid: String,
    #[serde(default)]
    file: String,
    sig: String,
}

pub fn release_message(file_name: &str, bytes: &[u8]) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    format!("nb-release-v1\n{}\n{}", file_name, hex::encode(Sha256::digest(bytes))).into_bytes()
}

fn names_version(name: &str, version: &str) -> bool {
    let bytes = name.as_bytes();
    let mut start = 0;
    while let Some(pos) = name[start..].find(version) {
        let at = start + pos;
        let end = at + version.len();
        let before_ok = at == 0 || !(bytes[at - 1].is_ascii_digit() || bytes[at - 1] == b'.');
        let after_ok = match bytes.get(end) {
            None => true,
            Some(c) if c.is_ascii_digit() => false,
            Some(b'.') => !bytes.get(end + 1).map(|c| c.is_ascii_digit()).unwrap_or(false),
            Some(_) => true,
        };
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
    }
    false
}

pub fn verify_release(
    keys: &[(&str, &str)],
    bytes: &[u8],
    signature_file: &str,
    asset_name: &str,
    version: &str,
) -> Result<String, String> {
    let parsed: ReleaseSignature = serde_json::from_str(signature_file)
        .map_err(|e| format!("файл подписи не разобран: {}", e))?;
    if !parsed.alg.is_empty() && parsed.alg != "ed25519" {
        return Err(format!("алгоритм {} не поддерживается", parsed.alg));
    }
    if parsed.file != asset_name {
        return Err(format!("подпись выдана для «{}», а скачан «{}»", parsed.file, asset_name));
    }
    let bare = version.trim().trim_start_matches(['v', 'V']);
    if bare.is_empty() || !names_version(asset_name, bare) {
        return Err(format!("файл «{}» не относится к версии {}", asset_name, version));
    }
    verify(keys, &release_message(asset_name, bytes), &parsed.kid, &parsed.sig)
}

pub fn signature_url(url: &str) -> String {
    let base = url.split(['?', '#']).next().unwrap_or(url);
    format!("{}.sig", base)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_key(seed: u8) -> (SigningKey, String) {
        let signing = SigningKey::from_bytes(&[seed; 32]);
        let public = B64.encode(signing.verifying_key().to_bytes());
        (signing, public)
    }

    fn signature_json(signing: &SigningKey, kid: &str, message: &[u8]) -> String {
        let sig = B64.encode(signing.sign(message).to_bytes());
        format!(r#"{{"v":1,"alg":"ed25519","kid":"{}","sig":"{}"}}"#, kid, sig)
    }

    #[test]
    fn right_key_is_accepted_and_named() {
        let (signing, public) = test_key(7);
        let keys = [("main", public.as_str())];
        let file = signature_json(&signing, "main", b"index body");
        assert_eq!(verify_detached(&keys, b"index body", &file).unwrap(), "main");
    }

    #[test]
    fn changed_body_is_refused() {
        let (signing, public) = test_key(7);
        let keys = [("main", public.as_str())];
        let file = signature_json(&signing, "main", b"index body");
        assert!(verify_detached(&keys, b"index body!", &file).is_err());
    }

    #[test]
    fn stranger_key_is_refused() {
        let (_, public) = test_key(7);
        let (stranger, _) = test_key(9);
        let keys = [("main", public.as_str())];
        let file = signature_json(&stranger, "main", b"body");
        assert!(verify_detached(&keys, b"body", &file).is_err());
    }

    #[test]
    fn reserve_key_works_without_release() {
        let (_, main_public) = test_key(1);
        let (reserve, reserve_public) = test_key(2);
        let keys = [("main", main_public.as_str()), ("reserve", reserve_public.as_str())];
        let file = signature_json(&reserve, "reserve", b"body");
        assert_eq!(verify_detached(&keys, b"body", &file).unwrap(), "reserve");
    }

    #[test]
    fn kid_pointing_to_other_key_is_refused() {
        let (main, main_public) = test_key(1);
        let (_, reserve_public) = test_key(2);
        let keys = [("main", main_public.as_str()), ("reserve", reserve_public.as_str())];
        let file = signature_json(&main, "reserve", b"body");
        assert!(verify_detached(&keys, b"body", &file).is_err());
    }

    #[test]
    fn unknown_kid_is_named_in_error() {
        let (signing, public) = test_key(1);
        let keys = [("main", public.as_str())];
        let file = signature_json(&signing, "old-2026-08", b"body");
        let err = verify_detached(&keys, b"body", &file).unwrap_err();
        assert!(err.contains("old-2026-08"));
    }

    #[test]
    fn garbage_signature_file_is_refused() {
        let (_, public) = test_key(1);
        let keys = [("main", public.as_str())];
        assert!(verify_detached(&keys, b"body", "not json").is_err());
        assert!(verify_detached(&keys, b"body", r#"{"sig":"AAAA"}"#).is_err());
        assert!(verify_detached(&keys, b"body", r#"{"alg":"rsa","sig":"AAAA"}"#).is_err());
    }

    #[test]
    fn signature_url_drops_query() {
        assert_eq!(
            signature_url("https://a.example/live.json?t=5"),
            "https://a.example/live.json.sig"
        );
        assert_eq!(
            signature_url("https://a.example/cloud/index_v3.json"),
            "https://a.example/cloud/index_v3.json.sig"
        );
    }

    fn release_sig(signing: &SigningKey, kid: &str, file: &str, bytes: &[u8]) -> String {
        let sig = B64.encode(signing.sign(&release_message(file, bytes)).to_bytes());
        format!(r#"{{"v":1,"alg":"ed25519","kid":"{}","file":"{}","sig":"{}"}}"#, kid, file, sig)
    }

    #[test]
    fn release_signed_for_this_file_and_version_is_accepted() {
        let (signing, public) = test_key(3);
        let keys = [("release", public.as_str())];
        let name = "NoteBuns-Portable-v7.0.1.exe";
        let sig = release_sig(&signing, "release", name, b"exe bytes");
        assert_eq!(verify_release(&keys, b"exe bytes", &sig, name, "v7.0.1").unwrap(), "release");
        assert!(verify_release(&keys, b"exe bytes", &sig, name, "7.0.1").is_ok());
    }

    #[test]
    fn old_signed_release_cannot_pose_as_new_version() {
        let (signing, public) = test_key(3);
        let keys = [("release", public.as_str())];
        let old = "NoteBuns-Portable-v7.0.0.exe";
        let sig = release_sig(&signing, "release", old, b"old exe");
        assert!(verify_release(&keys, b"old exe", &sig, old, "v7.0.5").is_err());
        assert!(verify_release(&keys, b"old exe", &sig, "NoteBuns-Portable-v7.0.5.exe", "v7.0.5").is_err());
    }

    #[test]
    fn version_must_stand_alone_in_name() {
        assert!(names_version("NoteBuns-Portable-v7.0.1.exe", "7.0.1"));
        assert!(names_version("NoteBuns_7.0.1_amd64.AppImage", "7.0.1"));
        assert!(!names_version("NoteBuns-Portable-v7.0.10.exe", "7.0.1"));
        assert!(!names_version("NoteBuns-Portable-v17.0.1.exe", "7.0.1"));
        assert!(!names_version("NoteBuns-Portable-v7.0.1.2.exe", "7.0.1"));
    }

    #[test]
    fn release_with_other_bytes_is_refused() {
        let (signing, public) = test_key(3);
        let keys = [("release", public.as_str())];
        let name = "NoteBuns_7.0.1_amd64.AppImage";
        let sig = release_sig(&signing, "release", name, b"good");
        assert!(verify_release(&keys, b"evil", &sig, name, "7.0.1").is_err());
        assert!(verify_release(&keys, b"good", &sig, name, "7.0.1").is_ok());
    }

    #[test]
    fn content_key_cannot_sign_releases() {
        let (content, content_public) = test_key(4);
        let (_, release_public) = test_key(5);
        let keys = [("release", release_public.as_str())];
        let _ = content_public;
        let name = "NoteBuns-Portable-v7.0.1.exe";
        let sig = release_sig(&content, "release", name, b"exe");
        assert!(verify_release(&keys, b"exe", &sig, name, "7.0.1").is_err());
    }

    #[test]
    fn embedded_keys_parse() {
        for keys in [CONTENT_KEYS, WHITELIST_KEYS, RELEASE_KEYS] {
            assert_eq!(keys.len(), 2);
            for (kid, public) in keys {
                assert!(verifying_key(public).is_ok(), "ключ {} не разобран", kid);
            }
        }
    }
}

#[cfg(test)]
mod release_key_check {
    #[test]
    #[ignore]
    fn ci_script_signature_matches_embedded_release_key() {
        let dir = std::env::var("NB_SELFTEST_DIR").expect("NB_SELFTEST_DIR");
        let name = "NoteBuns-Portable-v0.0.0.exe";
        let bytes = std::fs::read(std::path::Path::new(&dir).join(name)).unwrap();
        let sig = std::fs::read_to_string(std::path::Path::new(&dir).join(format!("{}.sig", name))).unwrap();
        let kid = super::verify_release(super::RELEASE_KEYS, &bytes, &sig, name, "v0.0.0").unwrap();
        assert_eq!(kid, "release-2026-09");
        let mut tampered = bytes.clone();
        tampered[0] ^= 1;
        assert!(super::verify_release(super::RELEASE_KEYS, &tampered, &sig, name, "v0.0.0").is_err());
        assert!(crate::verify_update_bytes(&bytes, &sig, name, "v0.0.0").is_ok());
        println!("ключ CI и ключ лаунчера совпадают: {}", kid);
    }
}
