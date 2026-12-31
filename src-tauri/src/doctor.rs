//! Self-check and self-repair ("doctor").
//!
//! This is deliberately bounded self-improvement: AnyOS inspects its own
//! runtime, content packs, storage, host tools and machines, repairs what it
//! safely can (missing/corrupt downloaded components, the default machine),
//! and reports anything that needs the person's action. It never edits its
//! own code or downloads anything without the normal verified pipeline.

use crate::{bootstrap, qemu, store};
use serde::Serialize;
use tauri::AppHandle;

#[derive(Serialize, Clone, Debug)]
pub struct Check {
    pub id: String,
    pub title: String,
    /// ok | warning | error
    pub status: String,
    pub detail: String,
    pub repairable: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct DoctorReport {
    pub ran_at: String,
    pub score: u8,
    pub healthy: bool,
    pub repairable: bool,
    pub checks: Vec<Check>,
}

fn check(
    id: &str,
    title: &str,
    status: &str,
    detail: impl Into<String>,
    repairable: bool,
) -> Check {
    Check {
        id: id.into(),
        title: title.into(),
        status: status.into(),
        detail: detail.into(),
        repairable,
    }
}

fn folder_writable() -> Result<(), String> {
    let dir = store::data_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let probe = dir.join(format!(
        ".anyos-write-test-{}",
        uuid::Uuid::new_v4().simple()
    ));
    std::fs::write(&probe, b"ok").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

pub fn check_now() -> DoctorReport {
    let mut checks: Vec<Check> = Vec::new();

    // 1. Data folder
    match folder_writable() {
        Ok(()) => checks.push(check(
            "storage-write",
            "AnyOS data folder",
            "ok",
            format!("Writable: {}", store::data_dir().display()),
            false,
        )),
        Err(e) => checks.push(check(
            "storage-write",
            "AnyOS data folder",
            "error",
            format!("Cannot write to {}: {e}", store::data_dir().display()),
            true,
        )),
    }

    // 2. Engine
    let qemu_status = qemu::detect();
    if qemu_status.found && qemu_status.qemu_img.is_some() {
        checks.push(check(
            "engine",
            "Linux engine",
            "ok",
            format!(
                "{} — {} ({})",
                qemu_status.version.clone().unwrap_or_else(|| "QEMU".into()),
                qemu_status
                    .source
                    .clone()
                    .unwrap_or_else(|| "installed".into()),
                qemu_status.path.clone().unwrap_or_default()
            ),
            true,
        ));
    } else {
        checks.push(check(
            "engine",
            "Linux engine",
            "error",
            "The portable QEMU engine is missing or incomplete. Repair downloads and verifies it automatically.",
            true,
        ));
    }

    // 3. Workbench image
    let workbench = store::workbench_image();
    let workbench_ok = workbench
        .metadata()
        .map(|m| m.is_file() && m.len() > 1024 * 1024)
        .unwrap_or(false);
    if workbench_ok {
        checks.push(check(
            "workbench",
            "AnyOS Workbench",
            "ok",
            format!(
                "Installed: {} ({:.1} GB)",
                workbench.display(),
                workbench.metadata().map(|m| m.len()).unwrap_or(0) as f64
                    / 1024.0
                    / 1024.0
                    / 1024.0
            ),
            true,
        ));
    } else {
        let workbench_optional = bootstrap::read_setup_choice()
            .map(|c| c.mode != "workbench")
            .unwrap_or(true);
        if workbench_optional {
            checks.push(check(
                "workbench",
                "AnyOS Workbench",
                "ok",
                "Not installed - optional. Pick it from the Library for the ready-made desktop; AnyOS Build downloads it on first use when needed.",
                false,
            ));
        } else {
            checks.push(check(
                "workbench",
                "AnyOS Workbench",
                "error",
                "The Workbench Linux image is missing or incomplete. Repair downloads and verifies it.",
                true,
            ));
        }
    }

    // 4. Setup manifest / content integrity
    let status = bootstrap::status();
    if status.ready {
        checks.push(check(
            "setup",
            "Setup content",
            "ok",
            format!(
                "All required components are installed and verified (content {}).",
                status.manifest_version
            ),
            true,
        ));
    } else if let Some(message) = &status.message {
        checks.push(check(
            "setup",
            "Setup content",
            "error",
            message.clone(),
            false,
        ));
    } else {
        checks.push(check(
            "setup",
            "Setup content",
            "error",
            format!(
                "{} required component(s) are not installed yet. Repair downloads them through the verified setup pipeline.",
                status.components.iter().filter(|c| c.required && !c.installed).count()
            ),
            true,
        ));
    }

    // 5. Hardware acceleration
    if qemu_status.found && !qemu_status.whpx {
        checks.push(check(
            "acceleration",
            "Hardware acceleration",
            "warning",
            "WHPX is not available. Linux still runs in software emulation, but much slower. Turn on “Windows Hypervisor Platform” in Windows features and restart Windows.",
            false,
        ));
    } else if qemu_status.found {
        checks.push(check(
            "acceleration",
            "Hardware acceleration",
            "ok",
            "WHPX is available. Linux uses hardware virtualisation when a machine starts.",
            false,
        ));
    } else {
        checks.push(check(
            "acceleration",
            "Hardware acceleration",
            "warning",
            "Cannot check acceleration until the engine is installed.",
            false,
        ));
    }

    // 6. Host helper tools
    let missing_tools: Vec<&str> = ["ssh", "ssh-keygen", "tar"]
        .into_iter()
        .filter(|name| !qemu::host_tool_available(name))
        .collect();
    if missing_tools.is_empty() {
        checks.push(check(
            "host-tools",
            "Helper tools",
            "ok",
            "SSH, key generation and archive tools are available for provisioning and shared folders.",
            false,
        ));
    } else {
        checks.push(check(
            "host-tools",
            "Helper tools",
            "warning",
            format!(
                "Missing on this PC: {}. Release installers bundle portable OpenSSH; development builds fall back to Windows tools.",
                missing_tools.join(", ")
            ),
            false,
        ));
    }

    // 7. Free disk space
    let free_gb = qemu::disk_free_mb(&store::data_dir()) as f64 / 1024.0;
    let (status_text, detail) = if free_gb >= 8.0 {
        ("ok", format!("{free_gb:.1} GB free on the data drive."))
    } else if free_gb >= 3.0 {
        (
            "warning",
            format!("Only {free_gb:.1} GB free. A Linux machine needs room to grow."),
        )
    } else {
        (
            "error",
            format!(
                "Only {free_gb:.1} GB free. Free disk space before creating or updating machines."
            ),
        )
    };
    checks.push(check("disk", "Free disk space", status_text, detail, false));

    // 8. Existing machines
    let machines = store::list();
    let mut broken = Vec::new();
    for m in &machines {
        let disk = store::vm_dir(&m.id).join("disk.qcow2");
        if !disk.is_file() {
            broken.push(format!("{}: disk image is missing", m.name));
            continue;
        }
        if m.source_kind == "workbench" {
            if let Some(base) = &m.cloud_image {
                if !std::path::Path::new(base).is_file() {
                    broken.push(format!("{}: Workbench backing file is missing", m.name));
                }
            }
        }
        if (m.source_kind == "cloud" || m.source_kind == "workbench")
            && m.seed_path
                .as_ref()
                .map(|p| !std::path::Path::new(p).is_file())
                .unwrap_or(true)
        {
            broken.push(format!("{}: cloud-init seed is missing", m.name));
        }
    }
    if machines.is_empty() {
        checks.push(check(
            "machines",
            "Linux machines",
            "ok",
            "No machines yet. The default Workbench PC will be created automatically.",
            true,
        ));
    } else if broken.is_empty() {
        checks.push(check(
            "machines",
            "Linux machines",
            "ok",
            format!(
                "{} machine(s) found; every disk, seed and backing file is in place.",
                machines.len()
            ),
            false,
        ));
    } else {
        checks.push(check(
            "machines",
            "Linux machines",
            "warning",
            format!(
                "{} machine(s) need attention: {}. Delete a damaged machine or restore its files.",
                broken.len(),
                broken.join("; ")
            ),
            false,
        ));
    }

    // 9. Shared folders: every machine's Windows-side share folder must exist
    // and accept a write, otherwise files silently stop syncing.
    let mut share_problems: Vec<String> = Vec::new();
    for m in &machines {
        let dir = m.share_dir();
        if !dir.exists() {
            share_problems.push(format!(
                "{}: shared folder has not been created yet",
                m.name
            ));
            continue;
        }
        let probe = dir.join(format!(
            ".anyos-share-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        match std::fs::write(&probe, b"ok") {
            Ok(()) => {
                let _ = std::fs::remove_file(&probe);
            }
            Err(e) => share_problems.push(format!(
                "{}: cannot write to {}: {e}",
                m.name,
                dir.display()
            )),
        }
    }
    if machines.is_empty() {
        checks.push(check(
            "shares",
            "Shared folders",
            "ok",
            "No machines yet, so no shared folders are needed.",
            true,
        ));
    } else if share_problems.is_empty() {
        checks.push(check(
            "shares",
            "Shared folders",
            "ok",
            format!(
                "{} shared folder(s) exist and are writable from Windows.",
                machines.len()
            ),
            true,
        ));
    } else {
        checks.push(check(
            "shares",
            "Shared folders",
            "warning",
            format!(
                "{} shared folder(s) need a fix: {}. Repair recreates them and fixes permissions inside Linux.",
                share_problems.len(),
                share_problems.join("; ")
            ),
            true,
        ));
    }

    let ok_count = checks.iter().filter(|c| c.status == "ok").count();
    let score = if checks.is_empty() {
        0
    } else {
        ((ok_count as f64 / checks.len() as f64) * 100.0).round() as u8
    };
    let healthy = checks.iter().all(|c| c.status != "error");
    let repairable = checks.iter().any(|c| c.repairable && c.status != "ok");
    DoctorReport {
        ran_at: chrono::Utc::now().to_rfc3339(),
        score,
        healthy,
        repairable,
        checks,
    }
}

#[tauri::command]
pub fn doctor_check() -> DoctorReport {
    check_now()
}

/// Repair everything the doctor can safely repair: missing setup content via
/// the verified bootstrap pipeline, and the default Workbench machine.
#[tauri::command]
pub async fn doctor_repair(app: AppHandle) -> Result<DoctorReport, String> {
    store::ensure_dirs().map_err(|e| e.to_string())?;
    let before = bootstrap::status();
    if !before.ready {
        if let Some(message) = &before.message {
            return Err(message.clone());
        }
        // Never hang here if the person is offline: report the missing
        // connection instead so the UI can offer Retry.
        bootstrap::run_setup(&app, false).await?;
    }
    crate::vm::ensure_workbench_vm()?;
    Ok(check_now())
}

/// Re-run a single check without paying for the whole report refresh when the
/// UI only needs one row updated.
#[tauri::command]
pub fn doctor_check_one(id: String) -> Result<Check, String> {
    check_now()
        .checks
        .into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| format!("Unknown self-check “{id}”."))
}

fn check_by_id(id: &str) -> Check {
    check_now()
        .checks
        .into_iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| {
            check(
                id,
                "Self-check",
                "ok",
                "This check no longer applies on this PC.",
                false,
            )
        })
}

/// Fix one self-check by its id. Only checks that have a safe automatic fix
/// accept this; everything else returns an explanation the UI shows as a toast.
/// Repairs are explicit, confirm-first in the UI, and audit-logged.
#[tauri::command]
pub async fn doctor_fix(app: AppHandle, id: String) -> Result<Check, String> {
    match id.as_str() {
        "storage-write" => {
            store::ensure_dirs().map_err(|e| format!("Could not recreate the data folder: {e}"))?;
        }
        "engine" | "workbench" => {
            let outcome = crate::selftest::reinstall_component(&app, &id).await;
            crate::audit::record(
                "doctor.fix",
                &format!(
                    "Repair of {id} from self-check: {}",
                    match &outcome {
                        Ok(_) => "succeeded".to_string(),
                        Err(e) => format!("failed — {e}"),
                    }
                ),
            );
            outcome?;
            crate::vm::ensure_workbench_vm()?;
        }
        "setup" => {
            if let Some(name) = store::list()
                .into_iter()
                .find(crate::vm::record_alive)
                .map(|r| r.name)
            {
                return Err(format!(
                    "Stop {name} first — setup content is in use while a Linux machine is running."
                ));
            }
            let outcome = bootstrap::run_setup_exclusive(&app, false).await;
            crate::audit::record(
                "doctor.fix",
                &format!(
                    "Repair of setup content from self-check: {}",
                    match &outcome {
                        Ok(_) => "succeeded".to_string(),
                        Err(e) => format!("failed — {e}"),
                    }
                ),
            );
            outcome.map_err(|e| format!("The repair could not finish: {e}"))?;
            crate::vm::ensure_workbench_vm()?;
        }
        "machines" => {
            crate::vm::ensure_workbench_vm()?;
            crate::audit::record(
                "doctor.fix",
                "Recreated the default Workbench machine from self-check",
            );
        }
        "shares" => {
            let machines = store::list();
            for m in &machines {
                let dir = m.share_dir();
                std::fs::create_dir_all(&dir)
                    .map_err(|e| format!("Could not create {}: {e}", dir.display()))?;
            }
            for m in machines.iter().filter(|m| crate::vm::record_alive(m)) {
                crate::selftest::repair_share(m.id.clone()).await?;
            }
            crate::audit::record(
                "doctor.fix",
                &format!("Repaired shared folders for {} machine(s)", machines.len()),
            );
        }
        _ => {
            return Err(
                "This check has no automatic fix — follow the advice in its description.".into(),
            )
        }
    }
    Ok(check_by_id(&id))
}

#[cfg(test)]
mod tests {
    use super::check_now;

    #[test]
    fn doctor_reports_structural_checks() {
        let report = check_now();
        assert!(report.checks.len() >= 6);
        assert!(report.score <= 100);
        for c in &report.checks {
            assert!(matches!(c.status.as_str(), "ok" | "warning" | "error"));
        }
    }
}
