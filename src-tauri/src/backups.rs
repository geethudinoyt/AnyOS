//! Full standalone machine backups.
//!
//! Restore points (in `safety.rs`) are fast qcow2 snapshots stored inside one
//! machine's overlay, so deleting the machine deletes them too. A backup here
//! is a flattened, compressed copy of the whole virtual disk plus its seed and
//! metadata, written under the visible `AnyOS/Backups` folder. It survives
//! deleting or resetting the machine and can be restored as a new machine.

use crate::{qemu, settings, store, vm};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BackupMeta {
    pub id: String,
    #[serde(default)]
    pub source_vm_id: String,
    pub name: String,
    pub created_at: String,
    pub distro_id: String,
    pub distro_name: String,
    pub source_kind: String,
    pub guest_user: String,
    pub guest_password: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub had_seed: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct BackupInfo {
    #[serde(flatten)]
    pub meta: BackupMeta,
    pub size_bytes: u64,
}

pub fn backups_dir() -> PathBuf {
    settings::Settings::load().share_root().join("Backups")
}

fn valid_backup_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn safe_slug(text: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in text.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 36 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        fallback.to_string()
    } else {
        out
    }
}

fn valid_user(user: &str) -> bool {
    !user.is_empty()
        && user.len() <= 32
        && user
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        && user
            .chars()
            .next()
            .map(|c| c.is_ascii_alphabetic() || c == '_')
            .unwrap_or(false)
}

fn folder_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => stack.push(path),
                Ok(meta) if meta.is_file() => total = total.saturating_add(meta.len()),
                _ => {}
            }
        }
    }
    total
}

fn info_for_dir(dir: &Path) -> Option<BackupInfo> {
    if !dir.join("disk.qcow2").is_file() {
        return None;
    }
    let raw = std::fs::read_to_string(dir.join("backup.json")).ok()?;
    let meta: BackupMeta = serde_json::from_str(&raw).ok()?;
    if !valid_backup_id(&meta.id) {
        return None;
    }
    Some(BackupInfo {
        meta,
        size_bytes: folder_size(dir),
    })
}

fn list_inner() -> Vec<BackupInfo> {
    let root = backups_dir();
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(info) = info_for_dir(&path) {
                    out.push(info);
                }
            }
        }
    }
    out.sort_by(|a, b| b.meta.created_at.cmp(&a.meta.created_at));
    out
}

