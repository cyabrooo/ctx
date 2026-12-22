//! Hooks for Claude Code; the stop hook also fits Codex. JSON on stdin, JSON on stdout.
//!
//! A hook must never break a session: without an active bundle it does nothing, and errors
//! end with exit code 1, which agents report but do not treat as a block.

use anyhow::Result;
use clap::Subcommand;
use ctx_core::bundle::{Bundle, Source};
use ctx_core::git::Repo;
use ctx_core::{log, ops};
use ctx_verify::{Kind, Options};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

const MAX_REASON: usize = 8000;
/// Not every agent limits how often a stop hook may send it back to work, and each round
/// costs money. Without a change in between more rounds are pointless anyway.
const MAX_BLOCKS: usize = 8;
const MAX_SAME: usize = 3;

#[derive(Clone, Copy, Subcommand)]
pub enum Hook {
    /// Forget the bundle of an earlier session
    SessionStart,
    /// Point searches to the bundle, record reads outside of it
    PreToolUse,
    /// Refuse to finish while the gate is red
    Stop,
}

pub fn run(hook: Hook, input: &str) -> Result<Option<Value>> {
    let input: Value = serde_json::from_str(input)?;
    let cwd = PathBuf::from(input["cwd"].as_str().unwrap_or("."));
    let Ok(repo) = Repo::open(&cwd) else { return Ok(None) };
    match hook {
        Hook::SessionStart => {
            // After resume and compaction the same work goes on.
            if matches!(input["source"].as_str(), Some("startup" | "clear")) {
                ops::set_active(&repo, None)?;
            }
            Ok(None)
        }
        Hook::PreToolUse => pre_tool_use(&repo, &cwd, &input),
        Hook::Stop => stop(&repo, &input),
    }
}

fn active(repo: &Repo) -> Result<Option<Bundle>> {
    if ops::is_active(repo) { Bundle::load(repo) } else { Ok(None) }
}

fn pre_tool_use(repo: &Repo, cwd: &Path, input: &Value) -> Result<Option<Value>> {
    let Some(b) = active(repo)? else { return Ok(None) };
    if b.commit != repo.head()? {
        return Ok(None);
    }
    let (tool, args) = (input["tool_name"].as_str().unwrap_or_default(), &input["tool_input"]);
    let access = match tool {
        "Grep" | "Glob" => {
            let paths = args["path"].as_str().map(|p| vec![p.to_string()]).unwrap_or_default();
            let pattern = args["pattern"].as_str().unwrap_or_default();
            vec![Access {
                text: format!("{tool} {pattern}"),
                paths,
                search: Some(if tool == "Grep" { pattern.into() } else { String::new() }),
            }]
        }
        "Read" => {
            let path = args["file_path"].as_str().unwrap_or_default().to_string();
            vec![Access { text: String::new(), paths: vec![path], search: None }]
        }
        "Bash" => shell(args["command"].as_str().unwrap_or_default()),
        _ => return Ok(None),
    };

    let mut redirect = None;
    for a in access {
        let places: Vec<Place> = a.paths.iter().map(|p| place(repo, cwd, &b, p)).collect();
        if let Some(pattern) = a.search {
            // Without a path the search covers the work tree.
            let covered = !places.is_empty() && places.iter().all(|p| !matches!(p, Place::Foreign(_)));
            // Looking into one particular file is reading, not exploring.
            let files = places.iter().all(|p| matches!(p, Place::Foreign(f) if repo.root.join(f).is_file()));
            if !places.is_empty() && !covered && files {
                log::event(repo, "foreign", json!({"target": a.text}));
            } else if !covered {
                redirect = Some((a.text, pattern));
            }
        } else {
            for p in places {
                if let Place::Foreign(path) = p {
                    log::event(repo, "foreign", json!({"target": path}));
                }
            }
        }
    }
    let Some((text, pattern)) = redirect else { return Ok(None) };
    // The bundle may be wrong: whoever insists gets the search. And after the first change,
    // searching is checking, not exploring. The gate reports both.
    let hits = hits(repo, &b, &pattern);
    if hits.is_empty() || insisted(repo, &text) || !ctx_verify::changed_paths(repo, &b, &b.commit)?.is_empty()
    {
        log::event(repo, "foreign", json!({"target": text}));
        return Ok(None);
    }
    log::event(repo, "redirect", json!({"target": text}));
    Ok(Some(json!({"hookSpecificOutput": {
        "hookEventName": "PreToolUse",
        "permissionDecision": "deny",
        "permissionDecisionReason": answer(&hits),
    }})))
}

