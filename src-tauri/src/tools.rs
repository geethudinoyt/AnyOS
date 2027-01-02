//! Practical maintenance tools built around the data folder and guests:
//! listening-port discovery, home-folder archives, disk compaction, cleanup
//! scans, diagnostics bundles, config export/import and a local privacy report.

use crate::{audit, backups, doctor, qemu, settings, store, vm};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::SystemTime;

pub(crate) fn dir_size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    entries.flatten().map(|entry| dir_size(&entry.path())).sum()
}

fn ssh_key() -> PathBuf {
    crate::keys::private_key_path()
}

fn ssh_base(port: u16) -> std::process::Command {
    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-i",
        &ssh_key().display().to_string(),
        "-p",
        &port.to_string(),
        "-o",
        "IdentitiesOnly=yes",
        "-o",
        "StrictHostKeyChecking=no",
        "-o",
        "UserKnownHostsFile=NUL",
        "-o",
        "BatchMode=yes",
        "-o",
        "ServerAliveInterval=20",
        "-o",
        "LogLevel=ERROR",
    ]);
    cmd
}

// ---------------------------------------------------------------------------
// Listening ports inside a running guest
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct GuestPort {
    pub port: u16,
    pub process: String,
    pub addresses: String,
}

fn parse_ss(output: &str) -> Vec<GuestPort> {
    let mut found: BTreeMap<u16, (String, Vec<String>)> = BTreeMap::new();
    for line in output.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 5 {
            continue;
        }
        let local = fields[3];
        let Some((addr, port_text)) = local.rsplit_once(':') else {
            continue;
        };
        let Ok(port) = port_text.parse::<u16>() else {
            continue;
        };
        if matches!(port, 22 | 53 | 5355 | 7788) {
            // SSH, systemd-resolved DNS, LLMNR and the AnyOS guest agent are
            // infrastructure, not servers the person started.
            continue;
        }
        let process = if let Some(start) = line.find("users:((") {
            let rest = &line[start + 8..];
            rest.split('"').nth(1).unwrap_or("").to_string()
        } else {
            String::new()
        };
        let entry = found
            .entry(port)
            .or_insert_with(|| (String::new(), Vec::new()));
        if entry.0.is_empty() && !process.is_empty() {
            entry.0 = process;
        }
        let addr = addr.trim_matches(|c| c == '[' || c == ']').to_string();
        if !entry.1.contains(&addr) {
            entry.1.push(addr);
        }
    }
    found
        .into_iter()
        .map(|(port, (process, addresses))| GuestPort {
            port,
            process: if process.is_empty() {
                "unknown".into()
            } else {
                process
            },
            addresses: addresses.join(", "),
        })
        .collect()
}

/// List TCP ports a server inside the machine is listening on.
#[tauri::command]
pub async fn list_guest_ports(id: String) -> Result<Vec<GuestPort>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Ok(Vec::new());
    }
    let port = rec.ssh_port;
    let user = rec.user();
    tauri::async_runtime::spawn_blocking(move || {
        let mut output = String::new();
        let finished = vm::ssh_script(port, &user, "ss -ltnpH 2>/dev/null || true\n", |line| {
            output.push_str(line);
            output.push('\n');
        });
        if finished {
            parse_ss(&output)
        } else {
            Vec::new()
        }
    })
    .await
    .map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Home-folder archive to Windows
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct HomeBackupInfo {
    pub path: String,
    pub filename: String,
    pub size_bytes: u64,
    pub message: String,
}

