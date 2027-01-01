//! AnyOS Build: a local Linux build worker for coding agents.
//!
//! Reuses the already-installed Workbench image, QEMU/WHPX engine, SSH key and
//! loopback port forwarding. A dedicated headless "AnyOS Builder" machine is
//! created on the existing Workbench base with a copy-on-write overlay, so
//! builds never disturb the person's own desktop machines and no second Linux
//! download is needed. Projects are streamed over SSH with tar, built inside
//! ext4 storage (build caches stay inside the VM) and declared artifacts are
//! pulled back into `<project>/dist/linux`.

use crate::{keys, qemu, store};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component as PathComponent, Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const BUILDER_NAME: &str = "AnyOS Builder";
const DEFAULT_TIMEOUT_SECS: u64 = 1800;
const BUILD_WAIT_SECS: u64 = 1800;
const SSH_BOOT_TIMEOUT_SECS: u64 = 240;
const LOG_TAIL_LINES: usize = 160;

// ---------------------------------------------------------------------------
// Data types
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Artifact {
    pub name: String,
    /// Host path of the collected file (inside `<project>/dist/linux`).
    pub path: String,
    pub guest_path: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct BuildResult {
    pub ok: bool,
    pub job_id: String,
    pub project: String,
    pub project_key: String,
    pub recipe: String,
    pub target: String,
    pub exit_code: i32,
    pub duration_ms: u64,
    pub artifacts: Vec<Artifact>,
    pub warnings: Vec<String>,
    pub log_path: String,
    pub log_tail: String,
    pub error: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BuilderStatus {
    pub installed: bool,
    pub running: bool,
    pub ssh_ready: bool,
    pub workbench_installed: bool,
    pub vm_id: Option<String>,
    pub name: Option<String>,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    pub busy: bool,
    pub active_pid: Option<u32>,
    pub active_job: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct LockInfo {
    pid: u32,
    job_id: String,
    label: String,
    created_at: u64,
}

struct BuildLock {
    path: PathBuf,
}

impl Drop for BuildLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// A tee that writes job output to the log file, keeps a tail for tool
/// results and forwards every line to the CLI/MCP sink.
struct RunLog<'a> {
    file: Option<File>,
    tail: VecDeque<String>,
    sink: &'a mut dyn FnMut(&str),
}

impl<'a> RunLog<'a> {
    fn new(sink: &'a mut dyn FnMut(&str), file: Option<File>) -> Self {
        Self {
            file,
            tail: VecDeque::new(),
            sink,
        }
    }

    fn line(&mut self, text: &str) {
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{text}");
            let _ = file.flush();
        }
        (self.sink)(text);
        self.tail.push_back(text.to_string());
        while self.tail.len() > LOG_TAIL_LINES {
            self.tail.pop_front();
        }
    }

    fn tail_text(&self) -> String {
        self.tail.iter().cloned().collect::<Vec<_>>().join("\n")
    }
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(out, "{b:02x}");
    }
    out
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file =
        File::open(path).map_err(|e| format!("Could not open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| format!("Could not read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn tail_lines(text: &str, count: usize) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(count);
    lines[start..].join(" | ")
}

fn format_mb(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_073_741_824.0 {
        format!("{:.2} GB", b / 1_073_741_824.0)
    } else if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.1} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

// ---------------------------------------------------------------------------
// Platform helpers: process liveness, portability
// ---------------------------------------------------------------------------

#[cfg(target_os = "windows")]
fn proc_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetExitCodeProcess(handle: *mut core::ffi::c_void, code: *mut u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code = 0u32;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE
    }
}

#[cfg(not(target_os = "windows"))]
fn proc_alive(pid: u32) -> bool {
    pid != 0 && Path::new("/proc").join(pid.to_string()).exists()
}

fn kill_pid(pid: u32) {
    if pid == 0 {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        let _ = qemu::hidden_command(&PathBuf::from("taskkill"))
            .args(["/PID", &pid.to_string(), "/T", "/F"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new("kill")
            .args(["-9", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
    }
}

// ---------------------------------------------------------------------------
// Paths and lock
// ---------------------------------------------------------------------------

fn builds_dir() -> PathBuf {
    store::data_dir().join("builds")
}

fn logs_dir() -> PathBuf {
    builds_dir().join("logs")
}

fn results_dir() -> PathBuf {
    builds_dir().join("results")
}

fn lock_path() -> PathBuf {
    builds_dir().join("builder.lock")
}

fn new_job_id() -> String {
    let stamp = crate::clock::local_stamp();
    let rnd = uuid::Uuid::new_v4().simple().to_string();
    format!("b-{stamp}-{}", &rnd[..6])
}

fn read_lock_info() -> Option<LockInfo> {
    let raw = fs::read_to_string(lock_path()).ok()?;
    serde_json::from_str(&raw).ok()
}

fn acquire_lock(
    wait_secs: u64,
    job_id: &str,
    label: &str,
    log: &mut RunLog,
) -> Result<BuildLock, String> {
    fs::create_dir_all(builds_dir())
        .map_err(|e| format!("Could not create the builds folder: {e}"))?;
    let path = lock_path();
    let started = Instant::now();
    let mut announced = false;
    loop {
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                let info = LockInfo {
                    pid: std::process::id(),
                    job_id: job_id.to_string(),
                    label: label.to_string(),
                    created_at: now_secs(),
                };
                let _ = file.write_all(serde_json::to_string(&info).unwrap_or_default().as_bytes());
                let _ = file.flush();
                return Ok(BuildLock { path });
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let info = read_lock_info();
                let file_age = fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|t| t.elapsed().ok())
                    .map(|d| d.as_secs())
                    .unwrap_or(0);
                let stale = match &info {
                    None => file_age > 2,
                    Some(i) => {
                        !proc_alive(i.pid)
                            || now_secs().saturating_sub(i.created_at) > 12 * 3600
                            || i.created_at > now_secs().saturating_add(300)
                    }
                };
                if stale {
                    let _ = fs::remove_file(&path);
                    continue;
                }
                if !announced {
                    let holder = info
                        .as_ref()
                        .map(|i| format!("{} (PID {})", i.label, i.pid))
                        .unwrap_or_else(|| "another AnyOS build".into());
                    log.line(&format!("Waiting for {holder} to finish..."));
                    announced = true;
                }
                if started.elapsed().as_secs() > wait_secs {
                    return Err(format!(
                        "Another AnyOS build is still running ({}). Wait for it to finish or raise --wait.",
                        info.map(|i| i.label).unwrap_or_else(|| "unknown job".into())
                    ));
                }
                std::thread::sleep(Duration::from_millis(500));
            }
            Err(e) => return Err(format!("Could not create the build lock: {e}")),
        }
    }
}

// ---------------------------------------------------------------------------
// Public status / environment operations
// ---------------------------------------------------------------------------

fn builder_record() -> Option<store::VmRecord> {
    store::list().into_iter().find(|r| r.builder)
}

fn workbench_ready() -> Option<PathBuf> {
    let image = store::workbench_image();
    let meta = image.metadata().ok()?;
    (meta.is_file() && meta.len() > 100 * 1024 * 1024).then_some(image)
}

pub fn status() -> BuilderStatus {
    let rec = builder_record();
    let running = rec.as_ref().map(crate::vm::record_alive).unwrap_or(false);
    let ssh_ready = running
        && rec
            .as_ref()
            .map(|r| crate::vm::ssh_ready(r.ssh_port))
            .unwrap_or(false);
    let active = read_lock_info();
    BuilderStatus {
        installed: rec.is_some(),
        running,
        ssh_ready,
        workbench_installed: workbench_ready().is_some(),
        vm_id: rec.as_ref().map(|r| r.id.clone()),
        name: rec.as_ref().map(|r| r.name.clone()),
        memory_mb: rec.as_ref().map(|r| r.memory_mb).unwrap_or(0),
        cpus: rec.as_ref().map(|r| r.cpus).unwrap_or(0),
        disk_gb: rec.as_ref().map(|r| r.disk_gb).unwrap_or(0),
        busy: active.is_some(),
        active_pid: active.as_ref().map(|i| i.pid),
        active_job: active.map(|i| i.label),
    }
}

/// Make sure the builder exists, is running and accepts SSH. The caller must
/// already hold the build lock.
fn ensure_builder_ready(log: &mut RunLog) -> Result<store::VmRecord, String> {
    if qemu::find_qemu().is_none() || qemu::find_qemu_img().is_none() {
        return Err(
            "The AnyOS engine is not installed. Open AnyOS once to finish its first-run setup, then try again."
                .into(),
        );
    }
    if workbench_ready().is_none() {
        log.line("AnyOS Workbench is not installed yet. Downloading it once for the builder (about 1.8 GB; the desktop app reuses it)...");
        ensure_workbench_on_demand(log)?;
    }
    let mut rec = ensure_builder_record(log)?;
    if !crate::vm::record_alive(&rec) {
        log.line("Starting the headless AnyOS Builder...");
        start_builder(&mut rec, log)?;
    }
    let mut usable = false;
    if crate::vm::ssh_ready(rec.ssh_port) {
        usable = ssh_capture(&rec, "echo ANYOS_BUILDER_OK\n", 20)
            .map(|(code, out)| code == 0 && out.contains("ANYOS_BUILDER_OK"))
            .unwrap_or(false);
    }
    if !usable {
        log.line("Waiting for the builder to finish booting...");
        wait_for_ssh(&rec, log)?;
    }
    Ok(rec)
}

fn ensure_builder_record(log: &mut RunLog) -> Result<store::VmRecord, String> {
    if let Some(rec) = builder_record() {
        return Ok(rec);
    }
    let cap = qemu::host_capacity();
    let res = qemu::perf_preset_for("high", &cap);
    let disk_gb = res.disk_gb.max(64);
    log.line(&format!(
        "Creating {BUILDER_NAME} ({} vCPU, {} MB RAM, {disk_gb} GB disk) on the existing Workbench image...",
        res.cpus, res.memory_mb
    ));
    let req = crate::vm::CreateVmRequest {
        name: BUILDER_NAME.into(),
        distro_id: "anyos-builder".into(),
        distro_name: "AnyOS Builder".into(),
        memory_mb: res.memory_mb,
        cpus: res.cpus,
        disk_gb,
        source_kind: "workbench".into(),
        iso_path: None,
        cloud_image: None,
        profile: None,
        firmware: None,
    };
    let mut rec = crate::vm::create_vm_inner(req)?;
    rec.builder = true;
    store::save(&rec).map_err(|e| format!("Could not save the builder machine: {e}"))?;
    crate::audit::record("builder.create", "Created the headless AnyOS Builder");
    Ok(rec)
}

fn wait_for_ssh(rec: &store::VmRecord, _log: &mut RunLog) -> Result<(), String> {
    let started = Instant::now();
    loop {
        if !crate::vm::record_alive(rec) {
            let details = fs::read_to_string(store::vm_dir(&rec.id).join("qemu-start.log"))
                .unwrap_or_default();
            return Err(format!(
                "The builder stopped while booting. {}",
                tail_lines(&details, 6)
            ));
        }
        if crate::vm::ssh_ready(rec.ssh_port) {
            let ok = ssh_capture(rec, "echo ANYOS_BUILDER_OK\n", 20)
                .map(|(code, out)| code == 0 && out.contains("ANYOS_BUILDER_OK"))
                .unwrap_or(false);
            if ok {
                // Let cloud-init finish account and hostname setup on a fresh
                // builder disk before a build starts apt or changes files.
                let _ = ssh_capture(
                    rec,
                    "if command -v cloud-init >/dev/null 2>&1; then cloud-init status --wait >/dev/null 2>&1 || true; fi\necho ANYOS_CLOUD_INIT\n",
                    180,
                );
                return Ok(());
            }
        }
        if started.elapsed().as_secs() > SSH_BOOT_TIMEOUT_SECS {
            return Err(format!(
                "Timed out after {SSH_BOOT_TIMEOUT_SECS}s waiting for the builder's SSH service. The builder may still be booting; try again."
            ));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

/// The builder's engine process, wrapped so Windows can spawn it with
/// `bInheritHandles = FALSE` (see `spawn_builder_engine`).
struct BuilderChild {
    #[cfg(target_os = "windows")]
    handle: *mut core::ffi::c_void,
    #[cfg(not(target_os = "windows"))]
    child: std::process::Child,
    pid: u32,
}

#[cfg(target_os = "windows")]
impl Drop for BuilderChild {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

impl BuilderChild {
    fn id(&self) -> u32 {
        self.pid
    }

    /// `Ok(Some(code))` when the wrapper/engine has exited, `Ok(None)` while
    /// it is still running.
    fn try_wait(&mut self) -> std::io::Result<Option<i32>> {
        #[cfg(target_os = "windows")]
        {
            const WAIT_OBJECT_0: u32 = 0;
            const WAIT_TIMEOUT: u32 = 258;
            let waited = unsafe { WaitForSingleObject(self.handle, 0) };
            if waited == WAIT_TIMEOUT {
                return Ok(None);
            }
            if waited != WAIT_OBJECT_0 {
                return Err(std::io::Error::last_os_error());
            }
            let mut code = 0u32;
            if unsafe { GetExitCodeProcess(self.handle, &mut code) } == 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(Some(code as i32))
        }
        #[cfg(not(target_os = "windows"))]
        {
            Ok(self
                .child
                .try_wait()?
                .map(|status| status.code().unwrap_or(-1)))
        }
    }
}

fn engine_start_time(child: &BuilderChild) -> u64 {
    #[cfg(target_os = "windows")]
    {
        crate::vm::process_start_time_for_pid(child.id())
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = child;
        0
    }
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct StartupInfoW {
    cb: u32,
    lp_reserved: *mut u16,
    lp_desktop: *mut u16,
    lp_title: *mut u16,
    dw_x: u32,
    dw_y: u32,
    dw_x_size: u32,
    dw_y_size: u32,
    dw_x_count_chars: u32,
    dw_y_count_chars: u32,
    dw_fill_attribute: u32,
    dw_flags: u32,
    w_show_window: u16,
    cb_reserved2: u16,
    lp_reserved2: *mut u8,
    h_std_input: *mut core::ffi::c_void,
    h_std_output: *mut core::ffi::c_void,
    h_std_error: *mut core::ffi::c_void,
}

#[cfg(target_os = "windows")]
#[repr(C)]
struct ProcessInformation {
    h_process: *mut core::ffi::c_void,
    h_thread: *mut core::ffi::c_void,
    process_id: u32,
    thread_id: u32,
}

#[cfg(target_os = "windows")]
#[link(name = "kernel32")]
extern "system" {
    fn CreateProcessW(
        application_name: *const u16,
        command_line: *mut u16,
        process_attributes: *mut core::ffi::c_void,
        thread_attributes: *mut core::ffi::c_void,
        inherit_handles: i32,
        creation_flags: u32,
        environment: *mut core::ffi::c_void,
        current_directory: *const u16,
        startup_info: *mut StartupInfoW,
        process_information: *mut ProcessInformation,
    ) -> i32;
    fn WaitForSingleObject(handle: *mut core::ffi::c_void, milliseconds: u32) -> u32;
    fn GetExitCodeProcess(handle: *mut core::ffi::c_void, code: *mut u32) -> i32;
    fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
}

/// Spawn QEMU for the builder with its diagnostic output in `start_log`.
///
/// On Windows, redirecting QEMU's stderr straight to a file makes the standard
/// library create the child with handle inheritance enabled. QEMU then also
/// inherits the caller's stdout/stderr pipes, so an agent capturing
/// `anyos-build build --json` through a pipe would wait forever for EOF even
/// after the CLI exits (QEMU keeps the pipe open). We therefore call
/// CreateProcessW ourselves with `bInheritHandles = FALSE` and launch a hidden
/// cmd.exe (no inherited handles at all) that only redirects QEMU's stderr to
/// the log file. Nothing from the caller's pipe reaches cmd.exe or QEMU.
#[cfg(target_os = "windows")]
fn spawn_builder_engine(
    engine: &Path,
    args: &[String],
    start_log: &Path,
) -> Result<BuilderChild, String> {
    use std::os::windows::ffi::OsStrExt;
    let comspec = std::env::var("COMSPEC")
        .ok()
        .filter(|p| Path::new(p).is_file())
        .unwrap_or_else(|| r"C:\Windows\System32\cmd.exe".into());
    let mut line = format!("\"{}\"", engine.display());
    for arg in args {
        line.push(' ');
        line.push('"');
        line.push_str(arg);
        line.push('"');
    }
    line.push_str(&format!(" 2>\"{}\"", start_log.display()));
    let command_line = format!("\"{comspec}\" /D /S /C \"{line}\"");
    let mut app_w: Vec<u16> = std::ffi::OsStr::new(&comspec)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut cmd_w: Vec<u16> = std::ffi::OsStr::new(&command_line)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let mut si: StartupInfoW = unsafe { std::mem::zeroed() };
    si.cb = std::mem::size_of::<StartupInfoW>() as u32;
    let mut pi: ProcessInformation = unsafe { std::mem::zeroed() };
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    let ok = unsafe {
        CreateProcessW(
            app_w.as_mut_ptr(),
            cmd_w.as_mut_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            0, // bInheritHandles = FALSE: never leak the caller's pipes
            CREATE_NO_WINDOW | CREATE_UNICODE_ENVIRONMENT,
            std::ptr::null_mut(),
            std::ptr::null(),
            &mut si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(format!(
            "Could not start the engine: {}",
            std::io::Error::last_os_error()
        ));
    }
    unsafe {
        CloseHandle(pi.h_thread);
    }
    Ok(BuilderChild {
        handle: pi.h_process,
        pid: pi.process_id,
    })
}

#[cfg(not(target_os = "windows"))]
fn spawn_builder_engine(
    engine: &Path,
    args: &[String],
    start_log: &Path,
) -> Result<BuilderChild, String> {
    let err_file = File::create(start_log).map_err(|e| e.to_string())?;
    let mut cmd = qemu::hidden_command(&engine.to_path_buf());
    cmd.args(args.iter().map(String::as_str));
    cmd.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::from(err_file));
    let child = cmd
        .spawn()
        .map_err(|e| format!("Could not start the engine: {e}"))?;
    Ok(BuilderChild {
        pid: child.id(),
        child,
    })
}

fn start_builder(rec: &mut store::VmRecord, log: &mut RunLog) -> Result<(), String> {
    let engine = qemu::find_qemu()
        .ok_or("The AnyOS engine is not installed. Open AnyOS to finish first-run setup.")?;
    let qemu_status = qemu::detect();
    let dir = store::vm_dir(&rec.id);
    let disk = dir.join("disk.qcow2");
    if !disk.is_file() {
        return Err(
            "The builder disk is missing. Run `anyos-build env reset` to rebuild it.".into(),
        );
    }
    if rec.suspended || rec.pid != 0 {
        rec.suspended = false;
        rec.suspend_reason = None;
        rec.pid = 0;
        rec.pid_start = 0;
        let _ = store::save(rec);
    }
    let console_log = dir.join("console.log");
    let start_log = dir.join("qemu-start.log");
    let disk_opt = crate::vm::escape_drive_path(&disk.display().to_string());
    let drive = crate::vm::disk_drive_option(&disk_opt);
    let netdev = crate::vm::netdev_option(rec, &[]);
    let smp = format!("{},sockets=1,cores={},threads=1", rec.cpus, rec.cpus);
    let mem = rec.memory_mb.to_string();
    let serial = format!("file:{}", console_log.display());
    let monitor = format!("tcp:127.0.0.1:{},server,nowait", rec.monitor_port);
    let skylake = "Skylake-Client-v4,hv-relaxed=on,hv-vapic=on,hv-spinlocks=0x1fff,hv-time=on";
    let attempts: Vec<(&str, &str, &str)> = if qemu_status.whpx {
        vec![
            ("whpx,kernel-irqchip=on", skylake, "WHPX (fast)"),
            ("whpx", skylake, "WHPX (compatible)"),
            ("tcg,thread=multi", "max", "software (slow)"),
        ]
    } else {
        vec![("tcg,thread=multi", "max", "software (slow)")]
    };
    let mut last_error = String::new();
    for (accel, cpu, label) in attempts {
        let mut args: Vec<String> = vec![
            "-accel".into(),
            accel.into(),
            "-cpu".into(),
            cpu.into(),
            "-smp".into(),
            smp.clone(),
            "-m".into(),
            mem.clone(),
            "-machine".into(),
            "q35".into(),
            "-rtc".into(),
            "base=utc".into(),
            "-drive".into(),
            drive.clone(),
            "-device".into(),
            crate::vm::QEMU_DISK_DEVICE.into(),
            "-netdev".into(),
            netdev.clone(),
            "-device".into(),
            "virtio-net-pci,netdev=n0".into(),
            "-device".into(),
            "virtio-rng-pci".into(),
            "-device".into(),
            "qemu-xhci".into(),
            "-device".into(),
            "usb-tablet".into(),
            "-device".into(),
            "virtio-vga".into(),
            "-serial".into(),
            serial.clone(),
            "-monitor".into(),
            monitor.clone(),
            "-name".into(),
            BUILDER_NAME.into(),
            "-display".into(),
            "none".into(),
        ];
        if let Some(seed) = rec.seed_path.as_ref().filter(|p| Path::new(p).is_file()) {
            let seed_opt = crate::vm::escape_drive_path(seed);
            args.push("-drive".into());
            args.push(format!("file={seed_opt},format=raw,if=virtio,readonly=on"));
        }
        let mut child = match spawn_builder_engine(&engine, &args, &start_log) {
            Ok(child) => child,
            Err(e) => {
                last_error = e;
                continue;
            }
        };
        let started = Instant::now();
        let mut early_exit = None;
        while started.elapsed() < Duration::from_millis(900) {
            match child.try_wait() {
                Ok(Some(status)) => {
                    early_exit = Some(status);
                    break;
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(40)),
                Err(_) => break,
            }
        }
        if let Some(code) = early_exit {
            let details = fs::read_to_string(&start_log).unwrap_or_default();
            last_error = format!(
                "{label} could not start (exit code {code}). {}",
                tail_lines(&details, 5)
            );
            continue;
        }
        rec.pid = child.id();
        rec.pid_start = engine_start_time(&child);
        store::save(rec).map_err(|e| format!("Could not save the builder state: {e}"))?;
        crate::audit::record(
            "builder.start",
            &format!("Started {BUILDER_NAME} ({label})"),
        );
        log.line(&format!(
            "Started AnyOS Builder ({label}; {} vCPU, {} MB RAM).",
            rec.cpus, rec.memory_mb
        ));
        // The QEMU process keeps running on its own after this handle drops.
        drop(child);
        return Ok(());
    }
    Err(format!(
        "The Linux engine could not start the builder. {last_error}"
    ))
}

fn stop_builder_locked(log: &mut RunLog) -> Result<(), String> {
    let Some(mut rec) = builder_record() else {
        return Ok(());
    };
    if !crate::vm::record_alive(&rec) {
        rec.pid = 0;
        rec.pid_start = 0;
        rec.suspended = false;
        rec.suspend_reason = None;
        let _ = store::save(&rec);
        return Ok(());
    }
    log.line("Stopping the AnyOS Builder...");
    if rec.monitor_port != 0 {
        crate::vm::hmp(rec.monitor_port, "system_powerdown");
    }
    let started = Instant::now();
    while started.elapsed() < Duration::from_secs(25) {
        if !crate::vm::record_alive(&rec) {
            break;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
    if crate::vm::record_alive(&rec) {
        log.line("The builder did not shut down gracefully; stopping its engine process.");
        kill_pid(rec.pid);
        std::thread::sleep(Duration::from_secs(2));
    }
    rec.pid = 0;
    rec.pid_start = 0;
    rec.suspended = false;
    rec.suspend_reason = None;
    let _ = store::save(&rec);
    // Give the monitor socket a moment to close so an immediate status check
    // reports the builder as stopped rather than "still booting".
    for _ in 0..30 {
        if rec.monitor_port == 0 || !crate::vm::monitor_alive(rec.monitor_port) {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    crate::audit::record("builder.stop", "Stopped AnyOS Builder");
    Ok(())
}

/// Ensure the builder is installed and running. Returns its status.
pub fn env_ensure(wait_secs: u64, log: &mut dyn FnMut(&str)) -> Result<BuilderStatus, String> {
    let mut rl = RunLog::new(log, None);
    let lock = acquire_lock(wait_secs, "env-ensure", "env ensure", &mut rl)?;
    ensure_builder_ready(&mut rl)?;
    drop(lock);
    Ok(status())
}

pub fn env_stop(wait_secs: u64, log: &mut dyn FnMut(&str)) -> Result<BuilderStatus, String> {
    let mut rl = RunLog::new(log, None);
    let lock = acquire_lock(wait_secs, "env-stop", "env stop", &mut rl)?;
    stop_builder_locked(&mut rl)?;
    drop(lock);
    Ok(status())
}

pub fn env_reset(wait_secs: u64, log: &mut dyn FnMut(&str)) -> Result<BuilderStatus, String> {
    let mut rl = RunLog::new(log, None);
    let lock = acquire_lock(wait_secs, "env-reset", "env reset", &mut rl)?;
    stop_builder_locked(&mut rl)?;
    let rec = builder_record().ok_or("No builder machine exists yet.")?;
    let what = crate::vm::reset_overlay(&rec.id)?;
    crate::audit::record("builder.reset", "Reset the AnyOS Builder disk");
    rl.line(&format!("Builder disk reset to a clean overlay ({what})."));
    drop(lock);
    Ok(status())
}

// ---------------------------------------------------------------------------
// On-demand Workbench install (for people who chose another distro in setup)
// ---------------------------------------------------------------------------

fn allow_file_urls() -> bool {
    cfg!(debug_assertions)
        || std::env::var("ANYOS_BOOTSTRAP_MANIFEST")
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
}

fn manifest_url() -> String {
    std::env::var("ANYOS_CONTENT_MANIFEST_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            "https://github.com/geethudinoyt/AnyOS/releases/latest/download/bootstrap.json".into()
        })
}

fn write_component_marker(comp: &crate::bootstrap::Component) -> Result<(), String> {
    let dir = store::data_dir().join("installed");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", comp.id));
    let tmp = path.with_extension("json.tmp");
    let marker = json!({
        "id": comp.id,
        "version": comp.version,
        "sha256": comp.sha256,
        "installed_at": crate::clock::utc_rfc3339(),
    });
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(&marker).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn ensure_workbench_on_demand(log: &mut RunLog) -> Result<(), String> {
    if workbench_ready().is_some() {
        return Ok(());
    }
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Could not start the download runtime: {e}"))?;
    rt.block_on(download_workbench(log))
}

async fn download_workbench(log: &mut RunLog<'_>) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent(format!(
            "AnyOS/{} (+https://github.com/geethudinoyt/AnyOS)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(25))
        .timeout(Duration::from_secs(12 * 60 * 60))
        .redirect(reqwest::redirect::Policy::limited(12))
        .build()
        .map_err(|e| e.to_string())?;

    let raw = if let Ok(path) = std::env::var("ANYOS_BOOTSTRAP_MANIFEST") {
        let path = path.trim().to_string();
        if path.is_empty() {
            cached_or_remote_manifest(&client).await?
        } else {
            fs::read_to_string(&path)
                .map_err(|e| format!("Could not read ANYOS_BOOTSTRAP_MANIFEST: {e}"))?
        }
    } else {
        cached_or_remote_manifest(&client).await?
    };
    let manifest: crate::bootstrap::Manifest = serde_json::from_str(&raw)
        .map_err(|e| format!("The content manifest is not valid: {e}"))?;
    let comp = manifest
        .components
        .iter()
        .find(|c| c.id == "workbench")
        .ok_or("The content manifest has no Workbench component to download.")?
        .clone();
    if comp.kind != "file" || comp.sha256.len() != 64 {
        return Err("The Workbench component in the manifest is not a verifiable file.".into());
    }
    let filename = comp
        .dest
        .rsplit('/')
        .next()
        .and_then(crate::catalog::safe_image_filename)
        .ok_or("The Workbench destination in the manifest is unsafe.")?;
    let dest = store::images_dir().join(&filename);
    let already = dest
        .metadata()
        .map(|m| m.is_file() && (comp.size_bytes == 0 || m.len() == comp.size_bytes))
        .unwrap_or(false)
        && sha256_file(&dest)
            .map(|h| h == comp.sha256.to_ascii_lowercase())
            .unwrap_or(false);
    if already {
        store::set_workbench_image(&dest).map_err(|e| e.to_string())?;
        write_component_marker(&comp)?;
        return Ok(());
    }

    let url = comp
        .urls
        .iter()
        .find(|u| u.starts_with("https://") || (allow_file_urls() && u.starts_with("file://")))
        .cloned()
        .ok_or("The Workbench component has no usable HTTPS download URL.")?;
    let part = store::downloads_dir().join(format!("{filename}.part"));
    if part.exists() {
        if let Ok(len) = part.metadata().map(|m| m.len()) {
            if comp.size_bytes > 0 && len > comp.size_bytes {
                let _ = fs::remove_file(&part);
            }
        }
    }

    if let Some(local) = url.strip_prefix("file://") {
        let local_path = reqwest::Url::parse(&url)
            .ok()
            .and_then(|u| u.to_file_path().ok())
            .or_else(|| Some(PathBuf::from(local)))
            .ok_or("Invalid file:// URL in the manifest.")?;
        log.line(&format!(
            "Copying AnyOS Workbench from {}...",
            local_path.display()
        ));
        fs::copy(&local_path, &part).map_err(|e| format!("Could not copy Workbench: {e}"))?;
    } else {
        let mut attempt = 0u32;
        let mut complete = false;
        let mut last_error = String::new();
        while attempt < 6 && !complete {
            let existing = part.metadata().map(|m| m.len()).unwrap_or(0);
            let mut req = client.get(&url);
            if existing > 0 {
                req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
            }
            let resp = match req.send().await {
                Ok(r) => r,
                Err(e) => {
                    last_error = e.to_string();
                    attempt += 1;
                    tokio::time::sleep(Duration::from_secs(2 + attempt as u64)).await;
                    continue;
                }
            };
            let status = resp.status();
            let resume = existing > 0 && status == reqwest::StatusCode::PARTIAL_CONTENT;
            if !status.is_success() && status != reqwest::StatusCode::PARTIAL_CONTENT {
                last_error = format!("HTTP {status}");
                attempt += 1;
                if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    tokio::time::sleep(Duration::from_secs(2 + attempt as u64)).await;
                    continue;
                }
                break;
            }
            let total = if resume {
                existing.saturating_add(resp.content_length().unwrap_or(0))
            } else {
                resp.content_length().unwrap_or(comp.size_bytes)
            };
            let mut file = if resume {
                OpenOptions::new()
                    .write(true)
                    .open(&part)
                    .map_err(|e| format!("Could not open the partial download: {e}"))?
            } else {
                File::create(&part).map_err(|e| format!("Could not create the download: {e}"))?
            };
            if resume {
                file.seek(SeekFrom::Start(existing))
                    .map_err(|e| e.to_string())?;
            }
            let mut downloaded = if resume { existing } else { 0 };
            let mut next_report = 10u64;
            let mut stream = resp.bytes_stream();
            use futures_util::StreamExt as _;
            let mut stream_error: Option<String> = None;
            while let Some(chunk) = stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        file.write_all(&bytes)
                            .map_err(|e| format!("Could not write the Workbench download: {e}"))?;
                        downloaded += bytes.len() as u64;
                        let pct = downloaded
                            .saturating_mul(100)
                            .checked_div(total)
                            .map(|value| value.min(100))
                            .unwrap_or(0);
                        if pct >= next_report {
                            log.line(&format!(
                                "Downloading AnyOS Workbench... {pct}% ({} of {})",
                                format_mb(downloaded),
                                format_mb(total)
                            ));
                            next_report = (pct / 10 + 1) * 10;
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
                last_error = err;
                attempt += 1;
                tokio::time::sleep(Duration::from_secs(2 + attempt as u64)).await;
                continue;
            }
            complete = true;
        }
        if !complete {
            return Err(format!(
                "Could not finish downloading Workbench ({last_error}). Try `anyos-build env ensure` again to resume."
            ));
        }
    }

    let actual_len = part.metadata().map(|m| m.len()).unwrap_or(0);
    if comp.size_bytes > 0 && actual_len != comp.size_bytes {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "Workbench download size mismatch: expected {} bytes, got {}.",
            comp.size_bytes, actual_len
        ));
    }
    log.line("Verifying AnyOS Workbench SHA-256...");
    let actual = sha256_file(&part)?;
    if actual != comp.sha256.to_ascii_lowercase() {
        let _ = fs::remove_file(&part);
        return Err(format!(
            "Workbench failed its SHA-256 check (expected {}, got {actual}). The file was removed.",
            comp.sha256
        ));
    }
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }
    fs::rename(&part, &dest).map_err(|e| format!("Could not install Workbench: {e}"))?;
    store::set_workbench_image(&dest).map_err(|e| e.to_string())?;
    write_component_marker(&comp)?;
    log.line(&format!("AnyOS Workbench is ready at {}.", dest.display()));
    Ok(())
}

async fn cached_or_remote_manifest(client: &reqwest::Client) -> Result<String, String> {
    let cached = store::data_dir().join("content-manifest.json");
    if let Ok(raw) = fs::read_to_string(&cached) {
        if serde_json::from_str::<crate::bootstrap::Manifest>(&raw).is_ok() {
            return Ok(raw);
        }
    }
    let url = manifest_url();
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Could not reach the content manifest: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!(
            "The content manifest answered HTTP {}.",
            resp.status()
        ));
    }
    resp.text().await.map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// SSH helpers
// ---------------------------------------------------------------------------

fn ssh_command(rec: &store::VmRecord, remote_command: &str) -> Result<Command, String> {
    let key = keys::private_key_path();
    if !key.exists() {
        return Err("No SSH key for AnyOS machines yet. Start AnyOS once to create it.".into());
    }
    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-T",
        "-i",
        &key.display().to_string(),
        "-p",
        &rec.ssh_port.to_string(),
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "StrictHostKeyChecking=no",
        "-o",
        "UserKnownHostsFile=NUL",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=8",
        "-o",
        "ServerAliveInterval=20",
        "-o",
        "LogLevel=ERROR",
        &format!("{}@127.0.0.1", rec.user()),
        remote_command,
    ]);
    Ok(cmd)
}

/// Run a script inside the builder, wait for it and return (exit_code, output).
fn ssh_capture(
    rec: &store::VmRecord,
    script: &str,
    timeout_secs: u64,
) -> Result<(i32, String), String> {
    let remote = format!("timeout --kill-after=10s {timeout_secs}s bash -s 2>&1");
    let mut cmd = ssh_command(rec, &remote)?;
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start ssh: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("Could not send the remote script: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("ssh failed: {e}"))?;
    let code = out.status.code().unwrap_or(-1);
    Ok((code, String::from_utf8_lossy(&out.stdout).to_string()))
}

/// Run a script inside the builder and stream its output line by line.
fn ssh_stream(
    rec: &store::VmRecord,
    script: &str,
    timeout_secs: u64,
    log: &mut RunLog,
) -> Result<i32, String> {
    let remote = format!("timeout --kill-after=10s {timeout_secs}s bash -s 2>&1");
    let mut cmd = ssh_command(rec, &remote)?;
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start ssh: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("Could not send the remote script: {e}"))?;
    }
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            log.line(&line);
        }
    }
    let status = child.wait().map_err(|e| format!("ssh failed: {e}"))?;
    Ok(status.code().unwrap_or(-1))
}

fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

fn echo_quote(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('$', "\\$")
        .replace('`', "\\`")
}

// ---------------------------------------------------------------------------
// Recipes
// ---------------------------------------------------------------------------

#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(deny_unknown_fields)]
struct Recipe {
    /// Optional recipe schema version. Only version 1 is understood.
    #[serde(default)]
    version: Option<u32>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    description: Option<String>,
    #[serde(default)]
    target: Option<String>,
    #[serde(default)]
    packages: Vec<String>,
    #[serde(default)]
    steps: Vec<String>,
    #[serde(default)]
    artifacts: Vec<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    #[serde(default)]
    timeout_secs: Option<u64>,
}

fn valid_package_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-' | '_'))
}

