use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Root for everything the app downloads and creates.
///
/// LocalAppData rather than Roaming: a Linux disk can be tens of gigabytes and
/// must never be copied to a domain server by Windows roaming profiles. An
/// explicit override keeps tests and portable installs out of the user profile.
pub fn data_dir() -> PathBuf {
    if let Ok(custom) = std::env::var("ANYOS_DATA_DIR") {
        let custom = custom.trim();
        if !custom.is_empty() {
            return PathBuf::from(custom);
        }
    }
    dirs::data_local_dir()
        .or_else(dirs::data_dir)
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AnyOS")
}

/// One-time move from the old Roaming AppData location to LocalAppData.
/// Called during app setup, before anything reads or creates the data folder.
pub fn migrate_legacy_location() {
    if std::env::var("ANYOS_DATA_DIR")
        .map(|v| !v.trim().is_empty())
        .unwrap_or(false)
    {
        return;
    }
    let (Some(local), Some(roaming)) = (dirs::data_local_dir(), dirs::data_dir()) else {
        return;
    };
    let legacy = roaming.join("AnyOS");
    let current = local.join("AnyOS");
    if legacy.is_dir() && !current.exists() {
        if let Some(parent) = current.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::rename(&legacy, &current);
    }
}

pub fn vms_dir() -> PathBuf {
    data_dir().join("vms")
}

pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}

pub fn runtime_dir() -> PathBuf {
    data_dir().join("runtime").join("qemu")
}

pub fn downloads_dir() -> PathBuf {
    data_dir().join("downloads")
}

/// Name of the file (inside `images/`) that the current Workbench base image
/// lives in. Keeping the base image at a versioned filename means a content
/// update can install a new base without changing the backing file of
/// existing machine overlays.
pub fn workbench_pointer() -> PathBuf {
    images_dir().join("workbench.current")
}

pub fn workbench_image() -> PathBuf {
    if let Ok(name) = std::fs::read_to_string(workbench_pointer()) {
        let name = name.trim();
        if !name.is_empty() && !name.contains('/') && !name.contains('\\') && !name.contains("..") {
            let candidate = images_dir().join(name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    images_dir().join("workbench.qcow2")
}

/// Point new machines at an installed Workbench base image.
pub fn set_workbench_image(path: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(images_dir())?;
    let name = path.file_name().and_then(|n| n.to_str()).ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "invalid Workbench path")
    })?;
    if name.contains("..") || name.contains('/') || name.contains('\\') {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid Workbench name",
        ));
    }
    std::fs::write(workbench_pointer(), format!("{name}\n"))
}

pub fn vm_dir(id: &str) -> PathBuf {
    vms_dir().join(id)
}

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(vms_dir())?;
    std::fs::create_dir_all(images_dir())?;
    std::fs::create_dir_all(runtime_dir())?;
    std::fs::create_dir_all(downloads_dir())?;
    Ok(())
}

/// A TCP port on the Windows host forwarded to a port inside the machine.
/// Rules are stored per machine and bound to 127.0.0.1 only.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PortForward {
    pub guest_port: u16,
    pub host_port: u16,
    #[serde(default = "default_tcp")]
    pub protocol: String,
}

