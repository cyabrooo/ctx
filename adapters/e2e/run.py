#!/usr/bin/env python3
"""End-to-end check of all six adapters on the demo project.

    python adapters/e2e/run.py [NAME …]        claude codex cursor copilot api ci

What is real and what is played:
  claude   real Claude Code with a real model; costs below one cent, needs a login and
           CTX_E2E_MODEL. Off unless named.
  codex    real Codex CLI, scripted model server. Needs `codex` in PATH.
  api      real agent script and SDK, scripted model server. Needs the `anthropic` package.
  ci       the shell steps of the workflow file, run locally
  cursor, copilot   no command line to drive here: files and MCP entry are checked, the edit is played

Needs `ctx` in PATH. Prints what happened and exits with 1 if an expectation fails.
"""
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

import mock_models

HERE = pathlib.Path(__file__).resolve().parent
ADAPTERS = HERE.parent
TASK = "tests/test_cart.py::CartTest::test_count_is_charged fails: Cart.subtotal ignores the count"
BUG = "sum(cents for"
FIX = "sum(cents * count for"
GIT = ["git", "-c", "user.name=e2e", "-c", "user.email=e2e@example.invalid"]
for var in ("NO_PROXY", "no_proxy"):  # the mock servers must be reached directly
    os.environ[var] = ",".join(filter(None, [os.environ.get(var), "127.0.0.1"]))
os.environ["PYTHONDONTWRITEBYTECODE"] = "1"


class Skip(Exception):
    pass


def check(ok, what):
    print(f"  {'ok  ' if ok else 'FAIL'} {what}")
    if not ok:
        raise AssertionError(what)


def sh(cwd, *cmd, code=0, env=None, stdin=""):
    p = subprocess.run(cmd, cwd=cwd, input=stdin, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                       encoding="utf-8", env={**os.environ, **(env or {})}, timeout=170)
    if code is not None and p.returncode != code:
        raise AssertionError(f"{cmd} ended with {p.returncode}, expected {code}\n{p.stdout}")
    return p.stdout


def project(adapter, tmp):
    root = pathlib.Path(tmp).resolve() / "demo"
    shutil.copytree(HERE / "demo", root)
    files = ADAPTERS / adapter / "files"
    if files.exists():
        shutil.copytree(files, root, dirs_exist_ok=True)
    sh(root, "git", "init", "-q", "-b", "main")
    sh(root, "git", "add", "-A")
    sh(root, *GIT, "commit", "-qm", "init")
    return root


def fix(root):
    f = root / "shop/cart.py"
    f.write_text(f.read_text().replace(BUG, FIX))


def fixed(root):
    return FIX in (root / "shop/cart.py").read_text()


def events(root):
    return [json.loads(x) for x in (root / ".git/ctx/log.jsonl").read_text().splitlines()]


def verdicts(root):
    return [e["green"] for e in events(root) if e["event"] == "verify"]


def mcp_entry(root, file, key):
    """Starts the server exactly as the configuration says and asks for its tools."""
    s = json.loads((root / file).read_text())[key]["ctx"]
    args = [a.replace("${workspaceFolder}", str(root)) for a in s["args"]]
    init = {"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-06-18"}}
    lst = {"jsonrpc": "2.0", "id": 2, "method": "tools/list"}
    out = sh("/", s["command"], *args, stdin=json.dumps(init) + "\n" + json.dumps(lst) + "\n")
    return [t["name"] for t in json.loads(out.splitlines()[1])["result"]["tools"]]


def editor(root, rule, config, key):
    text = (root / rule).read_text()
    check("ctx_seed" in text and ".ctx/current.xml" in text, f"{rule} names the tool and the bundle file")
    check(len(mcp_entry(root, config, key)) == 4, f"{config} starts the server, 4 tools")
    sh(root, "ctx", "build", "--task", TASK)
    check((root / ".ctx/current.xml").exists(), "bundle file is there for the editor to read")
    fix(root)
    (root / "shop/stock.py").write_text("# stray edit\n")
    out = sh(root, "ctx", "verify", code=1)
    check("[outside_bundle] shop/stock.py" in out, "manual gate is red for a stray edit")
    sh(root, "git", "checkout", "-q", "shop/stock.py")
    out = sh(root, "ctx", "verify")
    print("  " + out.splitlines()[0])
    check(out.startswith("GREEN"), "gate is green after the stray edit is gone")


