//! Notes tied to code, valid only while that code is unchanged.
//!
//! Nothing has to invalidate a note: its fingerprint either matches the code of today or it does
//! not. An outdated note never reaches a bundle as knowledge, only as an open question.

use crate::alloc::node_fp;
use crate::bundle::{Inv, Source, write_atomic};
use crate::git::Repo;
use crate::graph::Graph;
use anyhow::{Context, Result, bail};

pub const PATH: &str = ".ctx/memory.json";
const MAX_TEXT: usize = 500;

/// Same shape as an invariant: id, anchor, fingerprint, text.
pub type Note = Inv;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Valid,
    /// The code was changed since the note was written.
    Outdated,
    /// The code no longer exists under this name.
    Gone,
}

pub fn load(repo: &Repo) -> Result<Vec<Note>> {
    match std::fs::read_to_string(repo.root.join(PATH)) {
        Ok(s) => serde_json::from_str(&s).with_context(|| format!("invalid {PATH}")),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).context(PATH),
    }
}

fn save(repo: &Repo, notes: &[Note]) -> Result<()> {
    write_atomic(&repo.root.join(PATH), &(serde_json::to_string_pretty(notes)? + "\n"))
}

pub fn state(g: &Graph, src: &Source, n: &Note) -> State {
    match g.file(&n.path).and_then(|f| g.find_symbol(f, &n.symbol)) {
        None => State::Gone,
        Some(node) if node_fp(g, src, node) == n.fp => State::Valid,
        Some(_) => State::Outdated,
    }
}

/// `place` is `path#symbol`. The same text at the same place confirms an outdated note.
pub fn remember(repo: &Repo, g: &Graph, place: &str, text: &str) -> Result<Note> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() || text.len() > MAX_TEXT {
        bail!("a note needs between 1 and {MAX_TEXT} bytes of text");
    }
    let Some((path, symbol)) = place.split_once('#') else {
        bail!("a note belongs to code: name it as path#symbol")
    };
    let Some(node) = g.file(path).and_then(|f| g.find_symbol(f, symbol)) else {
        bail!("{path} has no symbol {symbol}")
    };
    let mut notes = load(repo)?;
    let fp = node_fp(g, &Source::new(repo), node);
    let known = notes.iter_mut().find(|n| n.path == path && n.symbol == symbol && n.text == text);
    let note = match known {
        Some(n) => {
            n.fp = fp;
            n.clone()
        }
        None => {
            let last = notes.iter().filter_map(|n| n.id.strip_prefix("N-")?.parse::<u32>().ok()).max();
            let id = format!("N-{}", last.unwrap_or(0) + 1);
            let n = Note { id, path: path.into(), symbol: symbol.into(), fp, text };
            notes.push(n.clone());
            n
        }
    };
    save(repo, &notes)?;
    Ok(note)
}

pub fn list(repo: &Repo, g: &Graph) -> Result<Vec<(Note, State)>> {
    let src = Source::new(repo);
    Ok(load(repo)?.into_iter().map(|n| (n.clone(), state(g, &src, &n))).collect())
}

/// Deletes everything that is no longer valid and returns it.
pub fn prune(repo: &Repo, g: &Graph) -> Result<Vec<Note>> {
    let (keep, gone): (Vec<_>, Vec<_>) = list(repo, g)?.into_iter().partition(|x| x.1 == State::Valid);
    if !gone.is_empty() {
        save(repo, &keep.into_iter().map(|x| x.0).collect::<Vec<_>>())?;
    }
    Ok(gone.into_iter().map(|x| x.0).collect())
}
