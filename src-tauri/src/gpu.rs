//! GPU and CUDA support for Windows hosts.
//!
//! An NVIDIA GPU cannot be passed through into the bundled QEMU Linux VM on
//! consumer Windows, so real CUDA work runs natively on Windows in a managed
//! Python environment inside AnyOS's data folder. Scripts live in the machine
//! shared folders (`~/AnyOS` in Linux), so files written in the Linux desktop
//! can be executed on the host GPU from here. This module detects the GPU,
//! installs a small CuPy + CUDA runtime environment only after confirmation,
//! runs a real GPU computation as a check, and runs shared-folder `.py` files.

use crate::{qemu, store};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::ipc::Channel;

const UV_VERSION: &str = "0.14.0";
const UV_WINDOWS_URL: &str =
    "https://github.com/astral-sh/uv/releases/download/0.14.0/uv-x86_64-pc-windows-msvc.zip";
const UV_WINDOWS_SHA256: &str = "4599e5fcab7f4eb1c1524c2ead0a95f825971b5d32015cdc22477193b4b7e27f";
const CUDA_PACKAGES: [&str; 5] = [
    "cupy-cuda12x",
    "nvidia-cuda-nvrtc-cu12",
    "nvidia-cuda-runtime-cu12",
    "nvidia-cuda-cccl-cu12",
    "nvidia-nvjitlink-cu12",
];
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
const MAX_OUTPUT: usize = 64 * 1024;

const CUDA_TEST_SCRIPT: &str = r#"import json
import cupy as cp

n = 1_000_000
a = cp.arange(n, dtype=cp.float64)
result = float((a * a).sum())
expected = (n - 1) * n * (2 * n - 1) // 6
props = cp.cuda.runtime.getDeviceProperties(0)
name = props["name"]
name = name.decode() if isinstance(name, bytes) else str(name)
mem_mb = int(props["totalGlobalMem"]) // 1048576
cp.cuda.Stream.null.synchronize()
relative = abs(result - float(expected)) / float(expected)
ok = relative < 1e-9
print(json.dumps({
    "ok": ok,
    "device": name,
    "memory_mb": mem_mb,
    "cupy": cp.__version__,
    "result": result,
    "expected": float(expected),
    "relative_error": relative,
}))
"#;

const EXAMPLE_SCRIPT: &str = r#"# Runs on this PC's NVIDIA GPU through the AnyOS GPU page (CuPy + CUDA).
# Edit or copy this file inside Linux in ~/AnyOS; AnyOS syncs it back here.
import cupy as cp

a = cp.arange(1_000_000, dtype=cp.float32)
total = float((a * a).sum())
props = cp.cuda.runtime.getDeviceProperties(0)
name = props["name"]
name = name.decode() if isinstance(name, bytes) else str(name)
print(f"GPU: {name}")
print(f"CUDA device memory: {int(props['totalGlobalMem']) // (1024 * 1024)} MiB")
print(f"Sum of squares 0..999999 = {total:.0f}")
"#;

static INSTALLING: AtomicBool = AtomicBool::new(false);

struct InstallGuard;

impl Drop for InstallGuard {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::SeqCst);
    }
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct GpuStatus {
    pub detected: bool,
    pub name: Option<String>,
    pub memory_mb: Option<u64>,
    pub free_mb: Option<u64>,
    pub driver_version: Option<String>,
    pub cuda_version: Option<String>,
    pub runtime_installed: bool,
    pub runtime_python: Option<String>,
    pub runtime_size_bytes: u64,
    pub cuda_dir: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct GpuEvent {
    pub line: String,
    pub done: bool,
    pub ok: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct GpuRunResult {
    pub ok: bool,
    pub output: String,
}

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct GpuScript {
    pub vm_id: String,
    pub vm_name: String,
    pub rel: String,
    pub size_bytes: u64,
}

fn emit(channel: &Channel<GpuEvent>, line: impl Into<String>, done: bool, ok: bool) {
    let _ = channel.send(GpuEvent {
        line: line.into(),
        done,
        ok,
    });
}

fn cuda_root() -> PathBuf {
    store::data_dir().join("cuda")
}

fn uv_exe() -> PathBuf {
    cuda_root().join("bin").join("uv.exe")
}

fn venv_dir() -> PathBuf {
    cuda_root().join("venv")
}

fn venv_python() -> PathBuf {
    venv_dir().join("Scripts").join("python.exe")
}

fn python_install_dir() -> PathBuf {
    cuda_root().join("python")
}

fn cache_dir() -> PathBuf {
    cuda_root().join("cache")
}

fn runtime_marker() -> PathBuf {
    cuda_root().join("runtime.json")
}

fn runtime_ready() -> bool {
    runtime_marker().is_file() && venv_python().is_file()
}

fn folder_size(dir: &Path) -> u64 {
    let mut total = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&current) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            match entry.metadata() {
                Ok(meta) if meta.is_dir() => stack.push(path),
                Ok(meta) if meta.is_file() => total = total.saturating_add(meta.len()),
                _ => {}
            }
        }
    }
    total
}

