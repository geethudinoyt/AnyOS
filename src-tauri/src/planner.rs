//! Offline natural-language action planner (item 143).
//!
//! Turns short plain-English requests like "Set up a Python web-server
//! machine" or "Install Git and Meld on My Linux PC" into a visible list of
//! concrete steps. Nothing runs until the person confirms the plan; execution
//! only accepts the fixed, validated step kinds below (no shell commands from
//! the text). It uses no AI service and no network: the parser is local and
//! deterministic.

use crate::{apps, catalog, onboarding, packs, safety, scheduled, store, templates, vm};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct PlanStep {
    pub kind: String,
    pub label: String,
    pub detail: String,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default)]
    pub params: Value,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ActionPlan {
    pub request: String,
    pub summary: String,
    pub steps: Vec<PlanStep>,
    pub executable: bool,
    pub warnings: Vec<String>,
    pub privacy_note: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct PlanResult {
    pub ok: bool,
    pub messages: Vec<String>,
    pub machine_id: Option<String>,
    pub machine_name: Option<String>,
}

#[derive(Clone, Debug)]
struct VmSummary {
    id: String,
    name: String,
    running: bool,
}

#[derive(Clone)]
struct PlanContext {
    vms: Vec<VmSummary>,
    has_workbench: bool,
    cached_images: Vec<String>,
    catalog: Vec<catalog::Distro>,
}

fn current_context() -> PlanContext {
    PlanContext {
        vms: store::list()
            .into_iter()
            .filter(|r| !r.builder)
            .map(|r| {
                let running = vm::record_alive(&r);
                VmSummary {
                    id: r.id,
                    name: r.name,
                    running,
                }
            })
            .collect(),
        has_workbench: store::workbench_image().is_file(),
        cached_images: catalog::cached_images()
            .into_iter()
            .map(|c| c.filename)
            .collect(),
        catalog: catalog::get_catalog(),
    }
}

fn step(
    kind: &str,
    label: impl AsRef<str>,
    detail: impl AsRef<str>,
    target: Option<&str>,
    params: Value,
) -> PlanStep {
    PlanStep {
        kind: kind.into(),
        label: label.as_ref().to_string(),
        detail: detail.as_ref().to_string(),
        target: target.map(str::to_string),
        params,
    }
}

fn finalize(request: &str, steps: Vec<PlanStep>, warnings: Vec<String>) -> ActionPlan {
    let executable = !steps.is_empty() && warnings.is_empty();
    let summary = if steps.is_empty() {
        "I could not find a safe plan for that request. Try: \"Set up a Python web-server machine\", \"Make a 4 GB Linux Mint machine\", \"Install Git and Meld on My Linux PC\", \"Take a restore point of My Linux PC\", or \"Back up my projects now\".".to_string()
    } else {
        format!(
            "{} step{} proposed: {}.",
            steps.len(),
            if steps.len() == 1 { "" } else { "s" },
            steps
                .iter()
                .map(|s| s.label.clone())
                .collect::<Vec<_>>()
                .join("; ")
        )
    };
    ActionPlan {
        request: request.to_string(),
        summary,
        steps,
        executable,
        warnings,
        privacy_note:
            "Offline planner: this runs locally and sends nothing to an AI service or the network."
                .into(),
    }
}

fn contains_word(text_lower: &str, word: &str) -> bool {
    let word = word.to_lowercase();
    if word.trim().is_empty() {
        return false;
    }
    let bytes = text_lower.as_bytes();
    let needle = word.as_bytes();
    if needle.len() > bytes.len() {
        return false;
    }
    let mut start = 0usize;
    while let Some(pos) = text_lower[start..].find(&word) {
        let at = start + pos;
        let before_ok = at == 0 || {
            let b = bytes[at - 1] as char;
            !(b.is_ascii_alphanumeric() || b == '_')
        };
        let end = at + needle.len();
        let after_ok = end == bytes.len() || {
            let b = bytes[end] as char;
            !(b.is_ascii_alphanumeric() || b == '_')
        };
        if before_ok && after_ok {
            return true;
        }
        start = at + 1;
        if start >= text_lower.len() {
            break;
        }
    }
    false
}

fn find_role(text_lower: &str) -> Option<&'static str> {
    for (id, words) in [
        ("student", &["student", "study"][..]),
        ("developer", &["developer", "coding", "programmer"][..]),
        ("creator", &["creator", "creative", "designer"][..]),
        ("tinkerer", &["tinkerer", "maker"][..]),
        ("office", &["office", "writing"][..]),
    ] {
        if words.iter().any(|w| contains_word(text_lower, w)) {
            return Some(id);
        }
    }
    None
}

