//! Keeps the SQLite index in step with the work tree.

use crate::git::Repo;
use crate::graph::{Graph, is_test_path};
use crate::resolve;
use crate::store::{Coverage, Entry, Store};
use anyhow::{Context, Result, bail};
use ctx_parse::Lang;
use rayon::prelude::*;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;
use std::time::Instant;

/// Larger files are generated or data; they stay out of the graph.
const MAX_FILE: u64 = 2 << 20;
/// Bundles and derived state are not project content.
pub const OWN_DIR: &str = ".ctx/";

#[derive(Debug, Default, Serialize)]
pub struct Report {
    pub files: usize,
    pub lines: u64,
    pub nodes: usize,
    pub edges: usize,
    pub parsed: usize,
    pub removed: usize,
    pub full_scan: bool,
    pub millis: u64,
}

pub fn hash(bytes: &[u8]) -> String {
    blake3::hash(bytes).to_hex()[..32].to_string()
}

/// Brings the index up to date and returns the graph.
pub fn update(repo: &Repo) -> Result<(Graph, Report)> {
    let t = Instant::now();
    let mut store = Store::open(&repo.state_dir, &repo.repo_id)?;
    let mut report = Report::default();
    let head = repo.head()?;
    let dirty = repo.dirty()?;
    let known = store.hashes()?;

    // Increment: what changed between the last indexed commit and HEAD, what is dirty now,
    // and what was dirty then (it may have been reverted since).
    let last = store.meta("head")?;
    let increment = match &last {
        Some(l) if *l == head => Some(BTreeSet::new()),
        Some(l) => repo.changed_between(l, &head).ok(),
        None => None,
    };
    let candidates: BTreeSet<String> = match increment {
        Some(mut set) => {
            let before = store.meta("dirty")?.unwrap_or_default();
            set.extend(serde_json::from_str::<BTreeSet<String>>(&before).unwrap_or_default());
            set.extend(dirty.iter().cloned());
            set
        }
        None => {
            report.full_scan = true;
            let mut set = repo.tracked()?;
            set.extend(dirty.iter().cloned());
            set.extend(known.keys().cloned());
            set
        }
    };

    // Deep syntax trees are walked recursively, hence the generous stack.
    let pool = rayon::ThreadPoolBuilder::new().stack_size(32 << 20).build()?;
    let results: Vec<(String, Option<Entry>)> = pool.install(|| {
        candidates
            .into_par_iter()
            .filter(|p| !p.starts_with(OWN_DIR) && !p.ends_with('/'))
            .filter_map(|p| {
                let bytes = read(&repo.root.join(&p));
                match bytes {
                    None => known.contains_key(&p).then_some((p, None)),
                    Some(b) => {
                        let h = hash(&b);
                        if known.get(&p) == Some(&h) {
                            return None;
                        }
                        let e = entry(&p, &b, h);
                        Some((p, Some(e)))
                    }
                }
            })
            .collect()
    });

    let mut changed = BTreeMap::new();
    let mut removed = Vec::new();
    for (p, e) in results {
        match e {
            Some(e) => {
                changed.insert(p, e);
            }
            None => removed.push(p),
        }
    }
    report.parsed = changed.len();
    report.removed = removed.len();
    if !changed.is_empty() || !removed.is_empty() {
        store.update_files(&changed, &removed)?;
    }

    let graph = if store.meta("graph")?.is_none() {
        let entries = store.entries()?;
        let g = resolve::build(&repo.repo_id, &entries, &store.coverage()?);
        store.write_graph(&g)?;
        g
    } else {
        store.load_graph()?
    };
    store.set_meta("head", &head)?;
    store.set_meta("dirty", &serde_json::to_string(&dirty)?)?;

    report.files = graph.files.len();
    report.lines = graph.files.iter().map(|f| f.lines as u64).sum();
    report.nodes = graph.nodes.len();
    report.edges = graph.edges.len();
    report.millis = t.elapsed().as_millis() as u64;
    Ok((graph, report))
}

/// The graph as it was at `commit`, given the paths that differ since. Not stored.
pub fn graph_at(repo: &Repo, commit: &str, changed: &BTreeSet<String>) -> Result<Graph> {
    let store = Store::open(&repo.state_dir, &repo.repo_id)?;
    let mut entries = store.entries()?;
    for p in changed {
        entries.remove(p);
        if let Some(text) = repo.show(commit, p) {
            let bytes = text.as_bytes();
            entries.insert(p.clone(), entry(p, bytes, hash(bytes)));
        }
    }
    Ok(resolve::build(&repo.repo_id, &entries, &store.coverage()?))
}

