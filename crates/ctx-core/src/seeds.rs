//! Finds the places a task talks about.
//!
//! `s(x) = 3.0*T + 2.0*F + 1.5*N + 1.0*P + 0.6*B + 0.4*R`, each signal in 0..=1.
//! Computed in integers: signals in thousandths, weights in tenths, so 10_000 is a score of 1.0.

use crate::git::Repo;
use crate::graph::*;
use crate::links::{self, Link};
use crate::traceback;
use regex::Regex;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;

pub const W_T: u64 = 30;
pub const W_F: u64 = 20;
pub const W_N: u64 = 15;
pub const W_P: u64 = 10;
pub const W_B: u64 = 6;
pub const W_R: u64 = 4;

const MAX_FRAMES: usize = 6;
const MAX_NAME_SEEDS: usize = 6;
const MAX_WEAK_SEEDS: usize = 3;
const RECENT_COMMITS: usize = 50;
/// Mass changes (imports, reformatting) say nothing about relatedness.
const MASS_COMMIT: usize = 40;

#[derive(Clone, Debug, Default)]
pub struct Request {
    pub task: String,
    pub trace: String,
    /// `path`, `path::Class::test`, `path > title`
    pub failing_tests: Vec<String>,
    /// `path`, `path:line`, `path#symbol`
    pub paths: Vec<String>,
    /// Leave the bodies of the seeds out. Only good for showing that the check for them works.
    pub no_seed_body: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    pub t: u64,
    pub f: u64,
    pub n: u64,
    pub p: u64,
    pub b: u64,
    pub r: u64,
}

impl Signals {
    pub fn score(&self) -> u64 {
        W_T * self.t + W_F * self.f + W_N * self.n + W_P * self.p + W_B * self.b + W_R * self.r
    }
}

#[derive(Clone, Debug)]
pub struct Seed {
    pub node: u32,
    pub line: Option<u32>,
    pub signals: Signals,
    pub conf: Conf,
    pub why: String,
}

#[derive(Debug, Default)]
pub struct Seeds {
    /// Best first.
    pub seeds: Vec<Seed>,
    /// Optional starting points: they only matter if budget is left.
    pub hints: Vec<Seed>,
    /// Things the request mentions that could not be pinned down.
    pub unclear: Vec<String>,
    /// B and R per file, as weighted scores.
    pub file_boost: HashMap<u32, (u64, u64)>,
    /// Tests with at least one signal for a seed, best first.
    pub links: Vec<Link>,
    pub no_body: bool,
}

#[derive(Default)]
struct Acc {
    map: BTreeMap<u32, Seed>,
}

impl Acc {
    fn add(&mut self, node: u32, line: Option<u32>, conf: Conf, why: String, set: impl Fn(&mut Signals)) {
        let s = self.map.entry(node).or_insert_with(|| Seed {
            node,
            line,
            signals: Signals::default(),
            conf,
            why: String::new(),
        });
        set(&mut s.signals);
        s.conf = s.conf.max(conf);
        s.line = s.line.or(line);
        if s.why.is_empty() {
            s.why = why;
        } else if !s.why.contains(&why) && s.why.len() < 90 {
            s.why = format!("{}+{why}", s.why);
        }
    }
}

enum Found {
    One(u32, Conf),
    Many(usize),
    None,
}

/// Maps a path from the outside world (container path, build path, bare name) to a repo file.
fn find_file(repo: &Repo, g: &Graph, raw: &str) -> Found {
    let raw = raw.replace('\\', "/");
    let root = repo.root.to_string_lossy().replace('\\', "/");
    if let Some(rel) = raw.strip_prefix(&format!("{root}/")) {
        return g.file(rel).map_or(Found::None, |f| Found::One(f, EXACT));
    }
    let raw = raw.trim_start_matches("./").trim_start_matches('/');
    if raw.is_empty() {
        return Found::None;
    }
    if let Some(f) = g.file(raw) {
        return Found::One(f, EXACT);
    }
    // `/app/src/x.ts` seen from the repository is `src/x.ts`.
    let mut rest = raw;
    while let Some((_, tail)) = rest.split_once('/') {
        if let Some(f) = g.file(tail) {
            return Found::One(f, if tail.contains('/') { EXACT } else { RESOLVED });
        }
        rest = tail;
    }
    let suffix = format!("/{raw}");
    let hits: Vec<u32> =
        (0..g.files.len() as u32).filter(|f| g.files[*f as usize].path.ends_with(&suffix)).collect();
    match hits[..] {
        [] => Found::None,
        [one] => Found::One(one, if raw.contains('/') { EXACT } else { RESOLVED }),
        _ => Found::Many(hits.len()),
    }
}

