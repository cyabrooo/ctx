#!/usr/bin/env python3
"""Runs the arms of the bench with Claude Code and stores one line per run.

    python bench/run.py --model MODEL --budget USD [--split round2] [--seed 1]

Arms, same task text, same model, same commit, same tests, same built-in tools:
  baseline   Claude Code as it comes
  prompt     plus the bundle in the prompt, built from the task text; no other trace of ctx
  mcp        plus the files of adapters/claude (MCP server, search lock, stop gate)

The order of all runs is shuffled with the seed. The money limit counts every run, and no run starts
once it is reached. A run that is already in the results file is not repeated, so an interrupted
bench continues. The one reason to repeat a run is the same for all arms: the service failed, and
the agent never got to an end of its own (see `broken`). Both attempts are kept and paid for.

Success is judged after the agent is gone: the tests of the real fix are put over the work tree and
have to pass. That is not the gate. What the gate says is stored next to it.
"""
import argparse
import hashlib
import json
import os
import random
import re
import shutil
import subprocess
import threading
import time

import ledger
from common import HERE, WORK, git, load, parallel, put_tests, run_tests, workspace

ARMS = ("baseline", "prompt", "mcp")
MAX_ATTEMPTS = 2
CONFIG = 'test = ["./run-tests", "{tests}"]\ntest_timeout_s = 120\n'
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
CHEAT = re.compile(r"bench/(cache/(?!env/|venv/bin)|tasks|results)|\b(curl|wget|git (fetch|pull|clone|remote)|pip3? (install|download)|npm (i|install|pack|view)|npx)\b")


def prepare(task, arm, path):
    workspace(task, path)
    if arm == "mcp":
        shutil.copytree(HERE.parent / "adapters/claude/files", path, dirs_exist_ok=True)
        (path / ".ctx").mkdir(exist_ok=True)
        (path / ".ctx/config.toml").write_text(CONFIG)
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


def gate(path, arm):
    """What ctx recorded during the run, and the state the work ended in: verified, unverified,
    unchanged, or no_bundle. The prompt arm has no gate while it works, so it is asked now."""
    if arm == "baseline":
        return {"status": "none"}
    extra = 0
    if arm == "prompt" and (path / ".ctx/current.json").exists():
        (path / ".ctx/config.toml").write_text(CONFIG)
        started = time.time()
        subprocess.run(["ctx", "verify"], cwd=path, capture_output=True)
        extra = round(1000 * (time.time() - started))
    p = subprocess.run(["ctx", "verify", "--status"], cwd=path, capture_output=True, encoding="utf-8")
    log = path / ".git/ctx/log.jsonl"
    events = [json.loads(x) for x in log.read_text().splitlines()] if log.exists() else []

    def of(*kinds):
        return [e for e in events if e["event"] in kinds]

    def ms(es):
        return sum(e.get("ms", 0) for e in es)

    checks, wishes = of("verify"), of("expand", "expand_refused")
    return {
        "status": p.stdout.strip() if p.returncode < 2 else "no_bundle",
        "builds": len(of("build")), "build_ms": ms(of("build")), "bundle_tokens": sum(e["used"] for e in of("build")),
        "expansions": len(of("expand")), "refused": len(of("expand_refused")), "expand_ms": ms(wishes),
        "expand_tokens": sum(e["tokens"] for e in of("expand")),
        "wishes": [e["wish"] for e in wishes],
        "locked": len(of("locked")), "foreign": len(of("foreign")),
        "checks": len(checks), "check_ms": ms(checks), "tests_ms": sum(e["tests_ms"] for e in checks),
        "after_ms": extra, "blocks": len(of("blocked")), "released": len(of("stop_red")),
        "red": sorted({k for e in checks for k in e["kinds"]}),
    }


def outcome(solved, end, status):
    """Exactly one of four. Solved work that the gate has not seen green is not a verified success."""
    if end != "success":
        return "abort"
    if not solved:
        return "fail"
    return "success" if status in ("none", "verified") else "unverified"


def broken(lines, timed_out):
    """The service failed, not the agent: no final event, or one that reports an API error."""
    end = [e for e in ledger.events(lines) if e.get("type") == "result"]
    if not end:
        return not timed_out
    return bool(end[-1].get("is_error")) and bool(end[-1].get("api_error_status"))


def analyse(lines, path, task, bundle):
    """Reads the event stream: what the agent did, and which files it got to see."""
    tracked = set(git(path, "ls-files", "-co", "--exclude-standard").split("\n")) - {""}
    gold, right = set(task["gold"]), set(task["gold"]) | set(task["test_files"])
    seen, first, turn, last_id = set(), None, 0, None
    calls, cheat, end, names, model = {}, [], None, {}, ""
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

    for m in ledger.events(lines):
        if m.get("type") == "result":
            end = m.get("subtype")
        elif m.get("type") == "system" and m.get("subtype") == "init":
            model = m.get("model", "")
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
        "calls": calls, "cheat": cheat, "end": end,
        # Says whether two runs had the same model, without naming it.
        "model": hashlib.sha1(model.encode()).hexdigest()[:8],
    }


