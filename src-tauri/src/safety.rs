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

/// One internal qcow2 snapshot shown in the machine's backup panel.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct RestorePointInfo {
    pub tag: String,
    pub label: String,
    pub when: Option<String>,
}

fn valid_snapshot_tag(tag: &str) -> bool {
    (tag == TAG || tag.starts_with("anyos-"))
        && tag.len() <= 120
        && tag
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Pull AnyOS snapshot tags out of either `qemu-img snapshot -l` or QEMU's
/// monitor `info snapshots` output. Both print the tag as a whitespace column.
fn parse_anyos_tags(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        for token in line.split_whitespace() {
            let token =
                token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '-' && c != '_');
            if valid_snapshot_tag(token) && !out.iter().any(|t| t == token) {
                out.push(token.to_string());
            }
        }
    }
    out
}

fn info_for_tag(tag: &str) -> RestorePointInfo {
    if tag == TAG {
        return RestorePointInfo {
            tag: tag.into(),
            label: "Restore point".into(),
            when: None,
        };
    }
    let rest = tag.strip_prefix("anyos-").unwrap_or(tag);
    // "YYYYMMDD-HHMMSS" followed by an optional "-label".
    let (stamp, slug) = if rest.len() >= 15 {
        (&rest[..15], rest[15..].trim_start_matches('-'))
    } else {
        (rest, "")
    };
    let when = chrono::NaiveDateTime::parse_from_str(stamp, "%Y%m%d-%H%M%S")
        .ok()
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string());
    let label = if slug.is_empty() {
        "Restore point".to_string()
    } else {
        slug.replace('-', " ")
    };
    RestorePointInfo {
        tag: tag.into(),
        label,
        when,
    }
}

fn slugify_label(label: Option<&str>) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in label.unwrap_or("").trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 24 {
            break;
        }
    }
    out.trim_matches('-').to_string()
}

fn snapshot_tags(rec: &store::VmRecord) -> Result<Vec<String>, String> {
    let disk = store::vm_dir(&rec.id).join("disk.qcow2");
    let text = if vm::record_alive(rec) {
        vm::hmp_read(rec.monitor_port, "info snapshots")
    } else {
        img(&disk, &["snapshot", "-l"])?
    };
    let mut tags = parse_anyos_tags(&text);
    tags.sort_by(|a, b| b.cmp(a));
    Ok(tags)
}

pub fn list_restore_points_for(rec: &store::VmRecord) -> Result<Vec<RestorePointInfo>, String> {
    Ok(snapshot_tags(rec)?
        .iter()
        .map(|t| info_for_tag(t))
        .collect())
}

#[tauri::command]
pub fn list_restore_points(id: String) -> Result<Vec<RestorePointInfo>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    list_restore_points_for(&rec)
}

#[tauri::command]
pub fn create_restore_point(
    id: String,
    label: Option<String>,
) -> Result<Vec<RestorePointInfo>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first ? restore points are taken while it is stopped.".into(),
        );
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    let existing = snapshot_tags(&rec)?;
    let now = chrono::Utc::now();
    let slug = slugify_label(label.as_deref());
    let base = if slug.is_empty() {
        format!("anyos-{}", now.format("%Y%m%d-%H%M%S"))
    } else {
        format!("anyos-{}-{}", now.format("%Y%m%d-%H%M%S"), slug)
    };
    let mut tag = base.clone();
    let mut n = 2;
    while existing.contains(&tag) {
        tag = format!("{base}-{n}");
        n += 1;
    }
    img(&disk, &["snapshot", "-c", &tag])?;
    crate::onboarding::mark_restore_point_saved(&rec);
    crate::audit::record(
        "restore.create",
        &format!("Saved restore point {tag} on {}", rec.name),
    );
    // Retention policy: keep only the newest N points when configured.
    let keep = settings::Settings::load().restore_points_keep;
    prune_restore_points(&rec, &disk, keep);
    list_restore_points_for(&rec)
}

/// Which restore-point tags to delete when keeping the newest `keep` points.
/// `tags_newest_first` must already be sorted newest first; the older
/// unrestricted "anyos-restore" point is never pruned automatically.
pub fn tags_to_prune(tags_newest_first: &[String], keep: u32) -> Vec<String> {
    if keep == 0 {
        return Vec::new();
    }
    let keep = keep as usize;
    tags_newest_first
        .iter()
        .filter(|t| t.as_str() != TAG)
        .skip(keep)
        .cloned()
        .collect()
}

