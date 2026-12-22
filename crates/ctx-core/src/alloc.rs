//! Fills the budget. Order: seeds (mandatory), tests and invariants from their reserves, then
//! everything else greedily by density `d(b) = s(b) * c(b) / t(b)`.
//!
//! All accounting is done in bytes of the final rendering, so the guarantee "never above
//! budget" does not rest on per-item rounding.

use crate::bundle::*;
use crate::expand::Reached;
use crate::graph::*;
use crate::links::Link;
use crate::memory;
use crate::seeds::Seeds;
use crate::tokens::{self, BYTES_PER_TOKEN};
use anyhow::Result;
use sha1::{Digest, Sha1};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Percent of the budget.
const RESERVE_TESTS: usize = 15;
const RESERVE_INVARIANTS: usize = 10;
pub const RESERVE_EXPANSION: usize = 5;

/// Files shorter than this are always included whole.
const SMALL_FILE: u32 = 40;
/// Non-seed definitions longer than this contribute only their beginning.
const LONG_DEF: u32 = 160;
const HEAD_OF_LONG: u32 = 40;
/// Context around a line that belongs to no definition.
const WINDOW: u32 = 20;
/// Blocks this close are cheaper as one.
const MERGE_GAP: u32 = 2;
/// Root element and section tags, generously rounded.
const FRAME: usize = 420;
const MAX_DOUBTS: usize = 12;
/// Linked test files the gate runs, the cases watched in each, and files with one signal that
/// are named.
const MAX_REQUIRED: usize = 6;
const MAX_CASES: usize = 8;
const MAX_OPTIONAL: usize = 3;

#[derive(Debug)]
pub struct BudgetTooSmall {
    pub budget: u32,
    pub minimum: u32,
}

impl fmt::Display for BudgetTooSmall {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "budget of {} tokens cannot hold the required code; minimum budget: {}",
            self.budget, self.minimum
        )
    }
}

impl std::error::Error for BudgetTooSmall {}

/// A bundle that points at code without showing it makes the agent search again.
#[derive(Debug)]
pub struct SeedBodyMissing(pub Vec<String>);

impl fmt::Display for SeedBodyMissing {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "definition body missing: {}", self.0.join(", "))
    }
}

impl std::error::Error for SeedBodyMissing {}

#[derive(Clone, Debug)]
pub struct Item {
    pub path: String,
    pub start: u32,
    pub end: u32,
    pub why: String,
    pub conf: Conf,
}

/// Selected code, kept merged and measured.
pub struct Layout<'a> {
    src: &'a Source,
    files: BTreeMap<String, Vec<Item>>,
    cost: BTreeMap<String, usize>,
}

impl<'a> Layout<'a> {
    pub fn new(src: &'a Source) -> Self {
        Layout { src, files: BTreeMap::new(), cost: BTreeMap::new() }
    }

    pub fn bytes(&self) -> usize {
        self.cost.values().sum()
    }

    fn with(&self, items: &[Item]) -> BTreeMap<String, Vec<Item>> {
        let mut touched: BTreeMap<String, Vec<Item>> = BTreeMap::new();
        for i in items {
            touched
                .entry(i.path.clone())
                .or_insert_with(|| self.files.get(&i.path).cloned().unwrap_or_default())
                .push(i.clone());
        }
        for list in touched.values_mut() {
            *list = merge(std::mem::take(list));
        }
        touched
    }

    /// Adds the items if the total stays within `limit` bytes. Returns whether it did.
    pub fn add(&mut self, items: &[Item], limit: usize) -> bool {
        let touched = self.with(items);
        let cost: BTreeMap<String, usize> = touched
            .iter()
            .map(|(p, l)| (p.clone(), self.blocks_of(l).iter().map(|b| b.render(Some(self.src)).len()).sum()))
            .collect();
        let old: usize = cost.keys().map(|p| self.cost.get(p).copied().unwrap_or(0)).sum();
        let new: usize = cost.values().sum();
        if self.bytes() - old + new > limit {
            return false;
        }
        self.files.extend(touched);
        self.cost.extend(cost);
        true
    }

    fn blocks_of(&self, items: &[Item]) -> Vec<Block> {
        items
            .iter()
            .map(|i| Block {
                path: i.path.clone(),
                start: i.start,
                end: i.end,
                why: i.why.clone(),
                conf: i.conf,
                fp: if i.start == 0 { ABSENT.into() } else { self.src.fp(&i.path, i.start, i.end) },
            })
            .collect()
    }

