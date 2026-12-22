//! Operations shared by the command line and the MCP server.

use crate::build::{self, Added, file_fp};
use crate::bundle::{Bundle, Expansion, Source, State};
use crate::git::Repo;
use crate::seeds::Request;
use crate::{config::Config, index, log, tokens};
use anyhow::{Context, Result, bail};
use serde_json::json;
use std::time::Instant;

const DRAFT_NOTE: &str = "\nThis is a draft. Answer once: request missing code with ctx_expand (paths, symbols, reason), \
or call ctx_expand without paths and symbols to confirm. Work starts with the final bundle.\n";

const ACTIVE: &str = "active";

pub fn build(repo: &Repo, req: &Request, budget: Option<u32>, auto: bool) -> Result<Bundle> {
    let start = Instant::now();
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
               "seeds": b.seeds.len(), "uncertainty": b.uncertainty.len(), "ms": log::ms(start)}),
    );
    Ok(b)
}

pub fn expand(repo: &Repo, want: Expansion) -> Result<(Bundle, Added)> {
    let start = Instant::now();
    let mut b = current(repo)?;
    let (g, _) = index::update(repo)?;
    let before = b.used;
    let wish = json!({"reason": want.reason, "paths": want.paths, "symbols": want.symbols});
    let added = build::extend(repo, &g, &mut b, want).inspect_err(|e| {
        log::event(
            repo,
            "expand_refused",
            json!({"wish": wish, "error": e.to_string(), "ms": log::ms(start)}),
        );
    })?;
    b.write(repo)?;
    set_active(repo, Some(&b))?;
    log::event(
        repo,
        "expand",
        json!({"bundle": b.hash, "wish": wish, "tokens": b.used.saturating_sub(before), "blocks": added.blocks.len(),
               "missing": added.missing.len(), "ms": log::ms(start)}),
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

/// Current text of code that belongs to the bundle, with line numbers. `what` is `path`,
/// `path:10-20` or `path#symbol`. Unchanged code outside the blocks needs an expansion.
pub fn read(repo: &Repo, what: &str) -> Result<String> {
    let b = current(repo)?;
    let (place, symbol) = what.split_once('#').map_or((what, None), |(p, s)| (p, Some(s)));
    let (path, mut range) = match symbol {
        Some(_) => (place, None),
        None => build::split_range(place),
    };
    let path = path.trim_start_matches("./").replace('\\', "/");
    if !b.has_path(&path) {
        bail!("{path} is not part of the bundle; request it with ctx_expand");
    }
    let src = Source::new(repo);
    let total = src.lines(&path).len() as u32;
    if let Some(name) = symbol {
        let (g, _) = index::update(repo)?;
        let node = g.file(&path).and_then(|f| g.find_symbol(f, name));
        let Some(n) = node.map(|n| &g.nodes[n as usize]) else { bail!("{path} has no symbol {name}") };
        range = Some((n.start, n.end));
    }
    let blocks: Vec<(u32, u32)> =
        b.all_blocks().filter(|x| x.path == path && !x.is_planned()).map(|x| (x.start, x.end)).collect();
    // Once a file was edited, the old line numbers say nothing any more.
    let edited = blocks.is_empty()
        || b.all_blocks().any(|x| x.path == path && src.fp(&path, x.start, x.end) != x.fp)
        || b.dirty
            .get(&path)
            .map_or_else(|| is_changed(repo, &path), |fp| Ok(*fp != file_fp(repo, &path)))?;
    let parts = match range {
        Some((a, z)) => {
            if a == 0 || a > z || a > total {
                bail!("{path} has {total} lines");
            }
            if !edited && !blocks.iter().any(|&(s, e)| s <= a && z.min(total) <= e) {
                let have: Vec<String> = blocks.iter().map(|(s, e)| format!("{s}-{e}")).collect();
                bail!("the bundle has lines {} of {path}; request more with ctx_expand", have.join(", "));
            }
            vec![(a, z.min(total))]
        }
        None if edited => vec![(1, total)],
        None => blocks,
    };
    let mut out = String::new();
    for (i, (a, z)) in parts.into_iter().enumerate() {
        if i > 0 {
            out += "...\n";
        }
        for (n, line) in (a..=z).zip(src.text(&path, a, z).split('\n')) {
            out += &format!("{n}\t{line}\n");
        }
    }
    let size = tokens::estimate(out.len());
    if size > b.budget {
        bail!("{path} is about {size} tokens long; ask for a line range");
    }
    Ok(out)
}

fn is_changed(repo: &Repo, path: &str) -> Result<bool> {
    Ok(repo.dirty()?.contains(path))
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
