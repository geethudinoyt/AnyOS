//! Insight tools for Linux machines: live host/guest metrics, the guest
//! process list, a storage dashboard, virtual-disk health checks and repair,
//! and an in-guest benchmark with tuning advice.
//!
//! Everything here is read-only unless the person explicitly presses a repair
//! or kill action; those paths validate their inputs, refuse to touch a
//! running disk, and are recorded in the local audit log.

use crate::{agent, audit, backups, qemu, store, tools, vm};
use serde::Serialize;
use std::path::Path;

// ---------------------------------------------------------------------------
// Live metrics (item 79)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, Default)]
pub struct HostMetrics {
    /// Whole-PC CPU usage since the previous sample, 0-100.
    pub cpu_percent: f32,
    pub host_cpus: u32,
    pub host_mem_total_mb: u64,
    pub host_mem_avail_mb: u64,
    /// The Linux emulator process (QEMU): 100 means one full host core.
    pub qemu_cpu_percent: f32,
    pub qemu_rss_mb: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct VmMetrics {
    pub vm_id: String,
    pub running: bool,
    pub sampled_at: String,
    pub host: HostMetrics,
    pub guest: Option<agent::GuestMetrics>,
}

fn host_metrics(qemu_pid: Option<u32>) -> HostMetrics {
    let cap = qemu::host_capacity();
    let (total_mb, avail_mb) = host::memory_mb().unwrap_or((cap.memory_mb, 0));
    let cpu = host::host_cpu_percent();
    let (qemu_cpu, qemu_rss_mb) = match qemu_pid {
        Some(pid) if pid != 0 => host::process_usage(pid),
        _ => (0.0, 0),
    };
    HostMetrics {
        cpu_percent: cpu,
        host_cpus: cap.cpus,
        host_mem_total_mb: total_mb,
        host_mem_avail_mb: avail_mb,
        qemu_cpu_percent: qemu_cpu,
        qemu_rss_mb,
    }
}

/// Sample the host and one machine. Safe to call every second or two: the
/// guest side is a single short HTTP request to the agent, the host side uses
/// Windows process APIs (no PowerShell or WMI).
#[tauri::command]
pub async fn vm_metrics(id: String) -> Result<VmMetrics, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = vm::record_alive(&rec);
    let host = host_metrics(if running && rec.pid != 0 {
        Some(rec.pid)
    } else {
        None
    });
    // Safe mode skips folder sync, not the agent process itself: if the agent
    // is already installed in the guest it still answers, so metrics work.
    let guest = if running {
        agent::metrics(rec.agent_port, &rec.agent_token).await
    } else {
        None
    };
    Ok(VmMetrics {
        vm_id: rec.id,
        running,
        sampled_at: chrono::Utc::now().to_rfc3339(),
        host,
        guest,
    })
}

#[cfg(target_os = "windows")]
mod host {
    use std::collections::HashMap;
    use std::path::Path;
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    fn ft(v: FileTime) -> u64 {
        ((v.high as u64) << 32) | v.low as u64
    }

    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetSystemTimes(idle: *mut FileTime, kernel: *mut FileTime, user: *mut FileTime) -> i32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetProcessTimes(
            handle: *mut core::ffi::c_void,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            process: *mut core::ffi::c_void,
            counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    pub fn memory_mb() -> Option<(u64, u64)> {
        let mut status = MemoryStatusEx {
            length: std::mem::size_of::<MemoryStatusEx>() as u32,
            ..Default::default()
        };
        let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
        if ok == 0 {
            None
        } else {
            Some((status.total_phys / 1_048_576, status.avail_phys / 1_048_576))
        }
    }

    fn system_times() -> Option<(u64, u64)> {
        let (mut idle, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        let ok = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) };
        if ok == 0 {
            None
        } else {
            // GetSystemTimes counts idle inside kernel time as well.
            Some((ft(idle), ft(kernel).saturating_add(ft(user))))
        }
    }

    fn busy_percent(i0: u64, t0: u64, i1: u64, t1: u64) -> f32 {
        let dt = t1.saturating_sub(t0);
        if dt == 0 {
            return 0.0;
        }
        let di = i1.saturating_sub(i0).min(dt);
        ((dt - di) as f64 / dt as f64 * 100.0) as f32
    }

    type HostSample = Option<(u64, u64, Instant, f32)>;
    type ProcSamples = HashMap<u32, (u64, Instant, f32)>;
    static HOST_SAMPLE: OnceLock<Mutex<HostSample>> = OnceLock::new();
    static PROC_SAMPLES: OnceLock<Mutex<ProcSamples>> = OnceLock::new();

