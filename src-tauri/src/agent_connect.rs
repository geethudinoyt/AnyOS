//! One-command connection of AnyOS Build to AI agent harnesses.
//!
//! Most MCP-capable agents (OpenCode, Google Antigravity, Claude Code/Desktop,
//! Cursor, VS Code, Gemini CLI, Windsurf, Codex, ...) accept a local stdio MCP
//! server described by a command and arguments. This module knows where those
//! clients keep their configuration, merges an `anyos-build` entry safely with
//! a timestamped backup, and can also print copy-paste snippets.

use crate::store;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const SERVER_NAME: &str = "anyos-build";

#[derive(Clone, Debug)]
pub struct ConnectResult {
    pub id: String,
    pub name: String,
    pub config_path: String,
    /// written | already | would_write | skipped | printed | error
    pub status: String,
    pub message: String,
    pub backup: Option<String>,
}

impl ConnectResult {
    fn json(&self) -> Value {
        json!({
            "id": self.id,
            "name": self.name,
            "config_path": self.config_path,
            "status": self.status,
            "message": self.message,
            "backup": self.backup,
        })
    }
}

fn home_dir() -> Result<PathBuf, String> {
    dirs::home_dir().ok_or_else(|| "Could not find your home folder.".to_string())
}

fn roam_dir() -> Option<PathBuf> {
    dirs::config_dir()
}

/// The stable per-user location the helper installs itself into. Agents keep
/// this absolute path in their config, so it must not depend on the current
/// checkout or build folder.
pub fn installed_helper_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        store::data_dir().join("bin").join("anyos-build.exe")
    }
    #[cfg(not(target_os = "windows"))]
    {
        store::data_dir().join("bin").join("anyos-build")
    }
}

