//! `--watch`: tell the event loop when the project file changes on disk.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use anyhow::{anyhow, Context, Result};
use notify::{EventKind, RecursiveMode, Watcher};
use winit::event_loop::EventLoopProxy;

use super::app::UserEvent;

pub const DEBOUNCE: Duration = Duration::from_millis(200);

/// Starts watching. Keep the returned watcher alive for as long as reloads are wanted.
pub fn spawn(path: &Path, proxy: EventLoopProxy<UserEvent>) -> Result<notify::RecommendedWatcher> {
    let path = std::fs::canonicalize(path).with_context(|| format!("cannot watch {}", path.display()))?;
    let name = path.file_name().map(|n| n.to_os_string()).context("the project path has no file name")?;
    // Watch the folder, not the file: editors (and our own `save`) replace the file by renaming.
    let dir = path.parent().context("the project file has no parent folder")?.to_path_buf();
    let (tx, rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher = notify::recommended_watcher(tx).map_err(|e| anyhow!("cannot watch files: {e}"))?;
    watcher.watch(&dir, RecursiveMode::NonRecursive).map_err(|e| anyhow!("cannot watch {}: {e}", dir.display()))?;
    let relevant = move |ev: &notify::Event| {
        !matches!(ev.kind, EventKind::Access(_)) && ev.paths.iter().any(|p| p.file_name() == Some(name.as_os_str()))
    };
    std::thread::Builder::new().name("watch".into()).spawn(move || {
        while let Ok(ev) = rx.recv() {
            match ev {
                Ok(ev) if relevant(&ev) => {}
                Ok(_) => continue,
                Err(e) => {
                    log::warn!("file watch: {e}");
                    continue;
                }
            }
            // Wait until the folder has been quiet for DEBOUNCE (at most 2 s), then reload once.
            let started = std::time::Instant::now();
            while rx.recv_timeout(DEBOUNCE).is_ok() && started.elapsed() < Duration::from_secs(2) {}
            if proxy.send_event(UserEvent::FileChanged).is_err() {
                break;
            }
        }
    })?;
    Ok(watcher)
}
