//! In-memory graph. Vectors are sorted, so iteration order never depends on hashing.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Edge confidence in thousandths; integers keep scoring bit-exact on every platform.
pub type Conf = u16;
pub const EXACT: Conf = 1000;
pub const RESOLVED: Conf = 700;
pub const DERIVED: Conf = 400;
pub const DYNAMIC: Conf = 200;
/// Edges below this never pull code into a bundle; they become uncertainty entries.
pub const MIN_INCLUDE: Conf = DERIVED;

pub fn conf_str(c: Conf) -> String {
    let s = format!("{}.{:03}", c / 1000, c % 1000);
    let t = s.trim_end_matches('0');
    if t.ends_with('.') { format!("{t}0") } else { t.to_string() }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Module,
    Function,
    Method,
    Class,
    Interface,
    Type,
    Enum,
    Var,
    Test,
    Namespace,
}

impl NodeKind {
    pub const ALL: [NodeKind; 10] = [
        NodeKind::Module,
        NodeKind::Function,
        NodeKind::Method,
        NodeKind::Class,
        NodeKind::Interface,
        NodeKind::Type,
        NodeKind::Enum,
        NodeKind::Var,
        NodeKind::Test,
        NodeKind::Namespace,
    ];

    pub fn is_callable(self) -> bool {
        matches!(self, NodeKind::Function | NodeKind::Method)
    }
}

impl From<ctx_parse::DefKind> for NodeKind {
    fn from(k: ctx_parse::DefKind) -> Self {
        use ctx_parse::DefKind as D;
        match k {
            D::Function => NodeKind::Function,
            D::Method => NodeKind::Method,
            D::Class => NodeKind::Class,
            D::Interface => NodeKind::Interface,
            D::Type => NodeKind::Type,
            D::Enum => NodeKind::Enum,
            D::Var => NodeKind::Var,
            D::Test => NodeKind::Test,
            D::Namespace => NodeKind::Namespace,
        }
    }
}

/// Note of a [`EdgeKind::Covers`] edge that was measured, not guessed from file names.
pub const COVERAGE: &str = "coverage";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum EdgeKind {
    Call,
    Use,
    Inherit,
    Import,
    /// Test file → code under test, from coverage data or naming convention.
    Covers,
    /// Run-time dispatch; `note` describes the site.
    Dynamic,
}

impl EdgeKind {
    pub const ALL: [EdgeKind; 6] = [
        EdgeKind::Call,
        EdgeKind::Use,
        EdgeKind::Inherit,
        EdgeKind::Import,
        EdgeKind::Covers,
        EdgeKind::Dynamic,
    ];
}

#[derive(Clone, Debug, PartialEq)]
pub struct File {
    pub path: String,
    pub hash: String,
    pub lines: u32,
    pub is_test: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// Hash over (repo_id, path, symbol, body hash).
    pub id: String,
    pub file: u32,
    pub symbol: String,
    pub kind: NodeKind,
    pub start: u32,
    pub end: u32,
    pub head_end: u32,
    pub sig: String,
    pub body: String,
    pub parent: Option<u32>,
}