/// Copy the currently running helper to the stable location. Returns the path.
pub fn install_helper() -> Result<PathBuf, String> {
    let dest = installed_helper_path();
    let current =
        std::env::current_exe().map_err(|e| format!("Could not find this executable: {e}"))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    let same = match (fs::canonicalize(&current), fs::canonicalize(&dest)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same {
        // Clear temp/old copies left by a previous interrupted update. Old
        // copies that are still running cannot be deleted on Windows; that is
        // fine and they will be cleaned up on a later run.
        let tmp = dest.with_extension("exe.new");
        let _ = fs::remove_file(&tmp);
        if let Some(dir) = dest.parent() {
            if let Ok(entries) = fs::read_dir(dir) {
                for entry in entries.flatten() {
                    let name = entry.file_name().to_string_lossy().to_string();
                    if name.starts_with("anyos-build.old-") && name.ends_with(".exe") {
                        let _ = fs::remove_file(entry.path());
                    }
                }
            }
        }
        // Copy beside the destination first. Windows cannot delete or
        // overwrite a running executable, but it CAN rename it. So move the
        // old helper aside (an agent session may be running `mcp` from it),
        // then put the fresh copy in its place. The running session keeps its
        // open handle and new sessions pick up the updated binary.
        fs::copy(&current, &tmp)
            .map_err(|e| format!("Could not copy the helper into {}: {e}", dest.display()))?;
        let mut old: Option<PathBuf> = None;
        if dest.exists() {
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            let old_path = dest.with_file_name(format!("anyos-build.old-{stamp}.exe"));
            match fs::rename(&dest, &old_path) {
                Ok(()) => old = Some(old_path),
                Err(_) => {
                    // The existing helper could not be moved aside. Keep using
                    // it (it is still a valid AnyOS Build) instead of breaking
                    // an agent session that is currently running it.
                    let _ = fs::remove_file(&tmp);
                    if dest.is_file() {
                        return Ok(dest);
                    }
                    return Err(format!(
                        "Could not replace the running helper at {}. Close agent sessions using AnyOS Build and try again.",
                        dest.display()
                    ));
                }
            }
        }
        if let Err(e) = fs::rename(&tmp, &dest) {
            // Put the previous helper back if the swap failed.
            if let Some(old_path) = &old {
                let _ = fs::rename(old_path, &dest);
            }
            let _ = fs::remove_file(&tmp);
            if dest.is_file() {
                return Ok(dest);
            }
            return Err(format!("Could not install {}: {e}", dest.display()));
        }
        if let Some(old_path) = old {
            // Fails harmlessly while an agent is still running the old copy.
            let _ = fs::remove_file(old_path);
        }
        return Ok(dest);
    }
    Ok(current)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClientKind {
    OpenCode,
    Antigravity,
    GeminiCli,
    ClaudeCode,
    ClaudeDesktop,
    Cursor,
    VsCode,
    Windsurf,
    Codex,
}

#[derive(Clone, Debug)]
struct ClientInfo {
    id: &'static str,
    name: &'static str,
    kind: ClientKind,
    path: Result<PathBuf, String>,
    /// Is this client installed / already configured on this PC?
    detected: bool,
}

fn clients() -> Vec<ClientInfo> {
    let home = home_dir();
    let home = home.as_ref().ok();
    let config_dir = roam_dir();
    let mut list = Vec::new();

    // OpenCode: ~/.config/opencode/opencode.json (or .jsonc)
    {
        let (path, detected) = match home {
            Some(h) => {
                let dir = h.join(".config").join("opencode");
                let json = dir.join("opencode.json");
                let jsonc = dir.join("opencode.jsonc");
                if json.exists() {
                    (Ok(json), true)
                } else if jsonc.exists() {
                    (Ok(jsonc), true)
                } else {
                    (Ok(json), dir.exists())
                }
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "opencode",
            name: "OpenCode",
            kind: ClientKind::OpenCode,
            path,
            detected,
        });
    }

    // Google Antigravity: ~/.gemini/config/mcp_config.json (shared by the app,
    // IDE and CLI). Keep a distinct path from Gemini CLI's settings.json.
    {
        let (path, detected) = match home {
            Some(h) => {
                let gem = h.join(".gemini");
                let config = gem.join("config").join("mcp_config.json");
                let legacy = h
                    .join(".gemini")
                    .join("antigravity")
                    .join("mcp_config.json");
                let dir_detected = config.exists()
                    || legacy.exists()
                    || gem.join("antigravity").is_dir()
                    || h.join(".antigravity").is_dir()
                    || h.join("AppData")
                        .join("Local")
                        .join("Programs")
                        .join("Antigravity")
                        .exists()
                    || crate::qemu::host_tool_available("antigravity")
                    || crate::qemu::host_tool_available("agy");
                let chosen = if legacy.exists() && !config.exists() && !gem.join("config").is_dir()
                {
                    legacy
                } else {
                    config
                };
                (Ok(chosen), dir_detected)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "antigravity",
            name: "Google Antigravity",
            kind: ClientKind::Antigravity,
            path,
            detected,
        });
    }

    // Gemini CLI: ~/.gemini/settings.json
    {
        let (path, detected) = match home {
            Some(h) => {
                let p = h.join(".gemini").join("settings.json");
                let is_dir = p.exists();
                (Ok(p), is_dir)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "gemini",
            name: "Gemini CLI",
            kind: ClientKind::GeminiCli,
            path,
            detected,
        });
    }

    // Claude Code (CLI): ~/.claude.json, or ~/.claude directory when present.
    {
        let (path, detected) = match home {
            Some(h) => {
                let json = h.join(".claude.json");
                let exists = json.exists() || crate::qemu::host_tool_available("claude");
                (Ok(json), exists)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "claude",
            name: "Claude Code",
            kind: ClientKind::ClaudeCode,
            path,
            detected,
        });
    }

    // Claude Desktop: %APPDATA%/Claude/claude_desktop_config.json
    {
        let (path, detected) = match &config_dir {
            Some(c) => {
                let dir = c.join("Claude");
                let p = dir.join("claude_desktop_config.json");
                let exists = p.exists();
                (Ok(p), exists)
            }
            None => (Err("Could not find your app-data folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "claude-desktop",
            name: "Claude Desktop",
            kind: ClientKind::ClaudeDesktop,
            path,
            detected,
        });
    }

    // Cursor: ~/.cursor/mcp.json
    {
        let (path, detected) = match home {
            Some(h) => {
                let p = h.join(".cursor").join("mcp.json");
                let installed = p.exists() || h.join(".cursor").is_dir();
                (Ok(p), installed)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "cursor",
            name: "Cursor",
            kind: ClientKind::Cursor,
            path,
            detected,
        });
    }

    // VS Code (user-level mcp.json): %APPDATA%/Code/User/mcp.json
    {
        let (path, detected) = match &config_dir {
            Some(c) => {
                let user = c.join("Code").join("User");
                let p = user.join("mcp.json");
                let installed = p.exists() || user.is_dir();
                (Ok(p), installed)
            }
            None => (Err("Could not find your app-data folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "vscode",
            name: "VS Code",
            kind: ClientKind::VsCode,
            path,
            detected,
        });
    }

    // Windsurf: ~/.codeium/windsurf/mcp_config.json
    {
        let (path, detected) = match home {
            Some(h) => {
                let dir = h.join(".codeium").join("windsurf");
                let p = dir.join("mcp_config.json");
                let installed = p.exists()
                    || dir.join("memories").exists()
                    || dir.join("mcp_settings.json").exists();
                (Ok(p), installed)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "windsurf",
            name: "Windsurf",
            kind: ClientKind::Windsurf,
            path,
            detected,
        });
    }

    // Codex CLI: ~/.codex/config.toml
    {
        let (path, detected) = match home {
            Some(h) => {
                let dir = h.join(".codex");
                let p = dir.join("config.toml");
                let installed = p.exists() || dir.is_dir();
                (Ok(p), installed)
            }
            None => (Err("Could not find your home folder.".into()), false),
        };
        list.push(ClientInfo {
            id: "codex",
            name: "Codex CLI",
            kind: ClientKind::Codex,
            path,
            detected,
        });
    }

    list
}

fn mcp_servers_entry(exe: &str) -> Value {
    json!({
        "command": exe,
        "args": ["mcp"]
    })
}

fn opencode_entry(exe: &str) -> Value {
    json!({
        "type": "local",
        "command": [exe, "mcp"],
        "enabled": true
    })
}

fn vscode_entry(exe: &str) -> Value {
    json!({
        "type": "stdio",
        "command": exe,
        "args": ["mcp"]
    })
}

fn codex_table(exe: &str) -> String {
    // TOML literal strings allow backslashes without escaping; a single quote
    // inside a Windows path is exceedingly rare, so fall back to an escaped
    // basic string in that case.
    let literal = if exe.contains('\'') {
        format!("\"{}\"", exe.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        format!("'{exe}'")
    };
    format!("[mcp_servers.{SERVER_NAME}]\ncommand = {literal}\nargs = [\"mcp\"]\n")
}

fn snippet_for(kind: ClientKind, exe: &str) -> String {
    match kind {
        ClientKind::OpenCode => serde_json::to_string_pretty(&json!({
            "mcp": {
                SERVER_NAME: opencode_entry(exe)
            }
        }))
        .unwrap_or_default(),
        ClientKind::VsCode => serde_json::to_string_pretty(&json!({
            "servers": {
                SERVER_NAME: vscode_entry(exe)
            }
        }))
        .unwrap_or_default(),
        ClientKind::Codex => codex_table(exe),
        _ => serde_json::to_string_pretty(&json!({
            "mcpServers": {
                SERVER_NAME: mcp_servers_entry(exe)
            }
        }))
        .unwrap_or_default(),
    }
}

fn backup_file(path: &Path) -> Result<Option<String>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let stem = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("config");
    // Two writes within the same second must never overwrite the first
    // backup; suffix until the name is free.
    let mut backup = path.with_file_name(format!("{stem}.bak-anyos-{stamp}"));
    let mut suffix = 1u32;
    while backup.exists() {
        backup = path.with_file_name(format!("{stem}.bak-anyos-{stamp}-{suffix}"));
        suffix += 1;
    }
    fs::copy(path, &backup).map_err(|e| format!("Could not back up {}: {e}", path.display()))?;
    Ok(Some(backup.display().to_string()))
}

fn read_json_object(path: &Path) -> Result<Map<String, Value>, String> {
    if !path.exists() {
        return Ok(Map::new());
    }
    let raw =
        fs::read_to_string(path).map_err(|e| format!("Could not read {}: {e}", path.display()))?;
    // Some editors (and PowerShell) write a UTF-8 BOM; serde_json rejects it.
    let raw = raw.trim_start_matches('\u{feff}');
    if raw.trim().is_empty() {
        return Ok(Map::new());
    }
    let value: Value = serde_json::from_str(raw).map_err(|e| {
        format!(
            "{} is not plain JSON ({e}). Add the printed snippet manually.",
            path.display()
        )
    })?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{} does not contain a JSON object.", path.display()))
}

/// Replace `to` with `from` in one step. On Windows a plain remove+rename can
/// leave the config missing if anything fails between the two calls, so use
/// MoveFileEx with replace + write-through. On Unix rename is already atomic.
#[cfg(target_os = "windows")]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;
    let wide = |p: &Path| -> Vec<u16> {
        p.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    };
    let a = wide(from);
    let b = wide(to);
    let ok = unsafe {
        MoveFileExW(
            a.as_ptr(),
            b.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if ok == 0 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

#[cfg(not(target_os = "windows"))]
fn replace_file(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::rename(from, to)
}

fn write_text_atomic(path: &Path, text: &str, tmp_extension: &str) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    let tmp = path.with_extension(tmp_extension);
    fs::write(&tmp, text).map_err(|e| format!("Could not write {}: {e}", path.display()))?;
    replace_file(&tmp, path).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Could not save {}: {e}", path.display())
    })
}

fn write_json_atomic(path: &Path, value: &Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    write_text_atomic(path, &(text + "\n"), "json.anyos-tmp")
}

fn write_json_client(info: &ClientInfo, exe: &str, write: bool) -> ConnectResult {
    let path = match &info.path {
        Ok(p) => p.clone(),
        Err(e) => {
            return ConnectResult {
                id: info.id.into(),
                name: info.name.into(),
                config_path: String::new(),
                status: "error".into(),
                message: e.clone(),
                backup: None,
            }
        }
    };
    let path_s = path.display().to_string();
    let fail = |message: String| ConnectResult {
        id: info.id.into(),
        name: info.name.into(),
        config_path: path_s.clone(),
        status: "error".into(),
        message,
        backup: None,
    };
    // JSONC files (OpenCode allows comments) cannot be merged safely.
    if path.extension().and_then(|e| e.to_str()) == Some("jsonc") {
        return ConnectResult {
            id: info.id.into(),
            name: info.name.into(),
            config_path: path_s,
            status: "printed".into(),
            message: "This config is JSONC; add the printed snippet manually.".into(),
            backup: None,
        };
    }
    let (container_key, entry, nested_servers) = match info.kind {
        ClientKind::OpenCode => ("mcp", opencode_entry(exe), true),
        ClientKind::VsCode => ("servers", vscode_entry(exe), false),
        _ => ("mcpServers", mcp_servers_entry(exe), false),
    };
    if !write {
        let already = if path.exists() {
            read_json_object(&path)
                .ok()
                .map(|root| match info.kind {
                    ClientKind::OpenCode => {
                        let nested = root
                            .get("mcp")
                            .and_then(|m| m.get("servers"))
                            .and_then(|s| s.get("anyos-build"));
                        let direct = root.get("mcp").and_then(|m| m.get("anyos-build"));
                        nested.or(direct).map(|v| *v == entry).unwrap_or(false)
                    }
                    ClientKind::VsCode => root
                        .get("servers")
                        .and_then(|s| s.get("anyos-build"))
                        .map(|v| *v == entry)
                        .unwrap_or(false),
                    _ => root
                        .get("mcpServers")
                        .and_then(|s| s.get("anyos-build"))
                        .map(|v| *v == entry)
                        .unwrap_or(false),
                })
                .unwrap_or(false)
        } else {
            false
        };
        return ConnectResult {
            id: info.id.into(),
            name: info.name.into(),
            config_path: path_s,
            status: if already {
                "already".into()
            } else if info.detected {
                "would_write".into()
            } else {
                "printed".into()
            },
            message: if already {
                "Already connected.".into()
            } else if info.detected {
                "Detected. Re-run with --write to add AnyOS Build.".into()
            } else {
                "Not detected. Pass --client to configure it explicitly, or copy the snippet."
                    .into()
            },
            backup: None,
        };
    }
    let mut root = match read_json_object(&path) {
        Ok(map) => map,
        Err(e) => return fail(e),
    };
    let slot: &mut Map<String, Value> = if nested_servers {
        let mcp = root
            .entry(container_key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(mcp_obj) = mcp.as_object_mut() else {
            return fail(format!(
                "The 'mcp' value in {} is not an object; add the snippet manually.",
                path.display()
            ));
        };
        // OpenCode 2.x in this environment nests entries under mcp.servers;
        // older configs place them directly under mcp. Follow whatever the
        // existing file already uses so we never break a working config.
        if mcp_obj
            .get("servers")
            .map(|v| v.is_object())
            .unwrap_or(false)
        {
            mcp_obj
                .get_mut("servers")
                .and_then(|v| v.as_object_mut())
                .expect("checked above")
        } else if mcp_obj.contains_key("servers") {
            return fail(format!(
                "The 'mcp.servers' value in {} is not an object; add the snippet manually.",
                path.display()
            ));
        } else {
            mcp_obj
        }
    } else {
        let servers = root
            .entry(container_key.to_string())
            .or_insert_with(|| Value::Object(Map::new()));
        let Some(obj) = servers.as_object_mut() else {
            return fail(format!(
                "The '{container_key}' value in {} is not an object; add the snippet manually.",
                path.display()
            ));
        };
        obj
    };
    if slot.get(SERVER_NAME).map(|v| *v == entry).unwrap_or(false) {
        return ConnectResult {
            id: info.id.into(),
            name: info.name.into(),
            config_path: path_s,
            status: "already".into(),
            message: "Already connected.".into(),
            backup: None,
        };
    }
    slot.insert(SERVER_NAME.to_string(), entry);
    let backup = match backup_file(&path) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    if let Err(e) = write_json_atomic(&path, &Value::Object(root)) {
        return fail(e);
    }
    ConnectResult {
        id: info.id.into(),
        name: info.name.into(),
        config_path: path_s,
        status: "written".into(),
        message: "Connected. Restart or reload the agent to load the AnyOS Build tools.".into(),
        backup,
    }
}

fn write_codex_client(info: &ClientInfo, exe: &str, write: bool) -> ConnectResult {
    let path = match &info.path {
        Ok(p) => p.clone(),
        Err(e) => {
            return ConnectResult {
                id: info.id.into(),
                name: info.name.into(),
                config_path: String::new(),
                status: "error".into(),
                message: e.clone(),
                backup: None,
            }
        }
    };
    let path_s = path.display().to_string();
    let fail = |message: String| ConnectResult {
        id: info.id.into(),
        name: info.name.into(),
        config_path: path_s.clone(),
        status: "error".into(),
        message,
        backup: None,
    };
    let existing = fs::read_to_string(&path).unwrap_or_default();
    let header = format!("[mcp_servers.{SERVER_NAME}]");
    let table = codex_table(exe);
    if !write {
        let already = existing.contains(table.trim_end());
        return ConnectResult {
            id: info.id.into(),
            name: info.name.into(),
            config_path: path_s,
            status: if already {
                "already".into()
            } else if info.detected {
                "would_write".into()
            } else {
                "printed".into()
            },
            message: if already {
                "Already connected.".into()
            } else if info.detected {
                "Detected. Re-run with --write to add AnyOS Build.".into()
            } else {
                "Not detected. Pass --client codex to configure it explicitly, or copy the snippet."
                    .into()
            },
            backup: None,
        };
    }
    let next = if let Some(start) = existing.find(&header) {
        // Replace an existing block up to the next table header.
        let rest = &existing[start + header.len()..];
        let end = rest
            .match_indices("\n[")
            .map(|(i, _)| start + header.len() + i + 1)
            .next()
            .unwrap_or(existing.len());
        let mut out = String::new();
        out.push_str(&existing[..start]);
        out.push_str(&table);
        if end < existing.len() {
            out.push('\n');
            out.push_str(&existing[end..]);
        }
        out
    } else {
        let mut out = existing.clone();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&table);
        out
    };
    if next == existing {
        return ConnectResult {
            id: info.id.into(),
            name: info.name.into(),
            config_path: path_s,
            status: "already".into(),
            message: "Already connected.".into(),
            backup: None,
        };
    }
    let backup = match backup_file(&path) {
        Ok(b) => b,
        Err(e) => return fail(e),
    };
    if let Err(e) = write_text_atomic(&path, &next, "toml.anyos-tmp") {
        return fail(e);
    }
    ConnectResult {
        id: info.id.into(),
        name: info.name.into(),
        config_path: path_s,
        status: "written".into(),
        message: "Connected. Restart or reload the agent to load the AnyOS Build tools.".into(),
        backup,
    }
}

fn connect_one(info: &ClientInfo, exe: &str, write: bool) -> ConnectResult {
    if info.kind == ClientKind::Codex {
        write_codex_client(info, exe, write)
    } else {
        write_json_client(info, exe, write)
    }
}

fn generic_snippets(exe: &str) -> String {
    format!(
        "MCP servers use one of these standard local stdio shapes:\n\n\
         Most clients (Claude, Cursor, Antigravity, Windsurf, Gemini CLI):\n{}\n\n\
         OpenCode:\n{}\n\n\
         VS Code:\n{}\n\n\
         Codex CLI:\n{}\n\
         Any agent without MCP can call the helper from its shell:\n  \"{exe}\" build --project <folder> --json\n  \"{exe}\" exec --project <folder> -- <command>\n",
        snippet_for(ClientKind::ClaudeCode, exe),
        snippet_for(ClientKind::OpenCode, exe),
        snippet_for(ClientKind::VsCode, exe),
        snippet_for(ClientKind::Codex, exe),
    )
}

fn print_connect_human(results: &[ConnectResult], exe: &str, write: bool) {
    println!("AnyOS Build - AI agent connection");
    println!("  Helper: {exe}");
    println!("  Tools : anyos_build, anyos_exec, anyos_env_status, anyos_env_ensure, anyos_env_stop, anyos_env_reset");
    println!();
    if results.is_empty() {
        println!("No supported agent configuration was detected automatically.");
        println!("Pass --client opencode|antigravity|claude|claude-desktop|cursor|vscode|gemini|windsurf|codex");
        println!("(or --client all with --write), or add the generic snippet below manually.");
        println!();
        println!("{}", generic_snippets(exe));
        return;
    }
    let configured: Vec<&ConnectResult> = results
        .iter()
        .filter(|r| matches!(r.status.as_str(), "written" | "already"))
        .collect();
    let pending: Vec<&ConnectResult> = results
        .iter()
        .filter(|r| matches!(r.status.as_str(), "would_write" | "printed" | "skipped"))
        .collect();
    let failed: Vec<&ConnectResult> = results.iter().filter(|r| r.status == "error").collect();
    if !configured.is_empty() {
        let all_already = configured.iter().all(|r| r.status == "already");
        let heading = if all_already {
            "Already connected"
        } else if write {
            "Configured"
        } else {
            "Connected"
        };
        println!("{heading}");
        for r in &configured {
            println!("  [ok] {} -> {}", r.name, r.config_path);
            if let Some(b) = &r.backup {
                println!("       backup: {b}");
            }
        }
        println!();
    }
    if !pending.is_empty() {
        println!(
            "{}",
            if write {
                "Needs attention"
            } else {
                "Detected (run again with --write to connect)"
            }
        );
        for r in &pending {
            println!("  [--] {} -> {}", r.name, r.config_path);
            println!("       {}", r.message);
            println!("       snippet:\n{}", snippet_for_for_id(&r.id, exe));
        }
        println!();
    }
    if !failed.is_empty() {
        println!("Could not configure");
        for r in &failed {
            println!("  [!!] {}: {}", r.name, r.message);
            println!("       snippet:\n{}", snippet_for_for_id(&r.id, exe));
        }
        println!();
    }
    if write && failed.is_empty() && pending.iter().all(|r| r.status != "would_write") {
        if !configured.is_empty() && configured.iter().any(|r| r.status == "written") {
            println!(
                "Restart or reload your agent, then ask it to build or run a Linux project with AnyOS."
            );
        } else if !configured.is_empty() {
            println!("Detected agents are already connected. Use --client <id> to add another.");
        }
        println!("Shell-only agents can run: anyos-build build --project <folder> --json");
    } else if !write {
        if pending.iter().any(|r| r.status == "would_write") {
            println!(
                "Example: anyos-build connect --write            (configure everything detected)"
            );
            println!("         anyos-build connect --client antigravity --write");
        } else if !configured.is_empty() && failed.is_empty() {
            println!(
                "Detected agents are already connected. Use --client <id> to add another, e.g."
            );
            println!("         anyos-build connect --client cursor --write");
        }
    }
}

fn snippet_for_for_id(id: &str, exe: &str) -> String {
    match id {
        "opencode" => snippet_for(ClientKind::OpenCode, exe),
        "antigravity" | "gemini" | "claude" | "claude-desktop" | "cursor" | "windsurf" => {
            snippet_for(ClientKind::ClaudeCode, exe)
        }
        "vscode" => snippet_for(ClientKind::VsCode, exe),
        "codex" => snippet_for(ClientKind::Codex, exe),
        _ => generic_snippets(exe),
    }
}

/// CLI entry for `anyos-build connect`. Returns a process exit code.
pub fn cli_connect(args: &[String]) -> i32 {
    let mut client = "auto".to_string();
    let mut write = false;
    let mut json_mode = false;
    let mut install_only = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--client" | "-c" => {
                match args.get(i + 1) {
                    Some(v) => client = v.trim().to_ascii_lowercase(),
                    None => {
                        eprintln!("--client needs a name.");
                        return 2;
                    }
                }
                i += 1;
            }
            "--write" | "-w" => write = true,
            "--json" => json_mode = true,
            "--install-only" => install_only = true,
            "help" | "--help" | "-h" => {
                println!(
                    "Usage: anyos-build connect [--client auto|all|opencode|antigravity|gemini|claude|claude-desktop|cursor|vscode|windsurf|codex] [--write] [--json]\n\
                     \n\
                     Copies anyos-build to %LOCALAPPDATA%\\AnyOS\\bin, detects installed AI agents\n\
                     and shows (or with --write, merges) the local MCP server entry for each.\n\
                     Existing config files are backed up first. No secrets are printed."
                );
                return 0;
            }
            other => {
                eprintln!("Unknown connect option: {other}");
                return 2;
            }
        }
        i += 1;
    }

    let exe = match install_helper() {
        Ok(path) => path.display().to_string(),
        Err(e) => {
            if json_mode {
                println!("{}", json!({"ok": false, "error": e}));
            } else {
                eprintln!("Could not install the helper: {e}");
            }
            return 1;
        }
    };
    if install_only {
        if json_mode {
            println!("{}", json!({"ok": true, "helper": exe}));
        } else {
            println!("Installed AnyOS Build helper at {exe}");
        }
        return 0;
    }

    let all = clients();
    let targets: Vec<&ClientInfo> = match client.as_str() {
        "auto" => {
            let detected: Vec<&ClientInfo> = all.iter().filter(|c| c.detected).collect();
            detected
        }
        "all" => all.iter().collect(),
        id => {
            let found: Vec<&ClientInfo> = all.iter().filter(|c| c.id == id).collect();
            if found.is_empty() {
                if id == "generic" {
                    if json_mode {
                        println!(
                            "{}",
                            json!({"ok": true, "helper": exe, "results": [], "snippets": {
                                "mcpServers": json!({"mcpServers": {SERVER_NAME: mcp_servers_entry(&exe)}}),
                                "opencode": json!({"mcp": {SERVER_NAME: opencode_entry(&exe)}}),
                                "vscode": json!({"servers": {SERVER_NAME: vscode_entry(&exe)}}),
                                "codex": codex_table(&exe),
                            }})
                        );
                    } else {
                        println!("{}", generic_snippets(&exe));
                    }
                    return 0;
                }
                let msg = format!(
                    "Unknown client '{id}'. Use auto, all, opencode, antigravity, gemini, claude, claude-desktop, cursor, vscode, windsurf, codex or generic."
                );
                if json_mode {
                    println!("{}", json!({"ok": false, "error": msg}));
                } else {
                    eprintln!("{msg}");
                }
                return 2;
            }
            found
        }
    };

    let results: Vec<ConnectResult> = targets
        .iter()
        .map(|info| connect_one(info, &exe, write))
        .collect();
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({
                "ok": results.iter().all(|r| r.status != "error"),
                "helper": exe,
                "write": write,
                "results": results.iter().map(ConnectResult::json).collect::<Vec<_>>(),
                "snippets": {
                    "mcpServers": json!({"mcpServers": {SERVER_NAME: mcp_servers_entry(&exe)}}),
                    "opencode": json!({"mcp": {SERVER_NAME: opencode_entry(&exe)}}),
                    "vscode": json!({"servers": {SERVER_NAME: vscode_entry(&exe)}}),
                    "codex": codex_table(&exe),
                }
            }))
            .unwrap_or_default()
        );
    } else {
        print_connect_human(&results, &exe, write);
    }
    if results.iter().any(|r| r.status == "error") {
        1
    } else {
        0
    }
}

