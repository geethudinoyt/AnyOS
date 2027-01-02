//! Files and sharing tools (items 53/111, 62, 67, 75):
//!   * a real file browser for a running machine over SSH (list, preview text,
//!     new folder, rename, delete, upload, download) - writes are confined to
//!     the Linux account's home folder;
//!   * guest extras installed at boot: the "Send to PC" Thunar right-click
//!     action that copies files into `~/AnyOS/From Linux`;
//!   * the offline-practice network policy (nftables) applied inside Linux;
//!   * copying files from one machine's shared folder into another machine.

use crate::{agent, audit, qemu, store, vm};
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;

fn b64(text: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(text.as_bytes())
}

fn py_arg(text: &str) -> String {
    format!(
        "base64.b64decode('{}').decode('utf-8', 'replace')",
        b64(text)
    )
}

/// Run a short Python program inside the guest through SSH. The program is
/// sent base64-encoded so quoting can never break; stdin can carry file bytes
/// for uploads and stdout returns the program's output (raw bytes for
/// downloads). A non-zero exit with `ANYOS_ERR <message>` becomes Err(message).
fn ssh_py(port: u16, user: &str, program: &str, input: Option<&[u8]>) -> Result<Vec<u8>, String> {
    let key = crate::keys::private_key_path();
    if !key.exists() {
        return Err("The AnyOS SSH key is missing. Restart AnyOS so setup can repair it.".into());
    }
    // Single quotes on the Windows side need no escaping and the remote shell
    // treats them literally, so the base64 payload can never be re-parsed.
    let remote = format!(
        "python3 -c 'import base64;exec(base64.b64decode(\"{}\").decode(\"utf-8\"))'",
        b64(program)
    );
    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-i",
        &key.display().to_string(),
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
        "ConnectTimeout=8",
        "-T",
        &format!("{user}@127.0.0.1"),
        &remote,
    ]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Could not start SSH: {e}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        if let Some(bytes) = input {
            stdin
                .write_all(bytes)
                .map_err(|e| format!("Could not send the file to Linux: {e}"))?;
        }
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("SSH did not finish: {e}"))?;
    if out.status.success() {
        return Ok(out.stdout);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let line = stdout
        .lines()
        .rev()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .trim();
    let msg = line.strip_prefix("ANYOS_ERR ").unwrap_or(line).to_string();
    if !msg.is_empty() {
        return Err(msg);
    }
    let err = String::from_utf8_lossy(&out.stderr);
    let lines: Vec<&str> = err
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("Warning: Permanently added"))
        .collect();
    let tail: Vec<String> = lines
        .iter()
        .rev()
        .take(2)
        .rev()
        .map(|l| l.chars().take(220).collect::<String>())
        .collect();
    Err(if tail.is_empty() {
        "The file operation failed inside Linux.".into()
    } else {
        tail.join(" ")
    })
}

const PY_PRELUDE: &str = r#"import os, sys, json, base64, shutil
HOME = os.path.realpath(os.path.expanduser("~"))
def arg(name):
    return base64.b64decode(name).decode("utf-8", "replace")
def resolve(raw):
    return os.path.realpath(os.path.expanduser(raw))
def in_home(p):
    return p == HOME or p.startswith(HOME + os.sep)
def fail(msg):
    print("ANYOS_ERR " + msg)
    raise SystemExit(1)
def ok(payload=None):
    print("ANYOS_OK" + ("" if payload is None else " " + json.dumps(payload)))
    raise SystemExit(0)
"#;

fn require_running(id: &str, what: &str) -> Result<(u16, String, store::VmRecord), String> {
    let rec = store::load(id).map_err(|e| e.to_string())?;
    if !vm::record_alive(&rec) || !vm::ssh_ready(rec.ssh_port) {
        return Err(format!(
            "Start the machine first — {what} only works while Linux is running."
        ));
    }
    let port = rec.ssh_port;
    let user = rec.user();
    Ok((port, user, rec))
}

// ---------------------------------------------------------------------------
// Built-in file browser (item 62)
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GuestEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_link: bool,
    pub size: u64,
    pub mtime: i64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GuestListing {
    pub path: String,
    pub parent: Option<String>,
    pub entries: Vec<GuestEntry>,
    pub truncated: bool,
}

/// List a folder inside the running machine (default: the Linux home folder).
#[tauri::command]
pub async fn guest_list_dir(id: String, path: Option<String>) -> Result<GuestListing, String> {
    let (port, user, _) = require_running(&id, "browsing its files")?;
    let raw = path.unwrap_or_else(|| "~".into());
    tauri::async_runtime::spawn_blocking(move || list_dir_inner(port, &user, &raw))
        .await
        .map_err(|e| e.to_string())?
}

