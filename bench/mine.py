"""Derives the task sets from real bug fixes, by rule and not by hand.

Newest first, a commit is taken if
  - its message matches the project's convention for bug fixes,
  - it modifies 1 to 4 source files, at most 60 lines in total, adds or deletes none,
  - it touches at least one test file, and apart from that only tests and docs,
  - its test files fail on the parent commit and pass with the fix, in this environment, and one
    run of them takes less than 30 seconds.
The first 10 per project are the test set, the next 10 the dev set. Every second task is of kind
`trace`: the failing tests are in the repository and their output is part of the task. For the
others (`issue`) the agent gets the text only, and the tests stay hidden until the evaluation.
"""
import json
import re

from common import HERE, PROJECTS, WORK, git, parallel, put_tests, repo, run_tests, workspace

PER_SET = 10
MAX_LINES = 60
TRACE_LINES = 60
MAX_SECONDS = 30


def text_of(message):
    subject, _, body = message.strip().partition("\n")
    subject = re.sub(r"^Fixed #\d+.*? -- ", "", subject)
    subject = re.sub(r"^fix\((.+?)\)!?: ", r"\1: ", re.sub(r"^fix!?: ", "", re.sub(r" \(#\d+\)$", "", subject)))
    drop = re.compile(r"^(thanks|co-authored-by|signed-off-by|bug in|regression in|follow-?up to|refs |backport|\* |- |---|this reverts)", re.I)
    keep = [p for p in body.strip().split("\n\n") if p.strip() and not drop.match(p.strip())]
    return "\n\n".join([subject, *keep]).strip()


def candidate(name, commit):
    p, repo = PROJECTS[name], repo(name)
    message = git(repo, "log", "-1", "--format=%B", commit)
    if not re.search(p["message"], message):
        return None
    source, tests, lines = [], [], 0
    for row in git(repo, "diff", "--numstat", "--no-renames", f"{commit}^", commit).splitlines():
        added, removed, path = row.split("\t")
        if re.search(p["test"], path):
            tests.append(path)
        elif re.search(p["source"], path):
            source.append(path)
            lines += int(added) + int(removed)
        elif not re.search(p["other"], path):
            return None
    status = git(repo, "diff", "--name-status", "--no-renames", f"{commit}^", commit).splitlines()
    modified = {s.split("\t")[1] for s in status if s.startswith("M")}
    if not (1 <= len(source) <= 4 and lines <= MAX_LINES and tests and set(source) <= modified):
        return None
    return {"id": f"{name}-{commit[:8]}", "project": name, "base": git(repo, "rev-parse", f"{commit}^").strip(),
            "fix": commit, "text": text_of(message), "gold": source, "test_files": tests}


def proves(task):
    """Red before the fix, green after it."""
    path = workspace(task, WORK / f"mine-{task['id']}")
    put_tests(task, path)
    before, output = run_tests(path, task["test_files"], MAX_SECONDS)
    if before or output == "timeout":
        return None
    for f in task["gold"]:
        blob = git(repo(task["project"]), "show", f"{task['fix']}:{f}")
        (path / f).write_text(blob)
    return output if run_tests(path, task["test_files"], MAX_SECONDS)[0] else None


def excerpt(output):
    """The part of the test output that describes failures, as a developer would paste it."""
    lines = output.splitlines()
    starts = [i for i, x in enumerate(lines) if re.match(r"(=+$|ERROR:|FAIL:|\s*FAIL |.*Failed Tests|Traceback)", x)]
    return "\n".join(lines[starts[0] if starts else 0 :][:TRACE_LINES])


def mine(name):
    """Up to 20 proven tasks of one project, newest first."""
    commits = git(repo(name), "rev-list", "--no-merges", PROJECTS[name]["head"]).split()[:-1]
    found, tried = [], 0
    for commit in commits:
        task = candidate(name, commit)
        if not task:
            continue
        tried += 1
        output = proves(task)
        if output is not None:
            found.append({**task, "output": excerpt(output)})
            print(f"{task['id']}: {task['text'].splitlines()[0]}", flush=True)
        if len(found) == 2 * PER_SET:
            break
    print(f"{name}: {len(found)} of {tried} candidates prove red before and green after")
    return found


def main():
    sets = {"test": [], "dev": []}
    for found in parallel(mine, PROJECTS, len(PROJECTS)):
        for i, t in enumerate(found):
            t["kind"] = "issue" if i % 2 == 0 else "trace"
            if t["kind"] == "issue":
                del t["output"]
            sets["test" if i < PER_SET else "dev"].append(t)
    (HERE / "tasks").mkdir(exist_ok=True)
    for name, tasks in sets.items():
        (HERE / "tasks" / f"{name}.json").write_text(json.dumps(tasks, indent=1, ensure_ascii=False) + "\n")
        print(f"{name}: {len(tasks)} tasks")


if __name__ == "__main__":
    main()
