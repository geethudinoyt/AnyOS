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

/// Open a folder or a link with the system handler.
///
/// The opener plugin needs a path scope declared per capability, and getting
/// that wrong is exactly the "not allowed to open path" error people hit. This
/// is one command with a clear contract: it opens what the app itself points
/// at, nothing from the web.
#[tauri::command]
pub fn open_target(target: String) -> Result<(), String> {
    if target.trim().is_empty() {
        return Err("Nothing to open".into());
    }
    open::that(&target).map_err(|e| format!("Could not open {target}: {e}"))
}

#[tauri::command]
pub fn qemu_status() -> QemuStatus {
    detect()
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
            let needle = unsafe {
                std::slice::from_raw_parts(NEEDLE, NEEDLE_LEN)
            };
            let needle = String::from_utf8_lossy(needle);
            if title.contains(needle.as_ref()) {
                // SDL keeps a hidden helper window with the same title; only
                // the visible one is the guest's screen.
                if unsafe { IsWindowVisible(h) } != 0 {
                    unsafe { FOUND = h as isize };
                    return 0;
                }
                if unsafe { FOUND } == 0 {
                    unsafe { FOUND = h as isize };
                }
            }
        }
        1
    }

    /// The SDL window whose title contains this machine name.
    pub fn find(name: &str) -> Option<Hwnd> {
        unsafe {
            NEEDLE = name.as_ptr();
            NEEDLE_LEN = name.len();
            FOUND = 0;
            EnumWindows(visit, 0);
            if FOUND == 0 {
                None
            } else {
                Some(FOUND as Hwnd)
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
                & !(WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_CHILD))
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

/// Hide and release the GL window for a machine (used when pausing or closing).
#[cfg(target_os = "windows")]
pub fn hide_gl_window(name: &str) {
    if let Some(h) = win32::find(name) {
        win32::detach(h, true);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn hide_gl_window(_name: &str) {}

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
                win32::MoveWindow(child, x as i32, y as i32, w.max(1.0) as i32, h.max(1.0) as i32, 1);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn gl_resize(_id: String, _x: f64, _y: f64, _w: f64, _h: f64) {}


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
