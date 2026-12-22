//! The two ways an agent meets ctx: MCP server and hooks, through the real binary.

mod common;
use common::{Sandbox, shop};
use serde_json::{Value, json};

const SUITE: &str = "test = [\"git\", \"--version\"]\n";
const TASK: &str = "withBackoff waits too long";

fn ready() -> Sandbox {
    let s = shop();
    s.write(".ctx/config.toml", SUITE);
    s.commit("config");
    s
}

/// Runs one MCP session and returns the text and the error flag of each tool call.
fn mcp(s: &Sandbox, calls: &[(&str, Value)]) -> Vec<(String, bool)> {
    let meta = json!({"io.modelcontextprotocol/protocolVersion": "2026-07-28",
                      "io.modelcontextprotocol/clientCapabilities": {}});
    let input: String = calls
        .iter()
        .enumerate()
        .map(|(i, (name, args))| {
            let p = json!({"_meta": meta, "name": name, "arguments": args});
            json!({"jsonrpc": "2.0", "id": i, "method": "tools/call", "params": p}).to_string() + "\n"
        })
        .collect();
    let o = s.ctx_raw(&["mcp"], &input);
    assert!(o.status.success());
    let out = String::from_utf8(o.stdout).unwrap();
    let answers: Vec<Value> = out.lines().map(|l| serde_json::from_str(l).unwrap()).collect();
    assert_eq!(answers.len(), calls.len(), "{out}");
    answers
        .iter()
        .map(|a| {
            let text = a["result"]["content"][0]["text"].as_str().unwrap_or_else(|| panic!("{a}"));
            (text.to_string(), a["result"]["isError"] == true)
        })
        .collect()
}

fn hook(s: &Sandbox, event: &str, mut input: Value) -> Option<Value> {
    input["cwd"] = json!(s.path());
    let o = s.ctx_raw(&["hook", event], &input.to_string());
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(o.status.success(), "{err}");
    let out = String::from_utf8(o.stdout).unwrap();
    (!out.is_empty()).then(|| serde_json::from_str(&out).unwrap())
}

fn tool(s: &Sandbox, name: &str, args: Value) -> Option<String> {
    let out = hook(s, "pre-tool-use", json!({"tool_name": name, "tool_input": args}))?;
    let o = &out["hookSpecificOutput"];
    assert_eq!((&o["hookEventName"], &o["permissionDecision"]), (&json!("PreToolUse"), &json!("deny")));
    Some(o["permissionDecisionReason"].as_str().unwrap().to_string())
}

fn stop(s: &Sandbox, again: bool) -> Option<Value> {
    hook(s, "stop", json!({"stop_hook_active": again}))
}

#[test]
fn mcp_session_from_seed_to_green() {
    let s = ready();
    let r = mcp(&s, &[("ctx_seed", json!({"task": TASK}))]);
    assert!(!r[0].1 && r[0].0.starts_with("<ctx version=\"2\""), "{}", r[0].0);
    assert_eq!(r[0].0, s.ctx(0, &["show"]), "MCP and command line give the same bundle");

    let old = s.read("lib/backoff.ts");
    s.write("lib/backoff.ts", &format!("{old}// note\n"));
    let r = mcp(
        &s,
        &[
            ("ctx_read", json!({"place": "lib/backoff.ts"})),
            ("ctx_read", json!({"place": "py/pkg/core.py"})),
            ("ctx_expand", json!({"paths": ["ui/button.ts"], "reason": "shows the delay"})),
            ("ctx_expand", json!({"symbols": ["nope"], "reason": "x"})),
            ("ctx_verify", json!({})),
        ],
    );
    assert!(r[0].0.contains("// note") && r[0].0.starts_with("1\t"), "{}", r[0].0);
    assert!(r[1].1 && r[1].0.contains("ctx_expand"), "{}", r[1].0);
    assert!(!r[2].1 && r[2].0.contains("ui/button.ts") && !r[2].0.contains("backoff.ts"), "{}", r[2].0);
    assert!(r[3].1 && r[3].0.contains("no such symbol"), "{}", r[3].0);
    assert!(!r[4].1 && r[4].0.starts_with("GREEN"), "{}", r[4].0);
}

#[test]
fn mcp_reads_only_what_the_bundle_covers() {
    let s = ready();
    let place = "billing/retry.ts";
    s.ctx(0, &["build", "--path", "py/pkg/core.py:1", "--budget", "2000"]);
    s.ctx(0, &["expand", "--path", &format!("{place}:1-3"), "--reason", "x"]);
    let r = mcp(
        &s,
        &[
            ("ctx_read", json!({"place": format!("{place}:2-3")})),
            ("ctx_read", json!({"place": format!("{place}:2-9")})),
            ("ctx_read", json!({"place": "../secret"})),
        ],
    );
    assert_eq!(r[0].0.lines().count(), 2);
    assert!(r[1].1 && r[1].0.contains("1-3"), "{}", r[1].0);
    assert!(r[2].1);
}

