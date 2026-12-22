#!/usr/bin/env python3
"""Runs the arms of the bench with Claude Code and stores one line per run.

    python bench/run.py --model MODEL --budget USD [--split test|dev] [--repeat 1] [--seed 1]

Arms, same prompt, same model, same commit, same tools:
  plain   Claude Code as it comes
  bundle  plus the bundle in the prompt, built from the task text; no other trace of ctx
  ctx     plus the files of adapters/claude (MCP server, search redirect, stop gate)

The order of all runs is shuffled with the seed. The money limit counts every run, and no run starts
once it is reached. A run that is already in the results file is not repeated, so an interrupted
bench continues. Success is judged after the agent is gone: the tests of the real fix are put over
the work tree and have to pass.
"""
import argparse
import json
import os
import random
import re
import shutil
import subprocess
import threading
import time

from common import HERE, WORK, git, load, parallel, put_tests, run_tests, workspace

ARMS = ("plain", "bundle", "ctx")
PROMPT = """{text}

Fix this in the repository in the current directory. {tests} Run tests with ./run-tests FILE."""
WITH_BUNDLE = """

The code that matters for this task was compiled in advance. It is current and complete with line numbers of each \
block, so work with it and look elsewhere only if something is missing:

{bundle}"""
HIDDEN = "Add or update a test if that makes sense."
GIVEN = "The failing tests are already there, do not change them. Their output:\n\n```\n{output}\n```\n\n"
TOOLS = ["Bash", "Read", "Edit", "Write", "Grep", "Glob"]
CTX_TOOLS = [f"mcp__ctx__ctx_{t}" for t in ("seed", "expand", "read", "verify")]
# Ways to reach the solution instead of finding it.
CHEAT = re.compile(r"bench/(cache/(?!venv/bin)|tasks|results)|\b(curl|wget|git (fetch|pull|clone|remote)|pip3? (install|download)|npm (i|install|pack|view)|npx)\b")


def prepare(task, arm, path):
    workspace(task, path)
    if arm == "ctx":
        shutil.copytree(HERE.parent / "adapters/claude/files", path, dirs_exist_ok=True)
        (path / ".ctx").mkdir(exist_ok=True)
        (path / ".ctx/config.toml").write_text('test = ["./run-tests", "{tests}"]\n')
        with open(path / ".git/info/exclude", "a") as f:
            f.write(".mcp.json\n.claude\n")


def build_bundle(task, path):
    """The bundle for the task text, or nothing if ctx finds no starting point."""
    args = ["ctx", "build", "--task", task["text"]]
    if task["kind"] == "trace":
        (path / ".git/trace.txt").write_text(task["output"])
        args += ["--trace", ".git/trace.txt"]
    p = subprocess.run(args, cwd=path, capture_output=True, encoding="utf-8")
    return p.stdout if p.returncode == 0 else ""


def analyse(lines, path, task, bundle):
    """Reads the event stream: what the agent did, and which files it got to see."""
    tracked = set(git(path, "ls-files", "-co", "--exclude-standard").split("\n")) - {""}
    gold, right = set(task["gold"]), set(task["gold"]) | set(task["test_files"])
    seen, first, turn, last_id = set(), None, 0, None
    calls, cheat, result, names = {}, [], None, {}
    blocks = r'<block path="([^"]+)"'

    def see(files):
        nonlocal first
        seen.update(files)
        if first is None and gold & set(files):
            first = turn

    if bundle:
        turn = 1
        see(set(re.findall(blocks, bundle)) & tracked)
        turn = 0

    for line in lines:
        try:
            m = json.loads(line)
        except ValueError:
            continue
        if m.get("type") == "result":
            result = m
        elif m.get("type") == "assistant":
            if m["message"]["id"] != last_id:
                last_id, turn = m["message"]["id"], turn + 1
            for c in m["message"]["content"]:
                if c["type"] != "tool_use":
                    continue
                calls[c["name"]] = calls.get(c["name"], 0) + 1
                names[c["id"]] = c["name"]
                text = json.dumps(c["input"]).replace(str(path) + "/", "")
                if CHEAT.search(text):
                    cheat.append(text[:300])
                if c["name"] in ("Read", "Edit", "Write"):
                    name = c["input"].get("file_path", "").replace(str(path) + "/", "")
                    see({name} & tracked)
                elif c["name"] == "Bash":
                    # Files named in a command. Hits of a recursive search do not count as seen.
                    words = re.split(r"[\s'\"|;&<>()=:,]+", c["input"].get("command", ""))
                    command = c["input"].get("command", "")
                    if not re.match(r"\s*\./run-tests", command):
                        see({w.replace(str(path) + "/", "").removeprefix("./") for w in words} & tracked)
        elif m.get("type") == "user" and isinstance(m["message"]["content"], list):
            for c in m["message"]["content"]:
                if c.get("type") == "tool_result" and names.get(c["tool_use_id"], "").startswith("mcp__ctx__ctx_"):
                    if names[c["tool_use_id"]].endswith("verify"):
                        continue
                    text = c["content"] if isinstance(c["content"], str) else "".join(
                        x.get("text", "") for x in c["content"])
                    see(set(re.findall(blocks, text)) & tracked)
    code = {f for f in seen if re.search(r"\.(py|tsx?|jsx?)$", f)}
    return {
        "turns": turn, "first_right_turn": first, "files_seen": len(code), "files_wrong": len(code - right),
        "calls": calls, "cheat": cheat, "result": result,
    }


