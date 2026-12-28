use serde::Serialize;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

#[derive(Serialize, Clone, Default)]
pub struct QemuStatus {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub whpx: bool,
    pub accelerators: Vec<String>,
    pub qemu_img: Option<String>,
    /// Where the engine came from: installed by AnyOS setup, shipped as a
    /// resource, or found on this PC (development fallback).
    pub source: Option<String>,
}

/// Where Tauri unpacked app resources, set once at startup. Portable host
/// helpers (OpenSSH) and development resource overrides live here.
static RESOURCE_DIR: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn set_resource_dir(dir: Option<PathBuf>) {
    let _ = RESOURCE_DIR.set(dir);
}

fn push_unique(dirs: &mut Vec<PathBuf>, dir: PathBuf) {
    if !dirs.iter().any(|d| d == &dir) {
        dirs.push(dir);
    }
}

const QEMU_NAMES: [&str; 2] = ["qemu-system-x86_64.exe", "qemu-system-x86_64"];
const QEMU_IMG_NAMES: [&str; 2] = ["qemu-img.exe", "qemu-img"];

fn find_in(dir: &Path) -> Option<PathBuf> {
    QEMU_NAMES
        .iter()
        .map(|name| dir.join(name))
        .find(|p| p.is_file())
}

/// Every folder that might hold qemu-system-x86_64.exe, most specific first:
/// a copy bundled with AnyOS, then the usual Windows install locations.
fn qemu_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    // 1. The self-contained runtime downloaded by the app's setup flow.
    push_unique(&mut dirs, crate::store::runtime_dir());
    // 2. Resources shipped with the app (development builds and future packs).
    if let Some(dir) = RESOURCE_DIR.get().and_then(|d| d.clone()) {
        push_unique(&mut dirs, dir.join("qemu"));
        push_unique(&mut dirs, dir.join("resources").join("qemu"));
        push_unique(&mut dirs, dir.clone());
    }
    // 3. Portable builds and an engine folder dropped next to the exe.
    if let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        push_unique(&mut dirs, root.join("qemu"));
        push_unique(&mut dirs, root.join("resources").join("qemu"));
    }
    // 4. Development fallbacks. Shipping builds never install into these.
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Ok(base) = std::env::var(var) {
            push_unique(&mut dirs, PathBuf::from(base).join("qemu"));
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        push_unique(
            &mut dirs,
            PathBuf::from(&local).join("Programs").join("qemu"),
        );
    }
    dirs
}

/// True when this path lives inside the copy bundled with the app.
fn is_bundled(path: &Path) -> bool {
    let mut roots: Vec<PathBuf> = vec![crate::store::runtime_dir(), crate::store::data_dir()];
    if let Some(dir) = RESOURCE_DIR.get().and_then(|d| d.clone()) {
        roots.push(dir);
    }
    if let Some(root) = std::env::current_exe()
        .ok()
        .and_then(|e| e.parent().map(Path::to_path_buf))
    {
        roots.push(root);
    }
    roots.iter().any(|root| path.starts_with(root))
}

/// Locate a helper executable without assuming the user installed anything.
/// Release builds place portable OpenSSH/bsdtar in `resources/bin`; development
/// builds fall back to PATH (Windows 10 1809+ ships OpenSSH and tar).
pub fn host_tool_available(name: &str) -> bool {
    let resolved = host_tool(name);
    if resolved.is_file() {
        return true;
    }
    if resolved.components().count() == 1 {
        if let Ok(path) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path) {
                if dir.join(format!("{name}.exe")).is_file() || dir.join(name).is_file() {
                    return true;
                }
            }
        }
    }
    false
}

pub fn host_tool(name: &str) -> PathBuf {
    let exe = format!("{name}.exe");
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(dir) = RESOURCE_DIR.get().and_then(|d| d.clone()) {
        roots.push(dir.join("bin"));
        roots.push(dir.join("resources").join("bin"));
        roots.push(dir);
    }
    if let Ok(root) = std::env::current_exe() {
        if let Some(parent) = root.parent() {
            roots.push(parent.join("bin"));
            roots.push(parent.join("resources").join("bin"));
        }
    }
    for root in roots {
        let candidate = root.join(&exe);
        if candidate.is_file() {
            return candidate;
        }
    }
    PathBuf::from(exe)
}

