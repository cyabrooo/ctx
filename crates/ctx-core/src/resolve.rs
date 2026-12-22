//! Links per-file facts into a graph and assigns each edge its confidence:
//!
//! * exact 1.0    – the target follows from syntax alone (same file, explicit import, `self.x`)
//! * resolved 0.7 – one indirection: re-export, inferred receiver type, inheritance, path alias
//! * derived 0.4  – only the name matches, and it is unique in the repository
//! * dynamic 0.2  – several candidates, or the target is computed at run time

use crate::graph::*;
use crate::store::{Coverage, Entry};
use ctx_parse::{DefKind, FileFacts, Import, Lang, Recv, Ref, RefKind};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// More same-named candidates than this are reported as one entry instead of one each.
const MAX_CANDIDATES: usize = 5;

/// Methods of built-in types. Name matching on them would produce noise, not knowledge.
const BUILTIN_METHODS: &[&str] = &[
    "add",
    "all",
    "any",
    "append",
    "apply",
    "at",
    "bind",
    "call",
    "capitalize",
    "catch",
    "charAt",
    "charCodeAt",
    "clear",
    "close",
    "concat",
    "copy",
    "count",
    "decode",
    "delete",
    "discard",
    "encode",
    "endsWith",
    "endswith",
    "entries",
    "every",
    "exec",
    "extend",
    "fill",
    "filter",
    "finally",
    "find",
    "findIndex",
    "flat",
    "flatMap",
    "forEach",
    "format",
    "get",
    "group",
    "groups",
    "has",
    "includes",
    "index",
    "indexOf",
    "insert",
    "isdigit",
    "items",
    "join",
    "keys",
    "lastIndexOf",
    "localeCompare",
    "lower",
    "lstrip",
    "map",
    "match",
    "next",
    "padEnd",
    "padStart",
    "partition",
    "pop",
    "popitem",
    "push",
    "read",
    "reduce",
    "remove",
    "repeat",
    "replace",
    "replaceAll",
    "reverse",
    "rfind",
    "rsplit",
    "rstrip",
    "search",
    "set",
    "setdefault",
    "shift",
    "slice",
    "some",
    "sort",
    "splice",
    "split",
    "splitlines",
    "startsWith",
    "startswith",
    "strip",
    "sub",
    "substring",
    "test",
    "then",
    "title",
    "toFixed",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "trim",
    "trimEnd",
    "trimStart",
    "union",
    "unshift",
    "update",
    "upper",
    "values",
    "write",
];

const TS_EXT: &[&str] = &["ts", "tsx", "d.ts", "mts", "cts", "js", "jsx", "mjs", "cjs"];

struct Unit<'a> {
    path: &'a str,
    lang: Option<Lang>,
    facts: Option<&'a FileFacts>,
    /// Index of the module node; definition `i` is node `base + 1 + i`.
    base: u32,
    top: HashMap<&'a str, Vec<u32>>,
    symbols: HashMap<&'a str, u32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    Node(u32, Conf),
    Module(u32, Conf),
}

impl Target {
    fn cap(self, c: Conf) -> Target {
        match self {
            Target::Node(n, x) => Target::Node(n, x.min(c)),
            Target::Module(m, x) => Target::Module(m, x.min(c)),
        }
    }
}

