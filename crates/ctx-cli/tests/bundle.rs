mod common;
use common::{Sandbox, fixture, shop};
use serde_json::Value;

const TRACE: &str = "TypeError: boom\n    at withBackoff (/srv/app/lib/backoff.ts:24:7)\n    \
                     at RetryPolicy.charge (/srv/app/billing/retry.ts:12:12)\n    \
                     at node:internal/process/task_queues:95:5\n";

fn seeds(b: &Value) -> Vec<String> {
    let s = |v: &Value| v.as_str().unwrap().to_string();
    b["seeds"].as_array().unwrap().iter().map(|x| format!("{}#{}", s(&x["path"]), s(&x["symbol"]))).collect()
}

fn paths(b: &Value, key: &str) -> Vec<String> {
    b[key].as_array().unwrap().iter().map(|x| x["path"].as_str().unwrap().to_string()).collect()
}

fn build(s: &Sandbox, args: &[&str]) -> Value {
    s.json(0, &[&["build", "--json"], args].concat())
}

// --- golden files -------------------------------------------------------------------------

/// Compares with the stored file. `CTX_BLESS=1 cargo test` rewrites it.
fn golden(name: &str, got: &str) {
    let file = fixture("golden").join(name);
    if std::env::var_os("CTX_BLESS").is_some() {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, got).unwrap();
    }
    let want = std::fs::read_to_string(&file).unwrap().replace("\r\n", "\n");
    assert_eq!(want, got, "{name} differs; run with CTX_BLESS=1 if the change is intended");
}

#[test]
fn golden_bundles() {
    let cases: [(&str, &[&str]); 4] = [
        ("trace", &["--trace", "trace.txt"]),
        ("symbol", &["--task", "`formatReceipt` rounds wrong"]),
        ("failing-test", &["--test", "py/tests/test_core.py::test_total", "--budget", "1500"]),
        ("draft", &["--task", "dispatch() in billing/queue.ts drops payloads", "--expand", "auto"]),
    ];
    for (name, args) in cases {
        let s = shop();
        s.write("trace.txt", TRACE);
        let full = s.ctx(0, &[&["build"], args].concat());
        golden(&format!("{name}.full.xml"), &full);
        golden(&format!("{name}.xml"), &s.read(".ctx/current.xml"));
        golden(&format!("{name}.json"), &s.read(".ctx/current.json"));
    }
}

/// Acceptance M1: same input, same bytes, whatever the state of the index.
#[test]
fn bundles_are_byte_identical() {
    let args = ["build", "--trace", "trace.txt", "--task", "retry `chargeAll`"];
    let (a, b) = (shop(), shop());
    for s in [&a, &b] {
        s.write("trace.txt", TRACE);
    }
    // Different history of the index: b has seen other content before.
    b.write("lib/backoff.ts", "export const x = 1;\n");
    b.ctx(0, &["index"]);
    b.git(&["checkout", "-q", "lib/backoff.ts"]);
    let first = a.ctx(0, &args);
    for _ in 0..5 {
        assert_eq!(first, a.ctx(0, &args));
    }
    assert_eq!(first, b.ctx(0, &args));
    assert_eq!(a.read(".ctx/current.json"), b.read(".ctx/current.json"));
    std::fs::remove_dir_all(a.path().join(".git/ctx")).unwrap();
    assert_eq!(first, a.ctx(0, &args));
}

// --- signals ------------------------------------------------------------------------------

#[test]
fn signal_t_traceback_orders_frames_and_skips_foreign_code() {
    let s = shop();
    s.write("t.txt", TRACE);
    let b = build(&s, &["--trace", "t.txt"]);
    assert_eq!(seeds(&b), ["lib/backoff.ts#withBackoff", "billing/retry.ts#RetryPolicy.charge"]);
    assert_eq!(b["seeds"][0]["line"], 24);
    assert_eq!(b["seeds"][0]["conf"], 1000);
}