pub fn hidden_command(program: &PathBuf) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // BELOW_NORMAL_PRIORITY_CLASS for the helpers (qemu-img, ssh), which
        // never matter for frame rate.
        cmd.creation_flags(0x0800_0000 | 0x0000_4000); // CREATE_NO_WINDOW | BELOW_NORMAL
    }
    cmd
}

/// Run the emulator itself a notch above normal. Rendering and compilation
/// inside the machine are the only things on this PC that benefit from beating
/// Explorer's background work to the scheduler; a full HIGH_PRIORITY would
/// starve the UI thread of the app that displays it.
#[cfg(target_os = "windows")]
pub fn raise_priority(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    extern "system" {
        fn SetPriorityClass(handle: *mut core::ffi::c_void, class: u32) -> i32;
    }
    const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x0000_8000;
    let handle = child.as_raw_handle();
    unsafe {
        SetPriorityClass(handle, ABOVE_NORMAL_PRIORITY_CLASS);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn raise_priority(_child: &std::process::Child) {}

/// Windows priority classes the power watcher can apply to a running engine
/// process. Normal is left out on purpose: AnyOS always keeps machines a
/// notch above or below "normal" so the intent is visible in Task Manager.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriorityClass {
    BelowNormal,
    AboveNormal,
}

impl PriorityClass {
    pub fn as_u32(self) -> u32 {
        match self {
            PriorityClass::BelowNormal => 0x0000_4000,
            PriorityClass::AboveNormal => 0x0000_8000,
        }
    }
}

/// Change a running process's scheduling priority by PID. Returns true when
/// Windows accepted the change.
#[cfg(target_os = "windows")]
pub fn set_process_priority(pid: u32, class: PriorityClass) -> bool {
    if pid == 0 {
        return false;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn SetPriorityClass(handle: *mut core::ffi::c_void, class: u32) -> i32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_SET_INFORMATION: u32 = 0x0200;
    let handle = unsafe { OpenProcess(PROCESS_SET_INFORMATION, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let ok = unsafe { SetPriorityClass(handle, class.as_u32()) } != 0;
    unsafe { CloseHandle(handle) };
    ok
}

#[cfg(not(target_os = "windows"))]
pub fn set_process_priority(_pid: u32, _class: PriorityClass) -> bool {
    false
}

/// Read a running process's priority class, for the watcher's diffing and for
/// verification. Only the two classes AnyOS applies are mapped.
#[cfg(target_os = "windows")]
pub fn process_priority(pid: u32) -> Option<PriorityClass> {
    if pid == 0 {
        return None;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> *mut core::ffi::c_void;
        fn GetPriorityClass(handle: *mut core::ffi::c_void) -> u32;
        fn CloseHandle(handle: *mut core::ffi::c_void) -> i32;
    }
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    let value = unsafe { GetPriorityClass(handle) };
    unsafe { CloseHandle(handle) };
    match value {
        0x0000_4000 => Some(PriorityClass::BelowNormal),
        0x0000_8000 => Some(PriorityClass::AboveNormal),
        _ => None,
    }
}

#[cfg(not(target_os = "windows"))]
pub fn process_priority(_pid: u32) -> Option<PriorityClass> {
    None
}

/// Is the AnyOS window the foreground window right now? Used for automatic
/// idle suspend: when another app (or a locked screen) owns the foreground,
/// the person is "away". Unknown or non-Windows hosts count as present so
/// machines are never suspended on a guess.
#[cfg(target_os = "windows")]
pub fn foreground_is_self() -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> *mut core::ffi::c_void;
        fn GetWindowThreadProcessId(window: *mut core::ffi::c_void, pid: *mut u32) -> u32;
        fn IsIconic(window: *mut core::ffi::c_void) -> i32;
        fn IsWindowVisible(window: *mut core::ffi::c_void) -> i32;
    }
    let hwnd = unsafe { GetForegroundWindow() };
    if hwnd.is_null() {
        return false;
    }
    // Windows keeps a minimised window as the "foreground" window, so a
    // minimised AnyOS still reports itself here. A minimised (or invisible)
    // window means the person is away.
    if unsafe { IsIconic(hwnd) } != 0 || unsafe { IsWindowVisible(hwnd) } == 0 {
        return false;
    }
    let mut pid: u32 = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
    pid == std::process::id()
}

#[cfg(not(target_os = "windows"))]
pub fn foreground_is_self() -> bool {
    true
}

/// Host shape, so the create dialog can offer presets that actually fit
/// instead of letting someone pick 12 GB on an 8 GB laptop.
#[derive(Serialize, Clone, Default)]
pub struct HostCapacity {
    pub cpus: u32,
    pub memory_mb: u64,
    /// Free space on the drive that holds AnyOS's machine data.
    pub disk_free_mb: u64,
}

#[cfg(target_os = "windows")]
fn total_memory_mb() -> u64 {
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
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }
    let mut status = MemoryStatusEx {
        length: std::mem::size_of::<MemoryStatusEx>() as u32,
        ..Default::default()
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    if ok == 0 {
        8192
    } else {
        status.total_phys / (1024 * 1024)
    }
}

#[cfg(not(target_os = "windows"))]
fn total_memory_mb() -> u64 {
    8192
}

/// Free space, in megabytes, on the drive that holds `path`.
#[cfg(target_os = "windows")]
pub fn disk_free_mb(path: &Path) -> u64 {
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
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, &mut total_free) };
    if ok == 0 {
        0
    } else {
        free / (1024 * 1024)
    }
}

