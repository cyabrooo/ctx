//! The gate. Red means: not done.

mod runner;

use anyhow::{Context, Result, bail};
use ctx_core::alloc::sha1_fp;
use ctx_core::build::file_fp;
use ctx_core::bundle::{ABSENT, Bundle, Source, State, write_atomic};
use ctx_core::config::{self, Config};
use ctx_core::git::Repo;
use ctx_core::graph::{Edge, EdgeKind, Graph, RESOLVED};
use ctx_core::index::{self, OWN_DIR};
use ctx_core::log;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

pub use runner::TestRun;

const RECEIPT: &str = "receipt.json";
const VERDICT: &str = "verdict.json";
const ARTIFACTS: &str = "artifacts.json";
/// In the work tree, so that reviewers and CI see what was confirmed and why.
const ACKS: &str = ".ctx/acks.json";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// The bundle does not belong to this commit, or was never finalised.
    StaleBundle,
    DraftBundle,
    /// A changed path is not part of the bundle.
    OutsideBundle,
    /// Code that depends on a changed contract was neither read nor updated.
    IgnoredRelevance,
    InvariantTouched,
    /// A test the bundle requires is gone, so its silence proves nothing.
    RequiredTestRemoved,
    TestsFailed,
    /// No test command, so nothing proves the change.
    TestsMissing,
}

#[derive(Clone, Debug, Serialize)]
pub struct Violation {
    pub kind: Kind,
    pub path: String,
    pub detail: String,
    /// What to do about it.
    pub fix: String,
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub green: bool,
    pub bundle: String,
    pub base: String,
    pub changed: Vec<String>,
    pub violations: Vec<Violation>,
    pub warnings: Vec<String>,
    pub tests: Vec<TestRun>,
    #[serde(skip)]
    start: Instant,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Compare against this commit instead of HEAD; the bundle must have been built there.
    pub base: Option<String>,
    /// Report green without test evidence. Shown as a warning, never silent.
    pub skip_tests: bool,
}

#[derive(Serialize, Deserialize)]
struct Receipt {
    base: String,
    tree: String,
}

/// The last complete check, so that nobody pays twice for the same answer.
#[derive(Clone, Serialize, Deserialize)]
pub struct Verdict {
    /// Everything the result depends on, see [`key`].
    pub key: String,
    /// End of the check or of the last block because of it, in milliseconds.
    pub at: u64,
    pub green: bool,
    /// Only a human can resolve what is left.
    pub human: bool,
    /// The agent was let go although this is red. That is not an approval.
    pub released: bool,
    pub text: String,
}

/// Where the work stands, without running anything.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Unchanged,
    Verified,
    Unverified,
}

#[derive(Clone, Serialize, Deserialize)]
struct Ack {
    id: String,
    path: String,
    symbol: String,
    /// Fingerprint of the accepted new version.
    fp: String,
    reason: String,
}