fn safe_slug(text: &str, fallback: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for c in text.trim().to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

fn backup_home_inner(id: &str) -> Result<HomeBackupInfo, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err(
            "Start the machine first — AnyOS copies the folder while Linux is running.".into(),
        );
    }
    let dir = backups::backups_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::clock::local_stamp();
    let filename = format!("home-{}-{stamp}.tar.gz", safe_slug(&rec.name, "machine"));
    let dest = dir.join(&filename);
    let remote = concat!(
        "tar -C \"$HOME\" ",
        "--exclude='./AnyOS' --exclude='./.cache' --exclude='./.local/share/containers' ",
        "--exclude='./.local/share/Trash' --exclude='./.config/google-chrome' ",
        "--exclude='./.mozilla' --exclude='./snap' ",
        "--exclude='*/node_modules' --exclude='*/.git' --exclude='*/.venv' --exclude='*/target' ",
        "--exclude='*/__pycache__' --exclude='*.qcow2' --exclude='*.iso' ",
        "-czf - ."
    );
    let mut cmd = ssh_base(rec.ssh_port);
    cmd.args(["-T", &format!("{}@127.0.0.1", rec.user()), remote]);
    let file = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(file))
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let mut stderr = String::new();
    if let Some(mut pipe) = child.stderr.take() {
        let _ = pipe.read_to_string(&mut stderr);
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    // GNU tar exits 1 when a file changed while it was being read; that is
    // still a usable archive. Anything else is a failure.
    let code = status.code().unwrap_or(-1);
    let size = std::fs::metadata(&dest).map(|m| m.len()).unwrap_or(0);
    if !status.success() && (code != 1 || size == 0) {
        let _ = std::fs::remove_file(&dest);
        return Err(format!(
            "The home folder could not be archived. {}",
            stderr.trim().chars().take(300).collect::<String>()
        ));
    }
    if size == 0 {
        let _ = std::fs::remove_file(&dest);
        return Err("The archive came back empty — is the machine still starting?".into());
    }
    audit::record(
        "home.backup",
        &format!("Backed up the home folder of {} ({filename})", rec.name),
    );
    Ok(HomeBackupInfo {
        path: dest.display().to_string(),
        filename: filename.clone(),
        size_bytes: size,
        message: format!(
            "Home folder saved as {filename} ({:.1} MB) in AnyOS\\Backups.",
            size as f64 / 1_048_576.0
        ),
    })
}

/// One-click archive of the Linux home folder (skipping shared folder, caches
/// and heavy build trees) written next to the full machine backups on Windows.
#[tauri::command]
pub async fn backup_home(id: String) -> Result<HomeBackupInfo, String> {
    tauri::async_runtime::spawn_blocking(move || backup_home_inner(&id))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Disk compaction
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct CompactResult {
    pub before_bytes: u64,
    pub after_bytes: u64,
    pub reclaimed_bytes: u64,
    pub message: String,
}

fn qemu_img_info_backing(qemu_img: &PathBuf, disk: &Path) -> Option<String> {
    let out = qemu::hidden_command(qemu_img)
        .args(["info", "--output=json", &disk.display().to_string()])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let value: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    value.get("backing-filename")?.as_str().map(str::to_string)
}

fn compact_vm_inner(id: &str) -> Result<CompactResult, String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if vm::record_alive(&rec) {
        return Err(
            "Power the machine off first — compacting works on the stopped disk file.".into(),
        );
    }
    let qemu_img = qemu::find_qemu_img().ok_or("The AnyOS engine is not ready yet.")?;
    let disk = store::vm_dir(id).join("disk.qcow2");
    if !disk.is_file() {
        return Err("This machine has no disk file.".into());
    }
    let before = std::fs::metadata(&disk).map(|m| m.len()).unwrap_or(0);
    let tmp = disk.with_extension("compact.qcow2");
    let old = disk.with_extension("old.qcow2");
    let _ = std::fs::remove_file(&tmp);
    let backing = qemu_img_info_backing(&qemu_img, &disk);
    let mut cmd = qemu::hidden_command(&qemu_img);
    cmd.arg("convert").args(["-O", "qcow2", "-c"]);
    if let Some(base) = &backing {
        if Path::new(base).is_file() {
            cmd.args(["-B", base, "-F", "qcow2"]);
        }
    }
    cmd.arg(&disk).arg(&tmp);
    let out = cmd.output().map_err(|e| e.to_string())?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!(
            "Compaction failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let check = qemu::hidden_command(&qemu_img)
        .arg("check")
        .arg(&tmp)
        .output()
        .map_err(|e| e.to_string())?;
    if !check.status.success() {
        let _ = std::fs::remove_file(&tmp);
        return Err(
            "The compacted disk did not pass qemu-img check; the original disk was kept.".into(),
        );
    }
    let after = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&disk, &old)
        .map_err(|e| format!("Could not swap the compacted disk in: {e}"))?;
    if let Err(e) = std::fs::rename(&tmp, &disk) {
        let _ = std::fs::rename(&old, &disk);
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Could not swap the compacted disk in: {e}"));
    }
    let _ = std::fs::remove_file(&old);
    let reclaimed = before.saturating_sub(after);
    audit::record(
        "disk.compact",
        &format!(
            "Compacted {} disk: {} MB -> {} MB",
            rec.name,
            before / 1_048_576,
            after / 1_048_576
        ),
    );
    Ok(CompactResult {
        before_bytes: before,
        after_bytes: after,
        reclaimed_bytes: reclaimed,
        message: if reclaimed == 0 {
            format!(
                "The disk is already compact ({:.1} MB).",
                after as f64 / 1_048_576.0
            )
        } else {
            format!(
                "Reclaimed {:.1} MB — the disk is now {:.1} MB (was {:.1} MB).",
                reclaimed as f64 / 1_048_576.0,
                after as f64 / 1_048_576.0,
                before as f64 / 1_048_576.0
            )
        },
    })
}