fn convert_disk(qemu_img: &Path, source: &Path, dest: &Path) -> Result<(), String> {
    let src = source.display().to_string();
    let dst = dest.display().to_string();
    let out = qemu::hidden_command(&qemu_img.to_path_buf())
        .args([
            "convert",
            "-c",
            "-O",
            "qcow2",
            "-o",
            "compression_type=zstd",
            &src,
            &dst,
        ])
        .output()
        .map_err(|e| format!("Could not start the backup tool: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    // Older engines may not know the zstd option; fall back to plain qcow2
    // compression instead of failing the backup.
    if stderr.to_ascii_lowercase().contains("compression")
        || stderr.to_ascii_lowercase().contains("invalid parameter")
    {
        let _ = std::fs::remove_file(dest);
        let out = qemu::hidden_command(&qemu_img.to_path_buf())
            .args(["convert", "-c", "-O", "qcow2", &src, &dst])
            .output()
            .map_err(|e| format!("Could not start the backup tool: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        return Err(format!(
            "Could not create the backup disk: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Err(format!("Could not create the backup disk: {stderr}"))
}

fn create_inner(id: &str) -> Result<BackupInfo, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first — a full backup copies its disk safely while it is stopped."
                .into(),
        );
    }
    let disk = store::vm_dir(id).join("disk.qcow2");
    if !disk.is_file() {
        return Err("This machine's disk image is missing, so it cannot be backed up.".into());
    }
    let qemu_img = qemu::find_qemu_img()
        .ok_or("The AnyOS engine is not ready. Finish the Getting AnyOS Ready setup first.")?;
    let root = backups_dir();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let base = format!(
        "{}-{}",
        safe_slug(&rec.name, "machine"),
        crate::clock::utc_stamp()
    );
    let mut backup_id = base.clone();
    let mut n = 2;
    while root.join(&backup_id).exists() {
        backup_id = format!("{base}-{n}");
        n += 1;
    }
    let dest_dir = root.join(&backup_id);
    std::fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;

    let result: Result<BackupInfo, String> = (|| {
        convert_disk(&qemu_img, &disk, &dest_dir.join("disk.qcow2"))?;
        let mut had_seed = false;
        if let Some(seed) = rec.seed_path.as_ref() {
            let src = Path::new(seed);
            if src.is_file() {
                std::fs::copy(src, dest_dir.join("seed.img"))
                    .map_err(|e| format!("Could not copy the machine seed: {e}"))?;
                had_seed = true;
            }
        }
        let meta = BackupMeta {
            id: backup_id.clone(),
            source_vm_id: rec.id.clone(),
            name: rec.name.clone(),
            created_at: crate::clock::utc_rfc3339(),
            distro_id: rec.distro_id.clone(),
            distro_name: rec.distro_name.clone(),
            source_kind: rec.source_kind.clone(),
            guest_user: rec.user(),
            guest_password: rec.guest_password.clone(),
            memory_mb: rec.memory_mb,
            cpus: rec.cpus,
            disk_gb: rec.disk_gb,
            profile: rec.profile.clone(),
            had_seed,
        };
        std::fs::write(
            dest_dir.join("backup.json"),
            serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        crate::onboarding::mark_restore_point_saved(&rec);
        crate::audit::record(
            "backup.create",
            &format!("Saved a full backup of {}", rec.name),
        );
        info_for_dir(&dest_dir)
            .ok_or_else(|| "The backup was written but could not be read back.".to_string())
    })();
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&dest_dir);
    }
    result
}

fn copy_file(source: &Path, dest: &Path) -> Result<(), String> {
    std::fs::copy(source, dest)
        .map(|_| ())
        .map_err(|e| format!("Could not copy {}: {e}", source.display()))
}

fn restore_inner(backup_id: &str) -> Result<String, String> {
    if !valid_backup_id(backup_id) {
        return Err("Unknown backup.".into());
    }
    let dir = backups_dir().join(backup_id);
    let info = info_for_dir(&dir).ok_or("That backup is missing or incomplete.")?;
    let meta = info.meta;
    if !matches!(meta.source_kind.as_str(), "workbench" | "cloud" | "iso") {
        return Err("That backup has an unsupported machine type.".into());
    }
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let id = uuid::Uuid::new_v4().to_string();
    let vm_dir = store::vm_dir(&id);
    std::fs::create_dir_all(&vm_dir).map_err(|e| e.to_string())?;

    let restored: Result<String, String> = (|| {
        copy_file(&dir.join("disk.qcow2"), &vm_dir.join("disk.qcow2"))?;
        let seed_path = if dir.join("seed.img").is_file() {
            let target = vm_dir.join("seed.img");
            copy_file(&dir.join("seed.img"), &target)?;
            Some(target.display().to_string())
        } else {
            None
        };

        let cap = qemu::host_capacity();
        let max_mem = ((cap.memory_mb.saturating_sub(1024)) as u32).clamp(1024, 65_536);
        let memory_mb = meta.memory_mb.clamp(1024, max_mem);
        let max_cpus = cap.cpus.saturating_sub(1).clamp(1, 64);
        let cpus = meta.cpus.clamp(1, max_cpus);
        let guest_user = if valid_user(&meta.guest_user) {
            meta.guest_user.clone()
        } else {
            let s = settings::Settings::load();
            if valid_user(&s.guest_user) {
                s.guest_user
            } else {
                "anyos".to_string()
            }
        };
        let guest_password = if meta.guest_password.trim().is_empty() {
            "anyos".to_string()
        } else {
            meta.guest_password.clone()
        };
        let restored_name: String = format!("{} (restored)", meta.name.trim())
            .chars()
            .take(64)
            .collect();
        let settings = settings::Settings::load();
        let mut share = settings.share_dir_for(&restored_name);
        if store::list().iter().any(|r| r.share_dir() == share) {
            let short = &id[..8.min(id.len())];
            share = share.with_file_name(format!(
                "{}-{}",
                share
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("machine"),
                short
            ));
        }
        let cloud_image = if meta.source_kind == "workbench" {
            let wb = store::workbench_image();
            wb.is_file().then(|| wb.display().to_string())
        } else {
            None
        };
        let rec = store::VmRecord {
            id: id.clone(),
            name: restored_name,
            distro_id: meta.distro_id.clone(),
            distro_name: meta.distro_name.clone(),
            memory_mb,
            cpus,
            disk_gb: meta.disk_gb.max(8),
            created_at: crate::clock::utc_rfc3339(),
            source_kind: meta.source_kind.clone(),
            builder: false,
            iso_path: None,
            cloud_image,
            seed_path,
            guest_user,
            share_dir: share.display().to_string(),
            vnc_display: qemu::free_vnc_display(),
            ssh_port: qemu::free_port(),
            monitor_port: qemu::free_port(),
            pid: 0,
            pid_start: 0,
            use_gl: false,
            suspended: false,
            profile: meta.profile.clone(),
            // The backup already contains the finished starter kit.
            profile_done: true,
            agent_port: qemu::free_port(),
            agent_token: uuid::Uuid::new_v4().simple().to_string(),
            guest_password,
            port_forwards: Vec::new(),
            // The backup already captures the shape the person chose; do not
            // silently resize a restored Workbench machine on first start.
            auto_tuned: true,
            disk_grow_pending: false,
            // A restored machine already has its own files; skip the fresh
            // first-open role launcher.
            welcome_done: true,
            role: None,
            gpu_mode: "auto".into(),
            gpu_fallback: false,
            gpu_note: None,
            safe_mode: false,
            perf_mode: "balanced".into(),
            suspend_reason: None,
            offline: false,
            ephemeral: false,
            sync_paused: false,
            sync_interval_secs: 3,
            sync_excludes: Vec::new(),
            firmware: String::new(),
            mac_address: String::new(),
            network_model: "virtio".into(),
            usb_enabled: true,
            share_mode: "sync".into(),
            tutorial: false,
        };
        store::save(&rec).map_err(|e| e.to_string())?;
        Ok(id.clone())
    })();
    if restored.is_err() {
        let _ = std::fs::remove_dir_all(&vm_dir);
    }
    restored
}

fn delete_inner(backup_id: &str) -> Result<(), String> {
    if !valid_backup_id(backup_id) {
        return Err("Unknown backup.".into());
    }
    let dir = backups_dir().join(backup_id);
    if !dir.is_dir() {
        return Err("That backup no longer exists.".into());
    }
    std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn list_vm_backups() -> Vec<BackupInfo> {
    list_inner()
}

#[tauri::command]
pub async fn create_vm_backup(id: String) -> Result<BackupInfo, String> {
    tauri::async_runtime::spawn_blocking(move || create_inner(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn restore_vm_backup(backup_id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || restore_inner(&backup_id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn delete_vm_backup(backup_id: String) -> Result<(), String> {
    delete_inner(&backup_id)
}

/// Ensure the backups folder exists and return its visible path.
#[tauri::command]
pub fn backups_folder() -> Result<String, String> {
    let dir = backups_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backup_ids_and_slugs_are_filesystem_safe() {
        assert!(valid_backup_id("my-linux-pc-20261228-040000"));
        assert!(!valid_backup_id("../escape"));
        assert!(!valid_backup_id("a/b"));
        assert!(!valid_backup_id(""));
        assert!(!valid_backup_id("with space"));
        assert_eq!(safe_slug("My Linux PC", "machine"), "my-linux-pc");
        assert_eq!(safe_slug("../../", "machine"), "machine");
        assert_eq!(safe_slug("Ünïcode Name!!", "machine"), "n-code-name");
        assert!(safe_slug(&"x".repeat(200), "machine").len() <= 36);
    }

    #[test]
    fn backup_json_roundtrips_flat_info() {
        let meta = BackupMeta {
            id: "demo-1".into(),
            source_vm_id: "vm1".into(),
            name: "Demo".into(),
            created_at: "2026-12-28T00:00:00Z".into(),
            distro_id: "anyos-workbench".into(),
            distro_name: "AnyOS Workbench".into(),
            source_kind: "workbench".into(),
            guest_user: "anyos".into(),
            guest_password: "secret".into(),
            memory_mb: 8192,
            cpus: 8,
            disk_gb: 64,
            profile: None,
            had_seed: true,
        };
        let info = BackupInfo {
            meta: meta.clone(),
            size_bytes: 123,
        };
        let value = serde_json::to_value(&info).unwrap();
        assert_eq!(value["id"], "demo-1");
        assert_eq!(value["size_bytes"], 123);
        let parsed: BackupMeta = serde_json::from_value(value).unwrap();
        assert_eq!(parsed.name, "Demo");
    }
}