#[cfg(not(target_os = "windows"))]
pub fn disk_free_mb(_path: &Path) -> u64 {
    0
}

#[tauri::command]
pub fn host_capacity() -> HostCapacity {
    // The data folder may not exist on a first run; ask about it anyway so the
    // number reflects the drive the machines will actually live on.
    let data_dir = crate::store::data_dir();
    let _ = std::fs::create_dir_all(&data_dir);
    HostCapacity {
        cpus: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4),
        memory_mb: total_memory_mb(),
        disk_free_mb: disk_free_mb(&data_dir),
    }
}

/// A sensible default machine shape for this PC: leave plenty of RAM and cores
/// for Windows and the app, but do not starve the Linux desktop at the old
/// 4 GB / 4 vCPU / 20 GB defaults on a modern computer.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct RecommendedResources {
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
}

/// Resources that fit a performance mode on this PC. Disk is not changed by
/// the mode (the Tune dialog keeps whatever size the machine already has).
///   low      - lightest footprint for small or busy PCs (up to 2 vCPU, 2-4 GB)
///   balanced - the host-aware recommendation
///   high     - more cores and memory for compiling, CAD and software rendering
pub fn perf_preset_for(mode: &str, cap: &HostCapacity) -> RecommendedResources {
    let mode = crate::store::normalized_perf_mode(mode);
    let host_gb = (cap.memory_mb / 1024) as u32;
    let host_cpus = cap.cpus.max(1);
    let (cpus, memory_gb) = match mode {
        "low" => (
            (host_cpus / 4).clamp(1, 2).min(host_cpus),
            ((host_gb / 8).clamp(2, 4)).min(host_gb.saturating_sub(2).max(2)),
        ),
        "high" => (
            host_cpus.saturating_sub(2).clamp(2, 8).min(host_cpus),
            ((host_gb * 2) / 5).clamp(4, 12),
        ),
        _ => {
            let r = recommended_resources_for(cap);
            return RecommendedResources {
                disk_gb: r.disk_gb,
                ..r
            };
        }
    };
    let memory_mb = (memory_gb * 1024)
        .min(cap.memory_mb.saturating_sub(2048) as u32)
        .max(1024);
    RecommendedResources {
        memory_mb,
        cpus,
        disk_gb: recommended_resources_for(cap).disk_gb,
    }
}

/// The resources that fit a performance mode on this PC.
#[tauri::command]
pub fn perf_preset(mode: String) -> RecommendedResources {
    perf_preset_for(&mode, &host_capacity())
}