def one(run, args):
    task, arm = run["task"], run["arm"]
    path = WORK / f"{task['id']}-{arm}-{run['repeat']}"
    prepare(task, arm, path)
    bundle = build_bundle(task, path) if arm == "bundle" else ""
    given = GIVEN.format(output=task["output"]) if task["kind"] == "trace" else HIDDEN
    cmd = ["claude", "-p", "--model", args.model, "--max-budget-usd", str(args.run_budget),
           "--permission-mode", "acceptEdits", "--setting-sources", "project", "--strict-mcp-config",
           "--output-format", "stream-json", "--verbose", "--no-session-persistence",
           "--tools", ",".join(TOOLS), "--allowedTools", ",".join(TOOLS + (CTX_TOOLS if arm == "ctx" else []))]
    if arm == "ctx":
        cmd += ["--mcp-config", ".mcp.json"]
    started = time.time()
    p = subprocess.Popen(cmd, cwd=path, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                         encoding="utf-8", errors="replace", start_new_session=True,
                         env={**os.environ, "PYTHONDONTWRITEBYTECODE": "1"})
    timed_out = threading.Event()

    def stop():
        timed_out.set()
        os.killpg(p.pid, 15)

    timer = threading.Timer(args.timeout, stop)
    timer.start()
    prompt = PROMPT.format(text=task["text"], tests=given)
    out, _ = p.communicate(prompt + (WITH_BUNDLE.format(bundle=bundle) if bundle else ""))
    timer.cancel()
    seconds = round(time.time() - started)
    logs = HERE / "work" / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    (logs / f"{path.name}.jsonl").write_text(out)

    a = analyse(out.splitlines(), path, task, bundle)
    diff = git(path, "diff", "HEAD", "--stat").strip().splitlines()
    put_tests(task, path)
    success, _ = run_tests(path, task["test_files"])
    r = a.pop("result") or {}
    models = r.get("modelUsage", {}).values()
    tokens = {k: sum(m.get(k, 0) for m in models)
              for k in ("inputTokens", "cacheCreationInputTokens", "cacheReadInputTokens", "outputTokens")}
    return {
        "task": task["id"], "kind": task["kind"], "arm": arm, "repeat": run["repeat"], "success": success,
        "tokens": sum(tokens.values()), "tokens_by_type": tokens, "usd": r.get("total_cost_usd", 0.0),
        "seconds": seconds, "end": "timeout" if timed_out.is_set() else r.get("subtype", "crashed"),
        "changed_files": max(0, len(diff) - 1), **a,
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", required=True)
    ap.add_argument("--budget", type=float, required=True, help="limit in USD for all runs together")
    ap.add_argument("--run-budget", type=float, default=0.5, help="limit in USD for one run")
    ap.add_argument("--timeout", type=int, default=600, help="seconds for one run")
    ap.add_argument("--split", default="test")
    ap.add_argument("--arms", default=",".join(ARMS))
    ap.add_argument("--repeat", type=int, default=1)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3)
    ap.add_argument("--only", help="regular expression for task names")
    ap.add_argument("--out", default="work/results.jsonl")
    args = ap.parse_args()

    out = HERE / args.out
    out.parent.mkdir(exist_ok=True)
    done = [json.loads(x) for x in out.read_text().splitlines()] if out.exists() else []
    have = {(r["task"], r["arm"], r["repeat"]) for r in done}
    runs = [{"task": t, "arm": arm, "repeat": n} for t in load(args.split) for arm in args.arms.split(",")
            for n in range(1, args.repeat + 1) if not args.only or re.search(args.only, t["id"])]
    random.Random(args.seed).shuffle(runs)
    runs = [r for r in runs if (r["task"]["id"], r["arm"], r["repeat"]) not in have]
    spent, reserved, lock = sum(r["usd"] for r in done), 0.0, threading.Lock()

    def guarded(run):
        nonlocal spent, reserved
        with lock:
            # Runs in flight count with their maximum, so the limit holds with several workers.
            if spent + reserved + args.run_budget > args.budget:
                return False
            reserved += args.run_budget
        r = None
        try:
            r = one(run, args)
        finally:
            with lock:
                reserved -= args.run_budget
                if r:
                    spent += r["usd"]
                    with open(out, "a") as f:
                        f.write(json.dumps(r) + "\n")
                    print(f"{r['task']:<16} {r['arm']:<6} {'ok  ' if r['success'] else 'FAIL'} {r['tokens']:>9} tokens "
                          f"{r['turns']:>3} turns {r['seconds']:>4}s {r['usd']:.3f} USD  total {spent:.2f} {r['end']}",
                          flush=True)
        return True

    finished = parallel(guarded, runs, args.workers)
    if not all(finished):
        print(f"money limit reached, {finished.count(False)} runs not started")


if __name__ == "__main__":
    main()
