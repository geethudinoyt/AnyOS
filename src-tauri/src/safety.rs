//! Beginner safety net: a restore point they can jump back to, and a full
//! reset that erases every trace of a mess.
//!
//! Windows' WHPX cannot save a running machine's CPU/RAM state ("missing dirty
//! memory tracking"), so a live snapshot is impossible here. Restore points are
//! disk-level and taken while the machine is stopped, which is also the safest
//! moment for them; going back rewrites the disk to that point.

use crate::{qemu, settings, store, vm};
use serde::Serialize;
use tauri::State;

pub const TAG: &str = "anyos-restore";

fn img(disk: &std::path::Path, args: &[&str]) -> Result<String, String> {
    let qemu_img = qemu::find_qemu_img()
        .ok_or("The AnyOS engine is not ready. Restart AnyOS so automatic setup can repair it.")?;
    let out = qemu::hidden_command(&qemu_img)
        .args(args)
        .arg(disk.display().to_string())
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).to_string())
}

#[derive(Serialize, Clone)]
pub struct RestorePoint {
    pub exists: bool,
    pub when: Option<String>,
    pub running: bool,
}

#[tauri::command]
pub fn restore_point(id: String) -> Result<RestorePoint, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = vm::record_alive(&rec);
    let disk = store::vm_dir(&id).join("disk.qcow2");

    // qemu-img refuses to read a disk that a running machine has open; when it
    // is running we can still ask the monitor, which reads the same metadata.
    if running {
        let info = vm::hmp_read(rec.monitor_port, "info snapshots");
        return Ok(RestorePoint {
            exists: info.contains(TAG),
            when: info
                .lines()
                .find(|l| l.contains(TAG))
                .map(|l| l.trim().to_string()),
            running,
        });
    }

    let listing = img(&disk, &["snapshot", "-l"]).unwrap_or_default();
    Ok(RestorePoint {
        exists: listing.contains(TAG),
        when: listing
            .lines()
            .find(|l| l.contains(TAG))
            .map(|l| l.trim().to_string()),
        running,
    })
}

#[tauri::command]
pub fn save_restore_point(id: String) -> Result<RestorePoint, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first — restore points are taken while it is stopped.".into(),
        );
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    let _ = img(&disk, &["snapshot", "-d", TAG]);
    img(&disk, &["snapshot", "-c", TAG])?;
    restore_point(id)
}

#[tauri::command]
pub fn go_back(id: String) -> Result<RestorePoint, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first — going back rewrites its disk, so it has to be stopped."
                .into(),
        );
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    if !img(&disk, &["snapshot", "-l"])
        .unwrap_or_default()
        .contains(TAG)
    {
        return Err("There is no restore point yet. Save one while the machine is stopped.".into());
    }
    img(&disk, &["snapshot", "-a", TAG])?;
    restore_point(id)
}

#[derive(Serialize, Clone)]
pub struct ResetReport {
    pub machines: usize,
    pub custom_distros: usize,
    pub images: usize,
}

/// Erase every machine, image and custom distro, and put settings back to
/// their defaults. `machines = false` only resets settings, which fixes a mess
/// of preferences without touching a single disk. The shared folders under
/// %USERPROFILE%\AnyOS are deliberately kept: those are the person's own files.
#[tauri::command]
pub async fn reset_all(
    state: State<'_, crate::AppState>,
    machines: bool,
) -> Result<ResetReport, String> {
    let all = store::list();
    let mut count = 0;
    let mut custom = 0;
    let mut images = 0;

    if machines {
        for rec in &all {
            vm::stop_vm_inner(&state, &rec.id).await;
        }
        // Sweep the directory itself rather than only the ids we parsed: a
        // half-written record or a renamed folder should not survive a reset.
        if let Ok(entries) = std::fs::read_dir(store::vms_dir()) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() && std::fs::remove_dir_all(&path).is_ok() {
                    count += 1;
                }
            }
        }
        custom = crate::catalog::clear_custom().unwrap_or(0);
        let dir = store::images_dir();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                // The Workbench base image is part of the app's runtime, not a
                // per-user download. Keeping it means "Start over" does not
                // force a multi-gigabyte setup download again.
                if entry.file_name() == "workbench.qcow2" {
                    continue;
                }
                if std::fs::remove_file(entry.path()).is_ok() {
                    images += 1;
                }
            }
        }
    }

    crate::settings::save_settings(settings::Settings::default())?;

    Ok(ResetReport {
        machines: count,
        custom_distros: custom,
        images,
    })
}