pub fn recommended_resources_for(cap: &HostCapacity) -> RecommendedResources {
    let host_gb = (cap.memory_mb / 1024) as u32;
    let memory_gb = ((host_gb * 3) / 10).clamp(2, 8);
    let cpus = (cap.cpus / 2).clamp(2, 8).min(cap.cpus.max(1));
    RecommendedResources {
        memory_mb: memory_gb * 1024,
        cpus,
        disk_gb: 64,
    }
}

#[tauri::command]
pub fn recommended_resources() -> RecommendedResources {
    recommended_resources_for(&host_capacity())
}

pub fn find_qemu() -> Option<PathBuf> {
    // An explicit override always wins: a dev testing a new build should not
    // have to wonder which copy the app picked.
    if let Ok(value) = std::env::var("ANYOS_QEMU") {
        let p = PathBuf::from(value);
        if p.is_dir() {
            if let Some(qemu) = find_in(&p) {
                return Some(qemu);
            }
        } else if p.is_file() {
            return Some(p);
        }
    }

    for dir in qemu_dirs() {
        if let Some(p) = find_in(&dir) {
            return Some(p);
        }
    }

    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            if let Some(p) = find_in(&dir) {
                return Some(p);
            }
        }
    }
    None
}

pub fn find_qemu_img() -> Option<PathBuf> {
    if let Some(qemu) = find_qemu() {
        if let Some(dir) = qemu.parent() {
            for name in QEMU_IMG_NAMES {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in QEMU_IMG_NAMES {
                let p = dir.join(name);
                if p.is_file() {
                    return Some(p);
                }
            }
        }
    }
    None
}

pub fn detect() -> QemuStatus {
    let Some(path) = find_qemu() else {
        return QemuStatus::default();
    };
    let version = hidden_command(&path)
        .arg("--version")
        .output()
        .ok()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("")
                .to_string()
        });

    let accelerators: Vec<String> = hidden_command(&path)
        .args(["-accel", "help"])
        .output()
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty() && !l.starts_with("Accelerators"))
                .collect()
        })
        .unwrap_or_default();

    let whpx = accelerators.iter().any(|a| a == "whpx");

    QemuStatus {
        found: true,
        source: Some(
            if path.starts_with(crate::store::runtime_dir()) {
                "Installed by AnyOS setup"
            } else if is_bundled(&path) {
                "Shipped with AnyOS"
            } else {
                "Found on this PC"
            }
            .to_string(),
        ),
        path: Some(path.display().to_string()),
        version,
        whpx,
        accelerators,
        qemu_img: find_qemu_img().map(|p| p.display().to_string()),
    }
}

/// Open a folder or a link with the system handler.
///
/// The opener plugin needs a path scope declared per capability, and getting
/// that wrong is exactly the "not allowed to open path" error people hit. This
/// is one command with a clear contract: it opens what the app itself points
/// at, nothing from the web.
#[tauri::command]
pub fn open_target(target: String) -> Result<(), String> {
    let target = target.trim();
    if target.is_empty() {
        return Err("Nothing to open".into());
    }
    // Only web links, Windows' own optional-features page, and folders the app
    // owns. A compromised webview must not be able to launch arbitrary files.
    let allowed = if target.starts_with("https://") || target.starts_with("http://") {
        reqwest::Url::parse(target)
            .map(|u| {
                matches!(u.scheme(), "http" | "https") && !u.host_str().unwrap_or("").is_empty()
            })
            .unwrap_or(false)
    } else if target.eq_ignore_ascii_case("optionalfeatures.exe") {
        true
    } else {
        let path = Path::new(target);
        let resolved = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut roots = vec![crate::store::data_dir()];
        if let Ok(settings) = std::fs::read_to_string(crate::settings::settings_path()) {
            if let Ok(s) = serde_json::from_str::<crate::settings::Settings>(&settings) {
                roots.push(s.share_root());
            }
        }
        roots.iter().any(|root| {
            let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
            resolved.starts_with(root)
        })
    };
    if !allowed {
        return Err("That location is not something AnyOS opens.".into());
    }
    open::that(target).map_err(|e| format!("Could not open {target}: {e}"))
}

