use anyhow::Result;
use ctx_core::{git::Repo, index};
use notify::{RecursiveMode, Watcher};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

const QUIET: Duration = Duration::from_millis(250);

/// Re-indexes after each burst of file changes until the process is stopped.
pub fn run(repo: &Repo, mut done: impl FnMut(&index::Report) -> Result<()>) -> Result<()> {
    let (tx, rx) = channel();
    let git_dir = repo.root.join(".git");
    let mut watcher = notify::recommended_watcher(move |ev: notify::Result<notify::Event>| {
        if let Ok(ev) = ev
            && !matches!(ev.kind, notify::EventKind::Access(_))
            // Commits and checkouts move HEAD; everything else under .git is noise.
            && ev.paths.iter().any(|p| !p.starts_with(&git_dir) || p.ends_with("logs/HEAD"))
        {
            let _ = tx.send(());
        }
    })?;
    watcher.watch(&repo.root, RecursiveMode::Recursive)?;
    eprintln!("watching {}", repo.root.display());
    while rx.recv().is_ok() {
        // Wait until the burst is over.
        loop {
            match rx.recv_timeout(QUIET) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
        }
        match index::update(repo) {
            Ok((_, r)) if r.parsed + r.removed > 0 => done(&r)?,
            Ok(_) => {}
            Err(e) => eprintln!("index failed, will retry on the next change: {e:#}"),
        }
    }
    Ok(())
}
