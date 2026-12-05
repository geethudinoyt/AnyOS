use crate::store;
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

#[derive(Serialize, Deserialize, Clone)]
pub struct Distro {
    pub id: String,
    pub name: String,
    pub version: String,
    pub family: String,
    pub category: String,
    pub kind: String,
    pub desktop: String,
    pub accent: String,
    pub description: String,
    pub homepage: String,
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub sha256: String,
    pub size_mb: u64,
    pub memory_mb: u32,
    pub disk_gb: u32,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub verified: bool,
}

const CATALOG: &str = include_str!("../catalog.json");

#[tauri::command]
pub fn get_catalog() -> Vec<Distro> {
    serde_json::from_str(CATALOG).unwrap_or_default()
}

#[derive(Serialize, Clone)]
pub struct Progress {
    pub filename: String,
    pub downloaded: u64,
    pub total: u64,
}

/// Download a distro image into the shared image cache, verify it, and return
/// the absolute path. Emits `anyos://download` progress events.
#[tauri::command]
pub async fn prepare_image(
    app: tauri::AppHandle,
    url: String,
    filename: String,
    sha256: String,
) -> Result<String, String> {
    use tauri::Emitter;
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let path = store::images_dir().join(&filename);
    if path.exists() {
        return Ok(path.display().to_string());
    }
    let part = store::images_dir().join(format!("{filename}.part"));
    let _ = std::fs::remove_file(&part);

    let resp = reqwest::get(&url).await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {url}", resp.status()));
    }
    let total = resp.content_length().unwrap_or(0);
    let mut file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    let mut downloaded: u64 = 0;
    let mut last = 0u64;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| e.to_string())?;
        file.write_all(&chunk).map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        if downloaded - last >= 4 * 1024 * 1024 || (total > 0 && downloaded == total) {
            last = downloaded;
            let _ = app.emit(
                "anyos://download",
                Progress {
                    filename: filename.clone(),
                    downloaded,
                    total,
                },
            );
        }
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);

    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;

    if !sha256.is_empty() {
        let actual = sha256_file(&path).map_err(|e| e.to_string())?;
        if !actual.eq_ignore_ascii_case(&sha256) {
            let _ = std::fs::remove_file(&path);
            return Err(format!("checksum mismatch: expected {sha256}, got {actual}"));
        }
    }

    Ok(path.display().to_string())
}

fn sha256_file(path: &std::path::Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}
