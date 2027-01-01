//! Localhost-only, token-protected automation API (item 139).
//!
//! Disabled by default. When enabled from Settings (or already enabled in
//! settings.json) a small HTTP server listens on 127.0.0.1 only, requires
//! `Authorization: Bearer <token>` on every request, rejects browser origins
//! and non-localhost Host headers, and exposes a few script-friendly
//! endpoints over machines. The token lives in its own file and is never
//! included in configuration exports or diagnostics.

use crate::{audit, clock, settings, store, vm};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const DEFAULT_PORT: u16 = 38471;
const MAX_HEADER_BYTES: usize = 16 * 1024;
const MAX_CALLS: usize = 50;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct TokenFile {
    #[serde(default)]
    token: String,
    #[serde(default)]
    created_at: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct AutomationInfo {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub url: String,
    pub token: String,
    pub endpoints: Vec<String>,
    pub note: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct AutomationCall {
    pub time: String,
    pub method: String,
    pub path: String,
    pub status: u16,
    pub note: String,
}

struct ServerState {
    stop: Arc<AtomicBool>,
    port: u16,
    running: Arc<AtomicBool>,
}

fn server_slot() -> &'static Mutex<Option<ServerState>> {
    static SLOT: OnceLock<Mutex<Option<ServerState>>> = OnceLock::new();
    SLOT.get_or_init(|| Mutex::new(None))
}

fn calls_slot() -> &'static Mutex<Vec<AutomationCall>> {
    static CALLS: OnceLock<Mutex<Vec<AutomationCall>>> = OnceLock::new();
    CALLS.get_or_init(|| Mutex::new(Vec::new()))
}

fn token_path() -> std::path::PathBuf {
    store::data_dir().join("automation.json")
}

fn new_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

fn load_token_file() -> TokenFile {
    std::fs::read_to_string(token_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<TokenFile>(&raw).ok())
        .unwrap_or_default()
}

fn automation_token() -> String {
    let current = load_token_file();
    if current.token.len() >= 32 {
        return current.token;
    }
    let token = new_token();
    let file = TokenFile {
        token: token.clone(),
        created_at: clock::utc_rfc3339(),
    };
    if let Some(dir) = token_path().parent().map(|p| p.to_path_buf()) {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(json) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(token_path(), json);
    }
    token
}

fn write_token(token: &str) {
    let file = TokenFile {
        token: token.to_string(),
        created_at: clock::utc_rfc3339(),
    };
    if let Ok(json) = serde_json::to_string_pretty(&file) {
        let _ = std::fs::write(token_path(), json);
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let a = a.as_bytes();
    let b = b.as_bytes();
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..a.len() {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn record_call(method: &str, path: &str, status: u16, note: &str) {
    if let Ok(mut list) = calls_slot().lock() {
        list.push(AutomationCall {
            time: clock::utc_rfc3339(),
            method: method.to_string(),
            path: path.to_string(),
            status,
            note: note.to_string(),
        });
        if list.len() > MAX_CALLS {
            let drop = list.len() - MAX_CALLS;
            list.drain(0..drop);
        }
    }
}

fn current_port() -> u16 {
    server_slot()
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(|s| s.port))
        .unwrap_or(0)
}

fn is_running() -> bool {
    server_slot()
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(|s| s.running.load(Ordering::SeqCst)))
        .unwrap_or(false)
}

fn info(note: Option<String>) -> AutomationInfo {
    let saved = settings::Settings::load();
    let port = current_port();
    let running = is_running();
    let enabled = saved.automation_enabled;
    AutomationInfo {
        enabled,
        running,
        port,
        url: if running && port != 0 {
            format!("http://127.0.0.1:{port}")
        } else {
            String::new()
        },
        token: automation_token(),
        endpoints: vec![
            "GET /v1/health".into(),
            "GET /v1/status".into(),
            "GET /v1/vms".into(),
            "GET /v1/vms/{id}".into(),
            "POST /v1/vms/{id}/start".into(),
            "POST /v1/vms/{id}/stop".into(),
        ],
        note: note.unwrap_or_else(|| {
            if enabled && running {
                "Listening on 127.0.0.1 only. Scripts must send Authorization: Bearer <token>.".into()
            } else if enabled {
                "The API is enabled but the port could not be opened. Toggle it off and on to retry.".into()
            } else {
                "The automation API is off. Turn it on to give local scripts access with the token below.".into()
            }
        }),
    }
}

#[tauri::command]
pub fn automation_status() -> AutomationInfo {
    info(None)
}

#[tauri::command]
pub fn automation_recent() -> Vec<AutomationCall> {
    calls_slot()
        .lock()
        .map(|l| l.iter().rev().cloned().collect())
        .unwrap_or_default()
}

fn stop_server() {
    if let Ok(mut slot) = server_slot().lock() {
        if let Some(state) = slot.take() {
            state.stop.store(true, Ordering::SeqCst);
            state.running.store(false, Ordering::SeqCst);
        }
    }
}

fn start_server(app: AppHandle, token: String, preferred: u16) -> Result<u16, String> {
    stop_server();
    let listener = TcpListener::bind(("127.0.0.1", preferred))
        .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
        .map_err(|e| format!("Could not open the local automation port: {e}"))?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let stop = Arc::new(AtomicBool::new(false));
    let running = Arc::new(AtomicBool::new(true));
    let stop_thread = stop.clone();
    let running_thread = running.clone();
    std::thread::spawn(move || {
        while !stop_thread.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let app = app.clone();
                    let token = token.clone();
                    std::thread::spawn(move || handle_client(stream, app, &token));
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
        }
        running_thread.store(false, Ordering::SeqCst);
    });
    if let Ok(mut slot) = server_slot().lock() {
        *slot = Some(ServerState {
            stop,
            port,
            running,
        });
    }
    Ok(port)
}

