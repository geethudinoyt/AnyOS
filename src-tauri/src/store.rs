use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub fn data_dir() -> PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AnyOS")
}

pub fn vms_dir() -> PathBuf {
    data_dir().join("vms")
}

pub fn images_dir() -> PathBuf {
    data_dir().join("images")
}

pub fn vm_dir(id: &str) -> PathBuf {
    vms_dir().join(id)
}

pub fn ensure_dirs() -> std::io::Result<()> {
    std::fs::create_dir_all(vms_dir())?;
    std::fs::create_dir_all(images_dir())?;
    Ok(())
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
    pub iso_path: Option<String>,
    pub cloud_image: Option<String>,
    pub seed_path: Option<String>,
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
