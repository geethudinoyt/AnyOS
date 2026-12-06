use crate::store;
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

/// Which machines already have a sync loop. Self-healing can ask for a
/// reinstall while a loop is running; two loops would fight over the same
/// files, so the second one exits immediately.
fn sync_slots() -> &'static Mutex<HashSet<String>> {
    static SLOTS: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SLOTS.get_or_init(Default::default)
}

struct SyncSlot(String);

impl Drop for SyncSlot {
    fn drop(&mut self) {
        if let Ok(mut slots) = sync_slots().lock() {
            slots.remove(&self.0);
        }
    }
}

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
  if curl -fsS -H "Authorization: Bearer {token}" http://127.0.0.1:7788/health >/dev/null 2>&1; then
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

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .unwrap_or_default()
}

pub async fn health(port: u16, token: &str) -> Option<AgentHealth> {
    let url = format!("http://127.0.0.1:{port}/health");
    let res = client()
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

fn local_manifest(root: &Path) -> Vec<Entry> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for item in rd.flatten() {
            let path = item.path();
            let Ok(meta) = item.metadata() else { continue };
            if meta.is_dir() {
                // Package caches and git objects churn constantly and would
                // dominate the sync; the working files are what matter.
                let name = item.file_name();
                let name = name.to_string_lossy();
                if name == ".git" || name == "node_modules" || name == "target" {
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

/// Keep a machine's `~/AnyOS` and its Windows folder in step.
///
/// Polling a manifest is deliberate: it needs no inotify plumbing, survives a
/// guest reboot, and the folder is small enough that a 3 s cadence is free.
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
    if !sync_slots()
        .lock()
        .map(|mut s| s.insert(id.clone()))
        .unwrap_or(false)
    {
        return;
    }
    let _slot = SyncSlot(id);
    let http = client();
    let base = format!("http://127.0.0.1:{agent_port}");
    let mut last_error = false;
    let mut state = load_state(&state_path);

    loop {
        if !crate::vm::machine_alive(monitor_port, pid, pid_start) {
            return;
        }
        std::thread::sleep(Duration::from_secs(3));

        let remote = match http
            .get(format!("{base}/sync"))
            .bearer_auth(&token)
            .send()
            .await
        {
            Ok(res) => match res.json::<Manifest>().await {
                Ok(m) => m.files,
                Err(_) => continue,
            },
            Err(_) => {
                if !last_error {
                    last_error = true;
                }
                continue;
            }
        };
        last_error = false;

        let local = local_manifest(&host_dir);
        let mut local_by: std::collections::HashMap<&str, &Entry> = Default::default();
        for e in &local {
            local_by.insert(e.p.as_str(), e);
        }
        let mut remote_by: std::collections::HashMap<&str, &Entry> = Default::default();
        for e in &remote {
            remote_by.insert(e.p.as_str(), e);
        }

        // Deletions: a path we have seen before, now missing on one side while
        // still present and untouched on the other, was deleted by the user.
        // Unchanged means "same size and not newer than what we last synced" —
        // an edited-then-deleted file is treated as an edit and resurrected.
        if !state.files.is_empty() && !remote.is_empty() && !local.is_empty() {
            let mut deleted = 0;
            for (path, seen) in state.files.clone() {
                if deleted >= 200 {
                    break;
                }
                let l = local_by.get(path.as_str());
                let r = remote_by.get(path.as_str());
                let unchanged = |m: f64, size: u64| size == seen.size && m <= seen.mtime + 1.0;
                match (l, r) {
                    (Some(l), None) if unchanged(l.mtime, l.size) => {
                        let target =
                            host_dir.join(path.replace('/', std::path::MAIN_SEPARATOR_STR));
                        if std::fs::remove_file(&target).is_ok() {
                            deleted += 1;
                        }
                    }
                    (None, Some(r)) if unchanged(r.mtime, r.size) => {
                        let _ = http
                            .delete(format!("{base}/file"))
                            .query(&[("p", &path)])
                            .bearer_auth(&token)
                            .send()
                            .await;
                        deleted += 1;
                    }
                    _ => {}
                }
            }
        }

        // Guest -> host
        for e in &remote {
            if e.size > 200 * 1024 * 1024 {
                continue;
            }
            let pull = match local_by.get(e.p.as_str()) {
                None => true,
                Some(l) => e.mtime > l.mtime + 0.5,
            };
            if !pull {
                continue;
            }
            let Ok(res) = http
                .get(format!("{base}/file"))
                .query(&[("p", &e.p)])
                .bearer_auth(&token)
                .send()
                .await
            else {
                continue;
            };
            let Ok(bytes) = res.bytes().await else { continue };
            let target = host_dir.join(e.p.replace('/', std::path::MAIN_SEPARATOR_STR));
            if let Some(parent) = target.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let tmp = target.with_extension("anyos-tmp");
            if std::fs::write(&tmp, &bytes).is_ok() {
                let _ = std::fs::rename(&tmp, &target);
                set_mtime(&target, e.mtime);
            }
        }

        // Host -> guest
        for e in &local {
            if e.size > 200 * 1024 * 1024 {
                continue;
            }
            let push = match remote_by.get(e.p.as_str()) {
                None => true,
                Some(r) => e.mtime > r.mtime + 0.5,
            };
            if !push {
                continue;
            }
            let Ok(body) = std::fs::read(host_dir.join(e.p.replace('/', std::path::MAIN_SEPARATOR_STR)))
            else {
                continue;
            };
            let _ = http
                .put(format!("{base}/file"))
                .query(&[("p", &e.p), ("m", &format!("{:.3}", e.mtime))])
                .bearer_auth(&token)
                .body(body)
                .send()
                .await;
        }

        // Remember what both sides now hold, so the next tick can tell a
        // deletion from a new file.
        let after = local_manifest(&host_dir);
        state.files = after
            .into_iter()
            .map(|e| (e.p.clone(), Seen { mtime: e.mtime, size: e.size }))
            .collect();
        save_state(&state_path, &state);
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
    let settings = crate::settings::Settings::load();
    let ssh = rec.ssh_port;
    let user = settings.guest_user.clone();
    let token = rec.agent_token.clone();
    let agent_port = rec.agent_port;
    let monitor = rec.monitor_port;
    let pid = rec.pid;
    let pid_start = rec.pid_start;
    let host_dir = settings.share_dir_for(&rec.name);
    let state_path = store::vm_dir(&id).join("sync-state.json");

    std::thread::spawn(move || {
        if crate::vm::ensure_share_pub(ssh, &user) {
            let _ = install(ssh, &user, &token);
        }
        tauri::async_runtime::spawn(sync_loop(
            id,
            agent_port,
            token,
            host_dir,
            monitor,
            pid,
            pid_start,
            state_path,
        ));
    });
    Ok(())
}

#[tauri::command]
pub async fn agent_health(id: String) -> Result<Option<AgentHealth>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.agent_port == 0 || rec.agent_token.is_empty() {
        return Ok(None);
    }
    Ok(health(rec.agent_port, &rec.agent_token).await)
}

