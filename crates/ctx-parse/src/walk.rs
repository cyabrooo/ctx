//! State shared by the language extractors.

use crate::{Def, DefKind, FileFacts, Import, Invariant, Recv, Ref, RefKind};
use regex::Regex;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::LazyLock;
use tree_sitter::Node;

/// Machine-generated sources can nest absurdly deep; below this we stop descending.
const MAX_DEPTH: u32 = 1500;

static INVARIANT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"@invariant\s+([A-Za-z][A-Za-z0-9_.-]*)\s*:\s*(.+?)\s*(?:\*/)?\s*$").unwrap()
});

/// Names known inside one function, used to avoid linking shadowed identifiers.
#[derive(Default)]
struct Locals {
    names: BTreeSet<String>,
    types: BTreeMap<String, String>,
}

pub struct Walker<'a> {
    pub src: &'a str,
    pub facts: FileFacts,
    pub scope: Option<u32>,
    /// Innermost enclosing class, if any.
    pub class: Option<u32>,
    pub depth: u32,
    locals: Vec<Locals>,
    /// `(class, field) -> type name`
    fields: HashMap<(u32, String), String>,
    /// `self.field.method()` sites, resolved once all fields are known.
    pending_fields: Vec<(usize, u32, String)>,
    /// Identifier mentions, filtered at the end against module-level names.
    mentions: BTreeSet<(Option<u32>, String, u32)>,
}

impl<'a> Walker<'a> {
    pub fn new(src: &'a str) -> Self {
        Walker {
            src,
            facts: FileFacts { lines: crate::count_lines(src), ..Default::default() },
            scope: None,
            class: None,
            depth: 0,
            locals: Vec::new(),
            fields: HashMap::new(),
            pending_fields: Vec::new(),
            mentions: BTreeSet::new(),
        }
    }