fn find_nvidia_smi() -> Option<PathBuf> {
    if let Ok(root) = std::env::var("SystemRoot") {
        let p = Path::new(&root).join("System32").join("nvidia-smi.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let p = dir.join("nvidia-smi.exe");
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn parse_mb(value: &str) -> Option<u64> {
    let clean: String = value
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    clean.parse::<f64>().ok().map(|n| n.round() as u64)
}

/// Parse one `--format=csv,noheader,nounits` line:
/// `name, memory.total, memory.free, driver_version`
fn parse_nvidia_line(line: &str) -> Option<GpuStatus> {
    let parts: Vec<&str> = line.split(',').map(str::trim).collect();
    if parts.len() < 4 || parts[0].is_empty() {
        return None;
    }
    Some(GpuStatus {
        detected: true,
        name: Some(parts[0].to_string()),
        memory_mb: parse_mb(parts[1]),
        free_mb: parse_mb(parts[2]),
        driver_version: Some(parts[3].to_string()),
        ..Default::default()
    })
}

fn parse_cuda_version(header: &str) -> Option<String> {
    for line in header.lines() {
        let upper = line.to_ascii_uppercase();
        let Some(cuda_at) = upper.find("CUDA") else {
            continue;
        };
        let tail = &line[cuda_at..];
        let Some((_, after)) = tail.split_once(':') else {
            continue;
        };
        let token = after.split_whitespace().next().unwrap_or("");
        let clean = token.trim_matches(|c: char| !(c.is_ascii_digit() || c == '.'));
        if !clean.is_empty() && clean.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            return Some(clean.to_string());
        }
    }
    None
}

fn query_gpu() -> GpuStatus {
    let Some(smi) = find_nvidia_smi() else {
        return GpuStatus {
            cuda_dir: cuda_root().display().to_string(),
            ..Default::default()
        };
    };
    let query = qemu::hidden_command(&smi)
        .args([
            "--query-gpu=name,memory.total,memory.free,driver_version",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok();
    let mut status = query
        .as_ref()
        .filter(|o| o.status.success())
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .find_map(parse_nvidia_line)
        })
        .unwrap_or_default();
    if let Ok(header) = qemu::hidden_command(&smi).output() {
        if header.status.success() {
            status.cuda_version = parse_cuda_version(&String::from_utf8_lossy(&header.stdout));
        }
    }
    status
}

fn current_status() -> GpuStatus {
    let mut status = query_gpu();
    status.runtime_installed = runtime_ready();
    status.runtime_python = status
        .runtime_installed
        .then(|| venv_python().display().to_string());
    status.runtime_size_bytes = folder_size(&cuda_root());
    status.cuda_dir = cuda_root().display().to_string();
    status
}

#[tauri::command]
pub fn gpu_status() -> GpuStatus {
    current_status()
}

fn clip_output(text: String) -> String {
    if text.len() <= MAX_OUTPUT {
        return text;
    }
    let mut start = text.len() - MAX_OUTPUT;
    while start < text.len() && !text.is_char_boundary(start) {
        start += 1;
    }
    format!("… (earlier output trimmed)\n{}", &text[start..])
}

fn run_capture(cmd: &mut Command) -> Result<(bool, String), String> {
    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let out = cmd.output().map_err(|e| {
        format!(
            "Could not start {}: {e}",
            cmd.get_program().to_string_lossy()
        )
    })?;
    let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&err);
    }
    Ok((out.status.success(), clip_output(text)))
}