#[test]
fn mcp_errors_are_readable_for_the_model() {
    let s = ready();
    let r = mcp(
        &s,
        &[
            ("ctx_seed", json!({"task": "make it nicer"})),
            ("ctx_seed", json!({"task": TASK, "budget": 60})),
            ("ctx_seed", json!({"tsak": TASK})),
            ("ctx_verify", json!({})),
        ],
    );
    assert!(r.iter().all(|x| x.1), "{r:?}");
    assert!(r[0].0.contains("names nothing"), "{}", r[0].0);
    assert!(r[1].0.contains("minimum") || r[1].0.contains("at least"), "{}", r[1].0);
    assert!(r[2].0.contains("tsak"), "{}", r[2].0);
}

#[test]
fn searches_are_redirected_once_and_then_recorded() {
    let s = ready();
    let grep = json!({"pattern": "withBackoff"});
    assert_eq!(tool(&s, "Grep", grep.clone()), None, "no bundle, no interference");
    s.ctx(0, &["build", "-t", TASK]);

    // The answer is the search result, as far as the bundle has it.
    let reason = tool(&s, "Grep", grep.clone()).unwrap();
    assert!(reason.contains("lib/backoff.ts:") && reason.contains("function withBackoff"), "{reason}");
    assert!(tool(&s, "Bash", json!({"command": "rg withBackoff"})).is_some());
    assert!(tool(&s, "Grep", json!({"pattern": r"\bwithBackoff\("})).is_some());
    // What the bundle does not know or only uses, it cannot answer.
    assert_eq!(tool(&s, "Grep", json!({"pattern": "setTimeout"})), None);
    assert_eq!(tool(&s, "Grep", json!({"pattern": "withBackoff|unknownName"})), None);
    assert_eq!(tool(&s, "Glob", json!({"pattern": "**/*.ts"})), None);
    assert_eq!(tool(&s, "Grep", json!({"pattern": "x", "path": "lib/backoff.ts"})), None);
    assert_eq!(tool(&s, "Bash", json!({"command": "ls | grep ts"})), None);
    assert_eq!(tool(&s, "Bash", json!({"command": "grep x /etc/hosts"})), None);

    // Insisting works, and it shows up in the report. So do reads.
    assert_eq!(tool(&s, "Grep", grep), None);
    let abs = s.path().join("ui/button.ts");
    assert_eq!(tool(&s, "Read", json!({"file_path": abs})), None);
    assert_eq!(tool(&s, "Read", json!({"file_path": s.path().join("lib/backoff.ts")})), None);
    let r = s.json(0, &["--json", "verify"]);
    let w = r["warnings"].to_string();
    assert!(w.contains("5 accesses") && w.contains("ui/button.ts") && w.contains("Grep withBackoff"), "{w}");
}

#[test]
fn after_the_first_change_searching_is_checking() {
    let s = ready();
    s.ctx(0, &["build", "-t", TASK]);
    assert!(tool(&s, "Grep", json!({"pattern": "withBackoff"})).is_some());
    s.write("lib/backoff.ts", &(s.read("lib/backoff.ts") + "// note\n"));
    assert_eq!(tool(&s, "Bash", json!({"command": "grep -rn withBackoff ."})), None);
}

#[test]
fn a_file_that_is_too_large_comes_with_an_outline() {
    let s = ready();
    let body: String =
        (0..400).map(|i| format!("export function part{i}() {{\n  return {i}\n}}\n")).collect();
    s.write("lib/large.ts", &body);
    s.commit("large");
    s.ctx(0, &["build", "-t", TASK, "--budget", "3000"]);
    let want = json!({"paths": ["lib/large.ts", "ui/button.ts"], "reason": "part77 is wrong"});
    let r = mcp(&s, &[("ctx_expand", want)]);
    assert!(!r[0].1 && r[0].0.contains("<block path=\"ui/button.ts\""), "{}", r[0].0);
    assert!(r[0].0.contains("only its head") && r[0].0.contains("part77 232-234"), "{}", r[0].0);

    // An explicit range that does not fit is an error, but one that shows the way.
    let all = "lib/large.ts:1-1200";
    let r = mcp(&s, &[("ctx_expand", json!({"paths": [all], "reason": "part77"}))]);
    assert!(r[0].1 && r[0].0.contains("part77 232-234") && r[0].0.contains("minimum"), "{}", r[0].0);
    s.ctx(3, &["expand", "--path", all, "--reason", "part77"]);
    let r = mcp(&s, &[("ctx_expand", json!({"symbols": ["part77"], "reason": "wrong"}))]);
    assert!(!r[0].1, "{}", r[0].0);
}