fn valid_artifact_pattern(pattern: &str) -> bool {
    let p = pattern.trim();
    if p.is_empty() || p.len() > 240 || p.starts_with('/') || p.starts_with('~') || p.contains("..")
    {
        return false;
    }
    if p.contains('\\') || p.contains(':') {
        return false;
    }
    p.chars().all(|c| {
        c.is_ascii_alphanumeric()
            || matches!(
                c,
                '.' | '_' | '-' | '/' | '*' | '?' | '[' | ']' | '+' | '@' | '=' | ',' | '!'
            )
    })
}

fn valid_env_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate_recipe(recipe: &mut Recipe) -> Result<(), String> {
    if let Some(version) = recipe.version {
        if version != 1 {
            return Err(format!(
                "Unsupported recipe version {version}; only version 1 is supported."
            ));
        }
    }
    if recipe.steps.is_empty() {
        return Err("The build recipe has no steps.".into());
    }
    for p in &recipe.packages {
        if !valid_package_name(p) {
            return Err(format!(
                "Invalid package name '{p}'. Only letters, digits, '+', '.', '-' and '_' are allowed."
            ));
        }
    }
    for a in &recipe.artifacts {
        if !valid_artifact_pattern(a) {
            return Err(format!(
                "Invalid artifact pattern '{a}'. Use relative paths/globs without spaces or '..'."
            ));
        }
    }
    for k in recipe.env.keys() {
        if !valid_env_name(k) {
            return Err(format!("Invalid environment variable name '{k}'."));
        }
    }
    if let Some(t) = recipe.timeout_secs {
        if !(10..=86_400).contains(&t) {
            return Err("timeout_secs must be between 10 and 86400.".into());
        }
    }
    Ok(())
}

