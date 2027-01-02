//! Auto-export guest screenshots into Windows `Pictures\AnyOS` (item 68).
//!
//! Inside Linux a small user watcher copies new screenshots from
//! `~/Pictures` (where Xfce's screenshot tool saves them) into
//! `~/AnyOS/Screenshots`. The shared-folder sync loop brings those files to
//! the machine's Windows shared folder, and this module copies new or changed
//! images from `<share>/Screenshots` into `Pictures\AnyOS` preserving their
//! timestamps so subsequent ticks do not copy them again.

use crate::{audit, qemu, settings, store};
use std::path::{Path, PathBuf};

const IMAGE_EXTS: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "gif"];

pub fn pictures_anyos_dir() -> PathBuf {
    dirs::picture_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AnyOS")
}

fn is_image(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| IMAGE_EXTS.iter().any(|x| e.eq_ignore_ascii_case(x)))
        .unwrap_or(false)
}

fn same_file(a: &Path, b: &Path) -> bool {
    let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else {
        return false;
    };
    if ma.len() != mb.len() {
        return false;
    }
    let ta = ma.modified().ok();
    let tb = mb.modified().ok();
    match (ta, tb) {
        (Some(a), Some(b)) => {
            let diff = match a.duration_since(b) {
                Ok(d) => d,
                Err(e) => e.duration(),
            };
            diff.as_secs_f64() <= 1.0
        }
        _ => false,
    }
}

fn ps_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

fn powershell(script: &str) -> Result<(), String> {
    let out = qemu::hidden_command(&PathBuf::from("powershell"))
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            script,
        ])
        .output()
        .map_err(|e| format!("Could not start PowerShell: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Err(if err.is_empty() { stdout } else { err })
}

fn ensure_dest_dir(dir: &Path) -> Result<(), String> {
    if dir.is_dir() {
        return Ok(());
    }
    match std::fs::create_dir_all(dir) {
        Ok(()) => Ok(()),
        Err(first) => {
            // Windows Controlled Folder Access can block a desktop app from
            // creating Pictures\AnyOS directly. Try the OS shell helper;
            // if that is blocked too, explain how to allow AnyOS.
            let script = format!(
                "$ErrorActionPreference='Stop'; New-Item -ItemType Directory -Force -Path {} | Out-Null",
                ps_quote(&dir.display().to_string())
            );
            powershell(&script).map_err(|second| {
                format!(
                    "Could not create the Pictures\\AnyOS folder ({first}; {second}). If Windows Controlled Folder Access is on, allow AnyOS under Windows Security > Virus & threat protection > Ransomware protection > Allow an app through Controlled folder access."
                )
            })
        }
    }
}

fn copy_image(src: &Path, tmp: &Path, dest: &Path) -> Result<bool, String> {
    if std::fs::copy(src, tmp).is_ok() {
        return Ok(false);
    }
    let _ = std::fs::remove_file(tmp);
    // Fallback for Windows Controlled Folder Access: ask the signed OS shell
    // to copy the image, preserve its timestamp and move it into place.
    let script = format!(
        "$ErrorActionPreference='Stop'; Copy-Item -LiteralPath {src} -Destination {tmp} -Force; (Get-Item -LiteralPath {tmp}).LastWriteTimeUtc = (Get-Item -LiteralPath {src}).LastWriteTimeUtc; Move-Item -LiteralPath {tmp} -Destination {dest} -Force",
        src = ps_quote(&src.display().to_string()),
        tmp = ps_quote(&tmp.display().to_string()),
        dest = ps_quote(&dest.display().to_string()),
    );
    powershell(&script).map_err(|e| {
        format!(
            "Could not copy the screenshot ({e}). If Windows Controlled Folder Access is on, allow AnyOS under Windows Settings > Privacy & security > Windows Security > Virus & threat protection > Ransomware protection > Allow an app through Controlled folder access."
        )
    })?;
    Ok(true)
}

/// Copy screenshots from `<share>/Screenshots` into `Pictures\AnyOS`.
/// Returns how many files were newly exported or updated. When `force` is
/// false the `screenshots_auto_export` setting is honored.
pub fn export_from_share(host_dir: &Path, force: bool) -> Result<u32, String> {
    if !force && !settings::Settings::load().screenshots_auto_export {
        return Ok(0);
    }
    let source_dir = host_dir.join("Screenshots");
    if !source_dir.is_dir() {
        return Ok(0);
    }
    let dest_dir = pictures_anyos_dir();
    let mut copied = 0u32;
    let mut stack = vec![source_dir.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().to_string();
            if meta.is_dir() {
                stack.push(path);
                continue;
            }
            if !meta.is_file() || !is_image(&name) {
                continue;
            }
            let dest = dest_dir.join(&name);
            if dest.exists() && same_file(&path, &dest) {
                continue;
            }
            ensure_dest_dir(&dest_dir)?;
            let tmp = dest.with_extension("anyos-tmp");
            let via_shell = copy_image(&path, &tmp, &dest)?;
            if !via_shell {
                if let Ok(src) = std::fs::File::open(&path) {
                    if let Ok(modified) = src.metadata().and_then(|m| m.modified()) {
                        if let Ok(dst) = std::fs::OpenOptions::new().write(true).open(&tmp) {
                            let _ = dst.set_modified(modified);
                        }
                    }
                }
                if dest.exists() {
                    let _ = std::fs::remove_file(&dest);
                }
                std::fs::rename(&tmp, &dest)
                    .map_err(|e| format!("Could not save screenshot {name}: {e}"))?;
            }
            copied += 1;
        }
    }
    if copied > 0 {
        audit::record(
            "screenshot.export",
            &format!(
                "Exported {copied} guest screenshot{} to Pictures\\AnyOS",
                if copied == 1 { "" } else { "s" }
            ),
        );
    }
    Ok(copied)
}