/// Rewrite a stopped machine's qcow2 disk with compression, dropping unused
/// clusters and reclaiming space on Windows. The machine disk keeps its
/// backing file relationship and passes qemu-img check before replacing.
#[tauri::command]
pub async fn compact_vm_disk(id: String) -> Result<CompactResult, String> {
    tauri::async_runtime::spawn_blocking(move || compact_vm_inner(&id))
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Cleanup assistant
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct CleanupItem {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub detail: String,
    pub path: String,
    pub bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct CleanupReport {
    pub items: Vec<CleanupItem>,
    pub total_bytes: u64,
    pub data_dir: String,
}

fn canonical(path: &Path) -> Option<PathBuf> {
    std::fs::canonicalize(path).ok()
}

fn referenced_images() -> HashSet<PathBuf> {
    let mut keep = HashSet::new();
    let data = store::data_dir();
    for name in ["workbench.qcow2", "workbench.current"] {
        if let Some(p) = canonical(&data.join("images").join(name)) {
            keep.insert(p);
        }
    }
    if let Ok(pointer) = std::fs::read_to_string(store::workbench_pointer()) {
        let name = pointer.trim();
        if !name.is_empty() {
            if let Some(p) = canonical(&data.join("images").join(name)) {
                keep.insert(p);
            }
        }
    }
    let qemu_img = qemu::find_qemu_img();
    for rec in store::list() {
        for raw in [rec.cloud_image.as_deref(), rec.iso_path.as_deref()]
            .into_iter()
            .flatten()
        {
            if let Some(p) = canonical(Path::new(raw)) {
                keep.insert(p);
            }
        }
        // Also protect whatever a disk's overlay chain actually points at.
        if let Some(qi) = &qemu_img {
            let disk = store::vm_dir(&rec.id).join("disk.qcow2");
            let mut current = disk;
            for _ in 0..8 {
                let Some(base) = qemu_img_info_backing(qi, &current) else {
                    break;
                };
                let base_path = PathBuf::from(&base);
                let resolved = if base_path.is_absolute() {
                    base_path
                } else {
                    current.parent().unwrap_or(Path::new(".")).join(base_path)
                };
                if let Some(p) = canonical(&resolved) {
                    keep.insert(p);
                }
                if !resolved.is_file() {
                    break;
                }
                current = resolved;
            }
        }
    }
    keep
}

fn scan_cleanup() -> CleanupReport {
    let data = store::data_dir();
    let mut items = Vec::new();

    // Old downloads: skip anything touched in the last 10 minutes (active).
    if let Ok(entries) = std::fs::read_dir(store::downloads_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let fresh = meta
                .modified()
                .ok()
                .and_then(|t| SystemTime::now().duration_since(t).ok())
                .map(|d| d.as_secs() < 600)
                .unwrap_or(false);
            if fresh {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            items.push(CleanupItem {
                id: format!("download:{name}"),
                kind: "download".into(),
                label: name.clone(),
                detail: "Downloaded file kept under downloads/".into(),
                path: path.display().to_string(),
                bytes: meta.len(),
            });
        }
    }

    // Unused images.
    let keep = referenced_images();
    if let Ok(entries) = std::fs::read_dir(store::images_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(meta) = entry.metadata() else { continue };
            if !meta.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if name == "workbench.current" {
                continue;
            }
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            if !matches!(ext.as_str(), "qcow2" | "iso" | "img" | "raw" | "zip") {
                continue;
            }
            if canonical(&path).map(|p| keep.contains(&p)).unwrap_or(false) {
                continue;
            }
            items.push(CleanupItem {
                id: format!("image:{name}"),
                kind: "image".into(),
                label: name.clone(),
                detail: "Image not used by the current Workbench or any machine".into(),
                path: path.display().to_string(),
                bytes: meta.len(),
            });
        }
    }

    // Folders for machines that no longer exist.
    let live: HashSet<String> = store::list().into_iter().map(|r| r.id).collect();
    if let Ok(entries) = std::fs::read_dir(store::vms_dir()) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if live.contains(&name) {
                continue;
            }
            items.push(CleanupItem {
                id: format!("orphan:{name}"),
                kind: "orphan".into(),
                label: name.clone(),
                detail: "Folder left behind by a machine that no longer exists".into(),
                path: path.display().to_string(),
                bytes: dir_size(&path),
            });
        }
    }

    // Previous engine runtime copy kept for rollback after a content update.
    let prev = store::data_dir().join("runtime").join("qemu.previous");
    if prev.is_dir() {
        items.push(CleanupItem {
            id: "runtime:previous".into(),
            kind: "runtime".into(),
            label: "Previous engine copy (qemu.previous)".into(),
            detail:
                "Rollback copy from an earlier update; safe to delete once the current engine works"
                    .into(),
            path: prev.display().to_string(),
            bytes: dir_size(&prev),
        });
    }

    items.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    let total_bytes = items.iter().map(|i| i.bytes).sum();
    CleanupReport {
        items,
        total_bytes,
        data_dir: data.display().to_string(),
    }
}

