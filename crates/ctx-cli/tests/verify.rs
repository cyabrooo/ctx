mod common;
use common::{Sandbox, shop};
use serde_json::Value;

/// Portable stand-in for a test suite: green while the code still rejects negative lines.
const SUITE: &str = "test = [\"git\", \"grep\", \"-q\", \"negative line\", \"--\", \"py/pkg/core.py\"]\n";

/// `shop` with a committed config and a bundle for `withBackoff` and its callers.
fn ready() -> Sandbox {
    let s = shop();
    s.write(".ctx/config.toml", SUITE);
    s.commit("config");
    s.ctx(0, &["build", "--path", "lib/backoff.ts#withBackoff", "--path", "py/pkg/core.py#total"]);
    s
}

fn edit(s: &Sandbox, path: &str, from: &str, to: &str) {
    let text = s.read(path);
    assert!(text.contains(from), "{from} not in {path}");
    s.write(path, &text.replace(from, to));
}

fn kinds(r: &Value) -> Vec<&str> {
    r["violations"].as_array().unwrap().iter().map(|v| v["kind"].as_str().unwrap()).collect()
}

fn verify(s: &Sandbox, code: i32) -> Value {
    s.json(code, &["verify", "--json"])
}

#[test]
fn a_change_inside_the_bundle_is_green() {
    let s = ready();
    edit(&s, "py/pkg/core.py", "return sum(lines)", "return sum(list(lines))");
    let r = verify(&s, 0);
    assert_eq!((r["green"].as_bool(), &r["changed"][0]), (Some(true), &"py/pkg/core.py".into()));
    assert_eq!(r["tests"][0]["passed"], true);
}

// --- the four kinds of violation (acceptance M2) --------------------------------------------

#[test]
fn violation_1_change_outside_the_bundle() {
    let s = ready();
    edit(&s, "ui/button.ts", "button", "b");
    s.write("ui/new.ts", "export const n = 1;\n");
    let r = verify(&s, 1);
    assert_eq!(kinds(&r), ["outside_bundle", "outside_bundle"]);
    // Both can be justified, which leaves a trace in the bundle.
    s.ctx(0, &["expand", "--path", "ui/button.ts", "--path", "ui/new.ts", "--reason", "markup lives there"]);
    verify(&s, 0);
}

#[test]
fn violation_2_ignored_relevance() {
    let s = shop();
    s.write(".ctx/config.toml", SUITE);
    let long = "    print('a long report body')\n".repeat(80);
    s.write(
        "far/user.py",
        &format!("from pkg.core import total\n\n\ndef report(x):\n{long}    return total(x)\n"),
    );
    s.commit("config");
    // The budget has no room for far/user.py, so the bundle does not mention it.
    s.ctx(0, &["build", "--path", "py/pkg/core.py#total", "--budget", "1000"]);
    assert!(!s.read(".ctx/current.xml").contains("far/user.py"));

    // Body only: allowed, but the reader is told.
    edit(&s, "py/pkg/core.py", "return sum(lines)", "return sum(list(lines))");
    let r = verify(&s, 0);
    assert!(r["warnings"][0].as_str().unwrap().contains("far/user.py is not in the bundle"), "{r}");

    // New signature: the unseen caller is a violation.
    edit(&s, "py/pkg/core.py", "def total(lines):", "def total(lines, tax):");
    let r = verify(&s, 1);
    assert!(kinds(&r).contains(&"ignored_relevance"), "{r}");
    assert!(r["violations"].as_array().unwrap().iter().any(|v| v["path"] == "far/user.py"));

    // Updating the caller needs it in the bundle; then all is well.
    edit(&s, "far/user.py", "total(x)", "total(x, 0)");
    s.ctx(0, &["expand", "--path", "far/user.py:80-85", "--reason", "caller of total"]);
    let r = verify(&s, 0);
    assert_eq!(r["changed"].as_array().unwrap().len(), 2);
}

#[test]
fn violation_3_invariant_touched_until_acknowledged() {
    let s = ready();
    edit(&s, "lib/backoff.ts", "let delay = 100;", "let delay = 50;");
    let r = verify(&s, 1);
    assert_eq!(kinds(&r), ["invariant_touched"]);
    assert!(r["violations"][0]["detail"].as_str().unwrap().contains("I-3"));
    s.ctx(2, &["ack", "I-3", "--reason", ""]);
    s.ctx(2, &["ack", "I-99", "--reason", "x"]);
    s.ctx(0, &["ack", "I-3", "--reason", "factor is unchanged"]);
    let r = verify(&s, 0);
    assert!(r["warnings"][0].as_str().unwrap().contains("acknowledged"));
    // The acknowledgement covers this version only.
    edit(&s, "lib/backoff.ts", "let delay = 50;", "let delay = 10;");
    assert_eq!(kinds(&verify(&s, 1)), ["invariant_touched"]);
    // Deleting the invariant together with its code does not help either.
    edit(&s, "lib/backoff.ts", " * @invariant I-3: withBackoff nie mit factor<1 aufrufen\n", "");
    assert_eq!(kinds(&verify(&s, 1)), ["invariant_touched"]);
}