/// Human summary of the helper's own health, used by `anyos-build doctor`.
pub fn cli_doctor(args: &[String]) -> i32 {
    let json_mode = args.iter().any(|a| a == "--json");
    let status = crate::builder::status();
    let qemu = crate::qemu::detect();
    let helper = installed_helper_path();
    let helper_installed = helper.is_file();
    let last_build = fs::read_to_string(
        store::data_dir()
            .join("builds")
            .join("results")
            .join("last.json"),
    )
    .ok()
    .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let mut blockers: Vec<String> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    if !qemu.found || qemu.qemu_img.is_none() {
        blockers.push(
            "The AnyOS engine is not installed. Open AnyOS once to finish first-run setup.".into(),
        );
    }
    if !helper_installed {
        blockers.push("The helper is not installed in %LOCALAPPDATA%\\AnyOS\\bin yet. Run `anyos-build install` or `anyos-build connect --write`.".into());
    }
    if !qemu.whpx {
        warnings.push(
            "WHPX is not available; builds will be much slower in software emulation.".into(),
        );
    }
    if !status.workbench_installed {
        warnings.push("AnyOS Workbench is not installed yet; the first build downloads it once (about 1.8 GB).".into());
    }
    let report = json!({
        "ok": blockers.is_empty(),
        "blockers": blockers,
        "warnings": warnings,
        "helper_path": helper.display().to_string(),
        "helper_installed": helper_installed,
        "engine_found": qemu.found,
        "engine_version": qemu.version,
        "whpx": qemu.whpx,
        "workbench_installed": status.workbench_installed,
        "builder": status,
        "last_build": last_build.as_ref().map(|v| json!({
            "ok": v.get("ok"),
            "job_id": v.get("job_id"),
            "project": v.get("project"),
            "recipe": v.get("recipe"),
            "error": v.get("error"),
        })),
    });
    if json_mode {
        println!(
            "{}",
            serde_json::to_string_pretty(&report).unwrap_or_default()
        );
    } else {
        println!("AnyOS Build doctor");
        println!(
            "  Helper      : {} ({})",
            helper.display(),
            if helper_installed {
                "installed"
            } else {
                "not installed in bin"
            }
        );
        println!(
            "  Engine      : {}",
            qemu.version.clone().unwrap_or_else(|| "not found".into())
        );
        println!(
            "  WHPX        : {}",
            if qemu.whpx {
                "available"
            } else {
                "unavailable (software emulation)"
            }
        );
        println!(
            "  Workbench   : {}",
            if status.workbench_installed {
                "installed"
            } else {
                "not installed (downloads once on first build)"
            }
        );
        println!(
            "  Builder VM  : {}",
            if !status.installed {
                "not created yet".to_string()
            } else if status.running && status.ssh_ready {
                "running, SSH ready".to_string()
            } else if status.running {
                "running, still booting".to_string()
            } else {
                "stopped".to_string()
            }
        );
        if let Some(job) = &status.active_job {
            println!("  Active job  : {job}");
        }
        if let Some(b) = &last_build {
            println!(
                "  Last build  : {} - {} ({})",
                b.get("job_id").and_then(|v| v.as_str()).unwrap_or("-"),
                if b.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                    "ok"
                } else {
                    "failed"
                },
                b.get("recipe").and_then(|v| v.as_str()).unwrap_or("-")
            );
        }
        if blockers.is_empty() && warnings.is_empty() {
            println!("  Status      : ready");
        } else if blockers.is_empty() {
            println!("  Status      : ready (with notes)");
            for warning in &warnings {
                println!("    - {warning}");
            }
        } else {
            println!("  Status      : not ready");
            for blocker in &blockers {
                println!("    ! {blocker}");
            }
            for warning in &warnings {
                println!("    - {warning}");
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "anyos-connect-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn info(kind: ClientKind, id: &'static str, path: &Path) -> ClientInfo {
        ClientInfo {
            id,
            name: id,
            kind,
            path: Ok(path.to_path_buf()),
            detected: true,
        }
    }

    const EXE: &str = r"C:\Users\tester\AppData\Local\AnyOS\bin\anyos-build.exe";

    #[test]
    fn mcp_servers_client_is_created_and_idempotent() {
        let dir = temp_dir("claude");
        let path = dir.join("claude_desktop_config.json");
        let c = info(ClientKind::ClaudeDesktop, "claude-desktop", &path);

        let dry = write_json_client(&c, EXE, false);
        assert_eq!(dry.status, "would_write");
        assert!(!path.exists());

        let first = write_json_client(&c, EXE, true);
        assert_eq!(first.status, "written");
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["mcpServers"]["anyos-build"]["command"], EXE);
        assert_eq!(parsed["mcpServers"]["anyos-build"]["args"][0], "mcp");

        let second = write_json_client(&c, EXE, true);
        assert_eq!(second.status, "already");
        assert!(second.backup.is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn existing_servers_are_preserved_and_backed_up() {
        let dir = temp_dir("merge");
        let path = dir.join("mcp.json");
        fs::write(
            &path,
            r#"{"mcpServers":{"other":{"command":"other.exe","args":["serve"]}},"theme":"dark"}"#,
        )
        .unwrap();
        let c = info(ClientKind::Cursor, "cursor", &path);
        let result = write_json_client(&c, EXE, true);
        assert_eq!(result.status, "written");
        assert!(result
            .backup
            .as_ref()
            .map(|b| Path::new(b).is_file())
            .unwrap_or(false));
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["theme"], "dark");
        assert_eq!(parsed["mcpServers"]["other"]["command"], "other.exe");
        assert_eq!(parsed["mcpServers"]["anyos-build"]["command"], EXE);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn opencode_existing_nested_servers_shape_is_followed() {
        let dir = temp_dir("opencode");
        let path = dir.join("opencode.json");
        fs::write(
            &path,
            r#"{"mcp":{"servers":{"browse":{"type":"local","command":["browse.exe","mcp"]}}},"provider":{}}"#,
        )
        .unwrap();
        let c = info(ClientKind::OpenCode, "opencode", &path);
        let result = write_json_client(&c, EXE, true);
        assert_eq!(result.status, "written");
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(
            parsed["mcp"]["servers"]["browse"]["command"][0],
            "browse.exe"
        );
        assert_eq!(parsed["mcp"]["servers"]["anyos-build"]["type"], "local");
        assert_eq!(parsed["mcp"]["servers"]["anyos-build"]["command"][0], EXE);
        assert_eq!(parsed["mcp"]["servers"]["anyos-build"]["command"][1], "mcp");
        assert_eq!(parsed["mcp"]["servers"]["anyos-build"]["enabled"], true);
        assert!(parsed["provider"].is_object());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn opencode_new_config_uses_the_documented_direct_mcp_shape() {
        let dir = temp_dir("opencode-new");
        let path = dir.join("opencode.json");
        let c = info(ClientKind::OpenCode, "opencode", &path);
        let result = write_json_client(&c, EXE, true);
        assert_eq!(result.status, "written");
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["mcp"]["anyos-build"]["type"], "local");
        assert!(parsed["mcp"]["anyos-build"].get("servers").is_none());
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn vscode_uses_servers_with_stdio_type() {
        let dir = temp_dir("vscode");
        let path = dir.join("mcp.json");
        let c = info(ClientKind::VsCode, "vscode", &path);
        let result = write_json_client(&c, EXE, true);
        assert_eq!(result.status, "written");
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["servers"]["anyos-build"]["type"], "stdio");
        assert_eq!(parsed["servers"]["anyos-build"]["command"], EXE);
        assert_eq!(parsed["servers"]["anyos-build"]["args"][0], "mcp");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn codex_toml_is_appended_and_updated_without_losing_other_tables() {
        let dir = temp_dir("codex");
        let path = dir.join("config.toml");
        fs::write(
            &path,
            "model = \"o4\"\n\n[mcp_servers.other]\ncommand = \"other\"\n",
        )
        .unwrap();
        let c = info(ClientKind::Codex, "codex", &path);
        let first = write_codex_client(&c, EXE, true);
        assert_eq!(first.status, "written");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("model = \"o4\""));
        assert!(text.contains("[mcp_servers.other]"));
        assert!(text.contains("[mcp_servers.anyos-build]"));
        assert!(text.contains(&format!("command = '{EXE}'")));

        let second = write_codex_client(&c, EXE, true);
        assert_eq!(second.status, "already");

        let newer = r"C:\New\anyos-build.exe";
        let third = write_codex_client(&c, newer, true);
        assert_eq!(third.status, "written");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains(&format!("command = '{newer}'")));
        assert!(!text.contains(EXE));
        assert!(text.contains("[mcp_servers.other]"));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn utf8_bom_config_is_merged_and_dry_run_detects_existing_entry() {
        let dir = temp_dir("bom");
        let path = dir.join("mcp.json");
        fs::write(
            &path,
            "\u{feff}{\"mcpServers\":{\"other\":{\"command\":\"other\"}}}",
        )
        .unwrap();
        let c = info(ClientKind::ClaudeDesktop, "claude-desktop", &path);
        let dry = write_json_client(&c, EXE, false);
        assert_eq!(dry.status, "would_write");
        let written = write_json_client(&c, EXE, true);
        assert_eq!(written.status, "written");
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["mcpServers"]["other"]["command"], "other");
        assert_eq!(parsed["mcpServers"]["anyos-build"]["command"], EXE);
        let dry_again = write_json_client(&c, EXE, false);
        assert_eq!(dry_again.status, "already");
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn snippets_contain_the_helper_and_mcp_args() {
        for kind in [
            ClientKind::ClaudeCode,
            ClientKind::OpenCode,
            ClientKind::VsCode,
            ClientKind::Codex,
            ClientKind::Antigravity,
        ] {
            let snippet = snippet_for(kind, EXE);
            assert!(snippet.contains("mcp"), "{snippet}");
        }
        let codex = snippet_for(ClientKind::Codex, EXE);
        assert!(codex.contains("[mcp_servers.anyos-build]"));
        assert!(codex.contains("args = [\"mcp\"]"));
    }

    #[test]
    fn rapid_updates_keep_distinct_backups_and_replace_the_entry_atomically() {
        let dir = temp_dir("backups");
        let path = dir.join("mcp.json");
        fs::write(&path, r#"{"mcpServers":{"other":{"command":"other"}}}"#).unwrap();
        let c = info(ClientKind::Cursor, "cursor", &path);
        let first = write_json_client(&c, EXE, true);
        assert_eq!(first.status, "written");
        let second = write_json_client(&c, r"C:\Other\anyos-build.exe", true);
        assert_eq!(second.status, "written");
        let b1 = first.backup.expect("first backup");
        let b2 = second.backup.expect("second backup");
        assert_ne!(b1, b2, "two backups must not collide");
        assert!(Path::new(&b1).is_file() && Path::new(&b2).is_file());
        let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(parsed["mcpServers"]["other"]["command"], "other");
        assert_eq!(
            parsed["mcpServers"]["anyos-build"]["command"],
            r"C:\Other\anyos-build.exe"
        );
        // No temp file should be left beside the config.
        assert!(!dir.join("mcp.json.anyos-tmp").exists());
        let _ = fs::remove_dir_all(dir);
    }
}
