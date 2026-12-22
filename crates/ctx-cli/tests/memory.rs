//! Routing and notes.

mod common;
use common::shop;

const AT: &str = "lib/backoff.ts#withBackoff";

fn build(s: &common::Sandbox) -> String {
    s.ctx(0, &["build", "-t", "withBackoff waits too long"])
}

/// Acceptance of milestone 5: nobody has to invalidate anything.
#[test]
fn changed_code_invalidates_exactly_the_notes_on_it() {
    let s = shop();
    assert_eq!(s.ctx(0, &["remember", "--at", AT, "the delay is in milliseconds"]), format!("N-1 at {AT}\n"));
    s.ctx(0, &["remember", "--at", "lib/backoff.ts#sleep", "never rejects"]);
    let b = build(&s);
    assert!(b.contains("the delay is in milliseconds") && b.contains("never rejects"), "{b}");
    assert_eq!(b, build(&s), "still deterministic");

    // Moving the code is no change, editing it is.
    let old = s.read("lib/backoff.ts");
    s.write("lib/backoff.ts", &format!("// moved down\n\n{old}"));
    let list = s.ctx(0, &["memory"]);
    assert_eq!(list.matches(" valid ").count(), 2, "{list}");
    s.write("lib/backoff.ts", &old.replace("let delay = 100", "let delay = 250"));

    let list = s.json(0, &["--json", "memory"]);
    assert_eq!((&list[0]["state"], &list[1]["state"]), (&"outdated".into(), &"valid".into()), "{list}");
    let b = build(&s);
    assert!(!b.contains("the delay is in milliseconds") && b.contains("never rejects"), "{b}");
    assert!(b.contains("note N-1 on lib/backoff.ts#withBackoff is outdated"), "{b}");

    // Confirming keeps the id, pruning removes what is left behind.
    assert!(s.ctx(0, &["remember", "--at", AT, "the delay is in milliseconds"]).starts_with("N-1 "));
    assert!(build(&s).contains("the delay is in milliseconds"));
    s.write("lib/backoff.ts", &old.replace("withBackoff<T>", "retry<T>"));
    assert!(s.ctx(0, &["memory"]).contains("gone"));
    assert!(s.ctx(0, &["memory", "--prune"]).starts_with("deleted N-1"));
    assert_eq!(s.ctx(0, &["memory"]).lines().count(), 1);
}

#[test]
fn notes_need_an_anchor_and_a_text() {
    let s = shop();
    s.ctx(2, &["remember", "--at", "lib/backoff.ts", "x"]);
    s.ctx(2, &["remember", "--at", "lib/backoff.ts#nope", "x"]);
    s.ctx(2, &["remember", "--at", AT, " "]);
    assert_eq!(s.ctx(0, &["memory"]), "");
}

#[test]
fn the_route_grows_with_callers_missing_tests_and_invariants() {
    let s = shop();
    s.write(".ctx/config.toml", "[router]\nsmall = \"S\"\nmedium = \"M\"\nlarge = \"L\"\n");
    let score = |path: &str| {
        s.ctx(0, &["build", "--path", path]);
        s.json(0, &["--json", "route"])
    };
    let leaf = score("lib/backoff.ts#unrelatedHelper");
    let tested = score("py/pkg/core.py#total");
    let bound = score(AT);
    assert_eq!(leaf["callers"], 0);
    assert_eq!((&tested["untested"], &tested["invariants"]), (&0.into(), &0.into()), "{tested}");
    assert_eq!(bound["invariants"], 1);
    assert!(bound["callers"].as_u64() > Some(1), "{bound}");
    assert!(bound["score"].as_u64() > tested["score"].as_u64(), "{bound} {tested}");
    let text = s.ctx(0, &["route"]);
    assert!(text.starts_with("blast radius ") && text.contains("  change "), "{text}");

    // Many users in many files push it up.
    for i in 0..20 {
        let code = format!(
            "import {{ withBackoff }} from '../lib/backoff'\nexport const u{i} = () => withBackoff(async () => {i})\n"
        );
        s.write(&format!("many/u{i}.ts"), &code);
    }
    let wide = score(AT);
    assert!(wide["score"].as_u64() > bound["score"].as_u64(), "{wide}");
    assert_ne!(wide["steps"][1]["model"], "S", "{wide}");
}
