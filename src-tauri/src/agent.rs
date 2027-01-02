use crate::store;
use serde::Serialize;
use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Which sync loop generation is current for each machine. Starting a machine
/// again (or self-healing reinstalling its agent) replaces the generation, so
/// a new loop takes over immediately even if an older loop is still waiting
/// on a network request during a pause/stop; the superseded loop exits at its
/// next check instead of fighting over the same files.
fn sync_slots() -> &'static Mutex<std::collections::HashMap<String, u64>> {
    static SLOTS: OnceLock<Mutex<std::collections::HashMap<String, u64>>> = OnceLock::new();
    SLOTS.get_or_init(Default::default)
}

fn next_sync_generation() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

struct SyncSlot {
    id: String,
    generation: u64,
}

impl SyncSlot {
    fn is_current(&self) -> bool {
        sync_slots()
            .lock()
            .map(|m| m.get(&self.id) == Some(&self.generation))
            .unwrap_or(false)
    }
}

impl Drop for SyncSlot {
    fn drop(&mut self) {
        if let Ok(mut slots) = sync_slots().lock() {
            if slots.get(&self.id) == Some(&self.generation) {
                slots.remove(&self.id);
            }
        }
    }
}

/// Heavy churn folders are skipped by both sides of the shared-folder mirror.
/// Keep this list identical to IGNORED_DIRS in agent/anyos-agent.py.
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

const AGENT_SRC: &str = include_str!("../agent/anyos-agent.py");
// Note: the agent source is embedded at compile time, so editing the Python
// needs a rebuild; every boot reinstalls it into the guest anyway.

#[derive(Serialize, serde::Deserialize, Clone, Debug)]
pub struct AgentHealth {
    pub hostname: String,
    pub os: String,
    pub kernel: String,
    pub uptime: f64,
    pub load1: f64,
    pub cpus: i64,
    pub mem_total: u64,
    pub mem_avail: u64,
    pub disk_total: u64,
    pub disk_free: u64,
}

/// Live counters reported by the guest agent's `/metrics` endpoint (agent
/// version 3+). Every field is defaulted so an older agent that lacks the
/// endpoint simply yields `None` instead of breaking the performance view.
#[derive(Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct GuestMetrics {
    #[serde(default)]
    pub cpu_percent: f32,
    #[serde(default)]
    pub load1: f64,
    #[serde(default)]
    pub cpus: i64,
    #[serde(default)]
    pub mem_total: u64,
    #[serde(default)]
    pub mem_avail: u64,
    #[serde(default)]
    pub swap_total: u64,
    #[serde(default)]
    pub swap_free: u64,
    #[serde(default)]
    pub disk_total: u64,
    #[serde(default)]
    pub disk_free: u64,
    #[serde(default)]
    pub net_rx_bytes: u64,
    #[serde(default)]
    pub net_tx_bytes: u64,
    #[serde(default)]
    pub uptime: f64,
}

/// Fetch the live guest metrics with a short timeout. Returns None when the
/// agent is not answering or predates the `/metrics` endpoint.
pub async fn metrics(port: u16, token: &str) -> Option<GuestMetrics> {
    if port == 0 || token.is_empty() {
        return None;
    }
    let quick = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(1200))
        .timeout(Duration::from_secs(3))
        .build()
        .ok()?;
    let res = quick
        .get(format!("http://127.0.0.1:{port}/metrics"))
        .bearer_auth(token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    res.json::<GuestMetrics>().await.ok()
}

/// Install (or upgrade) the agent and start it. Runs over the SSH channel that
/// already exists, so machines without an agent still work the old way.
pub fn install(ssh_port: u16, user: &str, token: &str) -> bool {
    if token.is_empty() {
        return false;
    }
    let unit = format!(
        r#"[Unit]
Description=AnyOS guest agent
After=network.target

[Service]
Type=simple
User={user}
EnvironmentFile=/etc/anyos/agent.env
ExecStart=/usr/local/bin/anyos-agent
Restart=always
RestartSec=3
NoNewPrivileges=yes
PrivateTmp=yes

[Install]
WantedBy=multi-user.target
"#
    );

    let script = format!(
        r#"set -e
sudo -n mkdir -p /etc/anyos /usr/local/bin
sudo -n tee /usr/local/bin/anyos-agent >/dev/null <<'ANYOS_AGENT_SRC_EOF'
{src}
ANYOS_AGENT_SRC_EOF
sudo -n chmod 0755 /usr/local/bin/anyos-agent
printf 'ANYOS_TOKEN=%s\n' '{token}' | sudo -n tee /etc/anyos/agent.env >/dev/null
sudo -n chmod 0600 /etc/anyos/agent.env
sudo -n tee /etc/systemd/system/anyos-agent.service >/dev/null <<'ANYOS_AGENT_UNIT_EOF'
{unit}
ANYOS_AGENT_UNIT_EOF
sudo -n systemctl daemon-reload
sudo -n systemctl enable anyos-agent >/dev/null 2>&1 || true
# Tuning is re-applied on every boot, so machines created before a change get
# it too instead of only the ones built after it.
sudo -n tee /etc/sysctl.d/90-anyos-performance.conf >/dev/null <<'ANYOS_SYSCTL_EOF'
vm.swappiness=10
vm.dirty_background_bytes=67108864
vm.dirty_bytes=536870912
vm.max_map_count=1048576
fs.inotify.max_user_watches=524288
fs.inotify.max_user_instances=2048
ANYOS_SYSCTL_EOF
sudo -n sysctl -q -p /etc/sysctl.d/90-anyos-performance.conf >/dev/null 2>&1 || true
sudo -n mkdir -p /var/tmp/anyos-shader-cache /etc/environment.d /etc/dconf/db/local.d
sudo -n chmod 1777 /var/tmp/anyos-shader-cache
printf 'LP_NUM_THREADS=%s\nMESA_GLTHREAD=true\nMESA_SHADER_CACHE_DIR=/var/tmp/anyos-shader-cache\nMESA_SHADER_CACHE_MAX_SIZE=2G\n' "$(nproc)" | sudo -n tee /etc/environment.d/90-anyos-performance.conf >/dev/null
# Cheap compositor: every frame the shell draws is software-rendered until a
# GPU presenter exists, so drop animation work rather than the frame rate.
sudo -n tee /etc/dconf/db/local.d/00-anyos-performance >/dev/null <<'ANYOS_DCONF_EOF'
[org/gnome/desktop/interface]
enable-animations=false
ANYOS_DCONF_EOF
sudo -n dconf update >/dev/null 2>&1 || true
# The system dconf only applies at the next login, and a user's own dconf can
# override it. Apply the same settings to the session that is running now, so
# an existing machine stops dimming and locking without a reinstall.
BUS="/run/user/$(id -u)/bus"
if [ -S "$BUS" ]; then
  export DBUS_SESSION_BUS_ADDRESS="unix:path=$BUS"
  gsettings set org.gnome.settings-daemon.plugins.power idle-dim false >/dev/null 2>&1 || true
  gsettings set org.gnome.desktop.session idle-delay 0 >/dev/null 2>&1 || true
  gsettings set org.gnome.desktop.screensaver lock-enabled false >/dev/null 2>&1 || true
  gsettings set org.gnome.desktop.interface enable-animations false >/dev/null 2>&1 || true
fi
for q in /sys/block/vd*/queue/scheduler /sys/block/vd*/queue/nr_requests /sys/block/vd*/queue/read_ahead_kb; do
  [ -w "$q" ] || continue
  case "$q" in
    *scheduler) echo none ;;
    *nr_requests) echo 1024 ;;
    *) echo 512 ;;
  esac | sudo -n tee "$q" >/dev/null 2>&1 || true
