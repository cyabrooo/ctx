//! Runs the configured tests: argument lists only, no shell, with a time limit.

use anyhow::{Context, Result};
use ctx_core::bundle::Bundle;
use ctx_core::config::Config;
use ctx_core::git::Repo;
use ctx_core::graph::is_test_path;
use ctx_parse::Lang;
use serde::Serialize;
use std::collections::BTreeSet;
use std::fs::File;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const TAIL_LINES: usize = 60;
const TAIL_BYTES: usize = 6000;

#[derive(Debug, Serialize)]
pub struct TestRun {
    pub command: Vec<String>,
    pub passed: bool,
    pub outcome: String,
    #[serde(skip)]
    pub ms: u64,
    /// Last lines of stdout and stderr.
    pub output: String,
}

/// `None` if no command is configured.
pub fn run(repo: &Repo, c: &Config, b: &Bundle, changed: &BTreeSet<String>) -> Result<Option<Vec<TestRun>>> {
    let commands = c.test.list();
    if commands.is_empty() {
        return Ok(None);
    }
    let files: BTreeSet<&str> = b
        .required
        .iter()
        .map(|t| t.path.as_str())
        .chain(changed.iter().map(String::as_str).filter(|p| is_test_path(p)))
        .filter(|p| is_suite(p) && repo.root.join(p).is_file())
        .collect();
    let mut plan: Vec<Vec<String>> = commands.iter().filter_map(|c| expand(c, &files, false)).collect();
    if plan.is_empty() {
        // No command matches a known test file: run everything rather than nothing.
        plan = commands.iter().filter_map(|c| expand(c, &files, true)).collect();
    }
    let limit = Duration::from_secs(c.test_timeout_s);
    plan.into_iter().map(|cmd| execute(repo, cmd, limit)).collect::<Result<_>>().map(Some)
}

/// Files a test runner can be pointed at, as opposed to helpers next to them.
fn is_suite(path: &str) -> bool {
    let file = path.rsplit('/').next().unwrap_or(path);
    let stem = file.split('.').next().unwrap_or(file);
    match Lang::from_path(path) {
        None => false, // compiled files, snapshots, data
        Some(Lang::Python) => stem.starts_with("test_") || stem.ends_with("_test") || stem == "tests",
        Some(_) => file.contains(".test.") || file.contains(".spec.") || is_test_path(path),
    }
}

/// Replaces `{tests}` and `{tests:SUFFIX}`. Returns `None` if a placeholder matches nothing,
/// unless `all` asks for the command without file arguments.
fn expand(cmd: &[String], files: &BTreeSet<&str>, all: bool) -> Option<Vec<String>> {
    let mut out = Vec::new();
    for arg in cmd {
        let suffix = match arg.as_str() {
            "{tests}" => "",
            a => match a.strip_prefix("{tests:").and_then(|x| x.strip_suffix('}')) {
                Some(s) => s,
                None => {
                    out.push(arg.clone());
                    continue;
                }
            },
        };
        if all {
            continue;
        }
        let hits: Vec<&&str> = files.iter().filter(|f| f.ends_with(suffix)).collect();
        if hits.is_empty() {
            return None;
        }
        // A file name must never be read as an option.
        out.extend(hits.iter().map(|f| if f.starts_with('-') { format!("./{f}") } else { f.to_string() }));
    }
    Some(out)
}

fn execute(repo: &Repo, command: Vec<String>, limit: Duration) -> Result<TestRun> {
    let log = repo.state_dir.join("test-output.txt");
    let file = File::create(&log).context("cannot create test output file")?;
    let mut c = Command::new(&command[0]);
    c.args(&command[1..]).current_dir(&repo.root).stdin(Stdio::null()).stdout(file.try_clone()?).stderr(file);
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut c, 0);
    let start = Instant::now();
    let (passed, outcome) = match c.spawn() {
        Err(e) => (false, format!("cannot start: {e}")),
        Ok(mut child) => wait(&mut child, limit)?,
    };
    let text = String::from_utf8_lossy(&std::fs::read(&log).unwrap_or_default()).into_owned();
    Ok(TestRun { command, passed, outcome, ms: start.elapsed().as_millis() as u64, output: tail(&text) })
}

fn wait(child: &mut Child, limit: Duration) -> Result<(bool, String)> {
    let start = Instant::now();
    loop {
        if let Some(s) = child.try_wait()? {
            let text = match s.code() {
                Some(0) => "passed".to_string(),
                Some(c) => format!("failed with exit code {c}"),
                None => "killed by a signal".to_string(),
            };
            return Ok((s.success(), text));
        }
        if start.elapsed() > limit {
            kill_tree(child);
            child.wait()?;
            return Ok((false, format!("timed out after {} s", limit.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Test runners start workers; killing only the parent would leave them running.
fn kill_tree(child: &mut Child) {
    let pid = child.id();
    let _ = if cfg!(windows) {
        Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()]).output()
    } else {
        Command::new("kill").args(["-KILL", "--", &format!("-{pid}")]).output()
    };
    let _ = child.kill();
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let s = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    let mut cut = s.len().saturating_sub(TAIL_BYTES);
    while !s.is_char_boundary(cut) {
        cut += 1;
    }
    s[cut..].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(cmd: &[&str], files: &[&str], all: bool) -> Option<Vec<String>> {
        expand(&cmd.iter().map(|s| s.to_string()).collect::<Vec<_>>(), &files.iter().copied().collect(), all)
    }

    #[test]
    fn placeholders() {
        let f = ["-x.py", "a.test.ts", "tests/test_b.py"];
        assert_eq!(ex(&["t", "{tests:.py}"], &f, false).unwrap(), ["t", "./-x.py", "tests/test_b.py"]);
        assert_eq!(ex(&["t", "{tests:.rb}"], &f, false), None);
        assert_eq!(ex(&["t", "{tests:.rb}"], &f, true).unwrap(), ["t"]);
        assert_eq!(ex(&["t", "-q"], &f, false).unwrap(), ["t", "-q"]);
    }

    #[test]
    fn suites_and_helpers() {
        assert!(is_suite("tests/test_a.py") && is_suite("x/a.spec.ts") && is_suite("test/a.js"));
        assert!(!is_suite("tests/conftest.py") && !is_suite("tests/models.py"));
        assert!(!is_suite("tests/__pycache__/test_a.cpython-313.pyc") && !is_suite("test/a.snap"));
    }
}