struct Resolver<'a> {
    units: Vec<Unit<'a>>,
    files: HashMap<&'a str, u32>,
    packages: Vec<(&'a str, &'a str)>,
    /// Last path component without extension → Python files.
    py_tail: HashMap<&'a str, Vec<u32>>,
    owner: Vec<u32>,
    methods: [HashMap<&'a str, Vec<u32>>; 2],
    classes: [HashMap<&'a str, Vec<u32>>; 2],
    bases: HashMap<u32, Vec<(u32, Conf)>>,
}

fn family(lang: Option<Lang>) -> usize {
    lang.is_some_and(Lang::is_ts) as usize
}

pub fn build(repo_id: &str, entries: &BTreeMap<String, Entry>, coverage: &[Coverage]) -> Graph {
    let mut files = Vec::with_capacity(entries.len());
    let mut nodes: Vec<Node> = Vec::new();
    let mut units = Vec::with_capacity(entries.len());
    let mut packages = Vec::new();

    for (fi, (path, e)) in entries.iter().enumerate() {
        files.push(File {
            path: path.clone(),
            hash: e.hash.clone(),
            lines: e.lines,
            is_test: is_test_path(path),
        });
        if let Some(p) = &e.package {
            packages.push((p.as_str(), path.rsplit_once('/').map_or("", |x| x.0)));
        }
        let base = nodes.len() as u32;
        let first_def = e.facts.as_ref().and_then(|f| f.defs.iter().map(|d| d.start).min());
        nodes.push(Node {
            id: node_id(repo_id, path, "<module>", &e.hash),
            file: fi as u32,
            symbol: "<module>".into(),
            kind: NodeKind::Module,
            start: 1,
            end: e.lines.max(1),
            head_end: first_def.map_or(e.lines, |s| s.saturating_sub(1)).max(1),
            sig: String::new(),
            body: e.hash.clone(),
            parent: None,
        });
        let mut unit = Unit {
            path,
            lang: Lang::from_path(path),
            facts: e.facts.as_ref(),
            base,
            top: HashMap::new(),
            symbols: HashMap::new(),
        };
        let mut seen: HashMap<&str, u32> = HashMap::new();
        for (i, d) in e.facts.iter().flat_map(|f| f.defs.iter().enumerate()) {
            let idx = base + 1 + i as u32;
            let n = seen.entry(&d.symbol).or_insert(0);
            *n += 1;
            // Overloads and conditional definitions share a name; keep node ids distinct.
            let symbol = if *n == 1 { d.symbol.clone() } else { format!("{}#{n}", d.symbol) };
            nodes.push(Node {
                id: node_id(repo_id, path, &symbol, &d.body),
                file: fi as u32,
                symbol,
                kind: d.kind.into(),
                start: d.start,
                end: d.end,
                head_end: d.head_end,
                sig: d.sig.clone(),
                body: d.body.clone(),
                parent: d.parent.map(|p| base + 1 + p),
            });
            // `describe("RetryPolicy")` is a title, not a binding.
            if e.facts.as_ref().is_some_and(|f| f.is_module_level(d)) && d.kind != DefKind::Test {
                unit.top.entry(&d.name).or_default().push(idx);
            }
            unit.symbols.insert(&d.symbol, idx);
        }
        units.push(unit);
    }

    let mut r = Resolver {
        files: units.iter().enumerate().map(|(i, u)| (u.path, i as u32)).collect(),
        packages,
        py_tail: HashMap::new(),
        owner: nodes.iter().map(|n| n.file).collect(),
        methods: Default::default(),
        classes: Default::default(),
        bases: HashMap::new(),
        units,
    };
    r.index_names();
    let inherits = r.resolve_bases();
    let mut edges: Vec<Edge> = inherits;
    for ui in 0..r.units.len() {
        r.link_unit(ui as u32, &mut edges);
    }
    edges.extend(convention_edges(&r, &files));
    edges.extend(coverage_edges(&r, &files, &nodes, coverage));

    // Keep the strongest edge per (src, dst, kind, note).
    edges.retain(|e| e.dst != Some(e.src));
    edges.sort_by(|a, b| {
        (a.src, a.dst, a.kind, &a.note, std::cmp::Reverse(a.conf), a.line).cmp(&(
            b.src,
            b.dst,
            b.kind,
            &b.note,
            std::cmp::Reverse(b.conf),
            b.line,
        ))
    });
    edges.dedup_by(|b, a| (a.src, a.dst, a.kind, &a.note) == (b.src, b.dst, b.kind, &b.note));

    let mut invariants: Vec<Invariant> = r
        .units
        .iter()
        .flat_map(|u| {
            u.facts.iter().flat_map(|f| f.invariants.iter()).map(|i| Invariant {
                id: i.id.clone(),
                text: i.text.clone(),
                node: i.def.map_or(u.base, |d| u.base + 1 + d),
            })
        })
        .collect();
    invariants.sort_by(|a, b| (&a.id, a.node).cmp(&(&b.id, b.node)));

    Graph::new(files, nodes, edges, invariants)
}

fn node_id(repo_id: &str, path: &str, symbol: &str, body: &str) -> String {
    let mut h = blake3::Hasher::new();
    for part in [repo_id, path, symbol, body] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part.as_bytes());
    }
    h.finalize().to_hex()[..32].to_string()
}

