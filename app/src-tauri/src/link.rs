//! What the praBada / praPyta links share. Another of the user's apps keeps its door
//! (`link.sock`, one JSON line per request and per answer) in its own data folder; a public
//! install usually has neither app, so the page asks `links_status` and hides what is missing.
//! Unix sockets only: on Windows the links are reported as unavailable.

use std::path::PathBuf;

use serde::Serialize;
use tauri::{AppHandle, Manager};

/// The other app: its identifier and the Polish forms of its name for messages.
pub struct Peer {
    pub id: &'static str,
    /// praBada
    pub name: &'static str,
    /// (nie udało się uruchomić) praBady
    pub gen: &'static str,
    /// (połączenie z) praBadą
    pub ins: &'static str,
}

/// `<system data dir>/<identifier>`, as Tauri's `app_data_dir` of that app. A debug build
/// talks to the other app's dev data first.
pub fn data_dirs(app: &AppHandle, peer: &Peer) -> Vec<PathBuf> {
    let Ok(base) = app.path().data_dir() else { return Vec::new() };
    let (release, dev) = (base.join(peer.id), base.join(format!("{}.dev", peer.id)));
    if cfg!(debug_assertions) { vec![dev, release] } else { vec![release] }
}

/// Installed = it has run here once (its data folder exists) or, on macOS, its bundle is
/// in an Applications folder (`open -a` can start it).
fn installed(app: &AppHandle, peer: &Peer) -> bool {
    cfg!(unix) && (data_dirs(app, peer).iter().any(|d| d.is_dir()) || bundle_exists(app, peer))
}

#[cfg(target_os = "macos")]
fn bundle_exists(app: &AppHandle, peer: &Peer) -> bool {
    let home = app.path().home_dir().ok().map(|h| h.join("Applications"));
    [Some(PathBuf::from("/Applications")), home].into_iter().flatten().any(|d| d.join(format!("{}.app", peer.name)).is_dir())
}

#[cfg(not(target_os = "macos"))]
fn bundle_exists(_: &AppHandle, _: &Peer) -> bool {
    false
}

#[derive(Serialize)]
pub struct LinksStatus {
    bada: bool,
    pyta: bool,
}

#[tauri::command]
pub fn links_status(app: AppHandle) -> LinksStatus {
    LinksStatus { bada: installed(&app, &crate::bada::PEER), pyta: installed(&app, &crate::pyta::PEER) }
}

/// Why the other app could not be reached: not installed vs. installed but not running.
pub fn unreachable(app: &AppHandle, peer: &Peer) -> String {
    if cfg!(windows) {
        format!("Połączenie z {} działa tylko na macOS i Linuksie", peer.ins)
    } else if !installed(app, peer) {
        format!("{} nie jest zainstalowana", peer.name)
    } else if cfg!(target_os = "macos") {
        format!("Nie udało się uruchomić {}", peer.gen)
    } else {
        format!("{} nie działa — uruchom ją i spróbuj ponownie", peer.name)
    }
}

#[cfg(unix)]
pub use unix::*;

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::net::UnixStream;
    use std::time::{Duration, Instant};

    pub fn connect(app: &AppHandle, peer: &Peer) -> Option<UnixStream> {
        data_dirs(app, peer).iter().find_map(|d| UnixStream::connect(d.join("link.sock")).ok())
    }

    /// Start the app and wait for its door. Only macOS starts an app by name; elsewhere the
    /// user starts it (`unreachable` says so).
    pub fn wake(app: &AppHandle, peer: &Peer, background: bool) -> Option<UnixStream> {
        if !cfg!(target_os = "macos") {
            return None;
        }
        let mut cmd = std::process::Command::new("open");
        if background {
            cmd.arg("-g");
        }
        cmd.args(["-a", peer.name]).status().ok().filter(|s| s.success())?;
        let until = Instant::now() + Duration::from_secs(8);
        while Instant::now() < until {
            if let Some(s) = connect(app, peer) {
                return Some(s);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        None
    }
}
