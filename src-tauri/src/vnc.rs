use crate::{store, AppState};
use futures_util::{SinkExt, StreamExt};
use tauri::State;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Start a WebSocket -> TCP bridge on a free localhost port, forwarding to the
/// QEMU VNC server. Returns the WebSocket port.
pub fn start_proxy(vnc_port: u16) -> std::io::Result<u16> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    listener.set_nonblocking(true)?;

    tauri::async_runtime::spawn(async move {
        let Ok(listener) = tokio::net::TcpListener::from_std(listener) else {
            return;
        };
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            tokio::spawn(async move {
                let Ok(ws) = tokio_tungstenite::accept_async(stream).await else {
                    return;
                };
                // The guest may still be starting: retry briefly instead of
                // dropping the session on the first refusal.
                let mut tcp = None;
                for _ in 0..100 {
                    if let Ok(s) = TcpStream::connect(("127.0.0.1", vnc_port)).await {
                        tcp = Some(s);
                        break;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
                let Some(tcp) = tcp else { return };
                bridge(ws, tcp).await;
            });
        }
    });

    Ok(port)
}

async fn bridge(ws: tokio_tungstenite::WebSocketStream<TcpStream>, tcp: TcpStream) {
    use tokio_tungstenite::tungstenite::Message;
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (mut tcp_r, mut tcp_w) = tcp.into_split();

    let ws_to_tcp = async {
        while let Some(Ok(msg)) = ws_rx.next().await {
            let data = match msg {
                Message::Binary(b) => b,
                Message::Text(t) => t.into_bytes(),
                Message::Close(_) => break,
                _ => continue,
            };
            if tcp_w.write_all(&data).await.is_err() {
                break;
            }
        }
    };

    let tcp_to_ws = async {
        let mut buf = vec![0u8; 128 * 1024];
        loop {
            match tcp_r.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if ws_tx
                        .send(Message::Binary(buf[..n].to_vec()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    };

    tokio::select! {
        _ = ws_to_tcp => {}
        _ = tcp_to_ws => {}
    }
}

#[tauri::command]
pub fn vnc_ws_port(state: State<'_, AppState>, id: String) -> Result<u16, String> {
    if let Some(p) = state.ws_ports.lock().unwrap().get(&id) {
        return Ok(*p);
    }
    let rec = store::load(&id).map_err(|e| e.to_string())?;
    let port = start_proxy(5900 + rec.vnc_display).map_err(|e| e.to_string())?;
    state.ws_ports.lock().unwrap().insert(id, port);
    Ok(port)
}