#[tauri::command]
pub fn qemu_status() -> QemuStatus {
    detect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_keeps_the_last_lines() {
        assert_eq!(tail("one\r\ntwo\n\nthree\nfour", 2), "three\nfour");
    }

    #[test]
    fn tail_of_empty_output_is_empty() {
        assert_eq!(tail("", 5), "");
    }

    #[test]
    fn recommended_resources_scale_with_the_host_but_stay_bounded() {
        let big = recommended_resources_for(&HostCapacity {
            cpus: 32,
            memory_mb: 32 * 1024,
            disk_free_mb: 0,
        });
        assert_eq!(big.memory_mb, 8192);
        assert_eq!(big.cpus, 8);
        assert_eq!(big.disk_gb, 64);

        let small = recommended_resources_for(&HostCapacity {
            cpus: 4,
            memory_mb: 8 * 1024,
            disk_free_mb: 0,
        });
        assert_eq!(small.memory_mb, 2048);
        assert_eq!(small.cpus, 2);

        let tiny = recommended_resources_for(&HostCapacity {
            cpus: 1,
            memory_mb: 1024,
            disk_free_mb: 0,
        });
        assert!(tiny.cpus >= 1);
        assert!(tiny.memory_mb >= 2048);
    }

    #[test]
    fn perf_presets_scale_with_mode_and_host() {
        let big = HostCapacity {
            cpus: 32,
            memory_mb: 32 * 1024,
            disk_free_mb: 0,
        };
        let low = perf_preset_for("low", &big);
        assert_eq!(low.cpus, 2);
        assert_eq!(low.memory_mb, 4096);
        let balanced = perf_preset_for("balanced", &big);
        assert_eq!(balanced.cpus, 8);
        assert_eq!(balanced.memory_mb, 8192);
        let high = perf_preset_for("high", &big);
        assert_eq!(high.cpus, 8);
        assert_eq!(high.memory_mb, 12288);
        // Unknown spellings fall back to balanced.
        assert_eq!(perf_preset_for("TURBO", &big), balanced);

        let small = HostCapacity {
            cpus: 4,
            memory_mb: 8 * 1024,
            disk_free_mb: 0,
        };
        let low_small = perf_preset_for("low", &small);
        assert_eq!(low_small.cpus, 1);
        assert_eq!(low_small.memory_mb, 2048);
        let high_small = perf_preset_for("high", &small);
        assert_eq!(high_small.cpus, 2);
        assert!(high_small.memory_mb <= 6 * 1024);
    }

    #[test]
    fn qemu_dirs_has_no_duplicates() {
        let dirs = qemu_dirs();
        assert!(!dirs.is_empty());
        let mut unique = dirs.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), dirs.len());
    }
}