done
sudo -n systemctl restart anyos-agent
for i in 1 2 3 4 5 6 7 8 9 10; do
  if python3 -c "import urllib.request; r=urllib.request.Request('http://10.0.2.15:7788/health', headers={{'Authorization':'Bearer {token}'}}); urllib.request.urlopen(r, timeout=2).read()" >/dev/null 2>&1; then
    echo ANYOS_AGENT_READY
    exit 0
  fi
  sleep 1
done
echo ANYOS_AGENT_TIMEOUT
exit 1
"#,
        src = AGENT_SRC,
        unit = unit,
        token = token,
    );

    let mut ready = false;
    for _ in 0..20 {
        if crate::vm::ssh_script(ssh_port, user, &script, |line| {
            if line.contains("ANYOS_AGENT_READY") {
                ready = true;
            }
        }) && ready
        {
            return true;
        }
        std::thread::sleep(Duration::from_secs(4));
    }
    ready
}

fn client_with_timeout(secs: u64) -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(8))
        .timeout(Duration::from_secs(secs))
        .build()
        .unwrap_or_default()
}

fn client() -> reqwest::Client {
    client_with_timeout(20)
}

pub async fn health(port: u16, token: &str) -> Option<AgentHealth> {
    health_with(&client(), port, token).await
}

/// Short-timeout health probe for the background storage watcher, so one
/// booting or unresponsive machine cannot stall checks for the others.
pub async fn health_quick(port: u16, token: &str) -> Option<AgentHealth> {
    let quick = reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(1500))
        .timeout(Duration::from_secs(4))
        .build()
        .ok()?;
    health_with(&quick, port, token).await
}

async fn health_with(client: &reqwest::Client, port: u16, token: &str) -> Option<AgentHealth> {
    let url = format!("http://127.0.0.1:{port}/health");
    let res = client
        .get(url)
        .bearer_auth(token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    res.json::<AgentHealth>().await.ok()
}

#[derive(serde::Deserialize, Clone, Debug)]
struct Entry {
    p: String,
    mtime: f64,
    size: u64,
}

#[derive(serde::Deserialize)]
struct Manifest {
    files: Vec<Entry>,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
struct Seen {
    mtime: f64,
    size: u64,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct SyncState {
    files: std::collections::HashMap<String, Seen>,
}

fn load_state(path: &Path) -> SyncState {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_state(path: &Path, state: &SyncState) {
    if let Ok(json) = serde_json::to_string(state) {
        let _ = std::fs::write(path, json);
    }
}

/// Give a pulled file the guest's timestamp, so neither side looks newer next
/// tick (without this, every copy bounces back and forth forever).
fn set_mtime(path: &Path, mtime: f64) {
    use std::time::{Duration, UNIX_EPOCH};
    let stamp = UNIX_EPOCH + Duration::from_secs_f64(mtime.max(0.0));
    if let Ok(file) = std::fs::OpenOptions::new().write(true).open(path) {
        let _ = file.set_times(std::fs::FileTimes::new().set_modified(stamp));
    }
}

/// Does any folder/file name in the path match one of the machine's extra
/// sync excludes? Matching is case-insensitive and by whole component, so
/// excluding "build" skips `build/` and `src/build/` but not "builder.txt".
fn excluded_by(rel: &str, excludes: &[String]) -> bool {
    if excludes.is_empty() {
        return false;
    }
    rel.split('/').any(|part| {
        excludes
            .iter()
            .any(|ex| part.eq_ignore_ascii_case(ex.trim()))
    })
}

fn local_manifest(root: &Path, excludes: &[String]) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            let path = item.path();
            let Ok(meta) = item.metadata() else { continue };
            let name = item.file_name();
            let name = name.to_string_lossy();
            let name = name.as_ref();
            let extra_excluded = excludes
                .iter()
                .any(|ex| name.eq_ignore_ascii_case(ex.trim()));
            if extra_excluded {
                continue;
            }
            if meta.is_dir() {
                // Package caches, build trees and virtual environments churn
                // constantly and would dominate the sync; working files matter.
                if IGNORED_DIRS
                    .iter()
                    .any(|ignored| name.eq_ignore_ascii_case(ignored))
                {
                    continue;
                }
                stack.push(path);
            } else if meta.is_file() {
                let Ok(rel) = path.strip_prefix(root) else {
                    continue;
                };
                let p = rel.to_string_lossy().replace('\\', "/");
                out.push(Entry {
                    p,
                    mtime: meta
                        .modified()
                        .ok()
                        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs_f64())
                        .unwrap_or(0.0),
                    size: meta.len(),
                });
            }
        }
    }
    out
}