fn list_dir_inner(port: u16, user: &str, raw: &str) -> Result<GuestListing, String> {
    let program = format!(
        r#"{PY_PRELUDE}
raw = {path}
path = resolve(raw.strip() or "~")
if not os.path.isdir(path):
    fail("That folder does not exist inside Linux.")
entries = []
truncated = False
try:
    with os.scandir(path) as it:
        for e in it:
            try:
                st = e.stat(follow_symlinks=False)
                is_dir = e.is_dir(follow_symlinks=True)
                entries.append({{"name": e.name, "path": os.path.join(path, e.name), "is_dir": bool(is_dir), "is_link": e.is_symlink(), "size": 0 if is_dir else int(st.st_size), "mtime": int(st.st_mtime)}})
            except OSError:
                pass
except PermissionError:
    fail("Permission denied — Linux will not let this account read that folder.")
entries.sort(key=lambda x: (not x["is_dir"], x["name"].lower()))
if len(entries) > 500:
    entries = entries[:500]
    truncated = True
parent = os.path.dirname(path) if path != "/" else None
ok({{"path": path, "parent": parent, "entries": entries, "truncated": truncated}})
"#,
        path = py_arg(raw)
    );
    let out = ssh_py(port, user, &program, None)?;
    let text = String::from_utf8_lossy(&out);
    let line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("ANYOS_OK ").map(str::to_string))
        .ok_or("Linux did not return a folder listing.")?;
    serde_json::from_str::<GuestListing>(&line).map_err(|e| format!("Bad folder listing: {e}"))
}

#[derive(Serialize, Clone, Debug)]
pub struct GuestFilePreview {
    pub path: String,
    pub size: u64,
    pub binary: bool,
    pub truncated: bool,
    pub text: String,
    pub message: Option<String>,
}

/// Preview the first 64 KB of a text file inside the machine. Binary files
/// are reported as such instead of being shown as garbage.
#[tauri::command]
pub async fn guest_read_file(id: String, path: String) -> Result<GuestFilePreview, String> {
    let (port, user, _) = require_running(&id, "reading its files")?;
    tauri::async_runtime::spawn_blocking(move || read_file_inner(port, &user, &path))
        .await
        .map_err(|e| e.to_string())?
}

fn read_file_inner(port: u16, user: &str, raw: &str) -> Result<GuestFilePreview, String> {
    let program = format!(
        r#"{PY_PRELUDE}
path = resolve({path})
if not os.path.isfile(path):
    fail("That file does not exist inside Linux.")
size = os.path.getsize(path)
try:
    with open(path, "rb") as f:
        data = f.read(65536)
except PermissionError:
    fail("Permission denied — Linux will not let this account read that file.")
binary = b"\x00" in data[:4096]
print("ANYOS_OK " + json.dumps({{"path": path, "size": size, "binary": binary, "truncated": size > len(data)}}))
print("ANYOS_DATA " + base64.b64encode(data).decode())
"#,
        path = py_arg(raw)
    );
    let out = ssh_py(port, user, &program, None)?;
    let text = String::from_utf8_lossy(&out);
    let meta_line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("ANYOS_OK ").map(str::to_string))
        .ok_or("Linux did not return file details.")?;
    let meta: serde_json::Value =
        serde_json::from_str(&meta_line).map_err(|e| format!("Bad file details: {e}"))?;
    let data_line = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("ANYOS_DATA "))
        .unwrap_or("");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data_line.trim())
        .unwrap_or_default();
    let binary = meta
        .get("binary")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let size = meta.get("size").and_then(|v| v.as_u64()).unwrap_or(0);
    let truncated = meta
        .get("truncated")
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let path = meta
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or(raw)
        .to_string();
    let message = if binary {
        Some(format!(
            "This looks like a binary file ({:.1} MB). Download it to open it on Windows.",
            size as f64 / 1_048_576.0
        ))
    } else if truncated {
        Some("Showing the first 64 KB. Download the file to see all of it.".into())
    } else {
        None
    };
    Ok(GuestFilePreview {
        path,
        size,
        binary,
        truncated,
        text: if binary {
            String::new()
        } else {
            String::from_utf8_lossy(&bytes).to_string()
        },
        message,
    })
}

fn parse_ok_line(out: &[u8]) -> Result<(), String> {
    let text = String::from_utf8_lossy(out);
    if text.lines().any(|l| l.trim().starts_with("ANYOS_OK")) {
        Ok(())
    } else {
        Err("Linux did not confirm the file operation.".into())
    }
}

