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
    #[serde(default)]
    pub sha512: String,
    pub size_mb: u64,
    pub memory_mb: u32,
    pub disk_gb: u32,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub verified: bool,
    /// Firmware the guest needs: empty/"bios" for the default SeaBIOS boot,
    /// "uefi" for UEFI-only installer media (OVMF pflash via the engine).
    #[serde(default)]
    pub firmware: String,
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

#[derive(Serialize, Clone, Debug)]
pub struct CachedImage {
    pub filename: String,
    pub size_bytes: u64,
}

/// Images already downloaded into the shared cache, so the UI can offer to
/// reuse them for another machine without downloading again.
#[tauri::command]
pub fn cached_images() -> Vec<CachedImage> {
    let dir = store::images_dir();
    let mut out: Vec<CachedImage> = std::fs::read_dir(&dir)
        .map(|entries| {
            entries
                .flatten()
                .filter_map(|entry| {
                    let name = entry.file_name().to_string_lossy().to_string();
                    safe_image_filename(&name)?;
                    let meta = entry.metadata().ok()?;
                    if !meta.is_file() {
                        return None;
                    }
                    Some(CachedImage {
                        filename: name,
                        size_bytes: meta.len(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a, b| a.filename.cmp(&b.filename));
    out
}

#[tauri::command]
pub fn get_catalog() -> Vec<Distro> {
    let mut list: Vec<Distro> = serde_json::from_str(CATALOG).unwrap_or_default();
    // Custom entries come first: they are the ones the person just added.
    let mut custom = load_custom();
    custom.append(&mut list);
    custom
}

/// A file name that is safe to place inside the image cache on every platform.
/// The UI never gets to choose a path — only a single name without separators.
pub fn safe_image_filename(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 160 || name.starts_with('.') || name.contains("..") {
        return None;
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '+'))
    {
        return None;
    }
    let lower = name.to_ascii_lowercase();
    if [".iso", ".img", ".qcow2", ".raw", ".xz", ".zst"]
        .iter()
        .any(|ext| lower.ends_with(ext))
    {
        Some(name.to_string())
    } else {
        None
    }
}

fn safe_distro_id(raw: &str, name: &str) -> String {
    let source = if raw.trim().is_empty() { name } else { raw };
    let mut slug: String = source
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-').to_string();
    let slug: String = slug.chars().take(52).collect();
    if slug.is_empty() {
        format!("custom-{}", uuid::Uuid::new_v4().simple())
    } else {
        format!("custom-{slug}")
    }
}

/// Add any Linux ISO to the catalog. CachyOS, Bazzite, Nobara, Qubes or some
/// distribution that did not exist last month all work the same way.
#[tauri::command]
pub fn add_custom_distro(mut distro: Distro) -> Result<Distro, String> {
    distro.name = distro.name.trim().chars().take(80).collect();
    if distro.name.is_empty() {
        return Err("A name is required".into());
    }
    distro.version = distro.version.trim().chars().take(40).collect();
    distro.id = safe_distro_id(&distro.id, &distro.name);

    let raw_url = distro.url.trim().to_string();
    let parsed = reqwest::Url::parse(&raw_url)
        .map_err(|_| "Enter a complete https:// link to the ISO file.".to_string())?;
    if parsed.scheme() != "https" || parsed.host_str().unwrap_or("").is_empty() {
        return Err("For your safety, custom distro links must start with https://".into());
    }
    distro.url = parsed.to_string();

    if distro.filename.trim().is_empty() {
        let from_url = url_file_name(&distro.url);
        distro.filename = safe_image_filename(from_url)
            .ok_or("The link does not end in a normal .iso, .img or .qcow2 file name. Rename the file or use a direct link.")?;
    } else {
        distro.filename = safe_image_filename(&distro.filename)
            .ok_or("The file name can only contain letters, numbers, dots, dashes and underscores, and must end in .iso, .img or .qcow2.")?;
    }

    distro.kind = "iso".into();
    distro.description = format!("{} {} — added by you.", distro.name, distro.version);
    if distro.homepage.trim().is_empty() {
        distro.homepage = parsed
            .host_str()
            .map(|h| format!("https://{h}"))
            .unwrap_or_else(|| "https://www.google.com/search?q=Linux".into());
    } else {
        let home = distro.homepage.trim().to_string();
        distro.homepage = if home.starts_with("https://") || home.starts_with("http://") {
            home
        } else {
            format!("https://{home}")
        };
    }
    if distro.accent.trim().is_empty() || !distro.accent.starts_with('#') {
        distro.accent = "#8a8a93".into();
    }
    distro.sha256 = distro.sha256.trim().to_ascii_lowercase();
    if !distro.sha256.is_empty()
        && (distro.sha256.len() != 64 || !distro.sha256.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("A SHA-256 must be exactly 64 hexadecimal characters (0-9, a-f).".into());
    }
    distro.sha512 = distro.sha512.trim().to_ascii_lowercase();
    if !distro.sha512.is_empty()
        && (distro.sha512.len() != 128 || !distro.sha512.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("A SHA-512 must be exactly 128 hexadecimal characters (0-9, a-f).".into());
    }
    distro.memory_mb = distro.memory_mb.clamp(1024, 65_536);
    distro.disk_gb = distro.disk_gb.clamp(8, 512);
    distro.size_mb = distro.size_mb.min(1024 * 1024);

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

/// Serialises image downloads so two clicks for the same distro cannot write
/// into the same `.part` file at once and corrupt it.
static IMAGE_LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();

fn image_lock() -> &'static tokio::sync::Mutex<()> {
    IMAGE_LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
}

/// Download a distro image into the shared image cache, verify it, and return
/// the absolute path. Emits `anyos://download` progress events.
#[tauri::command]
pub async fn prepare_image(
    app: tauri::AppHandle,
    url: String,
    filename: String,
    sha256: String,
    sha512: String,
) -> Result<String, String> {
    use tauri::Emitter;
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let filename = safe_image_filename(&filename)
        .ok_or("That image has an unsafe or unsupported file name.")?;
    let sha256 = sha256.trim().to_ascii_lowercase();
    let sha512 = sha512.trim().to_ascii_lowercase();
    if !sha256.is_empty() && (sha256.len() != 64 || !sha256.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("The SHA-256 checksum is not valid.".into());
    }
    if sha256.is_empty()
        && !sha512.is_empty()
        && (sha512.len() != 128 || !sha512.chars().all(|c| c.is_ascii_hexdigit()))
    {
        return Err("The SHA-512 checksum is not valid.".into());
    }
    let parsed = reqwest::Url::parse(url.trim())
        .map_err(|_| "That download link is not valid.".to_string())?;
    if parsed.scheme() != "https" || parsed.host_str().unwrap_or("").is_empty() {
        return Err("Images can only be downloaded over https://".into());
    }
    let url = parsed.to_string();

    // Hold the lock for the whole operation: checking, downloading and
    // verifying one image must never overlap with itself.
    let _guard = image_lock().lock().await;
    let path = store::images_dir().join(&filename);
    if path.exists() {
        if sha256.is_empty() && sha512.is_empty() {
            return Ok(path.display().to_string());
        }
        if verify_image_file(&path, &sha256, &sha512) {
            return Ok(path.display().to_string());
        }
        // Corrupt or outdated cache entry: remove it and download cleanly.
        let _ = std::fs::remove_file(&path);
    }
    let part = store::images_dir().join(format!("{filename}.part"));
    let client = reqwest::Client::builder()
        .user_agent(format!("AnyOS/{}", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(25))
        .timeout(std::time::Duration::from_secs(12 * 60 * 60))
        .redirect(reqwest::redirect::Policy::limited(12))
        .build()
        .map_err(|e| e.to_string())?;

    let mut last_error = String::new();
    let mut complete = false;
    for attempt in 0..4u32 {
        let existing = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        let mut req = client.get(&url);
        if existing > 0 {
            req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
        }
        let resp = match req.send().await {
            Ok(r) => r,
            Err(e) => {
                last_error = format!("Network error: {e}");
                tokio::time::sleep(std::time::Duration::from_secs(1 + attempt as u64)).await;
                continue;
            }
        };
        let status = resp.status();
        let resume = existing > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
        if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
            last_error = format!("HTTP {status} for {url}");
            if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                tokio::time::sleep(std::time::Duration::from_secs(1 + attempt as u64)).await;
                continue;
            }
            break;
        }
        let total = if resume {
            existing.saturating_add(resp.content_length().unwrap_or(0))
        } else {
            resp.content_length().unwrap_or(0)
        };
        let mut file = match if resume {
            std::fs::OpenOptions::new().write(true).open(&part)
        } else {
            std::fs::File::create(&part)
        } {
            Ok(f) => f,
            Err(e) => return Err(format!("Could not write the image cache: {e}")),
        };
        if resume {
            use std::io::Seek;
            file.seek(std::io::SeekFrom::Start(existing))
                .map_err(|e| e.to_string())?;
        }
        let mut downloaded: u64 = if resume { existing } else { 0 };
        let mut last_emit = 0u64;
        let mut stream = resp.bytes_stream();
        let mut stream_error: Option<String> = None;
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(bytes) => {
                    if let Err(e) = file.write_all(&bytes) {
                        return Err(format!("Could not save the download: {e}"));
                    }
                    downloaded += bytes.len() as u64;
                    if downloaded - last_emit >= 4 * 1024 * 1024
                        || (total > 0 && downloaded >= total)
                    {
                        last_emit = downloaded;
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
                Err(e) => {
                    stream_error = Some(e.to_string());
                    break;
                }
            }
        }
        let _ = file.flush();
        drop(file);
        if let Some(err) = stream_error {
            last_error = format!("Connection interrupted: {err}");
            tokio::time::sleep(std::time::Duration::from_secs(1 + attempt as u64)).await;
            continue;
        }
        complete = true;
        break;
    }
    if !complete {
        return Err(format!(
            "The download did not finish. {last_error} You can press Get again to resume."
        ));
    }

    // Make sure the next run can never append to a finished file.
    std::fs::rename(&part, &path).map_err(|e| e.to_string())?;
    let _ = app.emit(
        "anyos://download",
        Progress {
            filename: filename.clone(),
            downloaded: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
            total: std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        },
    );

    if !sha256.is_empty() {
        let actual = sha256_file(&path).map_err(|e| e.to_string())?;
        if !actual.eq_ignore_ascii_case(&sha256) {
            // "current"/"latest" URLs change whenever the vendor rebuilds an
            // image, so a pinned hash goes stale and a perfectly good download
            // would be deleted forever. Ask the vendor for its own checksum
            // before rejecting the file: same host, same trust, current data.
            let vendor = vendor_checksum(&url, &filename, 64).await;
            if !vendor
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(&actual))
            {
                let _ = std::fs::remove_file(&path);
                return Err(format!(
                    "checksum mismatch: expected {sha256}, got {actual}. The image was removed; try again or add the distro from a different URL."
                ));
            }
        }
    } else if !sha512.is_empty() {
        let actual = sha512_file(&path).map_err(|e| e.to_string())?;
        if !actual.eq_ignore_ascii_case(&sha512) {
            // Debian and Alpine publish SHA512SUMS next to rolling cloud
            // images. Check the vendor's current list before rejecting a
            // freshly rebuilt image whose pinned hash moved on.
            let vendor = vendor_checksum(&url, &filename, 128).await;
            if !vendor
                .as_deref()
                .is_some_and(|v| v.eq_ignore_ascii_case(&actual))
            {
                let _ = std::fs::remove_file(&path);
                return Err(format!(
                    "checksum mismatch: expected {sha512}, got {actual}. The image was removed; try again."
                ));
            }
        }
    }

    Ok(path.display().to_string())
}

fn verify_image_file(path: &std::path::Path, sha256: &str, sha512: &str) -> bool {
    if !sha256.is_empty() {
        sha256_file(path)
            .map(|h| h.eq_ignore_ascii_case(sha256))
            .unwrap_or(false)
    } else if !sha512.is_empty() {
        sha512_file(path)
            .map(|h| h.eq_ignore_ascii_case(sha512))
            .unwrap_or(false)
    } else {
        true
    }
}

fn sha512_file(path: &std::path::Path) -> anyhow::Result<String> {
    use sha2::{Digest, Sha512};
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha512::new();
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

/// The vendor's published SHA-256 for `filename`, if one can be found next to
/// the download URL. Handles the common `SHA256SUMS`-style files (Ubuntu,
/// Debian, Rocky, Alma, …) without a per-distro table.
fn is_hex_hash(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|b| b.is_ascii_hexdigit())
}

async fn fetch_checksum_text(client: &reqwest::Client, url: &str) -> Option<String> {
    let resp = client.get(url).send().await.ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let text = resp.text().await.ok()?;
    // Checksum sidecars are tiny; refuse an HTML error/listing page that some
    // mirrors return with HTTP 200 instead of treating it as a hash.
    (text.len() <= 512 * 1024).then_some(text)
}

/// First standalone hash of the requested length in a checksum sidecar.
fn bare_checksum(text: &str, hash_len: usize) -> Option<String> {
    text.split_whitespace()
        .map(|token| token.trim_start_matches('*').trim_matches('"'))
        .find(|token| is_hex_hash(token, hash_len))
        .map(str::to_ascii_lowercase)
}

/// Checksum file names advertised in a mirror's directory listing. Rolling
/// vendors such as Fedora put their hash in a versioned `*-CHECKSUM` file, so
/// the generic names above are not enough once a pinned hash goes stale.
fn checksum_links_from_listing(html: &str, remote: &str) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let bytes = html.as_bytes();
    let mut out: Vec<String> = Vec::new();
    let mut idx = 0usize;
    while let Some(rel) = lower[idx..].find("href=") {
        let mut p = idx + rel + 5;
        while p < bytes.len() && matches!(bytes[p], b' ' | b'\t' | b'\r' | b'\n') {
            p += 1;
        }
        if p >= bytes.len() {
            break;
        }
        let quote = bytes[p] as char;
        if quote != '"' && quote != '\'' {
            idx = p + 1;
            continue;
        }
        let start = p + 1;
        let Some(end_rel) = html[start..].find(quote) else {
            break;
        };
        let end = start + end_rel;
        let raw = html[start..end].replace("&amp;", "&");
        idx = end + 1;
        let name = raw.split(['?', '#']).next().unwrap_or("").trim();
        if name.is_empty() || name.contains('/') || name.contains('\\') || name.starts_with("..") {
            continue;
        }
        let lname = name.to_ascii_lowercase();
        if lname == remote.to_ascii_lowercase()
            || lname.ends_with(".asc")
            || lname.ends_with(".sig")
            || lname.ends_with(".gpg")
            || lname.ends_with(".minisig")
        {
            continue;
        }
        let checksum_like = lname.contains("checksum")
            || lname.contains("sha256")
            || lname.contains("sha512")
            || lname.contains("sums");
        if checksum_like
            && !out
                .iter()
                .any(|existing| existing.eq_ignore_ascii_case(name))
        {
            out.push(name.to_string());
        }
    }
    out.sort_by_key(|name| {
        let l = name.to_ascii_lowercase();
        if l == "checksum" || l.starts_with("sha256sums") || l.starts_with("sha512sums") {
            0
        } else {
            1
        }
    });
    out
}

async fn vendor_checksum(url: &str, filename: &str, hash_len: usize) -> Option<String> {
    let base = url.rsplit_once('/')?.0;
    // The vendor's checksum file lists the name from the URL, which is often
    // not the name AnyOS stores the image under.
    let remote = url_file_name(url);
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .ok()?;
    let names: &[&str] = if hash_len == 128 {
        &[
            "SHA512SUMS",
            "SHA512SUMS.txt",
            "sha512sums.txt",
            "SHA512SUM",
            "CHECKSUM.sha512",
            "checksums.txt",
        ]
    } else {
        &[
            "SHA256SUMS",
            "SHA256SUMS.txt",
            "sha256sums.txt",
            "SHA256SUM",
            "CHECKSUM",
            "CHECKSUM.sha256",
            "checksums.txt",
        ]
    };
    for name in names {
        if let Some(text) = fetch_checksum_text(&client, &format!("{base}/{name}")).await {
            if let Some(hash) = checksum_from_sums_len(&text, remote, hash_len)
                .or_else(|| checksum_from_sums_len(&text, filename, hash_len))
            {
                return Some(hash);
            }
        }
    }

    // Sidecar checksum files: Alpine publishes <image>.qcow2.sha512 with a
    // bare hash; other mirrors use .sha256 or .CHECKSUM next to the image.
    let ext = if hash_len == 128 { "sha512" } else { "sha256" };
    for suffix in [
        format!(".{ext}"),
        ".CHECKSUM".to_string(),
        ".checksum".to_string(),
    ] {
        if let Some(text) = fetch_checksum_text(&client, &format!("{url}{suffix}")).await {
            if let Some(hash) = checksum_from_sums_len(&text, remote, hash_len)
                .or_else(|| checksum_from_sums_len(&text, filename, hash_len))
                .or_else(|| bare_checksum(&text, hash_len))
            {
                return Some(hash);
            }
        }
    }

    // Versioned checksum files discovered from the mirror's directory listing
    // (for example Fedora's Fedora-Cloud-45-1.4-x86_64-CHECKSUM).
    if let Some(listing) = fetch_checksum_text(&client, &format!("{base}/")).await {
        let links = checksum_links_from_listing(&listing, remote);
        for name in links.into_iter().take(12) {
            if names.iter().any(|n| *n == name) {
                continue;
            }
            if let Some(text) = fetch_checksum_text(&client, &format!("{base}/{name}")).await {
                if let Some(hash) = checksum_from_sums_len(&text, remote, hash_len)
                    .or_else(|| checksum_from_sums_len(&text, filename, hash_len))
                {
                    return Some(hash);
                }
                if name.to_ascii_lowercase().ends_with(ext) {
                    if let Some(hash) = bare_checksum(&text, hash_len) {
                        return Some(hash);
                    }
                }
            }
        }
    }
    None
}

/// The file name at the end of a URL, without a query or fragment.
fn url_file_name(url: &str) -> &str {
    url.rsplit('/')
        .next()
        .unwrap_or(url)
        .split(['?', '#'])
        .next()
        .unwrap_or("")
}

/// Pull `filename`'s 64-character SHA-256 out of a SHA256SUMS-style file.
#[cfg(test)]
fn checksum_from_sums(text: &str, filename: &str) -> Option<String> {
    checksum_from_sums_len(text, filename, 64)
}

/// Pull `filename`'s hash of `hash_len` hex characters out of a checksum list.
/// Supports GNU coreutils lines (`<hash>  <file>`, `<hash> *<file>`) and BSD
/// lines (`SHA256 (<file>) = <hash>`, as used by Rocky Linux and Fedora).
fn checksum_from_sums_len(text: &str, filename: &str, hash_len: usize) -> Option<String> {
    for line in text.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(eq) = line.rfind('=') {
            let hash = line[eq + 1..].trim();
            if is_hex_hash(hash, hash_len) {
                let left = line[..eq].trim();
                if let (Some(open), Some(close)) = (left.find('('), left.rfind(')')) {
                    if close > open {
                        let file = left[open + 1..close].trim().trim_start_matches('*');
                        if file == filename || file.ends_with(&format!("/{filename}")) {
                            return Some(hash.to_ascii_lowercase());
                        }
                    }
                }
            }
        }
        // "<hash>  <file>" or "<hash> *<file>", sometimes prefixed with a path.
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(file)) = (parts.next(), parts.next()) else {
            continue;
        };
        let file = file.trim_start_matches('*');
        let matches = file == filename || file.ends_with(&format!("/{filename}"));
        if matches && is_hex_hash(hash, hash_len) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::{
        bare_checksum, checksum_from_sums, checksum_from_sums_len, checksum_links_from_listing,
    };

    const SUM: &str = "8b30889c4dd7210ebb9a875fb57ea0a678064afcbeea2c73fc921352dacf8757 *noble-server-cloudimg-amd64.img\n\
                       aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  other.iso";

    #[test]
    fn finds_the_matching_file() {
        assert_eq!(
            checksum_from_sums(SUM, "noble-server-cloudimg-amd64.img").as_deref(),
            Some("8b30889c4dd7210ebb9a875fb57ea0a678064afcbeea2c73fc921352dacf8757")
        );
    }

    #[test]
    fn finds_a_sha512_from_a_vendor_sums_file() {
        let hash = "4ed4ca0324d7467c10414767eb175df9f72e8e848c3d5fcc708de1809980fadbda640d108b25124ec2b575391229f24392d95e6ee3c7f4039f7c42dbf70ab4cd";
        let sums = format!("{hash}  debian-13-genericcloud-amd64.qcow2\n");
        assert_eq!(
            checksum_from_sums_len(&sums, "debian-13-genericcloud-amd64.qcow2", 128).as_deref(),
            Some(hash)
        );
        // A SHA-256 lookup must not accept the 128-character line.
        assert!(checksum_from_sums(&sums, "debian-13-genericcloud-amd64.qcow2").is_none());
    }

    #[test]
    fn does_not_match_a_similar_name() {
        assert_eq!(
            checksum_from_sums(SUM, "noble-server-cloudimg-arm64.img"),
            None
        );
    }

    #[test]
    fn rejects_a_non_hash_token() {
        assert_eq!(checksum_from_sums("not-a-hash  file.img", "file.img"), None);
    }

    #[test]
    fn image_file_names_are_flat_and_safe() {
        assert_eq!(
            super::safe_image_filename("ubuntu-24.04.iso").as_deref(),
            Some("ubuntu-24.04.iso")
        );
        for bad in [
            "../evil.iso",
            "sub/dir.iso",
            "sub\\dir.iso",
            "C:evil.iso",
            ".hidden.iso",
            "image.exe",
            "image.iso.part",
            "",
        ] {
            assert!(
                super::safe_image_filename(bad).is_none(),
                "accepted {bad:?}"
            );
        }
    }

    #[test]
    fn custom_distro_ids_cannot_shadow_built_ins() {
        assert_eq!(super::safe_distro_id("", "Cachy OS"), "custom-cachy-os");
        assert_eq!(
            super::safe_distro_id("ubuntu-2404", "X"),
            "custom-ubuntu-2404"
        );
        assert!(super::safe_distro_id("../../x", "Y").starts_with("custom-"));
    }

    #[test]
    fn reads_the_file_name_out_of_a_url() {
        assert_eq!(
            super::url_file_name("https://example.org/a/b/image.img?token=1"),
            "image.img"
        );
    }

    #[test]
    fn parses_bsd_style_checksum_lists_used_by_rocky_and_fedora() {
        let text = "# comment\n\
                    SHA256 (Rocky-9-GenericCloud-Base.latest.x86_64.qcow2) = 4f88f4209de50813d8054ab97309e7169a580206a0c4ea04f375d36c4846d50e\n\
                    SHA256 (other.qcow2) = aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n";
        assert_eq!(
            checksum_from_sums_len(text, "Rocky-9-GenericCloud-Base.latest.x86_64.qcow2", 64)
                .as_deref(),
            Some("4f88f4209de50813d8054ab97309e7169a580206a0c4ea04f375d36c4846d50e")
        );
        assert!(checksum_from_sums_len(text, "missing.qcow2", 64).is_none());
    }

    #[test]
    fn parses_bare_sidecar_hashes_like_alpine_sha512() {
        let hash = "f85d04d25be39260b6ef734d918d7e5f696975feeebae32e42d9012fa7669d6057f20119d1bab67e2856248b6d9c96824dc6843294f9228486ad9e08bc17d5a6";
        assert_eq!(
            bare_checksum(&format!("{hash}\n"), 128).as_deref(),
            Some(hash)
        );
        assert_eq!(
            bare_checksum(&format!("{hash}  file.qcow2\n"), 128).as_deref(),
            Some(hash)
        );
        assert!(bare_checksum("<html>not a checksum</html>", 128).is_none());
        assert!(bare_checksum(hash, 64).is_none());
    }

    #[tokio::test]
    #[ignore = "network: checks live vendor checksum lookup for rolling images"]
    async fn live_vendor_checksum_lookup_handles_bsd_listing_and_sidecars() {
        // Rocky: generic CHECKSUM in BSD `SHA256 (file) = hash` format.
        let rocky = super::vendor_checksum(
            "https://download.rockylinux.org/pub/rocky/9/images/x86_64/Rocky-9-GenericCloud-Base.latest.x86_64.qcow2",
            "rocky-9-cloud.qcow2",
            64,
        )
        .await;
        assert_eq!(
            rocky.as_deref(),
            Some("4f88f4209de50813d8054ab97309e7169a580206a0c4ea04f375d36c4846d50e")
        );
        // Fedora: checksum lives in a versioned *-CHECKSUM discovered from the
        // directory listing, not in a generic sums file.
        let fedora = super::vendor_checksum(
            "https://mirrors.kernel.org/fedora/releases/45/Cloud/x86_64/images/Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2",
            "fedora-45-cloud.qcow2",
            64,
        )
        .await;
        assert_eq!(
            fedora.as_deref(),
            Some("50bdc5e70f6a24f540932d15411c1c6ae9fcfa40fb990d876d83c5cc823b2ad0")
        );
        // Alpine: bare-hash sidecar <image>.qcow2.sha512.
        let alpine = super::vendor_checksum(
            "https://dl-cdn.alpinelinux.org/alpine/v3.23/releases/cloud/alpine-3.23.6-x86_64-bios-cloudinit-r0.qcow2",
            "alpine-3.23-cloud.qcow2",
            128,
        )
        .await;
        assert_eq!(
            alpine.as_deref(),
            Some("f85d04d25be39260b6ef734d918d7e5f696975feeebae32e42d9012fa7669d6057f20119d1bab67e2856248b6d9c96824dc6843294f9228486ad9e08bc17d5a6")
        );
    }

    #[test]
    fn discovers_versioned_checksum_files_but_skips_signatures_and_images() {
        let listing = "<a href=\"Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2\">image</a>\
             <a href=\"Fedora-Cloud-45-1.4-x86_64-CHECKSUM?token=1\">sums</a>\
             <a href='Fedora-Cloud-45-1.4-x86_64-CHECKSUM.asc'>sig</a>\
             <a href=\"subdir/CHECKSUM\">nested</a>";
        let links =
            checksum_links_from_listing(listing, "Fedora-Cloud-Base-Generic-45-1.4.x86_64.qcow2");
        assert_eq!(
            links,
            vec!["Fedora-Cloud-45-1.4-x86_64-CHECKSUM".to_string()]
        );
    }
}
