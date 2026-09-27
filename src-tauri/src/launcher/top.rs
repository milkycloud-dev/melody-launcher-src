pub const TOP_MIRRORS: &[&str] = &["https://download.inflexus.world/stats/top.json"];

#[tauri::command]
pub async fn fetch_top(mirrors: Vec<String>) -> serde_json::Value {
    let Ok(client) = crate::utils::fetchmanifest::build_client() else {
        return serde_json::Value::Null;
    };
    let list = crate::utils::mirrors::resolve_mirrors(&mirrors, TOP_MIRRORS);
    let ts = crate::utils::mirrors::cache_buster();
    match crate::utils::mirrors::fetch_first_available(&client, &list, ts).await {
        Some((_, body)) => serde_json::from_str(&body).unwrap_or(serde_json::Value::Null),
        None => serde_json::Value::Null,
    }
}
