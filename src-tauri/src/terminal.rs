use crate::{keys, qemu, store};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Stdio};
use std::sync::{Arc, Mutex};

/// One interactive shell inside a machine, streamed to the webview.
pub struct TermSession {
    child: Child,
    stdin: Arc<Mutex<ChildStdin>>,
    vm_name: String,
    command_seen: bool,
}

#[derive(Default)]
pub struct Terminals {
    pub sessions: Mutex<HashMap<u32, TermSession>>,
    next: Mutex<u32>,
}

#[derive(Serialize, Clone)]
pub struct TerminalEvent {
    /// base64 of raw bytes: UTF-8 can split across reads, so the UI decodes.
    pub data: String,
    pub done: bool,
}

/// Python helper copied to the guest inline. It owns the real PTY and handles
/// out-of-band resizes, so the remote size changes without typing `stty` into
/// whatever full-screen program is running.
const PTY_BRIDGE: &str = include_str!("../agent/anyos-pty-bridge.py");

fn key_path() -> Option<PathBuf> {
    let key = keys::private_key_path();
    key.exists().then_some(key)
}

fn clamp_size(cols: u16, rows: u16) -> (u16, u16) {
    (cols.clamp(20, 400), rows.clamp(5, 200))
}

/// A keyboard-input frame for the PTY bridge: 'D' + big-endian length + bytes.
fn input_frame(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + bytes.len());
    out.push(b'D');
    out.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    out.extend_from_slice(bytes);
    out
}

/// A resize frame for the PTY bridge: 'R' + big-endian cols + rows.
fn resize_frame(cols: u16, rows: u16) -> [u8; 5] {
    let (cols, rows) = clamp_size(cols, rows);
    let mut out = [0u8; 5];
    out[0] = b'R';
    out[1..3].copy_from_slice(&cols.to_be_bytes());
    out[3..5].copy_from_slice(&rows.to_be_bytes());
    out
}

/// Open a real login shell with a resizable PTY inside the machine.
///
/// The SSH channel itself carries only raw bytes. A small Python helper in the
/// guest owns the PTY, starts `bash -l`, and applies resize ioctls on request;
/// the kernel then sends SIGWINCH to vim, htop or any other program in the
/// foreground. The user never sees a `stty` command typed into their session.
#[tauri::command]
pub fn start_terminal(
    state: tauri::State<'_, crate::AppState>,
    id: String,
    cols: u16,
    rows: u16,
    on_event: tauri::ipc::Channel<TerminalEvent>,
) -> Result<u32, String> {
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    // A shell only exists while the machine does, and its SSH port is only
    // forwarded then. Say that, instead of letting ssh print "connection
    // refused" at the person.
    if !crate::vm::record_alive(&rec) {
        return Err("This machine is not running. Start it to open a shell.".into());
    }
    if !crate::vm::ssh_ready(rec.ssh_port) {
        return Err("The machine is still starting — give it a few seconds and try again.".into());
    }
    let key = key_path().ok_or("No SSH key for this machine")?;

    let (cols, rows) = clamp_size(cols, rows);
    let script_b64 = B64.encode(PTY_BRIDGE.as_bytes());
    let remote = format!(
        "if ! command -v python3 >/dev/null 2>&1; then \
         echo 'python3 is required for the resizable terminal in this machine.' >&2; exit 1; fi; \
         exec python3 -u -c \"import base64;exec(base64.b64decode('{script_b64}'))\" {cols} {rows}"
    );

    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-T",
        "-i",
        &key.display().to_string(),
        "-p",
        &rec.ssh_port.to_string(),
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
        &format!("{}@127.0.0.1", rec.user()),
        &remote,
    ]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let session = {
        let mut next = state.terminals.next.lock().unwrap();
        *next += 1;
        *next
    };

    // Two readers (stdout and stderr) feed the same channel.
    let streams: Vec<Box<dyn Read + Send>> = [
        stdout.map(|s| Box::new(s) as Box<dyn Read + Send>),
        stderr.map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    for mut stream in streams {
        let channel = on_event.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match stream.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let _ = channel.send(TerminalEvent {
                            data: B64.encode(&buf[..n]),
                            done: false,
                        });
                    }
                    Err(_) => break,
                }
            }
            let _ = channel.send(TerminalEvent {
                data: String::new(),
                done: true,
            });
        });
    }

    let vm_name = rec.name.clone();
    state.terminals.sessions.lock().unwrap().insert(
        session,
        TermSession {
            child,
            stdin: Arc::new(Mutex::new(stdin)),
            vm_name,
            command_seen: false,
        },
    );
    crate::audit::record(
        "terminal.open",
        &format!("Opened a terminal for {}", rec.name),
    );
    Ok(session)
}