fn find_vm<'a>(ctx: &'a PlanContext, text_lower: &str) -> Option<&'a VmSummary> {
    // Longest machine name mentioned in the request wins.
    let mut mentioned: Vec<&VmSummary> = ctx
        .vms
        .iter()
        .filter(|v| !v.name.trim().is_empty() && text_lower.contains(&v.name.to_lowercase()))
        .collect();
    mentioned.sort_by_key(|a| std::cmp::Reverse(a.name.len()));
    if let Some(vm) = mentioned.first() {
        return Some(vm);
    }
    if ctx.vms.len() == 1 {
        return ctx.vms.first();
    }
    ctx.vms
        .iter()
        .find(|v| v.running)
        .or_else(|| ctx.vms.first())
}

fn unique_name(ctx: &PlanContext, base: &str) -> String {
    let base = base.trim();
    let names: Vec<String> = ctx.vms.iter().map(|v| v.name.to_lowercase()).collect();
    if !names.iter().any(|n| n == &base.to_lowercase()) {
        return base.to_string();
    }
    let mut n = 2;
    loop {
        let candidate = format!("{base} {n}");
        if !names.iter().any(|x| *x == candidate.to_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

/// Find the first "<number> GB" occurrence. Returns (number, was_disk_hint).
fn first_gb(text_lower: &str) -> Option<(u32, bool)> {
    let bytes = text_lower.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            let num: u32 = text_lower[start..i].parse().ok()?;
            let mut j = i;
            while j < bytes.len() && (bytes[j] == b' ' || bytes[j] == b'\t') {
                j += 1;
            }
            if text_lower[j..].starts_with("gb") || text_lower[j..].starts_with("gib") {
                let after = j + if text_lower[j..].starts_with("gib") {
                    3
                } else {
                    2
                };
                let tail = text_lower[after..].trim_start();
                let disk_hint = tail.starts_with("disk")
                    || tail.starts_with("storage")
                    || text_lower[..start].trim_end().ends_with("disk")
                    || text_lower[..start].trim_end().ends_with("storage");
                return Some((num, disk_hint));
            }
            if i == start {
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    None
}

fn first_vcpu(text_lower: &str) -> Option<u32> {
    let tokens: Vec<&str> = text_lower
        .split(|c: char| !(c.is_ascii_alphanumeric()))
        .filter(|t| !t.is_empty())
        .collect();
    for pair in tokens.windows(2) {
        if let Ok(n) = pair[0].parse::<u32>() {
            let unit = pair[1];
            if unit == "vcpu"
                || unit == "vcpus"
                || unit == "cpu"
                || unit == "cpus"
                || unit == "core"
                || unit == "cores"
                || unit == "thread"
                || unit == "threads"
            {
                return Some(n);
            }
        }
    }
    None
}

fn plan_create_machine(text_lower: &str, ctx: &PlanContext) -> Option<ActionPlan> {
    let wants_create = text_lower.contains("set up")
        || text_lower.starts_with("create")
        || text_lower.starts_with("make")
        || text_lower.contains("create a")
        || text_lower.contains("make a")
        || text_lower.contains("new machine")
        || text_lower.contains("new virtual machine")
        || text_lower.starts_with("build me");
    if !wants_create {
        return None;
    }
    let request = text_lower.to_string();
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    let role = find_role(text_lower);

    // Python web-server starter (Workbench + Developer role + FastAPI project).
    let python_web = contains_word(text_lower, "python")
        && (text_lower.contains("web")
            || text_lower.contains("server")
            || text_lower.contains("fastapi")
            || text_lower.contains("api"));
    if python_web || text_lower.contains("fastapi") {
        if !ctx.has_workbench {
            warnings.push(
                "AnyOS Workbench is not installed; install it from the Library first.".into(),
            );
        }
        let name = unique_name(ctx, "Python Web Server");
        steps.push(step(
            "create_machine",
            format!("Create machine \"{name}\""),
            "AnyOS Workbench base, 4 GB RAM, 4 vCPU, 40 GB disk; starts stopped so you can start it when ready.",
            Some("new"),
            json!({
                "name": name,
                "distro_id": "anyos-workbench",
                "distro_name": "AnyOS Workbench",
                "source_kind": "workbench",
                "memory_mb": 4096,
                "cpus": 4,
                "disk_gb": 40
            }),
        ));
        steps.push(step(
            "apply_role",
            format!("Apply the {} role", role.unwrap_or("developer")),
            "Adds starter files and wallpaper to the shared folder and recommends matching packs.",
            Some("new"),
            json!({"role": role.unwrap_or("developer")}),
        ));
        steps.push(step(
            "create_project",
            "Create the python-web-server FastAPI project",
            "Writes app/main.py, requirements.txt, tests and README into Projects/python-web-server (synced to ~/AnyOS/Projects).",
            Some("new"),
            json!({"template_id": "python-fastapi", "folder_name": "python-web-server"}),
        ));
        return Some(finalize(&request, steps, warnings));
    }

    // Tutorial machine.
    if text_lower.contains("tutorial")
        || text_lower.contains("first-hour")
        || text_lower.contains("try linux")
    {
        let label = "Create the resettable tutorial machine";
        steps.push(step(
            "tutorial",
            label,
            "Uses the built-in tutorial VM builder: Workbench base with Student starter files that resets to a clean disk on shutdown and on demand.",
            None,
            json!({}),
        ));
        if !ctx.has_workbench {
            warnings.push(
                "AnyOS Workbench is not installed; install it from the Library first.".into(),
            );
        }
        return Some(finalize(&request, steps, warnings));
    }

    // Generic machine from Workbench or a catalog distro mentioned by name.
    let mut distro: Option<catalog::Distro> = None;
    if text_lower.contains("workbench") {
        if let Some(d) = ctx.catalog.iter().find(|d| d.id == "anyos-workbench") {
            distro = Some(d.clone());
        }
    }
    if distro.is_none() {
        let mut matches: Vec<&catalog::Distro> = ctx
            .catalog
            .iter()
            .filter(|d| {
                let name = d.name.to_lowercase();
                name.len() >= 3 && text_lower.contains(&name)
            })
            .collect();
        matches.sort_by_key(|a| std::cmp::Reverse(a.name.len()));
        distro = matches.first().cloned().cloned();
    }
    if distro.is_none()
        && (text_lower.contains("workbench") || text_lower.contains("linux machine"))
    {
        distro = Some(catalog::Distro {
            id: "anyos-workbench".into(),
            name: "AnyOS Workbench".into(),
            version: "".into(),
            family: "Debian".into(),
            category: "".into(),
            kind: "workbench".into(),
            desktop: "Xfce".into(),
            accent: "#0ea5e9".into(),
            description: "".into(),
            homepage: "".into(),
            url: "".into(),
            filename: "".into(),
            sha256: "".into(),
            sha512: "".into(),
            size_mb: 0,
            memory_mb: 4096,
            disk_gb: 40,
            featured: false,
            verified: true,
            firmware: "".into(),
        });
    }
    let distro = distro?;
    let is_workbench = distro.kind == "workbench" || distro.source_kind_is_workbench();
    let gb = first_gb(text_lower);
    let (mut memory_mb, mut disk_gb) = if is_workbench {
        (4096u32, 40u32)
    } else {
        (distro.memory_mb.max(1024), distro.disk_gb.max(8))
    };
    if let Some((n, disk_hint)) = gb {
        if disk_hint {
            disk_gb = n.clamp(8, 512);
        } else {
            memory_mb = n.clamp(1, 64) * 1024;
        }
    }
    let cpus = first_vcpu(text_lower)
        .map(|n| n.clamp(1, 32))
        .unwrap_or(if is_workbench { 4 } else { 2 });
    let base_name = if is_workbench {
        "Workbench Machine".to_string()
    } else {
        format!("{} Machine", distro.name)
    };
    let name = unique_name(ctx, &base_name);

    if !is_workbench {
        let needed_file = &distro.filename;
        if distro.kind == "cloud" && !ctx.cached_images.iter().any(|f| f == needed_file) {
            warnings.push(format!(
                "{} is not downloaded on this PC yet. Open Distros and download {} first.",
                distro.name, distro.name
            ));
        }
        if distro.kind == "iso" && !ctx.cached_images.iter().any(|f| f == needed_file) {
            warnings.push(format!(
                "{} is not downloaded on this PC yet. Open Distros and download {} first.",
                distro.name, distro.name
            ));
        }
    } else if !ctx.has_workbench {
        warnings
            .push("AnyOS Workbench is not installed; install it from the Library first.".into());
    }

    steps.push(step(
        "create_machine",
        format!(
            "Create machine \"{name}\"",
            name = name
        ),
        format!(
            "{} base, {} GB RAM, {} vCPU, {} GB disk.",
            if is_workbench { "AnyOS Workbench" } else { distro.name.as_str() },
            memory_mb / 1024,
            cpus,
            disk_gb
        ),
        Some("new"),
        json!({
            "name": name,
            "distro_id": if is_workbench { "anyos-workbench".to_string() } else { distro.id.clone() },
            "distro_name": if is_workbench { "AnyOS Workbench".to_string() } else { format!("{} {}", distro.name, distro.version) },
            "source_kind": if is_workbench { "workbench".to_string() } else { distro.kind.clone() },
            "memory_mb": memory_mb,
            "cpus": cpus,
            "disk_gb": disk_gb
        }),
    ));
    if let Some(role_id) = role {
        steps.push(step(
            "apply_role",
            format!("Apply the {} role", role_id),
            "Adds starter files and wallpaper to the new machine's shared folder.",
            Some("new"),
            json!({"role": role_id}),
        ));
    }
    let project = if text_lower.contains("fastapi")
        || (contains_word(text_lower, "python") && text_lower.contains("api"))
    {
        Some(("python-fastapi", "python-web-server"))
    } else if text_lower.contains("react") || text_lower.contains("vite") {
        Some(("react-vite", "react-app"))
    } else if text_lower.contains("notebook") || text_lower.contains("data science") {
        Some(("data-notebook", "data-notebook"))
    } else {
        None
    };
    if let Some((template, folder)) = project {
        steps.push(step(
            "create_project",
            format!("Create the {folder} {template} project"),
            format!("Writes the starter project into Projects/{folder} in the new machine."),
            Some("new"),
            json!({"template_id": template, "folder_name": folder}),
        ));
    }
    Some(finalize(&request, steps, warnings))
}

trait DistroExt {
    fn source_kind_is_workbench(&self) -> bool;
}
impl DistroExt for catalog::Distro {
    fn source_kind_is_workbench(&self) -> bool {
        self.kind == "workbench" || self.id == "anyos-workbench"
    }
}

fn plan_restore_point(text_lower: &str, ctx: &PlanContext) -> Option<ActionPlan> {
    if !(text_lower.contains("restore point")
        || text_lower.contains("snapshot")
        || text_lower.contains("restore-point"))
    {
        return None;
    }
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    if let Some(vm) = find_vm(ctx, text_lower) {
        if vm.running {
            warnings.push(format!(
                "{} is running. Stop it first: restore points are saved while the machine is stopped.",
                vm.name
            ));
        }
        steps.push(step(
            "create_restore_point",
            format!("Save a restore point on {}", vm.name),
            "Creates an internal qcow2 snapshot labelled planner in the machine's Backups panel.",
            Some(&vm.id),
            json!({"id": vm.id, "label": "planner"}),
        ));
    } else {
        warnings.push("No machine found to snapshot. Create one in the Library first.".into());
    }
    Some(finalize(text_lower, steps, warnings))
}

fn plan_install(text_lower: &str, ctx: &PlanContext) -> Option<ActionPlan> {
    if !(text_lower.contains("install") || text_lower.starts_with("add ")) {
        return None;
    }
    // Ignore requests that are really machine creation ("install Ubuntu machine").
    if text_lower.contains("machine")
        && (text_lower.contains("set up")
            || text_lower.contains("create")
            || text_lower.contains("make"))
    {
        return None;
    }
    let mut app_matches: Vec<(usize, apps::AppEntry)> = Vec::new();
    for app in apps::list_apps() {
        let name = app.name.to_lowercase();
        let id = app.id.to_lowercase();
        let pos = if name.len() >= 2 {
            text_lower.find(&name)
        } else {
            None
        };
        let pos = pos.or_else(|| {
            if id.len() >= 2 && contains_word(text_lower, &id) {
                text_lower.find(&id)
            } else {
                None
            }
        });
        if let Some(p) = pos {
            app_matches.push((p, app));
        }
    }
    app_matches.sort_by_key(|(p, _)| *p);
    let mut seen = std::collections::HashSet::new();
    app_matches.retain(|(_, a)| seen.insert(a.id.clone()));

    let mut pack_matches: Vec<(usize, packs::Pack)> = Vec::new();
    if app_matches.is_empty() {
        for pack in packs::list() {
            let name = pack.name.to_lowercase();
            let id = pack.id.to_lowercase();
            let pos = text_lower.find(&name).or_else(|| {
                if contains_word(text_lower, &id) {
                    text_lower.find(&id)
                } else {
                    None
                }
            });
            if let Some(p) = pos {
                pack_matches.push((p, pack));
            }
        }
        pack_matches.sort_by_key(|(p, _)| *p);
    }

    if app_matches.is_empty() && pack_matches.is_empty() {
        return None;
    }
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    let target = find_vm(ctx, text_lower);
    if let Some(vm) = target {
        if !vm.running {
            warnings.push(format!(
                "{} is stopped. Start it, then run the plan again - apps and packs install inside a running machine.",
                vm.name
            ));
        }
        for (_, app) in &app_matches {
            steps.push(step(
                "install_app",
                format!("Install {} in {}", app.name, vm.name),
                format!("{} - {}", app.category, app.description),
                Some(&vm.id),
                json!({"app_id": app.id}),
            ));
        }
        for (_, pack) in &pack_matches {
            steps.push(step(
                "install_pack",
                format!("Install the {} pack in {}", pack.name, vm.name),
                format!(
                    "About {} MB download, {} MB inside Linux. {}",
                    pack.download_mb, pack.disk_mb, pack.blurb
                ),
                Some(&vm.id),
                json!({"pack_id": pack.id}),
            ));
        }
    } else {
        warnings.push("No running machine found. Start a Linux machine first.".into());
    }
    Some(finalize(text_lower, steps, warnings))
}

fn plan_role(text_lower: &str, ctx: &PlanContext) -> Option<ActionPlan> {
    let role = find_role(text_lower)?;
    if !(text_lower.contains("role")
        || text_lower.contains("preset")
        || text_lower.contains("apply"))
    {
        return None;
    }
    let mut steps = Vec::new();
    let mut warnings = Vec::new();
    if let Some(vm) = find_vm(ctx, text_lower) {
        steps.push(step(
            "apply_role",
            format!("Apply the {} role to {}", role, vm.name),
            "Creates starter files and wallpaper in ~/AnyOS/Starter and recommends matching packs.",
            Some(&vm.id),
            json!({"role": role}),
        ));
    } else {
        warnings.push("No machine found. Create one in the Library first.".into());
    }
    Some(finalize(text_lower, steps, warnings))
}

fn plan_backup(text_lower: &str) -> Option<ActionPlan> {
    let backup_word = text_lower.contains("back up") || text_lower.contains("backup");
    if !backup_word
        || !(text_lower.contains("project")
            || text_lower.contains("config")
            || text_lower.contains("now"))
    {
        return None;
    }
    let steps = vec![step(
        "backup_now",
        "Back up projects and machine configs now",
        "Writes a zip into AnyOS\\Backups\\scheduled with sanitized machine configs and shared-folder project files. No passwords, tokens or keys are included.",
        None,
        json!({}),
    )];
    Some(finalize(text_lower, steps, Vec::new()))
}

fn plan_with_context(request: &str, ctx: &PlanContext) -> ActionPlan {
    let text = request.trim().to_lowercase();
    if text.is_empty() {
        return finalize(
            request,
            Vec::new(),
            vec!["Type a request first, for example: Set up a Python web-server machine.".into()],
        );
    }
    if let Some(plan) = plan_backup(&text) {
        return plan;
    }
    if let Some(plan) = plan_create_machine(&text, ctx) {
        return plan;
    }
    if let Some(plan) = plan_restore_point(&text, ctx) {
        return plan;
    }
    if let Some(plan) = plan_install(&text, ctx) {
        return plan;
    }
    if let Some(plan) = plan_role(&text, ctx) {
        return plan;
    }
    finalize(request, Vec::new(), Vec::new())
}

#[tauri::command]
pub fn plan_request(text: String) -> ActionPlan {
    let ctx = current_context();
    plan_with_context(&text, &ctx)
}

fn resolve_target(step: &PlanStep, new_id: &Option<String>) -> Result<String, String> {
    match step.target.as_deref() {
        Some("new") => new_id
            .clone()
            .ok_or("This step needs a newly created machine first.".into()),
        Some(id) if !id.is_empty() => Ok(id.to_string()),
        _ => Err("This step has no target machine.".into()),
    }
}

fn run_ssh_script(port: u16, user: &str, script: &str, done_marker: &str) -> Result<(), String> {
    let mut ok = false;
    let finished = vm::ssh_script(port, user, script, |line| {
        if line.contains(done_marker) {
            ok = true;
        }
    });
    if finished && ok {
        Ok(())
    } else {
        Err("The install script did not finish inside the machine.".into())
    }
}

fn execute_step(step: &PlanStep, new_id: &mut Option<String>) -> Result<String, String> {
    match step.kind.as_str() {
        "create_machine" => {
            let name = step
                .params
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            let distro_id = step
                .params
                .get("distro_id")
                .and_then(|v| v.as_str())
                .unwrap_or("anyos-workbench")
                .to_string();
            let distro_name = step
                .params
                .get("distro_name")
                .and_then(|v| v.as_str())
                .unwrap_or("AnyOS Workbench")
                .to_string();
            let source_kind = step
                .params
                .get("source_kind")
                .and_then(|v| v.as_str())
                .unwrap_or("workbench")
                .to_string();
            let memory_mb = step
                .params
                .get("memory_mb")
                .and_then(|v| v.as_u64())
                .unwrap_or(4096)
                .clamp(1024, 65536) as u32;
            let cpus = step
                .params
                .get("cpus")
                .and_then(|v| v.as_u64())
                .unwrap_or(4)
                .clamp(1, 64) as u32;
            let disk_gb = step
                .params
                .get("disk_gb")
                .and_then(|v| v.as_u64())
                .unwrap_or(40)
                .clamp(8, 512) as u32;
            let mut iso_path = None;
            let mut cloud_image = None;
            let mut firmware = None;
            match source_kind.as_str() {
                "workbench" => {}
                "cloud" | "iso" => {
                    let distro = catalog::get_catalog()
                        .into_iter()
                        .find(|d| d.id == distro_id)
                        .ok_or_else(|| format!("Unknown catalog distro: {distro_id}"))?;
                    if distro.kind != source_kind {
                        return Err(format!("{} is not a {} image.", distro.name, source_kind));
                    }
                    let cached = store::images_dir().join(&distro.filename);
                    if !cached.is_file() {
                        return Err(format!(
                            "{} is not downloaded yet. Open Distros and download it first.",
                            distro.name
                        ));
                    }
                    if source_kind == "cloud" {
                        cloud_image = Some(cached.display().to_string());
                    } else {
                        iso_path = Some(cached.display().to_string());
                        if !distro.firmware.trim().is_empty() {
                            firmware = Some(distro.firmware.clone());
                        }
                    }
                }
                other => return Err(format!("Unsupported machine source: {other}")),
            }
            let req = vm::CreateVmRequest {
                name,
                distro_id,
                distro_name,
                memory_mb,
                cpus,
                disk_gb,
                source_kind,
                iso_path,
                cloud_image,
                profile: None,
                firmware,
            };
            let rec = vm::create_vm_inner(req)?;
            *new_id = Some(rec.id.clone());
            Ok(format!(
                "Created machine \"{}\" ({} GB RAM, {} vCPU, {} GB disk).",
                rec.name,
                rec.memory_mb / 1024,
                rec.cpus,
                rec.disk_gb
            ))
        }
        "apply_role" => {
            let id = resolve_target(step, new_id)?;
            let role = step
                .params
                .get("role")
                .and_then(|v| v.as_str())
                .ok_or("Missing role preset.")?;
            let res = onboarding::apply_role_preset(id, role.to_string())?;
            Ok(res.message)
        }
        "create_project" => {
            let id = resolve_target(step, new_id)?;
            let template = step
                .params
                .get("template_id")
                .and_then(|v| v.as_str())
                .ok_or("Missing project template.")?;
            let folder = step
                .params
                .get("folder_name")
                .and_then(|v| v.as_str())
                .ok_or("Missing project folder.")?;
            let res = templates::create_vm_project(id, template.to_string(), folder.to_string())?;
            Ok(res.message)
        }
        "install_app" => {
            let id = resolve_target(step, new_id)?;
            let app_id = step
                .params
                .get("app_id")
                .and_then(|v| v.as_str())
                .ok_or("Missing app id.")?;
            let rec = store::load(&id).map_err(|e| e.to_string())?;
            if !vm::record_alive(&rec) {
                return Err(format!(
                    "Start {} first - apps install inside the running machine.",
                    rec.name
                ));
            }
            let (name, script) = apps::recipe_install_script(rec.ssh_port, &rec.user(), app_id)?;
            run_ssh_script(rec.ssh_port, &rec.user(), &script, "ANYOS_APP_DONE")?;
            Ok(format!("Installed {name} in {}.", rec.name))
        }
        "install_pack" => {
            let id = resolve_target(step, new_id)?;
            let pack_id = step
                .params
                .get("pack_id")
                .and_then(|v| v.as_str())
                .ok_or("Missing pack id.")?;
            let rec = store::load(&id).map_err(|e| e.to_string())?;
            if !vm::record_alive(&rec) {
                return Err(format!(
                    "Start {} first - packs install inside the running machine.",
                    rec.name
                ));
            }
            let user = rec.user();
            let (name, script, _) = packs::recipe_install_plan(pack_id, None, &user)?;
            run_ssh_script(rec.ssh_port, &user, &script, "ANYOS_PACK_DONE")?;
            Ok(format!("Installed the {name} pack in {}.", rec.name))
        }
        "backup_now" => {
            let out = scheduled::run_scheduled_backup_now()?;
            Ok(format!("{} Saved as {}.", out.message, out.path))
        }
        "create_restore_point" => {
            let id = step
                .params
                .get("id")
                .and_then(|v| v.as_str())
                .or(step.target.as_deref())
                .ok_or("Missing machine for restore point.")?;
            let label = step
                .params
                .get("label")
                .and_then(|v| v.as_str())
                .unwrap_or("planner");
            let points = safety::create_restore_point(id.to_string(), Some(label.to_string()))?;
            let newest = points.first().map(|p| p.tag.clone()).unwrap_or_default();
            Ok(format!("Saved restore point {newest}."))
        }
        "tutorial" => {
            let rec = vm::create_tutorial_vm_record()?;
            *new_id = Some(rec.id.clone());
            Ok(format!(
                "Tutorial machine \"{}\" is ready. It resets to a clean disk on shutdown and from Reset.",
                rec.name
            ))
        }
        other => Err(format!("Unsupported plan step: {other}")),
    }
}

#[tauri::command]
pub async fn execute_action_plan(plan: ActionPlan) -> Result<PlanResult, String> {
    if plan.steps.is_empty() {
        return Err("This plan has no steps to run.".into());
    }
    if !plan.warnings.is_empty() {
        return Err(format!("Resolve these first: {}", plan.warnings.join(" ")));
    }
    tauri::async_runtime::spawn_blocking(move || {
        let mut new_id = None;
        let mut new_name = None;
        let mut messages = Vec::new();
        for (index, step) in plan.steps.iter().enumerate() {
            match execute_step(step, &mut new_id) {
                Ok(msg) => {
                    if step.kind == "create_machine" || step.kind == "tutorial" {
                        if let Some(id) = &new_id {
                            if let Ok(rec) = store::load(id) {
                                new_name = Some(rec.name);
                            }
                        }
                    }
                    messages.push(format!("{}. {}", index + 1, msg));
                }
                Err(e) => {
                    return Err(format!(
                        "Step {} ({}) failed: {e}{}",
                        index + 1,
                        step.label,
                        if messages.is_empty() {
                            String::new()
                        } else {
                            format!(" Earlier steps: {}", messages.join(" "))
                        }
                    ));
                }
            }
        }
        Ok(PlanResult {
            ok: true,
            messages,
            machine_id: new_id,
            machine_name: new_name,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn demo_ctx() -> PlanContext {
        let mut catalog = catalog::get_catalog();
        catalog.push(catalog::Distro {
            id: "anyos-workbench".into(),
            name: "AnyOS Workbench".into(),
            version: "".into(),
            family: "Debian".into(),
            category: "".into(),
            kind: "workbench".into(),
            desktop: "Xfce".into(),
            accent: "#0ea5e9".into(),
            description: "".into(),
            homepage: "".into(),
            url: "".into(),
            filename: "".into(),
            sha256: "".into(),
            sha512: "".into(),
            size_mb: 0,
            memory_mb: 4096,
            disk_gb: 40,
            featured: false,
            verified: true,
            firmware: "".into(),
        });
        PlanContext {
            vms: vec![
                VmSummary {
                    id: "vm-linux".into(),
                    name: "My Linux PC".into(),
                    running: true,
                },
                VmSummary {
                    id: "vm-stopped".into(),
                    name: "Stopped Box".into(),
                    running: false,
                },
            ],
            has_workbench: true,
            cached_images: vec![],
            catalog,
        }
    }

    #[test]
    fn python_web_server_plan_is_concrete_and_safe() {
        let ctx = demo_ctx();
        let plan = plan_with_context("Set up a Python web-server machine", &ctx);
        assert!(plan.executable, "warnings: {:?}", plan.warnings);
        assert_eq!(plan.steps.len(), 3);
        assert_eq!(plan.steps[0].kind, "create_machine");
        assert_eq!(plan.steps[0].params["distro_id"], "anyos-workbench");
        assert_eq!(plan.steps[0].params["memory_mb"], 4096);
        assert_eq!(plan.steps[1].kind, "apply_role");
        assert_eq!(plan.steps[2].kind, "create_project");
        assert_eq!(plan.steps[2].params["template_id"], "python-fastapi");
        assert!(plan.summary.contains("Python Web Server"));
        assert!(plan.privacy_note.contains("Offline planner"));
    }

    #[test]
    fn missing_distro_image_marks_plan_not_executable() {
        let ctx = demo_ctx();
        let plan = plan_with_context("Make a 4 GB Ubuntu machine", &ctx);
        assert!(!plan.executable);
        assert!(plan
            .warnings
            .iter()
            .any(|w| w.contains("Ubuntu") && w.contains("download")));
        assert_eq!(plan.steps[0].params["memory_mb"], 4096);
    }

    #[test]
    fn install_request_finds_apps_on_the_mentioned_machine() {
        let ctx = demo_ctx();
        let plan = plan_with_context("Install Git and Meld on My Linux PC", &ctx);
        assert!(plan.executable, "warnings: {:?}", plan.warnings);
        assert_eq!(plan.steps.len(), 2);
        assert!(plan.steps.iter().all(|s| s.kind == "install_app"));
        assert!(plan
            .steps
            .iter()
            .all(|s| s.target.as_deref() == Some("vm-linux")));
        let ids: Vec<&str> = plan
            .steps
            .iter()
            .map(|s| s.params["app_id"].as_str().unwrap())
            .collect();
        assert!(ids.contains(&"git"));
        assert!(ids.contains(&"meld"));
    }

    #[test]
    fn stopped_machine_install_warns_to_start_it() {
        let ctx = demo_ctx();
        let plan = plan_with_context("Install Git on Stopped Box", &ctx);
        assert!(!plan.executable);
        assert!(plan.warnings.iter().any(|w| w.contains("stopped")));
    }

    #[test]
    fn restore_point_and_backup_plans_work() {
        let ctx = demo_ctx();
        let rp = plan_with_context("Take a restore point of Stopped Box", &ctx);
        assert!(rp.executable, "warnings: {:?}", rp.warnings);
        assert_eq!(rp.steps[0].kind, "create_restore_point");
        let running = plan_with_context("Take a restore point of My Linux PC", &ctx);
        assert!(!running.executable);
        assert!(running.warnings.iter().any(|w| w.contains("running")));
        let backup = plan_with_context("Back up my projects now", &ctx);
        assert!(backup.executable);
        assert_eq!(backup.steps[0].kind, "backup_now");
    }

    #[test]
    fn role_and_unknown_requests_are_handled() {
        let ctx = demo_ctx();
        let role = plan_with_context("Apply the Developer role to My Linux PC", &ctx);
        assert!(role.executable, "warnings: {:?}", role.warnings);
        assert_eq!(role.steps[0].kind, "apply_role");
        assert_eq!(role.steps[0].params["role"], "developer");
        let unknown = plan_with_context("Make me a sandwich", &ctx);
        assert!(!unknown.executable);
        assert!(unknown.steps.is_empty());
    }
}