#[tauri::command]
pub fn set_automation_enabled(enabled: bool, app: AppHandle) -> Result<AutomationInfo, String> {
    let mut saved = settings::Settings::load();
    saved.automation_enabled = enabled;
    saved.save().map_err(|e| e.to_string())?;
    if enabled {
        let token = automation_token();
        let preferred = if saved_automation_port() != 0 {
            saved_automation_port()
        } else {
            DEFAULT_PORT
        };
        let port = start_server(app, token, preferred)?;
        audit::record(
            "automation.enable",
            &format!("Enabled the local automation API on 127.0.0.1:{port}"),
        );
    } else {
        stop_server();
        audit::record("automation.disable", "Disabled the local automation API");
    }
    Ok(info(None))
}

fn saved_automation_port() -> u16 {
    0
}

#[tauri::command]
pub fn regenerate_automation_token(app: AppHandle) -> Result<AutomationInfo, String> {
    let token = new_token();
    write_token(&token);
    let enabled = settings::Settings::load().automation_enabled;
    if enabled {
        start_server(app, token, DEFAULT_PORT)?;
    }
    audit::record(
        "automation.rotate",
        "Replaced the local automation API token; the old token stopped working",
    );
    Ok(info(Some(
        "A new token was generated. Any script using the old token must be updated.".into(),
    )))
}

/// Called once from the app setup hook. Starts the server only when the
/// setting was already enabled.
pub fn init(app: AppHandle) {
    if settings::Settings::load().automation_enabled {
        let token = automation_token();
        let _ = start_server(app, token, DEFAULT_PORT);
    }
}

struct Request {
    method: String,
    path: String,
    headers: std::collections::HashMap<String, String>,
}

fn read_request(stream: &mut TcpStream) -> Option<Request> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 1024];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                if buf.len() > MAX_HEADER_BYTES {
                    return None;
                }
            }
            Err(_) => break,
        }
    }
    let text = String::from_utf8_lossy(&buf);
    let head = text.split("\r\n\r\n").next().unwrap_or("");
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_ascii_uppercase();
    let target = parts.next()?;
    let path = target.split('?').next().unwrap_or("/").to_string();
    let mut headers = std::collections::HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_string());
        }
    }
    Some(Request {
        method,
        path,
        headers,
    })
}

fn send_json(stream: &mut TcpStream, status: u16, body: &serde_json::Value) {
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Error",
    };
    let payload = serde_json::to_string(body).unwrap_or_else(|_| "{\"ok\":false}".into());
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\r\n",
        payload.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(payload.as_bytes());
    let _ = stream.flush();
}

