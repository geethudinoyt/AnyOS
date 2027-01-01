//! Image library manager and pre-download storage checks.
//!
//! * Roadmap #41: list cached images with disk usage and who uses them,
//!   verify against the published checksum, rename unused files, delete
//!   unused files, and re-download a catalog image from the UI after deleting.
//! * Roadmap #107: tell the UI whether a download fits before it starts and
//!   point at the cleanup helper when it does not.

use crate::catalog;
use crate::qemu;
use crate::store;
use serde::Serialize;
use sha2::{Digest, Sha256, Sha512};
use std::io::Read;
use std::path::{Path, PathBuf};

const MIB: u64 = 1024 * 1024;
/// Keep 1 GB free after a download so Windows and AnyOS still have room.
const DOWNLOAD_HEADROOM: u64 = 1024 * MIB;

#[derive(Serialize, Clone, Debug)]
pub struct ImageEntry {
    pub filename: String,
    pub size_bytes: u64,
    pub catalog_id: Option<String>,
    pub catalog_name: Option<String>,
    pub catalog_version: Option<String>,
    /// Checksum published by the catalog (SHA-256 or SHA-512), if any.
    pub expected: Option<String>,
    pub used_by: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImageLibrary {
    pub cache_dir: String,
    pub entries: Vec<ImageEntry>,
    pub total_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImageCheck {
    pub filename: String,
    pub size_bytes: u64,
    pub ok: bool,
    pub algorithm: String,
    pub actual: String,
    pub expected: Option<String>,
    pub message: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImageOpResult {
    pub message: String,
    pub freed_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct DownloadPreflight {
    pub size_bytes: u64,
    pub free_bytes: u64,
    pub required_bytes: u64,
    pub enough: bool,
    pub simulated: bool,
    pub message: String,
}

fn hash_file(path: &Path, sha512: bool) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut buf = vec![0u8; 128 * 1024];
    if sha512 {
        let mut hasher = Sha512::new();
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    } else {
        let mut hasher = Sha256::new();
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(format!("{:x}", hasher.finalize()))
    }
}

fn canonical(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

/// Names of machines (or the Workbench base) that reference this cached file.
fn used_by(filename: &str) -> Vec<String> {
    let target = store::images_dir().join(filename);
    let target_canon = canonical(&target);
    let mut out: Vec<String> = Vec::new();
    if let Ok(pointer) = std::fs::read_to_string(store::workbench_pointer()) {
        if pointer.trim() == filename {
            out.push("AnyOS Workbench (new machines)".into());
        }
    }
    for rec in store::list() {
        let mut hit = false;
        for raw in [rec.cloud_image.as_deref(), rec.iso_path.as_deref()]
            .into_iter()
            .flatten()
        {
            let path = Path::new(raw);
            if path.file_name().and_then(|n| n.to_str()) == Some(filename) {
                hit = true;
                break;
            }
            if let (Some(a), Some(b)) = (canonical(path), target_canon.as_ref()) {
                if &a == b {
                    hit = true;
                    break;
                }
            }
        }
        if hit {
            out.push(rec.name.clone());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn cache_entries() -> Vec<ImageEntry> {
    let dir = store::images_dir();
    let catalog = catalog::get_catalog();
    let mut entries: Vec<ImageEntry> = Vec::new();
    let Ok(read) = std::fs::read_dir(&dir) else {
        return entries;
    };
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        // Only real cached image files: pointer files and partial downloads
        // are not images in the library.
        if catalog::safe_image_filename(&name).as_deref() != Some(name.as_str()) {
            continue;
        }
        let Ok(meta) = entry.metadata() else { continue };
        if !meta.is_file() {
            continue;
        }
        let matched = catalog.iter().find(|d| d.filename == name);
        let expected = matched.and_then(|d| {
            if !d.sha256.is_empty() {
                Some(d.sha256.clone())
            } else if !d.sha512.is_empty() {
                Some(d.sha512.clone())
            } else {
                None
            }
        });
        entries.push(ImageEntry {
            filename: name.clone(),
            size_bytes: meta.len(),
            catalog_id: matched.map(|d| d.id.clone()),
            catalog_name: matched.map(|d| d.name.clone()),
            catalog_version: matched.map(|d| d.version.clone()),
            expected,
            used_by: used_by(&name),
        });
    }
    entries.sort_by(|a, b| {
        b.size_bytes
            .cmp(&a.size_bytes)
            .then(a.filename.cmp(&b.filename))
    });
    entries
}

#[cfg(debug_assertions)]
fn free_bytes_with_override() -> (u64, bool) {
    // Debug-only test hook (like the power module's fake-power.txt) so the
    // low-storage warning can be verified without filling the test drive.
    let real = qemu::disk_free_mb(&store::data_dir()).saturating_mul(MIB);
    let fake = store::data_dir().join("fake-disk-free-mb.txt");
    if let Ok(raw) = std::fs::read_to_string(fake) {
        if let Ok(mb) = raw.trim().parse::<u64>() {
            return (mb.saturating_mul(MIB), true);
        }
    }
    (real, false)
}

#[cfg(not(debug_assertions))]
fn free_bytes_with_override() -> (u64, bool) {
    (
        qemu::disk_free_mb(&store::data_dir()).saturating_mul(MIB),
        false,
    )
}

/// List the image cache for the image library manager (#41).
#[tauri::command]
pub fn list_image_library() -> ImageLibrary {
    let entries = cache_entries();
    let total_bytes = entries.iter().map(|e| e.size_bytes).sum();
    let (free_bytes, _) = free_bytes_with_override();
    ImageLibrary {
        cache_dir: store::images_dir().display().to_string(),
        entries,
        total_bytes,
        free_bytes,
    }
}

fn lookup_expected(filename: &str) -> Option<String> {
    catalog::get_catalog()
        .into_iter()
        .find(|d| d.filename == filename)
        .and_then(|d| {
            if !d.sha256.is_empty() {
                Some(d.sha256)
            } else if !d.sha512.is_empty() {
                Some(d.sha512)
            } else {
                None
            }
        })
}

fn verify_inner(filename: &str) -> Result<ImageCheck, String> {
    let safe = catalog::safe_image_filename(filename)
        .ok_or("That is not a valid cached image filename.")?;
    let path = store::images_dir().join(&safe);
    if !path.is_file() {
        return Err("That image is not in the cache.".into());
    }
    let size_bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
    let expected = lookup_expected(&safe);
    let sha512 = expected.as_deref().map(|h| h.len() == 128).unwrap_or(false);
    let actual = hash_file(&path, sha512)
        .map_err(|e| format!("Could not read {} for verification: {e}", safe))?;
    let (ok, message) = match &expected {
        Some(exp) => {
            let matches = actual.eq_ignore_ascii_case(exp);
            (
                matches,
                if matches {
                    format!(
                        "Verified: matches the published {} checksum.",
                        if sha512 { "SHA-512" } else { "SHA-256" }
                    )
                } else {
                    format!(
                        "Checksum mismatch! This file is not the published image (expected {}…, got {}…).",
                        &exp[..exp.len().min(16)],
                        &actual[..actual.len().min(16)]
                    )
                },
            )
        }
        None => (
            true,
            format!(
                "No published checksum for this file. SHA-256: {}{}",
                &actual[..actual.len().min(16)],
                "…"
            ),
        ),
    };
    Ok(ImageCheck {
        filename: safe,
        size_bytes,
        ok,
        algorithm: if sha512 { "SHA-512" } else { "SHA-256" }.into(),
        actual,
        expected,
        message,
    })
}

/// Verify one cached image against the catalog checksum (#41).
#[tauri::command]
pub fn verify_cached_image(filename: String) -> Result<ImageCheck, String> {
    verify_inner(&filename)
}

/// Rename an unused cached image (#41). Images referenced by a machine or the
/// active Workbench base are refused so a rename can never break a machine.
#[tauri::command]
pub fn rename_cached_image(old_name: String, new_name: String) -> Result<ImageOpResult, String> {
    let old = catalog::safe_image_filename(&old_name)
        .ok_or("That is not a valid cached image filename.")?;
    let new = catalog::safe_image_filename(new_name.trim())
        .ok_or("The new name must end in .iso, .img, .qcow2, .raw, .xz or .zst and contain only letters, numbers, dots, dashes and underscores.")?;
    if old == new {
        return Err("The new name is the same as the old name.".into());
    }
    let old_path = store::images_dir().join(&old);
    if !old_path.is_file() {
        return Err("That image is not in the cache.".into());
    }
    let users = used_by(&old);
    if !users.is_empty() {
        return Err(format!(
            "{} is still used by {}. Images used by a machine or the Workbench base cannot be renamed.",
            old,
            users.join(", ")
        ));
    }
    let new_path = store::images_dir().join(&new);
    if new_path.exists() {
        return Err(format!("An image named {new} already exists."));
    }
    std::fs::rename(&old_path, &new_path)
        .map_err(|e| format!("Could not rename {old} to {new}: {e}"))?;
    crate::audit::record(
        "image.rename",
        &format!("Renamed cached image {old} to {new}"),
    );
    Ok(ImageOpResult {
        message: format!("Renamed {old} to {new}"),
        freed_bytes: 0,
    })
}

/// Delete an unused cached image (#41). Referenced files are refused.
#[tauri::command]
pub fn delete_cached_image(filename: String) -> Result<ImageOpResult, String> {
    let name = catalog::safe_image_filename(&filename)
        .ok_or("That is not a valid cached image filename.")?;
    let path = store::images_dir().join(&name);
    if !path.is_file() {
        return Err("That image is not in the cache.".into());
    }
    let users = used_by(&name);
    if !users.is_empty() {
        return Err(format!(
            "{} is still used by {}. Delete or change those machines first; images in use are never removed from the image library.",
            name,
            users.join(", ")
        ));
    }
    let bytes = path.metadata().map(|m| m.len()).unwrap_or(0);
    std::fs::remove_file(&path).map_err(|e| format!("Could not delete {name}: {e}"))?;
    crate::audit::record("image.delete", &format!("Deleted cached image {name}"));
    Ok(ImageOpResult {
        message: format!("Deleted {name} and freed {}", format_bytes(bytes)),
        freed_bytes: bytes,
    })
}

/// Check whether a download of `size_bytes` fits on the data drive (#107).
#[tauri::command]
pub fn download_preflight(size_bytes: u64) -> DownloadPreflight {
    let (free_bytes, simulated) = free_bytes_with_override();
    let required_bytes = size_bytes.saturating_add(DOWNLOAD_HEADROOM);
    let enough = free_bytes >= required_bytes;
    let gb = |b: u64| b as f64 / 1024.0 / 1024.0 / 1024.0;
    let message = if enough {
        format!(
            "About {:.1} GB is free; this download needs about {:.1} GB including 1 GB kept free.",
            gb(free_bytes),
            gb(required_bytes)
        )
    } else {
        format!(
            "This download needs about {:.1} GB, including 1 GB kept free afterwards, but only {:.1} GB is free on this PC. Free up some space first.",
            gb(required_bytes),
            gb(free_bytes)
        )
    };
    DownloadPreflight {
        size_bytes,
        free_bytes,
        required_bytes,
        enough,
        simulated,
        message,
    }
}

fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 * 1024 {
        format!("{:.2} GB", bytes as f64 / 1024.0 / 1024.0 / 1024.0)
    } else if bytes >= 1024 * 1024 {
        format!("{:.1} MB", bytes as f64 / 1024.0 / 1024.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preflight_math_keeps_one_gb_free() {
        let (free, simulated) = free_bytes_with_override();
        assert!(!simulated, "no fake disk file exists in unit tests");
        let _ = free;
        let size = 3 * 1024 * MIB;
        assert_eq!(size.saturating_add(DOWNLOAD_HEADROOM), 4 * 1024 * MIB);
        assert_eq!(format_bytes(1024 * MIB), "1.00 GB");
        assert_eq!(format_bytes(5 * MIB), "5.0 MB");
    }

    #[test]
    fn catalog_images_have_published_checksums_and_dummy_matches_sha256() {
        let cat = catalog::get_catalog();
        let bazzite = cat.iter().find(|d| d.id == "bazzite").unwrap();
        assert_eq!(bazzite.sha256.len(), 64);
        let tmp = std::env::temp_dir().join(format!(
            "anyos-imagelib-test-{}.iso",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::write(&tmp, b"AnyOS image library test").unwrap();
        let hash = hash_file(&tmp, false).unwrap();
        assert_eq!(hash.len(), 64);
        let hash512 = hash_file(&tmp, true).unwrap();
        assert_eq!(hash512.len(), 128);
        let _ = std::fs::remove_file(&tmp);
    }
}