fn ensure_uv(channel: &Channel<GpuEvent>) -> Result<PathBuf, String> {
    let exe = uv_exe();
    if exe.is_file() {
        return Ok(exe);
    }
    emit(
        channel,
        format!("Downloading uv {UV_VERSION} (about 16 MB)…"),
        false,
        false,
    );
    std::fs::create_dir_all(exe.parent().unwrap_or(Path::new(".")))
        .map_err(|e| format!("Could not create the CUDA folder: {e}"))?;
    let client = reqwest::Client::builder()
        .connect_timeout(std::time::Duration::from_secs(20))
        .timeout(std::time::Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;
    let bytes = tauri::async_runtime::block_on(async {
        let res = client
            .get(UV_WINDOWS_URL)
            .send()
            .await
            .map_err(|e| format!("Could not download uv: {e}"))?
            .error_for_status()
            .map_err(|e| format!("The uv download failed: {e}"))?;
        res.bytes()
            .await
            .map_err(|e| format!("Could not read uv: {e}"))
    })?;
    let digest: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if digest != UV_WINDOWS_SHA256 {
        return Err(
            "The downloaded uv package failed its integrity check. Check your connection and try again."
                .into(),
        );
    }
    let cursor = std::io::Cursor::new(&bytes);
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("The uv archive is damaged: {e}"))?;
    let mut found = false;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Could not open the uv archive: {e}"))?;
        let name = entry
            .name()
            .map_err(|e| format!("Could not read an entry name in the uv archive: {e}"))?
            .to_ascii_lowercase();
        if name == "uv.exe" || name.ends_with("/uv.exe") || name.ends_with("\\uv.exe") {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| format!("Could not extract uv: {e}"))?;
            if buf.len() < 1_000_000 {
                return Err("The uv archive did not contain a usable program.".into());
            }
            std::fs::write(&exe, &buf).map_err(|e| format!("Could not save uv: {e}"))?;
            found = true;
            break;
        }
    }
    if !found {
        return Err("The uv archive did not contain uv.exe.".into());
    }
    emit(channel, "uv is ready.", false, false);
    Ok(exe)
}

fn install_runtime_inner(channel: &Channel<GpuEvent>) -> Result<(), String> {
    if INSTALLING
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("A CUDA runtime installation is already running.".into());
    }
    let _guard = InstallGuard;

    let root = cuda_root();
    std::fs::create_dir_all(&root)
        .map_err(|e| format!("Could not create {}: {e}", root.display()))?;
    let uv = ensure_uv(channel)?;
    let cache = cache_dir();
    let python_dir = python_install_dir();
    let envs: Vec<(&str, String)> = vec![
        ("UV_CACHE_DIR", cache.display().to_string()),
        ("UV_PYTHON_INSTALL_DIR", python_dir.display().to_string()),
        ("UV_NO_PROGRESS", "1".to_string()),
        ("UV_HTTP_TIMEOUT", "120".to_string()),
    ];

    emit(
        channel,
        "Preparing the Python 3.12 environment (downloads Python if this PC has none)…",
        false,
        false,
    );
    let mut cmd = qemu::hidden_command(&uv);
    cmd.args(["venv", "--clear", "--python", "3.12"])
        .arg(venv_dir());
    for (k, v) in &envs {
        cmd.env(k, v);
    }
    let (ok, out) = run_capture(&mut cmd)?;
    if !ok {
        return Err(format!(
            "Could not prepare the Python environment:\n{}",
            clip_output(out)
        ));
    }

    emit(
        channel,
        "Installing CuPy and the CUDA runtime libraries (about 300 MB download; this can take a few minutes)?",
        false,
        false,
    );
    let py = venv_python();
    if !py.is_file() {
        return Err("The Python environment was not created.".into());
    }
    let mut cmd = qemu::hidden_command(&uv);
    cmd.args(["pip", "install", "--python"]).arg(&py);
    cmd.args(CUDA_PACKAGES);
    for (k, v) in &envs {
        cmd.env(k, v);
    }
    let (ok, out) = run_capture(&mut cmd)?;
    if !ok {
        return Err(format!(
            "Could not install the CUDA runtime:\n{}",
            clip_output(out)
        ));
    }
    for line in out
        .lines()
        .rev()
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        if !line.trim().is_empty() {
            emit(channel, line.to_string(), false, false);
        }
    }

    let marker = serde_json::json!({
        "installed_at": chrono::Utc::now().to_rfc3339(),
        "uv_version": UV_VERSION,
        "packages": CUDA_PACKAGES,
    });
    std::fs::write(
        runtime_marker(),
        serde_json::to_string_pretty(&marker).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Could not save the CUDA runtime record: {e}"))?;
    // The download cache is only useful during installation and can be large;
    // the installed environment is self-contained without it.
    let _ = std::fs::remove_dir_all(&cache);
    emit(
        channel,
        "CUDA runtime installed. Ready to run GPU work.",
        false,
        false,
    );
    Ok(())
}