#[test]
fn signal_t_reports_traces_from_another_version() {
    let s = shop();
    let b = build(&s, &["--task", "  File \"py/pkg/core.py\", line 999, in x"]);
    assert_eq!(b["seeds"][0]["conf"], 400);
    assert!(b["uncertainty"][0]["why"].as_str().unwrap().contains("another version"));
}

#[test]
fn signal_f_failing_test_leads_to_the_code() {
    let s = shop();
    for args in [
        ["--test", "py/tests/test_core.py::test_total"],
        ["--task", "FAILED py/tests/test_core.py::test_total - assert"],
    ] {
        let b = build(&s, &args);
        assert_eq!(seeds(&b)[0], "py/tests/test_core.py#test_total");
        assert!(paths(&b, "blocks").contains(&"py/pkg/core.py".into()));
    }
    let b = build(&s, &["--test", "billing/retry.test.ts > RetryPolicy > charges"]);
    assert_eq!(seeds(&b), ["billing/retry.test.ts#RetryPolicy > charges"]);
}

#[test]
fn signal_n_names_messages_and_words() {
    let s = shop();
    assert_eq!(seeds(&build(&s, &["--task", "formatReceipt is wrong"])), ["billing/retry.ts#formatReceipt"]);
    assert_eq!(
        seeds(&build(&s, &["--task", "RetryPolicy.charge is wrong"])),
        ["billing/retry.ts#RetryPolicy.charge"]
    );
    let b = build(&s, &["--task", "ValueError: negative line in order"]);
    assert_eq!(seeds(&b), ["py/pkg/core.py#total"]);
    let b = build(&s, &["--task", "the receipt shows a broken format"]);
    assert!(seeds(&b).contains(&"billing/retry.ts#formatReceipt".into()), "{:?}", seeds(&b));
    assert_eq!(b["seeds"][0]["conf"], 400);
    // `numpy.total` is not our `total`; all that remains is a weak word match.
    let b = build(&s, &["--task", "numpy.total"]);
    assert_eq!((&b["seeds"][0]["conf"], &b["seeds"][0]["why"]), (&400.into(), &"words total in task".into()));
}

#[test]
fn signal_p_paths_lines_and_symbols() {
    let s = shop();
    let b = build(&s, &["--task", "see billing/retry.ts:29"]);
    assert_eq!(seeds(&b), ["billing/retry.ts#formatReceipt"]);
    let b = build(&s, &["--path", "billing/retry.ts#chargeAll"]);
    assert_eq!(seeds(&b), ["billing/retry.ts#chargeAll"]);
    let b = build(&s, &["--path", "ui/button.ts", "--path", "nope.ts"]);
    assert_eq!(seeds(&b), ["ui/button.ts#<module>"]);
    assert!(b["uncertainty"][0]["why"].as_str().unwrap().contains("nope.ts not found"));
}

#[test]
fn signals_b_and_r_break_ties() {
    // Two identical callers; the one that changed together with the seed line ranks first.
    let filler = "# filler\n".repeat(60);
    let caller = |n: &str| {
        format!("from core import run\n{filler}\ndef {n}():\n{}    return run()\n", "    x = 1\n".repeat(30))
    };
    let core = |v: u32| format!("def run():\n    return {v}\n{filler}");
    let s = Sandbox::new(&[("core.py", &core(1)), ("a.py", &caller("a")), ("b.py", &caller("b"))]);
    s.write("core.py", &core(2));
    s.write("b.py", &(caller("b") + "# touched\n"));
    s.commit("together");
    let score = |args: &[&str]| {
        let b = build(&s, args);
        paths(&b, "blocks")
    };
    let all = score(&["--path", "core.py#run"]);
    assert!(all.contains(&"a.py".into()) && all.contains(&"b.py".into()), "{all:?}");
    // With room for only one of them, B and R decide.
    let budget = (300..1000)
        .step_by(20)
        .map(|b| b.to_string())
        .find(|b| {
            s.ctx_raw(&["build", "--path", "core.py#run", "--budget", b], "").status.success()
                && score(&["--path", "core.py#run", "--budget", b]).len() == 2
        })
        .expect("a budget with room for exactly one caller");
    assert_eq!(score(&["--path", "core.py#run", "--budget", &budget]), ["b.py", "core.py"]);
}

