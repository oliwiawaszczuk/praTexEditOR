//! praPyta link, both ways (protocol v1, as praBada's door).
//! Out: "Zapytaj praPyta" sends the selected fragment with its place (project, file, line,
//! section) to praPyta's `link.sock`. In: our own door, `<data>/link.sock`, takes `insert`
//! (an answer as LaTeX at the cursor, an ordinary undoable edit, never a write to disk) and
//! `open` (jump back to the place a question came from). The page does both; the door waits
//! for its verdict, so the sender hears "no file is open" instead of a silent nothing.
//! Both doors are Unix sockets: on Windows only the inbox fallback goes out, nothing comes in.
#![cfg_attr(not(unix), allow(dead_code))]

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};

use crate::core::{err, CmdResult};
use crate::link::Peer;

pub const PEER: Peer = Peer { id: "com.praoliwia.praPyta", name: "praPyta", gen: "praPyty", ins: "praPytą" };
#[cfg(unix)]
const MAX_REQUEST: u64 = 2 << 20;
const MAX_INSERT: usize = 200_000;

static NEXT: AtomicU64 = AtomicU64::new(1);
/// Requests the page is handling: id → where its verdict goes.
type Verdict = mpsc::Sender<Result<(), String>>;
static WAITING: Mutex<Option<HashMap<u64, Verdict>>> = Mutex::new(None);

// ---- out: to praPyta ---------------------------------------------------------------------

fn check_op(req: &Value) -> CmdResult<()> {
    if req["op"].as_str() == Some("ask") { Ok(()) } else { Err("Nieobsługiwana operacja".into()) }
}

fn send(app: &AppHandle, req: &Value) -> CmdResult<Value> {
    check_op(req)?;
    #[cfg(unix)]
    if let Some(mut s) = crate::link::connect(app, &PEER).or_else(|| crate::link::wake(app, &PEER, false)) {
        use std::io::{BufRead, BufReader, Write};
        s.set_read_timeout(Some(Duration::from_secs(10))).map_err(err)?;
        writeln!(s, "{req}").map_err(|_| "praPyta przerwała połączenie".to_string())?;
        let mut line = String::new();
        BufReader::new(s).read_line(&mut line).map_err(|_| "praPyta nie odpowiedziała na czas".to_string())?;
        let v: Value = serde_json::from_str(line.trim()).map_err(|_| "Niezrozumiała odpowiedź praPyty".to_string())?;
        return if v["ok"] == json!(true) { Ok(v) } else { Err(v["error"].as_str().unwrap_or("praPyta odrzuciła pytanie").to_string()) };
    }
    // Closed (or no door on this system): the question waits in praPyta's inbox.
    let dir = crate::link::data_dirs(app, &PEER).into_iter().find(|d| d.is_dir()).ok_or_else(|| crate::link::unreachable(app, &PEER))?.join("inbox");
    std::fs::create_dir_all(&dir).map_err(err)?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let (tmp, fin) = (dir.join(format!(".{stamp}.tmp")), dir.join(format!("{stamp}.json")));
    std::fs::write(&tmp, req.to_string()).and_then(|()| std::fs::rename(&tmp, &fin)).map_err(err)?;
    Ok(json!({ "ok": true, "queued": true }))
}

#[tauri::command]
pub async fn pyta_send(app: AppHandle, req: Value) -> CmdResult<Value> {
    tauri::async_runtime::spawn_blocking(move || send(&app, &req)).await.map_err(err)?
}

// ---- in: our door ------------------------------------------------------------------------

fn place_of(req: &Value) -> Value {
    let p = req.get("place").unwrap_or(req);
    let s = |k: &str| p.get(k).and_then(Value::as_str).map(|v| v.chars().take(1000).collect::<String>());
    json!({ "project": s("project"), "file": s("file"), "line": p.get("line").and_then(Value::as_u64) })
}