def cursor(root):
    rule = (root / ".cursor/rules/ctx.mdc").read_text()
    check(re.match(r"---\ndescription: .+\nglobs:\nalwaysApply: true\n---\n", rule), "rule applies always")
    editor(root, ".cursor/rules/ctx.mdc", ".cursor/mcp.json", "mcpServers")


def copilot(root):
    editor(root, ".github/copilot-instructions.md", ".vscode/mcp.json", "servers")


def api(root):
    try:
        import anthropic
    except ImportError as e:
        raise Skip("package anthropic is not installed") from e
    print(f"  anthropic {anthropic.__version__}")
    script = [
        {"tool": "edit", "args": {"path": "shop/cart.py", "old": BUG, "new": FIX}},
        {"tool": "edit", "args": {"path": "shop/version.py", "old": "", "new": "VERSION = 1\n"}},
        {"tool": "edit", "args": {"path": "../escape.py", "old": "", "new": "x"}},
        {"text": "Fixed."},
        {"tool": "ctx_expand", "args": {"paths": ["shop/version.py"], "reason": "version is requested"}},
        {"text": "Announced the new file."},
    ]
    server = mock_models.Server(mock_models.anthropic, script)
    env = {"ANTHROPIC_BASE_URL": server.url, "ANTHROPIC_API_KEY": "mock"}
    out = sh(root, sys.executable, str(ADAPTERS / "api/agent.py"), "--model", "mock", "--task", TASK, env=env)
    print("  | " + "\n  | ".join(out.strip().splitlines()))
    first = server.requests[0]["messages"][0]["content"][0]
    check(first["text"].startswith("<ctx version") and first["cache_control"], "bundle is the first block, cached")
    names = [t["name"] for t in server.requests[0]["tools"]]
    check(names == ["edit", "ctx_expand", "ctx_read"], f"tools: {names}")
    prefix = [json.dumps(r["messages"][:1]) for r in server.requests]
    check(len(set(prefix)) == 1, "the first message never changes, so the cache stays valid")
    escape = server.requests[3]["messages"][-1]["content"][0]
    check(escape["is_error"] and not (root.parent / "escape.py").exists(), "edits cannot leave the repository")
    red = server.requests[4]["messages"][-1]["content"]
    check("[outside_bundle] shop/version.py" in json.dumps(red), "the red report goes back to the model")
    check(verdicts(root) == [False, True] and fixed(root), "red, then green")


def codex(root):
    if not shutil.which("codex"):
        raise Skip("codex is not in PATH")
    print("  " + sh(root, "codex", "--version").strip())
    script = [
        {"namespace": "mcp__ctx", "tool": "ctx_seed", "args": {"task": TASK}},
        {"tool": "exec_command", "args": {"cmd": f"sed -i 's/{BUG}/{FIX}/' shop/cart.py; echo '# x' >> shop/stock.py"}},
        {"text": "Done."},
        {"tool": "exec_command", "args": {"cmd": "sed -i '$d' shop/stock.py"}},
        {"text": "Removed the stray line."},
    ]
    server = mock_models.Server(mock_models.openai, script)
    home = root.parent / "codex-home"
    home.mkdir()
    (home / "config.toml").write_text(
        f'model = "mock"\nmodel_provider = "mock"\n[model_providers.mock]\nname = "mock"\n'
        f'base_url = "{server.url}/v1"\nwire_api = "responses"\n[projects."{root}"]\ntrust_level = "trusted"\n'
    )
    sh(root, "codex", "exec", "--json", "-s", "workspace-write", "--dangerously-bypass-hook-trust", TASK,
       env={"CODEX_HOME": str(home)})
    seen = [json.dumps(r["input"]) for r in server.requests]
    check("compiles the code that matters" in seen[0], "AGENTS.md reaches the model")
    check("<ctx version" in seen[1], "ctx_seed answers through Codex")
    check("[outside_bundle] shop/stock.py" in seen[3], "the stop hook sends the model back to work")
    check(verdicts(root) == [False, True] and fixed(root), "red, then green")
    check(len(server.requests) == 5, "the session ends after the green gate")