pub fn collect(repo: &Repo, g: &Graph, req: &Request) -> Seeds {
    let mut out = Seeds::default();
    let mut acc = Acc::default();

    // T: frames, innermost first.
    let all_text = format!("{}\n{}", req.task, req.trace);
    let mut rank = 0;
    let mut seen = BTreeSet::new();
    for f in traceback::parse(&all_text) {
        if rank >= MAX_FRAMES || traceback::is_foreign(&f.path) {
            continue;
        }
        match find_file(repo, g, &f.path) {
            Found::One(file, conf) => {
                let inside = f.line >= 1 && f.line <= g.files[file as usize].lines;
                let node = if inside { g.at_line(file, f.line) } else { g.module(file) };
                if !seen.insert(node) {
                    continue;
                }
                rank += 1;
                if !inside {
                    out.unclear.push(format!(
                        "traceback line {}:{} is beyond the end of the file; the trace is from another version",
                        g.files[file as usize].path, f.line
                    ));
                }
                let conf = if inside { conf } else { DERIVED };
                let t = 4000 / (3 + rank as u64);
                acc.add(node, inside.then_some(f.line), conf, format!("traceback frame {rank}"), |s| {
                    s.t = s.t.max(t)
                });
            }
            Found::Many(n) => out.unclear.push(format!("traceback path {} matches {n} files", f.path)),
            Found::None => {}
        }
    }

    // F: failing tests, given explicitly or found in runner output.
    let mut tests = req.failing_tests.clone();
    tests.extend(failing_in(&all_text));
    tests.extend(unittest_ids(&all_text).iter().filter_map(|id| find_dotted_test(repo, g, id)));
    let mut done = BTreeSet::new();
    for t in tests {
        if !done.insert(t.clone()) {
            continue;
        }
        let (path, name) = match t.split_once("::").or_else(|| t.split_once(" > ")) {
            Some((p, n)) => (p.trim(), Some(n.trim())),
            None => (t.trim(), None),
        };
        match find_file(repo, g, path) {
            Found::One(file, conf) => {
                let node = name.and_then(|n| find_test(g, file, n));
                if name.is_some() && node.is_none() {
                    out.unclear.push(format!("failing test {t} not found in {path}"));
                }
                let node = node.unwrap_or_else(|| g.module(file));
                acc.add(node, None, conf, "failing test".into(), |s| s.f = 1000);
            }
            Found::Many(n) => out.unclear.push(format!("failing test path {path} matches {n} files")),
            Found::None => out.unclear.push(format!("failing test path {path} not found")),
        }
    }

    // P: paths, given explicitly or mentioned in the task.
    let prose = prose(&req.task);
    for (raw, explicit) in
        req.paths.iter().map(|p| (p.clone(), true)).chain(paths_in(&prose).into_iter().map(|p| (p, false)))
    {
        let (path, symbol) = match raw.split_once('#') {
            Some((p, s)) => (p, Some(s)),
            None => (raw.as_str(), None),
        };
        let (path, line) = match path.rsplit_once(':') {
            Some((p, l)) if l.parse::<u32>().is_ok() => (p, l.parse().ok()),
            _ => (path, None),
        };
        match find_file(repo, g, path) {
            Found::One(file, conf) => {
                let line = line.filter(|l| (1..=g.files[file as usize].lines).contains(l));
                let node = match (symbol, line) {
                    (Some(s), _) => g.find_symbol(file, s).unwrap_or_else(|| {
                        out.unclear.push(format!("symbol {s} not found in {path}"));
                        g.module(file)
                    }),
                    (None, Some(l)) => g.at_line(file, l),
                    (None, None) => g.module(file),
                };
                acc.add(node, line, conf, "path in task".into(), |s| s.p = 1000);
            }
            Found::Many(n) => out.unclear.push(format!("path {path} matches {n} files")),
            Found::None if explicit => out.unclear.push(format!("path {path} not found")),
            Found::None => {}
        }
    }

    for stem in stems_in(&prose) {
        if let Some(f) = find_stem(g, &stem) {
            acc.add(g.module(f), None, RESOLVED, "path in task".into(), |s| s.p = s.p.max(700));
        }
    }

    let named = names(g, &prose, &mut acc, &mut out);
    messages(repo, g, &all_text, &mut acc);
    let weak = words(g, &prose, &named);
    if acc.map.is_empty() {
        // Plain prose is all we have; the best matches have to carry the bundle.
        for s in weak.iter().take(MAX_WEAK_SEEDS) {
            acc.map.insert(s.node, s.clone());
        }
        out.hints = weak.into_iter().skip(MAX_WEAK_SEEDS).collect();
    } else {
        // Next to hard evidence, words only count if most of the task's vocabulary matches.
        out.hints.extend(weak.into_iter().filter(|s| s.signals.n >= 300 && !acc.map.contains_key(&s.node)));
    }

    let mut seeds: Vec<Seed> = acc.map.into_values().collect();
    seeds.sort_by_key(|s| (Reverse(s.signals.score()), s.node));
    boosts(repo, g, &seeds, &mut out);
    for s in seeds.iter_mut().chain(out.hints.iter_mut()) {
        if let Some((b, r)) = out.file_boost.get(&g.nodes[s.node as usize].file) {
            (s.signals.b, s.signals.r) = (*b, *r);
        }
    }
    seeds.sort_by_key(|s| (Reverse(s.signals.score()), s.node));
    out.seeds = seeds;
    out.unclear.dedup();
    out.links = links::find(g, &out);
    out.no_body = req.no_seed_body;
    out
}

