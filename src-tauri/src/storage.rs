//! Background VM storage watch.
//!
//! While a machine runs, its guest agent reports filesystem free space. When
//! space runs low, AnyOS checks how much room the host drive has, works out a
//! sensible extension (based on the task currently installing, if known), and
//! either asks the person with a persistent in-app alert or — when the
//! optional auto-extend setting is on — grows the disk itself.
//!
//! The actual live resize lives in `vm::extend_vm_storage_inner`: QEMU grows
//! the qcow2 disk through the monitor (`block_resize disk0`) and the guest
//! grows its partition and filesystem over SSH without a reboot.

use crate::{agent, qemu, settings, store, vm};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// Leave this much host drive space untouched when extending a machine disk.
pub const HOST_RESERVE_MB: u64 = 4096;
/// Hard cap for a machine's virtual disk (matches the Tune modal limit).
pub const MAX_DISK_GB: u32 = 512;
const LOW_FREE_MB_FLOOR: u64 = 2048;
const LOW_FREE_PERCENT: u64 = 6;
const CRITICAL_FREE_MB: u64 = 512;
const DEFAULT_EXTRA_GB: u32 = 10;
const MIN_EXTRA_GB: u32 = 8;
const CHECK_SECONDS: u64 = 8;

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ActiveTask {
    pub label: String,
    pub disk_mb: Option<u64>,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct StorageReport {
    pub vm_id: String,
    pub vm_name: String,
    pub running: bool,
    pub disk_gb: u32,
    pub total_mb: u64,
    pub free_mb: u64,
    pub used_mb: u64,
    pub host_free_mb: u64,
    pub low: bool,
    pub critical: bool,
    pub task_label: Option<String>,
    pub task_disk_mb: Option<u64>,
    pub extra_gb: u32,
    pub new_disk_gb: u32,
    pub host_free_needed_mb: u64,
    pub host_can_extend: bool,
}

#[derive(Serialize, Clone, Debug)]
struct StorageError {
    vm_id: String,
    message: String,
}

struct TaskEntry {
    id: u64,
    task: ActiveTask,
}

static TASKS: OnceLock<Mutex<HashMap<String, Vec<TaskEntry>>>> = OnceLock::new();
static NEXT_TASK: AtomicU64 = AtomicU64::new(1);

fn tasks() -> &'static Mutex<HashMap<String, Vec<TaskEntry>>> {
    TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Removes a task from the active registry when the install finishes.
pub struct TaskGuard {
    vm_id: String,
    id: u64,
}

impl Drop for TaskGuard {
    fn drop(&mut self) {
        if let Ok(mut map) = tasks().lock() {
            if let Some(list) = map.get_mut(&self.vm_id) {
                list.retain(|entry| entry.id != self.id);
                if list.is_empty() {
                    map.remove(&self.vm_id);
                }
            }
        }
    }
}

/// Register a background task so a low-storage alert can name what is running
/// and how much room it is expected to need.
pub fn begin_task(vm_id: &str, label: impl Into<String>, disk_mb: Option<u64>) -> TaskGuard {
    let id = NEXT_TASK.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut map) = tasks().lock() {
        map.entry(vm_id.to_string()).or_default().push(TaskEntry {
            id,
            task: ActiveTask {
                label: label.into(),
                disk_mb,
            },
        });
    }
    TaskGuard {
        vm_id: vm_id.to_string(),
        id,
    }
}

pub fn current_task(vm_id: &str) -> Option<ActiveTask> {
    tasks().lock().ok().and_then(|map| {
        map.get(vm_id)
            .and_then(|list| list.last())
            .map(|e| e.task.clone())
    })
}

/// Low when less than 2 GB or less than 6% of the Linux filesystem is free.
pub fn is_low_space(total_mb: u64, free_mb: u64) -> bool {
    total_mb > 0
        && (free_mb < LOW_FREE_MB_FLOOR
            || free_mb.saturating_mul(100) < total_mb.saturating_mul(LOW_FREE_PERCENT))
}

pub fn is_critical_space(free_mb: u64) -> bool {
    free_mb < CRITICAL_FREE_MB
}

