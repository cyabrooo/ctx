//! Local event log for `ctx stats`, under `.git/ctx/log.jsonl`. It never leaves the machine.

use crate::git::Repo;
use serde_json::{Value, json};
use std::io::Write;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const FILE: &str = "log.jsonl";
const MAX_SIZE: u64 = 10 << 20;

/// Appends one event. Logging must never break the actual work, so errors are ignored.
pub fn event(repo: &Repo, kind: &str, mut data: Value) {
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    data["ts"] = json!(ts);
    data["event"] = json!(kind);
    let path = repo.state_dir.join(FILE);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > MAX_SIZE) {
        let _ = std::fs::rename(&path, repo.state_dir.join("log.old.jsonl"));
    }
    let file = std::fs::OpenOptions::new().create(true).append(true).open(&path);
    if let Ok(mut f) = file {
        let _ = f.write_all(format!("{data}\n").as_bytes());
    }
}

/// Milliseconds since `start`, for events that report how long something took.
pub fn ms(start: Instant) -> u64 {
    start.elapsed().as_millis() as u64
}

pub fn read(repo: &Repo) -> Vec<Value> {
    ["log.old.jsonl", FILE]
        .iter()
        .filter_map(|f| std::fs::read_to_string(repo.state_dir.join(f)).ok())
        .flat_map(|s| s.lines().filter_map(|l| serde_json::from_str(l).ok()).collect::<Vec<_>>())
        .collect()
}