/// Tauri command: copy any waiting screenshots now and report the folder.
#[tauri::command]
pub fn export_screenshots_now(vm_id: String) -> Result<String, String> {
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    let copied = export_from_share(&rec.share_dir(), true)?;
    let dest = pictures_anyos_dir();
    std::fs::create_dir_all(&dest).map_err(|e| e.to_string())?;
    Ok(if copied > 0 {
        format!(
            "Exported {copied} screenshot{} to {}",
            if copied == 1 { "" } else { "s" },
            dest.display()
        )
    } else {
        format!(
            "No new screenshots in Linux. They will be saved to {}.",
            dest.display()
        )
    })
}

#[tauri::command]
pub fn screenshots_folder() -> String {
    pictures_anyos_dir().display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_image_extensions_are_exported() {
        assert!(is_image("Screenshot 2027-01-02.png"));
        assert!(is_image("photo.JPG"));
        assert!(is_image("clip.webp"));
        assert!(!is_image("notes.txt"));
        assert!(!is_image("archive.png.zip"));
        assert!(!is_image("noext"));
    }

    #[test]
    fn export_copies_new_images_and_skips_unchanged_ones() {
        let root =
            std::env::temp_dir().join(format!("anyos-shot-test-{}", uuid::Uuid::new_v4().simple()));
        let share = root.join("share");
        let shots = share.join("Screenshots");
        std::fs::create_dir_all(&shots).unwrap();
        let name = format!("anyos-test-{}.png", uuid::Uuid::new_v4().simple());
        std::fs::write(shots.join(&name), b"not-a-real-png-but-bytes").unwrap();
        std::fs::write(shots.join("notes.txt"), b"ignore").unwrap();
        let first = export_from_share(&share, true).unwrap();
        let dest = pictures_anyos_dir().join(&name);
        assert!(first >= 1);
        assert!(dest.is_file());
        assert!(dest.is_file());
        let second = export_from_share(&share, true).unwrap();
        assert_eq!(second, 0);
        let _ = std::fs::remove_file(&dest);
        let _ = std::fs::remove_dir_all(&root);
    }
}