    /// Whole-PC CPU usage. The first call takes a short second reading so the
    /// value is real immediately; later calls diff against the previous one.
    pub fn host_cpu_percent() -> f32 {
        let Some(cur) = system_times() else {
            return 0.0;
        };
        let lock = HOST_SAMPLE.get_or_init(|| Mutex::new(None));
        let now = Instant::now();
        if let Ok(mut guard) = lock.lock() {
            if let Some((pi, pt, at, _)) = *guard {
                let dt = now.saturating_duration_since(at);
                if dt >= Duration::from_millis(40)
                    && dt < Duration::from_secs(30)
                    && cur.1 > pt
                    && cur.0 >= pi
                {
                    let pct = busy_percent(pi, pt, cur.0, cur.1);
                    *guard = Some((cur.0, cur.1, now, pct));
                    return pct;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(120));
        let Some(next) = system_times() else {
            return 0.0;
        };
        let pct = busy_percent(cur.0, cur.1, next.0, next.1);
        if let Ok(mut guard) = lock.lock() {
            *guard = Some((next.0, next.1, Instant::now(), pct));
        }
        pct
    }

    fn process_sample(pid: u32) -> Option<(u64, u64)> {
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if handle.is_null() {
            return None;
        }
        let (mut creation, mut exit, mut kernel, mut user) = (
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
            FileTime::default(),
        );
        let times_ok =
            unsafe { GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user) };
        let mut counters = ProcessMemoryCounters {
            cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
            page_fault_count: 0,
            peak_working_set_size: 0,
            working_set_size: 0,
            quota_peak_paged_pool_usage: 0,
            quota_paged_pool_usage: 0,
            quota_peak_non_paged_pool_usage: 0,
            quota_non_paged_pool_usage: 0,
            pagefile_usage: 0,
            peak_pagefile_usage: 0,
        };
        let mem_ok = unsafe { K32GetProcessMemoryInfo(handle, &mut counters, counters.cb) };
        unsafe { CloseHandle(handle) };
        if times_ok == 0 {
            return None;
        }
        let cpu = ft(kernel).saturating_add(ft(user));
        let rss = if mem_ok != 0 {
            counters.working_set_size as u64
        } else {
            0
        };
        Some((cpu, rss))
    }

    /// CPU usage (100 = one full core) and working set in MB for one process.
    pub fn process_usage(pid: u32) -> (f32, u64) {
        let Some((cur_cpu, rss)) = process_sample(pid) else {
            return (0.0, 0);
        };
        let lock = PROC_SAMPLES.get_or_init(|| Mutex::new(HashMap::new()));
        let now = Instant::now();
        if let Ok(mut map) = lock.lock() {
            if let Some(&(prev_cpu, at, _)) = map.get(&pid) {
                let dt = now.saturating_duration_since(at);
                if dt >= Duration::from_millis(40)
                    && dt < Duration::from_secs(30)
                    && cur_cpu >= prev_cpu
                {
                    let pct = cpu_percent_from(prev_cpu, cur_cpu, dt);
                    map.insert(pid, (cur_cpu, now, pct));
                    if map.len() > 64 {
                        map.retain(|_, (_, at, _)| {
                            now.saturating_duration_since(*at) < Duration::from_secs(120)
                        });
                    }
                    return (pct, rss / 1_048_576);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(100));
        let Some((next_cpu, rss2)) = process_sample(pid) else {
            return (0.0, rss / 1_048_576);
        };
        let pct = cpu_percent_from(cur_cpu, next_cpu, Duration::from_millis(100));
        if let Ok(mut map) = lock.lock() {
            map.insert(pid, (next_cpu, Instant::now(), pct));
        }
        (pct, rss2 / 1_048_576)
    }

    fn cpu_percent_from(prev_100ns: u64, cur_100ns: u64, dt: Duration) -> f32 {
        let secs = dt.as_secs_f64();
        if secs <= 0.0 {
            return 0.0;
        }
        let used = cur_100ns.saturating_sub(prev_100ns) as f64 / 1e7;
        ((used / secs) * 100.0).min(1600.0) as f32
    }

    /// Free and total bytes on the volume holding `path`.
    pub fn disk_space_bytes(path: &Path) -> (u64, u64) {
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        extern "system" {
            fn GetDiskFreeSpaceExW(
                directory: *const u16,
                free_to_caller: *mut u64,
                total: *mut u64,
                total_free: *mut u64,
            ) -> i32;
        }
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let (mut free, mut total, mut total_free) = (0u64, 0u64, 0u64);
        let ok =
            unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) };
        if ok == 0 {
            (0, 0)
        } else {
            (free, total)
        }
    }
}

/// Whole-PC CPU usage in percent (0-100). Shared with the power watcher's
/// host-load guard. The first call takes a short second reading.
pub fn host_cpu_percent() -> f32 {
    host::host_cpu_percent()
}

#[cfg(not(target_os = "windows"))]
mod host {
    use std::path::Path;
    use std::time::Duration;

    pub fn memory_mb() -> Option<(u64, u64)> {
        None
    }
    pub fn host_cpu_percent() -> f32 {
        0.0
    }
    pub fn process_usage(_pid: u32) -> (f32, u64) {
        (0.0, 0)
    }
    pub fn disk_space_bytes(_path: &Path) -> (u64, u64) {
        (0, 0)
    }
}

// ---------------------------------------------------------------------------
// Guest processes (item 80)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct GuestProcess {
    pub pid: i64,
    pub cpu_percent: f32,
    pub mem_percent: f32,
    pub rss_kb: u64,
    pub elapsed_secs: u64,
    pub command: String,
    pub args: String,
}

/// `ps -eo pid=,pcpu=,pmem=,rss=,etimes=,comm=,args=` rows. The command name
/// may contain spaces in rare cases, so the first six columns are taken by
/// position and everything left over is the argument string.
pub fn parse_ps(output: &str) -> Vec<GuestProcess> {
    let mut out = Vec::new();
    for line in output.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut rest = line;
        let mut cols: Vec<&str> = Vec::with_capacity(6);
        for _ in 0..6 {
            let Some((tok, tail)) = split_token(rest) else {
                break;
            };
            cols.push(tok);
            rest = tail;
        }
        if cols.len() < 6 {
            continue;
        }
        let Some(pid) = cols[0].parse::<i64>().ok() else {
            continue;
        };
        let Ok(cpu_percent) = cols[1].parse::<f32>() else {
            continue;
        };
        let Ok(mem_percent) = cols[2].parse::<f32>() else {
            continue;
        };
        let Ok(rss_kb) = cols[3].parse::<u64>() else {
            continue;
        };
        let Ok(elapsed_secs) = cols[4].parse::<u64>() else {
            continue;
        };
        out.push(GuestProcess {
            pid,
            cpu_percent,
            mem_percent,
            rss_kb,
            elapsed_secs,
            command: cols[5].to_string(),
            args: rest.trim().to_string(),
        });
    }
    out
}

