//! End-to-end self-test ("Run self-test", item 103) and per-component repair
//! actions (item 105) for the engine, Workbench, guest agent and shared folders.
//!
//! The self-test is read-only apart from two short-lived probe files that it
//! creates (one on each side of the shared folder) and always removes again.
//! Repairs are confirm-first in the UI, refuse to touch files a running
//! machine is using, and are recorded in the local audit log.

use crate::{agent, audit, bootstrap, insight, qemu, store, vm};
use serde::Serialize;
use std::net::TcpStream;
use std::time::{Duration, Instant};
use tauri::AppHandle;

#[derive(Serialize, Clone, Debug)]
pub struct SelfTestStep {
    pub id: String,
    pub title: String,
    /// pass | warn | fail | skip
    pub status: String,
    pub detail: String,
    pub ms: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct SelfTestReport {
    pub ran_at: String,
    pub vm_id: Option<String>,
    pub vm_name: Option<String>,
    /// pass | attention | failed
    pub overall: String,
    pub summary: String,
    pub passed: usize,
    pub warned: usize,
    pub failed: usize,
    pub skipped: usize,
    pub steps: Vec<SelfTestStep>,
}

fn step(id: &str, title: &str, status: &str, detail: impl Into<String>, ms: u128) -> SelfTestStep {
    SelfTestStep {
        id: id.into(),
        title: title.into(),
        status: status.into(),
        detail: detail.into(),
        ms: ms.min(u64::MAX as u128) as u64,
    }
}

fn resolve_vm(vm_id: Option<String>) -> Result<store::VmRecord, String> {
    if let Some(id) = vm_id {
        return store::load(&id).map_err(|e| e.to_string());
    }
    let all = store::list();
    all.iter()
        .find(|r| r.source_kind == "workbench" && !r.builder && vm::record_alive(r))
        .or_else(|| all.iter().find(|r| !r.builder && vm::record_alive(r)))
        .or_else(|| {
            all.iter()
                .find(|r| r.source_kind == "workbench" && !r.builder)
        })
        .or_else(|| all.iter().find(|r| !r.builder))
        .or_else(|| all.first())
        .cloned()
        .ok_or_else(|| {
            "No Linux machine exists yet. Finish setup or create a machine first.".into()
        })
}

async fn agent_files(http: &reqwest::Client, base: &str, token: &str) -> Option<Vec<String>> {
    let res = http
        .get(format!("{base}/sync"))
        .bearer_auth(token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let value: serde_json::Value = res.json().await.ok()?;
    Some(
        value
            .get("files")?
            .as_array()?
            .iter()
            .filter_map(|f| f.get("p").and_then(|p| p.as_str()).map(str::to_string))
            .collect(),
    )
}

/// Write a file on Windows, wait until it appears inside Linux, then write a
/// reply from inside Linux and wait until it appears on Windows. Both probes
/// are removed afterwards, whatever the outcome.
async fn share_roundtrip(rec: &store::VmRecord, run_id: &str) -> (bool, String) {
    let http = match reqwest::Client::builder()
        .connect_timeout(Duration::from_millis(1500))
        .timeout(Duration::from_secs(8))
        .build()
    {
        Ok(c) => c,
        Err(e) => return (false, format!("Could not create the probe client: {e}")),
    };
    let base = format!("http://127.0.0.1:{}", rec.agent_port);
    let token = rec.agent_token.as_str();
    let host_dir = rec.share_dir();
    if let Err(e) = std::fs::create_dir_all(&host_dir) {
        return (
            false,
            format!("Could not create the shared folder on Windows: {e}"),
        );
    }
    let up_name = format!("selftest-{run_id}.txt");
    let up_token = format!("anyos-selftest-{run_id}");
    let host_up = host_dir.join(&up_name);
    if let Err(e) = std::fs::write(&host_up, &up_token) {
        return (
            false,
            format!("Could not write a probe file to the shared folder on Windows: {e}"),
        );
    }
    let mut to_guest = false;
    for _ in 0..14 {
        tokio::time::sleep(Duration::from_millis(700)).await;
        if let Some(files) = agent_files(&http, &base, token).await {
            if files.iter().any(|p| p == &up_name) {
                to_guest = true;
                break;
            }
        }
    }
    let _ = std::fs::remove_file(&host_up);
    let _ = http
        .delete(format!("{base}/file"))
        .query(&[("p", up_name.as_str())])
        .bearer_auth(token)
        .send()
        .await;

    if !to_guest {
        return (
            false,
            "Windows → Linux did not arrive within 10 seconds. Shared-folder sync may be stopped or the agent is not running.".into(),
        );
    }

    let down_name = format!("selftest-reply-{run_id}.txt");
    let down_token = format!("anyos-selftest-reply-{run_id}");
    let put = http
        .put(format!("{base}/file"))
        .query(&[("p", down_name.as_str())])
        .bearer_auth(token)
        .body(down_token.clone())
        .send()
        .await;
    let put_ok = put.map(|r| r.status().is_success()).unwrap_or(false);
    if !put_ok {
        return (
            false,
            "Linux → Windows probe could not be written inside Linux.".into(),
        );
    }
    let host_down = host_dir.join(&down_name);
    let mut to_host = false;
    for _ in 0..18 {
        tokio::time::sleep(Duration::from_millis(600)).await;
        if let Ok(text) = std::fs::read_to_string(&host_down) {
            if text == down_token {
                to_host = true;
                break;
            }
        }
    }
    let _ = std::fs::remove_file(&host_down);
    let _ = http
        .delete(format!("{base}/file"))
        .query(&[("p", down_name.as_str())])
        .bearer_auth(token)
        .send()
        .await;

    if to_host {
        (
            true,
            format!(
                "Windows → Linux and Linux → Windows both arrived within seconds ({up_name} and {down_name} were cleaned up)."
            ),
        )
    } else {
        (
            false,
            "Linux → Windows did not arrive within 10 seconds. The guest agent can read the folder but folder sync is not pulling files.".into(),
        )
    }
}

fn network_probe(ssh_port: u16, user: &str) -> (bool, String) {
    let script = r#"python3 - <<'PY'
import socket
q = b'\xab\xcd\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x07example\x03com\x00\x00\x01\x00\x01'
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
s.settimeout(3)
try:
    s.sendto(q, ('10.0.2.3', 53))
    data, _ = s.recvfrom(512)
    print('ANYOS_NET_OK', len(data))
except Exception as exc:
    print('ANYOS_NET_FAIL', exc)
PY
ip -4 route 2>/dev/null | head -n 3
echo ANYOS_NET_END
"#;
    let mut output = String::new();
    let finished = vm::ssh_script(ssh_port, user, script, |line| {
        output.push_str(line);
        output.push('\n');
    });
    if output.contains("ANYOS_NET_OK") {
        (
            true,
            "Linux network stack answered (QEMU user-network gateway and DNS reachable).".into(),
        )
    } else if output.contains("default via ") {
        (
            true,
            "Linux has a default route, but the virtual DNS probe did not answer; internet access may be limited.".into(),
        )
    } else if finished {
        (
            false,
            "Linux has no default route inside the virtual network.".into(),
        )
    } else {
        (false, "Could not run the network probe over SSH.".into())
    }
}

/// Run the end-to-end self-test for one machine (or the default Workbench PC).
#[tauri::command]
pub async fn run_self_test(id: Option<String>) -> Result<SelfTestReport, String> {
    let rec = resolve_vm(id)?;
    let mut steps: Vec<SelfTestStep> = Vec::new();
    let started = Instant::now();

    // 1. Engine
    let t = Instant::now();
    let status = qemu::detect();
    if status.found && status.qemu_img.is_some() {
        steps.push(step(
            "engine",
            "Linux engine",
            "pass",
            format!(
                "{} runs from {}",
                status.version.clone().unwrap_or_else(|| "QEMU".into()),
                status
                    .source
                    .clone()
                    .unwrap_or_else(|| status.path.clone().unwrap_or_default())
            ),
            t.elapsed().as_millis(),
        ));
    } else if status.found {
        steps.push(step(
            "engine",
            "Linux engine",
            "fail",
            "The engine runs but qemu-img is missing, so disks cannot be checked or grown. Repair the engine component.",
            t.elapsed().as_millis(),
        ));
    } else {
        steps.push(step(
            "engine",
            "Linux engine",
            "fail",
            "The portable QEMU engine is missing. Run setup or repair the engine component.",
            t.elapsed().as_millis(),
        ));
    }

    // 2. Workbench image + setup content
    let t = Instant::now();
    let workbench = store::workbench_image();
    let wb_size = workbench.metadata().map(|m| m.len()).unwrap_or(0);
    if workbench.is_file() && wb_size > 1024 * 1024 {
        steps.push(step(
            "workbench",
            "AnyOS Workbench",
            "pass",
            format!(
                "{} present ({:.2} GB).",
                workbench
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("workbench"),
                wb_size as f64 / 1024.0 / 1024.0 / 1024.0
            ),
            t.elapsed().as_millis(),
        ));
    } else {
        let workbench_optional = bootstrap::read_setup_choice()
            .map(|c| c.mode != "workbench")
            .unwrap_or(true);
        if workbench_optional {
            steps.push(step(
                "workbench",
                "AnyOS Workbench",
                "skip",
                "Not installed. Pick AnyOS Workbench in the Library for the ready-made desktop; AnyOS Build downloads it on first use if needed.",
                t.elapsed().as_millis(),
            ));
        } else {
            steps.push(step(
                "workbench",
                "AnyOS Workbench",
                "fail",
                "The Workbench image is missing. Repair the Workbench component from Settings → Self-check.",
                t.elapsed().as_millis(),
            ));
        }
    }
    let t = Instant::now();
    let boot = bootstrap::status();
    if boot.ready {
        steps.push(step(
            "content",
            "Setup content",
            "pass",
            format!(
                "All required components are installed and verified (content {}).",
                boot.manifest_version
            ),
            t.elapsed().as_millis(),
        ));
    } else {
        steps.push(step(
            "content",
            "Setup content",
            "warn",
            boot.message.clone().unwrap_or_else(|| {
                "Some required content is missing. Run Settings → Self-check → Repair.".into()
            }),
            t.elapsed().as_millis(),
        ));
    }

    // 3. Acceleration
    let t = Instant::now();
    if status.whpx {
        steps.push(step(
            "acceleration",
            "Hardware acceleration (WHPX)",
            "pass",
            "WHPX is available; machines start with hardware virtualisation.",
            t.elapsed().as_millis(),
        ));
    } else {
        steps.push(step(
            "acceleration",
            "Hardware acceleration (WHPX)",
            "warn",
            "WHPX is not available, so Linux falls back to slow software emulation. Turn on “Windows Hypervisor Platform” in Windows features.",
            t.elapsed().as_millis(),
        ));
    }

    // 4. Free disk space on the data drive
    let t = Instant::now();
    let free_gb = qemu::disk_free_mb(&store::data_dir()) as f64 / 1024.0;
    if free_gb >= 3.0 {
        steps.push(step(
            "host-disk",
            "Windows disk space",
            "pass",
            format!("{free_gb:.1} GB free on the drive holding machines."),
            t.elapsed().as_millis(),
        ));
    } else {
        steps.push(step(
            "host-disk",
            "Windows disk space",
            "warn",
            format!("Only {free_gb:.1} GB free. Free some space or move the AnyOS data folder."),
            t.elapsed().as_millis(),
        ));
    }

    // 5. Machine disk, seed and backing chain
    let t = Instant::now();
    let disk = insight::disk_path_for(&rec);
    let qemu_img = qemu::find_qemu_img();
    let info = qemu_img
        .as_deref()
        .and_then(|qi| insight::qemu_img_info(qi, &disk));
    if !disk.is_file() {
        steps.push(step(
            "machine-disk",
            "Machine disk",
            "fail",
            format!("{}'s disk image is missing from its folder.", rec.name),
            t.elapsed().as_millis(),
        ));
    } else if let Some(info) = &info {
        let backing_ok = info
            .backing
            .as_deref()
            .map(|b| std::path::Path::new(b).is_file())
            .unwrap_or(true);
        if backing_ok {
            steps.push(step(
                "machine-disk",
                "Machine disk",
                "pass",
                format!(
                    "disk.qcow2 is readable ({:.0} MB on disk, {:.0} GB virtual){}.",
                    info.actual_bytes as f64 / 1_048_576.0,
                    info.virtual_bytes as f64 / 1_073_741_824.0,
                    info.backing
                        .as_deref()
                        .map(|b| format!(", backed by {}", insight::file_name_of(b)))
                        .unwrap_or_default()
                ),
                t.elapsed().as_millis(),
            ));
        } else {
            steps.push(step(
                "machine-disk",
                "Machine disk",
                "fail",
                "The backing image this disk depends on is missing. Restore it or restore a machine backup.",
                t.elapsed().as_millis(),
            ));
        }
    } else {
        steps.push(step(
            "machine-disk",
            "Machine disk",
            "warn",
            "The disk exists but qemu-img could not read it (the engine may be missing).",
            t.elapsed().as_millis(),
        ));
    }

    let running = vm::record_alive(&rec);
    if !running {
        for (id, title) in [
            ("display", "Display stream"),
            ("agent", "Guest agent"),
            ("share", "Shared folder round-trip"),
            ("network", "Linux network"),
            ("ports", "Port forwards"),
        ] {
            steps.push(step(
                id,
                title,
                "skip",
                format!("{} is stopped — start it to test the live parts.", rec.name),
                0,
            ));
        }
    } else {
        // 6. Display stream
        let t = Instant::now();
        if rec.use_gl {
            steps.push(step(
                "display",
                "Display stream",
                "pass",
                "Using the native Hardware 3D (GL) presenter window.",
                t.elapsed().as_millis(),
            ));
        } else {
            let addr = format!("127.0.0.1:{}", 5900 + rec.vnc_display);
            let ok = addr
                .parse()
                .ok()
                .and_then(|a| TcpStream::connect_timeout(&a, Duration::from_secs(1)).ok())
                .is_some();
            steps.push(step(
                "display",
                "Display stream",
                if ok { "pass" } else { "fail" },
                if ok {
                    format!("VNC display stream is reachable on {addr}.")
                } else {
                    format!("The display stream at {addr} is not answering. Restart the machine; if it keeps failing, open Tune → Display & 3D.")
                },
                t.elapsed().as_millis(),
            ));
        }

        // 7. Guest agent. Safe mode does not restart the agent, but one that
        // is already installed in the guest still answers, so it is tested.
        let t = Instant::now();
        let health = agent::health(rec.agent_port, &rec.agent_token).await;
        if rec.safe_mode && health.is_none() {
            steps.push(step(
                "agent",
                "Guest agent",
                "skip",
                "No agent answered; Safe mode does not install or restart it.",
                t.elapsed().as_millis(),
            ));
        } else if let Some(h) = &health {
            steps.push(step(
                "agent",
                "Guest agent",
                "pass",
                format!(
                    "{} ({}) answered in {} ms; up {:.0} min.",
                    h.os,
                    h.kernel,
                    t.elapsed().as_millis(),
                    h.uptime / 60.0
                ),
                t.elapsed().as_millis(),
            ));
        } else {
            steps.push(step(
                "agent",
                "Guest agent",
                "fail",
                "The guest agent is not answering. Wait a moment if Linux is still booting; otherwise repair the agent component.",
                t.elapsed().as_millis(),
            ));
        }

        // 8. Shared folder round-trip
        let t = Instant::now();
        if rec.safe_mode {
            steps.push(step(
                "share",
                "Shared folder round-trip",
                "skip",
                "Skipped in Safe mode (shared-folder sync is off).",
                t.elapsed().as_millis(),
            ));
        } else if health.is_none() {
            steps.push(step(
                "share",
                "Shared folder round-trip",
                "skip",
                "The guest agent is not answering, so folder sync cannot be tested.",
                t.elapsed().as_millis(),
            ));
        } else {
            let run_id = &uuid::Uuid::new_v4().simple().to_string()[..8];
            let (ok, detail) = share_roundtrip(&rec, run_id).await;
            steps.push(step(
                "share",
                "Shared folder round-trip",
                if ok { "pass" } else { "fail" },
                detail,
                t.elapsed().as_millis(),
            ));
        }

        // 9. Linux network
        let t = Instant::now();
        if !vm::ssh_ready(rec.ssh_port) {
            steps.push(step(
                "network",
                "Linux network",
                "skip",
                "SSH is not answering yet, so the network probe was skipped.",
                t.elapsed().as_millis(),
            ));
        } else {
            let port = rec.ssh_port;
            let user = rec.user();
            let (ok, detail) =
                tauri::async_runtime::spawn_blocking(move || network_probe(port, &user))
                    .await
                    .map_err(|e| e.to_string())?;
            steps.push(step(
                "network",
                "Linux network",
                if ok { "pass" } else { "fail" },
                detail,
                t.elapsed().as_millis(),
            ));
        }

        // 10. Port forwards
        let t = Instant::now();
        if rec.safe_mode || rec.port_forwards.is_empty() {
            steps.push(step(
                "ports",
                "Port forwards",
                "skip",
                if rec.safe_mode {
                    "Skipped in Safe mode (port forwards are off).".to_string()
                } else {
                    "No port forwards are configured for this machine.".to_string()
                },
                t.elapsed().as_millis(),
            ));
        } else {
            let mut bad: Vec<String> = Vec::new();
            let mut tested = 0usize;
            for rule in &rec.port_forwards {
                if !rule.protocol.eq_ignore_ascii_case("tcp") {
                    continue;
                }
                tested += 1;
                let addr = format!("127.0.0.1:{}", rule.host_port);
                let ok = addr
                    .parse()
                    .ok()
                    .and_then(|a| TcpStream::connect_timeout(&a, Duration::from_millis(600)).ok())
                    .is_some();
                if !ok {
                    bad.push(format!("{}:{}", rule.protocol, rule.host_port));
                }
            }
            if tested == 0 {
                steps.push(step(
                    "ports",
                    "Port forwards",
                    "pass",
                    format!("{} UDP rule(s) configured (UDP forwards cannot be probed without a reply).", rec.port_forwards.len()),
                    t.elapsed().as_millis(),
                ));
            } else if bad.is_empty() {
                steps.push(step(
                    "ports",
                    "Port forwards",
                    "pass",
                    format!("{tested} TCP forward(s) accept connections on 127.0.0.1."),
                    t.elapsed().as_millis(),
                ));
            } else {
                steps.push(step(
                    "ports",
                    "Port forwards",
                    "warn",
                    format!("These forwarded ports are not accepting connections right now: {}. They may have been skipped because Windows had the port busy.", bad.join(", ")),
                    t.elapsed().as_millis(),
                ));
            }
        }
    }

    let passed = steps.iter().filter(|s| s.status == "pass").count();
    let failed = steps.iter().filter(|s| s.status == "fail").count();
    let warned = steps.iter().filter(|s| s.status == "warn").count();
    let skipped = steps.iter().filter(|s| s.status == "skip").count();
    let overall = if failed > 0 {
        "failed"
    } else if warned > 0 {
        "attention"
    } else {
        "pass"
    };
    let summary = if failed > 0 {
        format!(
            "{passed} passed, {failed} failed, {warned} warning(s), {skipped} skipped — see the failed steps below."
        )
    } else if warned > 0 {
        format!("{passed} passed, {warned} warning(s), {skipped} skipped — nothing failed, but check the warnings.")
    } else {
        format!("{passed} passed, {skipped} skipped — everything tested works end to end.")
    };

    let report = SelfTestReport {
        ran_at: chrono::Utc::now().to_rfc3339(),
        vm_id: Some(rec.id.clone()),
        vm_name: Some(rec.name.clone()),
        overall: overall.into(),
        summary: summary.clone(),
        passed,
        warned,
        failed,
        skipped,
        steps,
    };
    let _ = std::fs::create_dir_all(store::data_dir());
    let _ = std::fs::write(
        store::data_dir().join("selftest-last.json"),
        serde_json::to_string_pretty(&report).unwrap_or_default(),
    );
    audit::record(
        "selftest.run",
        &format!(
            "Ran the self-test on {}: {summary} ({} ms)",
            rec.name,
            started.elapsed().as_millis()
        ),
    );
    Ok(report)
}

// ---------------------------------------------------------------------------
// Per-component repair (item 105)
// ---------------------------------------------------------------------------

fn any_machine_running() -> Option<String> {
    store::list()
        .into_iter()
        .find(vm::record_alive)
        .map(|r| r.name)
}

/// Re-download, verify and reinstall the engine or the Workbench image through
/// the normal verified setup pipeline.
pub async fn reinstall_component(app: &AppHandle, component: &str) -> Result<String, String> {
    if let Some(name) = any_machine_running() {
        return Err(format!(
            "Stop {name} first — the {component} files are in use while a Linux machine is running."
        ));
    }
    if bootstrap::setup_busy() {
        return Err(
            "Another setup, update or repair is already running. Wait for it to finish and try again."
                .into(),
        );
    }
    bootstrap::reset_component_marker(component);
    bootstrap::run_setup_exclusive(app, false)
        .await
        .map_err(|e| format!("The repair could not finish: {e}"))?;
    let status = bootstrap::status();
    let found = status.components.iter().find(|c| c.id == component);
    let label = found
        .map(|c| c.name.clone())
        .unwrap_or_else(|| component.to_string());
    match found {
        Some(c) if c.installed => Ok(format!(
            "{label} was downloaded, verified and reinstalled (version {}).",
            c.version
        )),
        _ => Err(format!(
            "{label} is still not installed after the repair attempt. Check the internet connection and try again."
        )),
    }
}

/// Recreate the host shared folder, re-apply guest ownership/permissions and
/// prove the folder is writable from inside Linux.
pub(crate) async fn repair_share(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let rec = store::load(&id).map_err(|e| e.to_string())?;
        let share = rec.share_dir();
        std::fs::create_dir_all(&share)
            .map_err(|e| format!("Could not create the shared folder on Windows: {e}"))?;
        let probe = share.join(".anyos-repair-probe");
        std::fs::write(&probe, b"ok")
            .map_err(|e| format!("The shared folder is not writable on Windows: {e}"))?;
        let _ = std::fs::remove_file(&probe);
        if !vm::record_alive(&rec) {
            return Ok(format!(
                "Shared folder recreated for {}. Start the machine to reconnect it inside Linux.",
                rec.name
            ));
        }
        if !vm::ssh_ready(rec.ssh_port) {
            return Err("The machine is running but SSH is not answering yet. Try again in a moment.".into());
        }
        let user = rec.user();
        vm::ensure_share_pub(rec.ssh_port, &user);
        let script = r#"set -e
mkdir -p "$HOME/AnyOS"
sudo -n chown -R "$(id -u):$(id -g)" "$HOME/AnyOS" 2>/dev/null || true
chmod -R u+rwX "$HOME/AnyOS" 2>/dev/null || true
PROBE="$HOME/AnyOS/.anyos-repair-probe"
printf 'guest-ok' > "$PROBE"
cat "$PROBE"
rm -f "$PROBE"
echo ANYOS_SHARE_REPAIRED
"#;
        let mut out = String::new();
        let ok = vm::ssh_script(rec.ssh_port, &user, script, |line| {
            out.push_str(line);
            out.push('\n');
        });
        if ok && out.contains("ANYOS_SHARE_REPAIRED") {
            Ok(format!(
                "Shared folder repaired for {} — Windows and Linux can both write to it now.",
                rec.name
            ))
        } else {
            let last = out
                .lines()
                .rev()
                .find(|l| !l.trim().is_empty())
                .unwrap_or("no output")
                .trim()
                .chars()
                .take(200)
                .collect::<String>();
            Err(format!(
                "Could not repair the shared folder inside Linux ({last}). If the machine is in Safe mode, restart it normally first."
            ))
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Repair one component on explicit request: "engine", "workbench", "agent" or
/// "share" (shared folders). `vm_id` chooses the machine for agent/share.
#[tauri::command]
pub async fn repair_component(
    app: AppHandle,
    component: String,
    vm_id: Option<String>,
    vm_name: Option<String>,
) -> Result<String, String> {
    let component = component.trim().to_lowercase();
    let outcome: Result<String, String> = match component.as_str() {
        "engine" | "workbench" => reinstall_component(&app, &component).await,
        "agent" => match resolve_vm(vm_id) {
            Ok(rec) => agent::repair_agent(rec.id.clone()).await,
            Err(e) => Err(e),
        },
        "share" | "shares" | "shared-folder" | "shared-folder-permissions" => {
            match resolve_vm(vm_id) {
                Ok(rec) => repair_share(rec.id.clone()).await,
                Err(e) => Err(e),
            }
        }
        other => Err(format!(
            "Unknown component “{other}”. Use engine, workbench, agent or share."
        )),
    };
    let label = match component.as_str() {
        "engine" => "engine",
        "workbench" => "Workbench",
        "agent" => "guest agent",
        _ => "shared folders",
    };
    let who = vm_name.unwrap_or_default();
    let target = if who.trim().is_empty() {
        label.to_string()
    } else {
        format!("{label} for {who}")
    };
    audit::record(
        "component.repair",
        &format!(
            "Repair of {target}: {}",
            match &outcome {
                Ok(_) => "succeeded".to_string(),
                Err(e) => format!("failed — {e}"),
            }
        ),
    );
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn step_statuses_map_to_counts() {
        let steps = [
            step("a", "A", "pass", "ok", 5),
            step("b", "B", "warn", "hmm", 3),
        ];
        assert_eq!(steps.iter().filter(|s| s.status == "pass").count(), 1);
        assert_eq!(steps.iter().filter(|s| s.status == "warn").count(), 1);
    }
}