#[tauri::command]
pub fn cleanup_scan() -> CleanupReport {
    scan_cleanup()
}

#[derive(Serialize, Clone, Debug)]
pub struct CleanupResult {
    pub deleted: usize,
    pub freed_bytes: u64,
    pub errors: Vec<String>,
}

#[tauri::command]
pub fn cleanup_delete(ids: Vec<String>) -> Result<CleanupResult, String> {
    if ids.is_empty() {
        return Ok(CleanupResult {
            deleted: 0,
            freed_bytes: 0,
            errors: Vec::new(),
        });
    }
    let data_root = canonical(&store::data_dir()).ok_or("The data folder is not available.")?;
    let report = scan_cleanup();
    let wanted: HashSet<String> = ids.into_iter().collect();
    let mut deleted = 0usize;
    let mut freed = 0u64;
    let mut errors = Vec::new();
    for item in report.items.into_iter().filter(|i| wanted.contains(&i.id)) {
        let path = PathBuf::from(&item.path);
        let Some(canon) = canonical(&path) else {
            continue;
        };
        if !canon.starts_with(&data_root) || canon == data_root {
            errors.push(format!(
                "Refused to delete outside the data folder: {}",
                item.label
            ));
            continue;
        }
        let result = if canon.is_dir() {
            std::fs::remove_dir_all(&canon)
        } else {
            std::fs::remove_file(&canon)
        };
        match result {
            Ok(()) => {
                deleted += 1;
                freed += item.bytes;
                audit::record(
                    "cleanup.delete",
                    &format!("Deleted {} ({})", item.label, item.kind),
                );
            }
            Err(e) => errors.push(format!("{}: {e}", item.label)),
        }
    }
    Ok(CleanupResult {
        deleted,
        freed_bytes: freed,
        errors,
    })
}

// ---------------------------------------------------------------------------
// Diagnostics bundle & problem report
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct DiagnosticsBundle {
    pub path: String,
    pub size_bytes: u64,
    pub included: Vec<String>,
    pub summary: String,
    pub report_markdown: String,
    pub issue_url: String,
}

