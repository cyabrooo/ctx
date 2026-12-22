#!/usr/bin/env python3
"""Offline measurement, no model: does the bundle contain the files the real fix changed?

    python bench/retrieval.py [test|dev]

Compared with a plain search: words of the same task text, files ranked by how many different words
they contain (rare words count more), shown whole until the budget of the bundle is used up.
"""
import json
import math
import re
import subprocess
import sys

from common import WORK, git, load, median, parallel, repo, workspace

WORDS = re.compile(r"[A-Za-z_][A-Za-z0-9_]{3,}")
CODE = re.compile(r"\.(py|ts|tsx|js|jsx)$")


def request(task):
    text = task["text"] + ("\n\n" + task["output"] if "output" in task else "")
    return text


def changed_lines(task, path):
    """Old line numbers the fix touches, per file."""
    out = {}
    for f in task["gold"]:
        diff = git(repo(task["project"]), "diff", "-U0", task["base"], task["fix"], "--", f)
        lines = set()
        for m in re.finditer(r"^@@ -(\d+)(?:,(\d+))? ", diff, re.M):
            start, n = int(m[1]), int(m[2] if m[2] is not None else 1)
            lines |= set(range(start, start + max(n, 1)))
        out[f] = lines
    return out


def grep_files(path, text, budget):
    words = sorted(set(WORDS.findall(text)))
    hits = {}
    for w in words:
        p = subprocess.run(["git", "grep", "-lwF", "-e", w, "--", "*.py", "*.ts", "*.tsx", "*.js"], cwd=path,
                           capture_output=True, encoding="utf-8")
        hits[w] = p.stdout.split()
    score = {}
    for files in hits.values():
        for f in files:
            score[f] = score.get(f, 0) + 1 / math.log2(1 + len(files) + 1)
    chosen, used = [], 0
    for f in sorted(score, key=lambda f: (-score[f], f)):
        size = (path / f).stat().st_size // 3
        if used + size <= budget:
            chosen.append(f)
            used += size
        if used > budget * 0.95:
            break
    return chosen, used


def measure(task):
    path = workspace(task, WORK / f"retrieval-{task['id']}")
    text = request(task)
    args = ["ctx", "--json", "build", "--task", task["text"]]
    if "output" in task:
        (path / ".git/trace.txt").write_text(task["output"])
        args += ["--trace", ".git/trace.txt"]
    p = subprocess.run(args, cwd=path, capture_output=True, encoding="utf-8")
    row = {"id": task["id"], "kind": task["kind"], "error": p.stderr.strip() if p.returncode else ""}
    gold = task["gold"]
    row["gold"] = len(gold)
    blocks = [] if p.returncode else [b for k in ("blocks", "tests") for b in json.loads(p.stdout)[k]]
    files = {b["path"] for b in blocks if CODE.search(b["path"])}
    row["tokens"] = 0 if p.returncode else json.loads(p.stdout)["used"]
    row["files"] = len(files)
    row["found"] = len(files & set(gold))
    row["right"] = len(files & (set(gold) | set(task["test_files"])))
    lines = {(f, n) for f, ns in changed_lines(task, path).items() for n in ns}
    shown = {(b["path"], n) for b in blocks for n in range(b["start"], b["end"] + 1)}
    row["lines"], row["lines_found"] = len(lines), len(lines & shown)
    chosen, row["grep_tokens"] = grep_files(path, text, 12000)
    row["grep_files"] = len(chosen)
    row["grep_found"] = len(set(chosen) & set(gold))
    row["grep_right"] = len(set(chosen) & (set(gold) | set(task["test_files"])))
    return row


def summary(rows):
    n = len(rows)
    out = {"tasks": n}
    for key, prefix in (("ctx", ""), ("search", "grep_")):
        out[key] = {
            "first_file_found": sum(r[prefix + "found"] > 0 for r in rows),
            "all_files_found": sum(r[prefix + "found"] == r["gold"] for r in rows),
            "irrelevant_files": round(1 - sum(r[prefix + "right"] for r in rows)
                                      / max(1, sum(r[prefix + "files"] for r in rows)), 3),
            "tokens_median": median([r[prefix + "tokens"] for r in rows]),
        }
    out["ctx"]["all_lines_shown"] = sum(r["lines"] == r["lines_found"] for r in rows)
    return out


def main():
    split = sys.argv[1] if len(sys.argv) > 1 else "test"
    rows = parallel(measure, load(split), 4)
    print(f"{'task':<18}{'kind':<7}{'gold':>5}{'found':>6}{'lines':>10}{'files':>6}{'tokens':>8}   search: found files")
    for r in rows:
        print(f"{r['id']:<18}{r['kind']:<7}{r['gold']:>5}{r['found']:>6}{r['lines_found']:>5}/{r['lines']:<4}"
              f"{r['files']:>6}{r['tokens']:>8}   {r['grep_found']:>13}{r['grep_files']:>6}  {r['error'][:60]}")
    for kind in ("issue", "trace", None):
        print(kind or "all", json.dumps(summary([r for r in rows if kind in (None, r["kind"])])))


if __name__ == "__main__":
    main()