#[tauri::command]
pub async fn gpu_install_runtime(on_event: Channel<GpuEvent>) -> Result<(), String> {
    let live = on_event.clone();
    let worker = on_event.clone();
    let result = tauri::async_runtime::spawn_blocking(move || install_runtime_inner(&worker))
        .await
        .map_err(|e| e.to_string())?;
    match &result {
        Ok(()) => emit(&live, "Done.", true, true),
        Err(e) => emit(&live, e.clone(), true, false),
    }
    result
}

fn parse_test_ok(output: &str) -> Option<bool> {
    for line in output.lines() {
        let line = line.trim();
        if !line.starts_with('{') {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(line) {
            if let Some(ok) = value.get("ok").and_then(|v| v.as_bool()) {
                return Some(ok);
            }
        }
    }
    None
}

fn test_inner() -> Result<GpuRunResult, String> {
    if !runtime_ready() {
        return Err(
            "Install the CUDA runtime first — it is downloaded once into AnyOS's data folder."
                .into(),
        );
    }
    let root = cuda_root();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let script = root.join("cuda_test.py");
    std::fs::write(&script, CUDA_TEST_SCRIPT).map_err(|e| e.to_string())?;
    let mut cmd = qemu::hidden_command(&venv_python());
    cmd.arg(&script)
        .current_dir(&root)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("CUDA_VISIBLE_DEVICES", "0");
    let (status_ok, output) = run_capture(&mut cmd)?;
    let ok = status_ok && parse_test_ok(&output).unwrap_or(false);
    Ok(GpuRunResult { ok, output })
}

#[tauri::command]
pub async fn gpu_test() -> Result<GpuRunResult, String> {
    tauri::async_runtime::spawn_blocking(test_inner)
        .await
        .map_err(|e| e.to_string())?
}

fn collect_scripts(dir: &Path, root: &Path, depth: usize, out: &mut Vec<(String, u64)>) {
    if depth > 4 || out.len() >= 80 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if out.len() >= 80 {
            return;
        }
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if IGNORED_DIRS
                .iter()
                .any(|ignored| name.eq_ignore_ascii_case(ignored))
            {
                continue;
            }
            collect_scripts(&path, root, depth + 1, out);
        } else if file_type.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("py"))
        {
            let Ok(rel) = path.strip_prefix(root) else {
                continue;
            };
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            out.push((rel.to_string_lossy().replace('\\', "/"), size));
        }
    }
}

fn list_scripts_inner() -> Vec<GpuScript> {
    let mut seen_dirs: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for rec in store::list() {
        let root = rec.share_dir();
        if seen_dirs.iter().any(|d| d == &root) {
            continue;
        }
        seen_dirs.push(root.clone());
        let mut found = Vec::new();
        collect_scripts(&root, &root, 0, &mut found);
        for (rel, size_bytes) in found {
            out.push(GpuScript {
                vm_id: rec.id.clone(),
                vm_name: rec.name.clone(),
                rel,
                size_bytes,
            });
        }
    }
    out.sort_by(|a, b| {
        a.vm_name
            .to_lowercase()
            .cmp(&b.vm_name.to_lowercase())
            .then_with(|| a.rel.cmp(&b.rel))
    });
    out
}

#[tauri::command]
pub fn gpu_list_scripts() -> Vec<GpuScript> {
    list_scripts_inner()
}

