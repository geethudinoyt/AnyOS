//! Editor Remote-SSH helper (item 129): detect VS Code, Cursor and Zed on
//! Windows, generate a managed Remote-SSH block in `~/.ssh/config` for every
//! AnyOS machine, install the Remote-SSH extension when supported, and open a
//! machine in the chosen editor.

use crate::{audit, keys, store};
use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

const BLOCK_START: &str = "# >>> AnyOS Remote-SSH (managed by AnyOS) >>>";
const BLOCK_END: &str = "# <<< AnyOS Remote-SSH (managed by AnyOS) <<<";
const REMOTE_SSH_EXT: &str = "ms-vscode-remote.remote-ssh";

#[derive(Serialize, Clone, Debug)]
pub struct EditorInfo {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub cli_path: Option<String>,
    pub app_path: Option<String>,
    pub supports_extension: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct RemoteSshHost {
    pub vm_id: String,
    pub name: String,
    pub alias: String,
    pub port: u16,
    pub user: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct RemoteSshInfo {
    pub config_path: String,
    pub exists: bool,
    pub hosts: Vec<RemoteSshHost>,
    pub block: String,
}

fn first_file(candidates: Vec<PathBuf>) -> Option<PathBuf> {
    candidates.into_iter().find(|p| p.is_file())
}

fn local_appdata() -> Option<PathBuf> {
    std::env::var("LOCALAPPDATA").ok().map(PathBuf::from)
}

fn find_editors() -> Vec<EditorInfo> {
    let local = local_appdata();
    let mut vscode_cli = Vec::new();
    let mut vscode_app = Vec::new();
    if let Some(base) = &local {
        vscode_cli.push(base.join("Programs/Microsoft VS Code/bin/code.cmd"));
        vscode_app.push(base.join("Programs/Microsoft VS Code/Code.exe"));
    }
    if let Ok(pf) = std::env::var("ProgramFiles") {
        vscode_cli.push(PathBuf::from(&pf).join("Microsoft VS Code/bin/code.cmd"));
        vscode_app.push(PathBuf::from(&pf).join("Microsoft VS Code/Code.exe"));
    }
    let vscode_cli = first_file(vscode_cli);
    let vscode_app = first_file(vscode_app);

    let mut cursor_cli = Vec::new();
    let mut cursor_app = Vec::new();
    if let Some(base) = &local {
        cursor_cli.push(base.join("Programs/cursor/resources/app/bin/cursor.cmd"));
        cursor_cli.push(base.join("Programs/Cursor/resources/app/bin/cursor.cmd"));
        cursor_app.push(base.join("Programs/cursor/Cursor.exe"));
        cursor_app.push(base.join("Programs/Cursor/Cursor.exe"));
    }
    let cursor_cli = first_file(cursor_cli);
    let cursor_app = first_file(cursor_app);

    let mut zed_app = Vec::new();
    if let Some(base) = &local {
        zed_app.push(base.join("Programs/Zed/zed.exe"));
        zed_app.push(base.join("Programs/Zed/bin/zed.exe"));
    }
    let zed_app = first_file(zed_app);

    vec![
        EditorInfo {
            id: "vscode".into(),
            name: "VS Code".into(),
            installed: vscode_cli.is_some() || vscode_app.is_some(),
            cli_path: vscode_cli.map(|p| p.display().to_string()),
            app_path: vscode_app.map(|p| p.display().to_string()),
            supports_extension: true,
        },
        EditorInfo {
            id: "cursor".into(),
            name: "Cursor".into(),
            installed: cursor_cli.is_some() || cursor_app.is_some(),
            cli_path: cursor_cli.map(|p| p.display().to_string()),
            app_path: cursor_app.map(|p| p.display().to_string()),
            supports_extension: true,
        },
        EditorInfo {
            id: "zed".into(),
            name: "Zed".into(),
            installed: zed_app.is_some(),
            cli_path: None,
            app_path: zed_app.map(|p| p.display().to_string()),
            supports_extension: false,
        },
    ]
}

#[tauri::command]
pub fn editor_status() -> Vec<EditorInfo> {
    find_editors()
}

fn slug(text: &str, fallback: &str) -> String {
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
        if out.len() >= 32 {
            break;
        }
    }
    let out = out.trim_matches('-').to_string();
    if out.is_empty() {
        fallback.into()
    } else {
        out
    }
}

fn build_hosts() -> Vec<RemoteSshHost> {
    let mut used: Vec<String> = Vec::new();
    let mut hosts = Vec::new();
    for rec in store::list().into_iter().filter(|r| !r.builder) {
        let mut alias = format!("anyos-{}", slug(&rec.name, "machine"));
        if used.contains(&alias) {
            let short = &rec.id[..8.min(rec.id.len())];
            alias = format!("{alias}-{short}");
        }
        used.push(alias.clone());
        let user = rec.user();
        hosts.push(RemoteSshHost {
            vm_id: rec.id,
            name: rec.name,
            alias,
            port: rec.ssh_port,
            user,
        });
    }
    hosts
}

fn key_path_string() -> String {
    keys::private_key_path()
        .display()
        .to_string()
        .replace('\\', "/")
}

fn render_block(hosts: &[RemoteSshHost]) -> String {
    let key = key_path_string();
    let mut out = String::new();
    out.push_str(BLOCK_START);
    out.push('\n');
    if hosts.is_empty() {
        out.push_str("# No AnyOS machines yet - create one in the Library first.\n");
    }
    for host in hosts {
        out.push_str(&format!("Host {}\n", host.alias));
        out.push_str("    HostName 127.0.0.1\n");
        out.push_str(&format!("    Port {}\n", host.port));
        out.push_str(&format!("    User {}\n", host.user));
        out.push_str(&format!("    IdentityFile \"{}\"\n", key));
        out.push_str("    IdentitiesOnly yes\n");
        out.push_str("    StrictHostKeyChecking no\n");
        out.push_str("    UserKnownHostsFile NUL\n");
        out.push_str("    ServerAliveInterval 30\n");
    }
    out.push_str(BLOCK_END);
    out.push('\n');
    out
}

fn merge_config(existing: &str, block: &str) -> String {
    if let Some(start) = existing.find(BLOCK_START) {
        if let Some(rel_end) = existing[start..].find(BLOCK_END) {
            let end = start + rel_end + BLOCK_END.len();
            let after = existing[end..]
                .strip_prefix('\n')
                .unwrap_or(&existing[end..]);
            let before = existing[..start].trim_end_matches('\n');
            let mut merged = String::new();
            if !before.is_empty() {
                merged.push_str(before);
                merged.push_str("\n\n");
            }
            merged.push_str(block);
            if !after.trim().is_empty() {
                merged.push('\n');
                merged.push_str(after);
            }
            return merged;
        }
    }
    let trimmed = existing.trim_end();
    if trimmed.is_empty() {
        block.to_string()
    } else {
        format!("{trimmed}\n\n{block}")
    }
}

fn ssh_config_path() -> PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".ssh")
        .join("config")
}

