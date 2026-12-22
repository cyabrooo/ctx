//! The bundle artefact: a JSON sidecar as the source of truth and an XML view of it.

use crate::git::Repo;
use crate::graph::{Conf, conf_str};
use crate::index;
use crate::tokens;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;

pub const VERSION: u32 = 2;
pub const XML: &str = ".ctx/current.xml";
pub const JSON: &str = ".ctx/current.json";
/// Fingerprint of a path that does not exist.
pub const ABSENT: &str = "-";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Waiting for the mandatory expansion step of `--expand auto`.
    Draft,
    Final,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SeedRef {
    pub path: String,
    pub line: u32,
    pub symbol: String,
    pub why: String,
    pub conf: Conf,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    pub path: String,
    /// 1-based inclusive. `0-0` announces a file that does not exist yet.
    pub start: u32,
    pub end: u32,
    pub why: String,
    pub conf: Conf,
    /// Hash of the lines at build time.
    pub fp: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Inv {
    pub id: String,
    pub path: String,
    pub symbol: String,
    /// `sha1:` over the text of the definition the invariant is attached to.
    pub fp: String,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Doubt {
    pub why: String,
    pub conf: Conf,
}

/// A test file the gate runs. The reason is recorded so that everybody can check it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Required {
    pub path: String,
    /// `failing test`, or the seed and the signals that link the file to it.
    pub why: String,
    /// The cases that were linked. They must still exist in the end.
    pub symbols: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Expansion {
    pub reason: String,
    pub paths: Vec<String>,
    pub symbols: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bundle {
    pub version: u32,
    pub commit: String,
    pub state: State,
    pub budget: u32,
    pub used: u32,
    pub hash: String,
    pub seeds: Vec<SeedRef>,
    pub blocks: Vec<Block>,
    pub tests: Vec<Block>,
    /// Sorted by path.
    pub required: Vec<Required>,
    pub invariants: Vec<Inv>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub memory: Vec<Inv>,
    pub uncertainty: Vec<Doubt>,
    /// Files that already differed from the commit when the bundle was built.
    pub dirty: BTreeMap<String, String>,
    pub expansions: Vec<Expansion>,
}

/// Line access to the work tree with a cache.
pub struct Source {
    root: PathBuf,
    cache: RefCell<HashMap<String, std::rc::Rc<Vec<String>>>>,
}

impl Source {
    pub fn new(repo: &Repo) -> Source {
        Source { root: repo.root.clone(), cache: RefCell::default() }
    }

    pub fn lines(&self, path: &str) -> std::rc::Rc<Vec<String>> {
        if let Some(l) = self.cache.borrow().get(path) {
            return l.clone();
        }
        let bytes = std::fs::read(self.root.join(path)).unwrap_or_default();
        let lines: Vec<String> = String::from_utf8_lossy(&bytes).lines().map(str::to_string).collect();
        let rc = std::rc::Rc::new(lines);
        self.cache.borrow_mut().insert(path.to_string(), rc.clone());
        rc
    }

    pub fn text(&self, path: &str, start: u32, end: u32) -> String {
        let l = self.lines(path);
        let end = (end as usize).min(l.len());
        let start = (start.max(1) as usize - 1).min(end);
        l[start..end].join("\n")
    }

    pub fn fp(&self, path: &str, start: u32, end: u32) -> String {
        index::hash(self.text(path, start, end).as_bytes())
    }
}

impl Block {
    pub fn is_planned(&self) -> bool {
        self.start == 0
    }

    /// One element. With `src` the code is included, otherwise the element only refers to it.
    pub fn render(&self, src: Option<&Source>) -> String {
        let mut s = format!(
            "  <block path=\"{}\" lines=\"{}-{}\" why=\"{}\" conf=\"{}\"",
            attr(&self.path),
            self.start,
            self.end,
            attr(&self.why),
            conf_str(self.conf)
        );
        match src {
            Some(src) if !self.is_planned() => {
                let text = src.text(&self.path, self.start, self.end);
                if index::hash(text.as_bytes()) != self.fp {
                    s += " changed=\"since build\"";
                }
                let _ = write!(s, "><![CDATA[\n{}\n]]></block>\n", text.replace("]]>", "]]]]><![CDATA[>"));
            }
            _ => s += "/>\n",
        }
        s
    }
}

pub fn render_inv(tag: &str, i: &Inv) -> String {
    let at = format!("{}#{}", i.path, i.symbol);
    format!(
        "  <{tag} id=\"{}\" fp=\"{}\" at=\"{}\">{}</{tag}>\n",
        attr(&i.id),
        attr(&i.fp),
        attr(&at),
        text(&i.text)
    )
}

pub fn render_doubt(d: &Doubt) -> String {
    format!("  <item why=\"{}\" conf=\"{}\"/>\n", attr(&d.why), conf_str(d.conf))
}

pub fn render_required(r: &Required) -> String {
    format!("  <test why=\"{}\">{}</test>\n", attr(&r.why), text(&r.path))
}

pub fn render_seed(s: &SeedRef) -> String {
    format!(
        "  <seed why=\"{}\" conf=\"{}\">{}:{}</seed>\n",
        attr(&s.why),
        conf_str(s.conf),
        text(&s.path),
        s.line
    )
}

impl Bundle {
    /// The XML document: references only, or with code when `src` is given.
    pub fn render(&self, src: Option<&Source>) -> String {
        let mut s = format!(
            "<ctx version=\"{}\" commit=\"{}\" budget=\"{}\" used=\"{}\" hash=\"{}\"{}>\n",
            self.version,
            self.commit,
            self.budget,
            self.used,
            self.hash,
            if self.state == State::Draft { " state=\"draft\"" } else { "" }
        );
        let mut section = |tag: &str, body: String| {
            if !body.is_empty() {
                let _ = write!(s, "<{tag}>\n{body}</{tag}>\n");
            }
        };
        section("seeds", self.seeds.iter().map(render_seed).collect());
        section("blocks", self.blocks.iter().map(|b| b.render(src)).collect());
        section("tests", self.tests.iter().map(|b| b.render(src)).collect());
        section("required", self.required.iter().map(render_required).collect());
        section("invariants", self.invariants.iter().map(|i| render_inv("inv", i)).collect());
        section("memory", self.memory.iter().map(|i| render_inv("note", i)).collect());
        section("uncertainty", self.uncertainty.iter().map(render_doubt).collect());
        s += "</ctx>\n";
        s
    }

    pub fn all_blocks(&self) -> impl Iterator<Item = &Block> {
        self.blocks.iter().chain(&self.tests)
    }

    pub fn has_path(&self, path: &str) -> bool {
        self.all_blocks().any(|b| b.path == path)
    }

    /// Sets `used` and `hash`. Fails if the full rendering does not fit the budget.
    pub fn seal(&mut self, src: &Source) -> Result<()> {
        self.hash = format!("blake3:{}", "0".repeat(64));
        // `used` is part of the text it measures; the budget is an upper bound for its width.
        self.used = self.budget;
        self.used = tokens::estimate(self.render(Some(src)).len());
        if self.used > self.budget {
            bail!("internal error: bundle of {} tokens exceeds budget {}", self.used, self.budget);
        }
        self.hash = self.digest()?;
        Ok(())
    }

    fn digest(&self) -> Result<String> {
        let blank = Bundle { hash: String::new(), ..self.clone() };
        Ok(format!("blake3:{}", blake3::hash(&serde_json::to_vec(&blank)?).to_hex()))
    }

    pub fn write(&self, repo: &Repo) -> Result<()> {
        let dir = repo.root.join(".ctx");
        std::fs::create_dir_all(&dir)?;
        write_atomic(&repo.root.join(JSON), &(serde_json::to_string_pretty(self)? + "\n"))?;
        write_atomic(&repo.root.join(XML), &self.render(None))
    }

    /// Reads the current bundle; `None` if there is none. Rejects tampered files.
    pub fn load(repo: &Repo) -> Result<Option<Bundle>> {
        let json = match std::fs::read_to_string(repo.root.join(JSON)) {
            Ok(j) => j,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e).context(JSON),
        };
        let b: Bundle = serde_json::from_str(&json).with_context(|| format!("{JSON} is not a bundle"))?;
        if b.version != VERSION {
            bail!("bundle version {} is not supported, expected {VERSION}", b.version);
        }
        if b.digest()? != b.hash {
            bail!("{JSON} was modified: hash mismatch");
        }
        let xml = std::fs::read_to_string(repo.root.join(XML)).unwrap_or_default();
        // Git may have converted line endings on checkout.
        if xml.replace("\r\n", "\n") != b.render(None) {
            bail!("{XML} does not match {JSON}");
        }
        Ok(Some(b))
    }
}

/// Readers never see a half-written file.
pub fn write_atomic(path: &std::path::Path, content: &str) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, content).with_context(|| format!("cannot write {}", tmp.display()))?;
    std::fs::rename(&tmp, path).with_context(|| format!("cannot write {}", path.display()))
}

fn text(s: &str) -> String {
    s.chars()
        .filter(|c| *c == '\t' || *c >= ' ')
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn attr(s: &str) -> String {
    text(s).replace('"', "&quot;")
}