fn split_token(text: &str) -> Option<(&str, &str)> {
    let text = text.trim_start();
    if text.is_empty() {
        return None;
    }
    match text.find(char::is_whitespace) {
        Some(i) => Some((&text[..i], &text[i..])),
        None => Some((text, "")),
    }
}

/// The busiest processes inside the running Linux machine.
#[tauri::command]
pub async fn list_guest_processes(id: String) -> Result<Vec<GuestProcess>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("Start the machine first — its processes only exist while it runs.".into());
    }
    let port = rec.ssh_port;
    let user = rec.user();
    tauri::async_runtime::spawn_blocking(move || {
        let mut output = String::new();
        vm::ssh_script(
            port,
            &user,
            "LC_ALL=C ps -eo pid=,pcpu=,pmem=,rss=,etimes=,comm=,args= --sort=-pcpu 2>/dev/null | head -n 40\n",
            |line| {
                output.push_str(line);
                output.push('\n');
            },
        );
        parse_ps(&output)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Shell processes that the desktop needs; stopping them would be confusing
/// rather than helpful. Users can still use the terminal for anything else.
const PROTECTED_COMMANDS: [&str; 17] = [
    "systemd",
    "sshd",
    "Xorg",
    "Xwayland",
    "xfce4-session",
    "xfwm4",
    "xfdesktop",
    "lightdm",
    "dbus-daemon",
    "anyos-agent",
    "systemd-journal",
    "systemd-logind",
    "systemd-userdbd",
    "NetworkManager",
    "pulseaudio",
    "pipewire",
    "polkitd",
];

fn command_protected(comm: &str) -> bool {
    let comm = comm.trim();
    PROTECTED_COMMANDS
        .iter()
        .any(|p| comm == *p || (comm.len() >= 15 && p.starts_with(comm)))
}

/// Ask one guest process to stop (`SIGTERM`). Only positive PIDs above 1 and
/// no core desktop daemon are accepted, so a typo cannot take the desktop down.
#[tauri::command]
pub async fn kill_guest_process(id: String, pid: i64) -> Result<String, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("Start the machine first — its processes only exist while it runs.".into());
    }
    if pid <= 1 || pid > i32::MAX as i64 {
        return Err("That process id cannot be stopped from AnyOS.".into());
    }
    let name = rec.name.clone();
    let message = tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let port = rec.ssh_port;
        let user = rec.user();
        let script = format!(
            "LC_ALL=C comm=$(ps -o comm= -p {pid} 2>/dev/null | head -n 1)\n\
             echo \"ANYOS_COMM=$comm\"\n\
             echo ANYOS_KILL_BEGIN\n\
             kill -TERM {pid} 2>&1 || sudo -n kill -TERM {pid} 2>&1 || true\n\
             sleep 0.3\n\
             echo ANYOS_KILL_END\n"
        );
        let mut output = String::new();
        vm::ssh_script(port, &user, &script, |line| {
            output.push_str(line);
            output.push('\n');
        });
        let comm = output
            .lines()
            .find_map(|l| l.strip_prefix("ANYOS_COMM="))
            .unwrap_or("")
            .trim()
            .to_string();
        if comm.is_empty() {
            return Err(format!("No process with PID {pid} is running inside Linux."));
        }
        if command_protected(&comm) {
            return Err(format!(
                "{comm} (PID {pid}) is part of the Linux desktop or system services. Stop the whole machine instead of killing it."
            ));
        }
        let between: String = output
            .split("ANYOS_KILL_BEGIN")
            .nth(1)
            .unwrap_or("")
            .split("ANYOS_KILL_END")
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        if between.contains("Operation not permitted")
            || between.contains("No such process")
            || between.contains("not permitted")
        {
            let reason = between.lines().next().unwrap_or("the system refused the signal").to_string();
            return Err(format!("Linux would not stop {comm} (PID {pid}): {reason}"));
        }
        Ok(format!("Asked {comm} (PID {pid}) to stop."))
    })
    .await
    .map_err(|e| e.to_string())??;
    audit::record(
        "process.kill",
        &format!("Stopped process {pid} inside {name} ({message})"),
    );
    Ok(message)
}