fn load_recipe(project: &Path, requested: Option<&str>, release: bool) -> Result<Recipe, String> {
    let req = requested.unwrap_or("auto").trim().to_ascii_lowercase();
    let file_recipe = ["anyos.build.yaml", "anyos.build.yml"]
        .iter()
        .map(|name| project.join(name))
        .find(|p| p.is_file());
    let auto_only = req.is_empty() || req == "auto";
    if auto_only {
        if let Some(path) = file_recipe.as_ref() {
            return load_yaml_recipe(path);
        }
    }
    match req.as_str() {
        "" | "auto" => auto_detect_recipe(project, release),
        "rust" | "cargo" => rust_recipe(project, release),
        "node" | "npm" => node_recipe(project),
        "go" | "golang" => go_recipe(project),
        "python" | "py" => python_recipe(project),
        "file" | "yaml" => load_yaml_recipe(
            file_recipe
                .as_ref()
                .ok_or("No anyos.build.yaml was found in the project folder.")?,
        ),
        other => Err(format!(
            "Unknown recipe '{other}'. Use auto, rust, node, go, python or add anyos.build.yaml."
        )),
    }
}

fn load_yaml_recipe(path: &Path) -> Result<Recipe, String> {
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    let mut recipe: Recipe = serde_saphyr::from_str(&raw)
        .map_err(|e| format!("{} is not a valid recipe: {e}", path.display()))?;
    if recipe.name.as_deref().unwrap_or("").trim().is_empty() {
        recipe.name = Some("custom".into());
    }
    validate_recipe(&mut recipe)?;
    Ok(recipe)
}