/// Validate a path that came from the guest. Linux allows backslashes, colons
/// and other characters in file names that Windows treats as separators or
/// drives; accepting them would let a guest write outside the shared folder.
fn safe_rel_path(rel: &str) -> Option<PathBuf> {
    if rel.is_empty()
        || rel.len() > 4096
        || rel.contains('\\')
        || rel.contains('\0')
        || rel.contains(':')
    {
        return None;
    }
    let path = Path::new(rel);
    if path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::Normal(name) => {
                let s = name.to_string_lossy();
                let lower = s.to_ascii_lowercase();
                // Temp files from either side, ignored churn folders and
                // Windows device names.
                if lower.ends_with(".anyos-tmp")
                    || lower.ends_with(".anyos-tmp.tmp")
                    || IGNORED_DIRS.contains(&lower.as_str())
                    || matches!(
                        lower.as_str(),
                        "con"
                            | "prn"
                            | "aux"
                            | "nul"
                            | "com1"
                            | "com2"
                            | "com3"
                            | "com4"
                            | "com5"
                            | "com6"
                            | "com7"
                            | "com8"
                            | "com9"
                            | "lpt1"
                            | "lpt2"
                            | "lpt3"
                            | "lpt4"
                            | "lpt5"
                            | "lpt6"
                            | "lpt7"
                            | "lpt8"
                            | "lpt9"
                    )
                {
                    return None;
                }
                out.push(name);
            }
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn host_path(host_dir: &Path, rel: &Path) -> PathBuf {
    host_dir.join(rel)
}

fn same_file(a: &Entry, b: &Entry) -> bool {
    a.size == b.size && (a.mtime - b.mtime).abs() <= 0.75
}

fn changed_since(e: &Entry, baseline: &Seen) -> bool {
    e.size != baseline.size || e.mtime > baseline.mtime + 0.75
}

fn conflict_target(host_dir: &Path, rel: &Path) -> PathBuf {
    let stamp = crate::clock::local_stamp();
    let parent = rel.parent().unwrap_or_else(|| Path::new(""));
    let stem = rel.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = rel.extension().and_then(|s| s.to_str());
    let mut n = 0;
    loop {
        let suffix = if n == 0 {
            format!("{stem} (from Linux {stamp})")
        } else {
            format!("{stem} (from Linux {stamp} {n})")
        };
        let name = match ext {
            Some(ext) => format!("{suffix}.{ext}"),
            None => suffix,
        };
        let candidate = host_dir.join(parent).join(name);
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

// ---------------------------------------------------------------------------
// Shared-folder trash, version history and conflict resolver (items 65, 66)
// ---------------------------------------------------------------------------

const TRASH_MAX_ENTRIES: usize = 200;
const TRASH_MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const SYNC_MAX_FILE: u64 = 200 * 1024 * 1024;
const CONFLICT_PREVIEW_BYTES: usize = 128 * 1024;

#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TrashEntry {
    pub id: String,
    pub rel: String,
    pub saved_at: String,
    /// "delete" (file was removed) or "edit" (an older version was replaced).
    pub kind: String,
    /// Which side's version was replaced: "windows" or "linux".
    pub source: String,
    pub size: u64,
}

#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ConflictEntry {
    pub id: String,
    pub original_rel: String,
    pub conflict_rel: String,
    pub created_at: String,
    #[serde(default)]
    pub original_size: u64,
    #[serde(default)]
    pub conflict_size: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct ConflictPair {
    pub entry: ConflictEntry,
    pub original_binary: bool,
    pub conflict_binary: bool,
    pub original_text: Option<String>,
    pub conflict_text: Option<String>,
    pub original_mtime: f64,
    pub conflict_mtime: f64,
}

fn valid_trash_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 96
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn trash_root(vm_id: &str) -> PathBuf {
    store::vm_dir(vm_id).join("trash")
}

fn prune_trash(vm_id: &str) {
    let root = trash_root(vm_id);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return;
    };
    let mut items: Vec<(TrashEntry, PathBuf)> = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(dir.join("meta.json")) else {
            continue;
        };
        let Ok(meta) = serde_json::from_str::<TrashEntry>(&raw) else {
            continue;
        };
        if valid_trash_id(&meta.id) && dir.join("file").is_file() {
            items.push((meta, dir));
        }
    }
    items.sort_by(|a, b| {
        b.0.saved_at
            .cmp(&a.0.saved_at)
            .then_with(|| b.0.id.cmp(&a.0.id))
    });
    let mut kept_bytes = 0u64;
    for (index, (meta, dir)) in items.into_iter().enumerate() {
        let fits =
            index < TRASH_MAX_ENTRIES && kept_bytes.saturating_add(meta.size) <= TRASH_MAX_BYTES;
        if fits {
            kept_bytes = kept_bytes.saturating_add(meta.size);
        } else {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

fn save_trash_bytes(
    vm_id: &str,
    rel: &str,
    kind: &str,
    source: &str,
    bytes: &[u8],
) -> Result<TrashEntry, String> {
    if bytes.len() as u64 > SYNC_MAX_FILE {
        return Err("file is larger than the 200 MB history limit".into());
    }
    let root = trash_root(vm_id);
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let id = format!(
        "{}-{}",
        crate::clock::local_stamp(),
        &uuid::Uuid::new_v4().simple().to_string()[..8]
    );
    let dir = root.join(&id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let meta = TrashEntry {
        id: id.clone(),
        rel: rel.to_string(),
        saved_at: crate::clock::utc_rfc3339(),
        kind: kind.to_string(),
        source: source.to_string(),
        size: bytes.len() as u64,
    };
    let write = (|| -> Result<(), String> {
        std::fs::write(dir.join("file"), bytes).map_err(|e| e.to_string())?;
        std::fs::write(
            dir.join("meta.json"),
            serde_json::to_string_pretty(&meta).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    if let Err(e) = write {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    prune_trash(vm_id);
    Ok(meta)
}

fn snapshot_host_file(vm_id: &str, rel: &Path, kind: &str, source: &str) -> Result<(), String> {
    let host_dir = store::load(vm_id).map_err(|e| e.to_string())?.share_dir();
    let path = host_path(&host_dir, rel);
    let meta = std::fs::metadata(&path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > SYNC_MAX_FILE {
        return Ok(());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let rel_s = rel.to_string_lossy().replace('\\', "/");
    save_trash_bytes(vm_id, &rel_s, kind, source, &bytes).map(|_| ())
}

#[allow(clippy::too_many_arguments)]
async fn snapshot_remote(
    vm_id: &str,
    http: &reqwest::Client,
    base: &str,
    token: &str,
    e: &Entry,
    rel: &Path,
    kind: &str,
    source: &str,
) -> Result<(), String> {
    if e.size > SYNC_MAX_FILE {
        return Ok(());
    }
    let res = http
        .get(format!("{base}/file"))
        .query(&[("p", &e.p)])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }
    let bytes = res.bytes().await.map_err(|err| err.to_string())?;
    let rel_s = rel.to_string_lossy().replace('\\', "/");
    save_trash_bytes(vm_id, &rel_s, kind, source, &bytes).map(|_| ())
}

fn conflicts_path(vm_id: &str) -> PathBuf {
    store::vm_dir(vm_id).join("conflicts.json")
}

fn load_conflicts(vm_id: &str) -> Vec<ConflictEntry> {
    std::fs::read_to_string(conflicts_path(vm_id))
        .ok()
        .and_then(|raw| serde_json::from_str::<Vec<ConflictEntry>>(&raw).ok())
        .unwrap_or_default()
}

fn save_conflicts(vm_id: &str, list: &[ConflictEntry]) {
    if let Ok(json) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(conflicts_path(vm_id), json);
    }
}

fn record_conflict(vm_id: &str, original_rel: &str, conflict_rel: &str) {
    let mut list = load_conflicts(vm_id);
    if list
        .iter()
        .any(|c| c.original_rel == original_rel && c.conflict_rel == conflict_rel)
    {
        return;
    }
    list.push(ConflictEntry {
        id: uuid::Uuid::new_v4().simple().to_string(),
        original_rel: original_rel.to_string(),
        conflict_rel: conflict_rel.to_string(),
        created_at: crate::clock::utc_rfc3339(),
        original_size: 0,
        conflict_size: 0,
    });
    save_conflicts(vm_id, &list);
}

/// Newest-first list of files saved by the shared-folder trash and version
/// history.
#[tauri::command]
pub fn list_share_trash(vm_id: String) -> Vec<TrashEntry> {
    let root = trash_root(&vm_id);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in entries.flatten() {
        let dir = entry.path();
        if !dir.is_dir() || !dir.join("file").is_file() {
            continue;
        }
        let Ok(raw) = std::fs::read_to_string(dir.join("meta.json")) else {
            continue;
        };
        if let Ok(meta) = serde_json::from_str::<TrashEntry>(&raw) {
            if valid_trash_id(&meta.id) {
                out.push(meta);
            }
        }
    }
    out.sort_by(|a, b| b.saved_at.cmp(&a.saved_at).then_with(|| b.id.cmp(&a.id)));
    out
}

fn restore_name(rel: &str) -> String {
    let path = Path::new(rel);
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = path.extension().and_then(|s| s.to_str());
    let stamp = crate::clock::local_stamp();
    let name = match ext {
        Some(ext) => format!("{stem} (restored {stamp}).{ext}"),
        None => format!("{stem} (restored {stamp})"),
    };
    match parent {
        Some(parent) => parent.join(name).to_string_lossy().replace('\\', "/"),
        None => name,
    }
}

/// Restore a file from the shared-folder trash back into the Windows folder.
/// If the original path is occupied, the restored copy gets a timestamped
/// name instead of overwriting the newer file. The running sync loop then
/// sends it back to Linux on the next tick.
#[tauri::command]
pub fn restore_share_trash(vm_id: String, entry_id: String) -> Result<String, String> {
    if !valid_trash_id(&entry_id) {
        return Err("Invalid trash entry.".into());
    }
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    let dir = trash_root(&vm_id).join(&entry_id);
    let raw = std::fs::read_to_string(dir.join("meta.json"))
        .map_err(|_| "That trash entry no longer exists.".to_string())?;
    let meta: TrashEntry = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let safe = safe_rel_path(&meta.rel).ok_or("That trash entry has an unsafe path.")?;
    let bytes = std::fs::read(dir.join("file"))
        .map_err(|e| format!("Could not read the saved version: {e}"))?;
    let host_dir = rec.share_dir();
    let mut target_rel = safe.clone();
    let mut target = host_dir.join(&target_rel);
    if target.exists() {
        let alt = restore_name(&meta.rel);
        target_rel = safe_rel_path(&alt).ok_or("Could not build a safe restore path.")?;
        target = host_dir.join(&target_rel);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(&target, &bytes).map_err(|e| format!("Could not restore the file: {e}"))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    set_mtime(&target, now);
    let _ = std::fs::remove_dir_all(&dir);
    let rel_out = target_rel.to_string_lossy().replace('\\', "/");
    nudge_sync(&vm_id);
    crate::audit::record(
        "share.restore",
        &format!(
            "Restored {} from shared-folder history in {}",
            rel_out, rec.name
        ),
    );
    Ok(format!(
        "Restored {rel_out} ({:.1} KB). It will appear in Linux on the next sync.",
        bytes.len() as f64 / 1024.0
    ))
}

#[tauri::command]
pub fn delete_share_trash_entry(vm_id: String, entry_id: String) -> Result<(), String> {
    if !valid_trash_id(&entry_id) {
        return Err("Invalid trash entry.".into());
    }
    let dir = trash_root(&vm_id).join(&entry_id);
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn clear_share_trash(vm_id: String) -> Result<u32, String> {
    let root = trash_root(&vm_id);
    let mut removed = 0u32;
    if let Ok(entries) = std::fs::read_dir(&root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() && std::fs::remove_dir_all(&path).is_ok() {
                removed += 1;
            }
        }
    }
    Ok(removed)
}

/// Conflicts recorded when both Windows and Linux edited the same file.
/// Entries whose files disappeared are pruned.
#[tauri::command]
pub fn list_share_conflicts(vm_id: String) -> Vec<ConflictEntry> {
    let Ok(rec) = store::load(&vm_id) else {
        return Vec::new();
    };
    let host_dir = rec.share_dir();
    let mut list = load_conflicts(&vm_id);
    let before = list.len();
    list.retain(|c| {
        safe_rel_path(&c.original_rel).is_some()
            && safe_rel_path(&c.conflict_rel).is_some()
            && host_dir.join(&c.original_rel).is_file()
            && host_dir.join(&c.conflict_rel).is_file()
    });
    if list.len() != before {
        save_conflicts(&vm_id, &list);
    }
    for c in &mut list {
        c.original_size = std::fs::metadata(host_dir.join(&c.original_rel))
            .map(|m| m.len())
            .unwrap_or(0);
        c.conflict_size = std::fs::metadata(host_dir.join(&c.conflict_rel))
            .map(|m| m.len())
            .unwrap_or(0);
    }
    list.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    list
}

fn preview_path(path: &Path) -> (bool, Option<String>, f64) {
    let mtime = std::fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    let meta_len = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let Ok(mut file) = std::fs::File::open(path) else {
        return (false, None, mtime);
    };
    let mut buf = vec![0u8; CONFLICT_PREVIEW_BYTES.min(meta_len as usize)];
    let mut read = 0usize;
    while read < buf.len() {
        match file.read(&mut buf[read..]) {
            Ok(0) => break,
            Ok(n) => read += n,
            Err(_) => break,
        }
    }
    buf.truncate(read);
    if buf.contains(&0) {
        return (true, None, mtime);
    }
    match String::from_utf8(buf) {
        Ok(mut text) => {
            if meta_len as usize > CONFLICT_PREVIEW_BYTES {
                text.push_str("\n\n[preview truncated - the file is larger]");
            }
            (false, Some(text), mtime)
        }
        Err(_) => (true, None, mtime),
    }
}

/// Texts (or binary flags) for both sides of a conflict, for side-by-side
/// comparison in the Sharing panel.
#[tauri::command]
pub fn read_conflict_pair(vm_id: String, conflict_id: String) -> Result<ConflictPair, String> {
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    let host_dir = rec.share_dir();
    let list = load_conflicts(&vm_id);
    let mut entry = list
        .into_iter()
        .find(|c| c.id == conflict_id)
        .ok_or("That conflict was already resolved or is no longer listed.")?;
    let original = host_dir.join(&entry.original_rel);
    let conflict = host_dir.join(&entry.conflict_rel);
    if !original.is_file() || !conflict.is_file() {
        return Err("One side of this conflict was moved or deleted.".into());
    }
    entry.original_size = std::fs::metadata(&original).map(|m| m.len()).unwrap_or(0);
    entry.conflict_size = std::fs::metadata(&conflict).map(|m| m.len()).unwrap_or(0);
    let (ob, ot, om) = preview_path(&original);
    let (cb, ct, cm) = preview_path(&conflict);
    Ok(ConflictPair {
        entry,
        original_binary: ob,
        conflict_binary: cb,
        original_text: ot,
        conflict_text: ct,
        original_mtime: om,
        conflict_mtime: cm,
    })
}

/// Resolve a recorded conflict: keep both copies, keep the Windows version or
/// keep the Linux version.
#[tauri::command]
pub fn resolve_conflict(
    vm_id: String,
    conflict_id: String,
    action: String,
) -> Result<String, String> {
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    let host_dir = rec.share_dir();
    let mut list = load_conflicts(&vm_id);
    let index = list
        .iter()
        .position(|c| c.id == conflict_id)
        .ok_or("That conflict was already resolved or is no longer listed.")?;
    let entry = list[index].clone();
    let original_rel = safe_rel_path(&entry.original_rel).ok_or("Unsafe conflict path.")?;
    let conflict_rel = safe_rel_path(&entry.conflict_rel).ok_or("Unsafe conflict path.")?;
    let original = host_dir.join(&original_rel);
    let conflict = host_dir.join(&conflict_rel);
    let message = match action.as_str() {
        "keep_both" => {
            if !conflict.is_file() {
                return Err("The Linux copy is missing from this folder.".into());
            }
            format!(
                "Kept both versions: the Windows copy stays in {} and the Linux copy stays as {}.",
                entry.original_rel, entry.conflict_rel
            )
        }
        "keep_windows" => {
            if conflict.exists() {
                std::fs::remove_file(&conflict)
                    .map_err(|e| format!("Could not remove the Linux copy: {e}"))?;
            }
            format!("Kept the Windows version of {}.", entry.original_rel)
        }
        "keep_linux" => {
            if !conflict.is_file() {
                return Err("The Linux copy is missing from this folder.".into());
            }
            if original.is_file() {
                let _ = snapshot_host_file(&vm_id, &original_rel, "edit", "linux");
            }
            if let Some(parent) = original.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&conflict, &original)
                .map_err(|e| format!("Could not replace the Windows copy: {e}"))?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs_f64())
                .unwrap_or(0.0);
            set_mtime(&original, now);
            let _ = std::fs::remove_file(&conflict);
            format!(
                "Kept the Linux version of {} - the previous Windows copy is in Trash & versions.",
                entry.original_rel
            )
        }
        _ => return Err("Unknown conflict action.".into()),
    };
    list.remove(index);
    save_conflicts(&vm_id, &list);
    nudge_sync(&vm_id);
    crate::audit::record(
        "share.conflict",
        &format!(
            "Resolved conflict for {} ({action}) in {}",
            entry.original_rel, rec.name
        ),
    );
    Ok(message)
}

/// One entry in a machine's sync activity log (item 64). Only ticks that
/// changed something (or hit an error) are logged, newest last in the file.
#[derive(Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SyncEvent {
    pub time: String,
    pub sent: u32,
    pub received: u32,
    pub deleted: u32,
    pub conflicts: u32,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub errors: u32,
    pub duration_ms: u64,
}

const SYNC_LOG_LIMIT: usize = 200;

fn activity_log_path(state_path: &Path) -> PathBuf {
    state_path.with_file_name("sync-log.jsonl")
}

fn append_activity(state_path: &Path, event: &SyncEvent) {
    let path = activity_log_path(state_path);
    let mut lines: Vec<String> = std::fs::read_to_string(&path)
        .map(|s| {
            s.lines()
                .filter(|l| !l.trim().is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if let Ok(line) = serde_json::to_string(event) {
        lines.push(line);
    }
    if lines.len() > SYNC_LOG_LIMIT {
        let drop = lines.len() - SYNC_LOG_LIMIT;
        lines.drain(0..drop);
    }
    let mut body = lines.join("\n");
    body.push('\n');
    let _ = std::fs::write(&path, body);
}

/// Newest-first sync activity for a machine (up to `limit` events).
pub fn read_activity(id: &str, limit: usize) -> Vec<SyncEvent> {
    let path = store::vm_dir(id).join("sync-log.jsonl");
    let mut events: Vec<SyncEvent> = std::fs::read_to_string(&path)
        .map(|s| {
            s.lines()
                .filter_map(|l| serde_json::from_str::<SyncEvent>(l).ok())
                .collect()
        })
        .unwrap_or_default();
    events.reverse();
    events.truncate(limit);
    events
}

/// Sync activity log for the Sharing panel.
#[tauri::command]
pub fn sync_activity(id: String, limit: Option<u32>) -> Vec<SyncEvent> {
    read_activity(&id, limit.unwrap_or(20).clamp(1, 200) as usize)
}

fn nudge_slots() -> &'static Mutex<HashSet<String>> {
    static NUDGES: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    NUDGES.get_or_init(Default::default)
}

/// Ask a running sync loop to sync immediately instead of waiting for its
/// timer (used by "Sync now" and after changing sync controls).
pub fn nudge_sync(id: &str) {
    if let Ok(mut set) = nudge_slots().lock() {
        set.insert(id.to_string());
    }
}

fn take_nudge(id: &str) -> bool {
    nudge_slots()
        .lock()
        .map(|mut s| s.remove(id))
        .unwrap_or(false)
}

/// Sync the shared folder right now instead of waiting for the next tick.
#[tauri::command]
pub fn sync_now(id: String) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !crate::vm::record_alive(&rec) {
        return Err(
            "Start the machine first — folder sync only runs while Linux is running.".into(),
        );
    }
    if rec.sync_paused {
        return Err("Folder sync is paused for this machine. Resume it first.".into());
    }
    nudge_sync(&id);
    Ok(())
}

async fn pull_remote_to(
    http: &reqwest::Client,
    base: &str,
    token: &str,
    e: &Entry,
    target: &Path,
) -> Result<u64, String> {
    if e.size > SYNC_MAX_FILE {
        return Err("file is larger than the 200 MB sync limit".into());
    }
    let res = http
        .get(format!("{base}/file"))
        .query(&[("p", &e.p)])
        .bearer_auth(token)
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status()));
    }
    let bytes = res.bytes().await.map_err(|err| err.to_string())?;
    if let Some(parent) = target.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let tmp = target.with_extension("anyos-tmp");
    if std::fs::write(&tmp, &bytes).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("could not write the local copy".into());
    }
    if target.exists() {
        let _ = std::fs::remove_file(target);
    }
    if std::fs::rename(&tmp, target).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err("could not replace the local copy".into());
    }
    set_mtime(target, e.mtime);
    Ok(bytes.len() as u64)
}

async fn pull_remote(
    http: &reqwest::Client,
    base: &str,
    token: &str,
    e: &Entry,
    rel: &Path,
    host_dir: &Path,
    as_conflict: bool,
) -> Result<u64, String> {
    let target = if as_conflict {
        conflict_target(host_dir, rel)
    } else {
        host_path(host_dir, rel)
    };
    pull_remote_to(http, base, token, e, &target).await
}

async fn push_local(
    http: &reqwest::Client,
    base: &str,
    token: &str,
    e: &Entry,
    rel: &Path,
    host_dir: &Path,
) -> Result<u64, String> {
    if e.size > 200 * 1024 * 1024 {
        return Err("file is larger than the 200 MB sync limit".into());
    }
    let body = std::fs::read(host_path(host_dir, rel)).map_err(|err| err.to_string())?;
    let len = body.len() as u64;
    let ok = http
        .put(format!("{base}/file"))
        .query(&[("p", &e.p), ("m", &format!("{:.3}", e.mtime))])
        .bearer_auth(token)
        .body(body)
        .send()
        .await
        .map(|r| r.status().is_success())
        .unwrap_or(false);
    if ok {
        Ok(len)
    } else {
        Err("Linux did not accept the file".into())
    }
}

/// Sleep for the configured sync interval, waking early on "Sync now" or when
/// the person pauses syncing.
async fn wait_for_next(id: &str, interval_secs: u64) {
    let mut waited = 0u64;
    while waited < interval_secs * 1000 {
        if take_nudge(id) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        waited += 500;
        if waited % 1000 == 0 {
            if let Ok(rec) = store::load(id) {
                if rec.sync_paused {
                    return;
                }
            }
        }
    }
    let _ = take_nudge(id);
}

/// Keep a machine's `~/AnyOS` and its Windows folder in step.
///
/// Polling a manifest is deliberate: it needs no inotify plumbing, survives a
/// guest reboot, and the folder is small enough for a short cadence to be
/// free. The controls (paused, interval, extra excludes) and the activity log
/// live beside the machine record, so changes from the UI apply on the next
/// tick without restarting the loop.
#[allow(clippy::too_many_arguments)]
pub async fn sync_loop(
    id: String,
    agent_port: u16,
    token: String,
    host_dir: PathBuf,
    monitor_port: u16,
    pid: u32,
    pid_start: u64,
    state_path: PathBuf,
) {
    let generation = next_sync_generation();
    if let Ok(mut slots) = sync_slots().lock() {
        slots.insert(id.clone(), generation);
    }
    let slot = SyncSlot {
        id: id.clone(),
        generation,
    };
    // A file can take a moment, but a suspended or stopped machine must not
    // hold the loop for minutes; short timeouts let a new generation take
    // over promptly after a pause or restart.
    let http = client_with_timeout(60);
    let base = format!("http://127.0.0.1:{agent_port}");
    let mut state = load_state(&state_path);

    // Let the guest finish booting before the first manifest request.
    tokio::time::sleep(Duration::from_secs(3)).await;

    loop {
        if !slot.is_current() || !crate::vm::machine_alive(monitor_port, pid, pid_start) {
            return;
        }
        let Ok(rec) = store::load(&id) else {
            return;
        };
        if rec.sync_paused || rec.suspended {
            // Paused from the AnyOS UI or by idle/battery suspend: keep
            // checking liveness, do no network I/O while the CPU is paused.
            tokio::time::sleep(Duration::from_millis(800)).await;
            continue;
        }
        let interval = rec.sync_interval_secs.clamp(2, 60) as u64;
        let excludes = rec.sync_excludes.clone();
        let _ = std::fs::create_dir_all(&host_dir);

        let tick_started = std::time::Instant::now();
        let mut sent = 0u32;
        let mut received = 0u32;
        let mut deleted = 0u32;
        let mut conflicts = 0u32;
        let mut bytes_sent = 0u64;
        let mut bytes_received = 0u64;
        let mut errors = 0u32;

        let remote = match http
            .get(format!("{base}/sync"))
            .bearer_auth(&token)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => match res.json::<Manifest>().await {
                Ok(m) => m.files,
                Err(_) => {
                    wait_for_next(&id, interval).await;
                    continue;
                }
            },
            _ => {
                wait_for_next(&id, interval).await;
                continue;
            }
        };

        let local = local_manifest(&host_dir, &excludes);
        let mut local_by: std::collections::HashMap<String, Entry> = Default::default();
        for e in &local {
            if safe_rel_path(&e.p).is_some()
                && !e.p.ends_with(".anyos-tmp")
                && !excluded_by(&e.p, &excludes)
            {
                local_by.insert(e.p.clone(), e.clone());
            }
        }
        let mut remote_by: std::collections::HashMap<String, Entry> = Default::default();
        for e in &remote {
            if safe_rel_path(&e.p).is_some()
                && !e.p.ends_with(".anyos-tmp")
                && !excluded_by(&e.p, &excludes)
            {
                remote_by.insert(e.p.clone(), e.clone());
            }
        }

        let mut paths = std::collections::BTreeSet::new();
        paths.extend(local_by.keys().cloned());
        paths.extend(remote_by.keys().cloned());
        paths.extend(state.files.keys().cloned());

        for path in paths {
            let Some(rel) = safe_rel_path(&path) else {
                continue;
            };
            if excluded_by(&path, &excludes) {
                continue;
            }
            let l = local_by.get(&path);
            let r = remote_by.get(&path);
            let baseline = state.files.get(&path);
            let share_mode = store::normalize_share_mode(&rec.share_mode);
            let readonly_linux = share_mode == "readonly-linux";
            let readonly_windows = share_mode == "readonly-windows";

            match (l, r) {
                (Some(l), Some(r)) => {
                    if same_file(l, r) {
                        continue;
                    }
                    if readonly_linux {
                        // Windows is the writer: Linux edits are replaced by
                        // the Windows copy (the older Linux copy is history).
                        if baseline.is_some() {
                            let _ = snapshot_remote(
                                &id, &http, &base, &token, r, &rel, "edit", "windows",
                            )
                            .await;
                        }
                        match push_local(&http, &base, &token, l, &rel, &host_dir).await {
                            Ok(n) => {
                                sent += 1;
                                bytes_sent += n;
                            }
                            Err(_) => errors += 1,
                        }
                        continue;
                    }
                    if readonly_windows {
                        // Linux is the writer: Windows edits are reverted to
                        // the Linux copy, keeping the Windows version in history.
                        let _ = snapshot_host_file(&id, &rel, "edit", "linux");
                        match pull_remote(&http, &base, &token, r, &rel, &host_dir, false).await {
                            Ok(n) => {
                                received += 1;
                                bytes_received += n;
                            }
                            Err(_) => errors += 1,
                        }
                        continue;
                    }
                    let l_changed = baseline.map(|b| changed_since(l, b)).unwrap_or(false);
                    let r_changed = baseline.map(|b| changed_since(r, b)).unwrap_or(false);
                    if l_changed && r_changed {
                        // Both sides edited the same file. Keep the Windows
                        // copy, preserve the Linux copy as a conflict file
                        // instead of silently throwing either edit away, and
                        // record the pair for the conflict resolver UI.
                        conflicts += 1;
                        let conflict_path = conflict_target(&host_dir, &rel);
                        match pull_remote_to(&http, &base, &token, r, &conflict_path).await {
                            Ok(n) => {
                                received += 1;
                                bytes_received += n;
                                let original_rel = rel.to_string_lossy().replace('\\', "/");
                                let conflict_rel = conflict_path
                                    .strip_prefix(&host_dir)
                                    .map(|p| p.to_string_lossy().replace('\\', "/"))
                                    .unwrap_or_default();
                                if !conflict_rel.is_empty() {
                                    record_conflict(&id, &original_rel, &conflict_rel);
                                }
                            }
                            Err(_) => errors += 1,
                        }
                        match push_local(&http, &base, &token, l, &rel, &host_dir).await {
                            Ok(n) => {
                                sent += 1;
                                bytes_sent += n;
                            }
                            Err(_) => errors += 1,
                        }
                    } else if r.mtime > l.mtime + 0.5 {
                        // The Linux copy replaces the Windows copy: keep the
                        // older Windows version in history first.
                        let _ = snapshot_host_file(&id, &rel, "edit", "linux");
                        match pull_remote(&http, &base, &token, r, &rel, &host_dir, false).await {
                            Ok(n) => {
                                received += 1;
                                bytes_received += n;
                            }
                            Err(_) => errors += 1,
                        }
                    } else {
                        // The Windows copy replaces the Linux copy: keep the
                        // older Linux version in history first (only when the
                        // file already had a sync baseline).
                        if baseline.is_some() {
                            let _ = snapshot_remote(
                                &id, &http, &base, &token, r, &rel, "edit", "windows",
                            )
                            .await;
                        }
                        match push_local(&http, &base, &token, l, &rel, &host_dir).await {
                            Ok(n) => {
                                sent += 1;
                                bytes_sent += n;
                            }
                            Err(_) => errors += 1,
                        }
                    }
                }
                (Some(l), None) => {
                    if let Some(b) = baseline {
                        if !changed_since(l, b) {
                            // Deleted in Linux while unchanged on Windows.
                            if readonly_linux {
                                // Linux is read-only: restore the file there
                                // from the Windows copy instead of deleting it.
                                match push_local(&http, &base, &token, l, &rel, &host_dir).await {
                                    Ok(n) => {
                                        sent += 1;
                                        bytes_sent += n;
                                    }
                                    Err(_) => errors += 1,
                                }
                                continue;
                            }
                            let _ = snapshot_host_file(&id, &rel, "delete", "linux");
                            let target = host_path(&host_dir, &rel);
                            if std::fs::remove_file(&target).is_ok() {
                                remove_empty_parents(&host_dir, target.parent());
                                deleted += 1;
                            }
                            continue;
                        }
                    }
                    if readonly_windows {
                        if baseline.is_some() {
                            // Linux (the writer) deleted the file; it cannot
                            // be resurrected from a Windows edit.
                            let _ = snapshot_host_file(&id, &rel, "delete", "windows");
                            let target = host_path(&host_dir, &rel);
                            if std::fs::remove_file(&target).is_ok() {
                                remove_empty_parents(&host_dir, target.parent());
                                deleted += 1;
                            }
                        }
                        // A new Windows-only file is not sent in read-only mode.
                        continue;
                    }
                    // New or edited on Windows (possibly while deleted in Linux).
                    match push_local(&http, &base, &token, l, &rel, &host_dir).await {
                        Ok(n) => {
                            sent += 1;
                            bytes_sent += n;
                        }
                        Err(_) => errors += 1,
                    }
                }
                (None, Some(r)) => {
                    if let Some(b) = baseline {
                        if !changed_since(r, b) {
                            // Deleted on Windows while unchanged in Linux.
                            if readonly_windows {
                                // Windows is read-only: bring the file back
                                // from Linux instead of deleting it there.
                                match pull_remote(&http, &base, &token, r, &rel, &host_dir, false)
                                    .await
                                {
                                    Ok(n) => {
                                        received += 1;
                                        bytes_received += n;
                                    }
                                    Err(_) => errors += 1,
                                }
                                continue;
                            }
                            // Save the Linux copy before removing it, so it
                            // can be restored from history.
                            let _ = snapshot_remote(
                                &id, &http, &base, &token, r, &rel, "delete", "windows",
                            )
                            .await;
                            let ok = http
                                .delete(format!("{base}/file"))
                                .query(&[("p", &path)])
                                .bearer_auth(&token)
                                .send()
                                .await
                                .map(|resp| resp.status().is_success())
                                .unwrap_or(false);
                            if ok {
                                deleted += 1;
                            } else {
                                errors += 1;
                            }
                            continue;
                        }
                    }
                    if readonly_linux {
                        if baseline.is_some() {
                            // Windows (the writer) deleted the file; a Linux
                            // edit cannot bring it back.
                            let _ = snapshot_remote(
                                &id, &http, &base, &token, r, &rel, "delete", "windows",
                            )
                            .await;
                            let ok = http
                                .delete(format!("{base}/file"))
                                .query(&[("p", &path)])
                                .bearer_auth(&token)
                                .send()
                                .await
                                .map(|resp| resp.status().is_success())
                                .unwrap_or(false);
                            if ok {
                                deleted += 1;
                            } else {
                                errors += 1;
                            }
                        }
                        // A new Linux-only file is not sent in read-only mode.
                        continue;
                    }
                    // New or edited in Linux (possibly while deleted on Windows).
                    match pull_remote(&http, &base, &token, r, &rel, &host_dir, false).await {
                        Ok(n) => {
                            received += 1;
                            bytes_received += n;
                        }
                        Err(_) => errors += 1,
                    }
                }
                (None, None) => {}
            }
        }

        // Remember only files that actually exist on BOTH sides now. A file
        // that is still waiting to be uploaded (for example a conflict copy)
        // must not enter the baseline yet, otherwise the next tick would think
        // Linux deleted it and remove it.
        let remote_after = match http
            .get(format!("{base}/sync"))
            .bearer_auth(&token)
            .send()
            .await
        {
            Ok(res) if res.status().is_success() => match res.json::<Manifest>().await {
                Ok(m) => m.files,
                Err(_) => {
                    wait_for_next(&id, interval).await;
                    continue;
                }
            },
            _ => {
                wait_for_next(&id, interval).await;
                continue;
            }
        };
        let remote_names: std::collections::HashSet<String> = remote_after
            .into_iter()
            .map(|e| e.p)
            .filter(|p| safe_rel_path(p).is_some() && !excluded_by(p, &excludes))
            .collect();
        let after = local_manifest(&host_dir, &excludes);
        state.files = after
            .into_iter()
            .filter(|e| safe_rel_path(&e.p).is_some() && remote_names.contains(&e.p))
            .map(|e| {
                (
                    e.p.clone(),
                    Seen {
                        mtime: e.mtime,
                        size: e.size,
                    },
                )
            })
            .collect();
        save_state(&state_path, &state);

        // Auto-export guest screenshots (item 68) from <share>/Screenshots
        // into Windows Pictures\AnyOS. Checks the setting itself; errors here
        // must never stop folder syncing.
        let _ = crate::screenshots::export_from_share(&host_dir, false);

        if sent + received + deleted + conflicts + errors > 0 {
            append_activity(
                &state_path,
                &SyncEvent {
                    time: crate::clock::utc_rfc3339(),
                    sent,
                    received,
                    deleted,
                    conflicts,
                    bytes_sent,
                    bytes_received,
                    errors,
                    duration_ms: tick_started.elapsed().as_millis() as u64,
                },
            );
        }
        wait_for_next(&id, interval).await;
    }
}

fn remove_empty_parents(root: &Path, start: Option<&Path>) {
    let mut current = start.map(Path::to_path_buf);
    while let Some(dir) = current {
        if dir == root || !dir.starts_with(root) {
            break;
        }
        if std::fs::remove_dir(&dir).is_err() {
            break;
        }
        current = dir.parent().map(Path::to_path_buf);
    }
}

#[derive(Serialize, serde::Deserialize, Clone, Debug, Default)]
pub struct AgentNotices {
    #[serde(default)]
    pub reboot_required: bool,
    #[serde(default)]
    pub updates: u32,
    #[serde(default)]
    pub failed_units: u32,
}

pub async fn notices(port: u16, token: &str) -> Option<AgentNotices> {
    let res = client()
        .get(format!("http://127.0.0.1:{port}/notices"))
        .bearer_auth(token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    res.json::<AgentNotices>().await.ok()
}

#[tauri::command]
pub async fn agent_notices(id: String) -> Result<Option<AgentNotices>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.agent_port == 0 || rec.agent_token.is_empty() {
        return Ok(None);
    }
    Ok(notices(rec.agent_port, &rec.agent_token).await)
}

/// Replace the machine's agent token with a fresh one and restart the guest
/// agent. The old token stops working immediately; running folder sync is
/// restarted with the new token.
#[tauri::command]
pub async fn rotate_agent_token(id: String) -> Result<String, String> {
    let mut rec = store::load(&id).map_err(|e| e.to_string())?;
    if !crate::vm::record_alive(&rec) {
        return Err("Start the machine first - the agent runs inside Linux.".into());
    }
    if rec.agent_port == 0 {
        return Err("This machine has no agent yet.".into());
    }
    let old_token = rec.agent_token.clone();
    let new_token = uuid::Uuid::new_v4().simple().to_string();
    rec.agent_token = new_token.clone();
    store::save(&rec).map_err(|e| e.to_string())?;

    let ssh = rec.ssh_port;
    let user = rec.user();
    let token = new_token.clone();
    let agent_port = rec.agent_port;
    let monitor = rec.monitor_port;
    let pid = rec.pid;
    let pid_start = rec.pid_start;
    let host_dir = rec.share_dir();
    let state_path = store::vm_dir(&id).join("sync-state.json");
    let name = rec.name.clone();
    let install_id = id.clone();

    let installed = tauri::async_runtime::spawn_blocking(move || install(ssh, &user, &token))
        .await
        .map_err(|e| e.to_string())?;
    if !installed {
        if let Ok(mut r) = store::load(&install_id) {
            r.agent_token = old_token;
            let _ = store::save(&r);
        }
        return Err(
            "The guest agent did not restart with the new token; the old token was kept.".into(),
        );
    }
    let ok_user = rec.user();
    let _ = crate::vm::ensure_share_pub(rec.ssh_port, &ok_user);
    tauri::async_runtime::spawn(sync_loop(
        id, agent_port, new_token, host_dir, monitor, pid, pid_start, state_path,
    ));
    crate::audit::record(
        "agent.rotate",
        &format!("Rotated the guest agent token for {name}"),
    );
    Ok("Agent token rotated. The old token no longer works and folder sync was restarted.".into())
}

/// Re-install the agent and restart the folder sync. Used by the app to
/// self-heal a machine whose agent stopped answering.
#[tauri::command]
pub fn agent_reinstall(id: String) -> Result<(), String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !crate::vm::record_alive(&rec) {
        return Err("machine is not running".into());
    }
    if rec.agent_token.is_empty() || rec.agent_port == 0 {
        return Err("machine has no agent yet".into());
    }
    let ssh = rec.ssh_port;
    let user = rec.user();
    let token = rec.agent_token.clone();
    let agent_port = rec.agent_port;
    let monitor = rec.monitor_port;
    let pid = rec.pid;
    let pid_start = rec.pid_start;
    let host_dir = rec.share_dir();
    let state_path = store::vm_dir(&id).join("sync-state.json");

    std::thread::spawn(move || {
        if crate::vm::ensure_share_pub(ssh, &user) {
            let _ = install(ssh, &user, &token);
        }
        tauri::async_runtime::spawn(sync_loop(
            id, agent_port, token, host_dir, monitor, pid, pid_start, state_path,
        ));
    });
    Ok(())
}

