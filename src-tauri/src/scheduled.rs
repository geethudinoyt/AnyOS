//! Scheduled restore points (item 54) and scheduled project/config backups
//! (item 138).
//!
//! A small background watcher runs every ten seconds. When the configured
//! interval has elapsed it:
//!   * saves a restore point (`anyos-<stamp>-scheduled`) on every stopped
//!     machine (a running machine is skipped because WHPX cannot snapshot live
//!     RAM safely, and it is picked up after its next shutdown);
//!   * writes a zip into the visible `AnyOS/Backups/scheduled` folder with a
//!     sanitized settings + machine configuration export and the project files
//!     from every machine's shared folder (heavy churn folders are skipped and
//!     no passwords, tokens or keys are included). Old scheduled zips beyond
//!     the retention count are removed.
//!
//! The same jobs can be run immediately from Settings or the natural-language
//! action planner via `run_scheduled_snapshot_now` / `run_scheduled_backup_now`.

use crate::{audit, backups, clock, settings, store, tools, vm};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const IGNORED_DIRS: [&str; 8] = [
    ".git",
    "node_modules",
    "target",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
    ".pytest_cache",
];
const MAX_BACKUP_FILE_BYTES: u64 = 100 * 1024 * 1024;
const MAX_BACKUP_TOTAL_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const WATCH_SECONDS: u64 = 10;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct ScheduleState {
    #[serde(default)]
    last_snapshot_epoch: u64,
    #[serde(default)]
    last_snapshot_note: String,
    #[serde(default)]
    last_backup_epoch: u64,
    #[serde(default)]
    last_backup_note: String,
    #[serde(default)]
    last_backup_path: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct MaintenanceStatus {
    pub snapshot_every_minutes: u32,
    pub backup_every_minutes: u32,
    pub backup_keep: u32,
    pub last_snapshot_at: Option<String>,
    pub last_snapshot_note: String,
    pub last_backup_at: Option<String>,
    pub last_backup_note: String,
    pub last_backup_path: String,
    pub backup_dir: String,
    pub scheduled_backup_count: usize,
    pub scheduled_backup_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct BackupOutcome {
    pub path: String,
    pub bytes: u64,
    pub files: usize,
    pub machines: usize,
    pub message: String,
}

fn now_epoch() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn epoch_to_rfc3339(epoch: u64) -> Option<String> {
    if epoch == 0 {
        return None;
    }
    let dt = time::OffsetDateTime::from_unix_timestamp(epoch as i64).ok()?;
    dt.format(&time::format_description::well_known::Rfc3339)
        .ok()
}

fn state_path() -> PathBuf {
    store::data_dir().join("schedule-state.json")
}

fn load_state() -> ScheduleState {
    std::fs::read_to_string(state_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

fn save_state(state: &ScheduleState) {
    if let Ok(json) = serde_json::to_string_pretty(state) {
        let _ = std::fs::write(state_path(), json);
    }
}

/// Is a scheduled job due? `interval_minutes == 0` means disabled. A job that
/// has never run is due as soon as it is enabled (so turning on a schedule
/// takes effect at the next watcher tick instead of waiting a whole interval).
pub fn is_due(last_epoch: u64, now_epoch: u64, interval_minutes: u32) -> bool {
    if interval_minutes == 0 {
        return false;
    }
    if last_epoch == 0 {
        return true;
    }
    now_epoch >= last_epoch.saturating_add(u64::from(interval_minutes).saturating_mul(60))
}

fn scheduled_dir() -> PathBuf {
    backups::backups_dir().join("scheduled")
}

fn scheduled_zips() -> Vec<(String, u64)> {
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(scheduled_dir()) else {
        return out;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with("anyos-scheduled-") && name.ends_with(".zip") {
            if let Ok(meta) = entry.metadata() {
                if meta.is_file() {
                    out.push((name, meta.len()));
                }
            }
        }
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    out
}

fn safe_name(text: &str, fallback: &str) -> String {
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
        fallback.into()
    } else {
        out
    }
}

fn collect_files(
    root: &Path,
    dir: &Path,
    prefix: &str,
    out: &mut Vec<(String, PathBuf, u64)>,
    total: &mut u64,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".anyos-tmp") || lower.ends_with(".anyos-tmp.tmp") {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            if IGNORED_DIRS
                .iter()
                .any(|ignored| name.eq_ignore_ascii_case(ignored))
            {
                continue;
            }
            collect_files(root, &path, prefix, out, total);
        } else if meta.is_file() && meta.len() <= MAX_BACKUP_FILE_BYTES {
            if total.saturating_add(meta.len()) > MAX_BACKUP_TOTAL_BYTES {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .unwrap_or_else(|_| name.clone());
            out.push((format!("{prefix}/{rel}"), path, meta.len()));
            *total = total.saturating_add(meta.len());
        }
    }
}

fn create_backup_zip() -> Result<BackupOutcome, String> {
    let dir = scheduled_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("Could not create backup folder: {e}"))?;
    let stamp = clock::utc_stamp();
    let base = format!("anyos-scheduled-{stamp}");
    let mut filename = format!("{base}.zip");
    let mut n = 2;
    while dir.join(&filename).exists() {
        filename = format!("{base}-{n}.zip");
        n += 1;
    }
    let dest = dir.join(&filename);
    let part = dest.with_extension("zip.part");

    let mut zip = zip::ZipWriter::new(
        std::fs::File::create(&part).map_err(|e| format!("Could not create backup zip: {e}"))?,
    );
    let text_opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let file_opts = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .large_file(true);

    let config = tools::build_config_file();
    let config_json = serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?;

    let machines: Vec<store::VmRecord> = store::list().into_iter().filter(|r| !r.builder).collect();
    let mut used_slugs: Vec<String> = Vec::new();
    let mut files: Vec<(String, PathBuf, u64)> = Vec::new();
    let mut total: u64 = 0;
    let mut project_machines = 0usize;
    for rec in &machines {
        let share = rec.share_dir();
        if !share.is_dir() {
            continue;
        }
        let mut slug = safe_name(&rec.name, "machine");
        if used_slugs.contains(&slug) {
            slug = format!("{slug}-{}", &rec.id[..8.min(rec.id.len())]);
        }
        used_slugs.push(slug.clone());
        let mut machine_files = Vec::new();
        collect_files(
            &share,
            &share,
            &format!("projects/{slug}"),
            &mut machine_files,
            &mut total,
        );
        if !machine_files.is_empty() {
            project_machines += 1;
            files.extend(machine_files);
        }
    }
    let manifest = serde_json::json!({
        "schema": 1,
        "kind": "anyos-scheduled-backup",
        "created_at": clock::utc_rfc3339(),
        "app_version": env!("CARGO_PKG_VERSION"),
        "machines": machines.len(),
        "project_machines": project_machines,
        "files": files.len(),
        "project_bytes": total,
        "note": "Config uses the sanitized AnyOS export (no passwords, tokens or keys). Heavy churn folders (.git, node_modules, target, caches) and files over 100 MB are skipped.",
    });
    let manifest_json = serde_json::to_string_pretty(&manifest).map_err(|e| e.to_string())?;

    let write_result: Result<(), String> = (|| {
        zip.start_file("manifest.json", text_opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(manifest_json.as_bytes())
            .map_err(|e| e.to_string())?;
        zip.start_file("config.json", text_opts)
            .map_err(|e| e.to_string())?;
        zip.write_all(config_json.as_bytes())
            .map_err(|e| e.to_string())?;
        for (name, path, _) in &files {
            zip.start_file(name.as_str(), file_opts)
                .map_err(|e| e.to_string())?;
            let mut input = std::fs::File::open(path)
                .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
            std::io::copy(&mut input, &mut zip).map_err(|e| e.to_string())?;
        }
        zip.finish().map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = write_result {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Scheduled backup failed: {e}"));
    }
    if let Err(e) = std::fs::rename(&part, &dest) {
        let _ = std::fs::remove_file(&part);
        return Err(format!("Could not finish the scheduled backup: {e}"));
    }
    let bytes = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);

    // Retention: keep only the newest N scheduled zips.
    let keep = settings::Settings::load().backup_keep.clamp(1, 100) as usize;
    let zips = scheduled_zips();
    for (name, _) in zips.iter().skip(keep) {
        let _ = std::fs::remove_file(dir.join(name));
    }

    let message = format!(
        "Backed up {} project file(s) from {} machine(s) and all machine configs ({:.1} KB).",
        files.len(),
        project_machines,
        bytes as f64 / 1024.0
    );
    audit::record(
        "backup.scheduled",
        &format!("{message} Saved as {}", dest.display()),
    );
    Ok(BackupOutcome {
        path: dest.display().to_string(),
        bytes,
        files: files.len(),
        machines: machines.len(),
        message,
    })
}

fn run_snapshot_job() -> (u32, String) {
    let mut saved = 0u32;
    let mut skipped_running = 0u32;
    let mut errors: Vec<String> = Vec::new();
    for rec in store::list()
        .into_iter()
        .filter(|r| !r.builder && !r.tutorial)
    {
        if vm::record_alive(&rec) {
            skipped_running += 1;
            continue;
        }
        match crate::safety::create_restore_point(rec.id.clone(), Some("scheduled".into())) {
            Ok(_) => saved += 1,
            Err(e) => errors.push(format!("{}: {}", rec.name, e)),
        }
    }
    let note = if errors.is_empty() {
        if saved > 0 {
            format!(
                "Saved {saved} scheduled restore point{} ({} running machine{} skipped).",
                if saved == 1 { "" } else { "s" },
                skipped_running,
                if skipped_running == 1 { "" } else { "s" }
            )
        } else if skipped_running > 0 {
            format!(
                "Skipped {skipped_running} running machine{} - restore points are saved after they stop.",
                if skipped_running == 1 { "" } else { "s" }
            )
        } else {
            "No personal machines to snapshot.".to_string()
        }
    } else {
        format!("Saved {saved}, errors: {}", errors.join("; "))
    };
    (saved, note)
}

fn run_backup_job() -> Result<BackupOutcome, String> {
    create_backup_zip()
}

static SCHEDULE_BUSY: AtomicBool = AtomicBool::new(false);

fn busy_guard() -> Option<Guard> {
    if SCHEDULE_BUSY
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return None;
    }
    Some(Guard)
}

struct Guard;
impl Drop for Guard {
    fn drop(&mut self) {
        SCHEDULE_BUSY.store(false, Ordering::SeqCst);
    }
}

/// One scheduler tick: run due snapshot and backup jobs. Public so tests and
/// the planner can invoke the same logic.
pub fn tick() {
    let Some(_guard) = busy_guard() else {
        return;
    };
    let settings = settings::Settings::load();
    let mut state = load_state();
    let now = now_epoch();
    let mut changed = false;
    if is_due(
        state.last_snapshot_epoch,
        now,
        settings.snapshot_schedule_minutes,
    ) {
        let (_, note) = run_snapshot_job();
        state.last_snapshot_epoch = now;
        state.last_snapshot_note = note;
        changed = true;
    }
    if is_due(
        state.last_backup_epoch,
        now,
        settings.backup_schedule_minutes,
    ) {
        match run_backup_job() {
            Ok(out) => {
                state.last_backup_note = out.message;
                state.last_backup_path = out.path;
            }
            Err(e) => {
                state.last_backup_note = format!("Scheduled backup failed: {e}");
            }
        }
        state.last_backup_epoch = now;
        changed = true;
    }
    if changed {
        save_state(&state);
    }
}

pub fn spawn_watcher() {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(WATCH_SECONDS)).await;
            let _ = tauri::async_runtime::spawn_blocking(tick).await;
        }
    });
}