#[tauri::command]
pub fn write_terminal(
    state: tauri::State<'_, crate::AppState>,
    session: u32,
    data: String,
) -> Result<(), String> {
    let bytes = B64.decode(data).map_err(|e| e.to_string())?;
    // Detect the first actually submitted command (Enter / newline) so the
    // Learn milestones can tell "opened a terminal" from "typed a command".
    let has_newline = bytes.iter().any(|b| *b == b'\n' || *b == b'\r');
    let (stdin, first_command_for) = {
        let mut sessions = state.terminals.sessions.lock().unwrap();
        let s = sessions.get_mut(&session).ok_or("session closed")?;
        let first = if has_newline && !s.command_seen {
            s.command_seen = true;
            Some(s.vm_name.clone())
        } else {
            None
        };
        (s.stdin.clone(), first)
    };
    {
        let mut stdin = stdin.lock().unwrap();
        stdin
            .write_all(&input_frame(&bytes))
            .map_err(|e| e.to_string())?;
        stdin.flush().map_err(|e| e.to_string())?;
    }
    if let Some(vm_name) = first_command_for {
        crate::audit::record(
            "terminal.command",
            &format!("Typed the first command in a terminal for {vm_name}"),
        );
    }
    Ok(())
}

#[tauri::command]
pub fn resize_terminal(
    state: tauri::State<'_, crate::AppState>,
    session: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    let sessions = state.terminals.sessions.lock().unwrap();
    let s = sessions.get(&session).ok_or("session closed")?;
    let mut stdin = s.stdin.lock().unwrap();
    stdin
        .write_all(&resize_frame(cols, rows))
        .map_err(|e| e.to_string())?;
    stdin.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn close_terminal(
    state: tauri::State<'_, crate::AppState>,
    session: u32,
) -> Result<(), String> {
    let mut sessions = state.terminals.sessions.lock().unwrap();
    if let Some(mut s) = sessions.remove(&session) {
        // Ask the shell to exit through the same input framing, then make sure
        // the SSH helper is gone even if the shell is waiting on something.
        if let Ok(mut stdin) = s.stdin.lock() {
            let _ = stdin.write_all(&input_frame(b"exit\n"));
            let _ = stdin.flush();
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_and_resize_frames_are_big_endian() {
        assert_eq!(
            input_frame(b"ls\n"),
            vec![b'D', 0, 0, 0, 3, b'l', b's', b'\n']
        );
        assert_eq!(resize_frame(100, 30), [b'R', 0, 100, 0, 30]);
        // Sizes are clamped to the same limits as the frontend and shell.
        assert_eq!(resize_frame(5, 2), [b'R', 0, 20, 0, 5]);
        assert_eq!(resize_frame(999, 999), [b'R', 1, 144, 0, 200]);
    }

    #[test]
    fn pty_bridge_script_is_embedded_and_valid_base64() {
        assert!(PTY_BRIDGE.contains("TIOCSWINSZ"));
        assert!(PTY_BRIDGE.contains("pty.fork()"));
        let encoded = B64.encode(PTY_BRIDGE.as_bytes());
        let decoded = B64.decode(encoded).unwrap();
        assert_eq!(decoded, PTY_BRIDGE.as_bytes());
    }
}
