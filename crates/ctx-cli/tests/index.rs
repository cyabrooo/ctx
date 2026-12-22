mod common;
use common::Sandbox;
use std::time::{Duration, Instant};

fn n(v: &serde_json::Value, k: &str) -> u64 {
    v[k].as_u64().unwrap()
}

#[test]
fn increments_follow_commits_edits_reverts_and_deletions() {
    let s = Sandbox::new(&[
        ("a.py", "def a(): ...\n"),
        ("b.py", "from a import a\ndef b(): a()\n"),
        ("README.md", "x\n"),
        (".gitignore", "ignored.py\n"),
    ]);
    let idx = || s.json(0, &["index", "--json"]);
    let first = idx();
    assert_eq!((n(&first, "parsed"), n(&first, "files")), (4, 4));
    let edges = n(&first, "edges");

    let again = idx();
    assert_eq!((n(&again, "parsed"), again["full_scan"].as_bool()), (0, Some(false)));

    // Uncommitted edit, then revert: the index must follow both ways.
    s.write("a.py", "def renamed(): ...\n");
    let edited = idx();
    assert_eq!(n(&edited, "parsed"), 1);
    assert!(n(&edited, "edges") < edges);
    s.git(&["checkout", "-q", "a.py"]);
    let reverted = idx();
    assert_eq!((n(&reverted, "parsed"), n(&reverted, "edges")), (1, edges));

    // Untracked files count, ignored ones do not.
    s.write("new.py", "def n(): ...\n");
    s.write("ignored.py", "def i(): ...\n");
    assert_eq!(n(&idx(), "files"), 5);

    s.commit("add");
    std::fs::remove_file(s.path().join("b.py")).unwrap();
    let removed = idx();
    assert_eq!((n(&removed, "removed"), n(&removed, "files")), (1, 4));

    // An incremental index equals one built from scratch.
    std::fs::remove_dir_all(s.path().join(".git/ctx")).unwrap();
    let scratch = idx();
    for k in ["files", "lines", "nodes", "edges"] {
        assert_eq!(scratch[k], removed[k], "{k}");
    }
}

#[test]
fn history_rewrite_falls_back_to_full_scan() {
    let s = Sandbox::new(&[("a.py", "def a(): ...\n")]);
    s.ctx(0, &["index"]);
    // Pretend the last indexed commit was garbage-collected.
    s.write("a.py", "def b(): ...\n");
    s.git(&["add", "-A"]);
    s.git(&["commit", "-q", "--amend", "-m", "other"]);
    s.git(&["reflog", "expire", "--expire=now", "--all"]);
    s.git(&["gc", "-q", "--prune=now"]);
    // The root commit changed, hence the repo id: the index starts over.
    let r = s.json(0, &["index", "--json"]);
    assert_eq!((n(&r, "parsed"), r["full_scan"].as_bool()), (1, Some(true)));
}

#[cfg(unix)]
#[test]
fn symlinks_and_binaries_are_skipped() {
    let s = Sandbox::new(&[("a.py", "x = 1\n")]);
    std::os::unix::fs::symlink("/etc/passwd", s.path().join("link.py")).unwrap();
    std::fs::write(s.path().join("blob.py"), b"a\0b").unwrap();
    s.commit("odd");
    assert_eq!(n(&s.json(0, &["index", "--json"]), "files"), 1);
}

#[test]
fn coverage_links_tests_to_code() {
    let s = Sandbox::new(&[
        ("lib.py", "def hit():\n    return 1\n\ndef miss():\n    return 2\n"),
        ("tests/test_x.py", "def test_x(): ...\n"),
        ("cov.info", "TN:tests/test_x.py\nSF:lib.py\nDA:1,1\nDA:2,1\nDA:4,1\nDA:5,0\nend_of_record\n"),
    ]);
    let before = n(&s.json(0, &["index", "--json"]), "edges");
    s.ctx(0, &["index", "--coverage", "cov.info"]);
    assert_eq!(n(&s.json(0, &["index", "--json"]), "edges"), before + 1, "only the executed body");
    s.write("bad.info", "TN:\nSF:lib.py\nDA:2,1\nend_of_record\n");
    s.ctx(2, &["index", "--coverage", "bad.info"]);
}

