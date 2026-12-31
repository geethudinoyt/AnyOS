//! Per-machine health badges and the plain-language "Why is this machine
//! slow?" diagnostic. Health checks are cheap enough to poll from the Library
//! (local files + one short agent probe); the slow diagnostic samples live
//! host and guest metrics once and explains what it finds.

use crate::{agent, insight, qemu, store, vm};
use serde::Serialize;

#[derive(Serialize, Clone, Debug)]
pub struct VmHealth {
    pub vm_id: String,
    pub name: String,
    /// ok | warning | error | stopped
    pub status: String,
    pub label: String,
    pub reasons: Vec<String>,
    pub safe_mode: bool,
}

fn startup_note(rec: &store::VmRecord) -> Option<String> {
    std::fs::read_to_string(store::vm_dir(&rec.id).join("startup-mode.txt"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn pct(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (part as f64 / total as f64 * 100.0) as f32
    }
}

fn health_from(
    rec: &store::VmRecord,
    running: bool,
    note: Option<&str>,
    guest: Option<&agent::AgentHealth>,
) -> VmHealth {
    let mut warns: Vec<String> = Vec::new();
    let mut errors: Vec<String> = Vec::new();
    if !running {
        return VmHealth {
            vm_id: rec.id.clone(),
            name: rec.name.clone(),
            status: "stopped".into(),
            label: "Stopped".into(),
            reasons: Vec::new(),
            safe_mode: false,
        };
    }
    // Safe mode is a deliberate choice rather than a problem, so it does not
    // colour the badge; the card shows a "Safe mode" chip instead.
    if let Some(note) = note {
        if note.contains("software emulation") {
            errors.push("Running in slow software emulation (WHPX is off)".into());
        }
        if note.contains("rolled back to the previous engine") {
            warns.push("The updated engine failed and AnyOS fell back to the previous one".into());
        }
        if note.contains("without sound") {
            warns.push("Audio output could not start".into());
        }
        if note.contains("Hardware 3D could not start") {
            warns.push("Hardware 3D fell back to the VNC display".into());
        }
    }
    if let Some(h) = guest {
        let free = h.disk_free / (1024 * 1024 * 1024);
        let free_pct = pct(h.disk_free, h.disk_total);
        if h.disk_free < 2 * 1024 * 1024 * 1024 {
            errors.push(format!(
                "Linux is almost out of disk space ({free:.1} GB free)"
            ));
        } else if free_pct < 6.0 {
            warns.push(format!("Linux disk is {free_pct:.0}% free"));
        }
        let avail_pct = pct(h.mem_avail, h.mem_total);
        if avail_pct < 8.0 && h.mem_total > 0 {
            warns.push(format!("Linux is low on memory ({avail_pct:.0}% free)"));
        }
        if h.cpus > 0 && h.load1 / h.cpus as f64 > 1.5 {
            warns.push(format!(
                "Linux is busy (load {:.1} on {} vCPU)",
                h.load1, h.cpus
            ));
        }
    } else if running && rec.agent_port != 0 && !rec.builder {
        // The headless build worker is driven over SSH by anyos-build; it does
        // not run the desktop guest agent, so that is not a problem.
        warns.push("Guest agent is not answering yet".into());
    }
    let status = if !errors.is_empty() {
        "error"
    } else if !warns.is_empty() {
        "warning"
    } else {
        "ok"
    };
    let label = match status {
        "error" => "Problem",
        "warning" => "Needs attention",
        _ => "Healthy",
    };
    let mut reasons = errors;
    reasons.extend(warns);
    VmHealth {
        vm_id: rec.id.clone(),
        name: rec.name.clone(),
        status: status.into(),
        label: label.into(),
        reasons,
        safe_mode: rec.safe_mode,
    }
}

/// Health badges for every machine. Stopped machines are simply "Stopped";
/// running machines get a short agent probe so the Library can show at a
/// glance whether something needs attention.
#[tauri::command]
pub async fn list_vm_health() -> Vec<VmHealth> {
    let records = store::list();
    let mut out = Vec::new();
    for rec in records {
        let running = vm::record_alive(&rec);
        let note = if running { startup_note(&rec) } else { None };
        let guest = if running && rec.agent_port != 0 && !rec.agent_token.is_empty() {
            agent::health_quick(rec.agent_port, &rec.agent_token).await
        } else {
            None
        };
        out.push(health_from(&rec, running, note.as_deref(), guest.as_ref()));
    }
    out
}

#[derive(Serialize, Clone, Debug)]
pub struct SlowFinding {
    /// cpu | memory | disk | display | system | safe-mode
    pub area: String,
    /// error | warning | info | good
    pub severity: String,
    pub title: String,
    pub detail: String,
    /// Optional follow-up the UI can offer: windows-features | tune | processes | storage
    pub action: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SlowReport {
    pub vm_id: String,
    pub name: String,
    pub running: bool,
    pub verdict: String,
    pub summary: String,
    pub findings: Vec<SlowFinding>,
    pub sampled_at: String,
}

fn finding(
    area: &str,
    severity: &str,
    title: &str,
    detail: impl Into<String>,
    action: Option<&str>,
) -> SlowFinding {
    SlowFinding {
        area: area.into(),
        severity: severity.into(),
        title: title.into(),
        detail: detail.into(),
        action: action.map(str::to_string),
    }
}

fn severity_rank(severity: &str) -> u8 {
    match severity {
        "error" => 0,
        "warning" => 1,
        "info" => 2,
        _ => 3,
    }
}

/// Explain, in plain words, what could make this machine feel slow right now.
#[tauri::command]
pub async fn why_is_it_slow(id: String) -> Result<SlowReport, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let running = vm::record_alive(&rec);
    let status = qemu::detect();
    let cap = qemu::host_capacity();
    let note = if running { startup_note(&rec) } else { None };
    let note_text = note.clone().unwrap_or_default();
    let mut findings: Vec<SlowFinding> = Vec::new();

    // Hardware acceleration
    if !status.whpx {
        findings.push(finding(
            "cpu",
            "error",
            "Hardware acceleration is off",
            "Linux is running in slow software emulation, which can be several times slower than voice-and-video-level tasks expect. Turn on “Windows Hypervisor Platform” in Windows features, then restart Windows.",
            Some("windows-features"),
        ));
    } else if note_text.contains("software emulation") {
        findings.push(finding(
            "cpu",
            "error",
            "Software emulation was used for this start",
            "WHPX is available, but the last start fell back to software emulation. Start the machine again after closing other virtualisation tools (Hyper-V, WSL2, Android emulators); if it persists, update Windows and your graphics driver.",
            Some("windows-features"),
        ));
    } else {
        findings.push(finding(
            "cpu",
            "good",
            "Hardware acceleration is active",
            "Linux uses WHPX, so the processor runs at near-native speed.",
            None,
        ));
    }
    if note_text.contains("rolled back to the previous engine") {
        findings.push(finding(
            "system",
            "warning",
            "AnyOS rolled back to the previous engine",
            "The updated engine failed to start, so this session uses the older copy kept for rollback. Run Settings → Self-check → Repair to reinstall the engine.",
            None,
        ));
    }

    // Display path
    if rec.use_gl {
        findings.push(finding(
            "display",
            "good",
            "Hardware 3D display is active",
            "The desktop is rendered with virgl through the graphics card (preview).",
            None,
        ));
    } else if rec.gpu_fallback {
        findings.push(finding(
            "display",
            "warning",
            "Hardware 3D fell back to the VNC display",
            note.clone().unwrap_or_else(|| "The GL presenter could not start, so the desktop uses software rendering and VNC.".into()),
            Some("tune"),
        ));
    } else {
        findings.push(finding(
            "display",
            "info",
            "Desktop graphics are software-rendered",
            "Fine for browsing, coding and office work. 3D apps, games and heavy video effects render on the CPU; Hardware 3D is an opt-in preview in Tune → Display & 3D.",
            None,
        ));
    }

    // Resource shape versus this PC
    let target_cpus = (cap.cpus / 2).clamp(2, 8).min(cap.cpus.max(1));
    if rec.cpus < target_cpus && rec.cpus < 8 {
        findings.push(finding(
            "cpu",
            "warning",
            &format!("Only {} of this PC's {} threads are given to Linux", rec.cpus, cap.cpus),
            format!(
                "Builds, browsers and software-rendered video will feel sluggish. Tune → Processors suggests {target_cpus} vCPU for this PC.",
            ),
            Some("tune"),
        ));
    } else {
        findings.push(finding(
            "cpu",
            "good",
            &format!(
                "Processors: {} vCPU (this PC has {} threads)",
                rec.cpus, cap.cpus
            ),
            "The processor allocation fits this PC.",
            None,
        ));
    }
    let mem_gb = rec.memory_mb as f64 / 1024.0;
    if rec.memory_mb < 4096 {
        findings.push(finding(
            "memory",
            "warning",
            &format!("Only {mem_gb:.0} GB of memory is assigned"),
            "Modern browsers and IDEs need at least 4 GB inside Linux or they swap to disk. Raise memory in Tune.",
            Some("tune"),
        ));
    } else {
        findings.push(finding(
            "memory",
            "good",
            &format!("Memory: {mem_gb:.0} GB assigned"),
            "Enough for a desktop with several apps open.",
            None,
        ));
    }

    if !running {
        findings.sort_by_key(|f| severity_rank(&f.severity));
        return Ok(SlowReport {
            vm_id: rec.id.clone(),
            name: rec.name.clone(),
            running: false,
            verdict: "Stopped".into(),
            summary: "Start the machine to measure CPU, memory and disk inside Linux.".into(),
            findings,
            sampled_at: chrono::Utc::now().to_rfc3339(),
        });
    }

    if rec.safe_mode {
        findings.push(finding(
            "safe-mode",
            "info",
            "Running in Safe mode",
            "Shared-folder sync, port forwards, audio and starter extras are off for this session, and the desktop uses the software display. Stop the machine and start it normally to turn them back on.",
            None,
        ));
    }

    let metrics = insight::vm_metrics(id.clone()).await?;

    // CPU load inside Linux
    match &metrics.guest {
        Some(g) => {
            let cpu = g.cpu_percent;
            let load_ratio = if g.cpus > 0 {
                g.load1 / g.cpus as f64
            } else {
                0.0
            };
            if cpu >= 85.0 || load_ratio > 1.0 {
                findings.push(finding(
                    "cpu",
                    "warning",
                    &format!("Linux CPU is busy ({cpu:.0}% used)"),
                    format!(
                        "Load average is {:.2} on {} vCPU. Open Processes to see what is using the processor; stopping a runaway task usually restores smoothness.",
                        g.load1, g.cpus
                    ),
                    Some("processes"),
                ));
            } else {
                findings.push(finding(
                    "cpu",
                    "good",
                    &format!("CPU inside Linux is {cpu:.0}% used"),
                    format!(
                        "Load average {:.2} on {} vCPU — plenty of headroom.",
                        g.load1, g.cpus
                    ),
                    None,
                ));
            }
            // Memory pressure and swapping
            let avail_pct = pct(g.mem_avail, g.mem_total);
            let swap_used = g.swap_total.saturating_sub(g.swap_free);
            let swap_pct = pct(swap_used, g.swap_total);
            if avail_pct < 8.0 && g.mem_total > 0 {
                findings.push(finding(
                    "memory",
                    "warning",
                    &format!("Linux is almost out of memory ({avail_pct:.0}% free)"),
                    format!(
                        "{:.1} GB of {:.1} GB is in use. Close unused browser tabs or raise memory in Tune.",
                        (g.mem_total - g.mem_avail) as f64 / 1024.0 / 1024.0 / 1024.0,
                        g.mem_total as f64 / 1024.0 / 1024.0 / 1024.0
                    ),
                    Some("tune"),
                ));
            } else {
                findings.push(finding(
                    "memory",
                    "good",
                    &format!("{avail_pct:.0}% of Linux memory is free"),
                    format!(
                        "{:.1} GB available of {:.1} GB.",
                        g.mem_avail as f64 / 1024.0 / 1024.0 / 1024.0,
                        g.mem_total as f64 / 1024.0 / 1024.0 / 1024.0
                    ),
                    None,
                ));
            }
            if g.swap_total > 0 && swap_pct > 30.0 {
                findings.push(finding(
                    "memory",
                    "warning",
                    &format!("Linux is using {swap_pct:.0}% of its swap"),
                    "Swap lives on the virtual disk, so heavy swapping makes everything feel slow. Raise memory in Tune so the machine does not need it.",
                    Some("tune"),
                ));
            }
            // Disk headroom inside Linux
            let free_gb = g.disk_free as f64 / 1024.0 / 1024.0 / 1024.0;
            let free_pct = pct(g.disk_free, g.disk_total);
            if free_gb < 2.0 || free_pct < 6.0 {
                findings.push(finding(
                    "disk",
                    "error",
                    &format!("Linux is running out of disk space ({free_gb:.1} GB free)"),
                    "A nearly full disk slows every write and can break updates. Free space inside Linux or extend the disk from the storage alert.",
                    Some("storage"),
                ));
            } else if free_pct < 15.0 {
                findings.push(finding(
                    "disk",
                    "warning",
                    &format!("Linux disk is {free_pct:.0}% free ({free_gb:.1} GB)"),
                    "Still workable, but updates and large files can fill it quickly. Consider freeing space or extending the disk.",
                    Some("storage"),
                ));
            } else {
                findings.push(finding(
                    "disk",
                    "good",
                    &format!("Disk: {free_gb:.0} GB free ({free_pct:.0}% of Linux disk)"),
                    "Plenty of room inside Linux.",
                    None,
                ));
            }
        }
        None => {
            findings.push(finding(
                "system",
                "warning",
                "The guest agent is not answering",
                "CPU, memory and disk counters from inside Linux are unavailable (still booting or the agent is restarting). Live host figures are shown below.",
                None,
            ));
        }
    }

    // Windows host pressure
    if metrics.host.cpu_percent > 85.0 {
        findings.push(finding(
            "system",
            "warning",
            &format!("Windows itself is busy ({:.0}% CPU)", metrics.host.cpu_percent),
            "When the host PC is saturated, Linux gets less processor time. Close heavy Windows apps to give the machine room.",
            None,
        ));
    }
    if metrics.host.host_mem_avail_mb > 0 && metrics.host.host_mem_avail_mb < 1536 {
        findings.push(finding(
            "system",
            "warning",
            "Windows is low on free memory",
            format!(
                "Only {:.1} GB is available on Windows out of {:.1} GB. Lower the machine's memory in Tune or close other apps.",
                metrics.host.host_mem_avail_mb as f64 / 1024.0,
                metrics.host.host_mem_total_mb as f64 / 1024.0
            ),
            Some("tune"),
        ));
    }

    findings.sort_by_key(|f| severity_rank(&f.severity));
    let problems: Vec<&SlowFinding> = findings
        .iter()
        .filter(|f| f.severity == "error" || f.severity == "warning")
        .collect();
    let (verdict, summary) = if problems.is_empty() {
        (
            "Looks healthy".to_string(),
            "No obvious bottleneck right now — CPU, memory and disk all have headroom.".to_string(),
        )
    } else if problems.iter().any(|f| f.severity == "error") {
        (
            "Bottleneck found".to_string(),
            format!("Main finding: {}.", problems[0].title),
        )
    } else {
        (
            "Some slowdowns found".to_string(),
            format!("Main finding: {}.", problems[0].title),
        )
    };

    Ok(SlowReport {
        vm_id: rec.id.clone(),
        name: rec.name.clone(),
        running: true,
        verdict,
        summary,
        findings,
        sampled_at: chrono::Utc::now().to_rfc3339(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn record() -> store::VmRecord {
        serde_json::from_str(
            r#"{"id":"vm-1","name":"Test","distro_id":"workbench","distro_name":"Workbench","memory_mb":8192,"cpus":8,"disk_gb":64,"created_at":"2026-01-01T00:00:00Z","source_kind":"workbench","iso_path":null,"cloud_image":null,"seed_path":null,"vnc_display":0,"ssh_port":2222}"#,
        )
        .unwrap()
    }

    #[test]
    fn stopped_machine_has_stopped_badge() {
        let h = health_from(
            &record(),
            false,
            Some("resource temporarily unavailable"),
            None,
        );
        assert_eq!(h.status, "stopped");
        assert!(h.reasons.is_empty());
    }

    #[test]
    fn healthy_running_machine_is_green() {
        let guest = agent::AgentHealth {
            hostname: "linux".into(),
            os: "Debian".into(),
            kernel: "6.12".into(),
            uptime: 100.0,
            load1: 0.4,
            cpus: 8,
            mem_total: 8 * 1024 * 1024 * 1024,
            mem_avail: 5 * 1024 * 1024 * 1024,
            disk_total: 64 * 1024 * 1024 * 1024,
            disk_free: 40 * 1024 * 1024 * 1024,
        };
        let h = health_from(&record(), true, None, Some(&guest));
        assert_eq!(h.status, "ok", "{:?}", h.reasons);
        assert_eq!(h.label, "Healthy");
    }

    #[test]
    fn low_disk_and_fallback_notes_raise_the_badge() {
        let guest = agent::AgentHealth {
            hostname: "linux".into(),
            os: "Debian".into(),
            kernel: "6.12".into(),
            uptime: 100.0,
            load1: 16.0,
            cpus: 8,
            mem_total: 8 * 1024 * 1024 * 1024,
            mem_avail: 300 * 1024 * 1024,
            disk_total: 64 * 1024 * 1024 * 1024,
            disk_free: 1024 * 1024 * 1024,
        };
        let h = health_from(
            &record(),
            true,
            Some("Hardware 3D could not start on this PC; the machine is using the software display (VNC) instead."),
            Some(&guest),
        );
        assert_eq!(h.status, "error");
        assert!(h.reasons.iter().any(|r| r.contains("disk space")));
        assert!(h.reasons.iter().any(|r| r.contains("memory")));
        assert!(h.reasons.iter().any(|r| r.contains("busy")));
        assert!(h.reasons.iter().any(|r| r.contains("Hardware 3D")));
        let software = health_from(
            &record(),
            true,
            Some("Hardware acceleration could not start; AnyOS fell back to software emulation."),
            Some(&guest),
        );
        assert_eq!(software.status, "error");
        assert!(software
            .reasons
            .iter()
            .any(|r| r.contains("software emulation")));
    }
}