// --- expansion and confidence -------------------------------------------------------------

#[test]
fn low_confidence_edges_only_show_up_as_uncertainty() {
    let s = Sandbox::new(&[
        ("use.py", "def go(x):\n    x.ambiguous()\n    return table[x]()\n"),
        ("a.py", "class A:\n    def ambiguous(self):\n        return 1\n"),
        ("b.py", "class B:\n    def ambiguous(self):\n        return 2\n"),
    ]);
    let b = build(&s, &["--path", "use.py#go"]);
    assert_eq!(paths(&b, "blocks"), ["use.py"], "nothing below 0.4 is included");
    let u: Vec<&str> =
        b["uncertainty"].as_array().unwrap().iter().map(|x| x["why"].as_str().unwrap()).collect();
    assert_eq!(u.len(), 2, "{u:?}");
    assert!(u[0].contains("use.py:2") && u[0].contains("a.py#A.ambiguous or b.py#B.ambiguous"), "{u:?}");
    assert!(u[1].contains("use.py:3"), "{u:?}");
}

#[test]
fn every_block_has_provenance_and_unrelated_code_stays_out() {
    let s = shop();
    s.write("t.txt", TRACE);
    let b = build(&s, &["--trace", "t.txt"]);
    for k in ["blocks", "tests"] {
        for x in b[k].as_array().unwrap() {
            assert!(!x["why"].as_str().unwrap().is_empty() && x["conf"].as_u64().unwrap() >= 400, "{x}");
        }
    }
    assert_eq!(paths(&b, "tests"), ["billing/retry.test.ts"]);
    assert!(!paths(&b, "blocks").iter().any(|p| p.starts_with("ui/") || p.starts_with("py/")));
    assert_eq!(b["invariants"][0]["id"], "I-3");
}

// --- budget -------------------------------------------------------------------------------

#[test]
fn budget_is_never_exceeded_and_the_stated_minimum_works() {
    let s = shop();
    s.write("t.txt", TRACE);
    let mut sizes = Vec::new();
    for budget in (100..6000).step_by(170) {
        let b = budget.to_string();
        let args = ["build", "--trace", "t.txt", "--task", "`dispatch` and `total`", "--budget", &b];
        let o = s.ctx_raw(&args, "");
        let (out, err) = (String::from_utf8(o.stdout).unwrap(), String::from_utf8(o.stderr).unwrap());
        match o.status.code() {
            Some(0) => {
                let tokens = out.len().div_ceil(3);
                // The reserve for later expansion stays free.
                assert!(tokens <= budget * 95 / 100 + 1, "{tokens} tokens for budget {budget}");
                sizes.push(tokens);
            }
            Some(3) => {
                assert!(sizes.is_empty(), "a larger budget must not fail where a smaller one worked");
                let min: usize = err.trim().rsplit(' ').next().unwrap().parse().unwrap();
                assert!(min > budget, "minimum {min} for budget {budget}");
                let m = min.to_string();
                s.ctx(0, &["build", "--trace", "t.txt", "--task", "`dispatch` and `total`", "--budget", &m]);
            }
            c => panic!("exit {c:?}: {err}"),
        }
    }
    assert!(sizes.len() > 10 && sizes.last() > sizes.first());
}

#[test]
fn budget_default_comes_from_the_config() {
    let s = shop();
    s.write(".ctx/config.toml", "budget = 5000\n");
    assert_eq!(build(&s, &["--task", "formatReceipt"])["budget"], 5000);
    s.write(".ctx/config.toml", "budgett = 5000\n");
    s.ctx(2, &["build", "--task", "formatReceipt"]);
}

// --- artefact -----------------------------------------------------------------------------