fn status_inner() -> MaintenanceStatus {
    let settings = settings::Settings::load();
    let state = load_state();
    let zips = scheduled_zips();
    MaintenanceStatus {
        snapshot_every_minutes: settings.snapshot_schedule_minutes,
        backup_every_minutes: settings.backup_schedule_minutes,
        backup_keep: settings.backup_keep,
        last_snapshot_at: epoch_to_rfc3339(state.last_snapshot_epoch),
        last_snapshot_note: state.last_snapshot_note,
        last_backup_at: epoch_to_rfc3339(state.last_backup_epoch),
        last_backup_note: state.last_backup_note,
        last_backup_path: state.last_backup_path,
        backup_dir: scheduled_dir().display().to_string(),
        scheduled_backup_count: zips.len(),
        scheduled_backup_bytes: zips.iter().map(|(_, size)| *size).sum(),
    }
}

#[tauri::command]
pub fn maintenance_status() -> MaintenanceStatus {
    status_inner()
}

/// Run a scheduled restore point pass right now (the Settings "Run now"
/// button, the planner and tests).
#[tauri::command]
pub fn run_scheduled_snapshot_now() -> Result<String, String> {
    let Some(_guard) = busy_guard() else {
        return Err("A scheduled backup or snapshot is already running.".into());
    };
    let (_, note) = run_snapshot_job();
    let mut state = load_state();
    state.last_snapshot_epoch = now_epoch();
    state.last_snapshot_note = note.clone();
    save_state(&state);
    Ok(note)
}