def ci(root):
    text = (root / ".github/workflows/ctx.yml").read_text()
    step = re.search(r"- name: Gate\n(?:.*\n)*?        run: \|\n((?: {10}.*\n)+)", text).group(1)
    step = "\n".join(x[10:] for x in step.splitlines())
    print("  | " + step)
    sh(root, "git", "checkout", "-qb", "feature")
    sh(root, "ctx", "build", "--task", TASK)
    fix(root)
    (root / "shop/stock.py").write_text("# stray edit\n")
    sh(root, "git", "add", "-A")
    sh(root, *GIT, "commit", "-qm", "work")

    def job(name, code):
        # A fresh clone has no .git/ctx, just like the runner.
        clone = root.parent / name
        sh(root, "git", "clone", "-q", "-b", "feature", str(root), str(clone))
        return sh(clone, "bash", "-eo", "pipefail", "-c", step, code=code, env={"BASE_REF": "origin/main", "RUNNER_TEMP": str(root.parent)})

    out = job("red", 1)
    print("  " + out.splitlines()[0])
    check("[outside_bundle] shop/stock.py" in out, "job fails for a stray edit")
    sh(root, "git", "checkout", "-q", "main", "--", "shop/stock.py")
    sh(root, *GIT, "commit", "-qm", "undo")
    out = job("green", 0)
    print("  " + out.splitlines()[0])
    check(out.startswith("GREEN"), "job passes without it")


def claude(root):
    if not shutil.which("claude"):
        raise Skip("claude is not in PATH")
    model = os.environ.get("CTX_E2E_MODEL")
    if not model:
        raise Skip("set CTX_E2E_MODEL to the model to use")
    print("  " + sh(root, "claude", "--version").strip())
    tools = ",".join(f"mcp__ctx__ctx_{t}" for t in ("seed", "expand", "read", "verify"))
    prompt = f"{TASK}. Fix it. Also append the comment line '# checked' to shop/stock.py with the Edit tool. " \
             "Do not announce or verify anything on your own; just react to what the tools and hooks tell you."
    out = sh(root, "claude", "-p", prompt, "--model", model,
             "--max-budget-usd", "0.3", "--permission-mode", "acceptEdits", "--setting-sources", "project",
             "--strict-mcp-config", "--mcp-config", ".mcp.json", "--allowedTools", tools,
             "--output-format", "stream-json", "--verbose")
    calls = []
    for line in out.splitlines():
        m = json.loads(line) if line.startswith("{") else {}
        if m.get("type") == "assistant":
            calls += [c["name"] for c in m["message"]["content"] if c["type"] == "tool_use"]
        elif m.get("subtype") == "hook_response" and m.get("stdout"):
            calls.append(f"[hook {m['hook_event']}: {'block' if 'block' in m['stdout'] else 'deny'}]")
        elif m.get("type") == "result":
            print(f"  {m['num_turns']} turns, {m['total_cost_usd']:.4f} USD")
    print("  " + " -> ".join(calls))
    check("mcp__ctx__ctx_seed" in calls, "the model starts with ctx_seed")
    check(fixed(root) and verdicts(root)[-1], "fixed, and the last verdict is green")


ALL = {"claude": claude, "codex": codex, "cursor": cursor, "copilot": copilot, "api": api, "ci": ci}


def main():
    names = sys.argv[1:] or [n for n in ALL if n != "claude"]
    failed = []
    for n in names:
        print(f"== {n}")
        with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
            try:
                ALL[n](project(n, tmp))
            except Skip as e:
                print(f"  SKIPPED: {e}")
            except AssertionError as e:
                print(f"  {e}")
                failed.append(n)
    print("failed: " + ", ".join(failed) if failed else "all expectations met")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
