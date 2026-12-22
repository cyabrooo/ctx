//! Request in, bundle out.

use crate::alloc::{self, BudgetTooSmall, Item, Layout};
use crate::bundle::*;
use crate::git::Repo;
use crate::graph::*;
use crate::index::{self, OWN_DIR};
use crate::memory;
use crate::seeds::{self, Request};
use crate::tokens::{self, BYTES_PER_TOKEN};
use crate::{config, expand};
use anyhow::{Result, bail};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug)]
pub struct NoSeeds(pub Vec<String>);

impl fmt::Display for NoSeeds {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "the task names nothing that exists in this repository; add a stack trace, a failing test, a path or a symbol name"
        )?;
        for u in &self.0 {
            write!(f, "\n  {u}")?;
        }
        Ok(())
    }
}

impl std::error::Error for NoSeeds {}

pub fn build(repo: &Repo, g: &Graph, req: &Request, budget: u32, state: State) -> Result<Bundle> {
    let src = Source::new(repo);
    let seeds = seeds::collect(repo, g, req);
    if seeds.seeds.is_empty() {
        return Err(NoSeeds(seeds.unclear).into());
    }
    let reached = expand::reach(g, &seeds);
    let notes = memory::load(repo)?;
    let sel = alloc::allocate(g, &src, &seeds, &reached, &notes, budget)?;
    let mut b = Bundle {
        version: VERSION,
        commit: repo.head()?,
        state,
        budget,
        used: 0,
        hash: String::new(),
        seeds: sel.seeds,
        blocks: sel.blocks,
        tests: sel.tests,
        required: sel.required,
        invariants: sel.invariants,
        memory: sel.memory,
        uncertainty: sel.uncertainty,
        dirty: dirty(repo)?,
        expansions: Vec::new(),
    };
    b.seal(&src)?;
    Ok(b)
}

/// State of every path that already differs from HEAD.
fn dirty(repo: &Repo) -> Result<BTreeMap<String, String>> {
    let set = repo.dirty()?;
    Ok(set
        .into_iter()
        .filter(|p| !p.starts_with(OWN_DIR) || p == config::PATH)
        .map(|p| {
            let fp = file_fp(repo, &p);
            (p, fp)
        })
        .collect())
}

pub fn file_fp(repo: &Repo, path: &str) -> String {
    let full = repo.root.join(path);
    match std::fs::symlink_metadata(&full) {
        Ok(m) if m.is_symlink() => match std::fs::read_link(&full) {
            Ok(t) => index::hash(t.to_string_lossy().as_bytes()),
            Err(_) => ABSENT.into(),
        },
        _ => std::fs::read(&full).map_or(ABSENT.into(), |b| index::hash(&b)),
    }
}

#[derive(Debug, Default)]
pub struct Added {
    pub blocks: Vec<Block>,
    /// Requests that could not be served, with the reason.
    pub missing: Vec<String>,
}