    pub fn text(&self, n: Node) -> &'a str {
        &self.src[n.byte_range()]
    }

    pub fn too_deep(&self) -> bool {
        self.depth > MAX_DEPTH
    }

    /// Registers a definition spanning `outer` (which may include `export` or decorators).
    pub fn def(&mut self, outer: Node, name: &str, kind: DefKind, body: Option<Node>) -> u32 {
        let start_node = attach_comments(outer);
        let start = start_node.start_position().row as u32 + 1;
        let end = last_line(outer);
        let sig_end = match kind {
            DefKind::Function | DefKind::Method | DefKind::Class | DefKind::Namespace => {
                body.map_or(outer.end_byte(), |b| b.start_byte())
            }
            // For everything else the content is the contract.
            _ => outer.end_byte(),
        };
        let sig: String = self.src[outer.start_byte()..sig_end.max(outer.start_byte())]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let parent = self.scope;
        let sep = if kind == DefKind::Test { " > " } else { "." };
        let symbol = match parent {
            Some(p) => format!("{}{}{}", self.facts.defs[p as usize].symbol, sep, name),
            None => name.to_string(),
        };
        // Code before the body on its first line means the line belongs to the header.
        let runs_from = body.map_or(end + 1, |b| {
            let line = self.src[..b.start_byte()].rsplit('\n').next().unwrap_or("");
            b.start_position().row as u32 + 1 + u32::from(!line.trim().is_empty())
        });
        let body_text = &self.src[start_node.start_byte()..outer.end_byte()];
        self.facts.defs.push(Def {
            symbol,
            name: name.to_string(),
            kind,
            start,
            end,
            head_end: end,
            runs_from,
            sig: short_hash(&sig),
            body: short_hash(body_text),
            parent,
        });
        self.facts.defs.len() as u32 - 1
    }

    /// Directly inside a namespace, where declarations count like those of a module.
    pub fn in_namespace(&self) -> bool {
        self.scope.is_some_and(|s| self.facts.defs[s as usize].kind == DefKind::Namespace)
    }

    pub fn enter_fn(&mut self) {
        self.locals.push(Locals::default());
    }

    pub fn leave_fn(&mut self) {
        self.locals.pop();
    }

    pub fn in_fn(&self) -> bool {
        !self.locals.is_empty()
    }

    pub fn bind(&mut self, name: &str, ty: Option<&str>) {
        if let Some(l) = self.locals.last_mut() {
            l.names.insert(name.to_string());
            if let Some(t) = ty {
                l.types.insert(name.to_string(), t.to_string());
            }
        }
    }

    pub fn bind_field(&mut self, field: &str, ty: &str) {
        if let Some(c) = self.class {
            self.fields.entry((c, field.to_string())).or_insert_with(|| ty.to_string());
        }
    }

    pub fn is_local(&self, name: &str) -> bool {
        self.locals.iter().any(|l| l.names.contains(name))
    }

    fn local_type(&self, name: &str) -> Option<&str> {
        self.locals.iter().rev().find_map(|l| l.types.get(name)).map(|s| s.as_str())
    }

    pub fn push_ref(&mut self, kind: RefKind, name: &str, recv: Recv, at: Node) {
        self.facts.refs.push(Ref {
            kind,
            name: name.to_string(),
            recv,
            line: at.start_position().row as u32 + 1,
            scope: self.scope,
        });
    }

    /// `name(…)`
    pub fn call_name(&mut self, name: &str, at: Node) {
        if self.is_local(name) {
            // A parameter or local variable is being called: the target is a run-time value.
            self.push_ref(RefKind::Dynamic, &format!("{name}(…)"), Recv::Unknown, at);
        } else {
            self.push_ref(RefKind::Call, name, Recv::None, at);
        }
    }

    /// `object.name(…)` where `object` is a plain identifier.
    pub fn call_on_name(&mut self, object: &str, name: &str, at: Node) {
        let recv = match self.local_type(object) {
            Some(t) => Recv::Typed(t.to_string()),
            None if self.is_local(object) => Recv::Unknown,
            None => Recv::Name(object.to_string()),
        };
        self.push_ref(RefKind::Call, name, recv, at);
    }

    /// `self.field.name(…)`
    pub fn call_on_field(&mut self, field: &str, name: &str, at: Node) {
        self.push_ref(RefKind::Call, name, Recv::Unknown, at);
        if let Some(c) = self.class {
            let i = self.facts.refs.len() - 1;
            self.pending_fields.push((i, c, field.to_string()));
        }
    }

    pub fn mention(&mut self, n: Node) {
        let name = self.text(n);
        if !self.is_local(name) {
            let line = n.start_position().row as u32 + 1;
            self.mentions.insert((self.scope, name.to_string(), line));
        }
    }

    pub fn import(&mut self, local: &str, module: &str, name: &str, at: Node, re: Option<&str>) {
        self.facts.imports.push(Import {
            local: local.to_string(),
            module: module.to_string(),
            name: name.to_string(),
            line: at.start_position().row as u32 + 1,
            reexport: re.map(str::to_string),
        });
    }

    /// Collects `@invariant` lines from a comment or docstring node.
    pub fn scan_invariants(&mut self, n: Node) {
        let text = self.text(n);
        if !text.contains("@invariant") {
            return;
        }
        let first = n.start_position().row as u32 + 1;
        for (i, line) in text.lines().enumerate() {
            if let Some(c) = INVARIANT.captures(line) {
                let text = c[2].trim_end_matches("\"\"\"").trim_end_matches("'''").trim();
                self.facts.invariants.push(Invariant {
                    id: c[1].to_string(),
                    text: text.to_string(),
                    line: first + i as u32,
                    def: None,
                });
            }
        }
    }

    pub fn finish(mut self) -> FileFacts {
        for (i, class, field) in std::mem::take(&mut self.pending_fields) {
            if let Some(t) = self.fields.get(&(class, field)) {
                self.facts.refs[i].recv = Recv::Typed(t.clone());
            }
        }

        // A mention only matters if it names something this module defines or imports.
        let mut known: BTreeSet<&str> =
            self.facts.imports.iter().map(|i| i.local.as_str()).filter(|l| !l.is_empty()).collect();
        known.extend(
            self.facts
                .defs
                .iter()
                .filter(|d| self.facts.is_module_level(d) && d.kind != DefKind::Test)
                .map(|d| d.name.as_str()),
        );
        let mut seen: BTreeSet<(Option<u32>, &str)> = BTreeSet::new();
        let mut uses = Vec::new();
        for (scope, name, line) in &self.mentions {
            if known.contains(name.as_str()) && seen.insert((*scope, name)) {
                uses.push(Ref {
                    kind: RefKind::Use,
                    name: name.clone(),
                    recv: Recv::None,
                    line: *line,
                    scope: *scope,
                });
            }
        }
        self.facts.refs.extend(uses);
        self.facts.refs.sort();
        self.facts.refs.dedup();

        // Class heads end where the first member starts.
        let heads: Vec<(usize, u32)> =
            self.facts.defs.iter().filter_map(|d| Some((d.parent? as usize, d.start))).collect();
        for (parent, start) in heads {
            let p = &mut self.facts.defs[parent];
            p.head_end = p.head_end.min(start.saturating_sub(1)).max(p.start);
        }

        for inv in &mut self.facts.invariants {
            inv.def = self
                .facts
                .defs
                .iter()
                .enumerate()
                .filter(|(_, d)| d.start <= inv.line && inv.line <= d.end)
                .min_by_key(|(i, d)| (d.end - d.start, *i))
                .map(|(i, _)| i as u32);
        }
        self.facts
    }
}

/// Last line that holds text of `n`; some grammars include the trailing newline.
fn last_line(n: Node) -> u32 {
    let p = n.end_position();
    let row = if p.column == 0 && p.row > n.start_position().row { p.row - 1 } else { p.row };
    row as u32 + 1
}

/// Walks back over comments that sit directly above `n`.
fn attach_comments(n: Node) -> Node {
    let mut first = n;
    while let Some(prev) = first.prev_sibling() {
        let adjacent = prev.end_position().row + 1 == first.start_position().row;
        // A trailing comment on the previous statement's line is not ours.
        let own_line = prev.prev_sibling().is_none_or(|p| p.end_position().row < prev.start_position().row);
        if prev.kind() == "comment" && adjacent && own_line {
            first = prev;
        } else {
            break;
        }
    }
    first
}

fn short_hash(s: &str) -> String {
    blake3::hash(s.as_bytes()).to_hex()[..32].to_string()
}