fn tail_text(path: &Path, lines: usize) -> String {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let all: Vec<&str> = raw.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

fn sanitized_settings(include_password: bool) -> serde_json::Value {
    let mut value = serde_json::to_value(settings::Settings::load()).unwrap_or_default();
    if !include_password {
        if let Some(obj) = value.as_object_mut() {
            obj.insert(
                "guest_password".into(),
                serde_json::Value::String(String::new()),
            );
        }
    }
    value
}

fn sanitized_vms() -> serde_json::Value {
    let list: Vec<serde_json::Value> = store::list()
        .into_iter()
        .map(|rec| {
            serde_json::json!({
                "id": rec.id,
                "name": rec.name,
                "distro": rec.distro_name,
                "source_kind": rec.source_kind,
                "running": vm::record_alive(&rec),
                "memory_mb": rec.memory_mb,
                "cpus": rec.cpus,
                "disk_gb": rec.disk_gb,
                "gpu_mode": rec.gpu_mode,
                "port_forwards": rec.port_forwards,
                "shared_folder": rec.share_dir,
            })
        })
        .collect();
    serde_json::Value::Array(list)
}

fn build_diagnostics() -> Result<DiagnosticsBundle, String> {
    let data = store::data_dir();
    let dir = data.join("diagnostics");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let stamp = crate::clock::local_stamp();
    let zip_path = dir.join(format!("anyos-diagnostics-{stamp}.zip"));
    let version = env!("CARGO_PKG_VERSION");
    let doctor_report = doctor::check_now();
    let qstatus = qemu::detect();
    let bootstrap_status = crate::bootstrap::status();
    let mut summary_json = serde_json::json!({
        "app_version": version,
        "generated_at": crate::clock::utc_rfc3339(),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "data_dir": data.display().to_string(),
        "qemu": { "found": qstatus.found, "version": qstatus.version, "whpx": qstatus.whpx, "source": qstatus.source },
        "setup": { "ready": bootstrap_status.ready, "manifest_version": bootstrap_status.manifest_version, "components": bootstrap_status.components.iter().map(|c| serde_json::json!({"id": c.id, "version": c.version, "installed": c.installed})).collect::<Vec<_>>() },
        "doctor": doctor_report,
        "settings": sanitized_settings(false),
        "machines": sanitized_vms(),
        "recent_activity": audit::recent(40),
    });
    if let Some(obj) = summary_json.as_object_mut() {
        obj.remove("doctor"); // doctor is added separately below in readable form
    }
    summary_json["doctor"] = serde_json::to_value(doctor::check_now()).unwrap_or_default();

    let mut text = String::new();
    text.push_str(&format!("AnyOS {version} diagnostics\n"));
    text.push_str(&format!("Generated: {}\n", crate::clock::utc_rfc3339()));
    text.push_str(&format!("Data folder: {}\n", data.display()));
    text.push_str(&format!(
        "Engine: found={} version={} WHPX={}\n",
        qstatus.found,
        qstatus.version.as_deref().unwrap_or("?"),
        qstatus.whpx
    ));
    text.push_str(&format!(
        "Setup ready={} manifest={}\n",
        bootstrap_status.ready, bootstrap_status.manifest_version
    ));
    text.push_str("\n[Self-check]\n");
    for c in &doctor_report.checks {
        text.push_str(&format!("- [{}] {}: {}\n", c.status, c.title, c.detail));
    }
    text.push_str("\n[Machines]\n");
    for rec in store::list() {
        text.push_str(&format!(
            "- {} ({}) {} · {} GB RAM · {} vCPU · {} GB disk · gpu={} · running={}\n",
            rec.name,
            rec.distro_name,
            rec.id,
            rec.memory_mb / 1024,
            rec.cpus,
            rec.disk_gb,
            if rec.gpu_mode.is_empty() {
                "auto"
            } else {
                &rec.gpu_mode
            },
            vm::record_alive(&rec)
        ));
    }
    text.push_str("\n[Recent activity]\n");
    for entry in audit::recent(40) {
        text.push_str(&format!(
            "- {} {}: {}\n",
            entry.time, entry.event, entry.detail
        ));
    }

    let mut extra_logs: Vec<(String, String)> = Vec::new();
    for rec in store::list() {
        let log = store::vm_dir(&rec.id).join("qemu-start.log");
        if log.is_file() {
            extra_logs.push((
                format!("logs/{}-qemu-start.log", safe_slug(&rec.name, "machine")),
                tail_text(&log, 80),
            ));
        }
    }

    let mut included = vec![
        format!("summary.json ({} bytes): version, engine, setup, self-check, sanitized settings, machine configs, last 40 activity events", summary_json.to_string().len()),
        format!("diagnostics.txt ({} bytes): readable copy of the same information", text.len()),
    ];
    for (name, content) in &extra_logs {
        included.push(format!(
            "{name} ({} bytes): last 80 lines of QEMU start diagnostics (may include local paths)",
            content.len()
        ));
    }
    included.push("Not included: guest passwords, agent tokens, SSH private keys, files from Linux home folders or shared folders".into());

    let file = std::fs::File::create(&zip_path).map_err(|e| e.to_string())?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    let write_entry = |writer: &mut zip::ZipWriter<std::fs::File>,
                       name: &str,
                       bytes: &[u8]|
     -> Result<(), String> {
        writer
            .start_file(name.to_string(), options)
            .map_err(|e| e.to_string())?;
        writer.write_all(bytes).map_err(|e| e.to_string())
    };
    write_entry(
        &mut writer,
        "summary.json",
        serde_json::to_string_pretty(&summary_json)
            .unwrap_or_default()
            .as_bytes(),
    )?;
    write_entry(&mut writer, "diagnostics.txt", text.as_bytes())?;
    for (name, content) in &extra_logs {
        write_entry(&mut writer, name, content.as_bytes())?;
    }
    writer.finish().map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&zip_path).map(|m| m.len()).unwrap_or(0);

    let summary = format!(
        "AnyOS {version} on {} {} — engine found={}, WHPX={}, setup ready={}, {} machine(s), self-check {}/100.",
        std::env::consts::OS,
        std::env::consts::ARCH,
        qstatus.found,
        qstatus.whpx,
        bootstrap_status.ready,
        store::list().len(),
        doctor_report.score
    );
    let report_markdown = format!(
        "### What happened\n\n<!-- Describe the problem here: what you clicked and what you expected. -->\n\n### Environment\n\n- {summary}\n- Bundle: `{}` ({} bytes, local only — attach it if you are comfortable sharing; it has no passwords or tokens)\n",
        zip_path.display(),
        size
    );
    let issue_url = format!(
        "https://github.com/geethudinoyt/AnyOS/issues/new?title={}&body={}",
        url::form_urlencoded::byte_serialize(format!("[v{version}] Problem report").as_bytes())
            .collect::<String>(),
        url::form_urlencoded::byte_serialize(
            format!("{report_markdown}\nBundle summary: {summary}").as_bytes()
        )
        .collect::<String>()
    );
    audit::record(
        "diagnostics.export",
        &format!("Exported diagnostics bundle ({} bytes)", size),
    );
    Ok(DiagnosticsBundle {
        path: zip_path.display().to_string(),
        size_bytes: size,
        included,
        summary,
        report_markdown,
        issue_url,
    })
}

