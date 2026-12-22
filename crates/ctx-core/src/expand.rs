//! Best-first walk from the seeds. Every edge has a price; hubs are more expensive.

use crate::graph::*;
use crate::seeds::{Seed, Seeds, W_B, W_R};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

const MAX_DEPTH: u32 = 3;
/// A neighbour must keep this share of the best seed's score. A bundle is meant to be small,
/// not to be filled up.
const MIN_SHARE_PERCENT: u64 = 20;
/// Tests found by name only, for seeds nothing else covers.
const MAX_NAMED_TESTS: usize = 3;
/// Covering tests in one bundle. A few show how the code is used, more only repeat it.
const MAX_TESTS: usize = 6;
const MAX_REACHED: usize = 600;

#[derive(Clone, Debug)]
pub struct Reached {
    pub node: u32,
    pub score: u64,
    pub conf: Conf,
    pub depth: u32,
    pub why: String,
    pub line: Option<u32>,
    pub is_seed: bool,
}

/// Returns everything worth considering, best first. Edges below [`MIN_INCLUDE`] are never followed.
pub fn reach(g: &Graph, s: &Seeds) -> Vec<Reached> {
    let mut best: HashMap<u32, Reached> = HashMap::new();
    let mut heap: BinaryHeap<(u64, Reverse<u32>)> = BinaryHeap::new();
    let start = |x: &Seed, is_seed| Reached {
        node: x.node,
        score: x.signals.score().max(1),
        conf: x.conf,
        depth: 0,
        why: x.why.clone(),
        line: x.line,
        is_seed,
    };
    for r in s.seeds.iter().map(|x| start(x, true)).chain(s.hints.iter().map(|x| start(x, false))) {
        if best.contains_key(&r.node) {
            continue;
        }
        heap.push((r.score, Reverse(r.node)));
        best.insert(r.node, r);
    }

    let floor = best.values().map(|r| r.score).max().unwrap_or(0) * MIN_SHARE_PERCENT / 100;
    named_tests(g, s, &mut best, &mut heap);

    let mut done: Vec<u32> = Vec::new();
    let mut closed = vec![false; g.nodes.len()];
    while let Some((score, Reverse(node))) = heap.pop() {
        if std::mem::replace(&mut closed[node as usize], true) {
            continue;
        }
        done.push(node);
        if done.len() >= MAX_REACHED {
            break;
        }
        let cur = best[&node].clone();
        // Tests are where a walk ends: what else they touch is unrelated to the task. Only a
        // failing test leads to the code under suspicion.
        if cur.depth >= MAX_DEPTH || (g.is_test(node) && !cur.is_seed) {
            continue;
        }
        // What a failing test exercises is under suspicion as a whole, not only its header.
        let suspect = cur.depth == 1
            && g.nodes[node as usize].kind == NodeKind::Class
            && g.in_edges(node).any(|e| {
                e.conf >= DERIVED && g.is_test(e.src) && best.get(&e.src).is_some_and(|b| b.is_seed)
            });
        for (next, factor, conf, why) in neighbours(g, node, cur.is_seed, suspect) {
            // Only tests that reach a seed help: directly, or through one of its callers.
            let near = cur.is_seed || (cur.depth == 1 && cur.why.starts_with("caller of"));
            if g.is_test(next) && !g.is_test(node) && !near {
                continue;
            }
            let new = score * factor / 1000 * conf as u64 / 1000;
            if closed[next as usize] || new < floor.max(1) || best.get(&next).is_some_and(|b| b.score >= new)
            {
                continue;
            }
            heap.push((new, Reverse(next)));
            if let Some(b) = best.get_mut(&next).filter(|b| b.depth == 0) {
                // A starting point keeps its own provenance; the neighbour only lifts its rank.
                b.score = new;
                continue;
            }
            best.insert(
                next,
                Reached {
                    node: next,
                    score: new,
                    conf: cur.conf.min(conf),
                    depth: cur.depth + 1,
                    why,
                    line: None,
                    is_seed: false,
                },
            );
        }
    }

    let mut out: Vec<Reached> = done.into_iter().map(|n| best.remove(&n).unwrap()).collect();
    for r in out.iter_mut().filter(|r| r.depth > 0) {
        if let Some((b, rec)) = s.file_boost.get(&g.nodes[r.node as usize].file) {
            // Neighbours gain up to half their score, in proportion to B and R.
            r.score += r.score / 2 * (W_B * b + W_R * rec) / (1000 * (W_B + W_R));
        }
    }
    out.sort_by_key(|r| (Reverse(r.score), r.node));
    // A test linked by nothing but a name may have nothing to do with the seeds, and the
    // gate would run it all the same. It only counts where nothing better covers them.
    let covering = |r: &Reached| !r.is_seed && g.is_test(r.node) && r.why.starts_with("cover");
    let solid = out.iter().any(|r| r.conf >= RESOLVED && (covering(r) || (r.is_seed && g.is_test(r.node))));
    let mut tests = 0;
    out.retain(|r| {
        let extra = covering(r);
        if extra && solid && r.conf < RESOLVED {
            return false;
        }
        tests += usize::from(extra);
        !extra || tests <= MAX_TESTS
    });
    out
}