#[test]
fn with_a_stop_hook_nobody_asks_for_verify() {
    let s = ready();
    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}}).to_string() + "\n";
    let text = |args: &[&str]| String::from_utf8(s.ctx_raw(args, &init).stdout).unwrap();
    assert!(text(&["mcp"]).contains("call ctx_verify. The work is finished"));
    assert!(text(&["mcp", "--gate-hook"]).contains("no need to call ctx_verify"));
}

#[test]
fn stop_blocks_until_green() {
    let s = ready();
    assert_eq!(stop(&s, false), None);
    s.ctx(0, &["build", "-t", TASK]);
    assert_eq!(stop(&s, false), None, "nothing changed");

    s.write("ui/button.ts", "export const x = 1;\n");
    let r = stop(&s, false).unwrap();
    assert_eq!(r["decision"], "block");
    assert!(r["reason"].as_str().unwrap().contains("[outside_bundle] ui/button.ts"), "{r}");
    assert!(stop(&s, true).is_some(), "still red, still blocked");

    s.ctx(0, &["expand", "--path", "ui/button.ts", "--reason", "needed"]);
    assert_eq!(stop(&s, true), None);
    let runs = || s.read(".git/ctx/log.jsonl").matches("\"verify\"").count();
    let before = runs();
    assert_eq!(stop(&s, false), None);
    assert_eq!(runs(), before, "a verified state is not tested again");
}

/// Codex has no limit of its own; without one here, a stuck agent would run forever.
#[test]
fn stop_gives_up_loudly_instead_of_looping() {
    let s = ready();
    s.ctx(0, &["build", "-t", TASK]);
    let is_block = |r: &Value| r["decision"] == "block";
    let gave_up = |r: &Value| r["systemMessage"].as_str().is_some_and(|m| m.contains("NOT done"));

    s.write("ui/button.ts", "x\n");
    assert!(is_block(&stop(&s, false).unwrap()));
    assert!((0..2).all(|_| is_block(&stop(&s, true).unwrap())));
    assert!(gave_up(&stop(&s, true).unwrap()), "three blocks without any change");
    assert!(is_block(&stop(&s, false).unwrap()), "a new turn starts over");

    for i in 1..8 {
        s.write("ui/button.ts", &format!("x{i}\n"));
        assert!(is_block(&stop(&s, true).unwrap()), "round {i}");
    }
    s.write("ui/button.ts", "x9\n");
    assert!(gave_up(&stop(&s, true).unwrap()), "eight blocks in one turn");
}

#[test]
fn stop_after_the_agent_committed() {
    let s = ready();
    s.ctx(0, &["build", "-t", TASK]);
    let base = s.git(&["rev-parse", "HEAD"]);
    s.write("lib/backoff.ts", &(s.read("lib/backoff.ts") + "// note\n"));
    s.commit("work");
    let r = stop(&s, false).unwrap();
    assert!(r["reason"].as_str().unwrap().contains(&format!("--base {base}")), "{r}");
    s.ctx(0, &["verify", "--base", &base]);
    assert_eq!(stop(&s, true), None);
}

#[test]
fn stop_leaves_human_decisions_to_the_human() {
    let s = shop();
    s.ctx(0, &["build", "-t", TASK]);
    s.write("lib/backoff.ts", &(s.read("lib/backoff.ts") + "// note\n"));
    assert_eq!(stop(&s, false).unwrap()["decision"], "block");
    let r = stop(&s, true).unwrap();
    assert!(
        r.get("decision").is_none() && r["systemMessage"].as_str().unwrap().contains("tests_missing"),
        "{r}"
    );
}

#[test]
fn a_new_session_forgets_the_old_bundle() {
    let s = ready();
    s.ctx(0, &["build", "-t", TASK]);
    hook(&s, "session-start", json!({"source": "compact"}));
    assert!(tool(&s, "Grep", json!({"pattern": "withBackoff"})).is_some());
    hook(&s, "session-start", json!({"source": "startup"}));
    assert_eq!(tool(&s, "Grep", json!({"pattern": "y"})), None);
    s.write("ui/button.ts", "x\n");
    assert_eq!(stop(&s, false), None);
}

#[test]
fn a_broken_hook_never_blocks() {
    let s = ready();
    let o = s.ctx_raw(&["hook", "stop"], "not json");
    assert_eq!(o.status.code(), Some(1), "exit code 2 would block the agent");
    assert!(o.stdout.is_empty());
    let empty = tempfile::tempdir().unwrap();
    let o = s.ctx_raw(&["hook", "stop"], &json!({"cwd": empty.path()}).to_string());
    assert!(o.status.success() && o.stdout.is_empty());
}
