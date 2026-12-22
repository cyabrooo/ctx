#!/usr/bin/env python3
"""Judges the saved changes of each run once more, by one rule for all arms. No model.

    python bench/judge.py [work/round2.jsonl] > results/round2/runs.jsonl

The runner puts the tests of the real fix over the agent's work tree. If the agent added a test of its own next
to them, that test counts too: in prettier, whose tests run per directory, a new input file without a snapshot turns a
right solution red. So here only what the agent changed outside of tests is applied to the starting commit, and then the
tests of the real fix run. An agent that committed its work left no saved changes; then the first judgement stands,
which looked at the real work tree. Every line keeps the first judgement as `first_outcome`.
"""
import json
import pathlib
import re
import subprocess
import sys

from common import WORK, load, parallel, put_tests, run_tests, workspace
from run import outcome

TESTS = re.compile(r"^tests?/|(^|/)(tests|__tests__|__snapshots__)/|\.(test|spec)\.[jt]sx?$|(^|/)conftest\.py$")


def source_part(diff):
    """The diff without files that belong to tests."""
    parts = re.split(r"(?m)^(?=diff --git a/)", diff)
    return "".join(p for p in parts if p and not TESTS.search(re.match(r"diff --git a/(.*?) b/", p)[1]))


def committed(log):
    """Did the agent commit on its own?"""
    for line in log.splitlines():
        if '"assistant"' in line and "git commit" in line:
            for c in json.loads(line)["message"]["content"]:
                if c["type"] == "tool_use" and re.search(r"\bgit commit\b", str(c["input"].get("command", ""))):
                    return True
    return False


def judge(run):
    r, task = run
    name = f"{r['task']}-{r['arm']}-{r['repeat']}"
    if committed((WORK / "logs" / f"{name}-{r['attempt']}.jsonl").read_text()):
        return {**r, "first_outcome": r["outcome"], "committed": True}
    diff = (WORK / "logs" / f"{name}-{r['attempt']}.diff").read_bytes().decode("utf-8", "surrogateescape")
    path = workspace(task, WORK / f"judge-{name}")
    part = source_part(diff)
    if part:
        p = subprocess.run(["git", "apply", "--whitespace=nowarn", "-"], cwd=path, capture_output=True,
                           input=part.encode("utf-8", "surrogateescape"))
        if p.returncode:
            raise RuntimeError(f"{name}: {p.stderr.decode()}")
    put_tests(task, path)
    passed, _ = run_tests(path, task["test_files"])
    subprocess.run(["rm", "-rf", path], check=True)
    return {**r, "first_outcome": r["outcome"], "committed": False, "tests_pass": passed, "solved": passed and r["end"] == "success",
            "outcome": outcome(passed, r["end"], r["gate"]["status"])}


def main():
    rows = [json.loads(x) for x in pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else WORK / "round2.jsonl").read_text().splitlines()]
    tasks = {t["id"]: t for t in load("round2")}
    rows.sort(key=lambda r: (r["task"], r["arm"], r["attempt"]))
    for r in parallel(judge, [(r, tasks[r["task"]]) for r in rows], 4):
        print(json.dumps(r))


if __name__ == "__main__":
    main()
