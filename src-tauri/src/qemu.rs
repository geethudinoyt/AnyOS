use serde::Serialize;
use std::net::TcpListener;
use std::path::PathBuf;
use std::process::Command;

#[derive(Serialize, Clone, Default)]
pub struct QemuStatus {
    pub found: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    pub whpx: bool,
    pub accelerators: Vec<String>,
    pub qemu_img: Option<String>,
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
    let handle = child.as_raw_handle() as *mut core::ffi::c_void;
    unsafe {
        SetPriorityClass(handle, ABOVE_NORMAL_PRIORITY_CLASS);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn raise_priority(_child: &std::process::Child) {}

/// Host shape, so the create dialog can offer presets that actually fit
/// instead of letting someone pick 12 GB on an 8 GB laptop.
#[derive(Serialize, Clone, Default)]
pub struct HostCapacity {
    pub cpus: u32,
    pub memory_mb: u64,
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

#[tauri::command]
pub fn host_capacity() -> HostCapacity {
    HostCapacity {
        cpus: std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(4),
        memory_mb: total_memory_mb(),
    }
}

pub fn find_qemu() -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("ANYOS_QEMU") {
        candidates.push(PathBuf::from(p));
    }
    candidates.push(PathBuf::from(r"C:\Program Files\qemu\qemu-system-x86_64.exe"));
    candidates.push(PathBuf::from(r"C:\Program Files\qemu\qemu-system-x86_64"));

    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            candidates.push(dir.join("qemu-system-x86_64.exe"));
            candidates.push(dir.join("qemu-system-x86_64"));
        }
    }

    candidates.into_iter().find(|p| p.is_file())
}

pub fn find_qemu_img() -> Option<PathBuf> {
    let qemu = find_qemu()?;
    let dir = qemu.parent()?;
    for name in ["qemu-img.exe", "qemu-img"] {
        let p = dir.join(name);
        if p.is_file() {
            return Some(p);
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
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().next().unwrap_or("").to_string());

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
        path: Some(path.display().to_string()),
        version,
        whpx,
        accelerators,
        qemu_img: find_qemu_img().map(|p| p.display().to_string()),
    }
}

#[tauri::command]
pub fn qemu_status() -> QemuStatus {
    detect()
}

/// Spike probe: can a native QEMU window become a child of the app window?
///
/// Windows refuses SetParent between windows with different DPI awareness
/// contexts, and the call has to come from a per-monitor-aware process like
/// this one, not from a shell. Reports what actually happened instead of
/// guessing.
#[cfg(target_os = "windows")]
#[tauri::command]
pub fn gl_embed_probe(window: tauri::Window) -> Result<String, String> {
    type Hwnd = *mut core::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: extern "system" fn(Hwnd, isize) -> i32, l: isize) -> i32;
        fn GetWindowTextW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
        fn GetClassNameW(h: Hwnd, buf: *mut u16, n: i32) -> i32;
        fn SetParent(child: Hwnd, parent: Hwnd) -> Hwnd;
        fn GetParent(h: Hwnd) -> Hwnd;
        fn SetLastError(err: u32);
        fn GetLastError() -> u32;
        fn MoveWindow(h: Hwnd, x: i32, y: i32, w: i32, hh: i32, repaint: i32) -> i32;
        fn IsWindowVisible(h: Hwnd) -> i32;
        fn ShowWindow(h: Hwnd, cmd: i32) -> i32;
        fn GetWindowLongW(h: Hwnd, index: i32) -> i32;
        fn SetWindowLongW(h: Hwnd, index: i32, value: i32) -> i32;
        fn GetClientRect(h: Hwnd, r: *mut [i32; 4]) -> i32;
    }

    static mut FOUND: isize = 0;
    extern "system" fn visit(h: Hwnd, _l: isize) -> i32 {
        let mut title = [0u16; 256];
        let mut class = [0u16; 128];
        unsafe {
            GetWindowTextW(h, title.as_mut_ptr(), 256);
            GetClassNameW(h, class.as_mut_ptr(), 128);
        }
        let class = String::from_utf16_lossy(&class).trim_end_matches('\0').to_string();
        let title = String::from_utf16_lossy(&title).trim_end_matches('\0').to_string();
        if class == "SDL_app" && title.contains("QEMU") {
            unsafe { FOUND = h as isize };
            return 0;
        }
        1
    }

    let host = match window.hwnd() {
        Ok(h) => h.0 as Hwnd,
        Err(e) => return Err(format!("no app window: {e}")),
    };

    // SAFETY: single-threaded call into Win32 with valid buffers.
    unsafe {
        FOUND = 0;
        SetLastError(0);
        EnumWindows(visit, 0);
        let child = FOUND as Hwnd;
        if child.is_null() {
            return Err("no QEMU SDL window found".into());
        }
        let mut rect = [0i32; 4];
        GetClientRect(host, &mut rect);
        let (w, h) = (rect[2], rect[3]);
        // Without WS_CHILD the window stays top-level: SetParent would store a
        // parent but GetParent stays 0 and nothing is clipped or composited.
        let style = GetWindowLongW(child, -16 /* GWL_STYLE */);
        let child_style = (style & !0x8000_0000u32 as i32) | 0x4000_0000i32;
        SetWindowLongW(child, -16, child_style);
        SetLastError(0);
        let previous = SetParent(child, host);
        let err = GetLastError();
        // SetParent returns the previous parent, which is NULL for a top-level
        // window even when it succeeds; the error code is the real verdict.
        if err != 0 {
            return Err(format!(
                "SetParent failed, GetLastError={err} (host={host:p}, child={child:p}, prev={previous:p})"
            ));
        }
        ShowWindow(child, 5 /* SW_SHOW */);
        MoveWindow(child, 0, 44, w, h - 44, 1);
        Ok(format!(
            "embedded: parent={:p} visible={} style={:#x} host={:p} child={:p} size={w}x{}",
            GetParent(child),
            IsWindowVisible(child),
            GetWindowLongW(child, -16),
            host,
            child,
            h - 44
        ))
    }
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_embed_probe(_window: tauri::Window) -> Result<String, String> {
    Err("windows only".into())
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
