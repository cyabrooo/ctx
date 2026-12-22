//! `ctx stats`: what the local log says about bundles, expansions and verdicts.

use crate::git::Repo;
use crate::log;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Everything between one `build` and the next. Expanding changes the bundle hash, so the order of
/// events is the only link between them.
#[derive(Default)]
struct Task {
    used: u64,
    budget: u64,
    expansions: u64,
    expanded_tokens: u64,
    foreign: u64,
    verdicts: Vec<bool>,
}

pub fn of(repo: &Repo) -> Value {
    summarize(&log::read(repo))
}

fn summarize(events: &[Value]) -> Value {
    let mut tasks: Vec<Task> = Vec::new();
    let mut kinds: BTreeMap<String, u64> = BTreeMap::new();
    let mut foreign: BTreeMap<String, u64> = BTreeMap::new();
    let (mut redirects, mut blocked, mut stop_red, mut acks) = (0u64, 0u64, 0u64, 0u64);
    for e in events {
        let n = |k: &str| e[k].as_u64().unwrap_or(0);
        let kind = e["event"].as_str().unwrap_or("");
        if kind == "build" {
            tasks.push(Task { used: n("used"), budget: n("budget"), ..Task::default() });
        }
        // The log may start in the middle of a task.
        let task = tasks.last_mut();
        match kind {
            "expand" => {
                if let Some(t) = task {
                    t.expansions += 1;
                    t.expanded_tokens += n("tokens");
                }
            }
            "foreign" => {
                if let Some(t) = task {
                    t.foreign += 1;
                }
                *foreign.entry(e["target"].as_str().unwrap_or("").to_owned()).or_default() += 1;
            }
            "verify" => {
                if let Some(t) = task {
                    t.verdicts.push(e["green"] == json!(true));
                }
                for k in e["kinds"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                    *kinds.entry(k.to_owned()).or_default() += 1;
                }
            }
            "redirect" => redirects += 1,
            "blocked" => blocked += 1,
            "stop_red" => stop_red += 1,
            "ack" => acks += 1,
            _ => {}
        }
    }
    let count = |f: &dyn Fn(&Task) -> bool| tasks.iter().filter(|t| f(t)).count();
    let mut targets: Vec<(String, u64)> = foreign.into_iter().collect();
    targets.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let foreign_total: u64 = targets.iter().map(|t| t.1).sum();
    targets.truncate(10);
    json!({
        "tasks": tasks.len(),
        "bundle_tokens_median": median(tasks.iter().map(|t| t.used).collect()),
        "budget_used_percent_median":
            median(tasks.iter().filter(|t| t.budget > 0).map(|t| t.used * 100 / t.budget).collect()),
        "tasks_expanded": count(&|t| t.expansions > 0),
        "expansions": tasks.iter().map(|t| t.expansions).sum::<u64>(),
        "expanded_tokens_median":
            median(tasks.iter().filter(|t| t.expansions > 0).map(|t| t.expanded_tokens).collect()),
        "tasks_verified": count(&|t| !t.verdicts.is_empty()),
        "green_first_time": count(&|t| t.verdicts.first() == Some(&true)),
        "green_in_the_end": count(&|t| t.verdicts.last() == Some(&true)),
        "red_reasons": kinds,
        "searches_redirected": redirects,
        "foreign_accesses": foreign_total,
        "tasks_with_foreign_access": count(&|t| t.foreign > 0),
        "foreign_top": targets.iter().map(|(t, n)| json!({"target": t, "count": n})).collect::<Vec<_>>(),
        "stops_blocked": blocked,
        "stops_given_up": stop_red,
        "invariants_acknowledged": acks,
    })
}

/// Lower median; null without data.
fn median(mut v: Vec<u64>) -> Option<u64> {
    v.sort_unstable();
    v.get(v.len().checked_sub(1)? / 2).copied()
}

pub fn text(s: &Value) -> String {
    let n = |k: &str| s[k].as_u64().map_or("-".to_owned(), |n| n.to_string());
    let mut out = format!(
        "tasks                 {}\n\
         bundle size           {} tokens, {} % of the budget (median)\n\
         expanded later        {} tasks, {} times, {} tokens (median)\n\
         verified              {} tasks, green first time {}, green in the end {}\n",
        n("tasks"),
        n("bundle_tokens_median"),
        n("budget_used_percent_median"),
        n("tasks_expanded"),
        n("expansions"),
        n("expanded_tokens_median"),
        n("tasks_verified"),
        n("green_first_time"),
        n("green_in_the_end"),
    );
    for (k, v) in s["red_reasons"].as_object().into_iter().flatten() {
        out += &format!("  red: {k:<16} {v}\n");
    }
    out += &format!(
        "outside the bundle    {} accesses in {} tasks, {} searches redirected\n",
        n("foreign_accesses"),
        n("tasks_with_foreign_access"),
        n("searches_redirected"),
    );
    for t in s["foreign_top"].as_array().into_iter().flatten() {
        let target = t["target"].as_str().unwrap_or("").escape_debug().to_string();
        out += &format!("  {:>4}  {}\n", t["count"], target.chars().take(100).collect::<String>());
    }
    out += &format!(
        "stop hook             {} blocked, {} given up while red\n\
         invariants            {} acknowledged\n",
        n("stops_blocked"),
        n("stops_given_up"),
        n("invariants_acknowledged"),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_events_by_task() {
        let events = [
            json!({"event": "verify", "green": false, "kinds": ["tests_failed"]}), // log starts mid-task
            json!({"event": "build", "used": 1000, "budget": 4000}),
            json!({"event": "redirect", "target": "grep x"}),
            json!({"event": "foreign", "target": "grep x"}),
            json!({"event": "expand", "tokens": 50}),
            json!({"event": "verify", "green": false, "kinds": ["outside_bundle", "tests_failed"]}),
            json!({"event": "blocked"}),
            json!({"event": "verify", "green": true, "kinds": []}),
            json!({"event": "build", "used": 3000, "budget": 4000}),
            json!({"event": "verify", "green": true, "kinds": []}),
            json!({"event": "build", "used": 2000, "budget": 4000}),
        ];
        let s = summarize(&events);
        assert_eq!((&s["tasks"], &s["bundle_tokens_median"]), (&json!(3), &json!(2000)));
        assert_eq!((&s["tasks_verified"], &s["green_first_time"]), (&json!(2), &json!(1)));
        assert_eq!(s["green_in_the_end"], json!(2));
        assert_eq!(s["red_reasons"], json!({"outside_bundle": 1, "tests_failed": 2}));
        assert_eq!((&s["foreign_accesses"], &s["searches_redirected"]), (&json!(1), &json!(1)));
        assert!(text(&s).contains("2 tasks, green first time 1, green in the end 2"), "{}", text(&s));
    }

    #[test]
    fn works_without_a_log() {
        let s = summarize(&[]);
        assert_eq!(s["bundle_tokens_median"], Value::Null);
        assert!(text(&s).contains("bundle size           - tokens"));
    }
}