fn info_from_hosts(hosts: Vec<RemoteSshHost>, block: String) -> RemoteSshInfo {
    let path = ssh_config_path();
    RemoteSshInfo {
        config_path: path.display().to_string(),
        exists: path.is_file(),
        hosts,
        block,
    }
}

#[tauri::command]
pub fn remote_ssh_info() -> RemoteSshInfo {
    let hosts = build_hosts();
    let block = render_block(&hosts);
    info_from_hosts(hosts, block)
}

/// Write or update the managed AnyOS block in `~/.ssh/config`, keeping all
/// other host entries untouched and saving a one-time `.anyos.bak` copy.
#[tauri::command]
pub fn write_remote_ssh_config() -> Result<RemoteSshInfo, String> {
    let path = ssh_config_path();
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create the .ssh folder: {e}"))?;
    }
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let hosts = build_hosts();
    let block = render_block(&hosts);
    let merged = merge_config(&existing, &block);
    if merged != existing {
        if !existing.trim().is_empty() && path.is_file() {
            let backup = path.with_file_name("config.anyos.bak");
            if !backup.exists() {
                let _ = std::fs::write(&backup, &existing);
            }
        }
        std::fs::write(&path, merged).map_err(|e| format!("Could not write ~/.ssh/config: {e}"))?;
        audit::record(
            "editor.ssh_config",
            &format!(
                "Updated {} with {} AnyOS Remote-SSH host(s)",
                path.display(),
                hosts.len()
            ),
        );
    }
    Ok(info_from_hosts(hosts, block))
}

fn editor_by_id(id: &str) -> Option<EditorInfo> {
    find_editors().into_iter().find(|e| e.id == id)
}