/// Last meaningful lines of installer output, for an error a person can read.
#[cfg(test)]
fn tail(text: &str, lines: usize) -> String {
    let normalized = text.replace('\r', "\n");
    let all: Vec<&str> = normalized
        .lines()
        .map(|l| l.trim())
        .filter(|l| !l.is_empty())
        .collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

/// Win32 window plumbing for the GL presenter.
///
/// The guest can render with virgl and show its screen in a native QEMU window,
/// which is roughly twice as fast as the VNC path. That window is made a child
/// of the AnyOS window so it looks like part of the app.
#[cfg(target_os = "windows")]
mod win32 {
    pub type Hwnd = *mut core::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        pub fn EnumWindows(cb: extern "system" fn(Hwnd, isize) -> i32, l: isize) -> i32;
        pub fn GetWindowTextW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
        pub fn GetClassNameW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
        pub fn SetLastError(err: u32);
        pub fn GetLastError() -> u32;
        pub fn MoveWindow(h: Hwnd, x: i32, y: i32, w: i32, hh: i32, repaint: i32) -> i32;
        pub fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        pub fn GetWindowLongW(h: Hwnd, index: i32) -> i32;
        pub fn SetWindowLongW(h: Hwnd, index: i32, value: i32) -> i32;
        pub fn SetWindowLongPtrW(h: Hwnd, index: i32, value: Hwnd) -> Hwnd;
        pub fn IsWindowVisible(h: Hwnd) -> i32;
    }

    pub const GWL_STYLE: i32 = -16;
    pub const GWL_EXSTYLE: i32 = -20;
    pub const GWLP_HWNDPARENT: i32 = -8;
    pub const WS_CHILD: i32 = 0x4000_0000;
    pub const WS_POPUP: i32 = 0x8000_0000u32 as i32;
    pub const WS_CAPTION: i32 = 0x00C0_0000;
    pub const WS_THICKFRAME: i32 = 0x0004_0000;
    pub const WS_SYSMENU: i32 = 0x0008_0000;
    pub const WS_MINIMIZEBOX: i32 = 0x0002_0000;
    pub const WS_MAXIMIZEBOX: i32 = 0x0001_0000;
    pub const WS_EX_TOOLWINDOW: i32 = 0x0000_0080;
    pub const SW_HIDE: i32 = 0;
    pub const SW_SHOW: i32 = 5;

    static mut FOUND: isize = 0;
    static mut EXACT_HIDDEN: isize = 0;
    static mut FOUND_FALLBACK: isize = 0;
    static mut ANY_FALLBACK: isize = 0;
    static mut NEEDLE: *const u8 = std::ptr::null();
    static mut NEEDLE_LEN: usize = 0;

    extern "system" fn visit(h: Hwnd, _l: isize) -> i32 {
        let mut class = [0u16; 128];
        let mut title = [0u16; 256];
        let (class_len, title_len) = unsafe {
            (
                GetClassNameW(h, class.as_mut_ptr(), 128),
                GetWindowTextW(h, title.as_mut_ptr(), 256),
            )
        };
        let class = String::from_utf16_lossy(&class[..class_len.max(0) as usize]);
        let title = String::from_utf16_lossy(&title[..title_len.max(0) as usize]);
        if class == "SDL_app" {
            let needle = unsafe { std::slice::from_raw_parts(NEEDLE, NEEDLE_LEN) };
            let needle = String::from_utf8_lossy(needle);
            if title.contains(needle.as_ref()) {
                // SDL creates more than one window whose title contains the
                // machine name. "QEMU (<name>-0)" is the primary graphical
                // display (the guest desktop); "-1" and other windows are text
                // consoles or helpers. ALWAYS prefer "-0" — even while it is
                // hidden (AnyOS hides it under modals and re-attaches it later).
                // Picking a visible "-1" in that window of time embedded the
                // wrong window and left the real desktop hidden, which looked
                // like a black or frozen Hardware 3D screen.
                let exact = title == format!("QEMU ({needle}-0)");
                let visible = unsafe { IsWindowVisible(h) } != 0;
                if exact {
                    if visible && unsafe { FOUND == 0 } {
                        unsafe { FOUND = h as isize };
                        return 0;
                    }
                    if unsafe { EXACT_HIDDEN == 0 } {
                        unsafe { EXACT_HIDDEN = h as isize };
                    }
                } else if visible && unsafe { FOUND_FALLBACK == 0 } {
                    unsafe { FOUND_FALLBACK = h as isize };
                } else if unsafe { ANY_FALLBACK == 0 } {
                    unsafe { ANY_FALLBACK = h as isize };
                }
            }
        }
        1
    }

    /// The SDL window for this machine's desktop: the exact `<name>-0` window
    /// whenever it exists (hidden or not), otherwise the best remaining match.
    pub fn find(name: &str) -> Option<Hwnd> {
        unsafe {
            NEEDLE = name.as_ptr();
            NEEDLE_LEN = name.len();
            FOUND = 0;
            EXACT_HIDDEN = 0;
            FOUND_FALLBACK = 0;
            ANY_FALLBACK = 0;
            EnumWindows(visit, 0);
            let chosen = if FOUND != 0 {
                FOUND
            } else if EXACT_HIDDEN != 0 {
                EXACT_HIDDEN
            } else if FOUND_FALLBACK != 0 {
                FOUND_FALLBACK
            } else {
                ANY_FALLBACK
            };
            if chosen == 0 {
                None
            } else {
                Some(chosen as Hwnd)
            }
        }
    }

    /// Hide every non-desktop SDL helper window whose title contains this
    /// machine name (for example the "-1" text console QEMU opens beside the
    /// real display with SDL), so only the embedded desktop stays visible.
    pub fn hide_helper_windows(name: &str) {
        static mut NEEDLE16: *const u16 = std::ptr::null();
        static mut NEEDLE16_LEN: usize = 0;
        extern "system" fn collect(h: Hwnd, l: isize) -> i32 {
            let list = unsafe { &mut *(l as *mut Vec<isize>) };
            let mut class = [0u16; 128];
            let mut title = [0u16; 256];
            let (class_len, title_len) = unsafe {
                (
                    GetClassNameW(h, class.as_mut_ptr(), 128),
                    GetWindowTextW(h, title.as_mut_ptr(), 256),
                )
            };
            let class = String::from_utf16_lossy(&class[..class_len.max(0) as usize]);
            let title = String::from_utf16_lossy(&title[..title_len.max(0) as usize]);
            let needle = unsafe {
                String::from_utf16_lossy(std::slice::from_raw_parts(NEEDLE16, NEEDLE16_LEN))
            };
            if class == "SDL_app"
                && title.contains(needle.as_str())
                && title != format!("QEMU ({needle}-0)")
            {
                list.push(h as isize);
            }
            1
        }
        let needle_wide: Vec<u16> = name.encode_utf16().collect();
        unsafe {
            NEEDLE16 = needle_wide.as_ptr();
            NEEDLE16_LEN = needle_wide.len();
            let mut targets: Vec<isize> = Vec::new();
            EnumWindows(collect, &mut targets as *mut Vec<isize> as isize);
            for h in targets {
                ShowWindow(h as Hwnd, SW_HIDE);
            }
        }
    }

    /// Position the guest window over the app as an owned, borderless window.
    ///
    /// It is deliberately NOT a child: D3D stops presenting when the window
    /// becomes one. An owned top-level window stays above the app, follows it
    /// when minimized, and keeps presenting.
    pub fn embed(child: Hwnd, host: Hwnd, x: i32, y: i32, w: i32, h: i32) -> Result<(), String> {
        unsafe {
            let ex = GetWindowLongW(child, GWL_EXSTYLE);
            SetWindowLongW(child, GWL_EXSTYLE, ex | WS_EX_TOOLWINDOW);
            let style = GetWindowLongW(child, GWL_STYLE);
            let borderless = (style
                & !(WS_CAPTION
                    | WS_THICKFRAME
                    | WS_SYSMENU
                    | WS_MINIMIZEBOX
                    | WS_MAXIMIZEBOX
                    | WS_CHILD))
                | WS_POPUP;
            SetWindowLongW(child, GWL_STYLE, borderless);
            SetLastError(0);
            SetWindowLongPtrW(child, GWLP_HWNDPARENT, host);
            let err = GetLastError();
            if err != 0 {
                return Err(format!("SetWindowLongPtr(owner) failed: {err}"));
            }
            ShowWindow(child, SW_SHOW);
            MoveWindow(child, x, y, w, h, 1);
        }
        Ok(())
    }

    pub fn detach(child: Hwnd, hide: bool) {
        unsafe {
            if hide {
                ShowWindow(child, SW_HIDE);
            }
        }
    }
}