pub fn verify(repo: &Repo, opts: &Options) -> Result<Report> {
    let Some(bundle) = Bundle::load(repo)? else { bail!("no bundle; run ctx build first") };
    let base = match &opts.base {
        Some(b) => repo.commit(b)?,
        None => repo.head()?,
    };
    let mut r = Report {
        green: false,
        bundle: bundle.hash.clone(),
        base: base.clone(),
        changed: Vec::new(),
        violations: Vec::new(),
        warnings: Vec::new(),
        tests: Vec::new(),
        start: Instant::now(),
    };
    if bundle.commit != base {
        r.violations.push(Violation {
            kind: Kind::StaleBundle,
            path: String::new(),
            detail: format!("bundle was built at {}, compared commit is {base}", bundle.commit),
            fix: format!(
                "if the new commits are the work done with this bundle: ctx verify --base {}; otherwise build a new bundle",
                bundle.commit
            ),
        });
        return finish(repo, &bundle, r, None, !opts.skip_tests);
    }
    if bundle.state == State::Draft {
        r.violations.push(Violation {
            kind: Kind::DraftBundle,
            path: String::new(),
            detail: "the mandatory expansion step was skipped".into(),
            fix: "confirm or extend the bundle with ctx expand (MCP: ctx_expand)".into(),
        });
    }

    let changed = changed_paths(repo, &bundle, &base)?;
    r.changed = changed.iter().cloned().collect();
    for p in changed.iter().filter(|p| !bundle.has_path(p)) {
        r.violations.push(Violation {
            kind: Kind::OutsideBundle,
            path: p.clone(),
            detail: "changed, but not part of the bundle".into(),
            fix: format!("undo it, or justify it: ctx expand --path {p} --reason \"…\" (MCP: ctx_expand)"),
        });
    }

    if !changed.is_empty() {
        let (new, _) = index::update(repo)?;
        let old = index::graph_at(repo, &base, &changed)?;
        relevance(&bundle, &old, &new, &changed, &mut r);
        invariants(repo, &bundle, &old, &new, &changed, &mut r)?;
        required_tests(&bundle, &new, &changed, &mut r);
    }
    foreign_access(repo, &mut r);

    if opts.skip_tests {
        r.warnings.push("tests were not run (--no-tests); this result proves nothing about behaviour".into());
    } else {
        let config = Config::load(&repo.root)?;
        let before = repo.changed_since(&base)?;
        let runs = runner::run(repo, &config, &bundle, &changed)?;
        remember_artifacts(repo, &before, &changed, &base)?;
        match runs {
            None => r.violations.push(Violation {
                kind: Kind::TestsMissing,
                path: config::PATH.into(),
                detail: "no test command configured".into(),
                fix: format!("set test = [\"…\", \"{{tests}}\"] in {}", config::PATH),
            }),
            Some(runs) => {
                for t in runs.iter().filter(|t| !t.passed) {
                    r.violations.push(Violation {
                        kind: Kind::TestsFailed,
                        path: String::new(),
                        detail: format!("{}: {}", t.command.join(" "), t.outcome),
                        fix: "fix the code, then verify again".into(),
                    });
                }
                r.tests = runs;
            }
        }
    }
    let tree = (!opts.skip_tests).then(|| tree_state(repo, &changed));
    finish(repo, &bundle, r, tree, !opts.skip_tests)
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

/// Hash over the changes and everything else that decides about them: commit, bundle, confirmed
/// invariants and configuration.
pub fn key(repo: &Repo, b: &Bundle) -> Result<String> {
    let mut h = blake3::Hasher::new();
    for part in [&repo.head()?, &b.hash, &state(repo, b)?, &file_fp(repo, ACKS), &file_fp(repo, config::PATH)]
    {
        h.update(format!("{part}\n").as_bytes());
    }
    Ok(h.finalize().to_hex().to_string())
}

pub fn last_verdict(repo: &Repo) -> Option<Verdict> {
    serde_json::from_str(&std::fs::read_to_string(repo.state_dir.join(VERDICT)).ok()?).ok()
}

/// Stores the verdict with the current time.
pub fn keep_verdict(repo: &Repo, v: &mut Verdict) -> Result<()> {
    v.at = now();
    std::fs::write(repo.state_dir.join(VERDICT), serde_json::to_string(v)?).context("cannot write verdict")
}

/// Waits until `gap` has passed since the verdict. A clock that was set back does not make it longer.
pub fn pause(v: &Verdict, gap: Duration) {
    let passed = Duration::from_millis(now().saturating_sub(v.at));
    std::thread::sleep(gap.saturating_sub(passed));
}

/// Verified is only what passed the whole gate in exactly this state. Everything else that was
/// changed is unverified, no matter how the session ended.
pub fn status(repo: &Repo) -> Result<Status> {
    let b = ctx_core::ops::current(repo)?;
    Ok(if already_verified(repo, &b)? {
        Status::Verified
    } else if changed_paths(repo, &b, &b.commit)?.is_empty() {
        Status::Unchanged
    } else {
        Status::Unverified
    })
}

fn finish(repo: &Repo, b: &Bundle, mut r: Report, tree: Option<String>, tested: bool) -> Result<Report> {
    r.violations.sort_by(|a, b| (a.kind, &a.path, &a.detail).cmp(&(b.kind, &b.path, &b.detail)));
    r.green = r.violations.is_empty();
    if let (true, Some(tree)) = (r.green, tree) {
        let receipt = Receipt { base: r.base.clone(), tree };
        std::fs::write(repo.state_dir.join(RECEIPT), serde_json::to_string(&receipt)?)
            .context("cannot write receipt")?;
    }
    if tested {
        let human = |v: &Violation| matches!(v.kind, Kind::InvariantTouched | Kind::TestsMissing);
        let human = !r.green && r.violations.iter().all(human);
        let (green, text) = (r.green, r.text());
        keep_verdict(repo, &mut Verdict { key: key(repo, b)?, at: 0, green, human, released: false, text })?;
    }
    let kinds: BTreeSet<Kind> = r.violations.iter().map(|v| v.kind).collect();
    log::event(
        repo,
        "verify",
        json!({"bundle": r.bundle, "green": r.green, "kinds": kinds, "changed": r.changed.len(),
               "ms": log::ms(r.start), "tests_ms": r.tests.iter().map(|t| t.ms).sum::<u64>()}),
    );
    Ok(r)
}

/// Paths changed since the bundle was built. Work that was already uncommitted then does
/// not count, unless it was touched again. Neither do files that running the tests creates.
pub fn changed_paths(repo: &Repo, b: &Bundle, base: &str) -> Result<BTreeSet<String>> {
    let mut set = repo.changed_since(base)?;
    set.extend(b.dirty.keys().cloned());
    let artifacts = load_artifacts(repo);
    set.retain(|p| {
        let own = p.starts_with(OWN_DIR) && p != config::PATH;
        let known = b.dirty.get(p).or_else(|| artifacts.get(p));
        !own && !is_cache(p) && known.is_none_or(|fp| *fp != file_fp(repo, p))
    });
    Ok(set)
}

/// Caches that tools write next to the code, in case .gitignore does not cover them.
fn is_cache(path: &str) -> bool {
    path.split('/').any(|c| {
        matches!(
            c,
            "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" | ".coverage" | ".DS_Store"
        )
    })
}

/// Files the gate's own test run has left behind, with their fingerprints.
fn load_artifacts(repo: &Repo) -> BTreeMap<String, String> {
    std::fs::read_to_string(repo.state_dir.join(ARTIFACTS))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn remember_artifacts(
    repo: &Repo,
    before: &BTreeSet<String>,
    changed: &BTreeSet<String>,
    base: &str,
) -> Result<()> {
    let mut known = load_artifacts(repo);
    let old = known.clone();
    for p in repo.changed_since(base)? {
        // Something the agent has touched never becomes an artefact.
        if !before.contains(&p) || (known.contains_key(&p) && !changed.contains(&p)) {
            let fp = file_fp(repo, &p);
            known.insert(p, fp);
        }
    }
    known.retain(|p, _| repo.root.join(p).exists());
    if known != old {
        std::fs::write(repo.state_dir.join(ARTIFACTS), serde_json::to_string(&known)?)?;
    }
    Ok(())
}

fn tree_state(repo: &Repo, changed: &BTreeSet<String>) -> String {
    let mut h = blake3::Hasher::new();
    for p in changed {
        h.update(format!("{}:{p}:{}\n", p.len(), file_fp(repo, p)).as_bytes());
    }
    h.finalize().to_hex().to_string()
}

/// Identifies the current state of everything that was changed.
pub fn state(repo: &Repo, b: &Bundle) -> Result<String> {
    Ok(tree_state(repo, &changed_paths(repo, b, &b.commit)?))
}

/// Has exactly this state of the work tree passed the gate already? Survives a commit.
pub fn already_verified(repo: &Repo, b: &Bundle) -> Result<bool> {
    let Ok(text) = std::fs::read_to_string(repo.state_dir.join(RECEIPT)) else { return Ok(false) };
    let Ok(receipt) = serde_json::from_str::<Receipt>(&text) else { return Ok(false) };
    if receipt.base != b.commit {
        return Ok(false);
    }
    Ok(receipt.tree == state(repo, b)?)
}

/// Changed or removed contracts: every certain dependent must be known to whoever changed them.
fn relevance(b: &Bundle, old: &Graph, new: &Graph, changed: &BTreeSet<String>, r: &mut Report) {
    let mut unseen: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for path in changed {
        let Some(f) = old.file(path) else { continue };
        for n in old.nodes_of(f).skip(1) {
            let was = &old.nodes[n as usize];
            let now = new.file(path).and_then(|f| new.find_symbol(f, &was.symbol));
            let now = now.map(|i| &new.nodes[i as usize]);
            if now.is_some_and(|x| x.body == was.body) {
                continue;
            }
            let contract = match now {
                None => Some("was removed"),
                Some(x) if x.sig != was.sig => Some("changed its signature"),
                _ => None,
            };
            // An import only breaks if the name disappears; test coverage never does.
            let removed = now.is_none();
            let depends = |e: &&Edge| {
                e.conf >= RESOLVED && e.kind != EdgeKind::Covers && (removed || e.kind != EdgeKind::Import)
            };
            let mut seen = BTreeSet::new();
            for e in old.in_edges(n).filter(depends) {
                let from = old.path(e.src);
                if changed.contains(from) || b.has_path(from) || !seen.insert(from) {
                    continue;
                }
                match contract {
                    Some(what) => r.violations.push(Violation {
                        kind: Kind::IgnoredRelevance,
                        path: from.to_string(),
                        detail: format!(
                            "{path}#{} {what}, but {from}:{} depends on it and was neither read nor updated",
                            was.symbol, e.line
                        ),
                        fix: format!(
                            "check it: ctx expand --path {from} --reason \"dependent of {}\" (MCP: ctx_expand)",
                            was.symbol
                        ),
                    }),
                    None => {
                        unseen.entry(from.to_string()).or_default().insert(was.symbol.clone());
                    }
                }
            }
        }
    }
    if !unseen.is_empty() {
        // One line: a hint for the reviewer, not a list of things to do.
        let list: Vec<String> = unseen
            .iter()
            .take(5)
            .map(|(from, s)| format!("{from} ({})", s.iter().take(3).cloned().collect::<Vec<_>>().join(", ")))
            .collect();
        let more = unseen.len().checked_sub(6).map_or(String::new(), |n| format!(" and {} more", n + 1));
        r.warnings.push(format!(
            "changed code with an unchanged signature is also used outside the bundle: {}{more}",
            list.join(", ")
        ));
    }
}

fn required_tests(b: &Bundle, new: &Graph, changed: &BTreeSet<String>, r: &mut Report) {
    for t in b.required.iter().filter(|t| changed.contains(&t.path)) {
        let file = new.file(&t.path);
        let gone: Vec<&str> = match file {
            None => vec!["the file"],
            Some(f) => {
                let missing = t.symbols.iter().filter(|s| new.find_symbol(f, s).is_none());
                missing.map(String::as_str).collect()
            }
        };
        if !gone.is_empty() {
            r.violations.push(Violation {
                kind: Kind::RequiredTestRemoved,
                path: t.path.clone(),
                detail: format!("{} was removed, but is required ({})", gone.join(", "), t.why),
                fix: "restore it under the same name; other tests may be added".into(),
            });
        }
    }
}

fn invariants(
    repo: &Repo,
    b: &Bundle,
    old: &Graph,
    new: &Graph,
    changed: &BTreeSet<String>,
    r: &mut Report,
) -> Result<()> {
    // The old graph knows every invariant of the changed files, the bundle those it promised.
    let mut all: BTreeMap<(String, String, String), String> = BTreeMap::new();
    for i in &old.invariants {
        let (path, node) = (old.path(i.node), &old.nodes[i.node as usize]);
        if changed.contains(path) {
            all.insert((i.id.clone(), path.to_string(), node.symbol.clone()), i.text.clone());
        }
    }
    for i in b.invariants.iter().filter(|i| changed.contains(&i.path)) {
        all.insert((i.id.clone(), i.path.clone(), i.symbol.clone()), i.text.clone());
    }
    let acks = load_acks(repo);
    let src = Source::new(repo);
    for ((id, path, symbol), text) in all {
        let was =
            old.file(&path).and_then(|f| old.find_symbol(f, &symbol)).map(|n| &old.nodes[n as usize].body);
        let node = new.file(&path).and_then(|f| new.find_symbol(f, &symbol));
        if node.is_some_and(|n| Some(&new.nodes[n as usize].body) == was) {
            continue;
        }
        let fp = current_fp(new, &src, node);
        if acks.iter().any(|a| a.id == id && a.path == path && a.symbol == symbol && a.fp == fp) {
            r.warnings.push(format!("invariant {id} at {path}#{symbol} was touched and acknowledged"));
            continue;
        }
        let what = if node.is_none() { "was removed" } else { "was changed" };
        r.violations.push(Violation {
            kind: Kind::InvariantTouched,
            path: path.clone(),
            detail: format!("{symbol} {what}; it carries invariant {id}: {text}"),
            fix: format!("make sure {id} still holds, then a human confirms: ctx ack {id} --reason \"…\""),
        });
    }
    Ok(())
}

fn current_fp(g: &Graph, src: &Source, node: Option<u32>) -> String {
    node.map_or(ABSENT.into(), |n| {
        let x = &g.nodes[n as usize];
        sha1_fp(&src.text(g.path(n), x.start, x.end))
    })
}

fn load_acks(repo: &Repo) -> Vec<Ack> {
    std::fs::read_to_string(repo.root.join(ACKS))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Accepts the current version of the code an invariant is attached to. Returns the places.
pub fn ack(repo: &Repo, id: &str, reason: &str) -> Result<Vec<String>> {
    if reason.trim().is_empty() {
        bail!("an acknowledgement needs a reason");
    }
    let bundle = ctx_core::ops::current(repo)?;
    let changed = changed_paths(repo, &bundle, &bundle.commit)?;
    let (new, _) = index::update(repo)?;
    let old = index::graph_at(repo, &bundle.commit, &changed)?;
    let src = Source::new(repo);
    let mut acks = load_acks(repo);
    let mut places = Vec::new();
    for i in old.invariants.iter().filter(|i| i.id == id && changed.contains(old.path(i.node))) {
        let (path, symbol) = (old.path(i.node).to_string(), old.nodes[i.node as usize].symbol.clone());
        let node = new.file(&path).and_then(|f| new.find_symbol(f, &symbol));
        places.push(format!("{path}#{symbol}"));
        acks.retain(|a| !(a.id == id && a.path == path && a.symbol == symbol));
        let fp = current_fp(&new, &src, node);
        acks.push(Ack { id: id.into(), path, symbol, fp, reason: reason.into() });
    }
    if places.is_empty() {
        bail!("no changed code carries invariant {id}");
    }
    write_atomic(&repo.root.join(ACKS), &(serde_json::to_string_pretty(&acks)? + "\n"))?;
    log::event(repo, "ack", json!({"id": id, "reason": reason}));
    Ok(places)
}

/// Reads and searches past the bundle, as recorded by the agent hooks since the last build.
fn foreign_access(repo: &Repo, r: &mut Report) {
    let events = log::read(repo);
    let start = events.iter().rposition(|e| e["event"] == "build").unwrap_or(0);
    let mut seen = BTreeSet::new();
    for e in events[start..].iter().filter(|e| e["event"] == "foreign") {
        if let Some(t) = e["target"].as_str() {
            seen.insert(t.to_string());
        }
    }
    if !seen.is_empty() {
        let list: Vec<&str> = seen.iter().take(5).map(String::as_str).collect();
        r.warnings.push(format!("{} accesses outside the bundle, e.g. {}", seen.len(), list.join(", ")));
    }
}

impl Report {
    pub fn text(&self) -> String {
        let mut s =
            format!("{}: {} changed files", if self.green { "GREEN" } else { "RED" }, self.changed.len());
        for t in &self.tests {
            let _ = write!(s, ", tests {} ({})", t.outcome, t.command.join(" "));
        }
        s.push('\n');
        for v in &self.violations {
            let kind = serde_json::to_value(v.kind).unwrap_or_default();
            let at = if v.path.is_empty() { String::new() } else { format!(" {}", v.path) };
            let _ = writeln!(s, "- [{}]{at}: {}\n  -> {}", kind.as_str().unwrap_or(""), v.detail, v.fix);
        }
        for w in &self.warnings {
            let _ = writeln!(s, "- [warning] {w}");
        }
        for t in self.tests.iter().filter(|t| !t.passed) {
            let _ = writeln!(s, "--- output of {} ---\n{}", t.command.join(" "), t.output);
        }
        s
    }
}
