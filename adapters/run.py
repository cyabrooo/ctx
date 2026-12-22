#!/usr/bin/env python3
"""Runs any headless coding agent between `ctx build` and `ctx verify`.

    python adapters/run.py --task "…" [--trace FILE] [--test TEST] [--rounds 3] -- AGENT COMMAND

The agent command gets the prompt on stdin, for example:

    codex exec -s workspace-write -
    claude -p --permission-mode acceptEdits

Each round is a fresh call. A red report becomes part of the next prompt. The exit code is that
of the last `ctx verify`, so 0 means the gate is green. Python 3.9+, no dependencies.
"""
import argparse
import subprocess
import sys

PROMPT = """{task}

The code that matters for this task is below. Work with it and do not search the repository first.
Before you change or create a file that is not listed, call the tool ctx_expand with a reason (or run: ctx expand --path FILE --reason "WHY").
Never run `ctx ack` and never edit files under .ctx/.

{bundle}"""

RETRY = """

An earlier attempt is already in the work tree. The gate rejected it:

{report}
Fix exactly this."""


def ctx(*args):
    p = subprocess.run(["ctx", *args], stdout=subprocess.PIPE, encoding="utf-8")
    return p.returncode, p.stdout


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--task", required=True)
    ap.add_argument("--trace")
    ap.add_argument("--test", action="append", default=[])
    ap.add_argument("--path", action="append", default=[])
    ap.add_argument("--budget")
    ap.add_argument("--rounds", type=int, default=3)
    ap.add_argument("agent", nargs="+", help="agent command after --")
    a = ap.parse_args()

    build = ["build", "--task", a.task]
    for flag, values in (("--trace", [a.trace]), ("--test", a.test), ("--path", a.path), ("--budget", [a.budget])):
        build += [x for v in values if v for x in (flag, v)]
    code, bundle = ctx(*build)
    if code:
        return code

    report = ""
    for n in range(1, a.rounds + 1):
        prompt = PROMPT.format(task=a.task, bundle=bundle) + (RETRY.format(report=report) if report else "")
        print(f"ctx: round {n} of {a.rounds}", file=sys.stderr)
        agent = subprocess.run(a.agent, input=prompt, encoding="utf-8")
        if agent.returncode:
            print(f"ctx: agent ended with exit code {agent.returncode}", file=sys.stderr)
        code, report = ctx("verify")
        print(report, end="")
        if code != 1:  # green, or an error that another round cannot fix
            break
        bundle = ctx("show")[1]
    return code


if __name__ == "__main__":
    sys.exit(main())