#[test]
fn violation_4_tests_fail() {
    let s = ready();
    edit(&s, "py/pkg/core.py", "negative line in order", "bad");
    let r = verify(&s, 1);
    assert_eq!(kinds(&r), ["tests_failed"]);
    assert!(s.ctx(1, &["verify"]).starts_with("RED"));
}

// --- everything around it -------------------------------------------------------------------

#[test]
fn stale_and_draft_bundles_are_rejected() {
    let s = ready();
    let base = s.git(&["rev-parse", "HEAD"]);
    edit(&s, "py/pkg/core.py", "return sum(lines)", "return sum(list(lines))");
    s.commit("work");
    assert_eq!(kinds(&verify(&s, 1)), ["stale_bundle"]);
    // Committed work is checked against the commit the bundle was built at.
    let r = s.json(0, &["verify", "--json", "--base", &base]);
    assert_eq!(r["changed"][0], "py/pkg/core.py");
    s.ctx(2, &["verify", "--base", "--output=x"]);

    s.ctx(0, &["build", "--task", "`total`", "--expand", "auto"]);
    assert_eq!(kinds(&verify(&s, 1)), ["draft_bundle"]);
}

#[test]
fn work_in_progress_before_the_build_is_not_blamed_on_the_agent() {
    let s = shop();
    s.write(".ctx/config.toml", SUITE);
    s.commit("config");
    s.write("ui/button.ts", "// user edit\n");
    s.write("notes.txt", "todo\n");
    s.ctx(0, &["build", "--path", "py/pkg/core.py#total"]);
    assert_eq!(verify(&s, 0)["changed"].as_array().unwrap().len(), 0);
    // Losing that work is a change, even though the file now equals HEAD.
    s.git(&["checkout", "-q", "ui/button.ts"]);
    let r = verify(&s, 1);
    assert_eq!((kinds(&r), &r["changed"][0]), (vec!["outside_bundle"], &"ui/button.ts".into()));
}

#[test]
fn the_gate_cannot_be_weakened_from_inside() {
    let s = ready();
    s.write(".ctx/config.toml", "test = [\"git\", \"--version\"]\n");
    let r = verify(&s, 1);
    assert_eq!(
        (kinds(&r), &r["violations"][0]["path"]),
        (vec!["outside_bundle"], &".ctx/config.toml".into())
    );
}

#[test]
fn missing_evidence_is_red() {
    let s = shop();
    s.ctx(0, &["build", "--task", "`total`"]);
    assert_eq!(kinds(&verify(&s, 1)), ["tests_missing"]);
    let r = s.json(0, &["verify", "--json", "--no-tests"]);
    assert!(r["warnings"][0].as_str().unwrap().contains("not run"));
    s.write(".ctx/config.toml", "test = [\"no-such-program-xyz\"]\n");
    s.ctx(0, &["build", "--task", "`total`"]);
    assert!(verify(&s, 1)["violations"][0]["detail"].as_str().unwrap().contains("cannot start"));
}

#[test]
fn verify_without_bundle_is_an_error_not_a_verdict() {
    shop().ctx(2, &["verify"]);
}

#[cfg(unix)]
#[test]
fn hanging_tests_are_killed_with_their_children() {
    let s = shop();
    s.write("hang.sh", "sleep 77 &\necho started\nwait\n");
    s.write(".ctx/config.toml", "test = [\"sh\", \"hang.sh\"]\ntest_timeout_s = 1\n");
    s.commit("hang");
    s.ctx(0, &["build", "--task", "`total`"]);
    let t = std::time::Instant::now();
    let r = verify(&s, 1);
    assert!(r["violations"][0]["detail"].as_str().unwrap().contains("timed out after 1 s"), "{r}");
    assert!(r["tests"][0]["output"].as_str().unwrap().contains("started"));
    assert!(t.elapsed().as_secs() < 10);
}

#[test]
fn files_the_test_run_creates_are_not_blamed_on_the_agent() {
    let s = ready();
    // `git bundle` stands in for a test tool that leaves files behind.
    s.write(
        ".ctx/config.toml",
        "test = [\"git\", \"bundle\", \"create\", \"-q\", \"report.out\", \"HEAD\"]\n",
    );
    s.commit("config");
    s.ctx(0, &["build", "--path", "py/pkg/core.py#total"]);
    edit(&s, "py/pkg/core.py", "return sum(lines)", "return sum(list(lines))");
    s.write("py/pkg/__pycache__/core.cpython-313.pyc", "x");
    for _ in 0..2 {
        assert_eq!(verify(&s, 0)["changed"].as_array().unwrap().len(), 1);
    }
    assert!(s.path().join("report.out").exists());
    // Once somebody edits such a file it counts, however often the gate runs.
    for _ in 0..2 {
        s.write("report.out", "mine");
        assert_eq!(kinds(&verify(&s, 1)), ["outside_bundle"]);
    }
}
