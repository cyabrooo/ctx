//! Everything ctx learns from Git, via the `git` executable. No network operations.

use anyhow::{Context, Result, bail};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug)]
pub struct Repo {
    pub root: PathBuf,
    /// `.git/ctx` (or the per-worktree equivalent).
    pub state_dir: PathBuf,
    pub repo_id: String,
}

impl Repo {
    pub fn open(at: &Path) -> Result<Repo> {
        let root = run(at, &["rev-parse", "--show-toplevel"]).context("ctx needs a Git repository")?;
        let root = PathBuf::from(root.trim_end());
        let git_dir = run(&root, &["rev-parse", "--absolute-git-dir"])?;
        let roots =
            run(&root, &["rev-list", "--max-parents=0", "HEAD"]).context("ctx needs at least one commit")?;
        // Several roots exist after merging unrelated histories; the smallest is stable.
        let repo_id = roots.lines().min().context("no root commit")?.to_string();
        Ok(Repo { root, state_dir: PathBuf::from(git_dir.trim_end()).join("ctx"), repo_id })
    }

    pub fn git(&self, args: &[&str]) -> Result<String> {
        run(&self.root, args)
    }

    pub fn head(&self) -> Result<String> {
        Ok(self.git(&["rev-parse", "HEAD"])?.trim_end().to_string())
    }

    /// Resolves a revision to a full commit hash.
    pub fn commit(&self, rev: &str) -> Result<String> {
        if rev.starts_with('-') {
            bail!("invalid revision {rev:?}");
        }
        let spec = format!("{rev}^{{commit}}");
        let out = self
            .git(&["rev-parse", "--verify", "--quiet", &spec])
            .with_context(|| format!("unknown revision {rev:?}"))?;
        Ok(out.trim_end().to_string())
    }

    /// Tracked files, without symlinks and submodules.
    pub fn tracked(&self) -> Result<BTreeSet<String>> {
        let out = self.git(&["ls-files", "-z", "-s"])?;
        Ok(out
            .split('\0')
            .filter_map(|e| {
                let (meta, path) = e.split_once('\t')?;
                meta.starts_with("100").then(|| path.to_string())
            })
            .collect())
    }

    /// Paths that differ from HEAD in the work tree or index, including untracked files.
    pub fn dirty(&self) -> Result<BTreeSet<String>> {
        let out = self.git(&["status", "--porcelain=v1", "-z", "--untracked-files=all", "--no-renames"])?;
        Ok(out.split('\0').filter(|e| e.len() > 3).map(|e| e[3..].to_string()).collect())
    }

    /// Paths that differ between two commits.
    pub fn changed_between(&self, a: &str, b: &str) -> Result<BTreeSet<String>> {
        let out = self.git(&[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            a,
            b,
            "--",
        ])?;
        Ok(split(&out))
    }

    /// Paths that differ between a commit and the work tree, including untracked files.
    pub fn changed_since(&self, commit: &str) -> Result<BTreeSet<String>> {
        let out = self.git(&[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            commit,
            "--",
        ])?;
        let mut set = split(&out);
        set.extend(split(&self.git(&["ls-files", "-z", "--others", "--exclude-standard"])?));
        Ok(set)
    }

    /// Changed line ranges per side: `(old_start, old_len, new_start, new_len)`.
    pub fn hunks(&self, commit: &str, path: &str) -> Result<Vec<(u32, u32, u32, u32)>> {
        let out = self.git(&[
            "diff",
            "-U0",
            "--no-color",
            "--no-renames",
            "--no-ext-diff",
            "--no-textconv",
            commit,
            "--",
            &literal(path),
        ])?;
        let part = |s: &str| -> Option<(u32, u32)> {
            let s = &s[1..];
            Some(match s.split_once(',') {
                Some((a, b)) => (a.parse().ok()?, b.parse().ok()?),
                None => (s.parse().ok()?, 1),
            })
        };
        Ok(out
            .lines()
            .filter(|l| l.starts_with("@@ "))
            .filter_map(|l| {
                let mut w = l.split(' ').skip(1);
                let (a, b) = part(w.next()?)?;
                let (c, d) = part(w.next()?)?;
                Some((a, b, c, d))
            })
            .collect())
    }

    /// File content at a commit; `None` if it did not exist there.
    pub fn show(&self, commit: &str, path: &str) -> Option<String> {
        self.git(&["show", "--no-textconv", &format!("{commit}:{path}")]).ok()
    }

    /// Commits that last touched the given lines at HEAD (uncommitted lines are skipped).
    pub fn blame(&self, path: &str, start: u32, end: u32) -> BTreeSet<String> {
        let range = format!("-L{start},{end}");
        let args = ["blame", "--porcelain", &range, "HEAD", "--", path];
        let Ok(out) = self.git(&args) else { return BTreeSet::new() };
        out.lines()
            .filter_map(|l| {
                let first = l.split(' ').next()?;
                let hex = first.len() == 40 && first.bytes().all(|b| b.is_ascii_hexdigit());
                hex.then(|| first.to_string())
            })
            .collect()
    }

    /// Files touched by one commit.
    pub fn files_of(&self, commit: &str) -> BTreeSet<String> {
        self.git(&[
            "diff-tree",
            "--root",
            "--no-commit-id",
            "--name-only",
            "-r",
            "-z",
            "--no-renames",
            commit,
        ])
        .map(|o| split(&o))
        .unwrap_or_default()
    }

    /// For each path its distance from HEAD, counted in commits, over the last `n` commits.
    pub fn recency(&self, n: usize) -> Vec<BTreeSet<String>> {
        let n = format!("-n{n}");
        let args =
            ["log", &n, "--format=%x01", "--name-only", "-z", "--no-renames", "--no-show-signature", "HEAD"];
        let Ok(out) = self.git(&args) else { return Vec::new() };
        out.split('\u{1}')
            .skip(1)
            .map(|c| c.split(['\0', '\n']).filter(|p| !p.is_empty()).map(str::to_string).collect())
            .collect()
    }
}

/// Protects against pathspec magic in file names.
fn literal(path: &str) -> String {
    format!(":(literal){path}")
}

fn split(out: &str) -> BTreeSet<String> {
    out.split('\0').filter(|p| !p.is_empty()).map(str::to_string).collect()
}

fn run(dir: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        // A repository must not be able to start programs through its own config.
        .args(["-c", "core.fsmonitor=false", "-c", "core.quotePath=false", "-c", "diff.external="])
        .args(args)
        .current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("LC_ALL", "C")
        .output()
        .context("cannot run git")?;
    if !out.status.success() {
        bail!("git {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}