/// The task without its stack trace: frames, quoted source lines and the exception line name
/// things that have their own signals.
fn prose(task: &str) -> String {
    let mut after_frame = false;
    let mut out = Vec::new();
    for l in task.lines() {
        let frame = traceback::parse_line(l).is_some();
        let source = after_frame && l.starts_with("    ");
        let exception = EXCEPTION.is_match(l);
        after_frame = frame || source;
        if !(frame || source || exception) {
            out.push(l);
        }
    }
    out.join("\n")
}

static EXCEPTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:E\s+|Uncaught )?[\w.]*(?:Error|Exception|Warning)(?::|$)").unwrap());

static FAILING: LazyLock<[Regex; 2]> = LazyLock::new(|| {
    [
        Regex::new(r"(?m)^(?:FAILED|ERROR) (\S+?\.py(?:::[^\s\[]+)?)").unwrap(),
        // Vitest puts the project in front: ` FAIL  |main| src/a.test.ts > …`
        Regex::new(r"(?m)^\s*(?:FAIL|×|✗)\s+(?:\|[^|\n]+\|\s+)?(\S+\.(?:test|spec)\.\w+(?: > .+)?)").unwrap(),
    ]
});

fn failing_in(text: &str) -> Vec<String> {
    FAILING.iter().flat_map(|re| re.captures_iter(text).map(|c| c[1].trim().to_string())).collect()
}

static UNITTEST: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^(?:FAIL|ERROR): (\w+) \(([\w.]+)\)").unwrap());

/// `FAIL: test_x (app.tests.CaseTest.test_x)`; before Python 3.11 without the last part.
fn unittest_ids(text: &str) -> Vec<String> {
    UNITTEST
        .captures_iter(text)
        .map(|c| {
            if c[2].ends_with(&format!(".{}", &c[1])) { c[2].into() } else { format!("{}.{}", &c[2], &c[1]) }
        })
        .collect()
}

/// `app.tests.CaseTest.test_x` → `tests/app/tests.py::CaseTest.test_x`, if exactly one file fits.
fn find_dotted_test(repo: &Repo, g: &Graph, id: &str) -> Option<String> {
    let parts: Vec<&str> = id.split('.').collect();
    (1..parts.len()).rev().find_map(|n| match find_file(repo, g, &format!("{}.py", parts[..n].join("/"))) {
        Found::One(f, _) => Some(format!("{}::{}", g.files[f as usize].path, parts[n..].join("::"))),
        _ => None,
    })
}

