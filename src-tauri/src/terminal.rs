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

fn key_path() -> Option<PathBuf> {
    let key = keys::private_key_path();
    key.exists().then_some(key)
}

/// Open a login shell inside the machine over the SSH channel it already has.
///
/// A real PTY is allocated by `ssh -tt`; the remote command sets the window
/// size first so full-screen programs (vim, htop, top) draw correctly.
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

    let cols = cols.clamp(20, 400);
    let rows = rows.clamp(5, 200);
    let remote = format!(
        "stty cols {cols} rows {rows} 2>/dev/null; export TERM=xterm-256color; exec bash -l"
    );

    let mut cmd = qemu::hidden_command(&qemu::host_tool("ssh"));
    cmd.args([
        "-tt",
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

    state.terminals.sessions.lock().unwrap().insert(
        session,
        TermSession {
            child,
            stdin: Arc::new(Mutex::new(stdin)),
        },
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
    let sessions = state.terminals.sessions.lock().unwrap();
    let s = sessions.get(&session).ok_or("session closed")?;
    let mut stdin = s.stdin.lock().unwrap();
    stdin.write_all(&bytes).map_err(|e| e.to_string())?;
    stdin.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn resize_terminal(
    state: tauri::State<'_, crate::AppState>,
    session: u32,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    // The PTY cannot be resized from std::process, so tell the shell directly.
    // `stty` output is suppressed and the prompt is redrawn by readline.
    let sessions = state.terminals.sessions.lock().unwrap();
    let s = sessions.get(&session).ok_or("session closed")?;
    let mut stdin = s.stdin.lock().unwrap();
    let cmd = format!(
        "\x15stty cols {} rows {} 2>/dev/null\n",
        cols.clamp(20, 400),
        rows.clamp(5, 200)
    );
    stdin.write_all(cmd.as_bytes()).map_err(|e| e.to_string())?;
    stdin.flush().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn close_terminal(
    state: tauri::State<'_, crate::AppState>,
    session: u32,
) -> Result<(), String> {
    let mut sessions = state.terminals.sessions.lock().unwrap();
    if let Some(mut s) = sessions.remove(&session) {
        // Send EOF first so the shell can clean up, then make sure.
        if let Ok(mut stdin) = s.stdin.lock() {
            let _ = stdin.write_all(b"exit\n");
            let _ = stdin.flush();
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
    Ok(())
}