    /// `(code, tests)`, each sorted by path and line.
    pub fn blocks(&self) -> (Vec<Block>, Vec<Block>) {
        self.files.values().flat_map(|l| self.blocks_of(l)).partition(|b| !is_test_path(&b.path))
    }

    /// Is this range there in one piece?
    fn has(&self, path: &str, start: u32, end: u32) -> bool {
        self.files.get(path).is_some_and(|l| l.iter().any(|i| i.start <= start && end <= i.end))
    }

    pub fn covers(&self, path: &str, line: u32) -> bool {
        self.files.get(path).is_some_and(|l| l.iter().any(|i| i.start <= line && line <= i.end))
    }
}

fn merge(mut items: Vec<Item>) -> Vec<Item> {
    // Once a planned file exists, its real lines replace the announcement.
    if items.iter().any(|i| i.start > 0) {
        items.retain(|i| i.start > 0);
    }
    items.sort_by(|a, b| (a.start, a.end, &a.why).cmp(&(b.start, b.end, &b.why)));
    let mut out: Vec<Item> = Vec::new();
    for i in items {
        match out.last_mut() {
            Some(l) if i.start <= l.end + 1 + MERGE_GAP => {
                l.end = l.end.max(i.end);
                l.conf = l.conf.max(i.conf);
                l.why = join_why(&l.why, &i.why);
            }
            _ => out.push(i),
        }
    }
    out
}

/// At most three reasons per block. The most telling ones come first: seeds before neighbours.
fn join_why(a: &str, b: &str) -> String {
    let mut parts: Vec<&str> = a.split("; ").chain(b.split("; ")).collect();
    let mut seen = BTreeSet::new();
    parts.retain(|p| seen.insert(*p));
    parts.sort_by_key(|p| (!p.starts_with("seed: "), *p));
    parts.truncate(3);
    parts.join("; ")
}

/// Line ranges worth showing for a node.
fn spans(g: &Graph, r: &Reached) -> (Vec<(u32, u32)>, &'static str) {
    let n = &g.nodes[r.node as usize];
    let lines = g.files[n.file as usize].lines;
    if lines == 0 {
        return (Vec::new(), "");
    }
    if lines < SMALL_FILE {
        return (vec![(1, lines)], "");
    }
    let window = |l: u32| (l.saturating_sub(WINDOW).max(1), (l + WINDOW).min(lines));
    match (n.kind, r.line) {
        (NodeKind::Module, Some(l)) => (vec![window(l)], ""),
        (NodeKind::Module, None) => (vec![(1, n.head_end.min(HEAD_OF_LONG).min(lines))], ""),
        // What a definition is nested in matters for its head, not for the other members.
        _ if n.head_end < n.end && !r.is_seed && r.why.starts_with("encloses") => {
            (vec![(n.start, n.head_end.min(n.start + HEAD_OF_LONG - 1))], "")
        }
        _ if n.head_end < n.end && n.end - n.start >= SMALL_FILE => {
            // Classes and test groups: the header here, members on their own merit.
            let mut v = vec![(n.start, n.head_end.min(n.start + LONG_DEF))];
            v.extend(r.line.filter(|l| *l > n.head_end).map(window));
            (v, "")
        }
        (_, Some(l)) if n.end - n.start >= LONG_DEF => {
            let (a, b) = window(l);
            (vec![(n.start, (n.start + 5).min(n.end)), (a.max(n.start), b.min(n.end))], "")
        }
        (_, None) if n.end - n.start >= LONG_DEF && !r.is_seed => {
            (vec![(n.start, n.start + HEAD_OF_LONG - 1)], " (first lines only)")
        }
        _ => (vec![(n.start, n.end)], ""),
    }
}

/// Seeds that are definitions. A module has no body, and a failing test is no code to change.
fn needs_body(g: &Graph, r: &Reached) -> bool {
    r.is_seed && g.nodes[r.node as usize].kind != NodeKind::Module && !g.is_test(r.node)
}

/// The complete definition, and what it is nested in: the heads of its class and namespace,
/// not their other members.
fn seed_body(g: &Graph, r: &Reached) -> Vec<Item> {
    let item = |start, end, why| Item { path: g.path(r.node).to_string(), start, end, why, conf: r.conf };
    let n = &g.nodes[r.node as usize];
    let mut out = vec![item(n.start, n.end, format!("seed: {}", r.why))];
    let mut cur = n.parent;
    while let Some(p) = cur {
        let p = &g.nodes[p as usize];
        let end = p.head_end.min(p.start + HEAD_OF_LONG - 1);
        out.push(item(p.start, end, format!("encloses {}", n.symbol)));
        cur = p.parent;
    }
    out
}