fn find_test(g: &Graph, file: u32, name: &str) -> Option<u32> {
    let name = name.split('[').next().unwrap_or(name);
    let symbol = name.replace("::", ".");
    g.find_symbol(file, &symbol)
        .or_else(|| g.nodes_of(file).find(|&n| g.nodes[n as usize].symbol.ends_with(&symbol)))
}

static PATHS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\w@.~\-/\\]*[\w\-]\.[A-Za-z]\w{0,5}(?::\d+)?").unwrap());

fn paths_in(text: &str) -> BTreeSet<String> {
    PATHS
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        // `foo.bar` is far more often code than a file name.
        .filter(|p| p.contains('/') || ctx_parse::Lang::from_path(p.split(':').next().unwrap()).is_some())
        .collect()
}

static STEMS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\w@\-]+(?:/[\w\-]+)+").unwrap());

/// `utils/mime`, the way imports and commit messages write it.
fn stems_in(text: &str) -> BTreeSet<String> {
    STEMS
        .find_iter(text)
        .filter(|m| !text[m.end()..].starts_with(['.', '/']) && !text[..m.start()].ends_with(['.', '/', ':']))
        .map(|m| m.as_str().to_string())
        .collect()
}

/// The one source file with this name, or none.
fn find_stem(g: &Graph, stem: &str) -> Option<u32> {
    let suffix = format!("/{stem}");
    let mut hits = (0..g.files.len() as u32).filter(|&f| {
        let f = &g.files[f as usize];
        let name = f.path.rsplit_once('.').map_or(f.path.as_str(), |x| x.0);
        !f.is_test
            && ctx_parse::Lang::from_path(&f.path).is_some()
            && (name == stem || name.ends_with(&suffix))
    });
    hits.next().filter(|_| hits.next().is_none())
}

static IDENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(`?)([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)(\(|`)?").unwrap());

fn looks_like_code(w: &str) -> bool {
    let b = w.as_bytes();
    w.trim_matches('_').contains('_')
        || w.starts_with('_')
        || b.windows(2).any(|p| p[0].is_ascii_lowercase() && p[1].is_ascii_uppercase())
}

/// What precedes the first word of a sentence. A colon is no end: `TypeError in: Client`.
fn is_sentence_end(before: &str) -> bool {
    let before = before.trim_end_matches([' ', '"', '\'', '(', '*', '-']);
    before.is_empty() || before.ends_with(['.', '!', '?', '\n'])
}

