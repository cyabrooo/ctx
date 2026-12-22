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

    python bench/mine.py            round 1: tasks/test.json and tasks/dev.json
    python bench/mine.py round2     tasks/round2.json, 50 tasks in three strata

Round 2 uses the same rule on older commits; what round 1 has used is skipped. How many tasks a project
gives is fixed in projects.json. Strata:
  A known_path    text only, plus one sentence that names the files the real fix changed
  B unknown_path  text only; a commit whose text names one of these files is not taken
  C large_repo    repositories with more than 5,000 files; every second task is a `trace`
A and B come from the same repositories below 5,000 files. Which of their tasks become A is drawn with
a fixed seed, one third of each project. Every commit that was tried is listed with the reason if it was
not taken, in results/round2/mining.jsonl.
"""
import json
import random
import re
import shutil
import sys

from common import HERE, PROJECTS, WORK, git, load, parallel, put_tests, repo, run_tests, workspace

PER_SET = 10
MAX_LINES = 60
TRACE_LINES = 60
MAX_SECONDS = 30


def text_of(message):
    subject, _, body = message.strip().partition("\n")
    subject = re.sub(r"^Fixed #\d+.*? -- ", "", subject)
    subject = re.sub(r"^fix\((.+?)\)!?: ", r"\1: ", re.sub(r"^fix!?: ", "", re.sub(r" \(#\d+\)$", "", subject)))
    drop = re.compile(r"^(thanks|(fixes|closes|resolves|close|fix|refs?|see|issue):? (https?:|#|[\w-]+/[\w-]+#)|co-authored-by|signed-off-by|bug in|regression in|follow-?up to|refs |backport|\* |- |---|this reverts)", re.I)
    keep = [p for p in body.strip().split("\n\n") if p.strip() and not drop.match(p.strip())]
    return "\n\n".join([subject, *keep]).strip()


def candidate(name, commit):
    p, cache = PROJECTS[name], repo(name)
    message = git(cache, "log", "-1", "--format=%B", commit)
    if not re.search(p["message"], message):
        return None
    source, tests, lines = [], [], 0
    for row in git(cache, "diff", "--numstat", "--no-renames", f"{commit}^", commit).splitlines():
        added, removed, path = row.split("\t")
        if re.search(p["test"], path):
            tests.append(path)
        elif re.search(p["source"], path):
            source.append(path)
            lines += int(added) + int(removed)
        elif not re.search(p["other"], path):
            return None
    status = git(cache, "diff", "--name-status", "--no-renames", f"{commit}^", commit).splitlines()
    modified = {s.split("\t")[1] for s in status if s.startswith("M")}
    if not (1 <= len(source) <= 4 and lines <= MAX_LINES and tests and set(source) <= modified):
        return None
    return {"id": f"{name}-{commit[:8]}", "project": name, "base": git(cache, "rev-parse", f"{commit}^").strip(),
            "fix": commit, "text": text_of(message), "gold": source, "test_files": tests}


def proves(task):
    return proof(task)[0]


def proof(task):
    """Red before the fix, green after it: the output of the red run and an empty reason."""
    path = workspace(task, WORK / f"mine-{task['id']}")
    put_tests(task, path)
    before, output = run_tests(path, task["test_files"], MAX_SECONDS)
    if before or output == "timeout":
        return None, "slower than the limit" if output == "timeout" else "tests pass without the fix"
    for f in task["gold"]:
        blob = git(repo(task["project"]), "show", f"{task['fix']}:{f}")
        (path / f).write_text(blob)
    after, text = run_tests(path, task["test_files"], MAX_SECONDS)
    shutil.rmtree(path)
    if after:
        return output, ""
    return None, "slower than the limit" if text == "timeout" else "tests fail with the fix in this environment"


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


def names_a_file(task):
    text = task["text"].lower()
    return any(f.lower() in text or f.rsplit("/", 1)[-1].lower() in text for f in task["gold"])


def mine_round2(name, used):
    want, log, found = PROJECTS[name]["round2"], [], []
    cache = WORK / f"mined-{name}.json"
    if cache.exists():  # delete it to mine this project again
        return json.loads(cache.read_text())
    for commit in git(repo(name), "rev-list", "--no-merges", PROJECTS[name]["head"]).split()[:-1]:
        if len(found) == want["take"]:
            break
        task = candidate(name, commit)
        if not task:
            continue
        if task["id"] in used:
            reason = "used in round 1"
        elif want["stratum"] == "AB" and names_a_file(task):
            reason = "text names a changed file"
        else:
            output, reason = proof(task)
            if not reason:
                found.append({**task, "output": excerpt(output)})
        log.append({"id": task["id"], "taken": not reason, "reason": reason})
    print(f"{name}: {len(found)} of {want['take']} tasks, {len(log)} candidates tried", flush=True)
    cache.write_text(json.dumps([found, log]))
    return found, log


def round2():
    used = {t["id"] for s in ("test", "dev") for t in load(s)}
    names = [n for n, p in PROJECTS.items() if "round2" in p]
    mined = parallel(lambda n: mine_round2(n, used), names, 4)
    draw, tasks = random.Random(2), []
    for name, (found, _) in zip(names, mined):
        large = PROJECTS[name]["round2"]["stratum"] == "C"
        known = set() if large else set(draw.sample(range(len(found)), len(found) // 3))
        for i, t in enumerate(found):
            t["stratum"] = "C" if large else "A" if i in known else "B"
            t["kind"] = "trace" if large and i % 2 else "issue"
            if t["kind"] == "issue":
                del t["output"]
            if i in known:
                t["text"] += "\n\nThe code to change is in " + " and ".join(f"`{f}`" for f in t["gold"]) + "."
            tasks.append(t)
    out = HERE / "results/round2"
    out.mkdir(parents=True, exist_ok=True)
    (out / "mining.jsonl").write_text("".join(json.dumps(x) + "\n" for _, log in mined for x in log))
    (HERE / "tasks/round2.json").write_text(json.dumps(tasks, indent=1, ensure_ascii=False) + "\n")
    print({s: sum(t["stratum"] == s for t in tasks) for s in "ABC"})


def main():
    if sys.argv[1:] == ["round2"]:
        return round2()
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