fn resolve_script(vm_id: &str, rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty()
        || rel.len() > 4096
        || rel.starts_with('/')
        || rel.contains('\\')
        || rel.contains(':')
        || rel.contains('\0')
    {
        return Err("That script path is not valid.".into());
    }
    let rec =
        store::load(vm_id).map_err(|_| "That machine is no longer in your library.".to_string())?;
    let root = rec.share_dir();
    let root_c = std::fs::canonicalize(&root)
        .map_err(|_| "The machine's shared folder could not be found.".to_string())?;
    let rel_path = Path::new(rel);
    let mut parts = 0usize;
    for comp in rel_path.components() {
        match comp {
            std::path::Component::Normal(name) => {
                let name = name.to_string_lossy();
                let lower = name.to_ascii_lowercase();
                if IGNORED_DIRS.contains(&lower.as_str())
                    || lower.ends_with(".anyos-tmp")
                    || lower.ends_with(".anyos-tmp.tmp")
                {
                    return Err("That script path is not allowed.".into());
                }
                parts += 1;
            }
            _ => return Err("That script path is not valid.".into()),
        }
    }
    if parts == 0
        || rel_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| !e.eq_ignore_ascii_case("py"))
            .unwrap_or(true)
    {
        return Err("Only Python (.py) scripts from the shared folder can be run here.".into());
    }
    let full = std::fs::canonicalize(root.join(rel_path))
        .map_err(|_| "That script could not be found in the shared folder.".to_string())?;
    if !full.starts_with(&root_c) || !full.is_file() {
        return Err("That script is outside the shared folder.".into());
    }
    Ok(full)
}

fn run_script_inner(vm_id: &str, rel: &str) -> Result<GpuRunResult, String> {
    if !runtime_ready() {
        return Err("Install the CUDA runtime first, then run scripts on the GPU.".into());
    }
    let full = resolve_script(vm_id, rel)?;
    let parent = full
        .parent()
        .ok_or("The script has no parent folder.")?
        .to_path_buf();
    let mut cmd = qemu::hidden_command(&venv_python());
    cmd.arg(&full)
        .current_dir(&parent)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .env("CUDA_VISIBLE_DEVICES", "0")
        .env("ANYOS_GPU_SCRIPT", full.display().to_string());
    let (ok, output) = run_capture(&mut cmd)?;
    Ok(GpuRunResult { ok, output })
}

#[tauri::command]
pub async fn gpu_run_script(vm_id: String, rel: String) -> Result<GpuRunResult, String> {
    tauri::async_runtime::spawn_blocking(move || run_script_inner(&vm_id, &rel))
        .await
        .map_err(|e| e.to_string())?
}

/// Put a small ready-to-run example in the first machine's shared folder so
/// the GPU page can be tried immediately.
#[tauri::command]
pub fn gpu_add_example() -> Result<Vec<GpuScript>, String> {
    let machines = store::list();
    let Some(rec) = machines
        .iter()
        .find(|r| r.source_kind == "workbench" && !r.builder)
        .or_else(|| machines.iter().find(|r| !r.builder))
        .or_else(|| machines.first())
    else {
        return Err(
            "Create a Linux machine first — the example script lives in its shared folder.".into(),
        );
    };
    let root = rec.share_dir();
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    let demo = root.join("cuda_demo.py");
    if !demo.exists() {
        std::fs::write(&demo, EXAMPLE_SCRIPT).map_err(|e| e.to_string())?;
    }
    Ok(list_scripts_inner())
}

// ---------------------------------------------------------------------------
// "What can this PC run?" - per-app GPU guidance (item 77)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct AppGuidance {
    pub id: String,
    pub name: String,
    pub blurb: String,
    /// great | good | limited | not-recommended
    pub verdict: String,
    pub verdict_label: String,
    pub where_to_run: String,
    pub detail: String,
    pub steps: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct GpuGuidance {
    pub gpu_detected: bool,
    pub gpu_name: Option<String>,
    pub vram_mb: Option<u64>,
    pub cuda_version: Option<String>,
    pub host_cpus: u32,
    pub host_memory_mb: u64,
    pub apps: Vec<AppGuidance>,
}

#[allow(clippy::too_many_arguments)]
fn guidance(
    id: &str,
    name: &str,
    blurb: &str,
    verdict: &str,
    verdict_label: &str,
    where_to_run: &str,
    detail: String,
    steps: &[&str],
) -> AppGuidance {
    AppGuidance {
        id: id.into(),
        name: name.into(),
        blurb: blurb.into(),
        verdict: verdict.into(),
        verdict_label: verdict_label.into(),
        where_to_run: where_to_run.into(),
        detail,
        steps: steps.iter().map(|s| s.to_string()).collect(),
    }
}