/// Host space needed (in MB) to add `extra_gb` to a virtual disk while keeping
/// a safe amount of free space on the Windows drive.
pub fn host_space_needed_mb(extra_gb: u32) -> u64 {
    u64::from(extra_gb) * 1024 + HOST_RESERVE_MB
}

/// Even-GB extension suggestion. A known task asks for its estimated disk use
/// plus 2 GB of headroom minus what is already free, with an 8 GB minimum (for
/// example an 8 GB task with almost no free space asks for 10 GB). Unknown
/// tasks always ask for 10 GB. Results are rounded up to an even number and
/// capped by the 512 GB disk limit.
pub fn suggested_extra_gb(disk_gb: u32, free_mb: u64, task: Option<&ActiveTask>) -> u32 {
    let max_extra = MAX_DISK_GB.saturating_sub(disk_gb);
    if max_extra < 2 {
        return 0;
    }
    let free_gb = (free_mb / 1024) as u32;
    let to_add = match task.and_then(|t| t.disk_mb) {
        Some(mb) => {
            let task_gb = mb.div_ceil(1024) as u32;
            task_gb
                .saturating_add(2)
                .saturating_sub(free_gb)
                .max(MIN_EXTRA_GB)
        }
        None => DEFAULT_EXTRA_GB,
    };
    let rounded = to_add.div_ceil(2) * 2;
    rounded.min(max_extra)
}

fn report_from_parts(
    rec: &store::VmRecord,
    total_mb: u64,
    free_mb: u64,
    host_free_mb: u64,
    task: Option<ActiveTask>,
) -> StorageReport {
    let low = is_low_space(total_mb, free_mb);
    let critical = is_critical_space(free_mb);
    let extra_gb = suggested_extra_gb(rec.disk_gb, free_mb, task.as_ref());
    let new_disk_gb = rec.disk_gb.saturating_add(extra_gb);
    let host_free_needed_mb = if extra_gb > 0 {
        host_space_needed_mb(extra_gb)
    } else {
        0
    };
    let host_can_extend = extra_gb > 0 && host_free_mb >= host_free_needed_mb;
    StorageReport {
        vm_id: rec.id.clone(),
        vm_name: rec.name.clone(),
        running: true,
        disk_gb: rec.disk_gb,
        total_mb,
        free_mb,
        used_mb: total_mb.saturating_sub(free_mb),
        host_free_mb,
        low,
        critical,
        task_label: task.as_ref().map(|t| t.label.clone()),
        task_disk_mb: task.and_then(|t| t.disk_mb),
        extra_gb,
        new_disk_gb,
        host_free_needed_mb,
        host_can_extend,
    }
}

/// A live report for one machine (used by the alert modal/tests; the watcher
/// builds the same report from the guest agent on its own).
#[tauri::command]
pub async fn storage_report(id: String) -> Result<StorageReport, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = vm::record_alive(&rec);
    let health = if running {
        agent::health_quick(rec.agent_port, &rec.agent_token).await
    } else {
        None
    };
    let host_free_mb = qemu::disk_free_mb(&store::data_dir());
    let task = current_task(&id);
    match health {
        Some(h) => Ok(report_from_parts(
            &rec,
            h.disk_total / (1024 * 1024),
            h.disk_free / (1024 * 1024),
            host_free_mb,
            task,
        )),
        None => Ok(report_from_parts(&rec, 0, 0, host_free_mb, task)),
    }
}

#[derive(Default)]
struct WatchState {
    active_key: Option<String>,
    snooze_until: Option<Instant>,
    suppress_until: Option<Instant>,
}

static WATCH: OnceLock<Mutex<HashMap<String, WatchState>>> = OnceLock::new();

fn watch_state() -> &'static Mutex<HashMap<String, WatchState>> {
    WATCH.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Called after a successful extension so the watcher waits for the guest's
/// new free-space report before deciding anything else.
pub fn note_extended(vm_id: &str, suppress_seconds: u64) {
    if let Ok(mut map) = watch_state().lock() {
        let entry = map.entry(vm_id.to_string()).or_default();
        entry.active_key = None;
        entry.suppress_until = Some(Instant::now() + Duration::from_secs(suppress_seconds));
    }
}