fn rust_package_name(project: &Path) -> Option<String> {
    let raw = fs::read_to_string(project.join("Cargo.toml")).ok()?;
    let mut in_package = false;
    for line in raw.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
            continue;
        }
        if in_package {
            if let Some(rest) = line.strip_prefix("name") {
                let rest = rest.trim_start().strip_prefix('=')?.trim();
                let name = rest.trim_matches('"').trim_matches('\'');
                if !name.is_empty() {
                    return Some(name.to_string());
                }
            }
        }
    }
    None
}

fn folder_slug(project: &Path) -> String {
    let raw = project
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app")
        .to_ascii_lowercase();
    let mut out: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    while out.contains("--") {
        out = out.replace("--", "-");
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        "app".into()
    } else {
        out.chars().take(32).collect()
    }
}

fn rust_recipe(project: &Path, release: bool) -> Result<Recipe, String> {
    if !project.join("Cargo.toml").is_file() {
        return Err("No Cargo.toml found, so this is not a Rust project.".into());
    }
    let pkg = rust_package_name(project).unwrap_or_else(|| folder_slug(project));
    let (profile, flag) = if release {
        ("release", " --release")
    } else {
        ("debug", "")
    };
    let mut recipe = Recipe {
        version: Some(1),
        name: Some("rust".into()),
        description: Some(format!("Cargo build of {pkg} ({profile})")),
        target: Some("linux-x86_64".into()),
        packages: vec![
            "build-essential".into(),
            "pkg-config".into(),
            "rustc".into(),
            "cargo".into(),
            "ca-certificates".into(),
        ],
        steps: vec![format!("cargo build{flag}")],
        artifacts: vec![
            format!("target/{profile}/{pkg}"),
            format!("target/{profile}/*.so"),
            format!("target/{profile}/*.a"),
        ],
        env: BTreeMap::new(),
        timeout_secs: None,
    };
    validate_recipe(&mut recipe)?;
    Ok(recipe)
}

fn node_recipe(project: &Path) -> Result<Recipe, String> {
    let raw = fs::read_to_string(project.join("package.json"))
        .map_err(|_| "No package.json found, so this is not a Node project.".to_string())?;
    let pkg: Value =
        serde_json::from_str(&raw).map_err(|e| format!("package.json is not valid JSON: {e}"))?;
    let has_build = pkg
        .get("scripts")
        .and_then(|s| s.get("build"))
        .and_then(|b| b.as_str())
        .map(|s| !s.trim().is_empty())
        .unwrap_or(false);
    let lock = project.join("package-lock.json").is_file();
    let mut steps = vec![if lock {
        "npm ci --no-audit --no-fund".to_string()
    } else {
        "npm install --no-audit --no-fund".to_string()
    }];
    if has_build {
        steps.push("npm run build".into());
    }
    let mut recipe = Recipe {
        version: Some(1),
        name: Some("node".into()),
        description: Some(if has_build {
            "npm install + npm run build".into()
        } else {
            "npm install (no build script detected)".into()
        }),
        target: Some("linux-x86_64".into()),
        packages: vec![
            "nodejs".into(),
            "npm".into(),
            "ca-certificates".into(),
            "build-essential".into(),
            "python3".into(),
        ],
        steps,
        artifacts: if has_build {
            vec!["dist/**".into()]
        } else {
            Vec::new()
        },
        env: BTreeMap::new(),
        timeout_secs: None,
    };
    validate_recipe(&mut recipe)?;
    Ok(recipe)
}

fn go_recipe(project: &Path) -> Result<Recipe, String> {
    if !project.join("go.mod").is_file() {
        return Err("No go.mod found, so this is not a Go module.".into());
    }
    let bin = folder_slug(project);
    let mut recipe = Recipe {
        version: Some(1),
        name: Some("go".into()),
        description: Some(format!("Go build -> build/{bin}")),
        target: Some("linux-x86_64".into()),
        packages: vec!["golang-go".into(), "ca-certificates".into(), "git".into()],
        steps: vec![format!("go build -trimpath -o build/{bin} .")],
        artifacts: vec!["build/*".into()],
        env: BTreeMap::new(),
        timeout_secs: None,
    };
    validate_recipe(&mut recipe)?;
    Ok(recipe)
}

fn python_recipe(project: &Path) -> Result<Recipe, String> {
    if !project.join("pyproject.toml").is_file() && !project.join("setup.py").is_file() {
        return Err("No pyproject.toml or setup.py found, so this is not a Python package.".into());
    }
    let mut recipe = Recipe {
        version: Some(1),
        name: Some("python".into()),
        description: Some("Build Python sdist and wheel with `python -m build`".into()),
        target: Some("linux-x86_64".into()),
        packages: vec![
            "python3".into(),
            "python3-venv".into(),
            "python3-pip".into(),
            "ca-certificates".into(),
        ],
        steps: vec![
            // Reuse a venv stored in the per-project cache. Creating a venv
            // into a path that is already a symlink fails, so the cache is the
            // real directory and work/.venv links to it after creation.
            "if [ ! -x \"$BASE/cache/venv/bin/python\" ]; then rm -rf \"$BASE/cache/venv\" && python3 -m venv \"$BASE/cache/venv\"; fi && ln -sfn \"$BASE/cache/venv\" .venv".into(),
            ". .venv/bin/activate && python -m pip install --upgrade pip build".into(),
            ". .venv/bin/activate && python -m build".into(),
        ],
        artifacts: vec!["dist/*".into()],
        env: BTreeMap::new(),
        timeout_secs: None,
    };
    validate_recipe(&mut recipe)?;
    Ok(recipe)
}

fn auto_detect_recipe(project: &Path, release: bool) -> Result<Recipe, String> {
    if project.join("Cargo.toml").is_file() {
        return rust_recipe(project, release);
    }
    if project.join("package.json").is_file() {
        return node_recipe(project);
    }
    if project.join("go.mod").is_file() {
        return go_recipe(project);
    }
    if project.join("pyproject.toml").is_file() || project.join("setup.py").is_file() {
        return python_recipe(project);
    }
    Err("Could not detect a build recipe for this folder. Add an anyos.build.yaml or use `anyos-build exec -- <command>`.".into())
}

// ---------------------------------------------------------------------------
// Project sync, packages, steps and artifacts
// ---------------------------------------------------------------------------

