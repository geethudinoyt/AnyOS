use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Everything the app remembers between launches that is not machine-specific.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Settings {
    /// The account created inside every new machine.
    pub guest_user: String,
    pub guest_password: String,
    /// Defaults offered when creating a machine.
    pub default_memory_mb: u32,
    pub default_cpus: u32,
    pub default_disk_gb: u32,
    /// Where shared folders live. Empty means "%USERPROFILE%\AnyOS".
    pub share_root: String,
    /// Open a machine's display fullscreen, the way a PC boots to its desktop.
    #[serde(default = "default_fullscreen")]
    pub fullscreen_on_open: bool,
    /// Legacy global switch kept so old settings files still parse. The
    /// presenter is now chosen per machine (`gpu_mode` on each machine).
    #[serde(default)]
    pub use_gl_presenter: bool,
    /// Resize the Linux desktop to match the AnyOS display area via XRandR.
    #[serde(default = "default_true")]
    pub auto_fit_resolution: bool,
    /// Update channel: "stable" or "beta" (prerelease builds).
    #[serde(default = "default_channel")]
    pub update_channel: String,
    /// Check for AnyOS updates when the app starts.
    #[serde(default = "default_true")]
    pub update_check_on_start: bool,
    /// Show a notification when an update is available.
    #[serde(default = "default_true")]
    pub update_notify: bool,
    /// Download and install updates automatically once found. Off by default:
    /// installing an update closes and restarts the app, so it stays opt-in.
    #[serde(default)]
    pub update_download_install: bool,
    /// Schema of the default-resource migration. Older installs carried the
    /// 4 GB / 4 vCPU / 20 GB defaults; version 1 replaces untouched defaults
    /// with values sized for the PC.
    #[serde(default)]
    pub defaults_version: u32,
    /// Extend a running machine's disk automatically when it runs low and
    /// this PC has room, instead of asking first. Off by default: the default
    /// is a notification the person approves.
    #[serde(default)]
    pub auto_extend_storage: bool,
    /// Pause running machines automatically after the AnyOS window has been
    /// in the background (or minimised) for a while, and resume them when the
    /// person comes back.
    #[serde(default = "default_true")]
    pub auto_suspend_idle: bool,
    /// Minutes away before automatic idle suspend engages (1-120).
    #[serde(default = "default_idle_minutes")]
    pub idle_suspend_minutes: u32,
    /// Never suspend machines while away; keep them running in the background.
    #[serde(default)]
    pub keep_running_while_away: bool,
    /// Pause running machines while this PC is on battery power and resume
    /// them when the charger is connected again. Off by default.
    #[serde(default)]
    pub pause_on_battery: bool,
    /// Lower Linux machine priority when Windows itself is under heavy CPU
    /// load from other apps, and restore it when things calm down.
    #[serde(default = "default_true")]
    pub host_load_guard: bool,
    /// Quiet mode: run Linux machines at below-normal priority (it also
    /// engages automatically while Windows Battery Saver is on).
    #[serde(default)]
    pub quiet_mode: bool,
    /// Start the default Workbench machine when AnyOS launches so opening it
    /// is instant. Off by default; nothing starts in the background unless
    /// this is enabled.
    #[serde(default)]
    pub preload_workbench: bool,
    /// Keep only the newest N restore points per machine when a new one is
    /// saved (0 = keep them all).
    #[serde(default)]
    pub restore_points_keep: u32,
    /// Minutes before copied text is dropped from the local clipboard history
    /// (1-1440; 0 keeps entries until cleared by hand). Text that looks like a
    /// password, token or key is never stored in the history at all.
    #[serde(default = "default_clipboard_clear")]
    pub clipboard_clear_minutes: u32,
    /// Localhost-only, token-protected automation API for scripts (off by
    /// default). The token is stored separately and never exported.
    #[serde(default)]
    pub automation_enabled: bool,
    /// Automatic restore points for stopped machines every N minutes (0 off).
    #[serde(default)]
    pub snapshot_schedule_minutes: u32,
    /// Scheduled zip backups of projects and machine configs every N minutes
    /// (0 off, item 138).
    #[serde(default)]
    pub backup_schedule_minutes: u32,
    /// How many scheduled backup zips to keep.
    #[serde(default = "default_backup_keep")]
    pub backup_keep: u32,
    /// Copy guest screenshots placed in ~/AnyOS/Screenshots into Windows
    /// Pictures\AnyOS automatically (item 68).
    #[serde(default = "default_true")]
    pub screenshots_auto_export: bool,
}

fn default_backup_keep() -> u32 {
    5
}

fn default_clipboard_clear() -> u32 {
    5
}

fn default_idle_minutes() -> u32 {
    10
}

fn default_fullscreen() -> bool {
    true
}

fn default_true() -> bool {
    true
}

fn default_channel() -> String {
    "stable".into()
}

impl Default for Settings {
    fn default() -> Self {
        let recommended = crate::qemu::recommended_resources();
        Self {
            guest_user: "anyos".into(),
            guest_password: String::new(),
            default_memory_mb: recommended.memory_mb,
            default_cpus: recommended.cpus,
            default_disk_gb: recommended.disk_gb,
            share_root: String::new(),
            fullscreen_on_open: true,
            use_gl_presenter: false,
            auto_fit_resolution: true,
            update_channel: "stable".into(),
            update_check_on_start: true,
            update_notify: true,
            update_download_install: false,
            defaults_version: 1,
            auto_extend_storage: false,
            auto_suspend_idle: true,
            idle_suspend_minutes: 10,
            keep_running_while_away: false,
            pause_on_battery: false,
            host_load_guard: true,
            quiet_mode: false,
            preload_workbench: false,
            restore_points_keep: 0,
            clipboard_clear_minutes: 5,
            automation_enabled: false,
            snapshot_schedule_minutes: 0,
            backup_schedule_minutes: 0,
            backup_keep: 5,
            screenshots_auto_export: true,
        }
    }
}