/// Dismiss an alert for a while (default 15 minutes).
#[tauri::command]
pub fn snooze_storage_alert(vm_id: String, minutes: Option<u32>) -> Result<(), String> {
    if vm_id.trim().is_empty() {
        return Err("Unknown machine.".into());
    }
    let mins = minutes.unwrap_or(15).clamp(1, 720);
    if let Ok(mut map) = watch_state().lock() {
        let entry = map.entry(vm_id).or_default();
        entry.snooze_until = Some(Instant::now() + Duration::from_secs(u64::from(mins) * 60));
        entry.active_key = None;
    }
    Ok(())
}

/// Watch every running machine from app start until it closes.
pub fn spawn_watcher(app: AppHandle) {
    let _ = std::thread::Builder::new()
        .name("anyos-storage-watch".into())
        .spawn(move || loop {
            let vms = store::list();
            let host_free_mb = qemu::disk_free_mb(&store::data_dir());
            let auto = settings::Settings::load().auto_extend_storage;
            for rec in &vms {
                if !vm::record_alive(rec) {
                    if let Ok(mut map) = watch_state().lock() {
                        map.remove(&rec.id);
                    }
                    continue;
                }
                let now = Instant::now();
                let (suppressed, snoozed) = match watch_state().lock() {
                    Ok(map) => match map.get(&rec.id) {
                        Some(st) => (
                            st.suppress_until.is_some_and(|t| t > now),
                            st.snooze_until.is_some_and(|t| t > now),
                        ),
                        None => (false, false),
                    },
                    Err(_) => (false, false),
                };
                if suppressed {
                    continue;
                }
                let Some(health) = tauri::async_runtime::block_on(agent::health_quick(
                    rec.agent_port,
                    &rec.agent_token,
                )) else {
                    continue;
                };
                let task = current_task(&rec.id);
                let report = report_from_parts(
                    rec,
                    health.disk_total / (1024 * 1024),
                    health.disk_free / (1024 * 1024),
                    host_free_mb,
                    task,
                );
                if !report.low || report.total_mb == 0 {
                    if let Ok(mut map) = watch_state().lock() {
                        if let Some(st) = map.get_mut(&rec.id) {
                            st.active_key = None;
                            st.snooze_until = None;
                        }
                    }
                    continue;
                }
                let fingerprint = format!(
                    "{}|{}|{}|{}|{}|{}",
                    u8::from(report.critical),
                    report.extra_gb,
                    report.disk_gb,
                    u8::from(report.host_can_extend),
                    report.task_label.clone().unwrap_or_default(),
                    report.task_disk_mb.unwrap_or(0)
                );

                if auto && report.host_can_extend && report.extra_gb > 0 {
                    let should_extend = watch_state()
                        .lock()
                        .map(|mut map| {
                            let st = map.entry(rec.id.clone()).or_default();
                            if st.snooze_until.is_some_and(|t| t > now)
                                || st.active_key.as_deref() == Some(fingerprint.as_str())
                            {
                                false
                            } else {
                                st.active_key = Some(fingerprint.clone());
                                true
                            }
                        })
                        .unwrap_or(false);
                    if should_extend {
                        match vm::extend_vm_storage_inner(&rec.id, Some(report.extra_gb)) {
                            Ok(result) => {
                                note_extended(&rec.id, if result.applied_live { 25 } else { 900 });
                                let _ = app.emit("anyos://storage-extended", &result);
                            }
                            Err(message) => {
                                let _ = app.emit(
                                    "anyos://storage-error",
                                    StorageError {
                                        vm_id: rec.id.clone(),
                                        message,
                                    },
                                );
                            }
                        }
                    }
                } else if !snoozed {
                    let should_emit = watch_state()
                        .lock()
                        .map(|mut map| {
                            let st = map.entry(rec.id.clone()).or_default();
                            if st.active_key.as_deref() == Some(fingerprint.as_str()) {
                                false
                            } else {
                                st.active_key = Some(fingerprint.clone());
                                true
                            }
                        })
                        .unwrap_or(false);
                    if should_emit {
                        let _ = app.emit("anyos://storage-alert", &report);
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(CHECK_SECONDS));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn low_space_thresholds_cover_percent_and_floor() {
        assert!(is_low_space(64 * 1024, 3 * 1024)); // 3 GB on 64 GB < 6%
        assert!(is_low_space(64 * 1024, 1900)); // under 2 GB floor
        assert!(is_low_space(8 * 1024, 1800));
        assert!(!is_low_space(64 * 1024, 5 * 1024));
        assert!(!is_low_space(0, 0));
        assert!(is_critical_space(400));
        assert!(!is_critical_space(800));
    }

    #[test]
    fn suggested_extension_names_extra_for_a_task_or_defaults() {
        // 8 GB task with 1.2 GB free -> needs 10 GB (task + 2 GB headroom, rounded).
        let task = ActiveTask {
            label: "Installing Test Pack".into(),
            disk_mb: Some(8 * 1024),
        };
        assert_eq!(suggested_extra_gb(64, 1200, Some(&task)), 10);
        // 8 GB task with almost no free space -> 8 + 2 GB headroom = 10 GB.
        assert_eq!(suggested_extra_gb(64, 100, Some(&task)), 10);
        // Task with 2.3 GB estimate and almost no free space -> minimum 8 GB.
        let small = ActiveTask {
            label: "Installing Small Pack".into(),
            disk_mb: Some(2300),
        };
        assert_eq!(suggested_extra_gb(64, 200, Some(&small)), 8);
        // No known task -> default 10 GB, independent of how low free space is.
        assert_eq!(suggested_extra_gb(64, 500, None), 10);
        assert_eq!(suggested_extra_gb(64, 2000, None), 10);
        // 512 GB limit caps the suggestion to what is left.
        assert_eq!(suggested_extra_gb(510, 500, None), 2);
        assert_eq!(suggested_extra_gb(512, 500, None), 0);
        // Host space includes a 4 GB reserve.
        assert_eq!(host_space_needed_mb(10), 14 * 1024);
    }

    #[test]
    fn report_marks_host_capacity_and_task_details() {
        let rec: store::VmRecord = serde_json::from_str(
            r#"{
              "id":"vm-storage-test","name":"Test PC","distro_id":"anyos-workbench",
              "distro_name":"AnyOS Workbench","memory_mb":4096,"cpus":4,
              "disk_gb":64,"created_at":"2026-01-01T00:00:00Z",
              "source_kind":"workbench","iso_path":null,"cloud_image":null,
              "seed_path":null,"vnc_display":50,"ssh_port":0
            }"#,
        )
        .unwrap();
        let task = ActiveTask {
            label: "Installing 3D pack".into(),
            disk_mb: Some(2300),
        };
        let report = report_from_parts(&rec, 63 * 1024, 300, 100 * 1024, Some(task));
        assert!(report.low && report.critical);
        assert_eq!(report.extra_gb, 8);
        assert_eq!(report.new_disk_gb, 72);
        assert!(report.host_can_extend);
        assert_eq!(report.task_label.as_deref(), Some("Installing 3D pack"));
        let tight = report_from_parts(&rec, 63 * 1024, 300, 8 * 1024, None);
        assert!(!tight.host_can_extend);
        assert_eq!(tight.extra_gb, 10);
        assert_eq!(tight.host_free_needed_mb, 14 * 1024);
    }

    #[test]
    fn task_registry_tracks_nested_tasks_and_cleans_up() {
        let vm_id = "task-registry-test-vm";
        assert_eq!(current_task(vm_id), None);
        let first = begin_task(vm_id, "First task", Some(1024));
        assert_eq!(current_task(vm_id).unwrap().label, "First task");
        let second = begin_task(vm_id, "Second task", None);
        assert_eq!(current_task(vm_id).unwrap().label, "Second task");
        drop(second);
        assert_eq!(current_task(vm_id).unwrap().label, "First task");
        drop(first);
        assert_eq!(current_task(vm_id), None);
    }
}