/// N: identifiers from the task that name a definition. Returns those that became seeds.
fn names(g: &Graph, text: &str, acc: &mut Acc, out: &mut Seeds) -> BTreeSet<String> {
    let mut wanted: BTreeMap<String, bool> = BTreeMap::new();
    for c in IDENT.captures_iter(text) {
        let ident = c[2].to_string();
        let marked = !c[1].is_empty() || c.get(3).is_some();
        let code = marked || looks_like_code(&ident) || ident.contains('.');
        // Every sentence starts with a capital; that does not make `Bug` a class.
        if !code && is_sentence_end(&text[..c.get(0).unwrap().start()]) {
            continue;
        }
        *wanted.entry(ident).or_insert(false) |= code;
    }
    let mut by_name: HashMap<&str, Vec<u32>> = HashMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        if n.kind != NodeKind::Module && n.kind != NodeKind::Test {
            by_name.entry(n.name()).or_default().push(i as u32);
        }
    }
    let mut found: Vec<(u64, u32, Conf, String)> = Vec::new();
    let mut used: BTreeSet<String> = BTreeSet::new();
    for (ident, code) in &wanted {
        let last = ident.rsplit('.').next().unwrap_or(ident);
        let Some(all) = by_name.get(last) else { continue };
        let mut hits: Vec<u32> = all.clone();
        if ident.contains('.') {
            let exact: Vec<u32> = hits
                .iter()
                .copied()
                .filter(|&n| {
                    let s = &g.nodes[n as usize].symbol;
                    let file = g.path(n).rsplit('/').next().unwrap_or("").split('.').next().unwrap_or("");
                    s == ident || s.ends_with(&format!(".{ident}")) || ident.ends_with(&format!("{file}.{s}"))
                })
                .collect();
            // `client.send` may well be `Client.send`, but `json.dumps` is not our `dumps`.
            hits = if exact.is_empty() {
                let owner = ident.rsplit('.').nth(1).unwrap_or("").to_lowercase();
                hits.retain(|&n| {
                    g.nodes[n as usize]
                        .symbol
                        .to_lowercase()
                        .ends_with(&format!("{owner}.{}", last.to_lowercase()))
                });
                hits
            } else {
                exact
            };
        }
        if !code {
            // A capitalised word may be prose; accept it only as the name of a type.
            hits.retain(|&n| {
                last.starts_with(char::is_uppercase)
                    && matches!(
                        g.nodes[n as usize].kind,
                        NodeKind::Class | NodeKind::Interface | NodeKind::Type | NodeKind::Enum
                    )
            });
        }
        if hits.iter().any(|&n| !g.is_test(n)) {
            hits.retain(|&n| !g.is_test(n));
        }
        let k = hits.len() as u64;
        if k == 0 || (k > 1 && !code) {
            continue; // an ambiguous word of prose is no evidence
        }
        if k > MAX_NAME_SEEDS as u64 {
            out.unclear.push(format!("name {ident} in task matches {k} symbols"));
            continue;
        }
        let conf = if k == 1 { RESOLVED } else { DERIVED };
        for n in hits {
            found.push((1000 / k.isqrt(), n, conf, ident.clone()));
        }
    }
    found.sort_by_key(|f| (Reverse(f.0), f.1));
    // A name with several owners is a guess. It only starts a bundle if nothing better does.
    let solid = !acc.map.is_empty() || found.iter().any(|f| f.2 == RESOLVED);
    for (i, (n, node, conf, ident)) in found.into_iter().enumerate() {
        let why = format!("name {ident} in task");
        if i < MAX_NAME_SEEDS && (conf == RESOLVED || !solid || acc.map.contains_key(&node)) {
            acc.add(node, None, conf, why, |s| s.n = s.n.max(n));
            used.insert(ident);
        } else {
            let signals = Signals { n, ..Default::default() };
            out.hints.push(Seed { node, line: None, signals, conf, why });
        }
    }
    used
}

static QUOTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?m)"([^"\n]{8,120})"|'([^'\n]{8,120})'|`([^`\n]{8,120})`|^(?:E\s+)?[\w.]*(?:Error|Exception|Warning): (.{8,160})$"#).unwrap()
});

/// N, second source: quoted messages that occur literally in the code.
fn messages(repo: &Repo, g: &Graph, text: &str, acc: &mut Acc) {
    let mut msgs: BTreeSet<String> = BTreeSet::new();
    for c in QUOTED.captures_iter(text) {
        let m = (1..=4).find_map(|i| c.get(i)).map_or("", |m| m.as_str()).trim();
        if m.contains(' ') {
            msgs.insert(m.to_string());
        }
    }
    for m in msgs.iter().take(5) {
        let args = ["grep", "-n", "-z", "-I", "-F", "--untracked", "--no-color", "-e", m, "--"];
        let Ok(hits) = repo.git(&args) else { continue };
        let hits: Vec<(u32, u32)> = hits
            .lines()
            .filter_map(|l| {
                // `path NUL line NUL text`; older Git versions write `path NUL line:text`.
                let (path, rest) = l.split_once('\0')?;
                let digits = rest.split(|c: char| !c.is_ascii_digit()).next()?;
                Some((g.file(path)?, digits.parse().ok()?))
            })
            .filter(|(f, _)| !g.files[*f as usize].is_test)
            .collect();
        if hits.is_empty() || hits.len() > 3 {
            continue;
        }
        let short: String = m.chars().take(40).collect();
        for (f, line) in hits {
            acc.add(g.at_line(f, line), Some(line), RESOLVED, format!("message \"{short}\""), |s| s.n = 1000);
        }
    }
}

