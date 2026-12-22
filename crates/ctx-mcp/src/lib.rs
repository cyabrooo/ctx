//! MCP server over stdio: one JSON message per line, nothing else on stdout.
//!
//! Speaks the stateless protocol (2026-07-28: every request carries its version) and the
//! older handshake with `initialize`, because clients of both kinds are in use.

mod tools;

use anyhow::Result;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;

const MODERN: &str = "2026-07-28";
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const META_VERSION: &str = "io.modelcontextprotocol/protocolVersion";
const META_CAPABILITIES: &str = "io.modelcontextprotocol/clientCapabilities";
const META_SERVER: &str = "io.modelcontextprotocol/serverInfo";

const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
const UNSUPPORTED_VERSION: i64 = -32022;

const INSTRUCTIONS: &str = "Before you change code, call ctx_seed once with the task, any stack trace and any \
failing test. It returns the relevant code, its callers and its tests, so do not search or read files first. \
If something is missing, call ctx_expand with a reason; the same applies to files you want to create or change \
outside the bundle.";
const CHECK_YOURSELF: &str =
    " When you are done, call ctx_verify. The work is finished when it reports GREEN.";
const CHECK_BY_HOOK: &str =
    " When you stop, the result is checked automatically; there is no need to call ctx_verify.";

/// Where and how a server runs.
#[derive(Clone, Copy)]
pub struct Options<'a> {
    pub dir: &'a Path,
    /// The agent has a stop hook that runs the gate, so asking for it would only cost a round.
    pub gate_hook: bool,
}

struct Failure {
    code: i64,
    message: String,
    data: Option<Value>,
}

impl Failure {
    fn new(code: i64, message: impl Into<String>) -> Failure {
        Failure { code, message: message.into(), data: None }
    }
}