// ---------------------------------------------------------------------------
// Storage dashboard (item 87)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct VmStorage {
    pub id: String,
    pub name: String,
    pub running: bool,
    pub source_kind: String,
    pub disk_gb: u32,
    pub virtual_bytes: u64,
    pub actual_bytes: u64,
    pub file_bytes: u64,
    pub backing_file: Option<String>,
    pub backing_ok: bool,
    pub share_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImageStorage {
    pub name: String,
    pub path: String,
    pub bytes: u64,
    pub virtual_bytes: u64,
    pub current: bool,
    pub referenced: bool,
    pub referenced_by: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct CacheStorage {
    pub id: String,
    pub label: String,
    pub detail: String,
    pub path: String,
    pub bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct StorageDashboard {
    pub data_dir: String,
    pub host_free_bytes: u64,
    pub host_total_bytes: u64,
    pub total_used_bytes: u64,
    pub machines: Vec<VmStorage>,
    pub images: Vec<ImageStorage>,
    pub caches: Vec<CacheStorage>,
    pub backups_bytes: u64,
    pub generated_at: String,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct ImgInfo {
    pub virtual_bytes: u64,
    pub actual_bytes: u64,
    pub backing: Option<String>,
    pub corrupt: bool,
    pub dirty: bool,
}

pub fn img_info_from_json(value: &serde_json::Value) -> ImgInfo {
    ImgInfo {
        virtual_bytes: value
            .get("virtual-size")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        actual_bytes: value
            .get("actual-size")
            .and_then(|v| v.as_u64())
            .unwrap_or(0),
        backing: value
            .get("backing-filename")
            .and_then(|v| v.as_str())
            .map(str::to_string),
        corrupt: value
            .pointer("/format-specific/data/corrupt")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        dirty: value
            .get("dirty-flag")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
    }
}

pub(crate) fn qemu_img_info(qemu_img: &Path, disk: &Path) -> Option<ImgInfo> {
    let program = qemu_img.to_path_buf();
    let out = qemu::hidden_command(&program)
        .args(["info", "--output=json", &disk.display().to_string()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    Some(img_info_from_json(&value))
}

fn same_file_name(a: &str, b: &str) -> bool {
    let norm = |s: &str| {
        s.replace('\\', "/")
            .rsplit('/')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
    };
    let (na, nb) = (norm(a), norm(b));
    !na.is_empty() && na == nb
}

pub(crate) fn file_name_of(path: &str) -> String {
    path.replace('\\', "/")
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

pub(crate) fn disk_path_for(rec: &store::VmRecord) -> std::path::PathBuf {
    store::vm_dir(&rec.id).join("disk.qcow2")
}

/// Everything that takes up room in the AnyOS data folder, plus how much the
/// Windows drive has left. One scan powers the storage dashboard in the UI.
#[tauri::command]
pub fn storage_dashboard() -> StorageDashboard {
    let data_dir = store::data_dir();
    let (host_free, host_total) = host::disk_space_bytes(&data_dir);
    let qemu_img = qemu::find_qemu_img();
    let records = store::list();
    let workbench = store::workbench_image();

    let mut machines: Vec<VmStorage> = Vec::new();
    let mut overlays: Vec<(String, Option<String>)> = Vec::new();
    for rec in &records {
        let disk = disk_path_for(rec);
        let file_bytes = std::fs::metadata(&disk).map(|m| m.len()).unwrap_or(0);
        let info = qemu_img.as_deref().and_then(|qi| qemu_img_info(qi, &disk));
        overlays.push((
            rec.name.clone(),
            info.as_ref().and_then(|i| i.backing.clone()),
        ));
        let virtual_bytes = info
            .as_ref()
            .map(|i| i.virtual_bytes)
            .filter(|v| *v > 0)
            .unwrap_or(rec.disk_gb as u64 * 1024 * 1024 * 1024);
        let actual_bytes = info
            .as_ref()
            .map(|i| {
                if i.actual_bytes > 0 {
                    i.actual_bytes
                } else {
                    file_bytes
                }
            })
            .unwrap_or(file_bytes);
        let backing_file = info
            .as_ref()
            .and_then(|i| i.backing.clone())
            .or_else(|| rec.cloud_image.clone().filter(|p| !p.is_empty()));
        let backing_ok = backing_file
            .as_ref()
            .map(|p| Path::new(p).is_file())
            .unwrap_or(true);
        machines.push(VmStorage {
            id: rec.id.clone(),
            name: rec.name.clone(),
            running: vm::record_alive(rec),
            source_kind: rec.source_kind.clone(),
            disk_gb: rec.disk_gb,
            virtual_bytes,
            actual_bytes,
            file_bytes,
            backing_file: backing_file.map(|p| file_name_of(&p)),
            backing_ok,
            share_bytes: tools::dir_size(&rec.share_dir()),
        });
    }

    let mut images: Vec<ImageStorage> = Vec::new();
    if let Ok(entries) = std::fs::read_dir(store::images_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !(name.ends_with(".qcow2") || name.ends_with(".img") || name.ends_with(".iso")) {
                continue;
            }
            let path_text = path.display().to_string();
            let info = qemu_img.as_deref().and_then(|qi| qemu_img_info(qi, &path));
            let referenced_by: Vec<String> = records
                .iter()
                .filter(|rec| {
                    let base = rec
                        .cloud_image
                        .as_deref()
                        .map(|c| same_file_name(c, &name))
                        .unwrap_or(false);
                    let linked = overlays.iter().any(|(vm, backing)| {
                        vm == &rec.name
                            && backing
                                .as_deref()
                                .map(|b| same_file_name(b, &name))
                                .unwrap_or(false)
                    });
                    base || linked
                })
                .map(|rec| rec.name.clone())
                .collect();
            let current = same_file_name(&path_text, &workbench.display().to_string());
            images.push(ImageStorage {
                name,
                path: path_text,
                bytes: meta.len(),
                virtual_bytes: info.as_ref().map(|i| i.virtual_bytes).unwrap_or(0),
                current,
                referenced: !referenced_by.is_empty(),
                referenced_by,
            });
        }
    }
    images.sort_by_key(|i| std::cmp::Reverse(i.bytes));

    let mut caches: Vec<CacheStorage> = Vec::new();
    let add_cache =
        |caches: &mut Vec<CacheStorage>, id: &str, label: &str, detail: &str, path: &Path| {
            let bytes = tools::dir_size(path);
            caches.push(CacheStorage {
                id: id.into(),
                label: label.into(),
                detail: detail.into(),
                path: path.display().to_string(),
                bytes,
            });
        };
    add_cache(
        &mut caches,
        "engine",
        "Linux engine",
        "Portable QEMU runtime used to run machines",
        &store::runtime_dir(),
    );
    add_cache(
        &mut caches,
        "engine-previous",
        "Previous engine",
        "Kept for automatic rollback after a content update",
        &store::data_dir().join("runtime").join("qemu.previous"),
    );
    add_cache(
        &mut caches,
        "downloads",
        "Downloads",
        "Resumable partial downloads and archives",
        &store::downloads_dir(),
    );
    let backups_dir = backups::backups_dir();
    add_cache(
        &mut caches,
        "backups",
        "Full backups",
        "Standalone copies of whole machines",
        &backups_dir,
    );

    let backups_bytes = caches
        .iter()
        .find(|c| c.id == "backups")
        .map(|c| c.bytes)
        .unwrap_or(0);
    let total_used_bytes = machines.iter().map(|m| m.actual_bytes).sum::<u64>()
        + images.iter().map(|i| i.bytes).sum::<u64>()
        + caches.iter().map(|c| c.bytes).sum::<u64>();

    StorageDashboard {
        data_dir: data_dir.display().to_string(),
        host_free_bytes: host_free,
        host_total_bytes: host_total,
        total_used_bytes,
        machines,
        images,
        caches,
        backups_bytes,
        generated_at: chrono::Utc::now().to_rfc3339(),
    }
}

// ---------------------------------------------------------------------------
// Virtual disk health check and repair (item 90)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct DiskCheck {
    pub vm_id: String,
    pub name: String,
    pub running: bool,
    pub checked_at: String,
    /// ok | info (running, full scan skipped) | warning | error
    pub status: String,
    pub summary: String,
    pub virtual_bytes: u64,
    pub actual_bytes: u64,
    pub file_bytes: u64,
    pub backing_file: Option<String>,
    pub backing_ok: bool,
    pub errors: u64,
    pub leaks: u64,
    pub corruptions: u64,
    pub issues: Vec<String>,
    pub can_repair: bool,
    pub repaired: bool,
}

#[derive(Debug, Default, PartialEq)]
struct CheckParse {
    clean: bool,
    errors: u64,
    leaks: u64,
    corruptions: u64,
    issues: Vec<String>,
}

fn first_number(text: &str) -> Option<u64> {
    text.split_whitespace().find_map(|t| t.parse::<u64>().ok())
}

fn parse_qemu_img_check(output: &str) -> CheckParse {
    let mut parsed = CheckParse::default();
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() {
            continue;
        }
        if line.contains("No errors were found on the image") {
            parsed.clean = true;
            continue;
        }
        if let Some(rest) = line.strip_prefix("ERROR ") {
            if parsed.issues.len() < 12 {
                parsed.issues.push(rest.to_string());
            }
            continue;
        }
        if line.contains("errors were found on the image") {
            parsed.errors = first_number(line).unwrap_or_else(|| parsed.errors.max(1));
        } else if line.contains("leaked clusters were found on the image") {
            parsed.leaks = first_number(line).unwrap_or(1);
        } else if line.contains("corruptions were found") {
            parsed.corruptions = first_number(line).unwrap_or(1);
        }
    }
    parsed
}

fn disk_check_inner(id: &str, repaired: bool) -> Result<DiskCheck, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    let disk = disk_path_for(&rec);
    let meta = std::fs::metadata(&disk)
        .map_err(|_| "This machine's disk image is missing from its folder.".to_string())?;
    let running = vm::record_alive(&rec);
    let qemu_img = qemu::find_qemu_img();
    let info = qemu_img.as_deref().and_then(|qi| qemu_img_info(qi, &disk));
    let file_bytes = meta.len();
    let virtual_bytes = info
        .as_ref()
        .map(|i| i.virtual_bytes)
        .filter(|v| *v > 0)
        .unwrap_or(rec.disk_gb as u64 * 1024 * 1024 * 1024);
    let actual_bytes = info
        .as_ref()
        .map(|i| {
            if i.actual_bytes > 0 {
                i.actual_bytes
            } else {
                file_bytes
            }
        })
        .unwrap_or(file_bytes);
    let backing_file = info.as_ref().and_then(|i| i.backing.clone());
    let mut issues: Vec<String> = Vec::new();
    let backing_ok = match &backing_file {
        Some(b) => {
            let ok = Path::new(b).is_file();
            if !ok {
                issues.push(format!(
                    "The backing image this disk depends on is missing: {}",
                    file_name_of(b)
                ));
            }
            ok
        }
        None => true,
    };

    let mut check = DiskCheck {
        vm_id: rec.id.clone(),
        name: rec.name.clone(),
        running,
        checked_at: chrono::Utc::now().to_rfc3339(),
        status: "ok".into(),
        summary: String::new(),
        virtual_bytes,
        actual_bytes,
        file_bytes,
        backing_file: backing_file.as_deref().map(file_name_of),
        backing_ok,
        errors: 0,
        leaks: 0,
        corruptions: 0,
        issues,
        can_repair: false,
        repaired,
    };

    if running {
        if !check.backing_ok {
            check.status = "error".into();
            check.summary =
                "The disk's backing image is missing. Restore it or restore a backup.".into();
        } else {
            check.status = "info".into();
            check.summary =
                "Stop the machine to run a full disk check. Usage figures are live.".into();
        }
        return Ok(check);
    }

    let Some(qi) = qemu_img else {
        check.status = "warning".into();
        check.summary =
            "The disk check tool is missing (the Linux engine is not installed).".into();
        check.can_repair = false;
        return Ok(check);
    };
    let output = qemu::hidden_command(&qi)
        .args(["check", &disk.display().to_string()])
        .output();
    let Ok(output) = output else {
        check.status = "warning".into();
        check.summary = "The disk check could not start.".into();
        return Ok(check);
    };
    let mut text = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(&stderr);
    }
    let parsed = parse_qemu_img_check(&text);
    check.errors = parsed.errors;
    check.leaks = parsed.leaks;
    check.corruptions = parsed.corruptions;
    for issue in &parsed.issues {
        check.issues.push(issue.clone());
    }
    if parsed.leaks > 0 {
        check.issues.push(format!(
            "{} leaked cluster{}: space the disk marks as used but no file owns.",
            parsed.leaks,
            if parsed.leaks == 1 { "" } else { "s" }
        ));
    }
    if parsed.corruptions > 0 {
        check.issues.push(format!(
            "{} corruption{} found in the disk metadata.",
            parsed.corruptions,
            if parsed.corruptions == 1 { "" } else { "s" }
        ));
    }
    let problems = parsed.errors + parsed.corruptions + u64::from(!check.backing_ok);
    let flagged = problems > 0 || parsed.leaks > 0 || !parsed.clean;
    if !flagged {
        check.status = "ok".into();
        check.summary = "No errors were found — the virtual disk is healthy.".into();
    } else if problems > 0 {
        check.status = "error".into();
        check.summary = format!(
            "The disk needs attention: {} error(s), {} leaked cluster(s), {} corruption(s).",
            parsed.errors, parsed.leaks, parsed.corruptions
        );
        check.can_repair = check.backing_ok;
    } else {
        check.status = "warning".into();
        check.summary = format!(
            "{} leaked cluster(s) found — harmless to your files, but they waste disk space and can be reclaimed.",
            parsed.leaks
        );
        check.can_repair = true;
    }
    if !output.status.success()
        && parsed.errors == 0
        && parsed.corruptions == 0
        && parsed.leaks == 0
        && !parsed.clean
    {
        let tail: String = text
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("qemu-img check failed")
            .trim()
            .chars()
            .take(200)
            .collect();
        check.status = "warning".into();
        check.summary = format!("The disk check did not finish cleanly: {tail}");
        check.can_repair = false;
    }
    Ok(check)
}

/// Inspect a machine's virtual disk. Stopped machines get a full
/// `qemu-img check`; running machines only report usage and backing state.
#[tauri::command]
pub async fn disk_check(id: String) -> Result<DiskCheck, String> {
    tauri::async_runtime::spawn_blocking(move || disk_check_inner(&id, false))
        .await
        .map_err(|e| e.to_string())?
}

/// Repair a stopped machine's virtual disk with `qemu-img check -r all`
/// (fixes leaked clusters and repairable metadata corruption), then re-check.
#[tauri::command]
pub async fn repair_disk(id: String) -> Result<DiskCheck, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<DiskCheck, String> {
        let rec = store::load(&id).map_err(|e| e.to_string())?;
        if vm::record_alive(&rec) {
            return Err(
                "Stop the machine before repairing its disk — a running system can be damaged by a repair.".into(),
            );
        }
        let disk = disk_path_for(&rec);
        if !disk.is_file() {
            return Err("This machine's disk image is missing from its folder.".into());
        }
        let qemu_img = qemu::find_qemu_img()
            .ok_or("The Linux engine (qemu-img) is not installed yet.")?;
        let output = qemu::hidden_command(&qemu_img)
            .args(["check", "-r", "all", &disk.display().to_string()])
            .output()
            .map_err(|e| format!("The disk repair could not start: {e}"))?;
        let mut text = String::from_utf8_lossy(&output.stdout).to_string();
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !stderr.trim().is_empty() {
            text.push('\n');
            text.push_str(&stderr);
        }
        let parsed = parse_qemu_img_check(&text);
        let outcome = if parsed.errors > 0 || parsed.corruptions > 0 {
            format!("{} error(s) and {} corruption(s) were reported", parsed.errors, parsed.corruptions)
        } else {
            "no remaining errors".to_string()
        };
        audit::record(
            "disk.repair",
            &format!("Repaired the virtual disk of {} ({outcome})", rec.name),
        );
        disk_check_inner(&id, true)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Benchmark (item 94)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct BenchmarkResult {
    pub vm_id: String,
    pub name: String,
    pub ran_at: String,
    pub cpu_single_ops: f64,
    pub cpu_multi_ops: f64,
    pub cpu_workers: u32,
    pub disk_write_mb_s: f64,
    pub disk_read_mb_s: f64,
    pub cpu_single_points: f32,
    pub cpu_multi_points: f32,
    pub write_points: f32,
    pub read_points: f32,
    pub total_score: u8,
    pub rating: String,
    pub recommendations: Vec<String>,
    pub notes: Vec<String>,
}

const BENCH_DISK_MB: f64 = 192.0;

fn parse_marker_f64(output: &str, marker: &str) -> Option<f64> {
    output.lines().find_map(|line| {
        line.trim_start()
            .strip_prefix(marker)
            .and_then(|rest| rest.split_whitespace().next())
            .and_then(|v| v.parse::<f64>().ok())
    })
}

/// The scoring curve is deliberately simple and documented in the UI: each of
/// the four measurements contributes up to 25 points.
pub fn score_benchmark(
    single: f64,
    multi: f64,
    write_mb_s: f64,
    read_mb_s: f64,
) -> (f32, f32, f32, f32, u8, String) {
    let single_pts = ((single.max(0.0) / 15_000_000.0) * 25.0).clamp(0.0, 25.0) as f32;
    let multi_pts = ((multi.max(0.0) / 80_000_000.0) * 25.0).clamp(0.0, 25.0) as f32;
    let write_pts = ((write_mb_s.max(0.0) / 1600.0) * 25.0).clamp(0.0, 25.0) as f32;
    let read_pts = ((read_mb_s.max(0.0) / 3200.0) * 25.0).clamp(0.0, 25.0) as f32;
    let total = (single_pts + multi_pts + write_pts + read_pts)
        .round()
        .clamp(0.0, 100.0) as u8;
    let rating = match total {
        85..=100 => "Excellent",
        65..=84 => "Good",
        45..=64 => "Fair",
        _ => "Slow",
    };
    (
        single_pts,
        multi_pts,
        write_pts,
        read_pts,
        total,
        rating.to_string(),
    )
}

/// Plain-language tuning advice from the machine's shape, host capacity and
/// measured disk headroom. Pure so it can be unit-tested.
pub fn benchmark_advice(
    whpx: bool,
    startup_note: Option<&str>,
    cpus: u32,
    host_cpus: u32,
    memory_mb: u64,
    guest_disk_free_pct: Option<f32>,
) -> Vec<String> {
    let mut advice: Vec<String> = Vec::new();
    let note = startup_note.unwrap_or("");
    if !whpx {
        advice.push(
            "Hardware acceleration (WHPX) is off, so Linux runs in slow software emulation. Turn on “Windows Hypervisor Platform” in Windows features and restart Windows.".into(),
        );
    } else if note.contains("software emulation") {
        advice.push(
            "Hardware acceleration could not start on the last boot, so AnyOS fell back to slow software emulation. Update Windows or your graphics driver, then start the machine again.".into(),
        );
    }
    if note.contains("rolled back to the previous engine") {
        advice.push(
            "The updated engine failed to start and AnyOS used the previous engine instead. Repair the engine from Settings → Self-check.".into(),
        );
    }
    let target_cpus = (host_cpus / 2).clamp(2, 8).min(host_cpus.max(1));
    if cpus < target_cpus && cpus < 8 {
        advice.push(format!(
            "This machine has {cpus} vCPU but this PC has {host_cpus} threads. Raising processors to {target_cpus} in Tune will speed up builds, browsers and software rendering."
        ));
    }
    if memory_mb < 4096 {
        advice.push(format!(
            "This machine has {} GB of RAM. Browsers, IDEs and compilers will swap; raise memory in Tune.",
            memory_mb / 1024
        ));
    }
    if let Some(pct) = guest_disk_free_pct {
        if pct < 12.0 {
            advice.push(format!(
                "Linux has only {:.0}% of its disk free. Free space inside Linux or extend the disk from the storage alert.",
                pct
            ));
        }
    }
    if advice.is_empty() {
        advice.push(
            "Your machine is tuned well for this PC — CPU, memory and disk settings look sensible."
                .into(),
        );
    }
    advice
}

fn benchmark_inner(id: &str, disk_free_pct: Option<f32>) -> Result<BenchmarkResult, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err("Start the machine first — the benchmark runs inside Linux.".into());
    }
    let script = r#"set +e
python3 - <<'PY'
import time
def work(n):
    x = 12345
    for _ in range(n):
        x = (x * 1103515245 + 12345) & 0x7fffffff
    return x
t0 = time.perf_counter()
n = 0
while time.perf_counter() - t0 < 1.0:
    work(100000)
    n += 100000
dt = max(time.perf_counter() - t0, 0.001)
ops = n / dt
print("ANYOS_BENCH_CPU_SINGLE %.0f" % ops)
multi = 0.0
try:
    import multiprocessing as mp
    workers = max(1, min(mp.cpu_count(), 8))
    per = max(100000, int(ops * 0.8))
    with mp.Pool(workers) as pool:
        t0 = time.perf_counter()
        pool.map(work, [per] * workers)
        mdt = max(time.perf_counter() - t0, 0.001)
    multi = per * workers / mdt
    print("ANYOS_BENCH_CPU_WORKERS %d" % workers)
except Exception as exc:
    print("ANYOS_BENCH_NOTE multi-core test skipped: %s" % exc)
print("ANYOS_BENCH_CPU_MULTI %.0f" % multi)
PY
OUT=$(dd if=/dev/zero of="$HOME/.anyos-bench.tmp" bs=1M count=192 conv=fdatasync 2>&1 | tail -1)
SECS=$(printf '%s' "$OUT" | sed -n 's/.* copied, \([0-9.]*\) s,.*/\1/p')
echo "ANYOS_BENCH_DISK_WRITE $SECS"
OUT=$(dd if="$HOME/.anyos-bench.tmp" of=/dev/null bs=1M count=192 iflag=direct 2>&1 | tail -1)
SECS=$(printf '%s' "$OUT" | sed -n 's/.* copied, \([0-9.]*\) s,.*/\1/p')
echo "ANYOS_BENCH_DISK_READ $SECS"
rm -f "$HOME/.anyos-bench.tmp"
echo ANYOS_BENCH_DONE
"#;
    let port = rec.ssh_port;
    let user = rec.user();
    let mut output = String::new();
    let finished = vm::ssh_script(port, &user, script, |line| {
        output.push_str(line);
        output.push('\n');
    });
    if !finished || !output.contains("ANYOS_BENCH_DONE") {
        return Err("The benchmark did not finish inside Linux. Is python3 installed? (Workbench includes it.)".into());
    }
    let single = parse_marker_f64(&output, "ANYOS_BENCH_CPU_SINGLE").unwrap_or(0.0);
    let multi = parse_marker_f64(&output, "ANYOS_BENCH_CPU_MULTI").unwrap_or(0.0);
    let workers = parse_marker_f64(&output, "ANYOS_BENCH_CPU_WORKERS").unwrap_or(1.0) as u32;
    let write_secs = parse_marker_f64(&output, "ANYOS_BENCH_DISK_WRITE").unwrap_or(0.0);
    let read_secs = parse_marker_f64(&output, "ANYOS_BENCH_DISK_READ").unwrap_or(0.0);
    let write_mb_s = if write_secs > 0.0 {
        BENCH_DISK_MB / write_secs
    } else {
        0.0
    };
    let read_mb_s = if read_secs > 0.0 {
        BENCH_DISK_MB / read_secs
    } else {
        0.0
    };
    let (sp, mp_pts, wp, rp, total, rating) = score_benchmark(single, multi, write_mb_s, read_mb_s);

    let status = qemu::detect();
    let note = std::fs::read_to_string(store::vm_dir(id).join("startup-mode.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let host_cpus = qemu::host_capacity().cpus;
    let recommendations = benchmark_advice(
        status.whpx,
        note.as_deref(),
        rec.cpus,
        host_cpus,
        rec.memory_mb as u64,
        disk_free_pct,
    );
    let mut notes: Vec<String> = Vec::new();
    if write_mb_s == 0.0 {
        notes.push("The disk write test could not be measured inside this machine.".into());
    }
    if read_mb_s == 0.0 {
        notes.push(
            "Direct disk reads are not supported by this filesystem; the read score is 0.".into(),
        );
    }
    if let Some(line) = output.lines().find(|l| l.starts_with("ANYOS_BENCH_NOTE")) {
        notes.push(
            line.trim_start_matches("ANYOS_BENCH_NOTE")
                .trim()
                .to_string(),
        );
    }
    Ok(BenchmarkResult {
        vm_id: rec.id.clone(),
        name: rec.name.clone(),
        ran_at: chrono::Utc::now().to_rfc3339(),
        cpu_single_ops: single,
        cpu_multi_ops: multi,
        cpu_workers: workers,
        disk_write_mb_s: write_mb_s,
        disk_read_mb_s: read_mb_s,
        cpu_single_points: sp,
        cpu_multi_points: mp_pts,
        write_points: wp,
        read_points: rp,
        total_score: total,
        rating,
        recommendations,
        notes,
    })
}

/// Measure CPU (one core and all cores), disk write and disk read speed inside
/// the running Linux machine, then suggest tuning changes for this PC.
#[tauri::command]
pub async fn vm_benchmark(id: String) -> Result<BenchmarkResult, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let name = rec.name.clone();
    let disk_free_pct = if vm::record_alive(&rec) {
        agent::health(rec.agent_port, &rec.agent_token)
            .await
            .and_then(|h| {
                (h.disk_total > 0)
                    .then_some((h.disk_free as f64 / h.disk_total as f64 * 100.0) as f32)
            })
    } else {
        None
    };
    let bench_id = id.clone();
    let result =
        tauri::async_runtime::spawn_blocking(move || benchmark_inner(&bench_id, disk_free_pct))
            .await
            .map_err(|e| e.to_string())??;
    audit::record(
        "vm.benchmark",
        &format!(
            "Benchmarked {name}: score {}/100 ({})",
            result.total_score, result.rating
        ),
    );
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ps_rows_parse_by_column() {
        let rows = "\
  1  0.0  0.1  1234  99999 systemd /sbin/init splash
 4321 12.5  3.4 45678   120 python3 python3 -m http.server 8000
";
        let parsed = parse_ps(rows);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[1].pid, 4321);
        assert!((parsed[1].cpu_percent - 12.5).abs() < 0.001);
        assert_eq!(parsed[1].rss_kb, 45678);
        assert_eq!(parsed[1].command, "python3");
        assert_eq!(parsed[1].args, "python3 -m http.server 8000");
        assert!(parse_ps("garbage line").is_empty());
    }

    #[test]
    fn protected_desktop_commands_cannot_be_killed() {
        assert!(command_protected("systemd"));
        assert!(command_protected("sshd"));
        assert!(command_protected("anyos-agent"));
        assert!(command_protected("xfce4-session"));
        assert!(!command_protected("python3"));
        assert!(!command_protected("firefox"));
    }

    #[test]
    fn qemu_img_check_output_is_parsed() {
        let clean = "No errors were found on the image.\nImage end offset: 262144\n";
        let p = parse_qemu_img_check(clean);
        assert!(p.clean);
        assert_eq!((p.errors, p.leaks, p.corruptions), (0, 0, 0));

        let leaked =
            "ERROR cluster 5 refcount=0 reference=1\n2 leaked clusters were found on the image.\n";
        let p = parse_qemu_img_check(leaked);
        assert!(!p.clean);
        assert_eq!(p.leaks, 2);
        assert_eq!(p.issues.len(), 1);
        assert!(p.issues[0].contains("cluster 5"));

        let broken = "ERROR cluster 7 refcount=1 reference=0\n3 errors were found on the image.\n1 corruptions were found\n";
        let p = parse_qemu_img_check(broken);
        assert_eq!(p.errors, 3);
        assert_eq!(p.corruptions, 1);
    }

    #[test]
    fn qemu_img_info_json_is_parsed() {
        let v: serde_json::Value = serde_json::from_str(
            r#"{"virtual-size":1073741824,"actual-size":197120,"backing-filename":"C:\\data\\workbench.qcow2","format-specific":{"data":{"corrupt":false}}}"#,
        )
        .unwrap();
        let info = img_info_from_json(&v);
        assert_eq!(info.virtual_bytes, 1073741824);
        assert_eq!(info.actual_bytes, 197120);
        assert_eq!(info.backing.as_deref(), Some("C:\\data\\workbench.qcow2"));
        assert!(!info.corrupt);
        assert!(same_file_name(
            "C:\\x\\workbench.qcow2",
            "wb/WORKBENCH.qcow2"
        ));
        assert!(!same_file_name("a.qcow2", "b.qcow2"));
        assert!(!same_file_name("", ""));
    }

    #[test]
    fn benchmark_scores_are_bounded_and_rated() {
        let (_, _, _, _, top, rating) =
            score_benchmark(50_000_000.0, 400_000_000.0, 5000.0, 9000.0);
        assert_eq!(top, 100);
        assert_eq!(rating, "Excellent");
        let (sp, mp, wp, rp, zero, rating) = score_benchmark(0.0, 0.0, 0.0, 0.0);
        assert_eq!((sp, mp, wp, rp, zero), (0.0, 0.0, 0.0, 0.0, 0));
        assert_eq!(rating, "Slow");
        let (_, _, _, _, mid, _) = score_benchmark(14_000_000.0, 52_000_000.0, 800.0, 1500.0);
        assert!((55..=75).contains(&mid), "mid score was {mid}");
    }

    #[test]
    fn benchmark_advice_points_at_real_bottlenecks() {
        let slow = benchmark_advice(
            false,
            Some("Hardware acceleration could not start"),
            2,
            16,
            2048,
            Some(5.0),
        );
        assert_eq!(slow.len(), 4, "{slow:?}");
        assert!(slow.iter().any(|s| s.contains("WHPX")));
        assert!(slow.iter().any(|s| s.contains("processors")));
        assert!(slow.iter().any(|s| s.contains("RAM")));
        assert!(slow.iter().any(|s| s.contains("disk free")));
        let good = benchmark_advice(true, None, 8, 16, 8192, Some(60.0));
        assert_eq!(good.len(), 1);
        assert!(good[0].contains("tuned well"));
    }
}