impl<'a> Resolver<'a> {
    fn index_names(&mut self) {
        for (i, u) in self.units.iter().enumerate() {
            let fam = family(u.lang);
            if u.lang == Some(Lang::Python) {
                let parts = py_module(u.path);
                if let Some(tail) = parts.last() {
                    self.py_tail.entry(tail).or_default().push(i as u32);
                }
            }
            let Some(f) = u.facts else { continue };
            for (j, d) in f.defs.iter().enumerate() {
                let idx = u.base + 1 + j as u32;
                match d.kind {
                    DefKind::Method => self.methods[fam].entry(&d.name).or_default().push(idx),
                    DefKind::Class => self.classes[fam].entry(&d.name).or_default().push(idx),
                    _ => {}
                }
            }
        }
    }

    fn unit_of(&self, node: u32) -> u32 {
        self.owner[node as usize]
    }

    fn def(&self, node: u32) -> Option<&'a ctx_parse::Def> {
        let u = &self.units[self.unit_of(node) as usize];
        u.facts?.defs.get((node - u.base).checked_sub(1)? as usize)
    }

    fn resolve_bases(&mut self) -> Vec<Edge> {
        let mut edges = Vec::new();
        for (ui, u) in self.units.iter().enumerate() {
            for r in u.facts.iter().flat_map(|f| &f.refs).filter(|r| r.kind == RefKind::Inherit) {
                let Some(scope) = r.scope else { continue };
                let target = match &r.recv {
                    Recv::Name(o) => self.member_of_name(ui as u32, o, &r.name),
                    _ => self.lookup(ui as u32, &r.name),
                };
                if let Some(Target::Node(dst, conf)) = target {
                    let src = u.base + 1 + scope;
                    edges.push(edge(src, Some(dst), EdgeKind::Inherit, conf, r.line, ""));
                }
            }
        }
        for e in &edges {
            if let Some(d) = e.dst {
                self.bases.entry(e.src).or_default().push((d, e.conf));
            }
        }
        edges
    }

    fn link_unit(&self, ui: u32, edges: &mut Vec<Edge>) {
        let u = &self.units[ui as usize];
        let Some(f) = u.facts else { return };
        for i in &f.imports {
            match self.import_target(ui, i, &mut HashSet::new()) {
                Some(Target::Module(m, c)) => {
                    let dst = self.units[m as usize].base;
                    edges.push(edge(u.base, Some(dst), EdgeKind::Import, c, i.line, ""));
                }
                Some(Target::Node(n, c)) => {
                    edges.push(edge(u.base, Some(n), EdgeKind::Import, c, i.line, ""));
                }
                None => {}
            }
        }
        for r in &f.refs {
            let src = r.scope.map_or(u.base, |s| u.base + 1 + s);
            match r.kind {
                RefKind::Inherit => {}
                RefKind::Dynamic => {
                    edges.push(edge(src, None, EdgeKind::Dynamic, DYNAMIC, r.line, &r.name));
                }
                RefKind::Use => {
                    // Mentions of whole modules are covered by the import edge.
                    if let Some(Target::Node(n, c)) = self.lookup(ui, &r.name) {
                        edges.push(edge(src, Some(n), EdgeKind::Use, c, r.line, ""));
                    }
                }
                RefKind::Call => self.link_call(ui, src, r, edges),
            }
        }
    }

    fn link_call(&self, ui: u32, src: u32, r: &Ref, edges: &mut Vec<Edge>) {
        let mut push = |n: u32, c: Conf| {
            edges.push(edge(src, Some(n), EdgeKind::Call, c, r.line, ""));
            // Constructing a class runs its constructor.
            if self.def(n).is_some_and(|d| d.kind == DefKind::Class) {
                for ctor in ["__init__", "constructor"] {
                    if let Some((m, mc)) = self.method(n, ctor, 0) {
                        edges.push(edge(src, Some(m), EdgeKind::Call, c.min(mc), r.line, ""));
                    }
                }
            }
        };
        let hit = match &r.recv {
            Recv::None => match self.lookup(ui, &r.name) {
                Some(Target::Node(n, c)) => Some((n, c)),
                _ => return, // builtin, global or external
            },
            Recv::This => match self.class_of(src) {
                Some(c) => self.method(c, &r.name, 0),
                None => None,
            },
            Recv::Super => {
                let Some(c) = self.class_of(src) else { return };
                let bases = self.bases.get(&c).map(Vec::as_slice).unwrap_or(&[]);
                let hit = bases.iter().find_map(|(b, bc)| {
                    self.method(*b, &r.name, 1).map(|(n, c)| (n, c.min(*bc).min(RESOLVED)))
                });
                match hit {
                    Some(h) => Some(h),
                    None => return, // the base class is external
                }
            }
            Recv::Typed(t) => match self.class_named(ui, t) {
                Some((class, c)) => match self.method(class, &r.name, 0) {
                    Some((n, mc)) => Some((n, mc.min(c).min(RESOLVED))),
                    None => return,
                },
                None => return, // a type from outside the repository
            },
            Recv::Name(o) => {
                if let Some(Target::Node(n, c)) = self.member_of_name(ui, o, &r.name) {
                    Some((n, c))
                } else if self.is_repo_value(ui, o) {
                    None
                } else {
                    return;
                }
            }
            Recv::Unknown => None,
        };
        if let Some((n, c)) = hit {
            push(n, c);
            return;
        }

        // Only the name is left.
        if BUILTIN_METHODS.binary_search(&r.name.as_str()).is_ok() {
            return;
        }
        let fam = family(self.units[ui as usize].lang);
        let all = self.methods[fam].get(r.name.as_str()).map(Vec::as_slice).unwrap_or(&[]);
        // Production code does not call into tests.
        let from_test = is_test_path(self.units[ui as usize].path);
        let in_test = |n: u32| is_test_path(self.units[self.unit_of(n) as usize].path);
        let cands: Vec<u32> = all.iter().copied().filter(|&n| from_test || !in_test(n)).collect();
        match cands.len() {
            0 => {}
            1 => push(cands[0], DERIVED),
            2..=MAX_CANDIDATES => {
                for &c in &cands {
                    let note = format!(".{}() has {} candidates", r.name, cands.len());
                    edges.push(edge(src, Some(c), EdgeKind::Dynamic, DYNAMIC, r.line, &note));
                }
            }
            n => {
                let note = format!(".{}() has {n} candidates", r.name);
                edges.push(edge(src, None, EdgeKind::Dynamic, DYNAMIC, r.line, &note));
            }
        }
    }

    /// Does `name` denote a module-level value of this repository (as opposed to `console`)?
    fn is_repo_value(&self, ui: u32, name: &str) -> bool {
        match self.lookup(ui, name) {
            Some(Target::Node(n, _)) => self.def(n).is_some_and(|d| d.kind == DefKind::Var),
            _ => false,
        }
    }

    fn class_of(&self, node: u32) -> Option<u32> {
        let u = &self.units[self.unit_of(node) as usize];
        let mut cur = Some(node);
        while let Some(n) = cur {
            let d = self.def(n)?;
            if d.kind == DefKind::Class {
                return Some(n);
            }
            cur = d.parent.map(|p| u.base + 1 + p);
        }
        None
    }

    fn class_named(&self, ui: u32, name: &str) -> Option<(u32, Conf)> {
        match self.lookup(ui, name) {
            Some(Target::Node(n, c)) => {
                let kind = self.def(n)?.kind;
                matches!(kind, DefKind::Class | DefKind::Interface).then_some((n, c))
            }
            Some(Target::Module(..)) => None,
            None => {
                // Not imported here, e.g. the type of a value returned by a factory.
                let fam = family(self.units[ui as usize].lang);
                match self.classes[fam].get(name).map(Vec::as_slice) {
                    Some([one]) => Some((*one, DERIVED)),
                    _ => None,
                }
            }
        }
    }

    /// Method lookup along the inheritance chain.
    fn method(&self, class: u32, name: &str, depth: u32) -> Option<(u32, Conf)> {
        let u = &self.units[self.unit_of(class) as usize];
        let symbol = format!("{}.{}", self.def(class)?.symbol, name);
        if let Some(&n) = u.symbols.get(symbol.as_str()) {
            return Some((n, if depth == 0 { EXACT } else { RESOLVED }));
        }
        if depth > 8 {
            return None;
        }
        self.bases
            .get(&class)?
            .iter()
            .find_map(|(b, bc)| self.method(*b, name, depth + 1).map(|(n, c)| (n, c.min(*bc).min(RESOLVED))))
    }

    /// `object.name` where `object` is an identifier or a dotted module path.
    fn member_of_name(&self, ui: u32, object: &str, name: &str) -> Option<Target> {
        match self.lookup(ui, object)? {
            Target::Module(m, c) => {
                let hit = self.export(m, name, &mut HashSet::new())?;
                Some(hit.cap(c))
            }
            Target::Node(n, c) => {
                let (m, mc) = self.method(n, name, 0)?;
                Some(Target::Node(m, mc.min(c).min(RESOLVED)))
            }
        }
    }

    /// What a bare name means inside a file.
    fn lookup(&self, ui: u32, name: &str) -> Option<Target> {
        let u = &self.units[ui as usize];
        if let Some(t) = top_level(u, name) {
            return Some(t);
        }
        let f = u.facts?;
        if let Some(i) = f.imports.iter().rev().find(|i| i.local == name) {
            return self.import_target(ui, i, &mut HashSet::new());
        }
        if u.lang == Some(Lang::Python) {
            for i in f.imports.iter().filter(|i| i.reexport.as_deref() == Some("*")) {
                if let Some((m, c)) = self.module(ui, &i.module)
                    && let Some(t) = self.export(m, name, &mut HashSet::new())
                {
                    return Some(t.cap(c).cap(RESOLVED));
                }
            }
        }
        None
    }

    fn import_target(&self, ui: u32, i: &'a Import, seen: &mut HashSet<(u32, String)>) -> Option<Target> {
        let u = &self.units[ui as usize];
        if i.name == "*" {
            return self.module(ui, &i.module).map(|(m, c)| Target::Module(m, c));
        }
        let module = self.module(ui, &i.module);
        if let Some((m, c)) = module
            && let Some(t) = self.export(m, &i.name, seen)
        {
            return Some(t.cap(c));
        }
        if u.lang == Some(Lang::Python) {
            // `from pkg import submodule`
            let sep = if i.module.ends_with('.') { "" } else { "." };
            if let Some((m, c)) = self.module(ui, &format!("{}{sep}{}", i.module, i.name)) {
                return Some(Target::Module(m, c));
            }
        }
        // The file is known but the name is not (type-only export, macro, …).
        module.map(|(m, c)| Target::Module(m, c))
    }

    fn export(&self, m: u32, name: &str, seen: &mut HashSet<(u32, String)>) -> Option<Target> {
        if !seen.insert((m, name.to_string())) {
            return None;
        }
        let u = &self.units[m as usize];
        let f = u.facts?;
        if name == "default"
            && let Some(d) = &f.default_export
            && let Some(t) = top_level(u, d)
        {
            return Some(t);
        }
        if let Some(t) = top_level(u, name) {
            return Some(t);
        }
        for i in &f.imports {
            let named = i.reexport.as_deref() == Some(name) || i.local == name;
            if named && let Some(t) = self.import_target(m, i, seen) {
                return Some(t.cap(RESOLVED));
            }
        }
        for i in f.imports.iter().filter(|i| i.reexport.as_deref() == Some("*")) {
            if let Some((next, c)) = self.module(m, &i.module)
                && let Some(t) = self.export(next, name, seen)
            {
                return Some(t.cap(c).cap(RESOLVED));
            }
        }
        None
    }

    fn module(&self, ui: u32, spec: &str) -> Option<(u32, Conf)> {
        match self.units[ui as usize].lang? {
            Lang::Python => self.py_resolve(ui, spec),
            _ => self.ts_resolve(ui, spec),
        }
    }

    fn py_resolve(&self, ui: u32, spec: &str) -> Option<(u32, Conf)> {
        let path = self.units[ui as usize].path;
        let dir = path.rsplit_once('/').map_or("", |x| x.0);
        let dots = spec.len() - spec.trim_start_matches('.').len();
        if dots > 0 {
            let mut base = dir;
            for _ in 1..dots {
                base = base.rsplit_once('/').map_or("", |x| x.0);
            }
            let rest = spec[dots..].replace('.', "/");
            return self.py_file(&join(base, &rest)).map(|f| (f, EXACT));
        }
        let want: Vec<&str> = spec.split('.').collect();
        let mut hits: Vec<(usize, usize, u32)> = Vec::new();
        for &c in self.py_tail.get(want.last()?)? {
            let cpath = self.units[c as usize].path;
            let parts = py_module(cpath);
            let Some(prefix) = parts.len().checked_sub(want.len()) else { continue };
            if parts[prefix..] != want[..] {
                continue;
            }
            // Only a source root can hold a top-level package: `utils/logging.py` inside
            // the package `utils` is not what `import logging` means.
            let root = parts[..prefix].join("/");
            if self.files.contains_key(join(&root, "__init__.py").as_str()) {
                continue;
            }
            let common = path.bytes().zip(cpath.bytes()).take_while(|(a, b)| a == b).count();
            hits.push((usize::MAX - common, parts.len(), c));
        }
        hits.sort();
        let conf = if hits.len() == 1 { EXACT } else { RESOLVED };
        hits.first().map(|h| (h.2, conf))
    }

    fn py_file(&self, base: &str) -> Option<u32> {
        [format!("{base}.py"), join(base, "__init__.py"), format!("{base}.pyi")]
            .iter()
            .find_map(|p| self.files.get(p.as_str()).copied())
    }

    fn ts_resolve(&self, ui: u32, spec: &str) -> Option<(u32, Conf)> {
        let dir = self.units[ui as usize].path.rsplit_once('/').map_or("", |x| x.0);
        if spec.starts_with('.') {
            return self.ts_file(&normalize(dir, spec)?).map(|f| (f, EXACT));
        }
        for (name, pkg_dir) in &self.packages {
            let Some(rest) = spec.strip_prefix(name) else { continue };
            let hit = if rest.is_empty() {
                ["src/index", "index", "lib/index", "src/main"]
                    .iter()
                    .find_map(|e| self.ts_file(&join(pkg_dir, e)))
            } else if let Some(sub) = rest.strip_prefix('/') {
                self.ts_file(&join(pkg_dir, sub)).or_else(|| self.ts_file(&join(pkg_dir, &join("src", sub))))
            } else {
                None
            };
            if let Some(f) = hit {
                return Some((f, RESOLVED));
            }
        }
        // Path aliases: `@/lib/x`, `~/lib/x`, `src/lib/x`. Accept only a unique match.
        let tail = ["@/", "~/", "#/"].iter().find_map(|p| spec.strip_prefix(p));
        let tail = tail.or_else(|| spec.starts_with("src/").then_some(spec))?;
        let mut dir = Some(dir);
        while let Some(d) = dir {
            for root in [d.to_string(), join(d, "src")] {
                if let Some(f) = self.ts_file(&join(&root, tail)) {
                    return Some((f, RESOLVED));
                }
            }
            dir = if d.is_empty() { None } else { Some(d.rsplit_once('/').map_or("", |x| x.0)) };
        }
        None
    }

    fn ts_file(&self, base: &str) -> Option<u32> {
        let get = |p: &str| self.files.get(p).copied().filter(|f| self.units[*f as usize].lang.is_some());
        // `./x.js` in TypeScript sources usually means `./x.ts`.
        let stem = [".js", ".mjs", ".cjs", ".jsx"].iter().find_map(|e| base.strip_suffix(e));
        if let Some(s) = stem
            && let Some(f) = TS_EXT.iter().find_map(|e| get(&format!("{s}.{e}")))
        {
            return Some(f);
        }
        get(base)
            .or_else(|| TS_EXT.iter().find_map(|e| get(&format!("{base}.{e}"))))
            .or_else(|| TS_EXT.iter().find_map(|e| get(&join(base, &format!("index.{e}")))))
    }
}