/// Adds code to an existing bundle. An empty request only finalises a draft.
pub fn extend(repo: &Repo, g: &Graph, b: &mut Bundle, want: Expansion) -> Result<Added> {
    let head = repo.head()?;
    if b.commit != head {
        bail!(
            "bundle is stale: built at {}, HEAD is {head}; build a new one (ctx build, MCP: ctx_seed)",
            b.commit
        );
    }
    if want.reason.trim().is_empty() && !(want.paths.is_empty() && want.symbols.is_empty()) {
        bail!("an expansion needs a reason");
    }
    let src = Source::new(repo);
    let (reason, why) = (want.reason.clone(), format!("requested: {}", clip(&want.reason, 80)));
    let mut added = Added::default();
    let mut items: Vec<Item> = Vec::new();
    let mut push = |path: &str, start, end| {
        items.push(Item { path: path.into(), start, end, why: why.clone(), conf: EXACT })
    };

    for p in &want.paths {
        let (path, range) = split_range(p);
        let path = path.trim_start_matches("./").replace('\\', "/");
        let Some(f) = g.file(&path) else {
            if path.is_empty() || path.starts_with('/') || path.split('/').any(|c| c == "..") {
                added.missing.push(format!("{p}: outside the repository"));
            } else if repo.root.join(&path).exists() {
                added.missing.push(format!("{p}: not indexed (ignored, binary, a directory or too large)"));
            } else {
                push(&path, 0, 0); // a file the agent intends to create
            }
            continue;
        };
        let lines = g.files[f as usize].lines;
        match range {
            _ if lines == 0 => push(&path, 0, 0),
            Some((a, z)) if a >= 1 && a <= z && a <= lines => push(&path, a, z.min(lines)),
            Some(_) => added.missing.push(format!("{p}: file has {lines} lines")),
            None => {
                let size = tokens::estimate(src.text(&path, 1, lines).len());
                if size <= WHOLE_FILE {
                    push(&path, 1, lines);
                    continue;
                }
                // The head puts the file into the bundle, the outline shows what else there is.
                let first = g.nodes_of(f).skip(1).map(|n| g.nodes[n as usize].start).min();
                push(&path, 1, first.unwrap_or(1).saturating_sub(1).clamp(1, 40.min(lines)));
                let all = Item { path: path.clone(), start: 1, end: lines, why: String::new(), conf: EXACT };
                added.missing.push(format!(
                    "{path}: only its head, all {lines} lines are about {size} tokens. Request the parts you need{}",
                    outline(g, &all, &reason)
                ));
            }
        }
    }
    for s in &want.symbols {
        let (file, name) = match s.split_once('#') {
            Some((f, n)) => (Some(f), n),
            None => (None, s.as_str()),
        };
        let suffix = format!(".{name}");
        let mut hits: Vec<u32> = (0..g.nodes.len() as u32)
            .filter(|&i| {
                let n = &g.nodes[i as usize];
                (n.symbol == name || n.symbol.ends_with(&suffix)) && file.is_none_or(|f| g.path(i) == f)
            })
            .collect();
        if hits.len() > 1 && hits.iter().any(|&h| !g.is_test(h)) {
            hits.retain(|&h| !g.is_test(h));
        }
        match hits.len() {
            0 => added.missing.push(format!("{s}: no such symbol in the index{}", mentions(repo, name))),
            1..=5 => {
                for h in hits {
                    let n = &g.nodes[h as usize];
                    push(g.path(h), n.start, n.end);
                }
            }
            n => {
                let list: Vec<String> = hits
                    .iter()
                    .take(8)
                    .map(|&h| format!("{}#{}", g.path(h), g.nodes[h as usize].symbol))
                    .collect();
                added
                    .missing
                    .push(format!("{s}: {n} matches, pick one with path#symbol: {}", list.join(", ")));
            }
        }
    }

    // Everything already there keeps its place; the new code must fit into what is left.
    let mut layout = Layout::new(&src);
    let old: Vec<Item> = b
        .all_blocks()
        .map(|x| Item { path: x.path.clone(), start: x.start, end: x.end, why: x.why.clone(), conf: x.conf })
        .collect();
    layout.add(&old, usize::MAX);
    let mut next = b.clone();
    (next.blocks, next.tests) = (Vec::new(), Vec::new());
    next.state = State::Final;
    if !items.is_empty() || !want.reason.is_empty() {
        next.expansions.push(want);
    }
    (next.used, next.hash) = (b.budget, format!("blake3:{}", "0".repeat(64)));
    let frame = next.render(None).len() + "<blocks>\n</blocks>\n<tests>\n</tests>\n".len();
    let total = b.budget as usize * BYTES_PER_TOKEN;
    let limit = total.saturating_sub(frame);
    if !layout.add(&items, limit) {
        // Not everything fits. Take what does, and say how to ask for a part of the rest.
        let first = items[0].clone();
        let mut fitting = Vec::new();
        for i in items {
            if layout.add(std::slice::from_ref(&i), limit) {
                fitting.push(i);
                continue;
            }
            let size = tokens::estimate(src.text(&i.path, i.start, i.end).len());
            let left = (limit - layout.bytes().min(limit)) / BYTES_PER_TOKEN;
            let parts = outline(g, &i, &reason);
            added.missing.push(format!(
                "{}:{}-{}: about {size} tokens, {left} are left. Request a part{parts}",
                i.path, i.start, i.end
            ));
        }
        items = fitting;
        if items.is_empty() {
            layout.add(&[first], usize::MAX);
            let minimum = tokens::estimate(frame + layout.bytes());
            let e = anyhow::Error::from(BudgetTooSmall { budget: b.budget, minimum });
            return Err(e.context(added.missing.join("\n")));
        }
    }
    (next.blocks, next.tests) = layout.blocks();
    next.seal(&src)?;

    let mut answer = Layout::new(&src);
    answer.add(&items, usize::MAX);
    let (mut code, tests) = answer.blocks();
    code.extend(tests);
    added.blocks = code;
    *b = next;
    Ok(added)
}