/// Serves until the client closes the input.
pub fn serve(opts: Options, mut input: impl BufRead, mut output: impl Write) -> Result<()> {
    let mut line = Vec::new();
    loop {
        line.clear();
        if input.read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        if let Some(answer) = handle(opts, &line) {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
}

fn handle(opts: Options, line: &[u8]) -> Option<Value> {
    let msg: Value = match serde_json::from_slice(line) {
        Ok(m) => m,
        Err(e) => return Some(error(Value::Null, Failure::new(PARSE_ERROR, e.to_string()))),
    };
    let id = msg.get("id").cloned();
    let Some(method) = msg["method"].as_str() else {
        // Answers to requests are not expected, because this server never sends any.
        let is_answer = msg.get("result").is_some() || msg.get("error").is_some();
        let bad = Failure::new(INVALID_REQUEST, "expected a single JSON-RPC request");
        return (!is_answer).then(|| error(id.unwrap_or(Value::Null), bad));
    };
    let id = id?; // a notification; none of them needs a reaction
    Some(match call(opts, method, &msg["params"]) {
        Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
        Err(f) => error(id, f),
    })
}

fn error(id: Value, f: Failure) -> Value {
    let mut e = json!({"code": f.code, "message": f.message});
    if let Some(d) = f.data {
        e["data"] = d;
    }
    json!({"jsonrpc": "2.0", "id": id, "error": e})
}

fn call(opts: Options, method: &str, params: &Value) -> Result<Value, Failure> {
    let version = params["_meta"][META_VERSION].as_str();
    if let Some(v) = version {
        if v != MODERN {
            return Err(Failure {
                data: Some(json!({"supported": [MODERN], "requested": v})),
                ..Failure::new(UNSUPPORTED_VERSION, "unsupported protocol version")
            });
        }
        if !params["_meta"][META_CAPABILITIES].is_object() {
            return Err(Failure::new(INVALID_PARAMS, format!("_meta lacks {META_CAPABILITIES}")));
        }
    }
    let server = json!({"name": "ctx", "version": env!("CARGO_PKG_VERSION")});
    let capabilities = json!({"tools": {}});
    let instructions =
        format!("{INSTRUCTIONS}{}", if opts.gate_hook { CHECK_BY_HOOK } else { CHECK_YOURSELF });
    let mut result = match method {
        "server/discover" if version.is_none() => {
            return Err(Failure::new(INVALID_PARAMS, format!("_meta lacks {META_VERSION}")));
        }
        "server/discover" => json!({
            "supportedVersions": [MODERN], "capabilities": capabilities, "instructions": instructions,
            "ttlMs": 3_600_000, "cacheScope": "public",
        }),
        "initialize" if version.is_none() => {
            let wanted = params["protocolVersion"].as_str().unwrap_or_default();
            let agreed = LEGACY.iter().find(|v| **v == wanted).unwrap_or(&LEGACY[0]);
            return Ok(json!({
                "protocolVersion": agreed, "capabilities": capabilities, "serverInfo": server,
                "instructions": instructions,
            }));
        }
        "ping" if version.is_none() => return Ok(json!({})),
        "tools/list" => {
            let mut r = json!({"tools": tools::list(opts.gate_hook)});
            if version.is_some() {
                (r["ttlMs"], r["cacheScope"]) = (json!(3_600_000), json!("public"));
            }
            r
        }
        "tools/call" => {
            let name = params["name"].as_str().unwrap_or_default();
            let (text, failed) = match tools::call(opts.dir, name, &params["arguments"]) {
                None => return Err(Failure::new(INVALID_PARAMS, format!("unknown tool: {name}"))),
                Some(Ok(text)) => (text, false),
                Some(Err(e)) => (format!("{e:#}"), true),
            };
            json!({"content": [{"type": "text", "text": text}], "isError": failed})
        }
        _ => return Err(Failure::new(METHOD_NOT_FOUND, format!("unknown method: {method}"))),
    };
    if version.is_some() {
        result["resultType"] = json!("complete");
        result["_meta"] = json!({ META_SERVER: server });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(lines: &str) -> Vec<Value> {
        let mut out = Vec::new();
        serve(Options { dir: Path::new("/nonexistent"), gate_hook: false }, lines.as_bytes(), &mut out)
            .unwrap();
        String::from_utf8(out).unwrap().lines().map(|l| serde_json::from_str(l).unwrap()).collect()
    }

    fn modern(method: &str, version: &str) -> String {
        json!({"jsonrpc": "2.0", "id": 1, "method": method,
               "params": {"_meta": {META_VERSION: version, META_CAPABILITIES: {}}}})
        .to_string()
    }

    #[test]
    fn stateless_protocol() {
        let r = &ask(&modern("server/discover", MODERN))[0]["result"];
        assert_eq!(r["supportedVersions"], json!([MODERN]));
        assert_eq!((&r["resultType"], &r["cacheScope"]), (&json!("complete"), &json!("public")));
        assert_eq!(r["_meta"][META_SERVER]["name"], "ctx");
        let r = &ask(&modern("tools/list", MODERN))[0]["result"];
        let names: Vec<&str> =
            r["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["ctx_seed", "ctx_expand", "ctx_read", "ctx_verify"]);
        assert!(r["ttlMs"].is_u64());

        let e = &ask(&modern("tools/list", "2030-01-01"))[0]["error"];
        assert_eq!(e["code"], UNSUPPORTED_VERSION);
        assert_eq!(e["data"], json!({"supported": [MODERN], "requested": "2030-01-01"}));
        assert_eq!(ask(&modern("ping", MODERN))[0]["error"]["code"], METHOD_NOT_FOUND);
    }

    #[test]
    fn handshake_protocol() {
        let init = |v: &str| {
            let m = json!({"jsonrpc": "2.0", "id": "a", "method": "initialize", "params": {"protocolVersion": v}});
            ask(&m.to_string())[0]["result"].clone()
        };
        assert_eq!(init("2025-06-18")["protocolVersion"], "2025-06-18");
        assert_eq!(init("1999-01-01")["protocolVersion"], LEGACY[0]);
        assert!(init("2025-06-18").get("resultType").is_none());
    }

    #[test]
    fn malformed_input_does_not_stop_the_server() {
        let r = ask(
            "{oops\n\n[]\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\"}\n{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\"}\n",
        );
        assert_eq!(r[0]["error"]["code"], PARSE_ERROR);
        assert_eq!(r[1]["error"]["code"], INVALID_REQUEST);
        assert_eq!(r[2], json!({"jsonrpc": "2.0", "id": 7, "result": {}}));
        assert_eq!(r.len(), 3);
    }
}