fn prune_restore_points(rec: &store::VmRecord, disk: &std::path::Path, keep: u32) -> Vec<String> {
    if keep == 0 {
        return Vec::new();
    }
    let Ok(tags) = snapshot_tags(rec) else {
        return Vec::new();
    };
    let doomed = tags_to_prune(&tags, keep);
    let mut removed = Vec::new();
    for tag in doomed {
        if img(disk, &["snapshot", "-d", &tag]).is_ok() {
            removed.push(tag);
        }
    }
    if !removed.is_empty() {
        crate::audit::record(
            "restore.prune",
            &format!(
                "Retention removed {} older restore point(s) on {} (keeping the newest {keep})",
                removed.len(),
                rec.name
            ),
        );
    }
    removed
}
#[tauri::command]
pub fn restore_to_point(id: String, tag: String) -> Result<Vec<RestorePointInfo>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first ? going back rewrites its disk, so it has to be stopped."
                .into(),
        );
    }
    if !valid_snapshot_tag(&tag) {
        return Err("Unknown restore point.".into());
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    if !snapshot_tags(&rec)?.contains(&tag) {
        return Err("That restore point no longer exists on this machine.".into());
    }
    img(&disk, &["snapshot", "-a", &tag])?;
    crate::audit::record(
        "restore.restore",
        &format!("Restored {tag} on {}", rec.name),
    );
    list_restore_points_for(&rec)
}

#[tauri::command]
pub fn delete_restore_point(id: String, tag: String) -> Result<Vec<RestorePointInfo>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err("Power the machine off first to delete its restore points.".into());
    }
    if !valid_snapshot_tag(&tag) {
        return Err("Unknown restore point.".into());
    }
    let disk = store::vm_dir(&id).join("disk.qcow2");
    if !snapshot_tags(&rec)?.contains(&tag) {
        return Err("That restore point no longer exists on this machine.".into());
    }
    img(&disk, &["snapshot", "-d", &tag])?;
    list_restore_points_for(&rec)
}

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
    crate::onboarding::mark_restore_point_saved(&rec);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_listing_finds_only_anyos_tags() {
        let listing = "Snapshot list:\nID        TAG                 VM SIZE                DATE       VM CLOCK     ICOUNT\n1         anyos-20261228-031500-before-pack 0 B 2026-12-28 03:15:00 00:00:00.000 0\n2         other-tool-snap 0 B 2026-12-28 03:15:00 00:00:00.000 0\n";
        let tags = parse_anyos_tags(listing);
        assert_eq!(tags, vec!["anyos-20261228-031500-before-pack"]);
        let info = info_for_tag(&tags[0]);
        assert_eq!(info.when.as_deref(), Some("2026-12-28 03:15:00 UTC"));
        assert_eq!(info.label, "before pack");
        assert_eq!(info_for_tag(TAG).label, "Restore point");
    }

    #[test]
    fn restore_point_labels_are_sanitized_and_bounded() {
        assert_eq!(
            slugify_label(Some("Before trying Blender!!")),
            "before-trying-blender"
        );
        assert_eq!(slugify_label(Some("   ")), "");
        assert_eq!(slugify_label(Some("../../etc/passwd")), "etc-passwd");
        assert!(slugify_label(Some(&"a".repeat(100))).len() <= 24);
        assert!(valid_snapshot_tag("anyos-20261228-031500"));
        assert!(!valid_snapshot_tag("anyos-../../x"));
        assert!(!valid_snapshot_tag("random"));
    }

    #[test]
    fn retention_keeps_the_newest_points_and_never_prunes_the_legacy_one() {
        let tags: Vec<String> = vec![
            "anyos-20261229-010000-third".into(),
            "anyos-20261229-005000-second".into(),
            "anyos-20261229-003000-first".into(),
            "anyos-20261228-230000-legacy".into(),
            TAG.into(),
        ];
        assert!(tags_to_prune(&tags, 0).is_empty());
        assert_eq!(
            tags_to_prune(&tags, 2),
            vec![
                "anyos-20261229-003000-first".to_string(),
                "anyos-20261228-230000-legacy".to_string()
            ]
        );
        assert!(tags_to_prune(&tags, 4).is_empty());
        assert!(tags_to_prune(&tags, 5).is_empty());
        assert_eq!(tags_to_prune(&tags, 1).len(), 3);
    }
}
