//! Operations shared by the command line and the MCP server.

use crate::build::{self, Added};
use crate::bundle::{Bundle, Expansion, Source, State};
use crate::git::Repo;
use crate::seeds::Request;
use crate::{config::Config, index, log};
use anyhow::{Context, Result, bail};
use serde_json::json;

const DRAFT_NOTE: &str = "\nThis is a draft. Answer once: request missing code with ctx_expand (paths, symbols, reason), \
or call ctx_expand without paths and symbols to confirm. Work starts with the final bundle.\n";

const ACTIVE: &str = "active";

pub fn build(repo: &Repo, req: &Request, budget: Option<u32>, auto: bool) -> Result<Bundle> {
    let (g, _) = index::update(repo)?;
    let budget = match budget {
        Some(b) => b,
        None => Config::load(&repo.root)?.budget,
    };
    let state = if auto { State::Draft } else { State::Final };
    let b = build::build(repo, &g, req, budget, state)?;
    b.write(repo)?;
    set_active(repo, Some(&b))?;
    let files: std::collections::BTreeSet<&str> = b.all_blocks().map(|x| x.path.as_str()).collect();
    log::event(
        repo,
        "build",
        json!({"bundle": b.hash, "budget": b.budget, "used": b.used, "files": files.len(),
               "seeds": b.seeds.len(), "uncertainty": b.uncertainty.len()}),
    );
    Ok(b)
}

pub fn expand(repo: &Repo, want: Expansion) -> Result<(Bundle, Added)> {
    let mut b = current(repo)?;
    let (g, _) = index::update(repo)?;
    let before = b.used;
    let added = build::extend(repo, &g, &mut b, want)?;
    b.write(repo)?;
    set_active(repo, Some(&b))?;
    log::event(
        repo,
        "expand",
        json!({"bundle": b.hash, "tokens": b.used.saturating_sub(before), "blocks": added.blocks.len(),
               "missing": added.missing.len()}),
    );
    Ok((b, added))
}

pub fn current(repo: &Repo) -> Result<Bundle> {
    match Bundle::load(repo)? {
        Some(b) => Ok(b),
        None => bail!("no bundle; run ctx build (MCP: ctx_seed) first"),
    }
}

/// The bundle as an agent should read it.
pub fn render(repo: &Repo, b: &Bundle) -> String {
    let mut s = b.render(Some(&Source::new(repo)));
    if b.state == State::Draft {
        s += DRAFT_NOTE;
    }
    s
}

pub fn render_added(repo: &Repo, a: &Added) -> String {
    let src = Source::new(repo);
    let mut s = String::from("<expansion>\n");
    s.extend(a.blocks.iter().map(|b| b.render(Some(&src))));
    for m in &a.missing {
        s += &format!("  <missing>{}</missing>\n", m.replace('&', "&amp;").replace('<', "&lt;"));
    }
    s + "</expansion>\n"
}

/// Hooks only act on a bundle that was built in the running session.
pub fn set_active(repo: &Repo, b: Option<&Bundle>) -> Result<()> {
    let path = repo.state_dir.join(ACTIVE);
    match b {
        Some(b) => std::fs::write(&path, &b.commit).context("cannot mark bundle as active"),
        None => match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        },
    }
}

pub fn is_active(repo: &Repo) -> bool {
    repo.state_dir.join(ACTIVE).exists()
}