/// Regular, reasonably sized text files only. Symlinks could point outside the repository.
fn read(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    (!bytes[..bytes.len().min(8000)].contains(&0)).then_some(bytes)
}

fn entry(path: &str, bytes: &[u8], hash: String) -> Entry {
    let text = String::from_utf8_lossy(bytes);
    let lines = ctx_parse::count_lines(&text);
    let minified = bytes.len() as u32 / lines.max(1) > 400;
    let facts = Lang::from_path(path).filter(|_| !minified).and_then(|l| ctx_parse::parse(l, &text).ok());
    let is_package = path == "package.json" || path.ends_with("/package.json");
    let package = is_package
        .then(|| {
            serde_json::from_str::<serde_json::Value>(&text).ok()?.get("name")?.as_str().map(str::to_string)
        })
        .flatten();
    Entry { hash, lines, facts, package }
}

/// A Cobertura report (`coverage.xml`) in the terms of lcov. It cannot say which test ran a
/// line, so `--coverage-test` has to.
fn cobertura_as_lcov(xml: &str) -> String {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"<(/?)(source|class|line)\b([^>]*)>([^<]*)").unwrap());
    static ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([\w-]+)\s*=\s*"([^"]*)""#).unwrap());
    let mut out = String::new();
    let mut source = "";
    for c in TAG.captures_iter(xml) {
        let attr = |k: &str| {
            ATTR.captures_iter(c.get(3).unwrap().as_str()).find(|a| &a[1] == k).map(|a| a[2].to_string())
        };
        match (&c[1], &c[2]) {
            ("", "source") if source.is_empty() => source = c.get(4).unwrap().as_str().trim(),
            ("", "class") => {
                let file = attr("filename").unwrap_or_default();
                let dir = if file.starts_with('/') { "" } else { source.trim_end_matches('/') };
                let sep = if dir.is_empty() { "" } else { "/" };
                out += &format!("SF:{dir}{sep}{file}\n");
            }
            ("/", "class") => out += "end_of_record\n",
            ("", "line") => {
                if let (Some(n), Some(h)) = (attr("number"), attr("hits")) {
                    out += &format!("DA:{n},{h}\n");
                }
            }
            _ => {}
        }
    }
    out
}

/// Imports an lcov or Cobertura report. In lcov `TN:` names the test file; `default_test` fills
/// in where the report does not say.
pub fn import_coverage(repo: &Repo, report: &str, default_test: Option<&str>) -> Result<usize> {
    let xml = report.trim_start_matches('\u{feff}').trim_start().starts_with('<');
    let lcov = if xml { cobertura_as_lcov(report) } else { report.to_string() };
    let mut store = Store::open(&repo.state_dir, &repo.repo_id)?;
    let known = store.hashes()?;
    let rel = |p: &str| -> Option<String> {
        let p = p.replace('\\', "/");
        let root = repo.root.to_string_lossy().replace('\\', "/");
        let p = p.strip_prefix(&format!("{root}/")).unwrap_or(&p).trim_start_matches("./");
        known.contains_key(p).then(|| p.to_string())
    };
    let mut items = Vec::new();
    let (mut test, mut file, mut lines) = (default_test.map(str::to_string), None, Vec::new());
    for l in lcov.lines() {
        if let Some(t) = l.strip_prefix("TN:") {
            if !t.trim().is_empty() {
                test = Some(t.trim().to_string());
            }
        } else if let Some(f) = l.strip_prefix("SF:") {
            file = rel(f.trim());
            lines.clear();
        } else if let Some(d) = l.strip_prefix("DA:") {
            let mut parts = d.split(',');
            let n = parts.next().and_then(|n| n.parse::<u32>().ok());
            let hits = parts.next().and_then(|n| n.parse::<u64>().ok());
            if let (Some(n), Some(1..)) = (n, hits) {
                lines.push(n);
            }
        } else if l == "end_of_record" {
            let t = test.as_deref().and_then(rel);
            if let (Some(t), Some(f)) = (t, file.take())
                && !is_test_path(&f)
                && !lines.is_empty()
            {
                items.push(Coverage { hash: known[&f].clone(), test: t, path: f, lines: lines.clone() });
            }
        }
    }
    if items.is_empty() {
        bail!(
            "no usable records: TN: (or --coverage-test) must name an indexed test file and SF: an indexed source file"
        );
    }
    store.add_coverage(&items).context("cannot store coverage")?;
    Ok(items.len())
}