fn host_header_ok(headers: &std::collections::HashMap<String, String>) -> bool {
    let Some(host) = headers.get("host") else {
        return true;
    };
    let host = host.trim();
    let name = if host.starts_with('[') {
        host.split(']')
            .next()
            .map(|s| format!("{s}]"))
            .unwrap_or_default()
    } else {
        host.split(':').next().unwrap_or("").to_string()
    };
    matches!(name.as_str(), "127.0.0.1" | "localhost" | "[::1]")
}

fn origin_ok(headers: &std::collections::HashMap<String, String>) -> bool {
    match headers.get("origin") {
        None => true,
        Some(o) => {
            let lower = o.to_ascii_lowercase();
            lower.starts_with("http://127.0.0.1")
                || lower.starts_with("http://localhost")
                || lower.starts_with("https://127.0.0.1")
                || lower.starts_with("https://localhost")
                || lower.starts_with("tauri://localhost")
        }
    }
}

fn machine_json(rec: &store::VmRecord) -> serde_json::Value {
    serde_json::json!({
        "id": rec.id,
        "name": rec.name,
        "distro_id": rec.distro_id,
        "distro_name": rec.distro_name,
        "running": vm::record_alive(rec),
        "suspended": rec.suspended,
        "memory_mb": rec.memory_mb,
        "cpus": rec.cpus,
        "disk_gb": rec.disk_gb,
        "role": rec.role,
    })
}

fn handle_client(mut stream: TcpStream, app: AppHandle, token: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let Some(req) = read_request(&mut stream) else {
        send_json(
            &mut stream,
            400,
            &serde_json::json!({"ok": false, "error": "bad_request"}),
        );
        return;
    };
    let method = req.method.clone();
    let path = req.path.clone();
    if !host_header_ok(&req.headers) {
        record_call(&method, &path, 403, "rejected non-localhost Host header");
        send_json(
            &mut stream,
            403,
            &serde_json::json!({"ok": false, "error": "forbidden_host"}),
        );
        return;
    }
    if !origin_ok(&req.headers) {
        record_call(&method, &path, 403, "rejected browser origin");
        send_json(
            &mut stream,
            403,
            &serde_json::json!({"ok": false, "error": "forbidden_origin"}),
        );
        return;
    }
    let supplied = req
        .headers
        .get("authorization")
        .and_then(|h| {
            h.strip_prefix("Bearer ")
                .or_else(|| h.strip_prefix("bearer "))
        })
        .map(str::trim)
        .or_else(|| req.headers.get("x-anyos-token").map(|s| s.trim()));
    if supplied.filter(|s| constant_time_eq(s, token)).is_none() {
        record_call(&method, &path, 401, "missing or invalid token");
        send_json(
            &mut stream,
            401,
            &serde_json::json!({"ok": false, "error": "unauthorized"}),
        );
        return;
    }

    let (status, body, note) = route(&method, &path, &app);
    record_call(&method, &path, status, &note);
    send_json(&mut stream, status, &body);
}

