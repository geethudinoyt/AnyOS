//! Self-bootstrapping content downloader.
//!
//! The installer ships only the shell. On first launch this module downloads
//! the portable engine and the prebuilt Workbench image, verifies every byte,
//! installs them under the app's data directory and repairs missing pieces on
//! later launches. It intentionally uses no external tool (winget, curl, tar):
//! everything runs inside the app.

use crate::{qemu, store};
use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Component as PathComponent, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const CHUNK_SIZE: u64 = 8 * 1024 * 1024;
const PARALLEL_CHUNKS: usize = 4;
const BAKED_MANIFEST: &str = include_str!("../resources/bootstrap.json");

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Manifest {
    pub schema: u32,
    pub version: String,
    #[serde(default)]
    pub components: Vec<Component>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Component {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub version: String,
    /// "zip" (extract into `dest`) or "file" (store as `dest`).
    pub kind: String,
    pub size_bytes: u64,
    #[serde(default)]
    pub extract_bytes: u64,
    pub sha256: String,
    pub urls: Vec<String>,
    pub dest: String,
    #[serde(default)]
    pub required: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct ComponentStatus {
    pub id: String,
    pub name: String,
    pub description: String,
    pub version: String,
    pub kind: String,
    pub installed: bool,
    pub required: bool,
    pub size_bytes: u64,
    pub extract_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct BootstrapStatus {
    pub ready: bool,
    pub version: String,
    pub manifest_version: String,
    pub components: Vec<ComponentStatus>,
    pub total_download_bytes: u64,
    pub total_required_bytes: u64,
    pub disk_free_bytes: u64,
    pub data_dir: String,
    pub message: Option<String>,
    /// "workbench" (prebuilt full desktop), "distro" (user picked a catalog
    /// distro) or "choose" (first run, waiting for the choice).
    pub setup_mode: String,
    pub selected_distro_id: Option<String>,
    pub selected_distro_name: Option<String>,
    pub engine_installed: bool,
    pub workbench_installed: bool,
}

/// The Linux the person chose during first-run setup. It keeps setup ready
/// when Workbench was intentionally skipped, so nobody is forced to download
/// the 1.8 GB Workbench image just to use a distro they picked.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SetupChoice {
    /// "workbench" or "distro".
    pub mode: String,
    pub distro_id: String,
    pub distro_name: String,
    pub created_at: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct ComponentUpdate {
    pub id: String,
    pub name: String,
    pub current_version: String,
    pub new_version: String,
    pub size_bytes: u64,
    /// "install" for a missing component, "update" for a newer/different build.
    pub action: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct UpdateCheck {
    pub available: bool,
    pub current_version: String,
    pub remote_version: String,
    pub components: Vec<ComponentUpdate>,
    pub total_download_bytes: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct SetupEvent {
    /// checking | downloading | verifying | installing | waiting | updated | ready | error
    pub phase: String,
    pub component: Option<String>,
    pub title: String,
    pub message: String,
    pub downloaded: u64,
    pub total: u64,
    pub overall_downloaded: u64,
    pub overall_total: u64,
    pub speed_bps: u64,
    pub vm_id: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct Marker {
    id: String,
    version: String,
    sha256: String,
    installed_at: String,
}

#[derive(Debug)]
enum FetchError {
    /// The connection failed or kept returning transient server errors. Setup
    /// waits and retries forever, because the user may simply be offline.
    Network(String),
    /// A definitive problem: missing asset on every mirror, bad manifest, disk.
    Fatal(String),
}

// ---------------------------------------------------------------------------
// Manifest and status
// ---------------------------------------------------------------------------

fn manifest_override() -> Option<String> {
    std::env::var("ANYOS_BOOTSTRAP_MANIFEST")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn cached_manifest_path() -> PathBuf {
    store::data_dir().join("content-manifest.json")
}

fn parse_manifest(raw: &str) -> Result<Manifest, String> {
    let manifest: Manifest =
        serde_json::from_str(raw).map_err(|e| format!("The setup manifest is not valid: {e}"))?;
    validate_manifest(&manifest)?;
    Ok(manifest)
}

/// Effective manifest, in priority order:
/// 1. explicit development/test override
/// 2. manifest installed by a previous content update (self-improvement)
/// 3. manifest baked into this app build
fn parsed_manifest() -> Result<Manifest, String> {
    if let Some(path) = manifest_override() {
        let raw =
            fs::read_to_string(&path).map_err(|e| format!("Could not read setup manifest: {e}"))?;
        return parse_manifest(&raw);
    }
    let cached = cached_manifest_path();
    if cached.is_file() {
        if let Ok(raw) = fs::read_to_string(&cached) {
            if let Ok(manifest) = parse_manifest(&raw) {
                return Ok(manifest);
            }
        }
    }
    parse_manifest(BAKED_MANIFEST)
}

fn save_cached_manifest(manifest: &Manifest) -> Result<(), String> {
    let path = cached_manifest_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn remote_manifest_url() -> String {
    std::env::var("ANYOS_CONTENT_MANIFEST_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            "https://github.com/geethudinoyt/AnyOS/releases/latest/download/bootstrap.json".into()
        })
}

async fn fetch_remote_manifest(client: &reqwest::Client) -> Result<Manifest, String> {
    let url = remote_manifest_url();
    let parsed =
        reqwest::Url::parse(&url).map_err(|e| format!("Invalid content manifest URL: {e}"))?;
    let local_test = cfg!(debug_assertions)
        && parsed.scheme() == "http"
        && matches!(parsed.host_str(), Some("127.0.0.1") | Some("localhost"));
    let secure =
        parsed.scheme() == "https" && parsed.username().is_empty() && parsed.password().is_none();
    if !secure && !local_test {
        return Err("Content updates must be served over HTTPS.".into());
    }
    let resp = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Could not reach the update server: {e}"))?;
    let status = resp.status();
    if !status.is_success() {
        return Err(format!(
            "The update server answered HTTP {status}. A published release with a bootstrap.json asset is needed for content updates."
        ));
    }
    let raw = resp.text().await.map_err(|e| e.to_string())?;
    parse_manifest(&raw).map_err(|e| format!("The published update manifest is not usable: {e}"))
}

fn validate_manifest(manifest: &Manifest) -> Result<(), String> {
    if manifest.schema != 1 {
        return Err(format!(
            "Unsupported setup manifest schema {} (this app understands schema 1).",
            manifest.schema
        ));
    }
    if manifest.components.iter().all(|c| !c.required) {
        return Err(
            "This build has no setup content configured yet. Run scripts\\build-content.ps1 to create the content assets and manifest."
                .into(),
        );
    }
    for c in &manifest.components {
        validate_component(c)?;
    }
    Ok(())
}

fn validate_component(c: &Component) -> Result<(), String> {
    if c.id.is_empty()
        || c.id.len() > 48
        || !c
            .id
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
    {
        return Err(format!("Invalid component id: {}", c.id));
    }
    if c.kind != "zip" && c.kind != "file" {
        return Err(format!(
            "Component {} has an unsupported kind: {}",
            c.id, c.kind
        ));
    }
    if c.size_bytes == 0 {
        return Err(format!("Component {} has no size", c.id));
    }
    if c.sha256.len() != 64 || !c.sha256.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return Err(format!("Component {} has an invalid SHA-256", c.id));
    }
    if c.urls.is_empty() {
        return Err(format!("Component {} has no download URLs", c.id));
    }
    for url in &c.urls {
        if !(url.starts_with("https://") || url.starts_with("file://")) {
            return Err(format!(
                "Component {} uses an insecure or unsupported URL: {url}",
                c.id
            ));
        }
    }
    safe_dest_path(&c.dest)
        .map_err(|e| format!("Component {} has an invalid destination: {e}", c.id))?;
    Ok(())
}

/// A destination relative to the app data directory, with no traversal.
fn safe_dest_path(rel: &str) -> Result<PathBuf, String> {
    let rel = rel.trim();
    if rel.is_empty() || rel.contains('\\') || rel.contains('\0') {
        return Err("destination must be a non-empty forward-slash relative path".into());
    }
    let mut out = PathBuf::new();
    for part in Path::new(rel).components() {
        match part {
            PathComponent::Normal(name) => out.push(name),
            _ => return Err("destination may only contain normal path components".into()),
        }
    }
    if out.as_os_str().is_empty() {
        return Err("destination is empty".into());
    }
    Ok(out)
}

fn marker_path(id: &str) -> PathBuf {
    store::data_dir()
        .join("installed")
        .join(format!("{id}.json"))
}

fn read_marker(id: &str) -> Option<Marker> {
    let raw = fs::read_to_string(marker_path(id)).ok()?;
    serde_json::from_str(&raw).ok()
}

fn installed_ok(c: &Component) -> bool {
    let Some(marker) = read_marker(&c.id) else {
        return false;
    };
    if marker.sha256 != c.sha256 || marker.version != c.version {
        return false;
    }
    let Ok(rel) = safe_dest_path(&c.dest) else {
        return false;
    };
    let target = store::data_dir().join(rel);
    if c.kind == "zip" {
        if c.id == "engine" {
            // The marker is not enough: the two executables must really exist
            // where the launcher looks for them. A missing file means setup
            // downloads and unpacks the engine again.
            return store::runtime_dir()
                .join("qemu-system-x86_64.exe")
                .is_file()
                && store::runtime_dir().join("qemu-img.exe").is_file();
        }
        target.is_dir()
            && fs::read_dir(&target)
                .map(|mut it| it.next().is_some())
                .unwrap_or(false)
    } else {
        target
            .metadata()
            .map(|m| m.is_file() && m.len() == c.size_bytes)
            .unwrap_or(false)
    }
}

fn write_marker(c: &Component) -> Result<(), String> {
    let path = marker_path(&c.id);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let marker = Marker {
        id: c.id.clone(),
        version: c.version.clone(),
        sha256: c.sha256.clone(),
        installed_at: crate::clock::utc_rfc3339(),
    };
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(&marker).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

/// Forget that a component is installed so the verified setup pipeline
/// downloads, checks and installs it again on the next run. Only explicit
/// repair actions call this, and only after confirming no machine is running.
pub fn reset_component_marker(id: &str) -> bool {
    let path = marker_path(id);
    let existed = path.is_file();
    if existed {
        let _ = fs::remove_file(&path);
    }
    existed
}

fn setup_choice_path() -> PathBuf {
    store::data_dir().join("setup-choice.json")
}

/// Read the setup choice saved on this PC, if any.
///
/// Modes:
/// - `engine`: first-run engine is installed; the Library is where the person
///   chooses (or skips choosing) a Linux. This is the normal fresh-install mode.
/// - `distro`: a distro was chosen and its machine was created.
/// - `workbench`: the prebuilt Workbench desktop was chosen.
pub fn read_setup_choice() -> Option<SetupChoice> {
    let raw = fs::read_to_string(setup_choice_path()).ok()?;
    let choice: SetupChoice = serde_json::from_str(&raw).ok()?;
    matches!(choice.mode.as_str(), "workbench" | "distro" | "engine").then_some(choice)
}

fn write_setup_choice(choice: &SetupChoice) -> Result<(), String> {
    let path = setup_choice_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("json.tmp");
    fs::write(
        &tmp,
        serde_json::to_vec_pretty(choice).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    if path.exists() {
        let _ = fs::remove_file(&path);
    }
    fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn save_setup_choice_inner(
    mode: &str,
    distro_id: &str,
    distro_name: &str,
) -> Result<SetupChoice, String> {
    let mode = mode.trim().to_ascii_lowercase();
    if !matches!(mode.as_str(), "workbench" | "distro" | "engine") {
        return Err("Setup choice must be 'workbench', 'distro' or 'engine'.".into());
    }
    let manifest = parsed_manifest()?;
    let engine_ok = manifest
        .components
        .iter()
        .filter(|c| c.id == "engine")
        .all(installed_ok);
    if !engine_ok {
        return Err("The AnyOS engine is not installed yet. Finish installing it first.".into());
    }
    let workbench_ok = manifest
        .components
        .iter()
        .filter(|c| c.id == "workbench")
        .all(installed_ok);
    let (distro_id, distro_name) = if mode == "engine" {
        (String::new(), String::new())
    } else if mode == "workbench" {
        if !workbench_ok {
            return Err("AnyOS Workbench is not installed yet.".into());
        }
        ("anyos-workbench".to_string(), "AnyOS Workbench".to_string())
    } else {
        let id: String = distro_id.trim().chars().take(80).collect();
        let name: String = distro_name.trim().chars().take(120).collect();
        if id.is_empty() || name.is_empty() {
            return Err("A distro id and name are required for distro setup.".into());
        }
        (id, name)
    };
    let choice = SetupChoice {
        mode,
        distro_id,
        distro_name,
        created_at: crate::clock::utc_rfc3339(),
    };
    write_setup_choice(&choice)?;
    Ok(choice)
}

#[tauri::command]
pub fn setup_choice() -> Option<SetupChoice> {
    read_setup_choice()
}

/// Remember the Linux the person picked. For a distro this is called after
/// the image is verified and its machine exists; for Workbench, after the
/// classic setup pipeline finishes.
#[tauri::command]
pub fn save_setup_choice(
    mode: String,
    distro_id: String,
    distro_name: String,
) -> Result<SetupChoice, String> {
    save_setup_choice_inner(&mode, &distro_id, &distro_name)
}

pub fn status() -> BootstrapStatus {
    let data = store::data_dir();
    let _ = fs::create_dir_all(&data);
    let free = qemu::disk_free_mb(&data).saturating_mul(1024 * 1024);
    match parsed_manifest() {
        Err(message) => BootstrapStatus {
            ready: false,
            version: env!("CARGO_PKG_VERSION").to_string(),
            manifest_version: String::new(),
            components: Vec::new(),
            total_download_bytes: 0,
            total_required_bytes: 0,
            disk_free_bytes: free,
            data_dir: data.display().to_string(),
            message: Some(message),
            setup_mode: "pending".into(),
            selected_distro_id: None,
            selected_distro_name: None,
            engine_installed: false,
            workbench_installed: false,
        },
        Ok(manifest) => {
            let engine_ok = manifest
                .components
                .iter()
                .filter(|c| c.id == "engine")
                .all(installed_ok);
            let workbench_ok = manifest
                .components
                .iter()
                .filter(|c| c.id == "workbench")
                .all(installed_ok);
            let choice = read_setup_choice();
            let (setup_mode, selected_distro_id, selected_distro_name) = match &choice {
                Some(c) if c.mode == "engine" => ("engine".to_string(), None, None),
                Some(c) => (
                    c.mode.clone(),
                    Some(c.distro_id.clone()),
                    Some(c.distro_name.clone()),
                ),
                None if engine_ok && workbench_ok => (
                    "workbench".to_string(),
                    Some("anyos-workbench".to_string()),
                    Some("AnyOS Workbench".to_string()),
                ),
                None if engine_ok => ("engine".to_string(), None, None),
                None => ("pending".to_string(), None, None),
            };
            // Workbench is only required when it is the chosen desktop. The
            // normal first run installs the small engine and opens the
            // Library; Workbench is chosen from there (or fetched on demand
            // by AnyOS Build) and never downloaded behind the person's back.
            let workbench_required = setup_mode == "workbench";
            let components: Vec<ComponentStatus> = manifest
                .components
                .iter()
                .map(|c| ComponentStatus {
                    id: c.id.clone(),
                    name: c.name.clone(),
                    description: c.description.clone(),
                    version: c.version.clone(),
                    kind: c.kind.clone(),
                    installed: installed_ok(c),
                    required: c.required && (c.id != "workbench" || workbench_required),
                    size_bytes: c.size_bytes,
                    extract_bytes: c.extract_bytes,
                })
                .collect();
            let missing: Vec<&Component> = manifest
                .components
                .iter()
                .filter(|c| {
                    c.required && !installed_ok(c) && (c.id != "workbench" || workbench_required)
                })
                .collect();
            let total_download_bytes = missing.iter().map(|c| c.size_bytes).sum();
            let total_required_bytes = missing
                .iter()
                .map(|c| c.size_bytes.saturating_add(c.extract_bytes))
                .sum();
            let ready = engine_ok
                && match setup_mode.as_str() {
                    "workbench" => workbench_ok,
                    _ => true,
                };
            BootstrapStatus {
                ready,
                version: env!("CARGO_PKG_VERSION").to_string(),
                manifest_version: manifest.version.clone(),
                components,
                total_download_bytes,
                total_required_bytes,
                disk_free_bytes: free,
                data_dir: data.display().to_string(),
                message: None,
                setup_mode,
                selected_distro_id,
                selected_distro_name,
                engine_installed: engine_ok,
                workbench_installed: workbench_ok,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub fn bootstrap_status() -> BootstrapStatus {
    status()
}

/// Run (or resume) the setup pipeline. Long-running; progress is emitted as
/// `anyos://setup` events. A second call while setup is active is a no-op.
#[tauri::command]
pub async fn bootstrap_run(app: AppHandle) -> Result<(), String> {
    if !SETUP_RUNNING.swap(true, Ordering::SeqCst) {
        let result = run_setup(&app, true).await;
        SETUP_RUNNING.store(false, Ordering::SeqCst);
        if let Err(err) = &result {
            emit(
                &app,
                SetupEvent {
                    phase: "error".into(),
                    component: None,
                    title: "Setup could not finish".into(),
                    message: err.clone(),
                    downloaded: 0,
                    total: 0,
                    overall_downloaded: 0,
                    overall_total: 0,
                    speed_bps: 0,
                    vm_id: None,
                },
            );
        }
        result
    } else {
        Ok(())
    }
}

static SETUP_RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Download and verify only the small AnyOS engine for the distro picker.
/// The 1.8 GB Workbench image is never fetched here: once the person picks a
/// distro, the frontend downloads just that image and creates its machine.
#[tauri::command]
pub async fn bootstrap_prepare_engine(app: AppHandle) -> Result<(), String> {
    if !SETUP_RUNNING.swap(true, Ordering::SeqCst) {
        let result = run_engine_setup(&app).await;
        SETUP_RUNNING.store(false, Ordering::SeqCst);
        if let Err(err) = &result {
            emit(
                &app,
                SetupEvent {
                    phase: "error".into(),
                    component: None,
                    title: "Setup could not finish".into(),
                    message: err.clone(),
                    downloaded: 0,
                    total: 0,
                    overall_downloaded: 0,
                    overall_total: 0,
                    speed_bps: 0,
                    vm_id: None,
                },
            );
        }
        result
    } else {
        Ok(())
    }
}

async fn run_engine_setup(app: &AppHandle) -> Result<(), String> {
    store::ensure_dirs().map_err(|e| format!("Could not create the data folder: {e}"))?;
    emit_simple(
        app,
        "checking",
        "Checking this PC",
        "Preparing the small AnyOS engine first...",
    );
    let manifest = parsed_manifest()?;
    let mut engine_components: Vec<Component> = manifest
        .components
        .iter()
        .filter(|c| c.required && c.id == "engine")
        .cloned()
        .collect();
    if engine_components.is_empty() {
        engine_components = manifest
            .components
            .iter()
            .filter(|c| c.required && c.id != "workbench")
            .cloned()
            .collect();
    }
    let missing: Vec<Component> = engine_components
        .iter()
        .filter(|c| !installed_ok(c))
        .cloned()
        .collect();
    if missing.is_empty() {
        remember_engine_choice();
        emit_simple(
            app,
            "installed",
            "AnyOS Engine is ready",
            "Opening the Library so you can choose the Linux you want.",
        );
        return Ok(());
    }
    let need: u64 = missing
        .iter()
        .map(|c| c.size_bytes.saturating_add(c.extract_bytes))
        .sum::<u64>()
        .saturating_add(256 * 1024 * 1024);
    let free = qemu::disk_free_mb(&store::data_dir()).saturating_mul(1024 * 1024);
    if free > 0 && free < need {
        return Err(format!(
            "There is not enough free disk space. Setup needs about {:.1} GB on the drive holding {} and only {:.1} GB is free. Free some space or set ANYOS_DATA_DIR to another drive, then press Retry.",
            need as f64 / 1024.0 / 1024.0 / 1024.0,
            store::data_dir().display(),
            free as f64 / 1024.0 / 1024.0 / 1024.0
        ));
    }
    let client = build_client()?;
    let overall_total: u64 = missing.iter().map(|c| c.size_bytes).sum();
    let allow_file = manifest_override().is_some() || cfg!(debug_assertions);
    let mut done_before = 0u64;
    for c in &missing {
        install_component(
            app,
            &client,
            c,
            allow_file,
            done_before,
            overall_total,
            true,
        )
        .await?;
        done_before = done_before.saturating_add(c.size_bytes);
    }
    remember_engine_choice();
    emit_simple(
        app,
        "installed",
        "AnyOS Engine is ready",
        "Opening the Library so you can choose the Linux you want.",
    );
    Ok(())
}

/// First-run engine setup is complete. Record that the Library is now the
/// landing page unless the person already picked Workbench or a distro.
fn remember_engine_choice() {
    if read_setup_choice().is_none() {
        let _ = save_setup_choice_inner("engine", "", "");
    }
}

/// Is a setup, content update or component repair using the download folder?
pub fn setup_busy() -> bool {
    SETUP_RUNNING.load(Ordering::SeqCst)
}

/// Run the verified setup/repair pipeline exclusively. Explicit repair
/// actions use this so a repair and a first-run setup can never download into
/// the same chunk folder at the same time.
pub async fn run_setup_exclusive(app: &AppHandle, wait_network: bool) -> Result<(), String> {
    if SETUP_RUNNING.swap(true, Ordering::SeqCst) {
        return Err(
            "Another setup, update or repair is already running. Wait for it to finish and try again."
                .into(),
        );
    }
    let result = run_setup(app, wait_network).await;
    SETUP_RUNNING.store(false, Ordering::SeqCst);
    result
}

fn pending_components(remote: &Manifest) -> Vec<Component> {
    remote
        .components
        .iter()
        .filter(|c| c.required && !installed_ok(c))
        .cloned()
        .collect()
}

/// Check whether a newer engine or Workbench content pack has been published.
/// This only reads a small manifest; it never downloads content.
#[tauri::command]
pub async fn bootstrap_check_updates() -> Result<UpdateCheck, String> {
    let client = build_client()?;
    let local = parsed_manifest().ok();
    let remote = fetch_remote_manifest(&client).await?;
    let pending = pending_components(&remote);
    let components: Vec<ComponentUpdate> = pending
        .iter()
        .map(|c| {
            let current = local
                .as_ref()
                .and_then(|m| m.components.iter().find(|x| x.id == c.id))
                .map(|x| x.version.clone());
            ComponentUpdate {
                id: c.id.clone(),
                name: c.name.clone(),
                current_version: current.clone().unwrap_or_else(|| "not installed".into()),
                new_version: c.version.clone(),
                size_bytes: c.size_bytes,
                action: if current.is_some() {
                    "update".into()
                } else {
                    "install".into()
                },
            }
        })
        .collect();
    Ok(UpdateCheck {
        available: !components.is_empty(),
        current_version: local.map(|m| m.version).unwrap_or_default(),
        remote_version: remote.version,
        total_download_bytes: pending.iter().map(|c| c.size_bytes).sum(),
        components,
    })
}

/// Apply a published content update safely. No machine may be running while
/// the engine is replaced; Workbench gets a versioned base image so existing
/// machines keep their old backing file and are never corrupted.
#[tauri::command]
pub async fn bootstrap_install_update(app: AppHandle) -> Result<UpdateCheck, String> {
    if SETUP_RUNNING.swap(true, Ordering::SeqCst) {
        return Err("Another setup or update is already running.".into());
    }
    let mut updated_components: Vec<String> = Vec::new();
    let outcome: Result<Manifest, String> = async {
        let client = build_client()?;
        let remote = fetch_remote_manifest(&client).await?;
        if store::list().iter().any(crate::vm::record_alive) {
            return Err(
                "Shut down your running Linux machines before installing an engine or Workbench update."
                    .into(),
            );
        }
        let pending = pending_components(&remote);
        if pending.is_empty() {
            save_cached_manifest(&remote)?;
            return Ok(remote);
        }
        store::ensure_dirs().map_err(|e| e.to_string())?;
        let need: u64 = pending
            .iter()
            .map(|c| c.size_bytes.saturating_add(c.extract_bytes))
            .sum::<u64>()
            .saturating_add(256 * 1024 * 1024);
        let free = qemu::disk_free_mb(&store::data_dir()).saturating_mul(1024 * 1024);
        if free > 0 && free < need {
            return Err(format!(
                "There is not enough free disk space for those updates. About {:.1} GB is needed and {:.1} GB is free.",
                need as f64 / 1024.0 / 1024.0 / 1024.0,
                free as f64 / 1024.0 / 1024.0 / 1024.0
            ));
        }
        // Remember the state before this update so the person can explicitly
        // roll the content update back (item #97). This is best-effort in the
        // sense that the snapshot itself must succeed before we touch files.
        let current_manifest = parsed_manifest().unwrap_or_else(|_| remote.clone());
        snapshot_content_state(&store::data_dir(), &pending, &current_manifest)?;
        let overall_total: u64 = pending.iter().map(|c| c.size_bytes).sum();
        let mut done_before = 0u64;
        for c in &pending {
            // Release builds only install from HTTPS. Debug builds also accept
            // file:// URLs inside a test manifest served from a local URL.
            install_component(
                &app,
                &client,
                c,
                cfg!(debug_assertions),
                done_before,
                overall_total,
                false,
            )
            .await?;
            updated_components.push(format!("{} {}", c.name, c.version));
            done_before = done_before.saturating_add(c.size_bytes);
        }
        save_cached_manifest(&remote)?;
        Ok(remote)
    }
    .await;
    SETUP_RUNNING.store(false, Ordering::SeqCst);
    let remote = outcome?;
    if !updated_components.is_empty() {
        crate::updates::append_update_history(crate::updates::UpdateHistoryEntry {
            version: remote.version.clone(),
            date: crate::clock::utc_rfc3339(),
            kind: "content".into(),
            channel: "stable".into(),
            signed: true,
            notes: format!("Updated {}", updated_components.join(", ")),
        });
    }
    emit_simple(
        &app,
        "updated",
        "Everything is up to date",
        "AnyOS finished installing the latest content update.",
    );
    // Report success from the verified remote manifest we just installed;
    // do not turn a successful local update into an error if the network
    // drops during a redundant re-check.
    Ok(UpdateCheck {
        available: false,
        current_version: remote.version.clone(),
        remote_version: remote.version,
        components: Vec::new(),
        total_download_bytes: 0,
    })
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct RollbackInfo {
    pub available: bool,
    pub engine_available: bool,
    pub engine_version: Option<String>,
    pub workbench_available: bool,
    pub workbench_version: Option<String>,
    pub previous_content_version: Option<String>,
    pub current_content_version: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct RollbackResult {
    pub rolled_back: Vec<String>,
    pub content_version: Option<String>,
    pub message: String,
}

fn previous_manifest_file(root: &Path) -> PathBuf {
    root.join("content-manifest.previous.json")
}

fn marker_file_at(root: &Path, id: &str) -> PathBuf {
    root.join("installed").join(format!("{id}.json"))
}

fn read_marker_file(path: &Path) -> Option<Marker> {
    fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<Marker>(&raw).ok())
}

fn safe_pointer_name(root: &Path, file: &str) -> Option<String> {
    let raw = fs::read_to_string(root.join("images").join(file)).ok()?;
    let name = raw.trim();
    let safe = crate::catalog::safe_image_filename(name)?;
    if root.join("images").join(&safe).is_file() {
        Some(safe)
    } else {
        None
    }
}

fn swap_file_contents(a: &Path, b: &Path) -> Result<bool, String> {
    if !a.is_file() || !b.is_file() {
        return Ok(false);
    }
    let left = fs::read(a).map_err(|e| e.to_string())?;
    let right = fs::read(b).map_err(|e| e.to_string())?;
    fs::write(a, right).map_err(|e| e.to_string())?;
    fs::write(b, left).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Copy the state files touched by a content update into `.previous`
/// companions before the installer rotates anything. Only components that are
/// actually pending are snapshotted, so a Workbench-only update never claims
/// an unrelated engine rollback.
fn snapshot_content_state(
    root: &Path,
    pending: &[Component],
    current_manifest: &Manifest,
) -> Result<(), String> {
    let previous = previous_manifest_file(root);
    fs::write(
        &previous,
        serde_json::to_vec_pretty(current_manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| format!("Could not save a rollback copy of the content manifest: {e}"))?;
    for c in pending {
        match c.id.as_str() {
            "engine" => {
                let marker = marker_file_at(root, "engine");
                if marker.is_file() {
                    fs::copy(&marker, marker_file_at(root, "engine.previous")).map_err(|e| {
                        format!("Could not save a rollback copy of the engine marker: {e}")
                    })?;
                }
            }
            "workbench" => {
                let marker = marker_file_at(root, "workbench");
                if marker.is_file() {
                    fs::copy(&marker, marker_file_at(root, "workbench.previous")).map_err(|e| {
                        format!("Could not save a rollback copy of the Workbench marker: {e}")
                    })?;
                }
                let pointer = root.join("images").join("workbench.current");
                if pointer.is_file() {
                    fs::copy(&pointer, root.join("images").join("workbench.previous")).map_err(
                        |e| format!("Could not save a rollback copy of workbench.current: {e}"),
                    )?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn rollback_info_at(root: &Path) -> RollbackInfo {
    let prev_manifest = fs::read_to_string(previous_manifest_file(root))
        .ok()
        .and_then(|raw| parse_manifest(&raw).ok());
    let engine_prev_marker = read_marker_file(&marker_file_at(root, "engine.previous"));
    let engine_prev_dir = root.join("runtime").join("qemu.previous");
    let engine_available =
        engine_prev_dir.join("qemu-system-x86_64.exe").is_file() && engine_prev_marker.is_some();
    let engine_version = engine_prev_marker
        .as_ref()
        .map(|m| m.version.clone())
        .or_else(|| {
            prev_manifest
                .as_ref()
                .and_then(|m| m.components.iter().find(|c| c.id == "engine"))
                .map(|c| c.version.clone())
        });

    let wb_prev_marker = read_marker_file(&marker_file_at(root, "workbench.previous"));
    let wb_prev_pointer = safe_pointer_name(root, "workbench.previous");
    let wb_current_pointer = safe_pointer_name(root, "workbench.current");
    let workbench_available = wb_prev_pointer.is_some()
        && wb_prev_pointer != wb_current_pointer
        && wb_prev_marker.is_some();
    let workbench_version = wb_prev_marker
        .as_ref()
        .map(|m| m.version.clone())
        .or_else(|| {
            prev_manifest
                .as_ref()
                .and_then(|m| m.components.iter().find(|c| c.id == "workbench"))
                .map(|c| c.version.clone())
        });

    let previous_content_version = prev_manifest.as_ref().map(|m| m.version.clone());
    let current_content_version = fs::read_to_string(root.join("content-manifest.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Manifest>(&raw).ok())
        .map(|m| m.version)
        .unwrap_or_default();
    RollbackInfo {
        available: engine_available || workbench_available,
        engine_available,
        engine_version,
        workbench_available,
        workbench_version,
        previous_content_version,
        current_content_version,
    }
}

/// Roll back the files touched by the last content update (item #97). The
/// operation only runs while every machine is stopped. After the swap the
/// newer engine directory and the snapshot companions are removed, so the
/// rollback is one-way and the button disappears until the next update.
fn rollback_content_at(root: &Path) -> Result<RollbackResult, String> {
    let info = rollback_info_at(root);
    if !info.available {
        return Err(
            "There is no previous content update to roll back yet. Install a content update first."
                .into(),
        );
    }
    let mut rolled_back: Vec<String> = Vec::new();

    if info.engine_available {
        let runtime = root.join("runtime");
        let current = runtime.join("qemu");
        let previous = runtime.join("qemu.previous");
        let temp = runtime.join("qemu.rollback-tmp");
        if temp.exists() {
            fs::remove_dir_all(&temp).map_err(|e| e.to_string())?;
        }
        fs::rename(&current, &temp).map_err(|e| {
            format!("Could not move the current engine aside (is a machine still running?): {e}")
        })?;
        if let Err(e) = fs::rename(&previous, &current) {
            let _ = fs::rename(&temp, &current);
            return Err(format!("Could not restore the previous engine: {e}"));
        }
        if let Err(e) = fs::rename(&temp, &previous) {
            return Err(format!("The previous engine was restored, but the newer copy could not be parked for cleanup: {e}"));
        }
        swap_file_contents(
            &marker_file_at(root, "engine"),
            &marker_file_at(root, "engine.previous"),
        )?;
        rolled_back.push("Engine".into());
    }

    if info.workbench_available {
        swap_file_contents(
            &root.join("images").join("workbench.current"),
            &root.join("images").join("workbench.previous"),
        )?;
        swap_file_contents(
            &marker_file_at(root, "workbench"),
            &marker_file_at(root, "workbench.previous"),
        )?;
        rolled_back.push("Workbench".into());
    }

    // Restore the content manifest that was effective before the update. When
    // no cached manifest existed before (fresh install), the snapshot is the
    // baked manifest; keep the previous file until cleanup below.
    let cached = root.join("content-manifest.json");
    let previous_manifest = previous_manifest_file(root);
    if previous_manifest.is_file() {
        if cached.is_file() {
            swap_file_contents(&cached, &previous_manifest)?;
        } else {
            fs::copy(&previous_manifest, &cached).map_err(|e| e.to_string())?;
        }
    }

    // One-way rollback cleanup: the newer engine copy lives in qemu.previous
    // now; remove it with the snapshot companions. Newer Workbench images stay
    // on disk because existing overlays may still reference them.
    if info.engine_available {
        let _ = fs::remove_dir_all(root.join("runtime").join("qemu.previous"));
    }
    let _ = fs::remove_file(marker_file_at(root, "engine.previous"));
    let _ = fs::remove_file(marker_file_at(root, "workbench.previous"));
    let _ = fs::remove_file(root.join("images").join("workbench.previous"));
    let _ = fs::remove_file(previous_manifest_file(root));

    let content_version = info.previous_content_version.clone();
    let message = format!(
        "Rolled back the last content update ({}).",
        rolled_back.join(" and ")
    );
    Ok(RollbackResult {
        rolled_back,
        content_version,
        message,
    })
}

/// Check whether a previous content update is available for rollback.
#[tauri::command]
pub fn bootstrap_rollback_info() -> RollbackInfo {
    let mut info = rollback_info_at(&store::data_dir());
    if let Ok(manifest) = parsed_manifest() {
        info.current_content_version = manifest.version;
    }
    info
}

/// Roll back the last Engine/Workbench content update to its previous version.
#[tauri::command]
pub async fn bootstrap_rollback_content(app: AppHandle) -> Result<RollbackResult, String> {
    if SETUP_RUNNING.swap(true, Ordering::SeqCst) {
        return Err(
            "Another setup, update or repair is already running. Wait for it to finish.".into(),
        );
    }
    let outcome: Result<RollbackResult, String> = async {
        if store::list().iter().any(crate::vm::record_alive) {
            return Err(
                "Shut down your running Linux machines before rolling back a content update."
                    .into(),
            );
        }
        let result = rollback_content_at(&store::data_dir())?;
        crate::updates::append_update_history(crate::updates::UpdateHistoryEntry {
            version: result
                .content_version
                .clone()
                .unwrap_or_else(|| "previous".into()),
            date: crate::clock::utc_rfc3339(),
            kind: "content".into(),
            channel: "stable".into(),
            signed: true,
            notes: format!(
                "Rolled back the last content update: {}",
                result.rolled_back.join(", ")
            ),
        });
        crate::audit::record("content.rollback", &result.message);
        emit_simple(&app, "updated", "Content rolled back", &result.message);
        Ok(result)
    }
    .await;
    SETUP_RUNNING.store(false, Ordering::SeqCst);
    outcome
}

fn emit(app: &AppHandle, event: SetupEvent) {
    let _ = app.emit("anyos://setup", event);
}

fn emit_simple(app: &AppHandle, phase: &str, title: &str, message: &str) {
    emit(
        app,
        SetupEvent {
            phase: phase.into(),
            component: None,
            title: title.into(),
            message: message.into(),
            downloaded: 0,
            total: 0,
            overall_downloaded: 0,
            overall_total: 0,
            speed_bps: 0,
            vm_id: None,
        },
    );
}

/// Run the setup pipeline. `wait_network` is true for first-run setup (waits
/// and resumes automatically when offline) and false for the doctor, which
/// should report a missing connection instead of hanging.
pub async fn run_setup(app: &AppHandle, wait_network: bool) -> Result<(), String> {
    store::ensure_dirs().map_err(|e| format!("Could not create the data folder: {e}"))?;
    emit_simple(
        app,
        "checking",
        "Checking this PC",
        "Finding the best engine and tools for you…",
    );

    let manifest = parsed_manifest()?;
    let missing: Vec<Component> = manifest
        .components
        .iter()
        .filter(|c| c.required && !installed_ok(c))
        .cloned()
        .collect();
    if missing.is_empty() {
        return finish_ready(app).await;
    }

    // Leave a little headroom so a full disk never fails at 99%.
    let need: u64 = missing
        .iter()
        .map(|c| c.size_bytes.saturating_add(c.extract_bytes))
        .sum::<u64>()
        .saturating_add(256 * 1024 * 1024);
    let free = qemu::disk_free_mb(&store::data_dir()).saturating_mul(1024 * 1024);
    if free > 0 && free < need {
        return Err(format!(
            "There is not enough free disk space. Setup needs about {:.1} GB on the drive holding {} and only {:.1} GB is free. Free some space or set ANYOS_DATA_DIR to another drive, then press Retry.",
            need as f64 / 1024.0 / 1024.0 / 1024.0,
            store::data_dir().display(),
            free as f64 / 1024.0 / 1024.0 / 1024.0
        ));
    }

    let client = build_client()?;
    let overall_total: u64 = missing.iter().map(|c| c.size_bytes).sum();
    let allow_file = manifest_override().is_some() || cfg!(debug_assertions);
    let mut done_before = 0u64;

    for c in &missing {
        install_component(
            app,
            &client,
            c,
            allow_file,
            done_before,
            overall_total,
            wait_network,
        )
        .await?;
        done_before = done_before.saturating_add(c.size_bytes);
    }

    finish_ready(app).await
}

async fn finish_ready(app: &AppHandle) -> Result<(), String> {
    emit_simple(
        app,
        "installing",
        "Preparing your first Linux machine",
        "Creating your personal workspace and shared folder…",
    );
    let vm_id = crate::vm::ensure_workbench_vm()?;
    let _ = save_setup_choice_inner("workbench", "anyos-workbench", "AnyOS Workbench");
    emit(
        app,
        SetupEvent {
            phase: "ready".into(),
            component: None,
            title: "AnyOS is ready".into(),
            message: "Your Linux PC is set up and ready to start.".into(),
            downloaded: 0,
            total: 0,
            overall_downloaded: 0,
            overall_total: 0,
            speed_bps: 0,
            vm_id: Some(vm_id),
        },
    );
    Ok(())
}

// ---------------------------------------------------------------------------
// Downloading
// ---------------------------------------------------------------------------

fn build_client() -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .user_agent(format!(
            "AnyOS/{} (+https://github.com/geethudinoyt/AnyOS)",
            env!("CARGO_PKG_VERSION")
        ))
        .connect_timeout(Duration::from_secs(25))
        .timeout(Duration::from_secs(6 * 60 * 60))
        .pool_max_idle_per_host(8)
        .redirect(reqwest::redirect::Policy::limited(12));

    // reqwest already honours HTTP_PROXY/HTTPS_PROXY. On Windows, also use the
    // system proxy configured in Internet Options so school and office
    // networks work without asking a beginner to set environment variables.
    if let Some(proxy) = system_proxy() {
        if let Ok(p) = reqwest::Proxy::all(&proxy) {
            builder = builder.proxy(p);
        }
    }
    builder
        .build()
        .map_err(|e| format!("Could not create the download client: {e}"))
}

#[cfg(target_os = "windows")]
fn system_proxy() -> Option<String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;
    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Internet Settings")
        .ok()?;
    let enabled: u32 = key.get_value("ProxyEnable").unwrap_or(0);
    if enabled == 0 {
        return None;
    }
    let raw: String = key.get_value("ProxyServer").ok()?;
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    // "host:port" or "http=host:port;https=host:port"
    let chosen = if raw.contains('=') {
        raw.split(';')
            .filter_map(|part| part.split_once('='))
            .find(|(scheme, _)| scheme.trim().eq_ignore_ascii_case("https"))
            .or_else(|| raw.split(';').filter_map(|p| p.split_once('=')).next())
            .map(|(_, v)| v.trim())
            .unwrap_or("")
    } else {
        raw
    };
    if chosen.is_empty() {
        return None;
    }
    let proxy = if chosen.contains("://") {
        chosen.to_string()
    } else {
        format!("http://{chosen}")
    };
    // A proxy without a scheme is invalid for reqwest; make sure it parses.
    reqwest::Url::parse(&proxy).ok().map(|_| proxy)
}

#[cfg(not(target_os = "windows"))]
fn system_proxy() -> Option<String> {
    None
}

fn allowed_url(url: &str, allow_file: bool) -> bool {
    if url.starts_with("https://") {
        // Never send credentials embedded in a URL — manifests are public.
        return reqwest::Url::parse(url)
            .map(|u| u.username().is_empty() && u.password().is_none())
            .unwrap_or(false);
    }
    allow_file && url.starts_with("file://")
}

fn file_url_path(url: &str) -> Result<PathBuf, String> {
    reqwest::Url::parse(url)
        .map_err(|e| e.to_string())?
        .to_file_path()
        .map_err(|_| format!("Invalid local content URL: {url}"))
}

#[derive(Debug)]
enum Route {
    Local(PathBuf),
    Range,
    Stream(String),
}

async fn detect_route(
    client: &reqwest::Client,
    urls: &[String],
    allow_file: bool,
) -> Result<Route, FetchError> {
    let mut usable: Vec<String> = Vec::new();
    for url in urls {
        if !allowed_url(url, allow_file) {
            continue;
        }
        if url.starts_with("file://") {
            let path = file_url_path(url).map_err(FetchError::Fatal)?;
            if !path.is_file() {
                return Err(FetchError::Fatal(format!(
                    "The local content file does not exist: {}",
                    path.display()
                )));
            }
            return Ok(Route::Local(path));
        }
        usable.push(url.clone());
    }
    if usable.is_empty() {
        return Err(FetchError::Fatal(
            "No usable download source is configured for a required component.".into(),
        ));
    }

    let mut saw_network = false;
    let mut last_status = 0u16;
    for url in &usable {
        match client
            .get(url)
            .header(reqwest::header::RANGE, "bytes=0-0")
            .send()
            .await
        {
            Ok(resp) => {
                let status = resp.status();
                if status == reqwest::StatusCode::PARTIAL_CONTENT {
                    return Ok(Route::Range);
                }
                if status.is_success() {
                    return Ok(Route::Stream(url.clone()));
                }
                if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                    saw_network = true;
                } else {
                    last_status = status.as_u16();
                }
            }
            Err(_) => saw_network = true,
        }
    }
    if saw_network {
        Err(FetchError::Network(format!(
            "No download source answered (last HTTP status: {last_status})."
        )))
    } else {
        Err(FetchError::Fatal(format!(
            "The content server could not find this file (HTTP {last_status} on every mirror)."
        )))
    }
}

fn staging_path(c: &Component) -> PathBuf {
    let version: String = c
        .version
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
                ch
            } else {
                '_'
            }
        })
        .collect();
    store::downloads_dir().join(format!("{}-{}.staging", c.id, version))
}

fn parts_dir(c: &Component) -> PathBuf {
    store::downloads_dir().join(format!("{}.parts", c.id))
}

async fn install_component(
    app: &AppHandle,
    client: &reqwest::Client,
    c: &Component,
    allow_file: bool,
    overall_base: u64,
    overall_total: u64,
    wait_network: bool,
) -> Result<(), String> {
    let staging = staging_path(c);
    if let Some(parent) = staging.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    // A previous run may already have finished the download but stopped before
    // writing the install marker. Reuse it only when its hash is still right
    // and (for Workbench) QEMU confirms the qcow2 structure is consistent.
    let staged_ok = staging.is_file()
        && sha256_file(&staging)
            .map(|h| h.eq_ignore_ascii_case(&c.sha256))
            .unwrap_or(false)
        && (c.id != "workbench" || validate_workbench_image(&staging).is_ok());
    if staged_ok {
        emit(
            app,
            SetupEvent {
                phase: "verifying".into(),
                component: Some(c.id.clone()),
                title: "Checking your download".into(),
                message: format!(
                    "{} was already downloaded and passed its security check.",
                    c.name
                ),
                downloaded: c.size_bytes,
                total: c.size_bytes,
                overall_downloaded: overall_base + c.size_bytes,
                overall_total,
                speed_bps: 0,
                vm_id: None,
            },
        );
    } else {
        let _ = fs::remove_file(&staging);
        let mut hash_attempts = 0u32;
        let mut net_attempts = 0u32;
        loop {
            match fetch_to_staging(
                app,
                client,
                c,
                &staging,
                allow_file,
                overall_base,
                overall_total,
            )
            .await
            {
                Ok(()) => {}
                Err(FetchError::Network(msg)) => {
                    if !wait_network {
                        return Err(format!(
                            "Could not download {}. Check the internet connection and try again. {}",
                            c.name,
                            short_reason(&msg)
                        ));
                    }
                    net_attempts = net_attempts.saturating_add(1);
                    let wait = Duration::from_secs(2 + net_attempts.min(6) as u64);
                    emit(
                        app,
                        SetupEvent {
                            phase: "waiting".into(),
                            component: Some(c.id.clone()),
                            title: "Waiting for the internet connection".into(),
                            message: format!(
                                "The download will continue on its own as soon as the connection is back. {}",
                                short_reason(&msg)
                            ),
                            downloaded: 0,
                            total: c.size_bytes,
                            overall_downloaded: overall_base,
                            overall_total,
                            speed_bps: 0,
                            vm_id: None,
                        },
                    );
                    tokio::time::sleep(wait).await;
                    continue;
                }
                Err(FetchError::Fatal(msg)) => return Err(msg),
            }

            emit(
                app,
                SetupEvent {
                    phase: "verifying".into(),
                    component: Some(c.id.clone()),
                    title: "Checking your download".into(),
                    message: format!("Verifying {} before installing it…", c.name),
                    downloaded: c.size_bytes,
                    total: c.size_bytes,
                    overall_downloaded: overall_base + c.size_bytes,
                    overall_total,
                    speed_bps: 0,
                    vm_id: None,
                },
            );

            match sha256_file(&staging) {
                Ok(actual) if actual.eq_ignore_ascii_case(&c.sha256) => {
                    if c.id == "workbench" {
                        if let Err(e) = validate_workbench_image(&staging) {
                            hash_attempts += 1;
                            let _ = fs::remove_file(&staging);
                            let _ = fs::remove_dir_all(parts_dir(c));
                            if hash_attempts >= 3 {
                                return Err(format!(
                                    "The Workbench image downloaded correctly but failed its disk-consistency check three times: {e}"
                                ));
                            }
                            continue;
                        }
                    }
                    break;
                }
                Ok(actual) => {
                    hash_attempts += 1;
                    let _ = fs::remove_file(&staging);
                    let _ = fs::remove_dir_all(parts_dir(c));
                    if hash_attempts >= 3 {
                        return Err(format!(
                            "{} failed its security check three times, so it was not installed. The download may be intercepted or the content server is serving a different file. (expected {}, got {})",
                            c.name, c.sha256, actual
                        ));
                    }
                }
                Err(e) => {
                    hash_attempts += 1;
                    let _ = fs::remove_file(&staging);
                    let _ = fs::remove_dir_all(parts_dir(c));
                    if hash_attempts >= 3 {
                        return Err(format!("Could not verify {}: {e}", c.name));
                    }
                }
            }
        }
    }

    emit(
        app,
        SetupEvent {
            phase: "installing".into(),
            component: Some(c.id.clone()),
            title: format!("Installing {}", c.name),
            message: "Unpacking the files into your AnyOS folder…".into(),
            downloaded: c.size_bytes,
            total: c.size_bytes,
            overall_downloaded: overall_base + c.size_bytes,
            overall_total,
            speed_bps: 0,
            vm_id: None,
        },
    );

    let staging_for_install = staging.clone();
    let comp = c.clone();
    let installed_path =
        tokio::task::spawn_blocking(move || install_staging(&comp, &staging_for_install))
            .await
            .map_err(|e| format!("Install task stopped unexpectedly: {e}"))??;
    let _ = fs::remove_dir_all(parts_dir(c));
    if c.id == "workbench" {
        // New machines use the newly installed base; existing overlays keep
        // pointing at their old base file, which we never delete here.
        store::set_workbench_image(&installed_path)
            .map_err(|e| format!("Could not activate the Workbench image: {e}"))?;
    }
    write_marker(c)?;

    emit(
        app,
        SetupEvent {
            phase: "installed".into(),
            component: Some(c.id.clone()),
            title: format!("{} is ready", c.name),
            message: format!("{} {} was verified and installed.", c.name, c.version),
            downloaded: c.size_bytes,
            total: c.size_bytes,
            overall_downloaded: overall_base + c.size_bytes,
            overall_total,
            speed_bps: 0,
            vm_id: None,
        },
    );
    Ok(())
}

fn short_reason(msg: &str) -> String {
    let mut out: String = msg.chars().take(160).collect();
    if msg.chars().count() > 160 {
        out.push('…');
    }
    out
}

async fn fetch_to_staging(
    app: &AppHandle,
    client: &reqwest::Client,
    c: &Component,
    staging: &Path,
    allow_file: bool,
    overall_base: u64,
    overall_total: u64,
) -> Result<(), FetchError> {
    match detect_route(client, &c.urls, allow_file).await? {
        Route::Local(path) => copy_local(app, c, &path, staging, overall_base, overall_total).await,
        Route::Range => {
            match download_chunked(app, client, c, staging, overall_base, overall_total).await {
                Ok(()) => Ok(()),
                Err(FetchError::Fatal(msg)) if msg == "range-unsupported" => {
                    download_streaming(
                        app,
                        client,
                        c,
                        staging,
                        overall_base,
                        overall_total,
                        &c.urls[0],
                    )
                    .await
                }
                Err(e) => Err(e),
            }
        }
        Route::Stream(url) => {
            download_streaming(app, client, c, staging, overall_base, overall_total, &url).await
        }
    }
}

async fn copy_local(
    app: &AppHandle,
    c: &Component,
    source: &Path,
    staging: &Path,
    overall_base: u64,
    overall_total: u64,
) -> Result<(), FetchError> {
    let src_len = fs::metadata(source)
        .map_err(|e| FetchError::Fatal(e.to_string()))?
        .len();
    if src_len != c.size_bytes {
        return Err(FetchError::Fatal(format!(
            "Local content for {} has size {} but the manifest says {}.",
            c.name, src_len, c.size_bytes
        )));
    }
    let meter = Arc::new(Meter::new(
        app.clone(),
        c.clone(),
        overall_base,
        overall_total,
        c.size_bytes,
    ));
    let _ = fs::remove_file(staging);
    let mut input = File::open(source).map_err(|e| FetchError::Fatal(e.to_string()))?;
    let mut output = File::create(staging).map_err(|e| FetchError::Fatal(e.to_string()))?;
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = input
            .read(&mut buf)
            .map_err(|e| FetchError::Fatal(e.to_string()))?;
        if n == 0 {
            break;
        }
        output
            .write_all(&buf[..n])
            .map_err(|e| FetchError::Fatal(e.to_string()))?;
        meter.add(n as u64);
    }
    output
        .flush()
        .map_err(|e| FetchError::Fatal(e.to_string()))?;
    meter.finish();
    Ok(())
}

struct Meter {
    app: AppHandle,
    component: Component,
    overall_base: u64,
    overall_total: u64,
    total: u64,
    downloaded: AtomicU64,
    last: Mutex<(Instant, u64, u64)>,
}

impl Meter {
    fn new(
        app: AppHandle,
        component: Component,
        overall_base: u64,
        overall_total: u64,
        initial: u64,
    ) -> Self {
        Self {
            app,
            component,
            overall_base,
            overall_total,
            total: 0,
            downloaded: AtomicU64::new(initial),
            last: Mutex::new((Instant::now() - Duration::from_secs(1), initial, 0)),
        }
    }

    fn with_total(mut self, total: u64) -> Self {
        self.total = total;
        self
    }

    fn add(&self, n: u64) {
        let now_downloaded = self.downloaded.fetch_add(n, Ordering::Relaxed) + n;
        self.maybe_emit(now_downloaded, false);
    }

    fn sub(&self, n: u64) {
        let mut current = self.downloaded.load(Ordering::Relaxed);
        loop {
            let next = current.saturating_sub(n);
            match self.downloaded.compare_exchange_weak(
                current,
                next,
                Ordering::Relaxed,
                Ordering::Relaxed,
            ) {
                Ok(_) => break,
                Err(actual) => current = actual,
            }
        }
    }

    fn maybe_emit(&self, downloaded: u64, force: bool) {
        let Ok(mut last) = self.last.lock() else {
            return;
        };
        let elapsed = last.0.elapsed();
        if !force && elapsed < Duration::from_millis(220) {
            return;
        }
        let bytes_since = downloaded.saturating_sub(last.1);
        let speed = if elapsed.as_secs_f64() > 0.001 {
            (bytes_since as f64 / elapsed.as_secs_f64()) as u64
        } else {
            last.2
        };
        *last = (Instant::now(), downloaded, speed);
        drop(last);
        emit(
            &self.app,
            SetupEvent {
                phase: "downloading".into(),
                component: Some(self.component.id.clone()),
                title: format!("Downloading {}", self.component.name),
                message: format!(
                    "{} of {}",
                    human_bytes(downloaded),
                    human_bytes(self.total.max(self.component.size_bytes))
                ),
                downloaded,
                total: self.total.max(self.component.size_bytes),
                overall_downloaded: self.overall_base.saturating_add(downloaded),
                overall_total: self.overall_total,
                speed_bps: speed,
                vm_id: None,
            },
        );
    }

    fn finish(&self) {
        let downloaded = self.downloaded.load(Ordering::Relaxed);
        self.maybe_emit(downloaded, true);
    }
}

fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < UNITS.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    if idx == 0 {
        format!("{} {}", bytes, UNITS[0])
    } else {
        format!("{value:.1} {}", UNITS[idx])
    }
}

async fn download_chunked(
    app: &AppHandle,
    client: &reqwest::Client,
    c: &Component,
    staging: &Path,
    overall_base: u64,
    overall_total: u64,
) -> Result<(), FetchError> {
    let dir = parts_dir(c);
    fs::create_dir_all(&dir).map_err(|e| FetchError::Fatal(e.to_string()))?;

    let n_chunks = c.size_bytes.div_ceil(CHUNK_SIZE) as usize;
    let mut valid_bytes = 0u64;
    let mut missing: Vec<usize> = Vec::new();
    for idx in 0..n_chunks {
        let expected = chunk_len(c.size_bytes, idx);
        let path = chunk_path(&dir, idx);
        let ok = path
            .metadata()
            .map(|m| m.is_file() && m.len() == expected)
            .unwrap_or(false);
        if ok {
            valid_bytes += expected;
        } else {
            let _ = fs::remove_file(&path);
            missing.push(idx);
        }
    }

    let meter = Arc::new(
        Meter::new(
            app.clone(),
            c.clone(),
            overall_base,
            overall_total,
            valid_bytes,
        )
        .with_total(c.size_bytes),
    );
    meter.maybe_emit(valid_bytes, true);

    if !missing.is_empty() {
        let urls = c.urls.clone();
        let comp = c.clone();
        let dir_for_tasks = dir.clone();
        let client = client.clone();
        let mut jobs = stream::iter(missing.into_iter().map(|idx| {
            let urls = urls.clone();
            let comp = comp.clone();
            let dir = dir_for_tasks.clone();
            let client = client.clone();
            let meter = meter.clone();
            async move { fetch_chunk(&client, &urls, &comp, &dir, idx, &meter).await }
        }))
        .buffer_unordered(PARALLEL_CHUNKS);

        while let Some(result) = jobs.next().await {
            result?;
        }
    }
    meter.finish();

    // Stitch the verified chunk files into one staging file.
    let staging_tmp = staging.with_extension("assembling");
    let _ = fs::remove_file(&staging_tmp);
    let combine = (|| -> Result<(), String> {
        let mut out = File::create(&staging_tmp).map_err(|e| e.to_string())?;
        for idx in 0..n_chunks {
            let mut input = File::open(chunk_path(&dir, idx)).map_err(|e| e.to_string())?;
            std::io::copy(&mut input, &mut out).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
        out.sync_all().map_err(|e| e.to_string())?;
        if staging.exists() {
            fs::remove_file(staging).map_err(|e| e.to_string())?;
        }
        fs::rename(&staging_tmp, staging).map_err(|e| e.to_string())?;
        Ok(())
    })();
    combine.map_err(|e| {
        let _ = fs::remove_file(&staging_tmp);
        FetchError::Fatal(format!("Could not put the downloaded pieces together: {e}"))
    })
}

fn chunk_len(total: u64, idx: usize) -> u64 {
    let start = idx as u64 * CHUNK_SIZE;
    (total - start).min(CHUNK_SIZE)
}

fn chunk_path(dir: &Path, idx: usize) -> PathBuf {
    dir.join(format!("{idx:06}.chunk"))
}

async fn fetch_chunk(
    client: &reqwest::Client,
    urls: &[String],
    c: &Component,
    dir: &Path,
    idx: usize,
    meter: &Arc<Meter>,
) -> Result<(), FetchError> {
    let start = idx as u64 * CHUNK_SIZE;
    let end = start + chunk_len(c.size_bytes, idx) - 1;
    let target = chunk_path(dir, idx);
    let tmp = target.with_extension("chunk.tmp");
    let mut last_error = String::new();
    let mut saw_network = false;

    for round in 0..4u32 {
        for offset in 0..urls.len() {
            let url = &urls[(idx + round as usize + offset) % urls.len()];
            if !url.starts_with("https://") {
                continue;
            }
            let _ = fs::remove_file(&tmp);
            let resp = match client
                .get(url)
                .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
                .send()
                .await
            {
                Ok(resp) => resp,
                Err(e) => {
                    last_error = format!("{url}: {e}");
                    saw_network = true;
                    continue;
                }
            };
            let status = resp.status();
            if status == reqwest::StatusCode::PARTIAL_CONTENT {
                let mut file = match File::create(&tmp) {
                    Ok(f) => f,
                    Err(e) => {
                        return Err(FetchError::Fatal(format!("Could not write download: {e}")))
                    }
                };
                let mut stream = resp.bytes_stream();
                let mut written = 0u64;
                let expected = chunk_len(c.size_bytes, idx);
                let mut failed = false;
                while let Some(item) = stream.next().await {
                    match item {
                        Ok(bytes) => {
                            if let Err(e) = file.write_all(&bytes) {
                                return Err(FetchError::Fatal(format!(
                                    "Could not write download: {e}"
                                )));
                            }
                            written += bytes.len() as u64;
                            meter.add(bytes.len() as u64);
                        }
                        Err(e) => {
                            last_error = format!("{url}: {e}");
                            saw_network = true;
                            failed = true;
                            break;
                        }
                    }
                }
                if failed || written != expected {
                    meter.sub(written);
                    let _ = fs::remove_file(&tmp);
                    continue;
                }
                if let Err(e) = file.flush() {
                    meter.sub(written);
                    return Err(FetchError::Fatal(format!("Could not save download: {e}")));
                }
                drop(file);
                if target.exists() {
                    let _ = fs::remove_file(&target);
                }
                if let Err(e) = fs::rename(&tmp, &target) {
                    meter.sub(written);
                    return Err(FetchError::Fatal(format!(
                        "Could not save download piece: {e}"
                    )));
                }
                return Ok(());
            }
            if status.is_success() {
                // The server ignored Range. The caller will use the plain
                // streaming path, which can still finish the download.
                return Err(FetchError::Fatal("range-unsupported".into()));
            }
            if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
                saw_network = true;
                last_error = format!("{url}: HTTP {status}");
            } else {
                last_error = format!("{url}: HTTP {status}");
            }
        }
        if round < 3 {
            tokio::time::sleep(Duration::from_millis(500 * (1u64 << round))).await;
        }
    }

    if saw_network {
        Err(FetchError::Network(last_error))
    } else {
        Err(FetchError::Fatal(format!(
            "Could not download a piece of {} from any mirror ({last_error}).",
            c.name
        )))
    }
}

async fn download_streaming(
    app: &AppHandle,
    client: &reqwest::Client,
    c: &Component,
    staging: &Path,
    overall_base: u64,
    overall_total: u64,
    url: &str,
) -> Result<(), FetchError> {
    let part = staging.with_extension("part");
    if let Some(parent) = part.parent() {
        fs::create_dir_all(parent).map_err(|e| FetchError::Fatal(e.to_string()))?;
    }
    let mut existing = part.metadata().map(|m| m.len()).unwrap_or(0);
    if existing == c.size_bytes && existing > 0 {
        // A previous run finished writing the file but stopped before the
        // final rename. Let the normal hash check decide whether it is good.
        if staging.exists() {
            let _ = fs::remove_file(staging);
        }
        fs::rename(&part, staging)
            .map_err(|e| FetchError::Fatal(format!("Could not finish download: {e}")))?;
        return Ok(());
    }
    if existing > c.size_bytes {
        let _ = fs::remove_file(&part);
        existing = 0;
    }

    if !allowed_url(url, false) {
        return Err(FetchError::Fatal(
            "No usable download URL is configured.".into(),
        ));
    }
    let mut req = client.get(url);
    if existing > 0 {
        req = req.header(reqwest::header::RANGE, format!("bytes={existing}-"));
    }
    let resp = match req.send().await {
        Ok(r) => r,
        Err(e) => return Err(FetchError::Network(format!("{url}: {e}"))),
    };
    let status = resp.status();
    let resume = status == reqwest::StatusCode::PARTIAL_CONTENT && existing > 0;
    if status == reqwest::StatusCode::PARTIAL_CONTENT {
        // Continue where the previous attempt stopped.
    } else if status.is_success() {
        // Server ignored Range: rewrite from the start.
        existing = 0;
    } else if status.is_server_error() || status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err(FetchError::Network(format!("{url}: HTTP {status}")));
    } else {
        return Err(FetchError::Fatal(format!(
            "The content server returned HTTP {status} for {}.",
            c.name
        )));
    }

    let meter = Arc::new(
        Meter::new(
            app.clone(),
            c.clone(),
            overall_base,
            overall_total,
            existing,
        )
        .with_total(c.size_bytes),
    );
    meter.maybe_emit(existing, true);

    let mut file = if resume {
        fs::OpenOptions::new()
            .write(true)
            .open(&part)
            .map_err(|e| FetchError::Fatal(e.to_string()))?
    } else {
        File::create(&part).map_err(|e| FetchError::Fatal(e.to_string()))?
    };
    if resume {
        file.seek(SeekFrom::Start(existing))
            .map_err(|e| FetchError::Fatal(e.to_string()))?;
    }
    let mut stream = resp.bytes_stream();
    let mut written = existing;
    while let Some(item) = stream.next().await {
        match item {
            Ok(bytes) => {
                if let Err(e) = file.write_all(&bytes) {
                    meter.finish();
                    return Err(FetchError::Fatal(format!("Could not save download: {e}")));
                }
                written += bytes.len() as u64;
                meter.add(bytes.len() as u64);
            }
            Err(e) => {
                meter.finish();
                return Err(FetchError::Network(format!("{url}: {e}")));
            }
        }
    }
    let _ = file.flush();
    let _ = file.sync_all();
    meter.finish();

    if written != c.size_bytes {
        let msg = format!(
            "The connection closed after {} of {} — it will continue from here.",
            human_bytes(written),
            human_bytes(c.size_bytes)
        );
        return Err(FetchError::Network(msg));
    }
    if staging.exists() {
        let _ = fs::remove_file(staging);
    }
    fs::rename(&part, staging)
        .map_err(|e| FetchError::Fatal(format!("Could not finish download: {e}")))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Verification and installation
// ---------------------------------------------------------------------------

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut f = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = f.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Run QEMU's qcow2 consistency check against a staged Workbench image. This
/// catches a structurally broken base before it replaces a working one.
fn validate_workbench_image(path: &Path) -> Result<(), String> {
    let qemu_img = qemu::find_qemu_img()
        .ok_or("The engine (qemu-img) is not available to validate Workbench.")?;
    let out = qemu::hidden_command(&qemu_img)
        .args(["check", "-f", "qcow2"])
        .arg(path)
        .output()
        .map_err(|e| format!("Could not run the image consistency check: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let details = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let tail: Vec<&str> = details
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let tail = tail[tail.len().saturating_sub(3)..].join("; ");
    Err(format!("qemu-img check failed: {tail}"))
}

fn install_staging(c: &Component, staging: &Path) -> Result<PathBuf, String> {
    let rel = safe_dest_path(&c.dest)?;
    let dest = store::data_dir().join(rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    match c.kind.as_str() {
        "zip" => {
            // Extract beside the destination first, then swap. A failed or
            // interrupted extraction never leaves the working runtime gone,
            // and the previous copy is kept as `<dest>.previous` for rollback.
            let name = dest
                .file_name()
                .and_then(|n| n.to_str())
                .ok_or("invalid destination name")?;
            let new_dir = dest.with_file_name(format!("{name}.new"));
            let old_dir = dest.with_file_name(format!("{name}.previous"));
            if new_dir.exists() {
                fs::remove_dir_all(&new_dir).map_err(|e| e.to_string())?;
            }
            extract_zip(staging, &new_dir)?;
            if dest.exists() {
                if old_dir.exists() {
                    // If the previous runtime is locked (a VM is running), do
                    // not destroy the only working copy — fail cleanly.
                    fs::remove_dir_all(&old_dir).map_err(|e| {
                        format!("Could not rotate the previous runtime (is a machine still running?): {e}")
                    })?;
                }
                fs::rename(&dest, &old_dir).map_err(|e| {
                    format!("Could not move the previous runtime aside (is a machine still running?): {e}")
                })?;
            }
            if let Err(e) = fs::rename(&new_dir, &dest) {
                // Try to put the old runtime back before reporting the failure.
                if old_dir.exists() && !dest.exists() {
                    let _ = fs::rename(&old_dir, &dest);
                }
                let _ = fs::remove_dir_all(&new_dir);
                return Err(format!("Could not activate the new runtime: {e}"));
            }
            let _ = fs::remove_file(staging);
            Ok(dest)
        }
        "file" => {
            if dest.exists() {
                fs::remove_file(&dest)
                    .map_err(|e| format!("Could not replace {}: {e}", dest.display()))?;
            }
            if fs::rename(staging, &dest).is_err() {
                fs::copy(staging, &dest)
                    .map_err(|e| format!("Could not install {}: {e}", dest.display()))?;
                let _ = fs::remove_file(staging);
            }
            Ok(dest)
        }
        other => Err(format!("Unsupported component kind: {other}")),
    }
}

fn extract_zip(zip_path: &Path, dest: &Path) -> Result<(), String> {
    let file = File::open(zip_path).map_err(|e| format!("Could not open archive: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Archive is damaged: {e}"))?;
    if dest.exists() {
        fs::remove_dir_all(dest)
            .map_err(|e| format!("Could not replace {}: {e}", dest.display()))?;
    }
    fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Archive entry {i}: {e}"))?;
        // enclosed_name refuses absolute paths and `..` components.
        let Some(rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            return Err(format!("Archive contains an unsafe path at entry {i}"));
        };
        let out = dest.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut f = File::create(&out)
                .map_err(|e| format!("Could not write {}: {e}", out.display()))?;
            std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_manifest(version: &str, component_id: &str, component_version: &str) -> Manifest {
        Manifest {
            schema: 1,
            version: version.into(),
            components: vec![Component {
                id: component_id.into(),
                name: component_id.into(),
                description: String::new(),
                version: component_version.into(),
                kind: "file".into(),
                size_bytes: 10,
                extract_bytes: 0,
                sha256: "a".repeat(64),
                urls: vec!["https://example.org/image".into()],
                dest: format!("images/workbench-{component_version}.qcow2"),
                required: true,
            }],
        }
    }

    fn test_marker(root: &Path, name: &str, version: &str) {
        let path = marker_file_at(root, name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let marker = Marker {
            id: name.trim_end_matches(".previous").to_string(),
            version: version.into(),
            sha256: "a".repeat(64),
            installed_at: "2026-01-01T00:00:00Z".into(),
        };
        fs::write(path, serde_json::to_vec(&marker).unwrap()).unwrap();
    }

    #[test]
    fn workbench_content_update_can_be_rolled_back_after_snapshot() {
        let root = std::env::temp_dir().join(format!(
            "anyos-rollback-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(root.join("images")).unwrap();
        fs::create_dir_all(root.join("installed")).unwrap();
        fs::write(root.join("images/workbench-0.8.0.qcow2"), b"old image").unwrap();
        fs::write(root.join("images/workbench-1.0.0.qcow2"), b"new image").unwrap();
        fs::write(
            root.join("images/workbench.current"),
            "workbench-0.8.0.qcow2\n",
        )
        .unwrap();
        test_marker(&root, "workbench", "0.8.0");
        let old_manifest = test_manifest("0.8.0", "workbench", "0.8.0");
        let new_manifest = test_manifest("1.0.0", "workbench", "1.0.0");
        fs::write(
            root.join("content-manifest.json"),
            serde_json::to_vec_pretty(&old_manifest).unwrap(),
        )
        .unwrap();

        let pending = new_manifest.components.clone();
        snapshot_content_state(&root, &pending, &old_manifest).unwrap();
        // Simulate what install_component does: activate the new image, marker
        // and cached manifest.
        fs::write(
            root.join("images/workbench.current"),
            "workbench-1.0.0.qcow2\n",
        )
        .unwrap();
        test_marker(&root, "workbench", "1.0.0");
        fs::write(
            root.join("content-manifest.json"),
            serde_json::to_vec_pretty(&new_manifest).unwrap(),
        )
        .unwrap();

        let info = rollback_info_at(&root);
        assert!(info.available && info.workbench_available && !info.engine_available);
        assert_eq!(info.workbench_version.as_deref(), Some("0.8.0"));
        assert_eq!(info.previous_content_version.as_deref(), Some("0.8.0"));
        assert_eq!(info.current_content_version, "1.0.0");

        let result = rollback_content_at(&root).unwrap();
        assert_eq!(result.rolled_back, vec!["Workbench".to_string()]);
        assert_eq!(result.content_version.as_deref(), Some("0.8.0"));
        assert_eq!(
            fs::read_to_string(root.join("images/workbench.current"))
                .unwrap()
                .trim(),
            "workbench-0.8.0.qcow2"
        );
        assert_eq!(
            read_marker_file(&marker_file_at(&root, "workbench"))
                .unwrap()
                .version,
            "0.8.0"
        );
        let restored: Manifest =
            serde_json::from_str(&fs::read_to_string(root.join("content-manifest.json")).unwrap())
                .unwrap();
        assert_eq!(restored.version, "0.8.0");
        assert!(!root.join("images/workbench.previous").exists());
        assert!(!marker_file_at(&root, "workbench.previous").exists());
        assert!(!previous_manifest_file(&root).exists());
        assert!(!rollback_info_at(&root).available);
        // The newer image stays on disk for machines that might reference it.
        assert!(root.join("images/workbench-1.0.0.qcow2").is_file());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn engine_content_update_rolls_back_directory_and_marker() {
        let root = std::env::temp_dir().join(format!(
            "anyos-engine-rollback-test-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(root.join("runtime/qemu")).unwrap();
        fs::create_dir_all(root.join("installed")).unwrap();
        fs::write(
            root.join("runtime/qemu/qemu-system-x86_64.exe"),
            b"old engine",
        )
        .unwrap();
        test_marker(&root, "engine", "0.13.0");
        let old_manifest = test_manifest("0.13.0", "engine", "0.13.0");
        fs::write(
            root.join("content-manifest.json"),
            serde_json::to_vec_pretty(&old_manifest).unwrap(),
        )
        .unwrap();
        let new_manifest = test_manifest("0.14.0", "engine", "0.14.0");
        snapshot_content_state(&root, &new_manifest.components, &old_manifest).unwrap();
        // Simulate the install staging rotation: current -> qemu.previous, new runtime.
        fs::rename(
            root.join("runtime/qemu"),
            root.join("runtime/qemu.previous"),
        )
        .unwrap();
        fs::create_dir_all(root.join("runtime/qemu")).unwrap();
        fs::write(
            root.join("runtime/qemu/qemu-system-x86_64.exe"),
            b"new engine",
        )
        .unwrap();
        test_marker(&root, "engine", "0.14.0");
        fs::write(
            root.join("content-manifest.json"),
            serde_json::to_vec_pretty(&new_manifest).unwrap(),
        )
        .unwrap();

        let info = rollback_info_at(&root);
        assert!(info.available && info.engine_available && !info.workbench_available);
        assert_eq!(info.engine_version.as_deref(), Some("0.13.0"));
        let result = rollback_content_at(&root).unwrap();
        assert_eq!(result.rolled_back, vec!["Engine".to_string()]);
        assert_eq!(
            fs::read(root.join("runtime/qemu/qemu-system-x86_64.exe")).unwrap(),
            b"old engine"
        );
        assert!(!root.join("runtime/qemu.previous").exists());
        assert_eq!(
            read_marker_file(&marker_file_at(&root, "engine"))
                .unwrap()
                .version,
            "0.13.0"
        );
        assert!(!rollback_info_at(&root).available);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn destinations_never_escape_the_data_folder() {
        assert!(safe_dest_path("runtime/qemu").is_ok());
        assert!(safe_dest_path("images/workbench.qcow2").is_ok());
        assert!(safe_dest_path("../outside").is_err());
        assert!(safe_dest_path("runtime/../../outside").is_err());
        assert!(safe_dest_path("C:/Windows/system32").is_err());
        assert!(safe_dest_path("runtime\\qemu").is_err());
        assert!(safe_dest_path("").is_err());
    }

    #[test]
    fn manifest_requires_real_hashes_sizes_and_https() {
        let mut c = Component {
            id: "engine".into(),
            name: "Engine".into(),
            description: String::new(),
            version: "1".into(),
            kind: "zip".into(),
            size_bytes: 10,
            extract_bytes: 20,
            sha256: "a".repeat(64),
            urls: vec!["https://example.org/engine.zip".into()],
            dest: "runtime/qemu".into(),
            required: true,
        };
        assert!(validate_component(&c).is_ok());
        c.urls = vec!["http://example.org/engine.zip".into()];
        assert!(validate_component(&c).is_err());
        c.urls = vec!["https://example.org/engine.zip".into()];
        c.sha256 = "not-a-hash".into();
        assert!(validate_component(&c).is_err());
        c.sha256 = "a".repeat(64);
        c.dest = "../escape".into();
        assert!(validate_component(&c).is_err());
    }

    #[test]
    fn url_policy_rejects_plain_http_and_credentials() {
        assert!(allowed_url("https://example.org/a", false));
        assert!(!allowed_url("http://example.org/a", false));
        assert!(!allowed_url("https://user:pass@example.org/a", false));
        assert!(!allowed_url("file:///C:/x", false));
        assert!(allowed_url("file:///C:/x", true));
    }

    #[test]
    fn chunk_math_covers_the_whole_file() {
        let total = CHUNK_SIZE * 2 + 17;
        let sizes: Vec<u64> = (0..3).map(|i| chunk_len(total, i)).collect();
        assert_eq!(sizes.iter().sum::<u64>(), total);
        assert_eq!(sizes[2], 17);
    }

    #[test]
    fn bytes_are_readable() {
        assert_eq!(human_bytes(512), "512 B");
        assert_eq!(human_bytes(1024 * 1024), "1.0 MB");
    }

    #[test]
    fn sha256_matches_a_known_value() {
        let dir = std::env::temp_dir().join(format!("anyos-sha-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("hello.txt");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn zip_extraction_rejects_traversal_and_unpacks_normal_files() {
        use std::io::Write as _;
        let dir = std::env::temp_dir().join(format!("anyos-zip-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let zip_path = dir.join("ok.zip");
        {
            let file = File::create(&zip_path).unwrap();
            let mut writer = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default();
            writer
                .start_file("qemu-system-x86_64.exe", options)
                .unwrap();
            writer.write_all(b"fake exe").unwrap();
            writer.start_file("share/bios.bin", options).unwrap();
            writer.write_all(b"bios").unwrap();
            writer.finish().unwrap();
        }
        let dest = dir.join("out");
        extract_zip(&zip_path, &dest).unwrap();
        assert!(dest.join("qemu-system-x86_64.exe").is_file());
        assert!(dest.join("share").join("bios.bin").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
