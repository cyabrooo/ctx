//! Notes tied to code, valid only while that code is unchanged.

use crate::bundle::Inv;
use crate::git::Repo;
use anyhow::{Context, Result};

pub const PATH: &str = ".ctx/memory.json";

/// Same shape as an invariant: id, anchor, fingerprint, text.
pub type Note = Inv;

pub fn load(repo: &Repo) -> Result<Vec<Note>> {
    match std::fs::read_to_string(repo.root.join(PATH)) {
        Ok(s) => serde_json::from_str(&s).with_context(|| format!("invalid {PATH}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).context(PATH),
    }
}