fn canonical_project(dir: &str) -> Result<PathBuf, String> {
    let raw = PathBuf::from(dir);
    let canonical = fs::canonicalize(&raw)
        .map_err(|e| format!("Project folder not found: {} ({e})", raw.display()))?;
    if !canonical.is_dir() {
        return Err(format!("Project path is not a folder: {}", raw.display()));
    }
    let text = canonical.to_string_lossy();
    let stripped = text.strip_prefix(r"\\?\").unwrap_or(&text).to_string();
    Ok(PathBuf::from(stripped))
}

fn project_key(project: &Path) -> String {
    let mut hasher = Sha256::new();
    hasher.update(project.to_string_lossy().as_bytes());
    let digest = hex(&hasher.finalize());
    format!("{}-{}", folder_slug(project), &digest[..8])
}

fn base_script(key: &str) -> String {
    format!(
        "set -euo pipefail\nexport PATH=\"$HOME/.local/bin:$PATH\"\nBASE=\"$HOME/anyos-builds/{key}\"\nexport BASE\n"
    )
}

fn upload_project(
    rec: &store::VmRecord,
    project: &Path,
    key: &str,
    log: &mut RunLog,
) -> Result<(), String> {
    let work = format!("\"$HOME/anyos-builds/{key}/work\"");
    let cache = format!("\"$HOME/anyos-builds/{key}/cache\"");
    let prep = format!(
        "set -e\nrm -rf {work}\nmkdir -p {work} {cache}/cargo-target {cache}/venv\necho ANYOS_WORKSPACE_READY\n"
    );
    let (code, out) = ssh_capture(rec, &prep, 60)?;
    if code != 0 || !out.contains("ANYOS_WORKSPACE_READY") {
        return Err(format!(
            "Could not prepare the builder workspace: {}",
            out.trim()
        ));
    }

    let mut patterns: Vec<String> = vec![
        ".git".into(),
        "node_modules".into(),
        "target".into(),
        "dist".into(),
        ".venv".into(),
        "venv".into(),
        "__pycache__".into(),
        ".pytest_cache".into(),
        ".cache".into(),
        ".anyos-build".into(),
        ".DS_Store".into(),
        "Thumbs.db".into(),
        "*.pyc".into(),
    ];
    if let Ok(extra) = fs::read_to_string(project.join(".anyosignore")) {
        for line in extra.lines() {
            let line = line.trim();
            if !line.is_empty() && !line.starts_with('#') {
                patterns.push(line.to_string());
            }
        }
    }
    let exclude_file = std::env::temp_dir().join(format!(
        "anyos-build-excludes-{}.txt",
        uuid::Uuid::new_v4().simple()
    ));
    fs::write(&exclude_file, patterns.join("\n") + "\n")
        .map_err(|e| format!("Could not write the sync exclude list: {e}"))?;

    let tar = qemu::host_tool("tar");
    let mut tar_cmd = qemu::hidden_command(&tar);
    tar_cmd
        .arg("-C")
        .arg(project)
        .arg("--exclude-from")
        .arg(&exclude_file)
        .args(["-cf", "-", "."])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut tar_child = tar_cmd
        .spawn()
        .map_err(|e| format!("Could not start tar: {e}"))?;
    let tar_stdout = tar_child.stdout.take().ok_or("tar did not expose stdout")?;
    let remote = format!(
        "mkdir -p \"$HOME/anyos-builds/{key}/work\" && tar -xf - -C \"$HOME/anyos-builds/{key}/work\""
    );
    let mut ssh_cmd = ssh_command(rec, &remote)?;
    ssh_cmd
        .stdin(Stdio::from(tar_stdout))
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let ssh_child = ssh_cmd
        .spawn()
        .map_err(|e| format!("Could not start ssh for upload: {e}"))?;
    let tar_out = tar_child
        .wait_with_output()
        .map_err(|e| format!("tar failed: {e}"))?;
    let ssh_out = ssh_child
        .wait_with_output()
        .map_err(|e| format!("ssh upload failed: {e}"))?;
    let _ = fs::remove_file(&exclude_file);
    if !tar_out.status.success() {
        return Err(format!(
            "Could not archive the project: {}",
            String::from_utf8_lossy(&tar_out.stderr).trim()
        ));
    }
    if !ssh_out.status.success() {
        return Err(format!(
            "Could not upload the project to the builder: {}",
            String::from_utf8_lossy(&ssh_out.stderr).trim()
        ));
    }

    // Keep the Cargo build cache inside the Linux disk, not in the uploaded
    // source: target/ is a symlink into this project's persistent cache.
    // (The Python recipe links its cached venv into place itself, after
    // creating it, because `python -m venv` rejects an existing symlink.)
    let mut links = String::new();
    if project.join("Cargo.toml").is_file() {
        links.push_str("mkdir -p \"$BASE/cache/cargo-target\"\nln -sfn ../cache/cargo-target \"$BASE/work/target\"\n");
    }
    if !links.is_empty() {
        let script =
            format!("set -e\nBASE=\"$HOME/anyos-builds/{key}\"\n{links}echo ANYOS_LINKS_OK\n");
        let (code, out) = ssh_capture(rec, &script, 60)?;
        if code != 0 || !out.contains("ANYOS_LINKS_OK") {
            return Err(format!("Could not prepare the build cache: {}", out.trim()));
        }
    }
    log.line("Synced project source to the builder over SSH (build caches stay inside Linux).");
    Ok(())
}

fn install_packages(
    rec: &store::VmRecord,
    packages: &[String],
    log: &mut RunLog,
) -> Result<(), String> {
    if packages.is_empty() {
        return Ok(());
    }
    let list = packages
        .iter()
        .map(|p| shell_quote(p))
        .collect::<Vec<_>>()
        .join(" ");
    let script = format!(
        r#"set -e
missing=""
for p in {list}; do
  if ! dpkg-query -W -f='${{Status}}' "$p" 2>/dev/null | grep -q "install ok installed"; then
    missing="$missing $p"
  fi
done
if [ -n "$missing" ]; then
  echo "Installing one-time build packages:$missing"
  sudo -n apt-get update -qq
  sudo -n env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends $missing
else
  echo "Build packages are already installed."
fi
echo ANYOS_PACKAGES_OK
"#
    );
    let code = ssh_stream(rec, &script, 1200, log)?;
    if code != 0 {
        return Err(format!(
            "Could not install the recipe's packages (exit code {code})."
        ));
    }
    Ok(())
}

fn steps_script(key: &str, recipe: &Recipe, release: bool) -> String {
    let mut script = base_script(key);
    script.push_str("cd \"$BASE/work\"\n");
    script.push_str("export CARGO_TERM_COLOR=never\n");
    script.push_str("export ANYOS_BUILD=1\n");
    script.push_str(&format!(
        "export ANYOS_RELEASE={}\n",
        if release { 1 } else { 0 }
    ));
    for (k, v) in &recipe.env {
        script.push_str(&format!("export {k}={}\n", shell_quote(v)));
    }
    let total = recipe.steps.len();
    for (index, step) in recipe.steps.iter().enumerate() {
        let label = step.lines().next().unwrap_or("").trim();
        script.push_str(&format!(
            "echo \"==> [{}/{}] {}\"\n",
            index + 1,
            total,
            echo_quote(label)
        ));
        script.push_str(step);
        script.push('\n');
    }
    script.push_str("echo \"==> build steps finished\"\n");
    script
}

fn list_artifact_paths(
    rec: &store::VmRecord,
    key: &str,
    patterns: &[String],
) -> Result<Vec<String>, String> {
    if patterns.is_empty() {
        return Ok(Vec::new());
    }
    let script = format!(
        "set -e\nBASE=\"$HOME/anyos-builds/{key}\"\ncd \"$BASE/work\"\nshopt -s nullglob globstar\nfiles=( {} )\nfor f in \"${{files[@]}}\"; do\n  if [ -f \"$f\" ]; then printf 'ANYOS_ARTIFACT\\t%s\\n' \"$f\"; fi\ndone\necho ANYOS_ARTIFACT_END\n",
        patterns.join(" ")
    );
    let (code, out) = ssh_capture(rec, &script, 120)?;
    if code != 0 || !out.contains("ANYOS_ARTIFACT_END") {
        return Err(format!(
            "Could not resolve artifact paths in the builder: {}",
            tail_lines(&out, 6)
        ));
    }
    let mut files = BTreeSet::new();
    for line in out.lines() {
        if let Some(rel) = line.strip_prefix("ANYOS_ARTIFACT\t") {
            let rel = rel.trim();
            if rel.is_empty() || rel.starts_with('/') || rel.contains('\\') {
                return Err(format!("Refusing unsafe artifact path '{rel}'."));
            }
            if Path::new(rel).components().any(|c| {
                matches!(
                    c,
                    PathComponent::ParentDir | PathComponent::RootDir | PathComponent::Prefix(_)
                )
            }) {
                return Err(format!("Refusing unsafe artifact path '{rel}'."));
            }
            files.insert(rel.to_string());
        }
    }
    Ok(files.into_iter().collect())
}

fn collect_artifacts(
    rec: &store::VmRecord,
    project: &Path,
    key: &str,
    patterns: &[String],
    warnings: &mut Vec<String>,
    log: &mut RunLog,
) -> Result<Vec<Artifact>, String> {
    let files = list_artifact_paths(rec, key, patterns)?;
    if files.is_empty() {
        let msg = format!(
            "No files matched the recipe artifacts: {}",
            patterns.join(", ")
        );
        log.line(&format!("Warning: {msg}"));
        warnings.push(msg);
        return Ok(Vec::new());
    }
    let dest_dir = project.join("dist").join("linux");
    fs::create_dir_all(&dest_dir)
        .map_err(|e| format!("Could not create {}: {e}", dest_dir.display()))?;

    let quoted = files
        .iter()
        .map(|f| shell_quote(f))
        .collect::<Vec<_>>()
        .join(" ");
    let script = format!("cd \"$HOME/anyos-builds/{key}/work\"\ntar -cf - -- {quoted}\n");
    let mut ssh_cmd = ssh_command(rec, "bash -s")?;
    ssh_cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut ssh_child = ssh_cmd
        .spawn()
        .map_err(|e| format!("Could not start artifact download: {e}"))?;
    if let Some(mut stdin) = ssh_child.stdin.take() {
        stdin
            .write_all(script.as_bytes())
            .map_err(|e| format!("Could not send artifact script: {e}"))?;
    }
    let ssh_stdout = ssh_child
        .stdout
        .take()
        .ok_or("artifact ssh produced no stdout")?;
    let mut tar_cmd = qemu::hidden_command(&qemu::host_tool("tar"));
    tar_cmd
        .arg("-xf")
        .arg("-")
        .arg("-C")
        .arg(&dest_dir)
        .stdin(Stdio::from(ssh_stdout))
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let tar_child = tar_cmd
        .spawn()
        .map_err(|e| format!("Could not start artifact extraction: {e}"))?;
    let tar_out = tar_child
        .wait_with_output()
        .map_err(|e| format!("artifact extraction failed: {e}"))?;
    let ssh_out = ssh_child
        .wait_with_output()
        .map_err(|e| format!("artifact download failed: {e}"))?;
    if !ssh_out.status.success() {
        return Err(format!(
            "Could not download artifacts from the builder: {}",
            String::from_utf8_lossy(&ssh_out.stderr).trim()
        ));
    }
    if !tar_out.status.success() {
        return Err(format!(
            "Could not extract artifacts: {}",
            String::from_utf8_lossy(&tar_out.stderr).trim()
        ));
    }

    let mut artifacts = Vec::new();
    for rel in &files {
        let host_path = dest_dir.join(rel);
        if !host_path.is_file() {
            return Err(format!(
                "Artifact {rel} did not arrive at {}",
                host_path.display()
            ));
        }
        let bytes = host_path.metadata().map(|m| m.len()).unwrap_or(0);
        let sha256 = sha256_file(&host_path)?;
        let name = host_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(rel)
            .to_string();
        artifacts.push(Artifact {
            name: name.clone(),
            path: host_path.display().to_string(),
            guest_path: rel.clone(),
            bytes,
            sha256,
        });
        log.line(&format!("Collected {name} ({}).", format_mb(bytes)));
    }
    // A small manifest next to the outputs makes them easy to inspect without
    // parsing the CLI output.
    let manifest = json!({
        "tool": format!("anyos-build {}", env!("CARGO_PKG_VERSION")),
        "project_key": key,
        "artifacts": artifacts,
    });
    let _ = fs::write(
        dest_dir.join("anyos-artifacts.json"),
        serde_json::to_vec_pretty(&manifest).unwrap_or_default(),
    );
    Ok(artifacts)
}

// ---------------------------------------------------------------------------
// Jobs
// ---------------------------------------------------------------------------

fn save_job_result(result: &BuildResult) {
    let _ = fs::create_dir_all(results_dir());
    if let Ok(json) = serde_json::to_vec_pretty(result) {
        let path = results_dir().join(format!("{}.json", result.job_id));
        let _ = fs::write(&path, &json);
        let _ = fs::write(results_dir().join("last.json"), &json);
    }
}

struct JobMeta {
    job_id: String,
    project: PathBuf,
    project_key: String,
    recipe_name: String,
    target: String,
    log_path: PathBuf,
}

fn failed_result(meta: &JobMeta, started: Instant, exit_code: i32, error: String) -> BuildResult {
    BuildResult {
        ok: false,
        job_id: meta.job_id.clone(),
        project: meta.project.display().to_string(),
        project_key: meta.project_key.clone(),
        recipe: meta.recipe_name.clone(),
        target: meta.target.clone(),
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
        artifacts: Vec::new(),
        warnings: Vec::new(),
        log_path: meta.log_path.display().to_string(),
        log_tail: String::new(),
        error: Some(error),
    }
}

/// Build a project inside the AnyOS Builder. Returns Ok(BuildResult) for job
/// outcomes (including a failed build command) and Err for setup/config
/// problems that prevented the job from being created.
pub fn build_project(
    project_dir: &str,
    recipe_name: Option<&str>,
    release: bool,
    timeout_override: Option<u64>,
    wait_secs: u64,
    log: &mut dyn FnMut(&str),
) -> Result<BuildResult, String> {
    let started = Instant::now();
    let project = canonical_project(project_dir)?;
    let mut recipe = load_recipe(&project, recipe_name, release)?;
    let key = project_key(&project);
    let job_id = new_job_id();
    fs::create_dir_all(logs_dir()).map_err(|e| format!("Could not create the logs folder: {e}"))?;
    let log_path = logs_dir().join(format!("{job_id}.log"));
    let log_file =
        File::create(&log_path).map_err(|e| format!("Could not create the job log: {e}"))?;
    let recipe_label = recipe.name.clone().unwrap_or_else(|| "custom".into());
    let target = recipe
        .target
        .clone()
        .unwrap_or_else(|| "linux-x86_64".into());
    let timeout_secs = timeout_override
        .or(recipe.timeout_secs)
        .unwrap_or(DEFAULT_TIMEOUT_SECS)
        .clamp(10, 86_400);
    let meta = JobMeta {
        job_id: job_id.clone(),
        project: project.clone(),
        project_key: key.clone(),
        recipe_name: recipe_label.clone(),
        target: target.clone(),
        log_path: log_path.clone(),
    };
    let mut rl = RunLog::new(log, Some(log_file));
    rl.line(&format!(
        "AnyOS Build {job_id}: {recipe_label} for {} (timeout {timeout_secs}s)",
        project.display()
    ));

    // Lock: one build at a time on the shared builder by default.
    let lock = acquire_lock(wait_secs, &job_id, &recipe_label, &mut rl)?;

    let rec = match ensure_builder_ready(&mut rl) {
        Ok(rec) => rec,
        Err(e) => {
            let mut res = failed_result(&meta, started, 1, e.clone());
            res.log_tail = rl.tail_text();
            save_job_result(&res);
            return Ok(res);
        }
    };

    // 1. Sync source.
    if let Err(e) = upload_project(&rec, &project, &key, &mut rl) {
        rl.line(&format!("Error: {e}"));
        let mut res = failed_result(&meta, started, 1, e);
        res.log_tail = rl.tail_text();
        save_job_result(&res);
        return Ok(res);
    }

    // 2. One-time package install from the recipe.
    if let Err(e) = install_packages(&rec, &recipe.packages, &mut rl) {
        rl.line(&format!("Error: {e}"));
        let mut res = failed_result(&meta, started, 1, e);
        res.log_tail = rl.tail_text();
        save_job_result(&res);
        return Ok(res);
    }

    // 3. Build steps, streaming output and preserving the real exit code.
    let script = steps_script(&key, &recipe, release);
    let exit_code = match ssh_stream(&rec, &script, timeout_secs, &mut rl) {
        Ok(code) => code,
        Err(e) => {
            let mut res = failed_result(&meta, started, 1, e);
            res.log_tail = rl.tail_text();
            save_job_result(&res);
            return Ok(res);
        }
    };
    if exit_code != 0 {
        let error = if exit_code == 124 || exit_code == 137 {
            format!("Build timed out after {timeout_secs}s (exit code {exit_code}).")
        } else if exit_code == 255 {
            "The SSH connection to the builder failed (exit code 255).".to_string()
        } else {
            format!("Build command exited with code {exit_code}.")
        };
        rl.line(&format!("Error: {error}"));
        let mut res = failed_result(&meta, started, exit_code, error);
        res.log_tail = rl.tail_text();
        save_job_result(&res);
        drop(lock);
        return Ok(res);
    }

    // 4. Pull the declared outputs back into <project>/dist/linux.
    let mut warnings = Vec::new();
    let artifacts = match collect_artifacts(
        &rec,
        &project,
        &key,
        &recipe.artifacts,
        &mut warnings,
        &mut rl,
    ) {
        Ok(artifacts) => artifacts,
        Err(e) => {
            rl.line(&format!("Error: {e}"));
            let mut res = failed_result(&meta, started, 1, e);
            res.log_tail = rl.tail_text();
            save_job_result(&res);
            drop(lock);
            return Ok(res);
        }
    };

    // Keep the recipe struct warning-free for future recipe extensions.
    recipe.steps.clear();
    rl.line(&format!(
        "Build finished in {:.1}s with {} artifact(s).",
        started.elapsed().as_secs_f64(),
        artifacts.len()
    ));
    let mut res = BuildResult {
        ok: true,
        job_id: meta.job_id.clone(),
        project: meta.project.display().to_string(),
        project_key: meta.project_key.clone(),
        recipe: meta.recipe_name.clone(),
        target: meta.target.clone(),
        exit_code: 0,
        duration_ms: started.elapsed().as_millis() as u64,
        artifacts,
        warnings,
        log_path: meta.log_path.display().to_string(),
        log_tail: rl.tail_text(),
        error: None,
    };
    res.log_tail = rl.tail_text();
    save_job_result(&res);
    drop(lock);
    Ok(res)
}

/// Sync the project and run an arbitrary shell command inside its builder
/// workspace. Useful for agents even when no recipe exists yet.
pub fn exec_project(
    project_dir: &str,
    command: &str,
    timeout_override: Option<u64>,
    wait_secs: u64,
    log: &mut dyn FnMut(&str),
) -> Result<BuildResult, String> {
    let command = command.trim();
    if command.is_empty() {
        return Err("No command was given to anyos-build exec.".into());
    }
    let started = Instant::now();
    let project = canonical_project(project_dir)?;
    let key = project_key(&project);
    let job_id = new_job_id();
    fs::create_dir_all(logs_dir()).map_err(|e| format!("Could not create the logs folder: {e}"))?;
    let log_path = logs_dir().join(format!("{job_id}.log"));
    let log_file =
        File::create(&log_path).map_err(|e| format!("Could not create the job log: {e}"))?;
    let timeout_secs = timeout_override.unwrap_or(900).clamp(10, 86_400);
    let meta = JobMeta {
        job_id: job_id.clone(),
        project: project.clone(),
        project_key: key.clone(),
        recipe_name: "exec".into(),
        target: "linux-x86_64".into(),
        log_path: log_path.clone(),
    };
    let mut rl = RunLog::new(log, Some(log_file));
    rl.line(&format!(
        "AnyOS Build {job_id}: exec in {}",
        project.display()
    ));
    let lock = acquire_lock(wait_secs, &job_id, "exec", &mut rl)?;
    let rec = match ensure_builder_ready(&mut rl) {
        Ok(rec) => rec,
        Err(e) => {
            let mut res = failed_result(&meta, started, 1, e);
            res.log_tail = rl.tail_text();
            save_job_result(&res);
            return Ok(res);
        }
    };
    if let Err(e) = upload_project(&rec, &project, &key, &mut rl) {
        rl.line(&format!("Error: {e}"));
        let mut res = failed_result(&meta, started, 1, e);
        res.log_tail = rl.tail_text();
        save_job_result(&res);
        return Ok(res);
    }
    let mut script = base_script(&key);
    script.push_str("cd \"$BASE/work\"\n");
    script.push_str("export CARGO_TERM_COLOR=never\n");
    script.push_str("export ANYOS_BUILD=1\n");
    script.push_str(&format!(
        "echo \"==> {}\"\n",
        echo_quote(command.lines().next().unwrap_or(command))
    ));
    script.push_str(command);
    script.push('\n');
    let exit_code = match ssh_stream(&rec, &script, timeout_secs, &mut rl) {
        Ok(code) => code,
        Err(e) => {
            let mut res = failed_result(&meta, started, 1, e);
            res.log_tail = rl.tail_text();
            save_job_result(&res);
            return Ok(res);
        }
    };
    let ok = exit_code == 0;
    let error = if ok {
        None
    } else if exit_code == 124 || exit_code == 137 {
        Some(format!(
            "Command timed out after {timeout_secs}s (exit code {exit_code})."
        ))
    } else if exit_code == 255 {
        Some("The SSH connection to the builder failed (exit code 255).".into())
    } else {
        Some(format!("Command exited with code {exit_code}."))
    };
    let mut res = BuildResult {
        ok,
        job_id: meta.job_id.clone(),
        project: meta.project.display().to_string(),
        project_key: meta.project_key.clone(),
        recipe: "exec".into(),
        target: "linux-x86_64".into(),
        exit_code,
        duration_ms: started.elapsed().as_millis() as u64,
        artifacts: Vec::new(),
        warnings: Vec::new(),
        log_path: meta.log_path.display().to_string(),
        log_tail: rl.tail_text(),
        error: error.clone(),
    };
    res.log_tail = rl.tail_text();
    save_job_result(&res);
    drop(lock);
    Ok(res)
}

// ---------------------------------------------------------------------------
// CLI
// ---------------------------------------------------------------------------

fn cli_help() {
    println!(
        r#"anyos-build {}
Local Linux build worker for coding agents, powered by AnyOS.

USAGE
  anyos-build env status [--json]
  anyos-build env ensure [--wait SECS] [--json]
  anyos-build env stop [--wait SECS] [--json]
  anyos-build env reset [--wait SECS] [--json]
  anyos-build build [--project DIR] [--recipe NAME] [--release|--debug]
                    [--timeout SECS] [--wait SECS] [--json]
  anyos-build exec [--project DIR] [--timeout SECS] [--wait SECS] [--json]
                   -- <command...>
  anyos-build connect [--client auto|all|opencode|antigravity|gemini|claude|
                       claude-desktop|cursor|vscode|windsurf|codex|generic]
                      [--write] [--json]
  anyos-build install [--json]
  anyos-build doctor [--json]
  anyos-build mcp
  anyos-build version

The builder is a dedicated headless AnyOS Workbench machine. Source is synced
over SSH, build caches stay inside Linux, and recipe artifacts are copied back
to <project>/dist/linux. Custom recipes live in anyos.build.yaml.

CONNECT AN AI AGENT
  Run `anyos-build connect --write` once. It installs the helper into
  %LOCALAPPDATA%\\AnyOS\\bin, detects OpenCode, Google Antigravity, Claude,
  Cursor, VS Code, Gemini CLI, Windsurf and Codex CLI, backs up their config
  and adds the AnyOS Build MCP server. Use `--client <id>` to choose one, or
  `--client generic` for copy-paste snippets. Shell-only agents can call
  `anyos-build build` and `anyos-build exec` directly."#,
        env!("CARGO_PKG_VERSION")
    );
}

fn print_status(status: &BuilderStatus) {
    println!("AnyOS Builder");
    println!(
        "  Workbench image : {}",
        if status.workbench_installed {
            "installed"
        } else {
            "not installed (downloads once on first build)"
        }
    );
    println!(
        "  Builder VM      : {}",
        if !status.installed {
            "not created yet".to_string()
        } else if status.running && status.ssh_ready {
            format!(
                "running, SSH ready ({} vCPU, {} MB RAM, {} GB disk)",
                status.cpus, status.memory_mb, status.disk_gb
            )
        } else if status.running {
            "running, still booting".to_string()
        } else {
            "stopped".to_string()
        }
    );
    if let Some(job) = &status.active_job {
        println!(
            "  Active job      : {job} (PID {})",
            status.active_pid.unwrap_or(0)
        );
    } else {
        println!("  Active job      : none");
    }
    if let Some(id) = &status.vm_id {
        println!("  Machine id      : {id}");
    }
}

fn parse_u64_flag(value: Option<&String>, flag: &str) -> Result<u64, String> {
    let raw = value.ok_or_else(|| format!("{flag} needs a value."))?;
    raw.parse::<u64>()
        .map_err(|_| format!("{flag} must be a number of seconds, got '{raw}'."))
}

fn parse_seconds(raw: &str) -> Result<u64, String> {
    let text = raw.trim().to_ascii_lowercase();
    let (num, mult) = if let Some(n) = text.strip_suffix('h') {
        (n, 3600)
    } else if let Some(n) = text.strip_suffix('m') {
        (n, 60)
    } else if let Some(n) = text.strip_suffix('s') {
        (n, 1)
    } else {
        (text.as_str(), 1)
    };
    num.parse::<u64>()
        .map(|n| n.saturating_mul(mult))
        .map_err(|_| format!("Invalid duration '{raw}'. Use seconds or values like 30m or 2h."))
}

fn finish_human_result(result: &BuildResult) {
    if result.ok {
        println!(
            "\nBuild succeeded in {:.1}s ({} artifact(s)).",
            result.duration_ms as f64 / 1000.0,
            result.artifacts.len()
        );
        for a in &result.artifacts {
            println!(
                "  - {}  ({}  sha256 {})",
                a.path,
                format_mb(a.bytes),
                a.sha256
            );
        }
        for w in &result.warnings {
            println!("  ! {w}");
        }
    } else {
        eprintln!(
            "\nBuild failed (exit code {}): {}",
            result.exit_code,
            result.error.as_deref().unwrap_or("unknown error")
        );
    }
    println!("Log: {}", result.log_path);
}

fn cli_env(args: &[String]) -> i32 {
    let Some(sub) = args.first().map(|s| s.as_str()) else {
        eprintln!("Usage: anyos-build env <status|ensure|stop|reset> [--json] [--wait SECS]");
        return 2;
    };
    let json_mode = args.iter().any(|a| a == "--json");
    let mut wait = 60u64;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {}
            "--wait" => {
                match parse_u64_flag(args.get(i + 1), "--wait") {
                    Ok(v) => wait = v,
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 1;
            }
            other => {
                eprintln!("Unknown env option: {other}");
                return 2;
            }
        }
        i += 1;
    }
    let run = |json_mode: bool, wait: u64| -> Result<BuilderStatus, String> {
        match sub {
            "status" => Ok(status()),
            "ensure" => env_ensure(wait, &mut |line| {
                if json_mode {
                    eprintln!("{line}");
                } else {
                    println!("{line}");
                }
            }),
            "stop" => env_stop(wait, &mut |line| {
                if json_mode {
                    eprintln!("{line}");
                } else {
                    println!("{line}");
                }
            }),
            "reset" => env_reset(wait, &mut |line| {
                if json_mode {
                    eprintln!("{line}");
                } else {
                    println!("{line}");
                }
            }),
            other => Err(format!("Unknown env subcommand '{other}'.")),
        }
    };
    match run(json_mode, wait) {
        Ok(st) => {
            if json_mode {
                println!("{}", serde_json::to_string_pretty(&st).unwrap_or_default());
            } else {
                print_status(&st);
            }
            0
        }
        Err(e) => {
            if json_mode {
                println!("{}", json!({"ok": false, "error": e}));
            } else {
                eprintln!("Error: {e}");
            }
            1
        }
    }
}

