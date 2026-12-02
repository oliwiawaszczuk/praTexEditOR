//! Client of praBada's door (`<data>/link.sock`: one JSON line per request, one per answer,
//! protocol v1). Per action, no standing connection. praBada is the other side of the
//! "source of truth" split: this app owns the TeX folder, praBada only reads/jumps.

use serde_json::Value;
use std::sync::Mutex;
use tauri::AppHandle;

use crate::core::{err, CmdResult};
use crate::link::Peer;

pub const PEER: Peer = Peer { id: "com.praoliwia.praBada", name: "praBada", gen: "praBady", ins: "praBadą" };

/// A file handed over by the system (`open -a praTexEditOR file`) that the page has not
/// taken yet: it can arrive before the page listens, so the event only says "look".
static PENDING: Mutex<Option<String>> = Mutex::new(None);

#[cfg(unix)]
fn ask(mut s: std::os::unix::net::UnixStream, req: &Value) -> CmdResult<Value> {
    use serde_json::json;
    use std::io::{BufRead, BufReader, Write};
    use std::time::Duration;
    s.set_read_timeout(Some(Duration::from_secs(10))).map_err(err)?;
    writeln!(s, "{req}").map_err(|_| "praBada przerwała połączenie".to_string())?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).map_err(|_| "praBada nie odpowiedziała na czas".to_string())?;
    let v: Value = serde_json::from_str(line.trim()).map_err(|_| "Niezrozumiała odpowiedź praBady".to_string())?;
    if v["ok"] == json!(true) { Ok(v) } else { Err(v["error"].as_str().unwrap_or("praBada odrzuciła żądanie").to_string()) }
}

/// Only the operations this app uses; the door itself would accept more.
pub fn send(app: &AppHandle, req: &Value) -> CmdResult<Value> {
    if !matches!(req["op"].as_str(), Some("ws.list" | "open")) {
        return Err("Nieobsługiwana operacja".into());
    }
    #[cfg(unix)]
    if let Some(s) = crate::link::connect(app, &PEER).or_else(|| crate::link::wake(app, &PEER, true)) {
        return ask(s, req);
    }
    Err(crate::link::unreachable(app, &PEER))
}

/// Off the async runtime's threads: it blocks on the socket.
#[tauri::command]
pub async fn bada_send(app: AppHandle, req: Value) -> CmdResult<Value> {
    tauri::async_runtime::spawn_blocking(move || send(&app, &req)).await.map_err(err)?
}

/// macOS hands over files opened with this app (Finder, `open -a`, praBada's "Otwórz w…").
#[cfg(target_os = "macos")]
pub fn opened(app: &AppHandle, urls: &[tauri::Url]) {
    use tauri::Emitter;
    let Some(path) = urls.iter().find_map(|u| u.to_file_path().ok()) else { return };
    *PENDING.lock().unwrap() = Some(path.to_string_lossy().into_owned());
    let _ = app.emit("external-open", ());
}

#[tauri::command]
pub fn external_pending_take() -> Option<String> {
    PENDING.lock().unwrap().take()
}
