//! Zero-latency Live Hot-Sync bridge between `nyades-tree mcp` and open `nyades-tree-gui`,
//! plus 1-click direct push bridges to Blender (:9876) and Unity MCP (:8080).

#[cfg(not(target_arch = "wasm32"))]
use std::io::{Read, Write};
#[cfg(not(target_arch = "wasm32"))]
use std::net::{SocketAddr, TcpListener, TcpStream};
#[cfg(not(target_arch = "wasm32"))]
use std::path::{Path, PathBuf};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, Mutex};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use crate::params::TreeProject;

pub const DEFAULT_LIVE_PORT: u16 = 47821;

#[cfg(not(target_arch = "wasm32"))]
fn port_marker_path() -> PathBuf {
    std::env::temp_dir().join("nyades_tree_studio_live.port")
}

/// Started by `nyades-tree-gui` to receive live `TreeProject` JSON frames from `nyades-tree mcp` at 60 FPS.
#[cfg(not(target_arch = "wasm32"))]
pub struct LiveSyncServer {
    pub port: u16,
    pub inbox: Arc<Mutex<Option<TreeProject>>>,
    pub client_updates: Arc<Mutex<u64>>,
}

#[cfg(not(target_arch = "wasm32"))]
impl LiveSyncServer {
    pub fn start() -> Option<Self> {
        let listener = TcpListener::bind(("127.0.0.1", DEFAULT_LIVE_PORT))
            .or_else(|_| TcpListener::bind(("127.0.0.1", 0)))
            .ok()?;
        let port = listener.local_addr().ok()?.port();
        let _ = std::fs::write(port_marker_path(), format!("{port}"));

        let inbox: Arc<Mutex<Option<TreeProject>>> = Arc::new(Mutex::new(None));
        let updates: Arc<Mutex<u64>> = Arc::new(Mutex::new(0));
        let inbox_bg = inbox.clone();
        let updates_bg = updates.clone();

        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let _ = stream.set_read_timeout(Some(Duration::from_millis(600)));
                let mut buf = Vec::with_capacity(16384);
                let mut s = stream;
                if s.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                    if let Ok(proj) = serde_json::from_slice::<TreeProject>(&buf) {
                        if let Ok(mut slot) = inbox_bg.lock() {
                            *slot = Some(proj);
                        }
                        if let Ok(mut cnt) = updates_bg.lock() {
                            *cnt += 1;
                        }
                    }
                }
            }
        });

        Some(Self { port, inbox, client_updates: updates })
    }

    pub fn poll_project(&self) -> Option<TreeProject> {
        self.inbox.lock().ok()?.take()
    }

    pub fn update_count(&self) -> u64 {
        self.client_updates.lock().map(|g| *g).unwrap_or(0)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Drop for LiveSyncServer {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(port_marker_path());
    }
}

/// Non-blocking fire-and-forget live push from MCP/CLI to any open `nyades-tree-gui`.
/// Checks marker file first so it adds <5 us overhead when GUI is closed (avoids Windows TCP timeout!).
#[cfg(not(target_arch = "wasm32"))]
pub fn push_project_live_async(project: &TreeProject) -> bool {
    let marker = port_marker_path();
    let Ok(port_str) = std::fs::read_to_string(&marker) else {
        return false;
    };
    let Ok(port) = port_str.trim().parse::<u16>() else {
        return false;
    };
    let Ok(payload) = serde_json::to_vec(project) else {
        return false;
    };
    std::thread::spawn(move || {
        let addr: SocketAddr = ([127, 0, 0, 1], port).into();
        if let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(250)) {
            let _ = stream.set_write_timeout(Some(Duration::from_millis(350)));
            let _ = stream.write_all(&payload);
            let _ = stream.flush();
        }
    });
    true
}

/// Synchronous live push (returns exact status for explicit `tree_push_live` MCP tool).
#[cfg(not(target_arch = "wasm32"))]
pub fn push_project_live_sync(project: &TreeProject) -> Result<u16, String> {
    let port = std::fs::read_to_string(port_marker_path())
        .ok()
        .and_then(|s| s.trim().parse::<u16>().ok())
        .unwrap_or(DEFAULT_LIVE_PORT);
    let payload = serde_json::to_vec(project).map_err(|e| e.to_string())?;
    let addr: SocketAddr = ([127, 0, 0, 1], port).into();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(400))
        .map_err(|e| format!("No open Nyades Tree Studio listening on 127.0.0.1:{port} ({e})"))?;
    let _ = stream.set_write_timeout(Some(Duration::from_millis(500)));
    stream.write_all(&payload).map_err(|e| format!("Write failed: {e}"))?;
    let _ = stream.flush();
    Ok(port)
}

/// Direct 1-click import into a live Blender instance listening on MCP socket `127.0.0.1:9876`.
#[cfg(not(target_arch = "wasm32"))]
pub fn push_glb_to_blender(glb_path: &Path, object_name: &str) -> Result<String, String> {
    let addr: SocketAddr = ([127, 0, 0, 1], 9876).into();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1000))
        .map_err(|e| format!("Blender MCP socket (127.0.0.1:9876) unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(3000)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(1500)));
    let p_str = glb_path.to_string_lossy().replace('\\', "\\\\");
    let code = format!(
        "import bpy\nbpy.ops.import_scene.gltf(filepath=r'{p_str}')\nprint('Imported Nyades Tree: {object_name}')"
    );
    let cmd = serde_json::json!({
        "type": "execute_code",
        "params": { "code": code }
    });
    let payload = serde_json::to_string(&cmd).map_err(|e| e.to_string())?;
    stream.write_all(payload.as_bytes()).map_err(|e| format!("Blender send failed: {e}"))?;
    let _ = stream.flush();
    let mut resp = [0u8; 2048];
    let n = stream.read(&mut resp).unwrap_or(0);
    let text = String::from_utf8_lossy(&resp[..n]).to_string();
    Ok(if text.is_empty() { "Sent GLB import command to Blender :9876".into() } else { text })
}

/// Direct 1-click refresh/import ping to local Unity MCP HTTP server (`http://127.0.0.1:8080/mcp`).
#[cfg(not(target_arch = "wasm32"))]
pub fn ping_unity_mcp_import(asset_path: &Path) -> Result<String, String> {
    let addr: SocketAddr = ([127, 0, 0, 1], 8080).into();
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(1000))
        .map_err(|e| format!("Unity MCP (127.0.0.1:8080) unreachable: {e}"))?;
    let _ = stream.set_read_timeout(Some(Duration::from_millis(2500)));
    let body = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "import_model_file",
            "arguments": {
                "file_path": asset_path.to_string_lossy(),
                "asset_folder": "Assets/Nyades/Trees"
            }
        }
    })
    .to_string();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:8080\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    stream.write_all(req.as_bytes()).map_err(|e| format!("Unity HTTP send failed: {e}"))?;
    let mut resp = [0u8; 1024];
    let n = stream.read(&mut resp).unwrap_or(0);
    let first_line = String::from_utf8_lossy(&resp[..n]).lines().next().unwrap_or("OK").to_string();
    Ok(format!("Unity MCP response: {first_line}"))
}