#[test]
fn cobertura_needs_the_name_of_the_test() {
    let s = Sandbox::new(&[
        (
            "src/lib.py",
            "class A:\n    def hit(self):\n        return 1\n\n    # not run\n    def miss(self):\n        return 2\n\n\nclass B:\n    def __init__(self):\n        self.x = 1\n",
        ),
        ("tests/test_x.py", "def test_x(): ...\n"),
        (
            "coverage.xml",
            "<?xml version=\"1.0\" ?>\n<coverage version=\"7.6\"><sources><source>src</source></sources><packages><package name=\".\"><classes>\n\
             <class name=\"lib.py\" filename=\"lib.py\"><methods/><lines><line number=\"1\" hits=\"1\"/><line number=\"2\" hits=\"1\"/><line number=\"3\" hits=\"1\"/>\
             <line number=\"6\" hits=\"1\"/><line number=\"7\" hits=\"0\"/><line number=\"10\" hits=\"1\"/><line number=\"11\" hits=\"1\"/><line number=\"12\" hits=\"0\"/></lines></class>\n\
             </classes></package></packages></coverage>\n",
        ),
    ]);
    let before = n(&s.json(0, &["index", "--json"]), "edges");
    s.ctx(2, &["index", "--coverage", "coverage.xml"]);
    s.ctx(0, &["index", "--coverage", "coverage.xml", "--coverage-test", "tests/test_x.py"]);
    let after = n(&s.json(0, &["index", "--json"]), "edges");
    assert_eq!(after, before + 2, "A.hit and A; the def lines of A.miss and B only ran on import");
}

#[test]
fn watcher_picks_up_changes() {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let s = Sandbox::new(&[("a.py", "def a(): ...\n")]);
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["index", "--watch", "--json"])
        .current_dir(s.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // "watching …" on stderr means the watcher is armed.
    let mut line = String::new();
    BufReader::new(c.stderr.take().unwrap()).read_line(&mut line).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let out = BufReader::new(c.stdout.take().unwrap());
    std::thread::spawn(move || out.lines().map_while(Result::ok).for_each(|l| tx.send(l).unwrap_or(())));
    let wait = Duration::from_secs(20);
    rx.recv_timeout(wait).unwrap();
    let t = Instant::now();
    s.write("b.py", "def b(): ...\n");
    let r: serde_json::Value = serde_json::from_str(&rx.recv_timeout(wait).unwrap()).unwrap();
    assert_eq!((n(&r, "parsed"), n(&r, "files")), (1, 2));
    assert!(t.elapsed() < wait);
    c.kill().unwrap();
    c.wait().unwrap();
}

/// Acceptance M0: 100k lines under 20 s, second run under 2 s (also in debug builds).
#[test]
fn indexes_100k_lines_within_limits() {
    let s = Sandbox::new(&[("README.md", "perf\n")]);
    for i in 0..500 {
        let next = (i + 1) % 500;
        let mut py = format!("from pkg.m{next} import f0 as g\n\n");
        let mut ts = format!("import {{ f0 as g }} from './m{next}';\n\n");
        for j in 0..20 {
            py += &format!(
                "def f{j}(x):\n    y = g(x)\n    if y > {j}:\n        return y\n    return f{}(y)\n\n",
                j / 2
            );
            ts += &format!(
                "export function f{j}(x: number) {{\n  const y = g(x);\n  if (y > {j}) return y;\n  return f{}(y);\n}}\n",
                j / 2
            );
        }
        s.write(&format!("src/pkg/m{i}.py"), &py);
        s.write(&format!("web/m{i}.ts"), &ts);
    }
    s.commit("load");
    let t = Instant::now();
    let r = s.json(0, &["index", "--json"]);
    let first = t.elapsed();
    let t = Instant::now();
    s.json(0, &["index", "--json"]);
    let second = t.elapsed();
    println!("{} lines: first {first:?}, second {second:?}", r["lines"]);
    assert!(n(&r, "lines") >= 100_000);
    assert!(first < Duration::from_secs(20), "first run took {first:?}");
    assert!(second < Duration::from_secs(2), "second run took {second:?}");
}
