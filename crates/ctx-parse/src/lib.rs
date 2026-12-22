//! Turns one source file into language-neutral [`FileFacts`]. No cross-file knowledge
//! lives here; linking facts into a graph is the job of `ctx-core`.

mod python;
mod typescript;
mod walk;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use tree_sitter_language::LanguageFn;

/// Bump whenever extraction changes, so that existing indexes are rebuilt.
pub const FACTS_VERSION: u32 = 2;

unsafe extern "C" {
    fn tree_sitter_python() -> *const ();
    fn tree_sitter_typescript() -> *const ();
    fn tree_sitter_tsx() -> *const ();
}

const PYTHON: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_python) };
const TYPESCRIPT: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_typescript) };
const TSX: LanguageFn = unsafe { LanguageFn::from_raw(tree_sitter_tsx) };

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Lang {
    Python,
    TypeScript,
    /// Also used for plain JavaScript, of which TSX is a practical superset.
    Tsx,
}

impl Lang {
    pub fn from_path(path: &str) -> Option<Lang> {
        let ext = path.rsplit_once('.')?.1;
        match ext {
            "py" | "pyi" => Some(Lang::Python),
            "ts" | "mts" | "cts" => Some(Lang::TypeScript),
            "tsx" | "js" | "jsx" | "mjs" | "cjs" => Some(Lang::Tsx),
            _ => None,
        }
    }

    pub fn is_ts(self) -> bool {
        self != Lang::Python
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DefKind {
    Function,
    Method,
    Class,
    Interface,
    Type,
    Enum,
    Var,
    /// `namespace A { … }`: only holds other definitions.
    Namespace,
    /// A `test("title", …)` / `it("title", …)` call.
    Test,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Def {
    /// Qualified inside the file, e.g. `Client.send`.
    pub symbol: String,
    /// Last component, e.g. `send`.
    pub name: String,
    pub kind: DefKind,
    /// 1-based inclusive lines, including decorators and directly attached comments.
    pub start: u32,
    pub end: u32,
    /// Last line of the part worth showing when members are shown separately.
    pub head_end: u32,
    /// First line that only runs when the definition is used, not when the file is loaded.
    pub runs_from: u32,
    /// Hash over the whitespace-normalised signature.
    pub sig: String,
    /// Hash over the full text of the definition.
    pub body: String,
    pub parent: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Import {
    /// Name bound in this file. Empty for side-effect imports and `export … from`.
    pub local: String,
    /// Module specifier as written (`./x`, `..pkg.mod`, `pkg.mod`).
    pub module: String,
    /// Imported name: a symbol, `default`, or `*` for the module itself.
    pub name: String,
    pub line: u32,
    /// Name under which this file exports it again (`*` for `export * from`).
    pub reexport: Option<String>,
}

/// What stands before the dot in `x.name()`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Recv {
    /// A bare name: `name()`.
    None,
    /// `self` / `this` / `cls`.
    This,
    Super,
    /// An identifier that is not a typed local: a module, a class or an unknown value.
    Name(String),
    /// A value whose class name is syntactically evident.
    Typed(String),
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RefKind {
    Call,
    /// Mentioned without being called: callback, constant, type.
    Use,
    Inherit,
    /// Target is computed at run time; `name` describes the site.
    Dynamic,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Ref {
    pub kind: RefKind,
    pub name: String,
    pub recv: Recv,
    pub line: u32,
    /// Index into `defs` of the enclosing definition; `None` means module level.
    pub scope: Option<u32>,
}

/// `@invariant ID: text` found in a comment or docstring.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Invariant {
    pub id: String,
    pub text: String,
    pub line: u32,
    /// Definition the invariant is attached to; `None` means the whole module.
    pub def: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FileFacts {
    pub lines: u32,
    pub defs: Vec<Def>,
    pub imports: Vec<Import>,
    pub refs: Vec<Ref>,
    pub invariants: Vec<Invariant>,
    /// Local name behind `export default`.
    pub default_export: Option<String>,
    /// The parser hit syntax errors; facts may be incomplete.
    pub has_errors: bool,
}

impl FileFacts {
    /// Visible as a plain name in the whole file: at the top level, or inside namespaces only.
    pub fn is_module_level(&self, d: &Def) -> bool {
        d.parent.is_none_or(|p| {
            let p = &self.defs[p as usize];
            p.kind == DefKind::Namespace && self.is_module_level(p)
        })
    }
}

pub fn count_lines(src: &str) -> u32 {
    src.lines().count() as u32
}

pub fn parse(lang: Lang, src: &str) -> Result<FileFacts> {
    let grammar = match lang {
        Lang::Python => PYTHON,
        Lang::TypeScript => TYPESCRIPT,
        Lang::Tsx => TSX,
    };
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&grammar.into())?;
    let tree = parser.parse(src, None).context("tree-sitter returned no tree")?;
    let root = tree.root_node();
    let mut w = walk::Walker::new(src);
    match lang {
        Lang::Python => python::extract(&mut w, root),
        _ => typescript::extract(&mut w, root),
    }
    let mut facts = w.finish();
    facts.has_errors = root.has_error();
    Ok(facts)
}