fn run_cli(cli: &str, args: &[String]) -> Result<String, String> {
    let output = Command::new("cmd")
        .arg("/C")
        .arg(cli)
        .args(args)
        .output()
        .map_err(|e| format!("Could not start the editor command: {e}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if output.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

/// Install the VS Code / Cursor Remote-SSH extension from the editor's own
/// extension command.
#[tauri::command]
pub fn install_editor_remote_extension(editor_id: String) -> Result<String, String> {
    let Some(editor) = editor_by_id(&editor_id) else {
        return Err("Unknown editor.".into());
    };
    if !editor.installed {
        return Err(format!("{} is not installed on this PC yet.", editor.name));
    }
    if !editor.supports_extension {
        return Err(format!(
            "{} connects to SSH remotes itself and does not need a Remote-SSH extension. Use Open in {}.",
            editor.name, editor.name
        ));
    }
    let cli = editor
        .cli_path
        .as_deref()
        .ok_or_else(|| format!("{}'s command-line helper was not found.", editor.name))?;
    let out = run_cli(
        cli,
        &[
            "--install-extension".into(),
            REMOTE_SSH_EXT.into(),
            "--force".into(),
        ],
    )?;
    audit::record(
        "editor.extension",
        &format!("Installed {REMOTE_SSH_EXT} for {}", editor.name),
    );
    let last = out
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("Remote-SSH extension installed");
    Ok(format!("{}: {last}", editor.name))
}

/// Open a machine's home / AnyOS folder / Projects folder in an installed
/// editor using Remote-SSH.
#[tauri::command]
pub fn open_in_editor(
    vm_id: String,
    editor_id: String,
    target: Option<String>,
) -> Result<String, String> {
    let Some(editor) = editor_by_id(&editor_id) else {
        return Err("Unknown editor.".into());
    };
    if !editor.installed {
        return Err(format!(
            "{} is not installed on this PC. Install it first, then try again.",
            editor.name
        ));
    }
    let rec = store::load(&vm_id).map_err(|e| e.to_string())?;
    // Always refresh the SSH config so the port and key stay current.
    let info = write_remote_ssh_config()?;
    let host = info
        .hosts
        .iter()
        .find(|h| h.vm_id == vm_id)
        .ok_or("This machine has no Remote-SSH entry.")?;
    let user = rec.user();
    let remote_path = match target.as_deref().unwrap_or("anyos") {
        "home" => format!("/home/{user}"),
        "projects" => format!("/home/{user}/AnyOS/Projects"),
        _ => format!("/home/{user}/AnyOS"),
    };
    match editor.id.as_str() {
        "vscode" | "cursor" => {
            let cli = editor
                .cli_path
                .as_deref()
                .ok_or_else(|| format!("{}'s command-line helper was not found.", editor.name))?;
            let remote = format!("ssh-remote+{}", host.alias);
            Command::new("cmd")
                .arg("/C")
                .arg(cli)
                .args(["--remote", &remote, &remote_path])
                .spawn()
                .map_err(|e| format!("Could not open {}: {e}", editor.name))?;
        }
        "zed" => {
            let app = editor
                .app_path
                .as_deref()
                .ok_or("Zed's executable was not found.")?;
            let url = format!("ssh://{}@127.0.0.1:{}{}", user, host.port, remote_path);
            Command::new(app)
                .arg(&url)
                .spawn()
                .map_err(|e| format!("Could not open Zed: {e}"))?;
        }
        _ => return Err("Unsupported editor.".into()),
    }
    audit::record(
        "editor.open",
        &format!(
            "Opened {} on {} in {} via Remote-SSH",
            remote_path, rec.name, editor.name
        ),
    );
    Ok(format!(
        "Opening {} on {} in {} (SSH host {}).",
        remote_path, rec.name, editor.name, host.alias
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ssh_block_lists_each_machine_and_is_idempotent() {
        let hosts = vec![
            RemoteSshHost {
                vm_id: "1".into(),
                name: "My Linux PC".into(),
                alias: "anyos-my-linux-pc".into(),
                port: 54637,
                user: "anyos".into(),
            },
            RemoteSshHost {
                vm_id: "2".into(),
                name: "Test Box".into(),
                alias: "anyos-test-box".into(),
                port: 2222,
                user: "tester".into(),
            },
        ];
        let block = render_block(&hosts);
        assert!(block.contains("Host anyos-my-linux-pc"));
        assert!(block.contains("Port 54637"));
        assert!(block.contains("User tester"));
        assert!(block.contains("HostName 127.0.0.1"));
        assert!(block.contains("UserKnownHostsFile NUL"));

        let existing = "Host github.com\n  User git\n";
        let once = merge_config(existing, &block);
        assert!(once.contains("Host github.com"));
        assert_eq!(once.matches(BLOCK_START).count(), 1);
        assert!(once.contains("Host anyos-test-box"));

        let second = merge_config(&once, &block);
        assert_eq!(second.matches(BLOCK_START).count(), 1);
        assert_eq!(second.matches("Host github.com").count(), 1);
        assert!(second.contains("Host anyos-my-linux-pc"));
    }

    #[test]
    fn slugs_are_safe_ssh_aliases() {
        assert_eq!(slug("My Linux PC!", "m"), "my-linux-pc");
        assert_eq!(slug("", "machine"), "machine");
        assert!(slug(&"a b ".repeat(30), "m").len() <= 32);
    }
}