const STOPWORDS: &[&str] = &[
    "about", "after", "all", "also", "and", "any", "are", "because", "been", "before", "but", "bug", "call",
    "called", "can", "code", "does", "done", "each", "error", "expected", "fail", "file", "fix", "for",
    "from", "function", "get", "give", "has", "have", "if", "instead", "into", "issue", "its", "just",
    "like", "line", "make", "method", "more", "must", "need", "new", "not", "now", "one", "only", "other",
    "out", "please", "return", "set", "should", "some", "test", "than", "that", "the", "their", "them",
    "then", "there", "they", "this", "too", "use", "used", "value", "was", "were", "when", "where", "which",
    "will", "with", "without", "work", "would", "wrong", "you", "your",
];

/// `parseHTTPHeader_v2` → `parse`, `http`, `header`
pub(crate) fn subwords(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        let next_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
        let prev_lower = i > 0 && chars[i - 1].is_lowercase();
        if !c.is_alphanumeric() || (c.is_uppercase() && (prev_lower || next_lower)) {
            out.push(std::mem::take(&mut cur));
        }
        if c.is_alphanumeric() {
            cur.extend(c.to_lowercase());
        }
    }
    out.push(cur);
    out.into_iter().filter(|w| w.len() >= 3).map(|w| stem(&w)).collect()
}

fn stem(w: &str) -> String {
    for (suffix, min) in [("ing", 6), ("ies", 5), ("ed", 5), ("es", 5), ("s", 4)] {
        if w.len() >= min
            && let Some(s) = w.strip_suffix(suffix)
        {
            return s.to_string();
        }
    }
    w.to_string()
}

/// Weak part of N: words of the task against the words symbol and file names are made of.
///
/// A name that led to its definition has done its work. Its parts are part of the vocabulary but
/// no second hint, or `Routing.PatternRouter` would drag in every other router.
fn words(g: &Graph, text: &str, named: &BTreeSet<String>) -> Vec<Seed> {
    let elsewhere = named.iter().fold(text.to_string(), |t, ident| t.replace(ident, " "));
    let elsewhere: BTreeSet<String> = subwords(&elsewhere).into_iter().collect();
    let task: BTreeSet<String> = text
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|w| !STOPWORDS.contains(&w.to_lowercase().as_str()))
        .flat_map(subwords)
        .filter(|w| !STOPWORDS.contains(&w.as_str()))
        .collect();
    if task.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u32, BTreeSet<&String>)> = Vec::new();
    let mut df: BTreeMap<&String, u64> = BTreeMap::new();
    let file_words: Vec<BTreeSet<&String>> = g
        .files
        .iter()
        .map(|f| {
            let stem = f.path.rsplit_once('.').map_or(f.path.as_str(), |x| x.0);
            let tail: Vec<&str> = stem.rsplit('/').take(2).collect();
            tail.iter().flat_map(|p| subwords(p)).filter_map(|w| task.get(&w)).collect()
        })
        .collect();
    for (i, n) in g.nodes.iter().enumerate() {
        if g.is_test(i as u32) || matches!(n.kind, NodeKind::Module | NodeKind::Namespace) {
            continue;
        }
        let own: BTreeSet<&String> = subwords(&n.symbol).iter().filter_map(|w| task.get(w)).collect();
        if own.is_empty() {
            continue;
        }
        for w in &own {
            *df.entry(w).or_default() += 1;
        }
        let all: BTreeSet<&String> = own.union(&file_words[n.file as usize]).copied().collect();
        hits.push((i as u32, all));
    }
    let total = g.nodes.len() as u64;
    let idf = |w: &String| (total / df.get(w).copied().unwrap_or(1).max(1)).max(1).ilog2() as u64 + 1;
    let sum: u64 = df.keys().map(|w| idf(w)).sum::<u64>().max(1);
    let mut out: Vec<Seed> = hits
        .into_iter()
        .map(|(node, ws)| {
            let ws: BTreeSet<&String> = ws.into_iter().filter(|w| elsewhere.contains(*w)).collect();
            let n = (600 * ws.iter().map(|w| idf(w)).sum::<u64>() / sum).min(600);
            let list: Vec<&str> = ws.iter().take(3).map(|w| w.as_str()).collect();
            Seed {
                node,
                line: None,
                signals: Signals { n, ..Default::default() },
                conf: DERIVED,
                why: format!("words {} in task", list.join(",")),
            }
        })
        .filter(|s| s.signals.n >= 60)
        .collect();
    out.sort_by_key(|s| {
        let n = &g.nodes[s.node as usize];
        (Reverse(s.signals.n), n.symbol.len(), s.node)
    });
    out.truncate(12);
    out
}