/// True once the machine's SDL presenter window exists and is visible.
#[cfg(target_os = "windows")]
pub fn gl_window_exists(name: &str) -> bool {
    win32::find(name)
        .map(|h| unsafe { win32::IsWindowVisible(h) != 0 })
        .unwrap_or(false)
}

#[cfg(not(target_os = "windows"))]
pub fn gl_window_exists(_name: &str) -> bool {
    false
}

/// Hide and release the GL window for a machine (used when pausing or closing).
#[cfg(target_os = "windows")]
pub fn hide_gl_window(name: &str) {
    if let Some(h) = win32::find(name) {
        win32::detach(h, true);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn hide_gl_window(_name: &str) {}

/// Hide QEMU's extra SDL helper windows (the `-1` text console) so only the
/// embedded guest desktop is visible.
#[cfg(target_os = "windows")]
pub fn hide_gl_helpers(name: &str) {
    win32::hide_helper_windows(name);
}

#[cfg(not(target_os = "windows"))]
pub fn hide_gl_helpers(_name: &str) {}

fn gl_record(id: &str) -> Result<crate::store::VmRecord, String> {
    let rec = crate::store::load(id).map_err(|e| e.to_string())?;
    if !rec.use_gl {
        return Err("this machine does not use the GL presenter".into());
    }
    Ok(rec)
}

/// Parent the machine's GL window into the app at the given physical pixels.
#[cfg(target_os = "windows")]
#[tauri::command]
pub fn gl_attach(
    window: tauri::Window,
    id: String,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<String, String> {
    let rec = gl_record(&id)?;
    let host = window.hwnd().map_err(|e| e.to_string())?.0 as win32::Hwnd;
    let child = win32::find(&rec.name).ok_or("the GL window is not ready yet")?;
    win32::embed(child, host, x as i32, y as i32, w as i32, h as i32)?;
    // Any other SDL window for this machine (the `-1` text console) must not
    // float over or beside the embedded desktop.
    win32::hide_helper_windows(&rec.name);
    Ok(format!("{w}x{h}"))
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_attach(
    _window: tauri::Window,
    _id: String,
    _x: f64,
    _y: f64,
    _w: f64,
    _h: f64,
) -> Result<String, String> {
    Err("windows only".into())
}

/// Give the window back to the desktop and hide it.
#[cfg(target_os = "windows")]
#[tauri::command]
pub fn gl_detach(id: String) -> Result<(), String> {
    let rec = crate::store::load(&id).map_err(|e| e.to_string())?;
    if let Some(h) = win32::find(&rec.name) {
        win32::detach(h, true);
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_detach(_id: String) -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
#[tauri::command]
pub fn gl_resize(id: String, x: f64, y: f64, w: f64, h: f64) {
    if let Ok(rec) = crate::store::load(&id) {
        if let Some(child) = win32::find(&rec.name) {
            unsafe {
                win32::MoveWindow(
                    child,
                    x as i32,
                    y as i32,
                    w.max(1.0) as i32,
                    h.max(1.0) as i32,
                    1,
                );
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_resize(_id: String, _x: f64, _y: f64, _w: f64, _h: f64) {}

/// Keep the embedded GL window exactly over the display area. QEMU's SDL
/// window resizes itself whenever the guest changes resolution (for example
/// after auto-fit), so the display asks for this on a short cadence; it is a
/// no-op unless the window is actually somewhere else. Returns true when the
/// window was moved.
#[cfg(target_os = "windows")]
#[tauri::command]
pub fn gl_fit(id: String, x: f64, y: f64, w: f64, h: f64) -> bool {
    let Ok(rec) = crate::store::load(&id) else {
        return false;
    };
    let Some(child) = win32::find(&rec.name) else {
        return false;
    };
    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn GetWindowRect(h: *mut core::ffi::c_void, rect: *mut Rect) -> i32;
    }
    let (tx, ty, tw, th) = (x as i32, y as i32, w.max(1.0) as i32, h.max(1.0) as i32);
    let mut current = Rect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let ok = unsafe { GetWindowRect(child, &mut current) } != 0;
    if ok {
        let same = (current.left - tx).abs() <= 2
            && (current.top - ty).abs() <= 2
            && (current.right - current.left - tw).abs() <= 2
            && (current.bottom - current.top - th).abs() <= 2;
        if same {
            return false;
        }
        // Only fight SDL's own sizing when the window is a plausible desktop
        // window, never while it still shows its tiny boot-console size.
        let too_small =
            (current.right - current.left) < 200 || (current.bottom - current.top) < 200;
        if too_small && (tw < 200 || th < 200) {
            return false;
        }
    }
    unsafe {
        win32::MoveWindow(child, tx, ty, tw, th, 1);
    }
    true
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_fit(_id: String, _x: f64, _y: f64, _w: f64, _h: f64) -> bool {
    false
}

/// Grab a free localhost TCP port by binding to :0 and releasing it.
pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .and_then(|l| l.local_addr())
        .map(|a| a.port())
        .unwrap_or(0)
}

/// Find a free VNC display number (port 5900+n).
pub fn free_vnc_display() -> u16 {
    for n in 10u16..=199 {
        if TcpListener::bind(("127.0.0.1", 5900 + n)).is_ok() {
            return n;
        }
    }
    50
}