fn top_level(u: &Unit, name: &str) -> Option<Target> {
    let v = u.top.get(name)?;
    // With several definitions the last one wins at run time, but we cannot be sure.
    Some(Target::Node(*v.last()?, if v.len() == 1 { EXACT } else { RESOLVED }))
}

fn edge(src: u32, dst: Option<u32>, kind: EdgeKind, conf: Conf, line: u32, note: &str) -> Edge {
    Edge { src, dst, kind, conf, line, note: note.to_string() }
}

fn join(a: &str, b: &str) -> String {
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a}/{b}"),
    }
}

/// Resolves `.` and `..`; `None` if the path leaves the repository.
fn normalize(dir: &str, spec: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for p in spec.split('/') {
        match p {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(p),
        }
    }
    Some(parts.join("/"))
}

/// `src/pkg/mod.py` → `[src, pkg, mod]`, `pkg/__init__.py` → `[pkg]`.
fn py_module(path: &str) -> Vec<&str> {
    let stem = path.rsplit_once('.').map_or(path, |x| x.0);
    let mut parts: Vec<&str> = stem.split('/').collect();
    if parts.last() == Some(&"__init__") {
        parts.pop();
    }
    parts
}

/// `foo.test.ts` ↔ `foo.ts`, `test_foo.py` ↔ `foo.py`, if the counterpart is unique.
fn convention_edges(r: &Resolver, files: &[File]) -> Vec<Edge> {
    let stem = |p: &str| -> String {
        let f = p.rsplit('/').next().unwrap_or(p);
        let s = f.split('.').next().unwrap_or(f);
        s.trim_start_matches("test_").trim_end_matches("_test").to_string()
    };
    let mut code: HashMap<(usize, String), Vec<usize>> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        if !f.is_test && r.units[i].lang.is_some() {
            code.entry((family(r.units[i].lang), stem(&f.path))).or_default().push(i);
        }
    }
    let mut out = Vec::new();
    for (i, f) in files.iter().enumerate() {
        if !f.is_test || r.units[i].lang.is_none() {
            continue;
        }
        if let Some([one]) = code.get(&(family(r.units[i].lang), stem(&f.path))).map(Vec::as_slice) {
            let (src, dst) = (r.units[i].base, r.units[*one].base);
            out.push(edge(src, Some(dst), EdgeKind::Covers, RESOLVED, 1, "naming convention"));
        }
    }
    out
}

