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

/// Distros the person added themselves. Kept beside the machine data so they
/// survive updates and can be removed without touching the built-in list.
fn custom_path() -> std::path::PathBuf {
    store::data_dir().join("custom-distros.json")
}

fn load_custom() -> Vec<Distro> {
    std::fs::read_to_string(custom_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_custom(list: &[Distro]) -> Result<(), String> {
    std::fs::create_dir_all(store::data_dir()).map_err(|e| e.to_string())?;
    std::fs::write(
        custom_path(),
        serde_json::to_string_pretty(list).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_catalog() -> Vec<Distro> {
    let mut list: Vec<Distro> = serde_json::from_str(CATALOG).unwrap_or_default();
    // Custom entries come first: they are the ones the person just added.
    let mut custom = load_custom();
    custom.extend(list.drain(..));
    custom
}

/// Add any Linux ISO to the catalog. CachyOS, Bazzite, Nobara, Qubes or some
/// distribution that did not exist last month all work the same way.
#[tauri::command]
pub fn add_custom_distro(mut distro: Distro) -> Result<Distro, String> {
    distro.id = if distro.id.trim().is_empty() {
        let slug: String = distro
            .name
            .to_lowercase()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        format!("custom-{}", slug.trim_matches('-'))
    } else {
        distro.id.clone()
    };
    if distro.url.trim().is_empty() {
        return Err("An ISO URL is required".into());
    }
    if distro.filename.trim().is_empty() {
        distro.filename = distro
            .url
            .split('/')
            .next_back()
            .unwrap_or("image.iso")
            .to_string();
    }
    distro.kind = "iso".into();
    if distro.name.trim().is_empty() {
        return Err("A name is required".into());
    }
    if distro.description.trim().is_empty() {
        distro.description = format!("{} {} — added by you.", distro.name, distro.version);
    }
    if distro.homepage.trim().is_empty() {
        distro.homepage = "https://www.google.com/search?q=Linux".into();
    }
    if distro.accent.trim().is_empty() || !distro.accent.starts_with('#') {
        distro.accent = "#8a8a93".into();
    }
    distro.memory_mb = distro.memory_mb.max(1024);
    distro.disk_gb = distro.disk_gb.max(8);

    let mut custom = load_custom();
    if let Some(existing) = custom.iter_mut().find(|d| d.id == distro.id) {
        *existing = distro.clone();
    } else {
        custom.insert(0, distro.clone());
    }
    save_custom(&custom)?;
    Ok(distro)
}

#[tauri::command]
pub fn remove_custom_distro(id: String) -> Result<(), String> {
    let mut custom = load_custom();
    custom.retain(|d| d.id != id);
    save_custom(&custom)
}

/// Drop every distro the person added. Used by the full reset.
pub fn clear_custom() -> Result<usize, String> {
    let list = load_custom();
    save_custom(&[])?;
    Ok(list.len())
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
