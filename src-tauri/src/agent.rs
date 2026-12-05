use crate::store;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;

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
    agent_port: u16,
    token: String,
    host_dir: PathBuf,
    monitor_port: u16,
) {
    let http = client();
    let base = format!("http://127.0.0.1:{agent_port}");
    let mut last_error = false;

    loop {
        if monitor_port == 0 || !crate::vm::monitor_alive(monitor_port) {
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
                .query(&[("p", &e.p)])
                .bearer_auth(&token)
                .body(body)
                .send()
                .await;
        }
    }
}

#[tauri::command]
pub async fn agent_health(id: String) -> Result<Option<AgentHealth>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if rec.agent_port == 0 || rec.agent_token.is_empty() {
        return Ok(None);
    }
    Ok(health(rec.agent_port, &rec.agent_token).await)
}