/// Static analysis often cannot see that `model.objects.bulk_create()` in a test reaches
/// `QuerySet.bulk_create`. The name of the test usually tells.
fn named_tests(
    g: &Graph,
    s: &Seeds,
    best: &mut HashMap<u32, Reached>,
    heap: &mut BinaryHeap<(u64, Reverse<u32>)>,
) {
    for seed in s.seeds.iter().filter(|x| !g.is_test(x.node)) {
        let n = &g.nodes[seed.node as usize];
        let covered = g.in_edges(seed.node).any(|e| g.is_test(e.src) && e.conf >= MIN_INCLUDE);
        let key = normal(n.name());
        if covered || n.kind == NodeKind::Module || key.len() < 5 {
            continue;
        }
        let mut hits: Vec<u32> = (0..g.nodes.len() as u32)
            .filter(|&t| {
                let x = &g.nodes[t as usize];
                let is_case =
                    x.kind == NodeKind::Test || (x.kind.is_callable() && x.name().starts_with("test"));
                is_case && g.is_test(t) && normal(x.name()).contains(&key)
            })
            .collect();
        hits.sort_by_key(|&t| (g.nodes[t as usize].symbol.len(), t));
        for t in hits.into_iter().take(MAX_NAMED_TESTS).filter(|t| !best.contains_key(t)).collect::<Vec<_>>()
        {
            let score = seed.signals.score() / 2;
            heap.push((score, Reverse(t)));
            let why = format!("covers {} by name", n.symbol);
            best.insert(
                t,
                Reached { node: t, score, conf: DERIVED, depth: 1, why, line: None, is_seed: false },
            );
        }
    }
}

fn normal(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// `(node, factor in thousandths, confidence, provenance)`
fn neighbours(g: &Graph, node: u32, is_seed: bool, suspect: bool) -> Vec<(u32, u64, Conf, String)> {
    let mut out = Vec::new();
    let me = &g.nodes[node as usize];
    let label = |n: u32| match g.nodes[n as usize].kind {
        NodeKind::Module => g.path(n).rsplit('/').next().unwrap_or("").to_string(),
        _ => g.nodes[n as usize].symbol.clone(),
    };
    let name = label(node);

    for e in g.out_edges(node) {
        let Some(d) = e.dst.filter(|_| e.conf >= MIN_INCLUDE) else { continue };
        let (factor, role) = match e.kind {
            EdgeKind::Call => (600, "callee of"),
            EdgeKind::Use => (450, "used by"),
            EdgeKind::Inherit => (600, "base of"),
            EdgeKind::Import => (120, "imported by"),
            EdgeKind::Covers => (700, "covered by"),
            EdgeKind::Dynamic => continue,
        };
        // Infrastructure that everything uses explains nothing about this task.
        let users = g.in_edges(d).count().max(1).ilog2() as u64;
        let factor = factor * 2 / (2 + users.saturating_sub(3));
        out.push((d, factor, e.conf, format!("{role} {name}")));
    }

    // Popular code tells less about each of its users.
    let degree = g.in_edges(node).filter(|e| !g.is_test(e.src)).count() as u64;
    let damp = 2 + degree.max(1).ilog2() as u64;
    let test_degree = g.in_edges(node).filter(|e| g.is_test(e.src)).count() as u64;
    let test_damp = 4 + test_degree.max(1).ilog2() as u64;
    for e in g.in_edges(node).filter(|e| e.conf >= MIN_INCLUDE) {
        let test = g.is_test(e.src);
        let (factor, role) = match (e.kind, test) {
            (EdgeKind::Dynamic, _) => continue,
            (EdgeKind::Import, true) => (300, "covers"),
            (_, true) => (900, "covers"),
            (EdgeKind::Call, _) => (500, "caller of"),
            (EdgeKind::Use, _) => (350, "user of"),
            (EdgeKind::Inherit, _) => (450, "subclass of"),
            (EdgeKind::Import, _) => (100, "importer of"),
            (EdgeKind::Covers, _) => (700, "covers"),
        };
        let factor = if test { factor * 4 / test_damp } else { factor * 2 / damp };
        out.push((e.src, factor, e.conf, format!("{role} {name}")));
    }

    // Containment is not an edge but still context: class header, imports of the file.
    if let Some(p) = me.parent {
        out.push((p, 400, EXACT, format!("encloses {name}")));
    } else if me.kind != NodeKind::Module && is_seed {
        out.push((g.module(me.file), 250, EXACT, format!("imports for {name}")));
    }
    if (is_seed || suspect) && matches!(me.kind, NodeKind::Class | NodeKind::Module | NodeKind::Test) {
        for n in g.nodes_of(me.file).skip(1) {
            let child = &g.nodes[n as usize];
            let mine = match me.kind {
                NodeKind::Module => child.parent.is_none(),
                _ => child.parent == Some(node),
            };
            if mine {
                let factor = if suspect { 500 } else { 250 };
                out.push((n, factor, EXACT, format!("defined in {name}")));
            }
        }
    }
    out
}