/// Reinstall the guest agent on a running machine and wait until it answers
/// again. Unlike `agent_reinstall` (which heals in the background), this is
/// the explicit repair action and reports whether the agent really came back.
pub async fn repair_agent(id: String) -> Result<String, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !crate::vm::record_alive(&rec) {
        return Err("Start the machine first — the agent runs inside Linux.".into());
    }
    if rec.safe_mode {
        return Err(
            "This machine is running in Safe mode (shared-folder sync is off). Stop it and start it normally first."
                .into(),
        );
    }
    if rec.agent_token.is_empty() || rec.agent_port == 0 {
        return Err("This machine has no agent yet.".into());
    }
    let ssh = rec.ssh_port;
    let user = rec.user();
    let token = rec.agent_token.clone();
    let agent_port = rec.agent_port;
    let monitor = rec.monitor_port;
    let pid = rec.pid;
    let pid_start = rec.pid_start;
    let host_dir = rec.share_dir();
    let state_path = store::vm_dir(&id).join("sync-state.json");
    let name = rec.name.clone();
    let loop_id = id.clone();
    let installed = tauri::async_runtime::spawn_blocking(move || {
        crate::vm::ensure_share_pub(ssh, &user);
        install(ssh, &user, &token)
    })
    .await
    .map_err(|e| e.to_string())?;
    if !installed {
        return Err("The guest agent could not be reinstalled. The machine may still be starting — try again in a moment.".into());
    }
    tauri::async_runtime::spawn(sync_loop(
        loop_id,
        agent_port,
        rec.agent_token.clone(),
        host_dir,
        monitor,
        pid,
        pid_start,
        state_path,
    ));
    for _ in 0..12 {
        if health_quick(agent_port, &rec.agent_token).await.is_some() {
            return Ok(format!(
                "Guest agent reinstalled on {name} and answering again. Shared-folder sync restarted."
            ));
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    Err("The agent was reinstalled but is not answering yet. Give Linux a few seconds, then run the self-test again.".into())
}

#[tauri::command]
pub async fn agent_health(id: String) -> Result<Option<AgentHealth>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.agent_port == 0 || rec.agent_token.is_empty() {
        return Ok(None);
    }
    Ok(health(rec.agent_port, &rec.agent_token).await)
}

