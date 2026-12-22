//! SQLite cache under `.git/ctx/index.db`. It can be deleted at any time.

use crate::graph::{Edge, EdgeKind, File, Graph, Invariant, Node, NodeKind};
use anyhow::{Context, Result};
use ctx_parse::FileFacts;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

const SCHEMA_VERSION: u32 = 1;

const SCHEMA: &str = "
CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL) WITHOUT ROWID;
CREATE TABLE files (
  id INTEGER PRIMARY KEY, path TEXT NOT NULL UNIQUE, hash TEXT NOT NULL,
  lines INTEGER NOT NULL, facts BLOB, package TEXT
);
CREATE TABLE nodes (
  idx INTEGER PRIMARY KEY, id TEXT NOT NULL, path TEXT NOT NULL, symbol TEXT NOT NULL,
  kind INTEGER NOT NULL, start INTEGER NOT NULL, end INTEGER NOT NULL, head_end INTEGER NOT NULL,
  sig TEXT NOT NULL, body TEXT NOT NULL, parent INTEGER
);
CREATE TABLE edges (
  src INTEGER NOT NULL, dst INTEGER, kind INTEGER NOT NULL, conf INTEGER NOT NULL,
  line INTEGER NOT NULL, note TEXT NOT NULL
);
CREATE TABLE invariants (id TEXT NOT NULL, text TEXT NOT NULL, node INTEGER NOT NULL);
CREATE TABLE coverage (
  test TEXT NOT NULL, path TEXT NOT NULL, hash TEXT NOT NULL, lines TEXT NOT NULL,
  PRIMARY KEY (test, path)
) WITHOUT ROWID;
";

/// One indexed file. `facts` is `None` for languages without a grammar.
#[derive(Clone, Debug)]
pub struct Entry {
    pub hash: String,
    pub lines: u32,
    pub facts: Option<FileFacts>,
    /// `name` of a package.json.
    pub package: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Coverage {
    pub test: String,
    pub path: String,
    /// Content hash at import time; coverage of changed files is ignored.
    pub hash: String,
    pub lines: Vec<u32>,
}

pub struct Store {
    db: Connection,
}

impl Store {
    pub fn open(dir: &Path, repo_id: &str) -> Result<Store> {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
        let file = dir.join("index.db");
        let db = Connection::open(&file)?;
        db.busy_timeout(Duration::from_secs(60))?;
        db.pragma_update(None, "journal_mode", "WAL")?;
        db.pragma_update(None, "synchronous", "NORMAL")?;
        let mut store = Store { db };
        let want = format!("{SCHEMA_VERSION}/{}/{repo_id}", ctx_parse::FACTS_VERSION);
        let tx = store.db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let have: Option<String> = tx
            .query_row("SELECT value FROM meta WHERE key='version'", [], |r| r.get(0))
            .optional()
            .unwrap_or(None);
        if have.as_deref() != Some(&want) {
            for t in ["meta", "files", "nodes", "edges", "invariants", "coverage"] {
                tx.execute_batch(&format!("DROP TABLE IF EXISTS {t}"))?;
            }
            tx.execute_batch(SCHEMA)?;
            tx.execute("INSERT INTO meta VALUES ('version', ?1)", [want])?;
        }
        tx.commit()?;
        Ok(store)
    }