fn insisted(repo: &Repo, text: &str) -> bool {
    log::read(repo)
        .iter()
        .rev()
        .take_while(|e| e["event"] != "build")
        .any(|e| e["event"] == "redirect" && e["target"] == text)
}

/// Search results from the bundle, or nothing if it cannot answer: every alternative of the pattern
/// must be a name the bundle defines, or a phrase that occurs in it. A mere use of a name is no
/// answer, because the search is probably after its definition.
fn hits(repo: &Repo, b: &Bundle, pattern: &str) -> Vec<String> {
    let src = Source::new(repo);
    let lines: Vec<(String, u32, String)> = b
        .all_blocks()
        .filter(|x| !x.is_planned())
        .flat_map(|x| {
            let text = src.text(&x.path, x.start, x.end);
            let numbered = (x.start..).zip(text.split('\n'));
            numbered.map(|(n, l)| (x.path.clone(), n, l.to_string())).collect::<Vec<_>>()
        })
        .collect();
    let mut found = BTreeSet::new();
    for part in plain(pattern).split('|') {
        let part = part.trim_matches([' ', '(', ')', '^', '$', ':']);
        let name = DEFINING.iter().find_map(|d| part.strip_prefix(d)).unwrap_or(part).trim();
        let is_name = name.len() >= 3 && name.chars().all(|c| c.is_alphanumeric() || c == '_');
        let known = if is_name { lines.iter().any(|l| defines(&l.2, name)) } else { part.contains(' ') };
        let before = found.len();
        if known {
            found.extend((0..lines.len()).filter(|&i| lines[i].2.contains(part)));
        }
        if found.len() == before {
            return Vec::new();
        }
    }
    found.into_iter().map(|i| format!("{}:{}:{}", lines[i].0, lines[i].1, lines[i].2)).collect()
}

const DEFINING: [&str; 9] =
    ["def ", "class ", "function ", "const ", "let ", "var ", "interface ", "type ", "enum "];

fn defines(line: &str, name: &str) -> bool {
    line.match_indices(name).any(|(i, _)| {
        let (before, after) = (&line[..i], &line[i + name.len()..]);
        !after.starts_with(|c: char| c.is_alphanumeric() || c == '_')
            && (DEFINING.iter().any(|d| before.ends_with(d))
                || before.trim().is_empty() && after.trim_start().starts_with(['=', ':']))
    })
}

/// The pattern without anchors and classes such as `\b`; `\|` and `\(` keep their character.
fn plain(pattern: &str) -> String {
    let mut chars = pattern.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        match c {
            '\\' => out.extend(chars.next().filter(|c| !c.is_alphanumeric())),
            c => out.push(c),
        }
    }
    out
}

fn answer(hits: &[String]) -> String {
    const MAX: usize = 25;
    let mut s = String::from("Already in the context bundle:\n");
    for h in hits.iter().take(MAX) {
        s += &format!("{}\n", h.chars().take(200).collect::<String>());
    }
    if hits.len() > MAX {
        s += &format!("… {} more\n", hits.len() - MAX);
    }
    s += "If you need places outside the bundle, repeat this exact search: it will run and be recorded.";
    clip(s)
}

enum Place {
    Bundle,
    Outside,
    Foreign(String),
}

fn place(repo: &Repo, cwd: &Path, b: &Bundle, path: &str) -> Place {
    let full = normal(&cwd.join(path));
    let root = normal(&repo.root);
    // The agent may know the directory under another name, e.g. through a symlink.
    let full = match full.strip_prefix(&root) {
        Ok(_) => full,
        Err(_) => full.canonicalize().unwrap_or(full),
    };
    let root = if full.starts_with(&root) { root } else { root.canonicalize().unwrap_or(root) };
    let Ok(rel) = full.strip_prefix(&root) else { return Place::Outside };
    let rel = rel.to_string_lossy().replace('\\', "/");
    if b.has_path(&rel) || rel.starts_with(".ctx/") { Place::Bundle } else { Place::Foreign(rel) }
}

fn normal(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, PartialEq)]
struct Access {
    text: String,
    paths: Vec<String>,
    /// The pattern, if this is a search.
    search: Option<String>,
}