/// Run a project + machine-config backup right now.
#[tauri::command]
pub fn run_scheduled_backup_now() -> Result<BackupOutcome, String> {
    let Some(_guard) = busy_guard() else {
        return Err("A scheduled backup or snapshot is already running.".into());
    };
    let out = run_backup_job()?;
    let mut state = load_state();
    state.last_backup_epoch = now_epoch();
    state.last_backup_note = out.message.clone();
    state.last_backup_path = out.path.clone();
    save_state(&state);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn due_math_treats_zero_as_off_and_first_run_as_due() {
        assert!(!is_due(0, 1000, 0));
        assert!(!is_due(1000, 5000, 0));
        assert!(is_due(0, 1000, 60));
        assert!(is_due(0, 0, 1));
        assert!(!is_due(1000, 1059, 1));
        assert!(is_due(1000, 1060, 1));
        assert!(is_due(1000, 5000, 60));
    }

    #[test]
    fn backup_slugs_are_filesystem_safe() {
        assert_eq!(safe_name("My Linux PC", "machine"), "my-linux-pc");
        assert_eq!(safe_name("../../evil", "machine"), "evil");
        assert_eq!(safe_name("", "machine"), "machine");
        assert!(safe_name(&"x".repeat(100), "m").len() <= 36);
    }

    #[test]
    fn scheduled_zip_names_sort_newest_last_semantically() {
        assert!("anyos-scheduled-20270102-010000.zip" > "anyos-scheduled-20270101-235959.zip");
    }
}