/// Create a folder inside the machine (within the Linux home folder).
#[tauri::command]
pub async fn guest_mkdir(id: String, path: String) -> Result<(), String> {
    let (port, user, _) = require_running(&id, "changing its files")?;
    tauri::async_runtime::spawn_blocking(move || {
        let program = format!(
            r#"{PY_PRELUDE}
p = resolve({path})
if not in_home(p) or p == HOME:
    fail("Folders can only be created inside the Linux home folder.")
if os.path.exists(p):
    fail("An item with that name already exists here.")
try:
    os.makedirs(p)
except OSError as exc:
    fail("Could not create the folder: " + str(exc))
ok()
"#,
            path = py_arg(&path)
        );
        parse_ok_line(&ssh_py(port, &user, &program, None)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Rename or move a file/folder inside the Linux home folder.
#[tauri::command]
pub async fn guest_rename(id: String, from: String, to: String) -> Result<(), String> {
    let (port, user, _) = require_running(&id, "changing its files")?;
    tauri::async_runtime::spawn_blocking(move || {
        let program = format!(
            r#"{PY_PRELUDE}
src = resolve({from})
dst = resolve({to})
if src == HOME or dst == HOME:
    fail("The home folder itself cannot be renamed.")
if not in_home(src) or not in_home(dst):
    fail("Items can only be renamed inside the Linux home folder.")
if not os.path.exists(src):
    fail("The original item no longer exists.")
if os.path.exists(dst):
    fail("An item with that name already exists there.")
try:
    os.rename(src, dst)
except OSError as exc:
    fail("Could not rename the item: " + str(exc))
ok()
"#,
            from = py_arg(&from),
            to = py_arg(&to)
        );
        parse_ok_line(&ssh_py(port, &user, &program, None)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Delete a file or folder inside the Linux home folder (folders recursively;
/// the UI asks first).
#[tauri::command]
pub async fn guest_delete(id: String, path: String) -> Result<(), String> {
    let (port, user, _) = require_running(&id, "changing its files")?;
    tauri::async_runtime::spawn_blocking(move || {
        let program = format!(
            r#"{PY_PRELUDE}
p = resolve({path})
if p == HOME or not in_home(p):
    fail("Only items inside the Linux home folder can be deleted from here.")
if not os.path.lexists(p):
    fail("That item no longer exists.")
try:
    if os.path.isdir(p) and not os.path.islink(p):
        shutil.rmtree(p)
    else:
        os.remove(p)
except OSError as exc:
    fail("Could not delete the item: " + str(exc))
ok()
"#,
            path = py_arg(&path)
        );
        parse_ok_line(&ssh_py(port, &user, &program, None)?)
    })
    .await
    .map_err(|e| e.to_string())?
}

const MAX_TRANSFER_BYTES: u64 = 256 * 1024 * 1024;

/// Upload a file from Windows into a folder inside the machine.
#[tauri::command]
pub async fn guest_upload_file(
    id: String,
    local_path: String,
    guest_dir: String,
) -> Result<String, String> {
    let (port, user, _) = require_running(&id, "uploading files")?;
    tauri::async_runtime::spawn_blocking(move || -> Result<String, String> {
        let local = PathBuf::from(&local_path);
        let meta = std::fs::metadata(&local)
            .map_err(|e| format!("Could not read the file on Windows: {e}"))?;
        if !meta.is_file() {
            return Err("Only files can be uploaded (not folders).".into());
        }
        if meta.len() > MAX_TRANSFER_BYTES {
            return Err("Files up to 256 MB can be uploaded from here.".into());
        }
        let name = local
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or("That file name cannot be used inside Linux.")?;
        let bytes = std::fs::read(&local).map_err(|e| format!("Could not read the file: {e}"))?;
        let program = format!(
            r#"{PY_PRELUDE}
folder = resolve({dir})
name = {name}
if "/" in name or "\\" in name or name in ("", ".", ".."):
    fail("That file name cannot be used inside Linux.")
if not in_home(folder) or not os.path.isdir(folder):
    fail("Uploads can only go into an existing folder inside the Linux home folder.")
target = os.path.join(folder, name)
data = sys.stdin.buffer.read()
if len(data) > {limit}:
    fail("The file is larger than the 256 MB upload limit.")
try:
    with open(target, "wb") as f:
        f.write(data)
    os.chmod(target, 0o644)
except OSError as exc:
    fail("Could not write the file: " + str(exc))
ok({{"path": target, "size": len(data)}})
"#,
            dir = py_arg(&guest_dir),
            name = py_arg(name),
            limit = MAX_TRANSFER_BYTES,
        );
        let out = ssh_py(port, &user, &program, Some(&bytes))?;
        parse_ok_line(&out)?;
        Ok(format!(
            "{name} uploaded to {guest_dir} ({:.1} KB)",
            bytes.len() as f64 / 1024.0
        ))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Download a file from the machine to a path chosen on Windows. Returns the
/// number of bytes written.
#[tauri::command]
pub async fn guest_download_file(
    id: String,
    guest_path: String,
    local_path: String,
) -> Result<u64, String> {
    let (port, user, _) = require_running(&id, "downloading files")?;
    tauri::async_runtime::spawn_blocking(move || -> Result<u64, String> {
        let program = format!(
            r#"{PY_PRELUDE}
path = resolve({path})
if not os.path.isfile(path):
    fail("That file does not exist inside Linux.")
if os.path.getsize(path) > {limit}:
    fail("Files up to 256 MB can be downloaded from here.")
try:
    with open(path, "rb") as f:
        sys.stdout.buffer.write(f.read())
    sys.stdout.buffer.flush()
except PermissionError:
    fail("Permission denied — Linux will not let this account read that file.")
except OSError as exc:
    fail("Could not read the file: " + str(exc))
"#,
            path = py_arg(&guest_path),
            limit = MAX_TRANSFER_BYTES
        );
        let bytes = ssh_py(port, &user, &program, None)?;
        let target = PathBuf::from(&local_path);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(&target, &bytes)
            .map_err(|e| format!("Could not save the file on Windows: {e}"))?;
        Ok(bytes.len() as u64)
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// "Send to PC" right-click action inside Xfce (item 67)
// ---------------------------------------------------------------------------

/// Install (idempotently) the `anyos-send-to-pc` helper and its Thunar custom
/// action inside the guest. Runs in the background after a normal start.
pub fn install_guest_extras(ssh_port: u16, user: &str) {
    let script = r#"set +e
if ! command -v python3 >/dev/null 2>&1; then echo ANYOS_EXTRAS_SKIP no python3; exit 0; fi
sudo -n tee /usr/local/bin/anyos-send-to-pc >/dev/null <<'ANYOS_S2P_EOF'
#!/bin/sh
# AnyOS: Send to PC - copies the selected files into ~/AnyOS/From Linux so
# they sync to Windows (the AnyOS shared folder).
DEST="$HOME/AnyOS/From Linux"
mkdir -p "$DEST" || exit 1
ok=0; fail=0
for src in "$@"; do
  [ -e "$src" ] || { fail=$((fail+1)); continue; }
  name=$(basename "$src")
  target="$DEST/$name"
  if [ -e "$target" ]; then
    stem="${name%.*}"; ext=""
    [ "$stem" != "$name" ] && ext=".${name##*.}"
    target="$DEST/${stem} $(date +%H%M%S)${ext}"
  fi
  if cp -r "$src" "$target" 2>/dev/null; then ok=$((ok+1)); else fail=$((fail+1)); fi
done
if command -v notify-send >/dev/null 2>&1 && [ "$ok" -gt 0 ]; then
  notify-send -a AnyOS "Sent to Windows" "$ok item(s) copied to ~/AnyOS/From Linux" >/dev/null 2>&1 || true
fi
echo "ANYOS_SEND_TO_PC ok=$ok fail=$fail"
[ "$fail" -eq 0 ]
ANYOS_S2P_EOF
sudo -n chmod 0755 /usr/local/bin/anyos-send-to-pc
mkdir -p "$HOME/.config/Thunar"
python3 - <<'ANYOS_UCA_PY'
import os
import xml.etree.ElementTree as ET
path = os.path.expanduser("~/.config/Thunar/uca.xml")
name = "Send to PC (AnyOS)"
tree = None
if os.path.exists(path):
    try:
        tree = ET.parse(path)
    except Exception:
        tree = None
if tree is None:
    tree = ET.ElementTree(ET.Element("actions"))
root = tree.getroot()
exists = any((a.findtext("name") or "").strip() == name for a in root.findall("action"))
if not exists:
    action = ET.SubElement(root, "action")
    ET.SubElement(action, "icon").text = "folder-remote"
    ET.SubElement(action, "name").text = name
    ET.SubElement(action, "unique-id").text = "anyos-send-to-pc-1"
    ET.SubElement(action, "command").text = "/usr/local/bin/anyos-send-to-pc %F"
    ET.SubElement(action, "description").text = "Copy the selected files to Windows (AnyOS shared folder)"
    ET.SubElement(action, "patterns").text = "*"
    for flag in ("other-files", "directories", "audio-files", "image-files", "text-files", "video-files"):
        ET.SubElement(action, flag).text = "true"
    os.makedirs(os.path.dirname(path), exist_ok=True)
    tree.write(path, encoding="utf-8", xml_declaration=True)
    print("ANYOS_UCA_ADDED")
else:
    print("ANYOS_UCA_PRESENT")
ANYOS_UCA_PY
# Screenshot watcher (item 68): new PNG/JPG files under ~/Pictures are copied
# into ~/AnyOS/Screenshots, which syncs to Windows and is auto-exported into
# Pictures\AnyOS by the host.
mkdir -p "$HOME/.local/bin" "$HOME/.config/autostart"
cat > "$HOME/.local/bin/anyos-screenshot-sync" <<'ANYOS_SHOT_PY'
#!/usr/bin/env python3
import os, shutil, time
HOME = os.path.expanduser("~")
PICS = os.path.join(HOME, "Pictures")
DEST = os.path.join(HOME, "AnyOS", "Screenshots")
EXTS = (".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif")
seen = {}
os.makedirs(DEST, exist_ok=True)
while True:
    try:
        for root, dirs, files in os.walk(PICS):
            dirs[:] = [d for d in dirs if d not in ("AnyOS", ".cache", ".thumbnails")]
            for name in files:
                if not name.lower().endswith(EXTS):
                    continue
                src = os.path.join(root, name)
                try:
                    st = os.stat(src)
                except OSError:
                    continue
                key = (st.st_size, int(st.st_mtime))
                if seen.get(src) == key:
                    continue
                try:
                    target = os.path.join(DEST, name)
                    if os.path.exists(target):
                        tst = os.stat(target)
                        if tst.st_size == st.st_size and int(tst.st_mtime) == int(st.st_mtime):
                            seen[src] = key
                            continue
                    os.makedirs(DEST, exist_ok=True)
                    shutil.copy2(src, target)
                    seen[src] = key
                except OSError:
                    pass
    except Exception:
        pass
    time.sleep(2)
ANYOS_SHOT_PY
chmod 0755 "$HOME/.local/bin/anyos-screenshot-sync"
cat > "$HOME/.config/autostart/anyos-screenshot-sync.desktop" <<'ANYOS_SHOT_DESKTOP'
[Desktop Entry]
Type=Application
Name=AnyOS screenshot sync
Comment=Copy new screenshots from Pictures into ~/AnyOS/Screenshots for export to Windows
Exec=/usr/bin/python3 %h/.local/bin/anyos-screenshot-sync
Terminal=false
X-GNOME-Autostart-enabled=true
ANYOS_SHOT_DESKTOP
if ! pgrep -f anyos-screenshot-sync >/dev/null 2>&1; then
  nohup /usr/bin/python3 "$HOME/.local/bin/anyos-screenshot-sync" >/dev/null 2>&1 &
fi
echo ANYOS_EXTRAS_OK
"#;
    for _ in 0..10 {
        let mut done = false;
        let finished = vm::ssh_script(ssh_port, user, script, |line| {
            if line.contains("ANYOS_EXTRAS_OK") || line.contains("ANYOS_EXTRAS_SKIP") {
                done = true;
            }
        });
        if finished && done {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

// ---------------------------------------------------------------------------
// Offline practice mode: network kill switch inside Linux (items 53 / 111)
// ---------------------------------------------------------------------------

/// Apply (mode = true) or remove (mode = false) the offline firewall inside
/// the guest. Returns Ok(true) when the guest confirmed the requested state.
/// Host-side tools (terminal, agent, VNC) keep working because replies to
/// host-forwarded connections are part of established/related traffic, and
/// SSH replies (source port 22) are always allowed so the session that turns
/// the firewall on - and later terminal sessions - never get cut off while
/// conntrack is still classifying an existing connection.
pub fn apply_offline_policy(port: u16, user: &str, offline: bool) -> Result<bool, String> {
    let mode = if offline { "on" } else { "off" };
    // Non-login SSH shells often leave /usr/sbin out of PATH, which is where
    // Debian keeps nft, so look there explicitly too.
    let script = format!(
        r#"set +e
NFT="$(command -v nft 2>/dev/null)"
[ -z "$NFT" ] && [ -x /usr/sbin/nft ] && NFT=/usr/sbin/nft
[ -z "$NFT" ] && [ -x /sbin/nft ] && NFT=/sbin/nft
if [ -z "$NFT" ]; then echo "ANYOS_OFFLINE_UNSUPPORTED"; exit 0; fi
sudo -n "$NFT" list table inet anyos_offline >/dev/null 2>&1 && sudo -n "$NFT" delete table inet anyos_offline
if [ "{mode}" = "on" ]; then
sudo -n "$NFT" -f - <<'ANYOS_NFT_EOF'
table inet anyos_offline {{
  chain output {{
    type filter hook output priority 0; policy drop;
    oif "lo" accept
    ct state established,related accept
    tcp sport 22 accept
    icmpv6 type {{ nd-neighbor-solicit, nd-neighbor-advert, nd-router-solicit, nd-router-advert }} accept
  }}
}}
ANYOS_NFT_EOF
fi
if sudo -n "$NFT" list table inet anyos_offline >/dev/null 2>&1; then echo "ANYOS_OFFLINE_STATE on"; else echo "ANYOS_OFFLINE_STATE off"; fi
"#
    );
    let mut state: Option<String> = None;
    let mut unsupported = false;
    vm::ssh_script(port, user, &script, |line| {
        let line = line.trim();
        if line == "ANYOS_OFFLINE_UNSUPPORTED" {
            unsupported = true;
        }
        if let Some(v) = line.strip_prefix("ANYOS_OFFLINE_STATE ") {
            state = Some(v.trim().to_string());
        }
    });
    if unsupported {
        return Err(
            "Offline mode needs nftables inside Linux. AnyOS Workbench includes it; some other distros may not."
                .into(),
        );
    }
    match state.as_deref() {
        Some(s) if s == mode => Ok(offline),
        _ => Err(
            "Linux did not confirm the network policy. Make sure the machine is running and its account has passwordless sudo."
                .into(),
        ),
    }
}

/// Retry variant used right after boot (the guest may still be starting SSH
/// or its firewall tools). Ends quietly after about half a minute.
pub fn apply_offline_policy_retry(port: u16, user: &str, offline: bool) {
    for _ in 0..14 {
        if apply_offline_policy(port, user, offline).is_ok() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_secs(3));
    }
}

// ---------------------------------------------------------------------------
// Move files to another machine through the shared folders (item 75)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct ShareFile {
    pub rel: String,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct TransferResult {
    pub copied: u32,
    pub bytes: u64,
    pub target_subdir: String,
    pub message: String,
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
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// A share-relative path that stays inside the shared folder.
pub fn valid_share_rel(rel: &str) -> Option<PathBuf> {
    if rel.is_empty()
        || rel.len() > 1024
        || rel.contains('\\')
        || rel.contains(':')
        || rel.contains('\0')
    {
        return None;
    }
    let mut out = PathBuf::new();
    for part in Path::new(rel).components() {
        match part {
            std::path::Component::Normal(name) => {
                let s = name.to_string_lossy();
                if s == "." || s == ".." || s.to_ascii_lowercase().ends_with(".anyos-tmp") {
                    return None;
                }
                out.push(name);
            }
            _ => return None,
        }
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn walk_share(root: &Path, rel: &str, out: &mut Vec<ShareFile>) {
    if out.len() >= 300 {
        return;
    }
    let dir = if rel.is_empty() {
        root.to_path_buf()
    } else {
        root.join(rel)
    };
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".anyos-tmp") || lower.ends_with(".anyos-tmp.tmp") {
            continue;
        }
        let child_rel = if rel.is_empty() {
            name.to_string()
        } else {
            format!("{rel}/{name}")
        };
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            walk_share(root, &child_rel, out);
        } else if meta.is_file() {
            out.push(ShareFile {
                rel: child_rel,
                size: meta.len(),
            });
            if out.len() >= 300 {
                return;
            }
        }
    }
}

/// Files currently in a machine's Windows-side shared folder (for transfer).
#[tauri::command]
pub fn list_share_files(id: String) -> Result<Vec<ShareFile>, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let root = rec.share_dir();
    let mut out = Vec::new();
    if root.is_dir() {
        walk_share(&root, "", &mut out);
        out.sort_by_key(|f| f.rel.to_lowercase());
    }
    Ok(out)
}

/// Copy chosen files from one machine's shared folder into another machine's
/// shared folder, under `from-<source>/`. A running target picks them up on
/// its next sync tick (the loop is nudged right away).
#[tauri::command]
pub async fn transfer_share_files(
    from_id: String,
    to_id: String,
    rels: Vec<String>,
) -> Result<TransferResult, String> {
    tauri::async_runtime::spawn_blocking(move || transfer_inner(&from_id, &to_id, &rels))
        .await
        .map_err(|e| e.to_string())?
}

fn transfer_inner(from_id: &str, to_id: &str, rels: &[String]) -> Result<TransferResult, String> {
    if from_id == to_id {
        return Err("Choose a different machine to send the files to.".into());
    }
    if rels.is_empty() {
        return Err("Select at least one file to send.".into());
    }
    let from = store::load(from_id).map_err(|e| e.to_string())?;
    let to = store::load(to_id).map_err(|e| e.to_string())?;
    let from_root = from.share_dir();
    let to_root = to.share_dir();
    let subdir = format!("from-{}", slug(&from.name, "machine"));
    let dest_root = to_root.join(&subdir);
    std::fs::create_dir_all(&dest_root).map_err(|e| e.to_string())?;
    let mut copied = 0u32;
    let mut bytes = 0u64;
    let mut last_error: Option<String> = None;
    for rel in rels.iter().take(50) {
        let Some(safe) = valid_share_rel(rel) else {
            last_error = Some("One of the selected paths is not valid.".into());
            continue;
        };
        let src = from_root.join(&safe);
        let Ok(meta) = std::fs::metadata(&src) else {
            last_error = Some("A selected file no longer exists in the source folder.".into());
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        if meta.len() > 512 * 1024 * 1024 {
            last_error = Some("Files up to 512 MB can be sent between machines.".into());
            continue;
        }
        let Some(name) = safe.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let dest = dest_root.join(name);
        match std::fs::copy(&src, &dest) {
            Ok(n) => {
                copied += 1;
                bytes += n;
            }
            Err(e) => last_error = Some(format!("Could not copy {name}: {e}")),
        }
    }
    if copied == 0 {
        return Err(last_error.unwrap_or("Nothing was copied.".into()));
    }
    agent::nudge_sync(to_id);
    audit::record(
        "share.transfer",
        &format!(
            "Sent {copied} file(s) ({} bytes) from {} to {}",
            bytes, from.name, to.name
        ),
    );
    Ok(TransferResult {
        copied,
        bytes,
        target_subdir: subdir.clone(),
        message: format!(
            "Sent {copied} file(s) ({:.1} MB) from {} to {} — they appear in ~/AnyOS/{subdir} inside Linux.",
            bytes as f64 / 1_048_576.0,
            from.name,
            to.name
        ),
    })
}

// ---------------------------------------------------------------------------
// Shared-folder health check (item 74)
// ---------------------------------------------------------------------------

#[derive(Serialize, Clone, Debug)]
pub struct ShareHealth {
    pub ok: bool,
    pub share_dir: String,
    pub share_exists: bool,
    pub writable: bool,
    pub running: bool,
    pub ssh_ok: bool,
    pub agent_ok: bool,
    pub guest_share_ok: bool,
    pub sync_paused: bool,
    pub files: u32,
    pub bytes: u64,
    pub last_sync: Option<String>,
    pub issues: Vec<String>,
    pub summary: String,
}

fn probe_writable(dir: &Path) -> Result<(), String> {
    let probe = dir.join(format!(".anyos-health-{}", uuid::Uuid::new_v4().simple()));
    std::fs::write(&probe, b"ok").map_err(|e| format!("Windows cannot write there: {e}"))?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Check one machine's shared folder end to end: the Windows folder exists and
/// is writable, and when the machine is running, SSH, the guest agent and
/// `~/AnyOS` inside Linux all answer too.
#[tauri::command]
pub async fn share_health(id: String) -> ShareHealth {
    tauri::async_runtime::spawn_blocking(move || share_health_inner(&id))
        .await
        .unwrap_or_else(|e| ShareHealth {
            ok: false,
            share_dir: String::new(),
            share_exists: false,
            writable: false,
            running: false,
            ssh_ok: false,
            agent_ok: false,
            guest_share_ok: false,
            sync_paused: false,
            files: 0,
            bytes: 0,
            last_sync: None,
            issues: vec![format!("The health check could not run: {e}")],
            summary: "Health check failed to run.".into(),
        })
}

fn share_health_inner(id: &str) -> ShareHealth {
    let Ok(rec) = store::load(id) else {
        return ShareHealth {
            ok: false,
            share_dir: String::new(),
            share_exists: false,
            writable: false,
            running: false,
            ssh_ok: false,
            agent_ok: false,
            guest_share_ok: false,
            sync_paused: false,
            files: 0,
            bytes: 0,
            last_sync: None,
            issues: vec!["This machine is no longer in the library.".into()],
            summary: "Machine not found.".into(),
        };
    };
    let share = rec.share_dir();
    let running = vm::record_alive(&rec);
    let mut issues: Vec<String> = Vec::new();
    let share_exists = share.is_dir();
    if !share_exists {
        issues.push("The Windows shared folder has not been created yet.".into());
    }
    let writable = share_exists && probe_writable(&share).is_ok();
    if share_exists && !writable {
        issues.push("Windows cannot write into the shared folder (check permissions or another program locking it).".into());
    }
    let mut files = 0u32;
    let mut bytes = 0u64;
    if share_exists {
        let mut found = Vec::new();
        walk_share(&share, "", &mut found);
        files = found.len() as u32;
        bytes = found.iter().map(|f| f.size).sum();
    }
    let mut ssh_ok = false;
    let mut guest_share_ok = false;
    let mut agent_ok = false;
    if running {
        ssh_ok = vm::ssh_ready(rec.ssh_port);
        if !ssh_ok {
            issues.push(
                "SSH inside Linux is not answering yet — give it a moment or restart the machine."
                    .into(),
            );
        } else {
            let script = r#"set +e
F="$HOME/AnyOS"
if [ ! -d "$F" ]; then echo ANYOS_GUEST_SHARE missing; exit 0; fi
P="$F/.anyos-health-probe"
if printf 'ok' > "$P" 2>/dev/null; then
  echo ANYOS_GUEST_SHARE ok
  rm -f "$P"
else
  echo ANYOS_GUEST_SHARE readonly
fi
"#;
            let mut state: Option<String> = None;
            let user = rec.user();
            vm::ssh_script(rec.ssh_port, &user, script, |line| {
                if let Some(v) = line.trim().strip_prefix("ANYOS_GUEST_SHARE ") {
                    state = Some(v.trim().to_string());
                }
            });
            match state.as_deref() {
                Some("ok") => guest_share_ok = true,
                Some("missing") => issues.push("Inside Linux, ~/AnyOS does not exist yet (it is created on start).".into()),
                Some("readonly") => issues.push("Linux cannot write into ~/AnyOS — use Repair to fix its ownership.".into()),
                _ => issues.push("Linux did not answer the ~/AnyOS write test. Use Repair to reconnect the folder.".into()),
            }
            let addr = std::net::SocketAddr::from(([127, 0, 0, 1], rec.agent_port));
            agent_ok =
                std::net::TcpStream::connect_timeout(&addr, std::time::Duration::from_millis(900))
                    .is_ok();
            if !agent_ok {
                issues.push("The AnyOS helper inside Linux is not running, so folder sync and live tools are off (restart the machine normally, not in Safe mode).".into());
            }
        }
    }
    let last_sync = agent::read_activity(id, 1)
        .into_iter()
        .next()
        .map(|e| e.time);
    let ok = share_exists && writable && (!running || (ssh_ok && guest_share_ok && agent_ok));
    let summary = if ok {
        if running {
            format!(
                "Shared folder is healthy: Windows and Linux can both write to it ({files} file(s), {} total).",
                format_size(bytes)
            )
        } else {
            format!(
                "Shared folder is ready on Windows ({files} file(s), {} total). Start the machine to test the Linux side too.",
                format_size(bytes)
            )
        }
    } else {
        format!("{} problem(s) found — see below.", issues.len())
    };
    ShareHealth {
        ok,
        share_dir: share.display().to_string(),
        share_exists,
        writable,
        running,
        ssh_ok,
        agent_ok,
        guest_share_ok,
        sync_paused: rec.sync_paused,
        files,
        bytes,
        last_sync,
        issues,
        summary,
    }
}

fn format_size(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut i = 0;
    while value >= 1024.0 && i < UNITS.len() - 1 {
        value /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[i])
    }
}

/// Recreate the Windows folder and re-apply guest ownership/permissions.
#[tauri::command]
pub async fn repair_share_folder(id: String) -> Result<String, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let share = rec.share_dir();
    std::fs::create_dir_all(&share)
        .map_err(|e| format!("Could not create the shared folder on Windows: {e}"))?;
    crate::selftest::repair_share(id).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn size_formatting_is_readable() {
        assert_eq!(format_size(0), "0 B");
        assert_eq!(format_size(1024), "1.0 KB");
        assert_eq!(format_size(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn share_paths_cannot_escape_the_folder() {
        assert_eq!(
            valid_share_rel("notes/todo.txt"),
            Some(PathBuf::from("notes").join("todo.txt"))
        );
        assert!(valid_share_rel("").is_none());
        assert!(valid_share_rel("../x").is_none());
        assert!(valid_share_rel("a/../../x").is_none());
        assert!(valid_share_rel("/etc/passwd").is_none());
        assert!(valid_share_rel("dir\\file").is_none());
        assert!(valid_share_rel("C:/x").is_none());
        assert!(valid_share_rel("file.anyos-tmp").is_none());
    }

    #[test]
    fn slug_is_safe_for_folder_names() {
        assert_eq!(slug("My Linux PC", "machine"), "my-linux-pc");
        assert_eq!(slug("  ", "machine"), "machine");
        assert_eq!(slug("Ubuntu 24.04 LTS!", "m"), "ubuntu-24-04-lts");
    }
}