/// Finds searches and file reads in a command line. A heuristic, not a shell: what it does
/// not recognise passes, and the gate still sees every change.
fn shell(command: &str) -> Vec<Access> {
    let mut out = Vec::new();
    for (words, piped) in segments(command) {
        let mut w = words.iter().map(String::as_str).skip_while(|w| w.contains('=') || *w == "sudo");
        let Some(name) = w.next() else { continue };
        let mut rest: Vec<&str> = w.collect();
        let mut name = name.rsplit('/').next().unwrap_or(name);
        if name == "git" && rest.first() == Some(&"grep") {
            (name, rest) = ("git grep", rest[1..].to_vec());
        }
        let args: Vec<&str> = rest.iter().copied().filter(|a| !a.starts_with('-')).collect();
        let owned = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let first = |v: &[&str]| v.first().copied().unwrap_or_default().to_string();
        let text = words.join(" ");
        match name {
            // Behind a pipe these filter the output of another command.
            "grep" | "egrep" | "fgrep" | "rg" | "ag" | "ack" | "git grep" if !piped => {
                let paths = owned(args.get(1..).unwrap_or_default());
                out.push(Access { text, paths, search: Some(first(&args)) });
            }
            "fd" | "fdfind" => {
                let paths = owned(args.get(1..).unwrap_or_default());
                out.push(Access { text, paths, search: Some(first(&args)) });
            }
            "find" => {
                let end = rest.iter().position(|a| a.starts_with(['-', '(', '!'])).unwrap_or(rest.len());
                // File names are not in the bundle's text, so this always runs and is only recorded.
                out.push(Access { text, paths: owned(&rest[..end]), search: Some(String::new()) });
            }
            "cat" | "head" | "tail" | "less" | "more" | "nl" | "bat" => {
                let files = args.iter().copied().filter(|a| a.contains(['.', '/'])).collect::<Vec<_>>();
                out.push(Access { text: String::new(), paths: owned(&files), search: None });
            }
            "sed" | "awk" => {
                out.push(Access {
                    text: String::new(),
                    paths: owned(args.get(1..).unwrap_or_default()),
                    search: None,
                });
            }
            _ => {}
        }
    }
    out
}

/// Splits a command line into simple commands and says whether each one reads from a pipe.
fn segments(command: &str) -> Vec<(Vec<String>, bool)> {
    let command = without_heredocs(command);
    let mut out = Vec::new();
    let (mut words, mut word, mut in_word, mut piped) = (Vec::new(), String::new(), false, false);
    let mut quote = None;
    let mut chars = command.chars().peekable();
    while let Some(c) = chars.next() {
        match (quote, c) {
            (Some(q), _) if c == q => quote = None,
            (Some('"') | None, '\\') => word.extend(chars.next()),
            (Some(_), _) => word.push(c),
            (None, '\'' | '"') => (quote, in_word) = (Some(c), true),
            (None, _) if c.is_whitespace() && c != '\n' => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                }
                in_word = false;
            }
            (None, '>' | '<') => {
                // Redirections name no search target; drop the word that follows.
                if in_word && !word.chars().all(|c| c.is_ascii_digit()) {
                    words.push(std::mem::take(&mut word));
                }
                word.clear();
                in_word = false;
                while chars.peek().is_some_and(|c| matches!(c, '>' | '<' | '&' | ' ')) {
                    chars.next();
                }
                while chars.peek().is_some_and(|c| !c.is_whitespace() && !matches!(c, ';' | '|' | '&')) {
                    chars.next();
                }
            }
            (None, '|' | ';' | '&' | '\n' | '(' | ')') => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                }
                in_word = false;
                if !words.is_empty() {
                    out.push((std::mem::take(&mut words), piped));
                }
                piped = c == '|' && chars.peek() != Some(&'|');
                if chars.peek() == Some(&c) && matches!(c, '|' | '&') {
                    chars.next();
                }
            }
            (None, _) => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    if !words.is_empty() {
        out.push((words, piped));
    }
    out
}

fn without_heredocs(command: &str) -> String {
    let mut out = String::new();
    let mut end: Option<String> = None;
    for line in command.lines() {
        if let Some(e) = &end {
            if line.trim() == e {
                end = None;
            }
            continue;
        }
        out += line;
        out.push('\n');
        if let Some((_, rest)) = line.split_once("<<").filter(|(_, r)| !r.starts_with('<')) {
            let word = rest.trim_start_matches(['-', ' ']);
            let word: String =
                word.chars().take_while(|c| !c.is_whitespace() && !";|&)>".contains(*c)).collect();
            let word = word.replace(['\'', '"', '\\'], "");
            end = (!word.is_empty()).then_some(word);
        }
    }
    out
}