fn items(g: &Graph, r: &Reached) -> Vec<Item> {
    let (spans, note) = spans(g, r);
    let prefix = if r.is_seed { "seed: " } else { "" };
    spans
        .into_iter()
        .map(|(start, end)| Item {
            path: g.path(r.node).to_string(),
            start,
            end,
            why: format!("{prefix}{}{note}", r.why),
            conf: r.conf,
        })
        .collect()
}

pub fn sha1_fp(text: &str) -> String {
    let hex: String = Sha1::digest(text.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    format!("sha1:{hex}")
}

pub fn node_fp(g: &Graph, src: &Source, node: u32) -> String {
    let n = &g.nodes[node as usize];
    sha1_fp(&src.text(g.path(node), n.start, n.end))
}

pub struct Selection {
    pub seeds: Vec<SeedRef>,
    pub blocks: Vec<Block>,
    pub tests: Vec<Block>,
    pub required: Vec<Required>,
    pub invariants: Vec<Inv>,
    pub memory: Vec<Inv>,
    pub uncertainty: Vec<Doubt>,
}

pub fn allocate(
    g: &Graph,
    src: &Source,
    seeds: &Seeds,
    reached: &[Reached],
    notes: &[memory::Note],
    budget: u32,
) -> Result<Selection> {
    let total = budget as usize * BYTES_PER_TOKEN;
    // The expansion reserve is never spent here; it belongs to `ctx expand`.
    let spendable = total * (100 - RESERVE_EXPANSION) / 100;
    let mut layout = Layout::new(src);
    let mut fixed = FRAME;

    // 1. Seeds. They may use every reserve except the one for expansion.
    let seed_refs: Vec<SeedRef> = seeds
        .seeds
        .iter()
        .map(|s| {
            let n = &g.nodes[s.node as usize];
            SeedRef {
                path: g.path(s.node).to_string(),
                line: s.line.unwrap_or(n.start),
                symbol: n.symbol.clone(),
                why: s.why.clone(),
                conf: s.conf,
            }
        })
        .collect();
    fixed += seed_refs.iter().map(|s| render_seed(s).len()).sum::<usize>();
    let (required, optional) = tests_of(g, seeds);
    fixed += required.iter().map(|r| render_required(r).len()).sum::<usize>();
    // What the request itself leaves open is always reported.
    let mut doubts: Vec<Doubt> =
        seeds.unclear.iter().take(5).map(|w| Doubt { why: w.clone(), conf: DYNAMIC }).collect();
    doubts.extend(optional);
    fixed += doubts.iter().map(|d| render_doubt(d).len()).sum::<usize>();
    // Room for the closing "n more" line, so that omissions are never silent.
    fixed += render_doubt(&more(usize::MAX)).len();

    let bodies: Vec<&Reached> = reached.iter().filter(|r| needs_body(g, r)).collect();
    for r in reached.iter().filter(|r| r.is_seed) {
        if !needs_body(g, r) {
            layout.add(&items(g, r), usize::MAX);
        } else if !seeds.no_body {
            layout.add(&seed_body(g, r), usize::MAX);
        }
    }
    let missing: Vec<String> = bodies
        .iter()
        .map(|r| (g.path(r.node), &g.nodes[r.node as usize]))
        .filter(|(path, n)| !layout.has(path, n.start, n.end))
        .map(|(path, n)| format!("{path}#{} (lines {}-{})", n.symbol, n.start, n.end))
        .collect();
    if !missing.is_empty() {
        return Err(SeedBodyMissing(missing).into());
    }
    let need = fixed + layout.bytes();
    if need > spendable {
        let tokens = (need * 100).div_ceil((100 - RESERVE_EXPANSION) * BYTES_PER_TOKEN) as u32 + 1;
        let mut sizes: Vec<(usize, String)> = bodies
            .iter()
            .map(|r| {
                let (path, n) = (g.path(r.node), &g.nodes[r.node as usize]);
                (
                    tokens::estimate(src.text(path, n.start, n.end).len()) as usize,
                    format!("{path}#{}", n.symbol),
                )
            })
            .collect();
        sizes.sort_by(|a, b| b.cmp(a));
        let list: Vec<String> = sizes.iter().take(5).map(|(n, s)| format!("{s} ({n} tokens)")).collect();
        let e = anyhow::Error::from(BudgetTooSmall { budget, minimum: tokens });
        return Err(e.context(format!("the seeds need their complete definitions: {}", list.join(", "))));
    }
    let mut used = fixed;

    // 2. Tests that cover a seed, best first, from their reserve.
    let limit = (layout.bytes() + total * RESERVE_TESTS / 100).min(spendable - used);
    for r in reached.iter().filter(|r| !r.is_seed && g.is_test(r.node) && r.why.starts_with("covers")) {
        layout.add(&items(g, r), limit);
    }

    // 3. Invariants and notes of everything reached, best first, from their reserve.
    let rank: BTreeMap<u32, usize> = reached.iter().enumerate().map(|(i, r)| (r.node, i)).collect();
    let mut invs: Vec<(usize, Inv, bool)> = g
        .invariants
        .iter()
        .filter_map(|i| {
            let inv = Inv {
                id: i.id.clone(),
                path: g.path(i.node).to_string(),
                symbol: g.nodes[i.node as usize].symbol.clone(),
                fp: node_fp(g, src, i.node),
                text: i.text.clone(),
            };
            // An invariant of a class or module also binds its members.
            let inside = |n: u32| ancestors(g, n).any(|a| a == i.node);
            let r = rank.get(&i.node).copied();
            r.or_else(|| reached.iter().position(|x| inside(x.node))).map(|r| (r, inv, false))
        })
        .collect();
    for n in notes {
        let node = g.file(&n.path).and_then(|f| g.find_symbol(f, &n.symbol));
        let Some(r) = node.and_then(|x| rank.get(&x)) else { continue };
        if memory::state(g, src, n) == memory::State::Valid {
            invs.push((*r, n.clone(), true));
            continue;
        }
        // The code moved on. That somebody once knew something is worth a hint, its text is not.
        let why = format!("note {} on {}#{} is outdated, the code has changed", n.id, n.path, n.symbol);
        let d = Doubt { why, conf: DYNAMIC };
        let len = render_doubt(&d).len();
        if used + layout.bytes() + len <= spendable {
            used += len;
            doubts.push(d);
        }
    }
    invs.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
    let mut quota = (total * RESERVE_INVARIANTS / 100).min(spendable - used - layout.bytes());
    let (mut invariants, mut memory) = (Vec::new(), Vec::new());
    let mut dropped = 0;
    for (_, inv, is_note) in invs {
        let len = render_inv(if is_note { "note" } else { "inv" }, &inv).len();
        if len > quota {
            dropped += 1;
            continue;
        }
        quota -= len;
        used += len;
        if is_note { memory.push(inv) } else { invariants.push(inv) }
    }
    if dropped > 0 {
        let d = Doubt { why: format!("{dropped} invariants or notes did not fit"), conf: EXACT };
        let len = render_doubt(&d).len();
        if used + layout.bytes() + len <= spendable {
            used += len;
            doubts.push(d);
        }
    }
    invariants.sort_by(|a, b| (&a.id, &a.path, &a.symbol).cmp(&(&b.id, &b.path, &b.symbol)));
    memory.sort_by(|a, b| a.id.cmp(&b.id));

    // 4. Uncertainty at the seeds comes before optional code.
    let open: Vec<(u32, Doubt)> = reached
        .iter()
        .filter(|r| r.is_seed || !g.is_test(r.node))
        .flat_map(|r| doubts_of(g, r.node))
        .collect();
    let mut shown: BTreeSet<String> = BTreeSet::new();
    let seed_nodes: BTreeSet<u32> = reached.iter().filter(|r| r.is_seed).map(|r| r.node).collect();
    for (_, d) in open.iter().filter(|(n, _)| seed_nodes.contains(n)) {
        let len = render_doubt(d).len();
        if shown.len() < MAX_DOUBTS / 2 && !shown.contains(&d.why) && used + layout.bytes() + len <= spendable
        {
            used += len;
            shown.insert(d.why.clone());
            doubts.push(d.clone());
        }
    }

    // 5. The rest by density.
    let mut rest: Vec<(u128, &Reached, Vec<Item>)> = reached
        .iter()
        .filter(|r| !r.is_seed)
        .map(|r| (r, items(g, r)))
        .filter(|(_, i)| !i.is_empty())
        .map(|(r, i)| {
            let bytes: usize = i.iter().map(|i| src.text(&i.path, i.start, i.end).len() + 80).sum();
            (r.score as u128 * r.conf as u128 * 1_000_000 / bytes as u128, r, i)
        })
        .collect();
    rest.sort_by_key(|(d, r, _)| (std::cmp::Reverse(*d), r.node));
    for (_, _, i) in &rest {
        layout.add(i, spendable - used);
    }

    // 6. Uncertainty inside the chosen code, as far as it fits; the remainder is counted.
    let mut hidden = BTreeSet::new();
    for (n, d) in &open {
        let node = &g.nodes[*n as usize];
        if shown.contains(&d.why) || !layout.covers(g.path(*n), node.start) {
            continue;
        }
        let len = render_doubt(d).len();
        if shown.len() < MAX_DOUBTS && used + layout.bytes() + len <= spendable {
            used += len;
            shown.insert(d.why.clone());
            doubts.push(d.clone());
        } else {
            hidden.insert(d.why.clone());
        }
    }
    if !hidden.is_empty() {
        doubts.push(more(hidden.len()));
    }

    let (blocks, tests) = layout.blocks();
    Ok(Selection { seeds: seed_refs, blocks, tests, required, invariants, memory, uncertainty: doubts })
}

/// What the gate has to run, and what one signal alone suggests.
fn tests_of(g: &Graph, seeds: &Seeds) -> (Vec<Required>, Vec<Doubt>) {
    let mut files: BTreeMap<&str, Required> = BTreeMap::new();
    let mut add = |node: u32, why: String| {
        let path = g.path(node);
        let r = files.entry(path).or_insert_with(|| Required { path: path.into(), why, symbols: Vec::new() });
        let symbol = &g.nodes[node as usize].symbol;
        if g.nodes[node as usize].kind != NodeKind::Module && !r.symbols.contains(symbol) {
            r.symbols.push(symbol.clone());
        }
    };
    for s in seeds.seeds.iter().filter(|s| g.is_test(s.node)) {
        add(s.node, s.why.clone());
    }
    let two: Vec<&Link> = seeds.links.iter().filter(|l| l.required()).collect();
    let mut chosen: BTreeMap<&str, usize> = BTreeMap::new();
    for l in &two {
        let path = g.path(l.test);
        if chosen.len() < MAX_REQUIRED || chosen.contains_key(path) {
            let n = chosen.entry(path).or_default();
            *n += 1;
            if *n <= MAX_CASES {
                add(l.test, format!("{}: {}", g.label(l.seed), l.signals()));
            }
        }
    }
    let mut left: BTreeSet<&str> = two.iter().map(|l| g.path(l.test)).collect();
    left.retain(|p| !files.contains_key(p));
    let mut doubts = Vec::new();
    if !left.is_empty() {
        let why = format!("{} more test files are linked to the seeds and not required", left.len());
        doubts.push(Doubt { why, conf: RESOLVED });
    }
    // One line per file. A name or a measured run says more than an import.
    let mut seen = BTreeSet::new();
    let mut single: Vec<&Link> = seeds.links.iter().filter(|l| !l.required()).collect();
    single.sort_by_key(|l| !l.name && !l.coverage);
    for l in single {
        let path = g.path(l.test);
        if !files.contains_key(path)
            && !left.contains(path)
            && seen.insert(path)
            && seen.len() <= MAX_OPTIONAL
        {
            let why = format!("{path} may cover {}, {} only: not required", g.label(l.seed), l.signals());
            doubts.push(Doubt { why, conf: DERIVED });
        }
    }
    if let Some(n) = seen.len().checked_sub(MAX_OPTIONAL + 1) {
        let why = format!("{} more test files may cover the seeds, one signal each: not required", n + 1);
        doubts.push(Doubt { why, conf: DERIVED });
    }
    (files.into_values().collect(), doubts)
}

fn more(n: usize) -> Doubt {
    Doubt { why: format!("{n} more unresolved calls in the included code"), conf: DYNAMIC }
}

fn ancestors(g: &Graph, node: u32) -> impl Iterator<Item = u32> {
    let mut cur = Some(node);
    let module = g.module(g.nodes[node as usize].file);
    std::iter::from_fn(move || {
        let n = cur?;
        cur = if n == module { None } else { g.nodes[n as usize].parent.or(Some(module)) };
        Some(n)
    })
}

/// One entry per call site, however many candidates it has.
fn doubts_of(g: &Graph, node: u32) -> Vec<(u32, Doubt)> {
    let mut sites: BTreeMap<(u32, &str), Vec<String>> = BTreeMap::new();
    for e in g.out_edges(node).filter(|e| e.conf < MIN_INCLUDE) {
        let names = sites.entry((e.line, &e.note)).or_default();
        if let Some(d) = e.dst {
            names.push(format!("{}#{}", g.path(d), g.nodes[d as usize].symbol));
        }
    }
    sites
        .into_iter()
        .map(|((line, note), names)| {
            let mut why = format!("dynamic dispatch in {}:{line}: {note}", g.path(node));
            if !names.is_empty() {
                why += &format!(", maybe {}", names[..names.len().min(3)].join(" or "));
            }
            (node, Doubt { why, conf: DYNAMIC })
        })
        .collect()
}