    pub fn meta(&self, key: &str) -> Result<Option<String>> {
        Ok(self.db.query_row("SELECT value FROM meta WHERE key=?1", [key], |r| r.get(0)).optional()?)
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<()> {
        self.db.execute("INSERT OR REPLACE INTO meta VALUES (?1, ?2)", [key, value])?;
        Ok(())
    }

    pub fn hashes(&self) -> Result<BTreeMap<String, String>> {
        let mut q = self.db.prepare("SELECT path, hash FROM files")?;
        let rows = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn entries(&self) -> Result<BTreeMap<String, Entry>> {
        let mut q = self.db.prepare("SELECT path, hash, lines, facts, package FROM files")?;
        let mut rows = q.query([])?;
        let mut map = BTreeMap::new();
        while let Some(r) = rows.next()? {
            let blob: Option<Vec<u8>> = r.get(3)?;
            let facts = blob.map(|b| postcard::from_bytes(&b)).transpose().context("corrupt index")?;
            map.insert(r.get(0)?, Entry { hash: r.get(1)?, lines: r.get(2)?, facts, package: r.get(4)? });
        }
        Ok(map)
    }

    pub fn update_files(&mut self, changed: &BTreeMap<String, Entry>, removed: &[String]) -> Result<()> {
        let tx = self.db.transaction()?;
        {
            let mut del = tx.prepare("DELETE FROM files WHERE path=?1")?;
            for p in removed {
                del.execute([p])?;
            }
            let mut ins = tx.prepare(
                "INSERT OR REPLACE INTO files (path, hash, lines, facts, package) VALUES (?1,?2,?3,?4,?5)",
            )?;
            for (p, e) in changed {
                let blob = e.facts.as_ref().map(postcard::to_stdvec).transpose()?;
                ins.execute(params![p, e.hash, e.lines, blob, e.package])?;
            }
            // Mark the graph as outdated until `write_graph` succeeds.
            tx.execute("DELETE FROM meta WHERE key='graph'", [])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn coverage(&self) -> Result<Vec<Coverage>> {
        let mut q = self.db.prepare("SELECT test, path, hash, lines FROM coverage ORDER BY test, path")?;
        let rows = q.query_map([], |r| {
            let lines: String = r.get(3)?;
            Ok(Coverage {
                test: r.get(0)?,
                path: r.get(1)?,
                hash: r.get(2)?,
                lines: serde_json::from_str(&lines).unwrap_or_default(),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_coverage(&mut self, items: &[Coverage]) -> Result<()> {
        let tx = self.db.transaction()?;
        for c in items {
            tx.execute(
                "INSERT OR REPLACE INTO coverage VALUES (?1,?2,?3,?4)",
                params![c.test, c.path, c.hash, serde_json::to_string(&c.lines)?],
            )?;
        }
        tx.execute("DELETE FROM meta WHERE key='graph'", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn write_graph(&mut self, g: &Graph) -> Result<()> {
        let tx = self.db.transaction()?;
        tx.execute_batch("DELETE FROM nodes; DELETE FROM edges; DELETE FROM invariants;")?;
        {
            let mut q = tx.prepare("INSERT INTO nodes VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)")?;
            for (i, n) in g.nodes.iter().enumerate() {
                let kind = n.kind as u32;
                q.execute(params![
                    i as u32,
                    n.id,
                    g.files[n.file as usize].path,
                    n.symbol,
                    kind,
                    n.start,
                    n.end,
                    n.head_end,
                    n.sig,
                    n.body,
                    n.parent
                ])?;
            }
            let mut q = tx.prepare("INSERT INTO edges VALUES (?1,?2,?3,?4,?5,?6)")?;
            for e in &g.edges {
                let kind = e.kind as u32;
                q.execute(params![e.src, e.dst, kind, e.conf, e.line, e.note])?;
            }
            let mut q = tx.prepare("INSERT INTO invariants VALUES (?1,?2,?3)")?;
            for i in &g.invariants {
                q.execute(params![i.id, i.text, i.node])?;
            }
        }
        tx.execute("INSERT OR REPLACE INTO meta VALUES ('graph', '1')", [])?;
        tx.commit()?;
        Ok(())
    }

    pub fn load_graph(&self) -> Result<Graph> {
        let mut q = self.db.prepare("SELECT path, hash, lines FROM files ORDER BY path")?;
        let files: Vec<File> = q
            .query_map([], |r| {
                let path: String = r.get(0)?;
                let is_test = crate::graph::is_test_path(&path);
                Ok(File { path, hash: r.get(1)?, lines: r.get(2)?, is_test })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let index: std::collections::HashMap<&str, u32> =
            files.iter().enumerate().map(|(i, f)| (f.path.as_str(), i as u32)).collect();

        let mut q = self.db.prepare("SELECT * FROM nodes ORDER BY idx")?;
        let mut rows = q.query([])?;
        let mut nodes = Vec::new();
        while let Some(r) = rows.next()? {
            let path = r.get_ref(2)?.as_str()?;
            nodes.push(Node {
                id: r.get(1)?,
                file: *index.get(path).context("corrupt index: node without file")?,
                symbol: r.get(3)?,
                kind: *NodeKind::ALL.get(r.get::<_, u32>(4)? as usize).context("corrupt index: node kind")?,
                start: r.get(5)?,
                end: r.get(6)?,
                head_end: r.get(7)?,
                sig: r.get(8)?,
                body: r.get(9)?,
                parent: r.get(10)?,
            });
        }

        let mut q = self.db.prepare("SELECT * FROM edges ORDER BY rowid")?;
        let mut rows = q.query([])?;
        let mut edges = Vec::new();
        while let Some(r) = rows.next()? {
            edges.push(Edge {
                src: r.get(0)?,
                dst: r.get(1)?,
                kind: *EdgeKind::ALL.get(r.get::<_, u32>(2)? as usize).context("corrupt index: edge kind")?,
                conf: r.get(3)?,
                line: r.get(4)?,
                note: r.get(5)?,
            });
        }
        let mut q = self.db.prepare("SELECT id, text, node FROM invariants ORDER BY rowid")?;
        let invariants = q
            .query_map([], |r| Ok(Invariant { id: r.get(0)?, text: r.get(1)?, node: r.get(2)? }))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Graph::new(files, nodes, edges, invariants))
    }
}
