//! Best-first walk from the seeds. Every edge has a price; hubs are more expensive.

use crate::graph::*;
use crate::links::Link;
use crate::seeds::{Seed, Seeds, W_B, W_R};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

const MAX_DEPTH: u32 = 3;
/// A neighbour must keep this share of the best seed's score. A bundle is meant to be small,
/// not to be filled up.
const MIN_SHARE_PERCENT: u64 = 20;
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
    // Tests come by evidence of their own, not because an edge happens to lead there.
    let score: HashMap<u32, u64> = s.seeds.iter().map(|x| (x.node, x.signals.score().max(1))).collect();
    let known: HashSet<u32> = out.iter().map(|r| r.node).collect();
    let mut cases: HashMap<u32, u64> = HashMap::new();
    for l in s.links.iter().filter(|l| l.required()) {
        *cases.entry(l.seed).or_default() += 1;
    }
    // The same rules as for every other neighbour: one of many tells less, weak ones stay out.
    let rate = |l: &Link| {
        let damp = 4 + cases[&l.seed].ilog2() as u64;
        score[&l.seed] * (3600 / damp) / 1000 * l.conf as u64 / 1000
    };
    let covering = s
        .links
        .iter()
        .filter(|l| l.required() && l.telling() && !known.contains(&l.test) && rate(l) >= floor)
        .take(MAX_TESTS);
    out.extend(covering.map(|l| Reached {
        node: l.test,
        score: rate(l),
        conf: l.conf,
        depth: 1,
        why: format!("covers {} ({})", g.label(l.seed), l.signals()),
        line: None,
        is_seed: false,
    }));
    out.sort_by_key(|r| (Reverse(r.score), r.node));
    out
}

/// `(node, factor in thousandths, confidence, provenance)`
fn neighbours(g: &Graph, node: u32, is_seed: bool, suspect: bool) -> Vec<(u32, u64, Conf, String)> {
    let mut out = Vec::new();
    let me = &g.nodes[node as usize];
    let name = g.label(node);

    for e in g.out_edges(node) {
        let Some(d) = e.dst.filter(|_| e.conf >= MIN_INCLUDE) else { continue };
        let (factor, role) = match e.kind {
            EdgeKind::Call => (600, "callee of"),
            EdgeKind::Use => (450, "used by"),
            EdgeKind::Inherit => (600, "base of"),
            EdgeKind::Import => (120, "imported by"),
            EdgeKind::Covers | EdgeKind::Dynamic => continue,
        };
        // Infrastructure that everything uses explains nothing about this task.
        let users = g.in_edges(d).count().max(1).ilog2() as u64;
        let factor = factor * 2 / (2 + users.saturating_sub(3));
        out.push((d, factor, e.conf, format!("{role} {name}")));
    }

    // Popular code tells less about each of its users.
    let degree = g.in_edges(node).filter(|e| !g.is_test(e.src)).count() as u64;
    let damp = 2 + degree.max(1).ilog2() as u64;
    // Tests are not reached this way, see `links`.
    for e in g.in_edges(node).filter(|e| e.conf >= MIN_INCLUDE && !g.is_test(e.src)) {
        let (factor, role) = match e.kind {
            EdgeKind::Dynamic | EdgeKind::Covers => continue,
            EdgeKind::Call => (500, "caller of"),
            EdgeKind::Use => (350, "user of"),
            EdgeKind::Inherit => (450, "subclass of"),
            EdgeKind::Import => (100, "importer of"),
        };
        out.push((e.src, factor * 2 / damp, e.conf, format!("{role} {name}")));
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