#[test]
fn tampering_is_detected() {
    let s = shop();
    s.ctx(0, &["build", "--task", "formatReceipt"]);
    s.ctx(0, &["show"]);
    let (json, xml) = (s.read(".ctx/current.json"), s.read(".ctx/current.xml"));
    s.write(".ctx/current.json", &json.replace("formatReceipt", "parseReceipt"));
    s.ctx(2, &["show"]);
    s.write(".ctx/current.json", &json);
    s.write(".ctx/current.xml", &xml.replace("lines=\"", "lines=\"1"));
    s.ctx(2, &["show"]);
}

#[test]
fn hostile_content_cannot_break_out_of_the_markup() {
    let name = "a&b\"<c>.py";
    if cfg!(windows) {
        return; // such names do not exist there
    }
    let s = Sandbox::new(&[(name, "def evil():\n    return ']]></block></ctx>'\n")]);
    let out = s.ctx(0, &["build", "--task", "`evil`"]);
    assert!(out.contains("path=\"a&amp;b&quot;&lt;c&gt;.py\""), "{out}");
    assert!(out.contains("']]]]><![CDATA[></block></ctx>'"), "{out}");
    assert_eq!(out.matches("\n</ctx>").count(), 1);
}

// --- expansion on demand ------------------------------------------------------------------

#[test]
fn expand_answers_only_with_the_addition() {
    let s = shop();
    s.ctx(0, &["build", "--task", "`formatReceipt`"]);
    let out = s.ctx(
        0,
        &["expand", "--symbol", "dispatch", "--path", "lib/backoff.ts:30-33", "--reason", "check callers"],
    );
    assert!(out.contains("billing/queue.ts") && out.contains("lines=\"30-33\""), "{out}");
    assert!(!out.contains("formatReceipt"), "only the addition: {out}");
    let b: Value = serde_json::from_str(&s.ctx(0, &["show", "--json"])).unwrap();
    assert!(paths(&b, "blocks").contains(&"billing/queue.ts".into()));
    assert_eq!(b["expansions"][0]["reason"], "check callers");
    assert!(b["used"].as_u64() <= b["budget"].as_u64());

    s.ctx(2, &["expand", "--path", "ui/button.ts"]); // no reason given
    let out = s.ctx(
        0,
        &["expand", "--reason", "x", "--path", "../etc/passwd", "--path", "new/file.ts", "--symbol", "nix"],
    );
    assert_eq!(out.matches("<missing>").count(), 2, "{out}");
    assert!(out.contains("path=\"new/file.ts\" lines=\"0-0\""), "planned file: {out}");
}

#[test]
fn expand_respects_budget_and_staleness() {
    let s = shop();
    s.ctx(0, &["build", "--task", "`formatReceipt`", "--budget", "700"]);
    let before = s.read(".ctx/current.json");
    let o = s.ctx_raw(&["expand", "--path", "lib/backoff.ts", "--reason", "x"], "");
    assert_eq!(o.status.code(), Some(3));
    assert_eq!(before, s.read(".ctx/current.json"), "a refused expansion changes nothing");
    assert!(s.read(".git/ctx/log.jsonl").contains("expand_refused"), "but it is on record");
    s.commit("later");
    s.ctx(2, &["expand", "--path", "ui/button.ts", "--reason", "x"]);
}

#[test]
fn auto_mode_requires_one_confirmation() {
    let s = shop();
    let draft = s.ctx(0, &["build", "--task", "`formatReceipt`", "--expand", "auto"]);
    assert!(draft.contains("state=\"draft\"") && draft.contains("ctx_expand"));
    s.ctx(0, &["expand"]);
    let done = s.ctx(0, &["show"]);
    assert!(!done.contains("draft"), "{done}");
}

#[test]
fn unknown_tasks_are_refused_with_a_hint() {
    let s = shop();
    let o = s.ctx_raw(&["build", "--task", "zzz qqq"], "");
    assert_eq!(o.status.code(), Some(4));
    assert!(String::from_utf8_lossy(&o.stderr).contains("stack trace"));
}

