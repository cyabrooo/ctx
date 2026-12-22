use anyhow::{Context, Result, bail};
use ctx_core::bundle::Expansion;
use ctx_core::git::Repo;
use ctx_core::ops;
use ctx_core::seeds::Request;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::path::Path;

/// The order is fixed: clients cache the list, and prompts that contain it.
pub fn list(gate_hook: bool) -> Value {
    let verify = if gate_hook {
        "Checks all changes against the bundle and runs the tests. Runs by itself when you stop."
    } else {
        "Checks all changes against the bundle and runs the tests. RED means not done: fix what it lists and call it again."
    };
    let strings = |d: &str| json!({"type": "array", "items": {"type": "string"}, "description": d});
    let string = |d: &str| json!({"type": "string", "description": d});
    let object = |props: Value, required: &[&str]| json!({"type": "object", "properties": props, "required": required, "additionalProperties": false});
    json!([
        {
            "name": "ctx_seed",
            "title": "Compile context for a task",
            "description": "Call this first for every task that changes code. Returns the relevant code with callers, \
    tests, invariants and open uncertainties inside a fixed token budget. Replaces searching and reading files.",
            "inputSchema": object(json!({
                "task": string("The task in the user's words, including names of files, functions and error messages"),
                "trace": string("Stack trace or test output, verbatim"),
                "failing_tests": strings("path, path::name or \"path > title\""),
                "paths": strings("Known relevant places: path, path:line or path#symbol"),
                "budget": {"type": "integer", "minimum": 1, "description": "Token budget; omit for the project default"},
                "expand": {"type": "string", "enum": ["sharp", "auto"],
                           "description": "auto returns a draft that must be confirmed with ctx_expand"},
            }), &["task"]),
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "ctx_expand",
            "title": "Add code to the bundle",
            "description": "Adds code to the current bundle and returns only the addition. Also announces files you are \
    about to create or need to change outside the bundle. Without paths and symbols it confirms a draft.",
            "inputSchema": object(json!({
                "paths": strings("path, path:10-20, or the path of a new file"),
                "symbols": strings("Class.method, function or path#symbol"),
                "reason": string("Why the task needs it"),
            }), &["reason"]),
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
        {
            "name": "ctx_read",
            "title": "Read code of the bundle again",
            "description": "Current text of code in the bundle, with line numbers, for example after an edit.",
            "inputSchema": object(json!({
                "place": string("path, path:10-20 or path#symbol"),
            }), &["place"]),
            "annotations": {"readOnlyHint": true, "openWorldHint": false},
        },
        {
            "name": "ctx_verify",
            "title": "Check the finished work",
            "description": verify,
            "inputSchema": object(json!({
                "base": string("Commit the bundle was built at, only if you have already committed the work"),
            }), &[]),
            "annotations": {"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true, "openWorldHint": false},
        },
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seed {
    task: String,
    #[serde(default)]
    trace: String,
    #[serde(default)]
    failing_tests: Vec<String>,
    #[serde(default)]
    paths: Vec<String>,
    budget: Option<u32>,
    #[serde(default)]
    expand: Mode,
}

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Mode {
    #[default]
    Sharp,
    Auto,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Expand {
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    symbols: Vec<String>,
    reason: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    place: String,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verify {
    base: Option<String>,
}

/// `None` for an unknown tool. Everything else that goes wrong is for the model to read.
pub fn call(dir: &Path, name: &str, args: &Value) -> Option<Result<String>> {
    let run: fn(&Path, &Value) -> Result<String> = match name {
        "ctx_seed" => seed,
        "ctx_expand" => expand,
        "ctx_read" => read,
        "ctx_verify" => verify,
        _ => return None,
    };
    Some(run(dir, args))
}

fn parse<T: DeserializeOwned>(args: &Value) -> Result<T> {
    let args = if args.is_null() { json!({}) } else { args.clone() };
    serde_json::from_value(args).context("invalid arguments")
}

fn seed(dir: &Path, args: &Value) -> Result<String> {
    let a: Seed = parse(args)?;
    let repo = Repo::open(dir)?;
    let req = Request {
        task: a.task,
        trace: a.trace,
        failing_tests: a.failing_tests,
        paths: a.paths,
        no_seed_body: false,
    };
    let b = ops::build(&repo, &req, a.budget, a.expand == Mode::Auto)?;
    Ok(ops::render(&repo, &b))
}

fn expand(dir: &Path, args: &Value) -> Result<String> {
    let a: Expand = parse(args)?;
    let repo = Repo::open(dir)?;
    let (b, added) = ops::expand(&repo, Expansion { reason: a.reason, paths: a.paths, symbols: a.symbols })?;
    if added.blocks.is_empty() && !added.missing.is_empty() {
        bail!("{}", ops::render_added(&repo, &added));
    }
    Ok(format!("{}{} of {} tokens used\n", ops::render_added(&repo, &added), b.used, b.budget))
}

fn read(dir: &Path, args: &Value) -> Result<String> {
    let a: Read = parse(args)?;
    ops::read(&Repo::open(dir)?, &a.place)
}

fn verify(dir: &Path, args: &Value) -> Result<String> {
    let a: Verify = parse(args)?;
    let opts = ctx_verify::Options { base: a.base, skip_tests: false };
    Ok(ctx_verify::verify(&Repo::open(dir)?, &opts)?.text())
}