/// Per-application advice built from what is really on this PC: whether an
/// NVIDIA GPU was detected, how much VRAM it has, the driver's CUDA version
/// and the host's CPU count. Pure so every branch is unit-tested.
pub fn guidance_for(
    gpu_name: Option<&str>,
    vram_mb: Option<u64>,
    cuda_version: Option<&str>,
    host_cpus: u32,
) -> Vec<AppGuidance> {
    let gpu = gpu_name.unwrap_or("").trim();
    let has_gpu = !gpu.is_empty();
    let gpu_label = if has_gpu {
        gpu.to_string()
    } else {
        "the GPU".to_string()
    };
    let vram_gb = vram_mb.unwrap_or(0) as f64 / 1024.0;
    let cuda = cuda_version.filter(|c| !c.trim().is_empty());
    let mut apps = Vec::new();

    // AI & machine learning
    apps.push(if has_gpu && cuda.is_some() {
        guidance(
            "cuda-ml",
            "AI & machine learning (PyTorch, CuPy)",
            "GPU compute with CUDA",
            "great",
            "Great on Windows",
            "Windows host — GPU & CUDA page",
            format!(
                "{gpu_label} with CUDA {} runs natively on Windows through the managed CUDA Python environment. The GPU cannot be passed into the Linux machine, so run GPU notebooks from the Windows side, or use WSL2 for Linux + CUDA.",
                cuda.unwrap_or("")
            ),
            &[
                "Install the managed CUDA runtime above (one click, about 300 MB).",
                "Run the GPU test to confirm CuPy sees the card.",
                "Put .py scripts in a machine's shared folder and run them here, or use WSL2 for Linux-only tooling.",
            ],
        )
    } else if has_gpu {
        guidance(
            "cuda-ml",
            "AI & machine learning (PyTorch, CuPy)",
            "GPU compute with CUDA",
            "good",
            "GPU found, CUDA missing",
            "Windows host — GPU & CUDA page",
            format!(
                "{gpu_label} is present, but Windows did not report a usable CUDA version. Update the NVIDIA driver so CUDA work can run on the card."
            ),
            &[
                "Install the latest NVIDIA driver for this PC.",
                "Press Rescan above; the CUDA version should appear.",
            ],
        )
    } else {
        guidance(
            "cuda-ml",
            "AI & machine learning (PyTorch, CuPy)",
            "GPU compute with CUDA",
            "limited",
            "CPU only",
            "AnyOS Linux or Windows (CPU)",
            "No NVIDIA GPU was found, so CUDA is unavailable. CPU training and inference still work in AnyOS Linux with enough vCPU and RAM (use High performance mode).".into(),
            &[
                "Use High performance mode in Tune for more cores and memory.",
                "Small models train fine on the CPU; larger ones need a CUDA GPU.",
            ],
        )
    });

    // Blender / 3D
    apps.push(if has_gpu && vram_gb >= 6.0 {
        guidance(
            "blender",
            "Blender (3D modelling & rendering)",
            "Cycles renders, viewport, sculpting",
            "good",
            "Best on Windows",
            "Windows host for GPU rendering; AnyOS Linux for learning",
            format!(
                "{gpu_label} ({vram_gb:.0} GB VRAM) handles Cycles GPU rendering and the Eevee/Workbench viewports on Windows. Inside AnyOS Linux there is no GPU passthrough: renders use the CPU and the viewport is software-rendered on the VNC display."
            ),
            &[
                "Install Blender on Windows for GPU-accelerated rendering.",
                "In AnyOS Linux pick High performance mode (more vCPU and RAM) for CPU renders; Hardware 3D is an opt-in preview in Tune for viewport OpenGL.",
                "Keep .blend files in a shared folder to use them on both sides.",
            ],
        )
    } else if has_gpu {
        guidance(
            "blender",
            "Blender (3D modelling & rendering)",
            "Cycles renders, viewport, sculpting",
            "limited",
            "Small scenes only on GPU",
            "Windows host; AnyOS Linux teaches the basics",
            format!(
                "{gpu_label} has about {vram_gb:.1} GB of VRAM, which is tight for Cycles GPU rendering of real scenes. CPU rendering inside AnyOS Linux works for small models."
            ),
            &[
                "Keep scenes small for GPU renders, or render on the CPU inside Linux.",
                "Use High performance mode in Tune for more CPU cores and RAM.",
            ],
        )
    } else {
        guidance(
            "blender",
            "Blender (3D modelling & rendering)",
            "Cycles renders, viewport, sculpting",
            "limited",
            "CPU rendering only",
            "AnyOS Linux (CPU)",
            "Without a supported GPU Blender renders on the CPU. AnyOS Linux runs Blender from the 3D, CAD & PCB pack; expect slower renders — use High performance mode.".into(),
            &[
                "Install the 3D, CAD & PCB design pack.",
                "Enable High performance mode for more vCPU and memory.",
            ],
        )
    });

    // CAD & PCB
    apps.push(guidance(
        "cad",
        "FreeCAD, KiCad & OpenSCAD (CAD / PCB)",
        "2D schematics, 3D previews, PCB routing",
        if host_cpus >= 4 { "good" } else { "limited" },
        if host_cpus >= 4 {
            "Good in AnyOS Linux"
        } else {
            "Workable — few CPU threads"
        },
        "AnyOS Linux — 3D, CAD & PCB pack",
        format!(
            "These tools lean on the CPU more than the GPU and run well inside AnyOS Linux. 3D previews are software-rendered on the normal display; High performance mode adds CPU cores and turns on guest compositing, and Hardware 3D (preview) can help large 3D previews. This PC has {host_cpus} threads."
        ),
        &[
            "Install the 3D, CAD & PCB design pack (Lite if disk space is tight).",
            "Pick High performance mode in Tune for big assemblies.",
            "Keep projects in ~/projects inside Linux, not in the shared folder.",
        ],
    ));

    // Games
    apps.push(if has_gpu {
        guidance(
            "gaming",
            "3D games & Steam",
            "GPU-accelerated games",
            "not-recommended",
            "Play on Windows",
            "Windows host",
            format!(
                "{gpu_label} is not available inside AnyOS Linux (no GPU passthrough), and software rendering is far too slow for modern 3D games. Play them natively on Windows; light 2D/indie games and retro emulators run fine in Linux."
            ),
            &[
                "Play 3D titles on Windows where the GPU works.",
                "In AnyOS Linux stick to 2D games, retro emulators and lightweight titles.",
            ],
        )
    } else {
        guidance(
            "gaming",
            "3D games & Steam",
            "GPU-accelerated games",
            "not-recommended",
            "Light 2D games only",
            "Windows host for 3D games",
            "There is no GPU acceleration inside AnyOS Linux. Light 2D games, puzzles and emulators are fine; 3D games should run on Windows.".into(),
            &["Use AnyOS Linux for 2D games and retro emulators."],
        )
    });

    // Video
    apps.push(guidance(
        "video",
        "Video editing & encoding (Kdenlive, HandBrake)",
        "Cutting, transcoding, screen recording",
        if host_cpus >= 4 { "good" } else { "limited" },
        if host_cpus >= 4 {
            "Good in AnyOS Linux (CPU)"
        } else {
            "Slow — few CPU threads"
        },
        "AnyOS Linux — Video & streaming pack",
        format!(
            "Editing and encoding run on the CPU inside Linux, and {host_cpus} threads handle 1080p projects well. GPU encoders (NVENC) are only available to Windows apps{}.",
            if has_gpu {
                format!(" on {gpu_label}")
            } else {
                String::new()
            }
        ),
        &[
            "Install the Video & streaming pack (Lite gives you HandBrake).",
            "Use High performance mode for faster exports.",
            "For NVENC exports, run HandBrake on Windows.",
        ],
    ));

    // Everyday work
    apps.push(guidance(
        "everyday",
        "Browsing, office, coding & study",
        "Firefox, LibreOffice, VS Code, terminals",
        "great",
        "Great in AnyOS Linux",
        "AnyOS Linux",
        "These are light on graphics and feel smooth with the software display. Balanced or High performance mode gives browsers, IDEs and compilers plenty of room.".into(),
        &["Open Workbench and start using it right away — nothing else to install."],
    ));

    apps
}