fn stop(repo: &Repo, input: &Value) -> Result<Option<Value>> {
    let Some(b) = active(repo)? else { return Ok(None) };
    if ctx_verify::already_verified(repo, &b)? || ctx_verify::changed_paths(repo, &b, &b.commit)?.is_empty() {
        return Ok(None);
    }
    let r = ctx_verify::verify(repo, &Options::default())?;
    if r.green {
        return Ok(None);
    }
    // An agent must not confirm invariants or invent a test command. It is told once, so
    // that it can explain itself, and then the decision is up to the user.
    let state = ctx_verify::state(repo, &b)?;
    let again = input["stop_hook_active"] == true;
    let blocks = if again { earlier_blocks(repo) } else { Vec::new() };
    let same = blocks.iter().take_while(|s| **s == state).count();
    let human = r.violations.iter().all(|v| matches!(v.kind, Kind::InvariantTouched | Kind::TestsMissing));
    if (human && again) || same >= MAX_SAME || blocks.len() >= MAX_BLOCKS {
        let why = if human { "needs your decision" } else { "gave up; the work is NOT done" };
        log::event(repo, "stop_red", json!({"bundle": b.hash, "human": human}));
        return Ok(Some(json!({"systemMessage": clip(format!("ctx gate {why}. {}", r.text()))})));
    }
    log::event(repo, "blocked", json!({"state": state, "again": again}));
    let next = if human {
        "Only the user can resolve this. Revert the change, or tell them what you changed and what to confirm."
    } else {
        "The task is not done. Fix this, then finish."
    };
    Ok(Some(json!({"decision": "block", "reason": clip(format!("ctx gate: {}{next}", r.text()))})))
}

/// States of the work tree at the blocks of the current chain, newest first.
fn earlier_blocks(repo: &Repo) -> Vec<String> {
    let mut out = Vec::new();
    for e in log::read(repo).iter().rev().take_while(|e| e["event"] != "stop_red") {
        if e["event"] == "blocked" {
            out.push(e["state"].as_str().unwrap_or_default().to_string());
            if e["again"] == false {
                break; // the first block of this chain
            }
        }
    }
    out
}

fn clip(mut s: String) -> String {
    if s.len() > MAX_REASON {
        let mut n = MAX_REASON;
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        s.truncate(n);
        s += "…";
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn searches(c: &str) -> Vec<Vec<String>> {
        shell(c).into_iter().filter(|a| a.search.is_some()).map(|a| a.paths).collect()
    }

    fn reads(c: &str) -> Vec<String> {
        shell(c).into_iter().filter(|a| a.search.is_none()).flat_map(|a| a.paths).collect()
    }

    #[test]
    fn recognises_searches() {
        assert_eq!(searches("grep -rn \"a b\" src lib"), [["src", "lib"]]);
        assert_eq!(searches("cd x && rg foo"), [Vec::<String>::new()]);
        assert_eq!(searches("git grep -n foo -- src"), [["src"]]);
        assert_eq!(searches("find . -name '*.py' | xargs grep foo"), [["."]]);
        assert_eq!(searches("LC_ALL=C /usr/bin/grep foo a.py 2>/dev/null; ls"), [["a.py"]]);
    }

    #[test]
    fn leaves_filters_and_text_alone() {
        assert!(searches("pytest -q 2>&1 | grep FAILED").is_empty());
        assert!(searches("echo 'grep foo; rg bar' | tail -3").is_empty());
        assert!(searches("git commit -m \"find a way; grep it\"").is_empty());
        assert_eq!(searches("make || rg foo src").len(), 1);
        assert_eq!(searches("cat > x.sh <<'EOF'\ngrep foo .\nEOF\nrg bar lib"), [["lib"]]);
    }

    #[test]
    fn recognises_reads() {
        assert_eq!(reads("cat a.py b/c.ts | head -20"), ["a.py", "b/c.ts"]);
        assert_eq!(reads("sed -n '1,20p' a.py"), ["a.py"]);
        assert_eq!(reads("cat > new.py <<'EOF'\nx\nEOF"), Vec::<String>::new());
    }
}
