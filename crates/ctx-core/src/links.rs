//! Which tests belong to a seed. A test is required only if two independent signals agree:
//!
//! - *import*: static resolution. The test file imports or uses something from the seed's file.
//! - *coverage*: a measured run. A line inside the seed's definition ran during that test file.
//! - *name*: the test, its group or its file is named after the seed, its class or its file.
//!
//! The first two never look at names of tests, the third looks at nothing else. That is what
//! makes them independent. Edges that were themselves guessed from a name do not count as import.

use crate::graph::*;
use crate::seeds::Seeds;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

/// Shorter names occur in others by chance. A file of the same name counts at any length.
const MIN_NAME: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub test: u32,
    pub seed: u32,
    pub import: bool,
    pub coverage: bool,
    pub name: bool,
    /// The test case itself touches the seed, not only its file.
    pub direct: bool,
    /// What the name of the case itself matches: 3 the seed, 2 its class, 1 its file, 0 nothing.
    pub title: u8,
    /// Of the weaker signal.
    pub conf: Conf,
}

impl Link {
    pub fn required(&self) -> bool {
        self.name && (self.import || self.coverage)
    }

    /// Worth reading, not only worth running: a case that has just the file in common with the
    /// seed shows nothing about it.
    pub fn telling(&self) -> bool {
        self.direct || self.title > 1 || self.coverage
    }

    /// `import+name`
    pub fn signals(&self) -> String {
        let all = [(self.import, "import"), (self.coverage, "coverage"), (self.name, "name")];
        all.iter().filter(|x| x.0).map(|x| x.1).collect::<Vec<_>>().join("+")
    }
}

/// Every test case with at least one signal for a seed. The best link per case, best first.
pub fn find(g: &Graph, s: &Seeds) -> Vec<Link> {
    let cases = cases(g);
    let mut best: BTreeMap<u32, (usize, Link)> = BTreeMap::new();
    for (rank, seed) in s.seeds.iter().filter(|x| !g.is_test(x.node)).enumerate() {
        for l in links_to(g, seed.node, &cases) {
            match best.get(&l.test) {
                Some((_, old)) if key(old) <= key(&l) => {}
                _ => {
                    best.insert(l.test, (rank, l));
                }
            }
        }
    }
    let mut out: Vec<(usize, Link)> = best.into_values().collect();
    out.sort_by_key(|(rank, l)| (key(l), *rank, l.test));
    out.into_iter().map(|x| x.1).collect()
}

/// Smaller is better.
fn key(l: &Link) -> impl Ord + use<> {
    (Reverse(l.required()), Reverse(l.direct), Reverse(l.title), Reverse(l.coverage), Reverse(l.name))
}

/// Test cases per file: functions called `test…`, and `it`/`test` blocks without their groups.
fn cases(g: &Graph) -> BTreeMap<u32, Vec<u32>> {
    let groups: BTreeSet<u32> =
        g.nodes.iter().filter(|n| n.kind == NodeKind::Test).filter_map(|n| n.parent).collect();
    let mut out: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (i, n) in g.nodes.iter().enumerate() {
        let i = i as u32;
        let case = (n.kind == NodeKind::Test && !groups.contains(&i))
            || (n.kind.is_callable() && n.name().starts_with("test"));
        if case && g.is_test(i) {
            out.entry(n.file).or_default().push(i);
        }
    }
    out
}

fn links_to(g: &Graph, seed: u32, cases: &BTreeMap<u32, Vec<u32>>) -> Vec<Link> {
    let me = &g.nodes[seed as usize];
    let is_module = me.kind == NodeKind::Module;
    let related = |n: u32| {
        let inside = |a: u32, b: u32| {
            let mut cur = Some(a);
            while let Some(x) = cur.filter(|&x| x != b) {
                cur = g.nodes[x as usize].parent;
            }
            cur.is_some()
        };
        is_module || inside(n, seed) || inside(seed, n)
    };

    let mut importing: BTreeMap<u32, Conf> = BTreeMap::new();
    let mut direct: BTreeSet<u32> = BTreeSet::new();
    let mut covered: BTreeSet<u32> = BTreeSet::new();
    for n in g.nodes_of(me.file) {
        for e in g.in_edges(n).filter(|e| g.is_test(e.src)) {
            let file = g.nodes[e.src as usize].file;
            match e.kind {
                // The naming convention is a name, however certain it looks.
                EdgeKind::Covers if e.note == COVERAGE && n == seed => {
                    covered.insert(file);
                }
                EdgeKind::Covers | EdgeKind::Dynamic => {}
                _ if e.conf >= RESOLVED => {
                    let c = importing.entry(file).or_default();
                    *c = (*c).max(e.conf);
                    if related(n) {
                        direct.insert(e.src);
                    }
                }
                _ => {}
            }
        }
    }

    // What the seed is called: itself, the class around it, and its file.
    let mut names: Vec<String> = Vec::new();
    let mut cur = (!is_module).then_some(seed);
    while let Some(n) = cur {
        let n = &g.nodes[n as usize];
        if n.kind != NodeKind::Namespace {
            names.push(normal(n.name()));
        }
        cur = n.parent;
    }
    let stem = file_name(g.path(seed));
    names.push(stem.clone());
    let last = names.len() - 1;
    let named = |text: &str| -> u8 {
        let text = normal(text);
        match names.iter().position(|n| n.len() >= MIN_NAME && text.contains(n.as_str())) {
            Some(i) if i == last => 1,
            Some(0) => 3,
            Some(_) => 2,
            None => 0,
        }
    };

    let mut out = Vec::new();
    for (&file, list) in cases {
        let path = &g.files[file as usize].path;
        let test_file = file_name(path);
        let by_file = test_file == stem || named(&test_file) > 0;
        let (import, coverage) = (importing.get(&file).copied(), covered.contains(&file));
        for &test in list {
            let title = named(&g.nodes[test as usize].symbol);
            let name = title > 0 || by_file;
            if import.is_none() && !coverage && !name {
                continue;
            }
            let evidence = if coverage { EXACT } else { import.unwrap_or(DERIVED) };
            let two = name && (import.is_some() || coverage);
            out.push(Link {
                test,
                seed,
                import: import.is_some(),
                coverage,
                name,
                direct: direct.contains(&test),
                title,
                conf: if two { evidence.min(RESOLVED) } else { DERIVED },
            });
        }
    }
    out
}

/// `src/gis/test_transform.py`, `transform.test.ts` and `transform/index.ts` → `transform`
fn file_name(path: &str) -> String {
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or(path);
    let stem = file.split('.').next().unwrap_or(file);
    let stem = match stem {
        "__init__" | "index" | "tests" | "test" | "mod" => parts.next().unwrap_or(stem),
        _ => stem,
    };
    normal(stem.trim_start_matches("test_").trim_end_matches("_test").trim_end_matches("_tests"))
}

fn normal(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_of_files() {
        for p in [
            "a/transform.py",
            "t/test_transform.py",
            "transform.test.ts",
            "transform/index.ts",
            "transform/tests.py",
        ] {
            assert_eq!(file_name(p), "transform", "{p}");
        }
    }
}