/// "What can this PC run?" — per-app verdicts and steps for the GPU page.
#[tauri::command]
pub fn gpu_app_guidance() -> GpuGuidance {
    let status = current_status();
    let cap = qemu::host_capacity();
    GpuGuidance {
        gpu_detected: status.detected,
        gpu_name: status.name.clone(),
        vram_mb: status.memory_mb,
        cuda_version: status.cuda_version.clone(),
        host_cpus: cap.cpus,
        host_memory_mb: cap.memory_mb,
        apps: guidance_for(
            status.name.as_deref(),
            status.memory_mb,
            status.cuda_version.as_deref(),
            cap.cpus,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nvidia_smi_lines_parse_into_gpu_facts() {
        let gpu =
            parse_nvidia_line("NVIDIA GeForce RTX 4060 Laptop GPU, 8188, 6021, 621.47").unwrap();
        assert!(gpu.detected);
        assert_eq!(
            gpu.name.as_deref(),
            Some("NVIDIA GeForce RTX 4060 Laptop GPU")
        );
        assert_eq!(gpu.memory_mb, Some(8188));
        assert_eq!(gpu.free_mb, Some(6021));
        assert_eq!(gpu.driver_version.as_deref(), Some("621.47"));
        assert!(parse_nvidia_line("").is_none());
        assert!(parse_nvidia_line("not a gpu").is_none());
        assert_eq!(
            parse_cuda_version(
                "| NVIDIA-SMI 621.47   Driver Version: 621.47   CUDA UMD Version: 13.5 |"
            ),
            Some("13.5".into())
        );
        assert_eq!(
            parse_cuda_version(
                "| NVIDIA-SMI 550.54   Driver Version: 550.54   CUDA Version: 12.4 |"
            ),
            Some("12.4".into())
        );
        assert_eq!(parse_cuda_version("nothing here"), None);
    }

    #[test]
    fn cuda_test_script_checks_a_real_computation() {
        assert!(CUDA_TEST_SCRIPT.contains("cupy"));
        assert!(CUDA_TEST_SCRIPT.contains("1_000_000"));
        assert!(CUDA_TEST_SCRIPT.contains("\"ok\""));
        assert!(EXAMPLE_SCRIPT.contains("cp.arange"));
        assert!(CUDA_PACKAGES.contains(&"cupy-cuda12x"));
        assert!(CUDA_PACKAGES.contains(&"nvidia-cuda-nvrtc-cu12"));
        assert!(parse_test_ok("noise\n{\"ok\": true, \"device\": \"RTX\"}\n") == Some(true));
        assert_eq!(parse_test_ok("{\"ok\": false}"), Some(false));
        assert_eq!(parse_test_ok("plain output"), None);
    }

    #[test]
    fn app_guidance_follows_the_hardware_actually_detected() {
        let with_gpu = guidance_for(
            Some("NVIDIA GeForce RTX 4060 Laptop GPU"),
            Some(8 * 1024),
            Some("13.5"),
            32,
        );
        let get = |id: &str| with_gpu.iter().find(|a| a.id == id).unwrap().clone();
        assert_eq!(get("cuda-ml").verdict, "great");
        assert!(get("cuda-ml").detail.contains("RTX 4060"));
        assert!(get("cuda-ml").detail.contains("13.5"));
        assert_eq!(get("blender").verdict, "good");
        assert_eq!(get("cad").verdict, "good");
        assert_eq!(get("gaming").verdict, "not-recommended");
        assert!(get("gaming").where_to_run.contains("Windows"));
        assert_eq!(get("everyday").verdict, "great");
        assert_eq!(with_gpu.len(), 6);

        // Small VRAM card: Blender becomes limited; missing CUDA is flagged.
        let small = guidance_for(Some("GTX 1650"), Some(4 * 1024), None, 4);
        let small_blender = small.iter().find(|a| a.id == "blender").unwrap();
        assert_eq!(small_blender.verdict, "limited");
        let small_ml = small.iter().find(|a| a.id == "cuda-ml").unwrap();
        assert_eq!(small_ml.verdict, "good");
        assert_eq!(small_ml.verdict_label, "GPU found, CUDA missing");

        // No GPU at all: CPU-only guidance, still useful.
        let none = guidance_for(None, None, None, 2);
        let ml = none.iter().find(|a| a.id == "cuda-ml").unwrap();
        assert_eq!(ml.verdict, "limited");
        assert!(ml.where_to_run.contains("CPU"));
        let cad = none.iter().find(|a| a.id == "cad").unwrap();
        assert_eq!(cad.verdict, "limited");
        let blender = none.iter().find(|a| a.id == "blender").unwrap();
        assert!(blender.detail.contains("CPU"));
        let gaming = none.iter().find(|a| a.id == "gaming").unwrap();
        assert_eq!(gaming.verdict_label, "Light 2D games only");
    }
}