fn default_tcp() -> String {
    "tcp".to_string()
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct VmRecord {
    pub id: String,
    pub name: String,
    pub distro_id: String,
    pub distro_name: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    pub created_at: String,
    pub source_kind: String,
    /// Headless build worker owned by `anyos-build`, not a personal machine.
    /// The GUI shows it, but never auto-pauses it when the window is in the
    /// background, so local agent builds keep running while AnyOS is closed.
    #[serde(default)]
    pub builder: bool,
    pub iso_path: Option<String>,
    pub cloud_image: Option<String>,
    pub seed_path: Option<String>,
    /// Linux account inside this machine. Changing the default for *new*
    /// machines must never retarget existing ones.
    #[serde(default)]
    pub guest_user: String,
    /// Stable host-side shared folder for this machine. Stored per record so
    /// renaming a machine or changing the share root cannot silently point the
    /// sync loop at an empty folder.
    #[serde(default)]
    pub share_dir: String,
    pub vnc_display: u16,
    pub ssh_port: u16,
    #[serde(default)]
    pub monitor_port: u16,
    /// The emulator's process id, used for a race-free liveness check.
    #[serde(default)]
    pub pid: u32,
    /// When that process was created (Windows FILETIME). A pid alone is not an
    /// identity: Windows recycles them, and a dead machine looked alive the
    /// first time a new process inherited its number.
    #[serde(default)]
    pub pid_start: u64,
    /// This machine's desktop is a native GL window instead of a VNC stream.
    #[serde(default)]
    pub use_gl: bool,
    /// The machine is paused (not shut down) and can be resumed instantly.
    #[serde(default)]
    pub suspended: bool,
    /// Starter kit chosen at creation ("robotics", "web", …).
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub profile_done: bool,
    /// Loopback port forwarded to the guest agent.
    #[serde(default)]
    pub agent_port: u16,
    #[serde(default)]
    pub agent_token: String,
    /// Console password for the account created inside the machine.
    #[serde(default)]
    pub guest_password: String,
    /// User-chosen TCP port forwards, applied on start and live via the monitor.
    #[serde(default)]
    pub port_forwards: Vec<PortForward>,
    /// The default Workbench machine has been tuned once for this PC's CPUs/RAM.
    #[serde(default)]
    pub auto_tuned: bool,
    /// The virtual disk was enlarged while stopped; the guest should grow its
    /// partition and filesystem on the next start.
    #[serde(default)]
    pub disk_grow_pending: bool,
    /// The first-open "What do you want to do?" launcher has been answered.
    #[serde(default)]
    pub welcome_done: bool,
    /// Role preset picked in the first-open launcher ("learn", "code", ...).
    #[serde(default)]
    pub role: Option<String>,
    /// Display presenter preference: "auto", "native" (hardware GL) or "vnc".
    #[serde(default)]
    pub gpu_mode: String,
    /// The last start tried the native presenter and automatically fell back to
    /// VNC. In "auto" mode this avoids retrying a broken GL path every boot.
    #[serde(default)]
    pub gpu_fallback: bool,
    /// Why the fallback happened, shown in the machine's tune panel.
    #[serde(default)]
    pub gpu_note: Option<String>,
    /// This running session was started in Safe mode: no shared-folder sync,
    /// port forwards, audio or starter extras (and no agent install/restart),
    /// and the software display only. Cleared when the machine stops.
    #[serde(default)]
    pub safe_mode: bool,
    /// Graphics quality preset: "low", "balanced" (default) or "high". High
    /// prefers Hardware 3D and enables guest compositing; Low caps the fitted
    /// desktop at 1280x800 and keeps composition off.
    #[serde(default)]
    pub perf_mode: String,
    /// Why AnyOS paused this machine automatically: "idle" or "battery".
    /// Manual pauses leave this empty and are never auto-resumed.
    #[serde(default)]
    pub suspend_reason: Option<String>,
    /// Offline practice machine: guest-originated traffic to the internet and
    /// LAN is blocked inside Linux (host tools such as the terminal and the
    /// agent keep working).
    #[serde(default)]
    pub offline: bool,
    /// Ephemeral machine: its overlay is reset to a clean copy of the base
    /// image on every shutdown (and on demand with "Reset now").
    #[serde(default)]
    pub ephemeral: bool,
    /// Shared-folder sync controls: pause syncing, change the interval, or
    /// skip extra folder/file names.
    #[serde(default)]
    pub sync_paused: bool,
    #[serde(default = "default_sync_interval")]
    pub sync_interval_secs: u32,
    #[serde(default)]
    pub sync_excludes: Vec<String>,
    /// Firmware for this machine: empty for the default SeaBIOS boot, or
    /// "uefi" for UEFI-only installer media (booted with the engine's OVMF).
    #[serde(default)]
    pub firmware: String,
    /// MAC address for the virtio network adapter (empty = QEMU default).
    /// New machines get a random 52:54:00:xx:xx:xx address; older records keep
    /// working with the QEMU default until edited in Tune.
    #[serde(default)]
    pub mac_address: String,
    /// Network adapter model: empty/"virtio" (fast paravirtual NIC) or
    /// "e1000e" (Intel-compatible NIC for guests without virtio drivers).
    #[serde(default)]
    pub network_model: String,
    /// USB controller (qemu-xhci + usb-tablet). Off removes the controller
    /// for guests that need to run without USB; defaults to on for old records.
    #[serde(default = "default_usb_enabled")]
    pub usb_enabled: bool,
    /// Shared-folder permission mode (item 121): "sync" = two-way,
    /// "readonly-linux" = Windows -> Linux only, "readonly-windows" =
    /// Linux -> Windows only.
    #[serde(default = "default_share_mode")]
    pub share_mode: String,
    /// Built-in first-hour tutorial machine (item 7); resettable on demand.
    #[serde(default)]
    pub tutorial: bool,
}

fn default_share_mode() -> String {
    "sync".into()
}

/// Canonical shared-folder permission mode for a machine record.
pub fn normalize_share_mode(raw: &str) -> &'static str {
    match raw.trim().to_ascii_lowercase().as_str() {
        "readonly-linux" | "read-only-linux" | "linux-readonly" | "windows-to-linux" => {
            "readonly-linux"
        }
        "readonly-windows" | "read-only-windows" | "windows-readonly" | "linux-to-windows" => {
            "readonly-windows"
        }
        _ => "sync",
    }
}

fn default_sync_interval() -> u32 {
    3
}

fn default_usb_enabled() -> bool {
    true
}

/// Canonical performance-mode name for records and settings.
pub fn normalized_perf_mode(mode: &str) -> &'static str {
    match mode.trim().to_ascii_lowercase().as_str() {
        "low" => "low",
        "high" => "high",
        _ => "balanced",
    }
}

impl VmRecord {
    /// The account this particular machine was built with. Older records did
    /// not store one; fall back to the current default only for those.
    pub fn user(&self) -> String {
        if self.guest_user.trim().is_empty() {
            crate::settings::Settings::load().guest_user
        } else {
            self.guest_user.clone()
        }
    }

    /// Host folder mirrored with `~/AnyOS` inside this machine.
    pub fn share_dir(&self) -> PathBuf {
        if self.share_dir.trim().is_empty() {
            crate::settings::Settings::load().share_dir_for(&self.name)
        } else {
            PathBuf::from(&self.share_dir)
        }
    }
}

pub fn save(rec: &VmRecord) -> anyhow::Result<()> {
    let dir = vm_dir(&rec.id);
    std::fs::create_dir_all(&dir)?;
    let json = serde_json::to_string_pretty(rec)?;
    std::fs::write(dir.join("vm.json"), json)?;
    Ok(())
}

pub fn load(id: &str) -> anyhow::Result<VmRecord> {
    let p = vm_dir(id).join("vm.json");
    let s = std::fs::read_to_string(p)?;
    Ok(serde_json::from_str(&s)?)
}

pub fn list() -> Vec<VmRecord> {
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(vms_dir()) {
        for e in entries.flatten() {
            let p = e.path().join("vm.json");
            if let Ok(s) = std::fs::read_to_string(p) {
                if let Ok(rec) = serde_json::from_str::<VmRecord>(&s) {
                    out.push(rec);
                }
            }
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    out
}