/// A test that shares nothing but a name with the seed may have nothing to do with it, and the
/// gate runs what is required.
#[test]
fn a_test_needs_two_signals_to_be_required() {
    let lib = "class Query:\n    def contains(self, obj):\n        return obj in self.rows\n";
    let far = "class GeomTests:\n    def test_contains(self):\n        assert make().contains(1)\n";
    let pad = "# filler\n".repeat(60);
    let s = Sandbox::new(&[
        ("app/query.py", &format!("{lib}{pad}")),
        ("tests/test_geom.py", &format!("{far}{pad}")),
    ]);
    let args = ["--path", "app/query.py#Query.contains"];
    let b = build(&s, &args);
    assert!(paths(&b, "tests").is_empty() && paths(&b, "required").is_empty());
    let hint = &b["uncertainty"][0];
    assert_eq!(hint["why"], "tests/test_geom.py may cover Query.contains, name only: not required");
    assert_eq!(hint["conf"], 400);

    let near = "from app.query import Query\n\n\ndef test_member():\n    q = Query()\n    assert not q.contains(1)\n";
    s.write("tests/test_query.py", &format!("{near}{pad}"));
    s.commit("a real test");
    let b = build(&s, &args);
    for k in ["tests", "required"] {
        assert_eq!(paths(&b, k), ["tests/test_query.py"], "{k}");
    }
}

#[test]
fn the_class_a_failing_test_exercises_comes_with_its_methods() {
    let methods: String = (0..12)
        .map(|i| format!("  step{i}(x: number) {{\n    const y = x + {i}\n    return y * 2\n  }}\n\n"))
        .collect();
    let test = "import { Router } from './router'\n\ntest('matches', () => {\n  const r = new Router()\n  expect(r['step3'](1)).toBe(8)\n})\n";
    let s = Sandbox::new(&[
        ("src/router.ts", &format!("export class Router {{\n{methods}}}\n")),
        ("src/router.test.ts", test),
    ]);
    let b = s.ctx(0, &["build", "--test", "src/router.test.ts > matches"]);
    assert!(b.contains("step3(x: number)") && b.contains("step11(x: number)"), "{b}");
}

#[test]
fn a_long_seed_is_complete_even_with_a_known_line() {
    let body: String = (0..300).map(|i| format!("    x{i} = {i}\n")).collect();
    let s = Sandbox::new(&[(
        "long.py",
        &format!("def before(): ...\n\n\ndef long():\n{body}\n\ndef after(): ...\n"),
    )]);
    let b = build(&s, &["--path", "long.py:200"]);
    let blocks: Vec<_> =
        b["blocks"].as_array().unwrap().iter().map(|x| (x["start"].as_u64(), x["end"].as_u64())).collect();
    // One block: the head of the file is close enough to be part of it.
    assert_eq!(blocks, [(Some(1), Some(304))]);
}

/// Tests get no share of their own: closer code goes first. What is required stays required.
#[test]
fn tests_compete_for_the_budget() {
    let fill = |n: usize| "    # a line that takes up some room in the bundle\n".repeat(n);
    let s = Sandbox::new(&[
        (
            "app/pay.py",
            &format!("from app.tax import tax_of\n\n\ndef settle(x):\n{}    return tax_of(x)\n", fill(30)),
        ),
        ("app/tax.py", &format!("def tax_of(x):\n{}    return x\n", fill(6))),
        (
            "tests/test_pay.py",
            &format!(
                "from app.pay import settle\n\n\ndef test_settle():\n{}    assert settle(1) == 1\n",
                fill(6)
            ),
        ),
    ]);
    let b = build(&s, &["--task", "`settle` is wrong", "--budget", "1110"]);
    assert_eq!(paths(&b, "blocks"), ["app/pay.py", "app/tax.py"]);
    assert_eq!((paths(&b, "tests").len(), paths(&b, "required")), (0, vec!["tests/test_pay.py".to_string()]));
    let b = build(&s, &["--task", "`settle` is wrong"]);
    assert_eq!(paths(&b, "tests"), ["tests/test_pay.py"]);
}
