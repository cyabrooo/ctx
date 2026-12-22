"""Shared by the bench scripts: projects, workspaces, tests, statistics. Standard library only."""
import concurrent.futures
import json
import math
import os
import pathlib
import re
import shutil
import signal
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
CACHE = HERE / "cache"
WORK = HERE / "work"
PROJECTS = json.loads((HERE / "projects.json").read_text())
HISTORY = 50  # commits a workspace knows; everything after the base commit stays invisible
TEST_TIMEOUT = 120


def git(cwd, *args, check=True):
    p = subprocess.run(["git", *args], cwd=cwd, capture_output=True, encoding="utf-8", errors="replace")
    if check and p.returncode:
        raise RuntimeError(f"git {' '.join(args)}: {p.stderr}")
    return p.stdout


def fill(s, name=""):
    return s.replace("{env}", str(CACHE / "env" / name)).replace("{venv}", str(CACHE / "venv")).replace("{cache}", str(CACHE))


def repo(name):
    return CACHE / f"{name}.git"


def fetch(only=()):
    """The only step that needs the network. Keeps the history and the installed packages, but no
    checkout: an agent that looks around must not stumble over the fixed source."""
    CACHE.mkdir(exist_ok=True)
    if not (CACHE / "venv").exists():
        subprocess.run([sys.executable, "-m", "venv", str(CACHE / "venv")], check=True)
    for name, p in PROJECTS.items():
        if only and name not in only:
            continue
        if not repo(name).exists():
            tree = CACHE / f"tmp-{name}"
            shutil.rmtree(tree, ignore_errors=True)
            git(CACHE, "clone", "-q", "--single-branch", f"--shallow-since={p['since']}", p["url"], tree.name)
            git(tree, "checkout", "-q", p["head"])
            env = CACHE / "env" / name
            shutil.rmtree(env, ignore_errors=True)
            env.mkdir(parents=True)
            for f in {f for pattern in p["setup_files"] for f in tree.glob(pattern) if f.is_file()}:
                target = env / f.relative_to(tree)
                target.parent.mkdir(parents=True, exist_ok=True)
                shutil.copy(f, target)
            for cmd in p["setup"]:
                subprocess.run([fill(c, name) for c in cmd], cwd=env, check=True, stdout=subprocess.DEVNULL)
            git(tree, "config", "core.bare", "true")
            git(tree, "config", "uploadpack.allowAnySHA1InWant", "true")
            (tree / ".git").rename(repo(name))
            shutil.rmtree(tree)
        print(f"{name}: ready at {p['head'][:12]}")


def workspace(task, path):
    """A repository that ends at the base commit. For `trace` tasks the failing tests are committed."""
    p = PROJECTS[task["project"]]
    shutil.rmtree(path, ignore_errors=True)
    path.mkdir(parents=True)
    git(path, "init", "-q", "-b", "main")
    git(path, "fetch", "-q", f"--depth={HISTORY}", str(repo(task["project"])), task["base"])
    git(path, "reset", "-q", "--hard", "FETCH_HEAD")
    (path / ".git/FETCH_HEAD").unlink()
    script = path / "run-tests"
    script.write_text(fill(p["run_tests"], task["project"]))
    script.chmod(0o755)
    env = CACHE / "env" / task["project"]
    links = sorted(str(x.relative_to(env)) for pattern in p["links"] for x in env.glob(pattern))
    for link in links:
        if (path / link).parent.is_dir():
            (path / link).symlink_to(env / link)
    with open(path / ".git/info/exclude", "a") as f:
        f.write("\n".join(["run-tests", ".ctx", *links]) + "\n")
    if task.get("kind") == "trace":
        put_tests(task, path)
        git(path, "add", "-A")
        git(path, "-c", "user.name=bench", "-c", "user.email=bench@example.invalid", "commit", "-qm", "Add tests")
    return path


def put_tests(task, path):
    """Installs the tests of the real fix over whatever is there."""
    cache = repo(task["project"])
    for f in task["test_files"]:
        target = path / f
        target.parent.mkdir(parents=True, exist_ok=True)
        blob = subprocess.run(["git", "show", f"{task['fix']}:{f}"], cwd=cache, capture_output=True)
        if blob.returncode:
            target.unlink(missing_ok=True)
        else:
            target.write_bytes(blob.stdout)


def run_tests(path, tests, timeout=TEST_TIMEOUT):
    """Returns (passed, output)."""
    p = subprocess.Popen(["./run-tests", *tests], cwd=path, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
                         stderr=subprocess.STDOUT, start_new_session=True,
                         env={**os.environ, "NO_COLOR": "1", "CI": "1"})
    try:
        out, _ = p.communicate(timeout=timeout)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)  # the test runner is a child of the script
        p.communicate()
        return False, "timeout"
    text = out.decode("utf-8", "replace")
    text = re.sub(r"\x1b\[[0-9;]*[A-Za-z]", "", text).replace(str(path) + "/", "")
    return p.returncode == 0, text


def parallel(fn, items, workers):
    with concurrent.futures.ThreadPoolExecutor(workers) as pool:
        return list(pool.map(fn, items))


def load(split):
    return json.loads((HERE / "tasks" / f"{split}.json").read_text())


def wilson(k, n, z=1.96):
    if not n:
        return 0.0, 1.0
    p, d = k / n, 1 + z * z / n
    mid, half = (p + z * z / (2 * n)) / d, z * math.sqrt(p * (1 - p) / n + z * z / (4 * n * n)) / d
    return max(0.0, mid - half), min(1.0, mid + half)


def difference(k1, n1, k2, n2):
    """Newcombe interval for p1 - p2, built from the two Wilson intervals."""
    p1, p2 = k1 / n1, k2 / n2
    (l1, u1), (l2, u2) = wilson(k1, n1), wilson(k2, n2)
    return p1 - p2, p1 - p2 - math.hypot(p1 - l1, u2 - p2), p1 - p2 + math.hypot(u1 - p1, p2 - l2)


def median(xs):
    xs = sorted(xs)
    return (xs[(len(xs) - 1) // 2] + xs[len(xs) // 2]) / 2 if xs else float("nan")


if __name__ == "__main__":
    fetch(sys.argv[1:])