fn cli_build(args: &[String]) -> i32 {
    let mut project = ".".to_string();
    let mut recipe: Option<String> = None;
    let mut release = true;
    let mut json_mode = false;
    let mut timeout: Option<u64> = None;
    let mut wait = BUILD_WAIT_SECS;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--project" | "-p" => {
                match args.get(i + 1) {
                    Some(v) => project = v.clone(),
                    None => {
                        eprintln!("--project needs a folder.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--recipe" | "-r" => {
                match args.get(i + 1) {
                    Some(v) => recipe = Some(v.clone()),
                    None => {
                        eprintln!("--recipe needs a name.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--release" => release = true,
            "--debug" => release = false,
            "--json" => json_mode = true,
            "--timeout" => {
                match args.get(i + 1).map(|s| parse_seconds(s)) {
                    Some(Ok(v)) => timeout = Some(v),
                    Some(Err(e)) => {
                        eprintln!("{e}");
                        return 2;
                    }
                    None => {
                        eprintln!("--timeout needs a value.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--wait" => {
                match parse_u64_flag(args.get(i + 1), "--wait") {
                    Ok(v) => wait = v,
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 1;
            }
            other if other.starts_with('-') => {
                eprintln!("Unknown build option: {other}");
                return 2;
            }
            positional => {
                project = positional.to_string();
            }
        }
        i += 1;
    }
    let mut sink = |line: &str| {
        if json_mode {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    };
    match build_project(
        &project,
        recipe.as_deref(),
        release,
        timeout,
        wait,
        &mut sink,
    ) {
        Ok(result) => {
            if json_mode {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&result).unwrap_or_default()
                );
            } else {
                finish_human_result(&result);
            }
            if result.ok {
                0
            } else if result.exit_code > 0 && result.exit_code < 255 {
                result.exit_code
            } else {
                1
            }
        }
        Err(e) => {
            if json_mode {
                println!("{}", json!({"ok": false, "error": e}));
            } else {
                eprintln!("Error: {e}");
            }
            1
        }
    }
}

fn cli_exec(args: &[String]) -> i32 {
    let mut project = ".".to_string();
    let mut json_mode = false;
    let mut timeout: Option<u64> = None;
    let mut wait = BUILD_WAIT_SECS;
    let mut command_parts: Vec<String> = Vec::new();
    let mut i = 0usize;
    let mut after_separator = false;
    while i < args.len() {
        if after_separator {
            command_parts.push(args[i].clone());
            i += 1;
            continue;
        }
        match args[i].as_str() {
            "--" => after_separator = true,
            "--project" | "-p" => {
                match args.get(i + 1) {
                    Some(v) => project = v.clone(),
                    None => {
                        eprintln!("--project needs a folder.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--json" => json_mode = true,
            "--timeout" => {
                match args.get(i + 1).map(|s| parse_seconds(s)) {
                    Some(Ok(v)) => timeout = Some(v),
                    Some(Err(e)) => {
                        eprintln!("{e}");
                        return 2;
                    }
                    None => {
                        eprintln!("--timeout needs a value.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--wait" => {
                match parse_u64_flag(args.get(i + 1), "--wait") {
                    Ok(v) => wait = v,
                    Err(e) => {
                        eprintln!("{e}");
                        return 2;
                    }
                }
                i += 1;
            }
            other => {
                eprintln!("Unknown exec option before '--': {other}. Put the command after '--'.");
                return 2;
            }
        }
        i += 1;
    }
    if command_parts.is_empty() {
        eprintln!("Usage: anyos-build exec [--project DIR] [--json] -- <command...>");
        return 2;
    }
    let command = command_parts.join(" ");
    let mut sink = |line: &str| {
        if json_mode {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    };
    match exec_project(&project, &command, timeout, wait, &mut sink) {
        Ok(result) => {
            if json_mode {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&result).unwrap_or_default()
                );
            }
            if result.ok {
                0
            } else if result.exit_code > 0 && result.exit_code < 255 {
                result.exit_code
            } else {
                1
            }
        }
        Err(e) => {
            if json_mode {
                println!("{}", json!({"ok": false, "error": e}));
            } else {
                eprintln!("Error: {e}");
            }
            1
        }
    }
}

/// Entry point for the `anyos-build` binary. Returns the process exit code.
pub fn cli_main() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(first) = args.first() else {
        cli_help();
        return 0;
    };
    match first.as_str() {
        "help" | "--help" | "-h" => {
            cli_help();
            0
        }
        "version" | "--version" | "-V" => {
            println!("anyos-build {}", env!("CARGO_PKG_VERSION"));
            0
        }
        "env" => cli_env(&args[1..]),
        "build" => cli_build(&args[1..]),
        "exec" => cli_exec(&args[1..]),
        "connect" | "agents" => crate::agent_connect::cli_connect(&args[1..]),
        "install" => {
            let mut connect_args = args[1..].to_vec();
            connect_args.push("--install-only".into());
            crate::agent_connect::cli_connect(&connect_args)
        }
        "doctor" => crate::agent_connect::cli_doctor(&args[1..]),
        "mcp" => mcp_serve(),
        other => {
            eprintln!("Unknown command '{other}'. Run `anyos-build --help`.");
            2
        }
    }
}

// ---------------------------------------------------------------------------
// MCP server (stdio, newline-delimited JSON-RPC 2.0)
// ---------------------------------------------------------------------------

fn log_excerpt(result: &Value, max_lines: usize, max_chars: usize) -> String {
    let tail = result
        .get("log_tail")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let lines: Vec<&str> = tail.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    let mut text = lines[start..].join("\n");
    if text.chars().count() > max_chars {
        let skip = text.chars().count() - max_chars;
        text = text.chars().skip(skip).collect();
        text.insert_str(0, "...\n");
    }
    text
}

fn mcp_text(value: &Value, is_error: bool) -> Value {
    let text = if is_error {
        if let Some(result) = value.get("result") {
            let error = result
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            let mut out = format!("Failed: {error}");
            let excerpt = log_excerpt(result, 25, 1800);
            if !excerpt.is_empty() {
                out.push_str("\n\nLast output:\n");
                out.push_str(&excerpt);
            }
            if let Some(log) = result.get("log_path").and_then(|v| v.as_str()) {
                out.push_str(&format!("\n\nFull log: {log}"));
            }
            out
        } else {
            value
                .get("error")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| serde_json::to_string(value).unwrap_or_default())
        }
    } else if let Some(result) = value.get("result") {
        let ok = result.get("ok").and_then(|v| v.as_bool());
        if ok == Some(false) {
            let error = result
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            let mut out = format!("Build failed: {error}");
            let excerpt = log_excerpt(result, 25, 1800);
            if !excerpt.is_empty() {
                out.push_str("\n\nLast output:\n");
                out.push_str(&excerpt);
            }
            out
        } else if let Some(arts) = result.get("artifacts").and_then(|v| v.as_array()) {
            if result.get("recipe").and_then(|v| v.as_str()) == Some("exec") {
                let mut out = format!(
                    "Command exited with code {}.",
                    result
                        .get("exit_code")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                );
                let excerpt = log_excerpt(result, 20, 1800);
                if !excerpt.is_empty() {
                    out.push_str("\n\nOutput:\n");
                    out.push_str(&excerpt);
                }
                out
            } else {
                let mut lines = vec![format!(
                    "Build succeeded in {:.1}s; exit code {}; {} artifact(s).",
                    result
                        .get("duration_ms")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as f64
                        / 1000.0,
                    result
                        .get("exit_code")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0),
                    arts.len()
                )];
                for artifact in arts {
                    if let (Some(path), Some(bytes), Some(sha)) = (
                        artifact.get("path").and_then(|v| v.as_str()),
                        artifact.get("bytes").and_then(|v| v.as_u64()),
                        artifact.get("sha256").and_then(|v| v.as_str()),
                    ) {
                        lines.push(format!("- {path} ({}, sha256 {sha})", format_mb(bytes)));
                    }
                }
                let excerpt = log_excerpt(result, 8, 1200);
                if !excerpt.is_empty() {
                    lines.push(format!("Last output:\n{excerpt}"));
                }
                if let Some(log) = result.get("log_path").and_then(|v| v.as_str()) {
                    lines.push(format!("Log: {log}"));
                }
                lines.join("\n")
            }
        } else {
            serde_json::to_string_pretty(result).unwrap_or_default()
        }
    } else {
        serde_json::to_string_pretty(value).unwrap_or_default()
    };
    json!({
        "content": [{"type": "text", "text": text}],
        "structuredContent": value,
        "isError": is_error,
    })
}

fn mcp_tool_ok(value: Value) -> Value {
    json!({
        "content": [{"type": "text", "text": "Done."}],
        "structuredContent": value,
        "isError": false,
    })
}

fn mcp_tools() -> Value {
    json!([
        {
            "name": "anyos_env_status",
            "title": "AnyOS Build worker status",
            "description": "Check the AnyOS Linux build worker: whether the Workbench image and builder VM exist, whether it is running, resources, and whether a build is active.",
            "annotations": {
                "title": "AnyOS Build worker status",
                "readOnlyHint": true,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {"type": "object", "properties": {}, "additionalProperties": false}
        },
        {
            "name": "anyos_env_ensure",
            "title": "Start AnyOS Builder",
            "description": "Start the dedicated headless AnyOS Builder VM (creating it on first use). Downloads the Workbench image once on first use if the user has not installed it yet.",
            "annotations": {
                "title": "Start AnyOS Builder",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {"wait_seconds": {"type": "number", "description": "How long to wait for another build to finish (default 1800)."}},
                "additionalProperties": false
            }
        },
        {
            "name": "anyos_env_stop",
            "title": "Stop AnyOS Builder",
            "description": "Shut down the AnyOS Builder VM. Build caches and files inside it are kept.",
            "annotations": {
                "title": "Stop AnyOS Builder",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {"wait_seconds": {"type": "number", "description": "How long to wait for an active build to finish before stopping (default 60)."}},
                "additionalProperties": false
            }
        },
        {
            "name": "anyos_env_reset",
            "title": "Reset AnyOS Builder disk",
            "description": "Reset the AnyOS Builder VM to a clean copy-on-write overlay. Destructive: deletes all build caches, installed packages and files inside the builder, but not the Workbench image or the user's own machines. Only use when the build environment is broken.",
            "annotations": {
                "title": "Reset AnyOS Builder disk",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": true,
                "openWorldHint": false
            },
            "inputSchema": {
                "type": "object",
                "properties": {"wait_seconds": {"type": "number", "description": "How long to wait for an active build to finish before resetting (default 60)."}},
                "additionalProperties": false
            }
        },
        {
            "name": "anyos_build",
            "title": "Build a project in Linux",
            "description": "Build a local project inside AnyOS's Linux builder. Syncs source over SSH, installs packages declared by the recipe once, runs the build, and returns artifact paths and SHA-256 hashes. Supports auto-detected Rust, Node, Go and Python projects, and custom anyos.build.yaml recipes. Use this instead of GitHub Actions or a local Linux setup when the user wants Linux artifacts (ELF binaries, AppImage/deb with a recipe, wheels, etc.).",
            "annotations": {
                "title": "Build a project in Linux",
                "readOnlyHint": false,
                "destructiveHint": false,
                "idempotentHint": false,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": {"type": "string", "description": "Absolute (or server-cwd relative) path to the project folder."},
                    "recipe": {"type": "string", "description": "auto (default), rust, node, go, python, file, or a custom recipe name."},
                    "release": {"type": "boolean", "description": "Build optimized release artifacts for auto-detected recipes (default true)."},
                    "timeout_secs": {"type": "number", "description": "Build timeout in seconds (overrides the recipe, default 1800)."},
                    "wait_seconds": {"type": "number", "description": "How long to wait for another build to finish (default 1800)."}
                },
                "required": ["project_dir"],
                "additionalProperties": false
            }
        },
        {
            "name": "anyos_exec",
            "title": "Run a command in AnyOS Linux",
            "description": "Sync a local project into the AnyOS Linux builder and run a shell command in its workspace, returning exit code, output tail and log path. Use for tests, ad-hoc builds or inspecting the Linux environment. The command runs inside the isolated builder VM, not on Windows.",
            "annotations": {
                "title": "Run a command in AnyOS Linux",
                "readOnlyHint": false,
                "destructiveHint": true,
                "idempotentHint": false,
                "openWorldHint": true
            },
            "inputSchema": {
                "type": "object",
                "properties": {
                    "project_dir": {"type": "string", "description": "Absolute (or server-cwd relative) path to the project folder."},
                    "command": {"type": "string", "description": "Shell command to run in the synced project workspace inside Linux."},
                    "timeout_secs": {"type": "number", "description": "Command timeout in seconds (default 900)."},
                    "wait_seconds": {"type": "number", "description": "How long to wait for another build to finish (default 1800)."}
                },
                "required": ["project_dir", "command"],
                "additionalProperties": false
            }
        }
    ])
}

fn mcp_tool_call(name: &str, args: &Value) -> Result<Value, String> {
    let no_log = |_line: &str| {};
    match name {
        "anyos_env_status" => Ok(mcp_tool_ok(
            serde_json::to_value(status()).unwrap_or_default(),
        )),
        "anyos_env_ensure" => {
            let wait = args
                .get("wait_seconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(BUILD_WAIT_SECS);
            let mut sink = no_log;
            match env_ensure(wait, &mut sink) {
                Ok(st) => Ok(mcp_tool_ok(serde_json::to_value(st).unwrap_or_default())),
                Err(e) => Ok(mcp_text(&json!({"error": e}), true)),
            }
        }
        "anyos_env_stop" => {
            let wait = args
                .get("wait_seconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(60);
            let mut sink = no_log;
            match env_stop(wait, &mut sink) {
                Ok(st) => Ok(mcp_tool_ok(serde_json::to_value(st).unwrap_or_default())),
                Err(e) => Ok(mcp_text(&json!({"error": e}), true)),
            }
        }
        "anyos_env_reset" => {
            let wait = args
                .get("wait_seconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(60);
            let mut sink = no_log;
            match env_reset(wait, &mut sink) {
                Ok(st) => Ok(mcp_tool_ok(serde_json::to_value(st).unwrap_or_default())),
                Err(e) => Ok(mcp_text(&json!({"error": e}), true)),
            }
        }
        "anyos_build" => {
            let project = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or("anyos_build needs project_dir.")?;
            let recipe = args.get("recipe").and_then(|v| v.as_str());
            let release = args
                .get("release")
                .and_then(|v| v.as_bool())
                .unwrap_or(true);
            let timeout = args.get("timeout_secs").and_then(|v| v.as_u64());
            let wait = args
                .get("wait_seconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(BUILD_WAIT_SECS);
            let mut sink = no_log;
            match build_project(project, recipe, release, timeout, wait, &mut sink) {
                Ok(result) => {
                    let is_error = !result.ok;
                    Ok(mcp_text(&json!({"result": result}), is_error))
                }
                Err(e) => Ok(mcp_text(&json!({"error": e}), true)),
            }
        }
        "anyos_exec" => {
            let project = args
                .get("project_dir")
                .and_then(|v| v.as_str())
                .ok_or("anyos_exec needs project_dir.")?;
            let command = args
                .get("command")
                .and_then(|v| v.as_str())
                .ok_or("anyos_exec needs command.")?;
            let timeout = args.get("timeout_secs").and_then(|v| v.as_u64());
            let wait = args
                .get("wait_seconds")
                .and_then(|v| v.as_u64())
                .unwrap_or(BUILD_WAIT_SECS);
            let mut sink = no_log;
            match exec_project(project, command, timeout, wait, &mut sink) {
                Ok(result) => {
                    let is_error = !result.ok;
                    Ok(mcp_text(&json!({"result": result}), is_error))
                }
                Err(e) => Ok(mcp_text(&json!({"error": e}), true)),
            }
        }
        other => Err(format!("Unknown tool '{other}'.")),
    }
}

fn mcp_serve() -> i32 {
    use std::io::{BufRead as _, Write as _};
    let stdin = std::io::stdin();
    let stdout = std::sync::Mutex::new(std::io::stdout());
    let mut reader = BufReader::new(stdin.lock());
    let mut line = String::new();
    loop {
        line.clear();
        match reader.read_line(&mut line) {
            Ok(0) => break,
            Ok(_) => {}
            Err(_) => break,
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let request: Value = match serde_json::from_str(trimmed) {
            Ok(value) => value,
            Err(e) => {
                let resp = json!({
                    "jsonrpc": "2.0",
                    "id": Value::Null,
                    "error": {"code": -32700, "message": format!("Parse error: {e}")}
                });
                if let Ok(mut out) = stdout.lock() {
                    let _ = writeln!(out, "{resp}");
                    let _ = out.flush();
                }
                continue;
            }
        };
        let id = request.get("id").cloned();
        let method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
        // Notifications (no id) such as notifications/initialized need no reply.
        let Some(id) = id else {
            continue;
        };
        let outcome: Result<Value, (i32, String)> = match method {
            "initialize" => {
                let requested = request
                    .pointer("/params/protocolVersion")
                    .and_then(|v| v.as_str())
                    .unwrap_or("2025-06-18");
                // Negotiate to a version this server implements; never echo an
                // unknown future version back as if it were supported.
                let version = match requested {
                    "2025-06-18" | "2025-03-26" | "2024-11-05" => requested,
                    _ => "2025-06-18",
                };
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {"listChanged": false}},
                    "serverInfo": {
                        "name": "anyos-build",
                        "title": "AnyOS Build",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "instructions": "Use anyos_build to build Rust, Node, Go or Python projects (or anyos.build.yaml recipes) inside the user's local AnyOS Linux builder instead of GitHub Actions or a separate Linux setup. It returns artifact paths, SHA-256 hashes, exit code and the last output. If a build fails, read error and log_tail, fix the project, and call anyos_build again; caches and installed packages stay warm in the builder. Use anyos_exec for tests or ad-hoc commands inside the isolated Linux builder, anyos_env_status to inspect it, anyos_env_ensure to start it, and anyos_env_reset only when the build environment is broken (destructive: clears build caches inside the builder only). Artifacts are copied to <project>/dist/linux."
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": mcp_tools()})),
            "tools/call" => {
                let name = request
                    .pointer("/params/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let args = request
                    .pointer("/params/arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                match mcp_tool_call(name, &args) {
                    Ok(result) => Ok(result),
                    Err(e) => Err((-32602, e)),
                }
            }
            other => Err((-32601, format!("Method not found: {other}"))),
        };
        let response = match outcome {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => {
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
            }
        };
        if let Ok(mut out) = stdout.lock() {
            if writeln!(out, "{response}").is_err() || out.flush().is_err() {
                break;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_recipe() -> Recipe {
        Recipe {
            version: Some(1),
            name: Some("sample".into()),
            description: None,
            target: Some("linux-x86_64".into()),
            packages: vec!["build-essential".into(), "g++".into()],
            steps: vec!["make -j2".into()],
            artifacts: vec!["build/app".into(), "dist/*.AppImage".into()],
            env: BTreeMap::new(),
            timeout_secs: Some(600),
        }
    }

    #[test]
    fn recipe_validation_accepts_normal_recipes() {
        let mut recipe = sample_recipe();
        assert!(validate_recipe(&mut recipe).is_ok());
    }

    #[test]
    fn recipe_validation_rejects_shell_metacharacters() {
        let mut pkg = sample_recipe();
        pkg.packages = vec!["cargo; rm -rf /".into()];
        assert!(validate_recipe(&mut pkg).is_err());

        let mut artifact = sample_recipe();
        artifact.artifacts = vec!["../secret.txt".into()];
        assert!(validate_recipe(&mut artifact).is_err());

        let mut absolute = sample_recipe();
        absolute.artifacts = vec!["/etc/passwd".into()];
        assert!(validate_recipe(&mut absolute).is_err());

        let mut space = sample_recipe();
        space.artifacts = vec!["dist/*.AppImage; whoami".into()];
        assert!(validate_recipe(&mut space).is_err());
    }

    #[test]
    fn recipe_validation_checks_env_names_and_timeout() {
        let mut env = sample_recipe();
        env.env.insert("BAD-NAME".into(), "1".into());
        assert!(validate_recipe(&mut env).is_err());

        let mut timeout = sample_recipe();
        timeout.timeout_secs = Some(1);
        assert!(validate_recipe(&mut timeout).is_err());
    }

    #[test]
    fn steps_script_exports_env_and_quotes_values() {
        let mut recipe = sample_recipe();
        recipe.env.insert("GREETING".into(), "hello 'world'".into());
        recipe.steps = vec!["gcc -o app \"a b.c\" && ./app".into()];
        let script = steps_script("demo-1234", &recipe, true);
        assert!(script.contains("export GREETING='hello '\\''world'\\'''"));
        assert!(script.contains("export ANYOS_RELEASE=1"));
        assert!(script.contains("gcc -o app \"a b.c\" && ./app"));
        assert!(script.contains(r#"echo "==> [1/1] gcc -o app \"a b.c\" && ./app""#));
        assert!(script.contains("cd \"$BASE/work\""));
    }

    #[test]
    fn artifacts_stay_relative_and_cannot_escape_the_workdir() {
        assert!(valid_artifact_pattern("target/release/app"));
        assert!(valid_artifact_pattern("dist/**/*.AppImage"));
        assert!(valid_artifact_pattern("target/release/*.so"));
        assert!(!valid_artifact_pattern("../outside"));
        assert!(!valid_artifact_pattern("/abs/path"));
        assert!(!valid_artifact_pattern("dist/a b.AppImage"));
        assert!(!valid_artifact_pattern("dist/*;rm"));
    }

    #[test]
    fn project_keys_are_stable_and_distinct() {
        let a = project_key(Path::new(r"D:\work\my app"));
        let a2 = project_key(Path::new(r"D:\work\my app"));
        let b = project_key(Path::new(r"D:\work\other app"));
        assert_eq!(a, a2);
        assert_ne!(a, b);
        assert!(a.starts_with("my-app-"));
        assert!(!a.contains(' '));
    }

    #[test]
    fn byte_formatting_is_readable_for_small_artifacts() {
        assert_eq!(format_mb(512), "512 B");
        assert_eq!(format_mb(1536), "1.5 KB");
        assert_eq!(format_mb(2 * 1024 * 1024), "2.0 MB");
    }

    #[test]
    fn yaml_recipe_accepts_version_1_and_rejects_typos_or_newer_versions() {
        let mut ok: Recipe =
            serde_saphyr::from_str("version: 1\nsteps:\n  - echo hi\nartifacts:\n  - out\n")
                .unwrap();
        assert!(validate_recipe(&mut ok).is_ok());

        // A misspelled field must fail loudly instead of silently producing
        // a build with no artifacts.
        assert!(serde_saphyr::from_str::<Recipe>("steps: [echo hi]\nartifact: [out]\n").is_err());

        let mut wrong = sample_recipe();
        wrong.version = Some(2);
        assert!(validate_recipe(&mut wrong).is_err());
    }
}
