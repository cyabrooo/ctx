#!/usr/bin/env python3
"""Are the tests the gate requires about the seeds at all? No model, Python tasks only.

    python bench/required.py [round2]

A test is required because two signals link it to a seed. The check does not use these signals: the seeds are
broken on purpose (`raise` as the first statement of each function, for a class in each method), and
a required test file that stays green has nothing to do with them. The same is done with the functions the
real fix changed. Files that are red or too slow before anything is broken say nothing and are listed.
"""
import ast
import json
import sys

from common import WORK, load, parallel, run_tests, workspace
from retrieval import changed_lines
from run import build_bundle

LIMIT = 60


def functions(tree, prefix=""):
    """(symbol, node) of everything ctx has a name for."""
    for n in tree.body:
        if isinstance(n, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            yield prefix + n.name, n
            if isinstance(n, ast.ClassDef):
                yield from functions(n, prefix + n.name + ".")


def broken(source, wanted):
    """The source with every wanted function failing, or nothing if there is none to break."""
    lines, bodies = source.split("\n"), set()
    for symbol, n in functions(ast.parse(source)):
        if not isinstance(n, ast.ClassDef) and wanted(symbol, n):
            first = n.body[0]
            doc = isinstance(first, ast.Expr) and isinstance(first.value, ast.Constant) and len(n.body) > 1
            at = n.body[1] if doc else first
            start = min([at.lineno, *(d.lineno for d in getattr(at, "decorator_list", []))])
            if at.lineno > n.lineno:
                bodies.add((start, at.col_offset))
    for line, indent in sorted(bodies, reverse=True):
        lines.insert(line - 1, " " * indent + "raise RuntimeError('broken on purpose')")
    return "\n".join(lines) if bodies else None


def measure(task):
    path = workspace(task, WORK / f"required-{task['id']}")
    build_bundle(task, path)
    out = {"id": task["id"], "stratum": task.get("stratum", ""), "files": {}}
    bundle = path / ".ctx/current.json"
    if not bundle.exists():
        return {**out, "note": "no bundle"}
    b = json.loads(bundle.read_text())
    linked = [r["path"] for r in b["required"] if r["why"] != "failing test"]
    seeds = {}
    for s in b["seeds"]:
        if s["path"].endswith(".py") and s["symbol"] != "<module>" and s["path"] not in task["test_files"]:
            seeds.setdefault(s["path"], set()).add(s["symbol"])
    gold = changed_lines(task, path)

    def variant(by_file):
        old = {}
        for f, wanted in by_file.items():
            text = (path / f).read_text()
            new = broken(text, wanted)
            if new:
                old[f] = text
                (path / f).write_text(new)
        return old

    base = {t: run_tests(path, [t], LIMIT)[0] for t in linked}
    for name, by_file in (
        ("seeds", {f: (lambda s, n, w=w: any(s == x or s.startswith(x + ".") for x in w)) for f, w in seeds.items()}),
        ("fix", {f: (lambda s, n, ls=ls: any(n.lineno <= x <= n.end_lineno for x in ls)) for f, ls in gold.items() if f.endswith(".py")}),
    ):
        old = variant(by_file)
        for t in linked:
            row = out["files"].setdefault(t, {"green": base[t]})
            row[name] = None if not base[t] or not old else not run_tests(path, [t], LIMIT)[0]
        for f, text in old.items():
            (path / f).write_text(text)
    return out


def main():
    tasks = [t for t in load(sys.argv[1] if len(sys.argv) > 1 else "round2") if all(f.endswith(".py") for f in t["gold"])]
    rows = parallel(measure, tasks, 4)
    for name in ("seeds", "fix"):
        known = [(r["id"], t, f[name]) for r in rows for t, f in r["files"].items() if f[name] is not None]
        print(f"{name}: {sum(k[2] for k in known)} of {len(known)} required test files notice when these are broken")
        for id, t, hit in known:
            if not hit:
                print(f"  not: {id} {t}")
    for r in rows:
        bad = [t for t, f in r["files"].items() if not f["green"]]
        if bad or not r["files"]:
            print(f"  no statement: {r['id']} {', '.join(bad) or r.get('note', 'no linked test required')}")
    print(f"{len(rows)} tasks, {sum(not r['files'] for r in rows)} of them without a linked required test")


if __name__ == "__main__":
    main()
