//! How far a change can reach, and which model and effort that suggests for each step.
//!
//! The score adds up three things that can be counted: who depends on the seeds, whether tests
//! would notice a mistake, and which invariants bind the code. The thresholds are a rule of thumb,
//! see docs/LIMITS.md.

use crate::bundle::Bundle;
use crate::config::Router;
use crate::graph::*;
use serde::Serialize;
use std::collections::BTreeSet;

const DEPTH: usize = 2;
const MAX_CALLERS: u32 = 50;
const MAX_UNTESTED: u32 = 25;
const MAX_INVARIANTS: u32 = 25;
/// Scores from here on count as medium and large.
const MEDIUM: u32 = 25;
const LARGE: u32 = 60;

#[derive(Debug, Serialize)]
pub struct Route {
    /// 0 to 100
    pub score: u32,
    /// Places outside the tests that use the seeds, directly or through one step.
    pub callers: usize,
    pub caller_files: usize,
    pub seeds: usize,
    /// Seeds no test reaches.
    pub untested: usize,
    pub invariants: usize,
    pub steps: Vec<Step>,
}

#[derive(Debug, Serialize)]
pub struct Step {
    pub step: &'static str,
    pub model: String,
    pub effort: &'static str,
    pub why: String,
}

pub fn route(g: &Graph, b: &Bundle, names: &Router) -> Route {
    let seeds: BTreeSet<u32> = b
        .seeds
        .iter()
        .filter_map(|s| {
            let f = g.file(&s.path)?;
            g.find_symbol(f, &s.symbol).or(Some(g.at_line(f, s.line)))
        })
        .filter(|&n| !g.is_test(n))
        .collect();

    let mut seen = seeds.clone();
    let mut tested = BTreeSet::new();
    let mut front: Vec<(u32, u32)> = seeds.iter().map(|&n| (n, n)).collect();
    for _ in 0..DEPTH {
        let mut next = Vec::new();
        for (node, seed) in front {
            for e in g.in_edges(node).filter(|e| e.conf >= MIN_INCLUDE) {
                if g.is_test(e.src) {
                    tested.insert(seed);
                } else if g.nodes[e.src as usize].kind != NodeKind::Module && seen.insert(e.src) {
                    next.push((e.src, seed));
                }
            }
        }
        front = next;
    }
    let callers: Vec<u32> = seen.difference(&seeds).copied().collect();
    let files: BTreeSet<&str> = callers.iter().map(|&n| g.path(n)).collect();
    let untested = seeds.len() - tested.len();
    // An invariant of a class also binds its members.
    let binds = |i: &Invariant| {
        seeds
            .iter()
            .any(|&s| std::iter::successors(Some(s), |&n| g.nodes[n as usize].parent).any(|n| n == i.node))
    };
    let invariants = g.invariants.iter().filter(|i| binds(i)).count();

    let score = (10 * (files.len() as u32 + 1).ilog2()).min(MAX_CALLERS)
        + (MAX_UNTESTED as usize * untested).div_ceil(seeds.len().max(1)) as u32
        + (10 * invariants as u32).min(MAX_INVARIANTS);

    let tier = usize::from(score >= MEDIUM) + usize::from(score >= LARGE);
    let guessed = b.seeds.iter().all(|s| s.conf < RESOLVED);
    let open = b.uncertainty.len();
    let model = |t: usize| [&names.small, &names.medium, &names.large][t].clone();
    let effort = |t: usize| ["low", "medium", "high"][t];
    let step = |step, t: usize, why| Step { step, model: model(t), effort: effort(t), why };

    let understand = match (guessed, open) {
        (true, _) => (2, "the starting points are only guessed from words".to_string()),
        (false, 0) => (0, "the starting points are known, nothing is open".into()),
        (false, n) => (1, format!("{n} open uncertainties to clear up")),
    };
    let reach = format!("blast radius {score} of 100");
    let mut steps = vec![step("understand", understand.0, understand.1), step("change", tier, reach.clone())];
    steps.push(if tier == 0 {
        Step { step: "review", model: "none".into(), effort: "none", why: "the gate is enough here".into() }
    } else {
        step("review", tier, reach)
    });
    Route {
        score,
        callers: callers.len(),
        caller_files: files.len(),
        seeds: seeds.len(),
        untested,
        invariants,
        steps,
    }
}

impl Route {
    pub fn text(&self) -> String {
        let mut s = format!(
            "blast radius {} of 100: {} callers in {} files, {} of {} seeds without a test, {} invariants\n",
            self.score, self.callers, self.caller_files, self.untested, self.seeds, self.invariants
        );
        for x in &self.steps {
            s += &format!("  {:<11} {:<16} {:<7} {}\n", x.step, x.model, x.effort, x.why);
        }
        s
    }
}