/// Create a local zip with sanitized versions, checks, settings, machine
/// configurations and recent activity. Nothing is uploaded automatically.
#[tauri::command]
pub async fn create_diagnostics() -> Result<DiagnosticsBundle, String> {
    tauri::async_runtime::spawn_blocking(build_diagnostics)
        .await
        .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Config export / import (settings + machine configurations, no secrets)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConfigMachine {
    pub id: String,
    pub name: String,
    pub distro_id: String,
    pub distro_name: String,
    pub source_kind: String,
    pub memory_mb: u32,
    pub cpus: u32,
    pub disk_gb: u32,
    pub gpu_mode: String,
    pub profile: Option<String>,
    pub role: Option<String>,
    pub port_forwards: Vec<store::PortForward>,
    pub welcome_done: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConfigFile {
    pub schema: u32,
    pub exported_at: String,
    pub app_version: String,
    pub settings: serde_json::Value,
    pub machines: Vec<ConfigMachine>,
}

#[derive(Serialize, Clone, Debug)]
pub struct ConfigImportResult {
    pub settings_applied: bool,
    pub machines_updated: Vec<String>,
    pub machines_skipped: Vec<String>,
    pub unmatched_machines: Vec<String>,
    pub message: String,
}

pub(crate) fn build_config_file() -> ConfigFile {
    ConfigFile {
        schema: 1,
        exported_at: crate::clock::utc_rfc3339(),
        app_version: env!("CARGO_PKG_VERSION").into(),
        settings: sanitized_settings(false),
        machines: store::list()
            .into_iter()
            .map(|rec| ConfigMachine {
                id: rec.id,
                name: rec.name,
                distro_id: rec.distro_id,
                distro_name: rec.distro_name,
                source_kind: rec.source_kind,
                memory_mb: rec.memory_mb,
                cpus: rec.cpus,
                disk_gb: rec.disk_gb,
                gpu_mode: rec.gpu_mode,
                profile: rec.profile,
                role: rec.role,
                port_forwards: rec.port_forwards,
                welcome_done: rec.welcome_done,
            })
            .collect(),
    }
}

#[tauri::command]
pub fn export_config(path: String) -> Result<String, String> {
    let path = PathBuf::from(path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let config = build_config_file();
    std::fs::write(
        &path,
        serde_json::to_string_pretty(&config).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    audit::record(
        "config.export",
        &format!(
            "Exported settings and {} machine configuration(s)",
            config.machines.len()
        ),
    );
    Ok(format!(
        "Exported settings and {} machine configuration(s) (no passwords or tokens).",
        config.machines.len()
    ))
}

#[tauri::command]
pub fn import_config(path: String) -> Result<ConfigImportResult, String> {
    let raw =
        std::fs::read_to_string(&path).map_err(|e| format!("Could not read the file: {e}"))?;
    let config: ConfigFile = serde_json::from_str(&raw)
        .map_err(|e| format!("That file is not an AnyOS configuration export: {e}"))?;
    if config.schema != 1 {
        return Err("That configuration file was made by a newer AnyOS version.".into());
    }
    let mut next: settings::Settings = serde_json::from_value(config.settings.clone())
        .map_err(|e| format!("The settings in that file are not valid: {e}"))?;
    // Never import a password from a file; empty lets AnyOS generate securely.
    next.guest_password = String::new();
    let saved = crate::settings::save_settings(next)?;
    use_store_after_import(&saved);

    let mut updated = Vec::new();
    let mut skipped = Vec::new();
    let mut unmatched = Vec::new();
    let vms = store::list();
    for cm in &config.machines {
        let found = vms
            .iter()
            .find(|r| r.id == cm.id)
            .or_else(|| vms.iter().find(|r| r.name.eq_ignore_ascii_case(&cm.name)));
        let Some(rec) = found else {
            unmatched.push(cm.name.clone());
            continue;
        };
        if vm::record_alive(rec) {
            skipped.push(format!("{} (running)", rec.name));
            continue;
        }
        let mut updated_rec = rec.clone();
        updated_rec.memory_mb = cm.memory_mb.clamp(1024, 65_536);
        updated_rec.cpus = cm.cpus.clamp(1, 64);
        updated_rec.gpu_mode = match cm.gpu_mode.trim().to_ascii_lowercase().as_str() {
            "native" => "native".into(),
            "vnc" => "vnc".into(),
            _ => "auto".into(),
        };
        updated_rec.port_forwards = cm
            .port_forwards
            .iter()
            .filter(|p| p.guest_port != 0 && p.host_port != 0)
            .cloned()
            .collect();
        if !rec.welcome_done && cm.welcome_done {
            updated_rec.welcome_done = true;
        }
        if updated_rec.role.is_none() {
            updated_rec.role = cm.role.clone();
        }
        if rec.profile.is_none() {
            updated_rec.profile = cm.profile.clone();
        }
        store::save(&updated_rec).map_err(|e| e.to_string())?;
        updated.push(rec.name.clone());
    }
    let message = format!(
        "Settings restored. Machines updated: {}{}{}.",
        if updated.is_empty() {
            "none".into()
        } else {
            updated.join(", ")
        },
        if skipped.is_empty() {
            String::new()
        } else {
            format!("; skipped: {}", skipped.join(", "))
        },
        if unmatched.is_empty() {
            String::new()
        } else {
            format!("; no matching machine on this PC: {}", unmatched.join(", "))
        }
    );
    audit::record("config.import", &message);
    Ok(ConfigImportResult {
        settings_applied: true,
        machines_updated: updated,
        machines_skipped: skipped,
        unmatched_machines: unmatched,
        message,
    })
}

fn use_store_after_import(_saved: &settings::Settings) {}

// ---------------------------------------------------------------------------
// Privacy report
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct PrivacyFile {
    pub path: String,
    pub what: String,
    pub exists: bool,
    pub bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct PrivacyReport {
    pub telemetry: bool,
    pub network_destinations: Vec<String>,
    pub local_files: Vec<PrivacyFile>,
    pub notes: Vec<String>,
}

#[tauri::command]
pub fn privacy_report() -> PrivacyReport {
    let data = store::data_dir();
    let share = settings::Settings::load().share_root();
    let entries = [
        ("settings.json", "App preferences (account name, defaults, update channel).", data.join("settings.json")),
        ("automation.json", "Local automation API token (stays on this PC, never exported or included in diagnostics).", data.join("automation.json")),
        ("machines/", "One folder per machine: disk image, cloud-init seed, SSH identity references and config. Agent tokens and passwords never leave this PC.", store::vms_dir()),
        ("images/", "Downloaded Workbench and distro images.", store::images_dir()),
        ("runtime/", "Portable QEMU engine.", store::runtime_dir()),
        ("audit.log", "Local activity and update history shown in Settings.", audit::audit_path()),
        ("diagnostics/", "Diagnostics bundles you chose to create.", data.join("diagnostics")),
        ("downloads/", "Files downloaded by setup and updates.", store::downloads_dir()),
        ("Shared folders", "Files you placed in each machine's shared folder, mirrored into Linux ~/AnyOS.", share.clone()),
        ("Backups", "Full machine backups and home-folder archives you created.", backups::backups_dir()),
    ];
    let local_files = entries
        .into_iter()
        .map(|(name, what, path)| PrivacyFile {
            path: path.display().to_string(),
            what: format!("{name}: {what}"),
            exists: path.exists(),
            bytes: dir_size(&path),
        })
        .collect();
    PrivacyReport {
        telemetry: false,
        network_destinations: vec![
            "GitHub Releases (github.com, release-assets.githubusercontent.com): setup content, content-update manifests, app-update manifests and installers, and the Bucket of optional distro images you choose to download.".into(),
            "api.github.com: only when you select the Beta update channel, to look for the newest published prerelease manifest.".into(),
            "No analytics, crash reporting, advertising or usage tracking endpoints exist in AnyOS.".into(),
            "Each Linux machine reaches the internet only through its own QEMU NAT and only for software you choose to download inside it (Packs, Apps, browsers).".into(),
        ],
        local_files,
        notes: vec![
            "Updates check reads small signed manifests; payloads download only when you press Install or enable automatic install.".into(),
            "The Linux Coach, the First Steps checklist and Learn work entirely offline.".into(),
            "Diagnostics bundles stay local until you attach one to a report yourself.".into(),
            "Clearing the activity history keeps the log local; it is never uploaded.".into(),
        ],
    }
}

// ---------------------------------------------------------------------------
// Learning milestones
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct Milestone {
    pub id: String,
    pub label: String,
    pub description: String,
    pub achieved: bool,
}

fn any_shared_file() -> bool {
    for rec in store::list() {
        let dir = rec.share_dir();
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if !name.starts_with('.') {
                    return true;
                }
            }
        }
    }
    false
}

fn restore_marker_exists() -> bool {
    for rec in store::list() {
        if rec
            .share_dir()
            .join(".anyos-onboarding")
            .join("restore-point")
            .is_file()
        {
            return true;
        }
    }
    false
}

#[tauri::command]
pub fn learning_milestones() -> Vec<Milestone> {
    let entries = audit::recent(1000);
    let has = |prefix: &str| {
        entries
            .iter()
            .any(|e| e.event == prefix || e.event.starts_with(&format!("{prefix}.")))
    };
    let vms = store::list();
    let has_restore = restore_marker_exists() || !backups::list_vm_backups().is_empty();
    vec![
        Milestone {
            id: "first-machine".into(),
            label: "First machine".into(),
            description: "Create your first Linux machine".into(),
            achieved: vms.iter().any(|v| !v.builder),
        },
        Milestone {
            id: "first-desktop".into(),
            label: "Desktop explorer".into(),
            description: "Open a Linux desktop".into(),
            achieved: has("vm.start"),
        },
        Milestone {
            id: "first-terminal".into(),
            label: "Shell starter".into(),
            description: "Type a command in a real Linux terminal".into(),
            achieved: has("terminal.command"),
        },
        Milestone {
            id: "first-shared-file".into(),
            label: "File bridge".into(),
            description: "Share a file between Windows and Linux".into(),
            achieved: any_shared_file(),
        },
        Milestone {
            id: "first-pack".into(),
            label: "Toolkit builder".into(),
            description: "Install a Pack or App inside Linux".into(),
            achieved: has("pack.install") || has("app.install"),
        },
        Milestone {
            id: "first-restore".into(),
            label: "Safety net".into(),
            description: "Save a restore point or backup".into(),
            achieved: has_restore,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ss_listening_lines_and_skips_ssh() {
        let output = "\
LISTEN 0 4096 0.0.0.0:8080 0.0.0.0:* users:((\"python3\",pid=123,fd=3))
LISTEN 0 128 [::]:22 [::]:* users:((\"sshd\",pid=1,fd=3))
LISTEN 0 511 127.0.0.1:3000 0.0.0.0:* users:((\"node\",pid=55,fd=21))
LISTEN 0 511 127.0.0.53%lo:53 0.0.0.0:* users:((\"systemd-resolve\",pid=7,fd=12))
";
        let output = format!(
            "{output}LISTEN 0 128 10.0.2.15:7788 0.0.0.0:* users:((\"python3\",pid=9,fd=4))\n"
        );
        let ports = parse_ss(&output);
        assert_eq!(ports.len(), 2);
        assert_eq!(ports[0].port, 3000);
        assert_eq!(ports[0].process, "node");
        assert_eq!(ports[1].port, 8080);
        assert_eq!(ports[1].process, "python3");
    }

    #[test]
    fn slugs_are_filesystem_safe() {
        assert_eq!(safe_slug("My Linux PC!", "machine"), "my-linux-pc");
        assert_eq!(safe_slug("***", "machine"), "machine");
    }
}