#[cfg(test)]
mod tests {
    use super::safe_rel_path;
    use std::path::PathBuf;

    #[test]
    fn guest_paths_cannot_escape_the_shared_folder() {
        assert_eq!(
            safe_rel_path("notes/todo.txt"),
            Some(PathBuf::from("notes").join("todo.txt"))
        );
        assert!(safe_rel_path("../secret.txt").is_none());
        assert!(safe_rel_path("notes/../../secret.txt").is_none());
        assert!(safe_rel_path("..\\..\\secret.txt").is_none());
        assert!(safe_rel_path("C:/Windows/win.ini").is_none());
        assert!(safe_rel_path("/etc/passwd").is_none());
        assert!(safe_rel_path("dir\\file.txt").is_none());
        assert!(safe_rel_path("").is_none());
    }

    #[test]
    fn temporary_and_reserved_names_are_ignored() {
        assert!(safe_rel_path("file.anyos-tmp").is_none());
        assert!(safe_rel_path("CON").is_none());
        assert!(safe_rel_path("nested/NUL").is_none());
        assert!(safe_rel_path(".git/config").is_none());
        assert!(safe_rel_path("project/node_modules/x.js").is_none());
        for ignored in super::IGNORED_DIRS {
            assert!(
                safe_rel_path(&format!("project/{ignored}/file.txt")).is_none(),
                "{ignored} should be ignored"
            );
        }
        assert!(safe_rel_path("notes/__pycache__/x.pyc").is_none());
        assert!(safe_rel_path("src/target/release/app").is_none());
        // Ordinary files and folders still pass.
        assert_eq!(
            safe_rel_path("src/main.py"),
            Some(std::path::PathBuf::from("src").join("main.py"))
        );
    }

    #[test]
    fn extra_sync_excludes_match_whole_path_components() {
        let ex = vec!["build".to_string(), "Footage".to_string()];
        assert!(super::excluded_by("build/out.bin", &ex));
        assert!(super::excluded_by("src/build/out.bin", &ex));
        assert!(super::excluded_by("Work/footage/clip.mp4", &ex));
        assert!(!super::excluded_by("builder.txt", &ex));
        assert!(!super::excluded_by("notes.md", &ex));
        assert!(!super::excluded_by("anything", &[]));
    }

    #[test]
    fn guest_agent_ignores_the_same_churn_folders() {
        let src = include_str!("../agent/anyos-agent.py");
        for ignored in super::IGNORED_DIRS {
            assert!(
                src.contains(&format!("\"{ignored}\"")),
                "agent.py missing ignored folder {ignored}"
            );
        }
        assert!(src.contains("path is inside an ignored folder"));
    }
}