impl Node {
    pub fn name(&self) -> &str {
        match self.kind {
            NodeKind::Test => &self.symbol,
            _ => self.symbol.rsplit('.').next().unwrap_or(&self.symbol),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Edge {
    pub src: u32,
    pub dst: Option<u32>,
    pub kind: EdgeKind,
    pub conf: Conf,
    pub line: u32,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Invariant {
    pub id: String,
    pub text: String,
    pub node: u32,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub files: Vec<File>,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub invariants: Vec<Invariant>,
    out: Vec<Vec<u32>>,
    inc: Vec<Vec<u32>>,
    file_index: HashMap<String, u32>,
    /// First node of each file (its module node); nodes of a file are contiguous.
    first: Vec<u32>,
}

impl Graph {
    pub fn new(files: Vec<File>, nodes: Vec<Node>, edges: Vec<Edge>, invariants: Vec<Invariant>) -> Graph {
        let mut out = vec![Vec::new(); nodes.len()];
        let mut inc = vec![Vec::new(); nodes.len()];
        for (i, e) in edges.iter().enumerate() {
            out[e.src as usize].push(i as u32);
            if let Some(d) = e.dst {
                inc[d as usize].push(i as u32);
            }
        }
        let mut first = vec![nodes.len() as u32; files.len() + 1];
        for (i, n) in nodes.iter().enumerate().rev() {
            first[n.file as usize] = i as u32;
        }
        let file_index = files.iter().enumerate().map(|(i, f)| (f.path.clone(), i as u32)).collect();
        Graph { files, nodes, edges, invariants, out, inc, file_index, first }
    }

    pub fn file(&self, path: &str) -> Option<u32> {
        self.file_index.get(path).copied()
    }

    pub fn path(&self, node: u32) -> &str {
        &self.files[self.nodes[node as usize].file as usize].path
    }

    /// Symbol, or the file name of a module.
    pub fn label(&self, node: u32) -> String {
        match self.nodes[node as usize].kind {
            NodeKind::Module => self.path(node).rsplit('/').next().unwrap_or("").to_string(),
            _ => self.nodes[node as usize].symbol.clone(),
        }
    }

    pub fn is_test(&self, node: u32) -> bool {
        self.files[self.nodes[node as usize].file as usize].is_test
    }

    pub fn module(&self, file: u32) -> u32 {
        self.first[file as usize]
    }

    pub fn nodes_of(&self, file: u32) -> std::ops::Range<u32> {
        self.first[file as usize]..self.first[file as usize + 1]
    }

    pub fn out_edges(&self, node: u32) -> impl Iterator<Item = &Edge> {
        self.out[node as usize].iter().map(|&i| &self.edges[i as usize])
    }

    pub fn in_edges(&self, node: u32) -> impl Iterator<Item = &Edge> {
        self.inc[node as usize].iter().map(|&i| &self.edges[i as usize])
    }

    /// Smallest definition around a line, or the module node.
    pub fn at_line(&self, file: u32, line: u32) -> u32 {
        self.nodes_of(file)
            .skip(1)
            .filter(|&n| {
                let n = &self.nodes[n as usize];
                n.start <= line && line <= n.end
            })
            .min_by_key(|&i| {
                let n = &self.nodes[i as usize];
                (n.end - n.start, i)
            })
            .unwrap_or_else(|| self.module(file))
    }

    pub fn find_symbol(&self, file: u32, symbol: &str) -> Option<u32> {
        self.nodes_of(file).find(|&n| self.nodes[n as usize].symbol == symbol)
    }
}

pub fn is_test_path(path: &str) -> bool {
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.split('.').next().unwrap_or(file);
    let mut dirs = dir.split('/');
    if file.ends_with(".py") {
        // `django/test/` is a library for tests, not a test; a top-level `test/` is one.
        return path.starts_with("test/")
            || dirs.any(|d| d == "tests")
            || stem.starts_with("test_")
            || stem.ends_with("_test")
            || matches!(stem, "conftest" | "tests");
    }
    dirs.any(|d| matches!(d, "test" | "tests" | "__tests__" | "spec"))
        || file.contains(".test.")
        || file.contains(".spec.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paths() {
        for p in [
            "tests/a.py",
            "x/tests/util.py",
            "test/a.py",
            "a/test_b.py",
            "a/tests.py",
            "src/a.test.ts",
            "test/a.js",
        ] {
            assert!(is_test_path(p), "{p}");
        }
        for p in ["django/test/client.py", "src/testing.ts", "contest.py", "src/latest/a.ts"] {
            assert!(!is_test_path(p), "{p}");
        }
    }

    #[test]
    fn confidence_formatting() {
        assert_eq!([1000, 700, 50].map(conf_str), ["1.0", "0.7", "0.05"]);
    }
}
