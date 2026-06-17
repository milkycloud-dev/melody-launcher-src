use reqwest::Client;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::Mutex;
use regex::Regex;

#[derive(Debug, Clone)]
pub struct ScrapedFile {
    pub url: String,
    pub size: u64, // Approximate size from Apache, or 0 if unknown
    pub rel_path: String,
}

pub fn scrape_directory_recursive(
    client: Arc<Client>,
    base_url: String,
    current_url: String,
    rel_dir: String,
    results: Arc<Mutex<Vec<ScrapedFile>>>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), String>> + Send>> {
    Box::pin(async move {
        let resp = client
            .get(&current_url)
            .send()
            .await
            .map_err(|e| format!("GET {}: {}", current_url, e))?;

        if !resp.status().is_success() {
            return Ok(());
        }

        let html = resp
            .text()
            .await
            .map_err(|e| format!("Read text {}: {}", current_url, e))?;

        let re = Regex::new(r#"<a href="([^"]+)">"#).unwrap();
        let mut tasks = Vec::new();

        for cap in re.captures_iter(&html) {
            let href = &cap[1];
            if href.starts_with('?') || href.starts_with('/') || href == "../" {
                continue;
            }

            let full_url = format!("{}{}", current_url, href);
            let mut child_rel = rel_dir.to_string();
            if !child_rel.is_empty() && !child_rel.ends_with('/') {
                child_rel.push('/');
            }
            child_rel.push_str(href);

            if href.ends_with('/') {
                let c_client = Arc::clone(&client);
                let c_base = base_url.to_string();
                let c_res = Arc::clone(&results);
                let c_rel = child_rel.trim_end_matches('/').to_string();
                
                tasks.push(tokio::spawn(async move {
                    let _ = scrape_directory_recursive(c_client, c_base, full_url, c_rel, c_res).await;
                }));
            } else {
                let mut res = results.lock().await;
                res.push(ScrapedFile {
                    url: full_url,
                    size: 0,
                    rel_path: child_rel,
                });
            }
        }

        for t in tasks {
            let _ = t.await;
        }

        Ok(())
    })
}

pub async fn scrape_all(client: Arc<Client>, base_url: &str) -> Result<Vec<ScrapedFile>, String> {
    let results = Arc::new(Mutex::new(Vec::new()));
    
    // Scrape key directories concurrently (exclude libraries/ and versions/ which are too large/nested and covered by index.json)
    let dirs = ["mods/", "config/", "resourcepacks/", "shaderpacks/", "fancymenu_data/"];
    let mut tasks = Vec::new();

    for dir in dirs {
        let full_url = format!("{}{}", base_url, dir);
        let c_client = Arc::clone(&client);
        let c_base = base_url.to_string();
        let c_res = Arc::clone(&results);
        let c_rel = dir.trim_end_matches('/').to_string();

        tasks.push(tokio::spawn(async move {
            let _ = scrape_directory_recursive(c_client, c_base, full_url, c_rel, c_res).await;
        }));
    }

    for t in tasks {
        let _ = t.await;
    }

    let res = results.lock().await;
    Ok(res.clone())
}