/// Hand a request to the page and wait for what it did.
fn ask_page(app: &AppHandle, event: &str, payload: Value) -> CmdResult<()> {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let (tx, rx) = mpsc::channel();
    WAITING.lock().unwrap().get_or_insert_with(HashMap::new).insert(id, tx);
    if let Some(w) = app.webview_windows().values().next() {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
    let _ = app.emit(event, json!({ "id": id, "req": payload }));
    let out = rx.recv_timeout(Duration::from_secs(15)).unwrap_or_else(|_| Err("praTexEditOR nie zdążył (otwiera się?)".into()));
    if let Some(m) = WAITING.lock().unwrap().as_mut() {
        m.remove(&id);
    }
    out
}

#[tauri::command]
pub fn pyta_reply(id: u64, error: Option<String>) {
    if let Some(tx) = WAITING.lock().unwrap().as_mut().and_then(|m| m.remove(&id)) {
        let _ = tx.send(error.map_or(Ok(()), Err));
    }
}

fn dispatch(app: &AppHandle, req: &Value) -> CmdResult<Value> {
    match req.get("op").and_then(Value::as_str).unwrap_or("") {
        "ping" => Ok(json!({ "app": "praTexEditOR", "protocol": 1 })),
        "insert" => {
            let text = req.get("text").and_then(Value::as_str).filter(|t| !t.trim().is_empty()).ok_or("Brakuje tekstu do wstawienia")?;
            if text.len() > MAX_INSERT {
                return Err("Za długi tekst do wstawienia".into());
            }
            let note: String = req.get("note").and_then(Value::as_str).unwrap_or("").chars().filter(|c| *c != '\n' && *c != '\r').take(120).collect();
            let payload = json!({ "text": text, "note": note, "place": req.get("place").map(place_of) });
            ask_page(app, "pyta-insert", payload).map(|()| json!({}))
        }
        "open" => ask_page(app, "pyta-open", place_of(req)).map(|()| json!({})),
        "" => Err("Brakuje pola „op”".into()),
        op => Err(format!("Nieznana operacja „{op}”")),
    }
}

fn handle(app: &AppHandle, line: &str) -> Value {
    let Ok(req) = serde_json::from_str::<Value>(line) else {
        return json!({ "ok": false, "error": "Niezrozumiałe żądanie (oczekiwany JSON)" });
    };
    match dispatch(app, &req) {
        Ok(mut v) => {
            v["ok"] = json!(true);
            v
        }
        Err(e) => json!({ "ok": false, "error": e }),
    }
}

#[cfg(unix)]
pub fn start(app: &AppHandle) {
    use crate::core::paths::Paths;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    let sock = app.state::<Paths>().data.join("link.sock");
    // A live socket belongs to another running instance: leave it alone.
    if UnixStream::connect(&sock).is_ok() {
        return;
    }
    let _ = std::fs::remove_file(&sock);
    let listener = match UnixListener::bind(&sock) {
        Ok(l) => l,
        Err(e) => return eprintln!("[pratexeditor] link: {e}"),
    };
    let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
    let app = app.clone();
    std::thread::spawn(move || {
        for conn in listener.incoming().flatten() {
            let app = app.clone();
            std::thread::spawn(move || {
                let mut reader = BufReader::new((&conn).take(MAX_REQUEST));
                let mut out = &conn;
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|n| n > 0) {
                    if writeln!(out, "{}", handle(&app, line.trim())).is_err() {
                        break;
                    }
                    line.clear();
                    reader.get_mut().set_limit(MAX_REQUEST);
                }
            });
        }
    });
}

#[cfg(unix)]
pub fn stop(app: &AppHandle) {
    let _ = std::fs::remove_file(app.state::<crate::core::paths::Paths>().data.join("link.sock"));
}

#[cfg(not(unix))]
pub fn start(_: &AppHandle) {}

#[cfg(not(unix))]
pub fn stop(_: &AppHandle) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_is_trimmed_to_known_fields() {
        let p = place_of(&json!({ "place": { "project": "p1", "file": "/a/main.tex", "line": 12, "x": "y" } }));
        assert_eq!(p, json!({ "project": "p1", "file": "/a/main.tex", "line": 12 }));
        assert_eq!(place_of(&json!({ "file": "a.tex" }))["file"], "a.tex");
    }

    #[test]
    fn only_ask_goes_out() {
        assert!(check_op(&json!({ "op": "insert" })).is_err());
        assert!(check_op(&json!({ "op": "ask" })).is_ok());
    }
}