fn route(method: &str, path: &str, app: &AppHandle) -> (u16, serde_json::Value, String) {
    match (method, path) {
        ("GET", "/v1/health") => (
            200,
            serde_json::json!({
                "ok": true,
                "app": "AnyOS",
                "version": env!("CARGO_PKG_VERSION"),
                "time": clock::utc_rfc3339(),
            }),
            "health".into(),
        ),
        ("GET", "/v1/status") | ("GET", "/v1/vms") => {
            let vms: Vec<serde_json::Value> = store::list()
                .iter()
                .filter(|r| !r.builder)
                .map(machine_json)
                .collect();
            let running = vms
                .iter()
                .filter(|v| v.get("running").and_then(|b| b.as_bool()).unwrap_or(false))
                .count();
            let total = vms.len();
            let body = serde_json::json!({
                "ok": true,
                "app": "AnyOS",
                "version": env!("CARGO_PKG_VERSION"),
                "time": clock::utc_rfc3339(),
                "total_machines": total,
                "running_machines": running,
                "machines": vms,
            });
            (200, body, format!("{total} machine(s), {running} running"))
        }
        ("GET", p) if p.starts_with("/v1/vms/") => {
            let id = p.trim_start_matches("/v1/vms/").trim_matches('/');
            if id.is_empty() || id.contains('/') {
                return (
                    404,
                    serde_json::json!({"ok": false, "error": "not_found"}),
                    "not found".into(),
                );
            }
            match store::load(id) {
                Ok(rec) if !rec.builder => (
                    200,
                    serde_json::json!({"ok": true, "machine": machine_json(&rec)}),
                    "machine".into(),
                ),
                _ => (
                    404,
                    serde_json::json!({"ok": false, "error": "machine_not_found"}),
                    "machine not found".into(),
                ),
            }
        }
        ("POST", p)
            if p.starts_with("/v1/vms/") && (p.ends_with("/start") || p.ends_with("/stop")) =>
        {
            let start = p.ends_with("/start");
            let action = if start { "start" } else { "stop" };
            let middle = p.trim_start_matches("/v1/vms/");
            let id = middle.strip_suffix(&format!("/{action}")).unwrap_or("");
            if id.is_empty() || id.contains('/') {
                return (
                    404,
                    serde_json::json!({"ok": false, "error": "not_found"}),
                    "not found".into(),
                );
            }
            let rec = match store::load(id) {
                Ok(r) if !r.builder => r,
                _ => {
                    return (
                        404,
                        serde_json::json!({"ok": false, "error": "machine_not_found"}),
                        "machine not found".into(),
                    )
                }
            };
            let name = rec.name.clone();
            if start {
                if vm::record_alive(&rec) {
                    return (
                        200,
                        serde_json::json!({"ok": true, "id": id, "name": name, "running": true, "message": "Machine is already running."}),
                        "start (already running)".into(),
                    );
                }
                match vm::start_vm(
                    app.clone(),
                    app.state::<crate::AppState>(),
                    id.to_string(),
                    None,
                    None,
                    None,
                ) {
                    Ok(_) => (
                        200,
                        serde_json::json!({"ok": true, "id": id, "name": name, "running": true, "message": format!("Started {name}.")}),
                        "start".into(),
                    ),
                    Err(e) => (
                        400,
                        serde_json::json!({"ok": false, "id": id, "error": e}),
                        "start failed".into(),
                    ),
                }
            } else {
                if !vm::record_alive(&rec) {
                    return (
                        200,
                        serde_json::json!({"ok": true, "id": id, "name": name, "running": false, "message": "Machine is already stopped."}),
                        "stop (already stopped)".into(),
                    );
                }
                match tauri::async_runtime::block_on(vm::stop_vm(
                    app.state::<crate::AppState>(),
                    id.to_string(),
                )) {
                    Ok(()) => (
                        200,
                        serde_json::json!({"ok": true, "id": id, "name": name, "running": false, "message": format!("Stopped {name}.")}),
                        "stop".into(),
                    ),
                    Err(e) => (
                        400,
                        serde_json::json!({"ok": false, "id": id, "error": e}),
                        "stop failed".into(),
                    ),
                }
            }
        }
        (_, p) if p.starts_with("/v1/") => (
            404,
            serde_json::json!({"ok": false, "error": "not_found"}),
            "not found".into(),
        ),
        _ => (
            405,
            serde_json::json!({"ok": false, "error": "method_not_allowed"}),
            "method not allowed".into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_and_compare_safely() {
        let a = new_token();
        let b = new_token();
        assert!(a.len() >= 64);
        assert_ne!(a, b);
        assert!(constant_time_eq(&a, &a));
        assert!(!constant_time_eq(&a, &b));
        assert!(!constant_time_eq("short", &a));
    }

    #[test]
    fn host_and_origin_guards_block_dns_rebinding() {
        let mut h = std::collections::HashMap::new();
        h.insert("host".into(), "127.0.0.1:38471".into());
        assert!(host_header_ok(&h));
        h.insert("host".into(), "localhost:38471".into());
        assert!(host_header_ok(&h));
        h.insert("host".into(), "evil.example:38471".into());
        assert!(!host_header_ok(&h));
        let mut h = std::collections::HashMap::new();
        h.insert("origin".into(), "https://evil.example".into());
        assert!(!origin_ok(&h));
        h.insert("origin".into(), "tauri://localhost".into());
        assert!(origin_ok(&h));
        h.insert("origin".into(), "http://127.0.0.1:38471".into());
        assert!(origin_ok(&h));
    }
}