/// B: files last changed together with the seed lines. R: files changed recently.
fn boosts(repo: &Repo, g: &Graph, seeds: &[Seed], out: &mut Seeds) {
    let mut blame: BTreeMap<u32, u64> = BTreeMap::new();
    let mut commits = BTreeSet::new();
    for s in seeds.iter().filter(|s| s.signals.t + s.signals.p > 0).take(3) {
        let n = &g.nodes[s.node as usize];
        let (a, b) = match s.line {
            Some(l) => (l.saturating_sub(3).max(1), (l + 3).min(g.files[n.file as usize].lines)),
            None => (n.start, n.head_end.min(n.start + 40)),
        };
        commits.extend(repo.blame(g.path(s.node), a, b));
    }
    for c in commits.iter().take(5) {
        let files = repo.files_of(c);
        if files.len() > MASS_COMMIT {
            continue;
        }
        for f in files.iter().filter_map(|p| g.file(p)) {
            let b = 1000 / (files.len() as u64).isqrt().max(1);
            let e = blame.entry(f).or_default();
            *e = (*e).max(b);
        }
    }
    let mut recent: BTreeMap<u32, u64> = BTreeMap::new();
    for (i, files) in repo.recency(RECENT_COMMITS).iter().enumerate() {
        if files.len() > MASS_COMMIT {
            continue;
        }
        for f in files.iter().filter_map(|p| g.file(p)) {
            recent.entry(f).or_insert(1000 * (RECENT_COMMITS - i) as u64 / RECENT_COMMITS as u64);
        }
    }
    for f in blame.keys().chain(recent.keys()) {
        let v = (blame.get(f).copied().unwrap_or(0), recent.get(f).copied().unwrap_or(0));
        out.file_boost.insert(*f, v);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weights_match_the_specification() {
        let one = |f: fn(&mut Signals)| {
            let mut s = Signals::default();
            f(&mut s);
            s.score()
        };
        assert_eq!(one(|s| s.t = 1000), 30_000);
        assert_eq!(one(|s| s.f = 1000), 20_000);
        assert_eq!(one(|s| s.n = 1000), 15_000);
        assert_eq!(one(|s| s.p = 1000), 10_000);
        assert_eq!(one(|s| s.b = 1000), 6_000);
        assert_eq!(one(|s| s.r = 1000), 4_000);
    }

    #[test]
    fn word_splitting() {
        assert_eq!(subwords("parseHTTPHeaders_v2"), ["parse", "http", "header"]);
        assert!(looks_like_code("withBackoff") && looks_like_code("max_retries") && looks_like_code("_x"));
        assert!(!looks_like_code("Client") && !looks_like_code("retry"));
    }

    #[test]
    fn failing_tests_are_read_from_runner_output() {
        let t = "FAILED tests/test_a.py::TestX::test_y[1-2] - assert\n FAIL  src/a.test.ts > retry > waits\n";
        assert_eq!(failing_in(t), ["tests/test_a.py::TestX::test_y", "src/a.test.ts > retry > waits"]);
        assert_eq!(failing_in(" FAIL  |main| src/a.test.ts > waits\n"), ["src/a.test.ts > waits"]);
        let t = "FAIL: test_x (app.tests.Case.test_x)\nERROR: test_y (app.tests.Case) (tag='a')\n";
        assert_eq!(unittest_ids(t), ["app.tests.Case.test_x", "app.tests.Case.test_y"]);
    }

    #[test]
    fn paths_without_extension() {
        assert_eq!(
            stems_in("utils/mime: wrong, see src/a.ts and https://x.org/a/b").into_iter().collect::<Vec<_>>(),
            ["utils/mime"]
        );
    }

    #[test]
    fn sentence_starts() {
        assert!(is_sentence_end("") && is_sentence_end("It fails. ") && is_sentence_end("Title\n\n"));
        assert!(!is_sentence_end("the ") && !is_sentence_end("in: "));
    }

    #[test]
    fn stopwords_are_lowercase() {
        assert!(STOPWORDS.iter().all(|w| *w == w.to_lowercase()));
    }
}