/// Larger files are not added whole, unless a line range asks for it.
const WHOLE_FILE: u32 = 4000;

/// Class attributes and the like are no symbols, but the text search knows them.
fn mentions(repo: &Repo, name: &str) -> String {
    let last = name.rsplit('.').next().unwrap_or(name);
    let args = ["grep", "-n", "-w", "-I", "-F", "--untracked", "--no-color", "-e", last, "--"];
    let out = repo.git(&args).unwrap_or_default();
    let lines: Vec<&str> = out.lines().collect();
    if last.len() < 4 || lines.is_empty() {
        return String::new();
    }
    let shown: Vec<String> = lines.iter().take(8).map(|l| l.chars().take(140).collect()).collect();
    let more = lines.len().checked_sub(9).map_or(String::new(), |n| format!("\n… {} more", n + 1));
    format!("; the text occurs at\n{}{more}", shown.join("\n"))
}

/// Symbols inside a range that was too large, those the reason speaks of first.
fn outline(g: &Graph, i: &Item, reason: &str) -> String {
    const MAX: usize = 20;
    let words: BTreeSet<String> = seeds::subwords(reason).into_iter().collect();
    let mut parts: Vec<(usize, u32)> = g
        .file(&i.path)
        .into_iter()
        .flat_map(|f| g.nodes_of(f))
        .filter(|&n| {
            let x = &g.nodes[n as usize];
            x.kind != NodeKind::Module && i.start <= x.start && x.end <= i.end
        })
        .map(|n| {
            (seeds::subwords(g.nodes[n as usize].name()).iter().filter(|w| words.contains(*w)).count(), n)
        })
        .collect();
    let total = parts.len();
    parts.sort_by_key(|&(hits, n)| (std::cmp::Reverse(hits), g.nodes[n as usize].parent.is_some(), n));
    parts.truncate(MAX);
    parts.sort_by_key(|p| p.1);
    if parts.is_empty() {
        return ", for example as path:10-60".into();
    }
    let list: Vec<String> = parts
        .iter()
        .map(|&(_, n)| {
            let x = &g.nodes[n as usize];
            format!("{} {}-{}", x.symbol, x.start, x.end)
        })
        .collect();
    let more = if total > MAX { format!(", … ({total} in all)") } else { String::new() };
    format!(" by range or symbol: {}{more}", list.join(", "))
}

/// `path:10-20` or `path:10`
pub(crate) fn split_range(p: &str) -> (&str, Option<(u32, u32)>) {
    if let Some((path, r)) = p.rsplit_once(':') {
        let (a, z) = r.split_once('-').unwrap_or((r, r));
        if let (Ok(a), Ok(z)) = (a.parse(), z.parse()) {
            return (path, Some((a, z)));
        }
    }
    (p, None)
}

fn clip(s: &str, n: usize) -> String {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ").replace(';', ",");
    if s.chars().count() > n { s.chars().take(n - 1).chain(['…']).collect() } else { s }
}