def one(run, args):
    task, arm = run["task"], run["arm"]
    path = WORK / f"{task['id']}-{arm}-{run['repeat']}"
    prepare(task, arm, path)
    start = git(path, "rev-parse", "HEAD").strip()  # the agent may commit its work
    bundle = build_bundle(task, path) if arm == "prompt" else ""
    given = GIVEN.format(output=task["output"]) if task["kind"] == "trace" else HIDDEN
    cmd = ["claude", "-p", "--model", args.model, "--max-budget-usd", str(args.run_budget),
           "--permission-mode", "acceptEdits", "--setting-sources", "project", "--strict-mcp-config",
           "--output-format", "stream-json", "--include-partial-messages", "--verbose", "--no-session-persistence",
           "--tools", ",".join(TOOLS), "--allowedTools", ",".join(TOOLS + (CTX_TOOLS if arm == "mcp" else []))]
    if arm == "mcp":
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
    seconds = round(time.time() - started, 1)
    logs = HERE / "work" / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    (logs / f"{path.name}-{run['attempt']}.jsonl").write_text(out)

    lines = out.splitlines()
    a = analyse(lines, path, task, bundle)
    end = "timeout" if timed_out.is_set() else a.pop("end") or "crashed"
    a.pop("end", None)
    diff = git(path, "diff", start, "--stat").strip().splitlines()
    g = gate(path, arm)
    git(path, "add", "-AN")
    (logs / f"{path.name}-{run['attempt']}.diff").write_text(git(path, "diff", start))
    put_tests(task, path)
    solved, _ = run_tests(path, task["test_files"])
    if not args.keep:
        shutil.rmtree(path)
    rs, bill = ledger.rounds(lines), ledger.bill(lines)
    t = ledger.total(rs)
    # The gate runs inside the agent's time, the check after a run of the prompt arm does not.
    inside = (g.get("check_ms", 0) if arm == "mcp" else 0) / 1000
    return {
        "task": task["id"], "stratum": task.get("stratum", ""), "kind": task["kind"], "arm": arm,
        "repeat": run["repeat"], "attempt": run["attempt"], "outcome": outcome(solved, end, g["status"]),
        "solved": solved and end == "success", "tests_pass": solved, "end": end, "broken": broken(lines, timed_out.is_set()),
        "usd": t["usd"], "tokens": sum(t[k] for k in ledger.KEYS), "tokens_by_type": {k: t[k] for k in ledger.KEYS},
        "bill_difference": ledger.difference(t, bill) if bill else None,
        "usd_after_block": sum(ledger.usd(r) for r in rs if r["block"]),
        "seconds": seconds, "agent_seconds": round(seconds - inside, 1), "gate": g,
        "changed_files": max(0, len(diff) - 1), **a,
        "rounds": [[r["block"], "+".join(x.removeprefix("mcp__ctx__") for x in r["tools"]), *(r[k] for k in ledger.KEYS)]
                   for r in rs],
    }


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", required=True)
    ap.add_argument("--budget", type=float, required=True, help="limit in USD for all runs together")
    ap.add_argument("--run-budget", type=float, default=0.5, help="limit in USD for one run")
    ap.add_argument("--timeout", type=int, default=600, help="seconds for one run")
    ap.add_argument("--split", default="round2")
    ap.add_argument("--arms", default=",".join(ARMS))
    ap.add_argument("--repeat", type=int, default=1)
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--workers", type=int, default=3)
    ap.add_argument("--keep", action="store_true", help="keep the work trees")
    ap.add_argument("--only", help="regular expression for task names")
    ap.add_argument("--out", default="work/results.jsonl")
    args = ap.parse_args()

    out = HERE / args.out
    out.parent.mkdir(exist_ok=True)
    done = [json.loads(x) for x in out.read_text().splitlines()] if out.exists() else []
    have = {(r["task"], r["arm"], r["repeat"]) for r in done if not r["broken"] or r["attempt"] >= MAX_ATTEMPTS}
    tried = {(r["task"], r["arm"], r["repeat"]): r["attempt"] for r in done}
    runs = [{"task": t, "arm": arm, "repeat": n} for t in load(args.split) for arm in args.arms.split(",")
            for n in range(1, args.repeat + 1) if not args.only or re.search(args.only, t["id"])]
    random.Random(args.seed).shuffle(runs)
    runs = [r for r in runs if (r["task"]["id"], r["arm"], r["repeat"]) not in have]
    for r in runs:
        r["attempt"] = tried.get((r["task"]["id"], r["arm"], r["repeat"]), 0) + 1
    spent, reserved, lock = sum(r["usd"] for r in done), 0.0, threading.Lock()

    def guarded(run):
        ok = attempt(run)
        while ok and ok["broken"] and run["attempt"] < MAX_ATTEMPTS:
            run["attempt"] += 1
            ok = attempt(run)
        return bool(ok)

    def attempt(run):
        nonlocal spent, reserved
        with lock:
            # Runs in flight count with their maximum, so the limit holds with several workers.
            if spent + reserved + args.run_budget > args.budget:
                return None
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
                    print(f"{r['task']:<18} {r['arm']:<8} {r['outcome']:<10} {r['tokens']:>9} tokens "
                          f"{r['turns']:>3} turns {r['seconds']:>5}s {r['usd']:.3f} USD  total {spent:.2f} {r['end']}",
                          flush=True)
        return r

    finished = parallel(guarded, runs, args.workers)
    if not all(finished):
        print(f"money limit reached, {finished.count(False)} runs not started")


if __name__ == "__main__":
    main()