pub fn settings_path() -> PathBuf {
    super::store::data_dir().join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        let Some(mut settings) = std::fs::read_to_string(settings_path())
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        else {
            return Self::default();
        };
        if settings.defaults_version < 1 {
            let recommended = crate::qemu::recommended_resources();
            // Replace only the untouched legacy defaults; an explicitly chosen
            // custom shape stays exactly as the person left it.
            if settings.default_memory_mb == 4096
                && settings.default_cpus == 4
                && settings.default_disk_gb == 20
            {
                settings.default_memory_mb = recommended.memory_mb;
                settings.default_cpus = recommended.cpus;
                settings.default_disk_gb = recommended.disk_gb;
            }
            settings.defaults_version = 1;
            let _ = settings.save();
        }
        settings
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let dir = super::store::data_dir();
        std::fs::create_dir_all(&dir)?;
        std::fs::write(settings_path(), serde_json::to_string_pretty(self)?)?;
        Ok(())
    }

    /// The folder that holds one folder per machine.
    pub fn share_root(&self) -> PathBuf {
        let configured = self.share_root.trim();
        if !configured.is_empty() {
            return PathBuf::from(configured);
        }
        // Deliberately not Documents: on Windows that is often redirected into
        // OneDrive, and a VM's working folder should never be uploaded.
        dirs::home_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("AnyOS")
    }

    /// A stable, filesystem-safe folder name for a machine's share.
    ///
    /// No spaces: QEMU's -drive parser splits the value on whitespace, so a
    /// path like "Ubuntu 24.04 LTS" would be truncated to "Ubuntu".
    pub fn share_dir_for(&self, vm_name: &str) -> PathBuf {
        let mut safe = String::new();
        let mut last_dash = false;
        for c in vm_name.chars() {
            let keep = c.is_ascii_alphanumeric() || c == '_';
            if keep {
                safe.push(c);
                last_dash = false;
            } else if !last_dash {
                safe.push('-');
                last_dash = true;
            }
        }
        let safe = safe.trim_matches('-').to_string();
        let safe = if safe.is_empty() {
            "Machine".to_string()
        } else {
            safe
        };
        self.share_root().join(safe)
    }
}

#[tauri::command]
pub fn get_settings() -> Settings {
    Settings::load()
}

#[tauri::command]
pub fn save_settings(settings: Settings) -> Result<Settings, String> {
    let mut clean = settings;
    // The automation listener is toggled only through its own command, so a
    // stale Settings form can never silently disable or enable it.
    clean.automation_enabled = Settings::load().automation_enabled;
    clean.guest_user = clean.guest_user.trim().to_string();
    if clean.guest_user.is_empty() {
        clean.guest_user = "anyos".into();
    }
    // The name becomes a Linux account and is inserted into cloud-config. Keep
    // it to the portable POSIX login shape (no leading dash or digit).
    clean
        .guest_user
        .retain(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    clean.guest_user.truncate(32);
    let starts_ok = clean
        .guest_user
        .chars()
        .next()
        .map(|c| c.is_ascii_lowercase() || c == '_')
        .unwrap_or(false);
    if !starts_ok {
        clean.guest_user = "anyos".into();
    }
    clean.guest_password = clean
        .guest_password
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(128)
        .collect();
    clean.default_memory_mb = clean.default_memory_mb.clamp(1024, 65536);
    clean.default_cpus = clean.default_cpus.clamp(1, 32);
    clean.default_disk_gb = clean.default_disk_gb.clamp(8, 512);
    clean.defaults_version = clean.defaults_version.max(1);
    clean.update_channel = match clean.update_channel.trim().to_ascii_lowercase().as_str() {
        "beta" => "beta".into(),
        _ => "stable".into(),
    };
    clean.idle_suspend_minutes = clean.idle_suspend_minutes.clamp(1, 120);
    clean.restore_points_keep = clean.restore_points_keep.min(50);
    clean.clipboard_clear_minutes = clean.clipboard_clear_minutes.min(1440);
    clean.snapshot_schedule_minutes = clean.snapshot_schedule_minutes.min(10_080);
    clean.backup_schedule_minutes = clean.backup_schedule_minutes.min(10_080);
    clean.backup_keep = clean.backup_keep.clamp(1, 100);
    clean.save().map_err(|e| e.to_string())?;
    Ok(clean)
}

/// The folder on the host that mirrors one machine's shared folder.
#[tauri::command]
pub fn vm_share_dir(id: String) -> Result<String, String> {
    let rec = crate::store::load(&id).map_err(|e| e.to_string())?;
    let dir = Settings::load().share_dir_for(&rec.name);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}

/// Ensure the shared-folder root exists and return it.
#[tauri::command]
pub fn share_root() -> Result<String, String> {
    let dir = Settings::load().share_root();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}

/// Where machine disks, seeds and keys live.
#[tauri::command]
pub fn data_dir() -> Result<String, String> {
    let dir = crate::store::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.display().to_string())
}