fn coverage_edges(r: &Resolver, files: &[File], nodes: &[Node], cov: &[Coverage]) -> Vec<Edge> {
    let mut out = Vec::new();
    for c in cov {
        let (Some(&t), Some(&f)) = (r.files.get(c.test.as_str()), r.files.get(c.path.as_str())) else {
            continue;
        };
        if files[f as usize].hash != c.hash {
            continue;
        }
        let u = &r.units[f as usize];
        let count = u.facts.map_or(0, |x| x.defs.len()) as u32;
        let mut hit = BTreeSet::new();
        for &l in &c.lines {
            let inside = (u.base + 1..=u.base + count).filter(|&n| {
                let x = &nodes[n as usize];
                x.start <= l && l <= x.end
            });
            // Importing a file runs its `def` lines and class bodies. Only a line inside a
            // function proves that a definition, and what it is nested in, was used.
            let inner = inside.min_by_key(|&n| (nodes[n as usize].end - nodes[n as usize].start, n));
            let runs = |&n: &u32| {
                let first = u.facts.map_or(u32::MAX, |f| f.defs[(n - u.base - 1) as usize].runs_from);
                nodes[n as usize].kind.is_callable() && l >= first
            };
            let mut cur = inner.filter(runs);
            while let Some(n) = cur {
                hit.insert(n);
                cur = nodes[n as usize].parent;
            }
        }
        let test = r.units[t as usize].base;
        out.extend(hit.into_iter().map(|n| edge(test, Some(n), EdgeKind::Covers, EXACT, 1, "coverage")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_list_is_sorted_for_binary_search() {
        assert!(BUILTIN_METHODS.windows(2).all(|w| w[0] < w[1]));
    }

    fn graph(files: &[(&str, &str)]) -> Graph {
        let entries = files
            .iter()
            .map(|(p, s)| {
                let facts = Lang::from_path(p).map(|l| ctx_parse::parse(l, s).unwrap());
                let package = p.ends_with("package.json").then(|| {
                    serde_json::from_str::<serde_json::Value>(s).unwrap()["name"]
                        .as_str()
                        .unwrap()
                        .to_string()
                });
                let e = Entry { hash: s.to_string(), lines: ctx_parse::count_lines(s), facts, package };
                (p.to_string(), e)
            })
            .collect();
        build("r", &entries, &[])
    }

    /// Confidence of the edge `src -> dst`, both written as `path:symbol`.
    fn conf(g: &Graph, src: &str, dst: &str) -> Option<Conf> {
        let label = |n: u32| format!("{}:{}", g.path(n), g.nodes[n as usize].symbol);
        g.edges
            .iter()
            .filter(|e| label(e.src) == src && e.dst.is_some_and(|d| label(d) == dst))
            .map(|e| e.conf)
            .max()
    }

    #[test]
    fn python_confidence_levels() {
        let g = graph(&[
            ("src/pkg/__init__.py", "from .core import run\n"),
            (
                "src/pkg/core.py",
                "class Base:\n    def ping(self): ...\n\ndef run(): ...\n\ndef rare(): ...\n",
            ),
            ("src/pkg/logging.py", "def info(): ...\n"),
            (
                "src/pkg/use.py",
                "import logging\nfrom pkg import run\nfrom .core import Base, rare\nfrom . import core\n\n\
                 class Kid(Base):\n    def go(self, x):\n        self.ping()\n        self.own()\n        x.unusual()\n        x.twice()\n        logging.info()\n    def own(self): ...\n\n\
                 def f():\n    run()\n    rare()\n    core.run()\n    k = Kid()\n    k.own()\n",
            ),
            ("lib/a.py", "class A:\n    def unusual(self): ...\n    def twice(self): ...\n"),
            ("lib/b.py", "class B:\n    def twice(self): ...\n"),
        ]);
        let u = "src/pkg/use.py:";
        let c = |s: &str, d: &str| conf(&g, &format!("{u}{s}"), d);
        assert_eq!(c("f", "src/pkg/core.py:rare"), Some(EXACT));
        assert_eq!(c("f", "src/pkg/core.py:run"), Some(EXACT), "module attribute");
        assert_eq!(c("<module>", "src/pkg/core.py:run"), Some(RESOLVED), "re-export");
        assert_eq!(c("f", "src/pkg/use.py:Kid.own"), Some(RESOLVED), "inferred type");
        assert_eq!(c("Kid.go", "src/pkg/use.py:Kid.own"), Some(EXACT), "self");
        assert_eq!(c("Kid.go", "src/pkg/core.py:Base.ping"), Some(RESOLVED), "inherited");
        assert_eq!(c("Kid.go", "lib/a.py:A.unusual"), Some(DERIVED), "unique name");
        assert_eq!(c("Kid.go", "lib/a.py:A.twice"), Some(DYNAMIC), "ambiguous name");
        assert_eq!(c("Kid.go", "src/pkg/logging.py:info"), None, "stdlib is not the package file");
    }

    #[test]
    fn typescript_module_resolution() {
        let g = graph(&[
            ("packages/util/package.json", "{\"name\": \"@acme/util\"}"),
            ("packages/util/src/index.ts", "export * from './pad.js';\nexport default function main() {}\n"),
            ("packages/util/src/pad.ts", "export function pad() {}\n"),
            ("app/src/lib/io.ts", "export const io = () => 1;\n"),
            (
                "app/src/x/main.ts",
                "import main, { pad } from '@acme/util';\nimport { io } from '@/lib/io';\nimport { io as rel } from '../lib/io';\nimport { nope } from 'react';\n\
                 export function a() { pad(); }\nexport function b() { io(); }\nexport function c() { rel(); }\nexport function d() { main(); nope(); }\n",
            ),
        ]);
        let m = "app/src/x/main.ts:";
        let c = |s: &str, d: &str| conf(&g, &format!("{m}{s}"), d);
        assert_eq!(c("a", "packages/util/src/pad.ts:pad"), Some(RESOLVED));
        assert_eq!(c("b", "app/src/lib/io.ts:io"), Some(RESOLVED));
        assert_eq!(c("c", "app/src/lib/io.ts:io"), Some(EXACT));
        assert_eq!(c("d", "packages/util/src/index.ts:main"), Some(RESOLVED));
    }

    #[test]
    fn test_titles_do_not_shadow_imports() {
        let g = graph(&[
            ("a.ts", "export class Foo { run() {} }\n"),
            (
                "a.test.ts",
                "import { Foo } from './a';\ndescribe('Foo', () => {\n  it('runs', () => { new Foo().run(); });\n});\n",
            ),
        ]);
        assert_eq!(conf(&g, "a.test.ts:Foo > runs", "a.ts:Foo.run"), Some(RESOLVED));
        assert_eq!(conf(&g, "a.test.ts:Foo > runs", "a.ts:Foo"), Some(EXACT));
    }

    #[test]
    fn cyclic_reexports_terminate() {
        let g = graph(&[
            ("a.ts", "export * from './b';\nimport { x } from './b';\nx();\n"),
            ("b.ts", "export * from './a';\n"),
        ]);
        assert!(g.edges.iter().all(|e| e.kind == EdgeKind::Import));
    }
}
