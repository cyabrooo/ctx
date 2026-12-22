#!/usr/bin/env python3
"""Minimal coding agent on the Messages API: bundle first, `ctx_expand` as a tool, gate at the end.

    pip install -r adapters/api/requirements.txt
    python adapters/api/agent.py --model MODEL --task "…" [--trace FILE] [--test TEST]

The ctx tools are taken from `ctx mcp`, so their definitions exist only once. The agent has no
shell: it can edit files of this repository and nothing else. Exit code 0 means the gate is green.
"""
import argparse
import json
import pathlib
import subprocess
import sys

import anthropic

SYSTEM = """You change code in one repository. The first message contains a context bundle with the code that \
matters for the task. Use ctx_expand, with a reason, for anything that is missing and before you change or create \
a file outside the bundle. Change files with the edit tool. When you are done, reply with a short summary; the \
result is then checked automatically."""

EDIT = {
    "name": "edit",
    "description": "Replaces one exact, unique piece of text in a file. An empty `old` creates a new file.",
    "input_schema": {
        "type": "object",
        "properties": {
            "path": {"type": "string", "description": "Relative to the repository root"},
            "old": {"type": "string", "description": "Existing text, including enough context to be unique"},
            "new": {"type": "string"},
        },
        "required": ["path", "old", "new"],
        "additionalProperties": False,
    },
}


class Ctx:
    """Client for `ctx mcp`: one JSON message per line."""

    META = {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
    }

    def __init__(self, root):
        self.p = subprocess.Popen(
            ["ctx", "-C", root, "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8"
        )
        self.n = 0

    def request(self, method, **params):
        self.n += 1
        msg = {"jsonrpc": "2.0", "id": self.n, "method": method, "params": {"_meta": self.META, **params}}
        self.p.stdin.write(json.dumps(msg) + "\n")
        self.p.stdin.flush()
        answer = json.loads(self.p.stdout.readline())
        if "error" in answer:
            raise RuntimeError(answer["error"]["message"])
        return answer["result"]

    def tools(self, *names):
        return [
            {"name": t["name"], "description": t["description"], "input_schema": t["inputSchema"]}
            for t in self.request("tools/list")["tools"]
            if t["name"] in names
        ]

    def call(self, name, args):
        r = self.request("tools/call", name=name, arguments=args)
        return r["content"][0]["text"], r["isError"]


def edit(root, path, old, new):
    file = (root / path).resolve()
    if not file.is_relative_to(root) or ".git" in file.relative_to(root).parts:
        return "path is outside the repository", True
    if not old:
        if file.exists():
            return "file exists; give the text to replace", True
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(new, encoding="utf-8", newline="")
        return "created", False
    if not file.is_file():
        return "no such file", True
    text = file.read_bytes().decode("utf-8")
    if text.count(old) != 1:
        return f"`old` occurs {text.count(old)} times, expected exactly once", True
    file.write_bytes(text.replace(old, new).encode("utf-8"))
    return "ok", False


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--model", required=True)
    ap.add_argument("--task", required=True)
    ap.add_argument("--trace")
    ap.add_argument("--test", action="append", default=[])
    ap.add_argument("--root", default=".")
    ap.add_argument("--max-requests", type=int, default=40, help="limit for the whole run")
    ap.add_argument("--rounds", type=int, default=3, help="how often a red gate sends the model back to work")
    a = ap.parse_args()

    root = pathlib.Path(a.root).resolve()
    ctx = Ctx(str(root))
    trace = pathlib.Path(a.trace).read_text(encoding="utf-8", errors="replace") if a.trace else ""
    bundle, failed = ctx.call("ctx_seed", {"task": a.task, "trace": trace, "failing_tests": a.test})
    if failed:
        sys.exit(f"ctx: {bundle}")

    client = anthropic.Anthropic()
    tools = [EDIT, *ctx.tools("ctx_expand", "ctx_read")]
    # The bundle is the first block and never changes, so every later request reads it from the cache.
    messages = [{
        "role": "user",
        "content": [
            {"type": "text", "text": bundle, "cache_control": {"type": "ephemeral"}},
            {"type": "text", "text": a.task},
        ],
    }]
    total = {"input": 0, "cached": 0, "output": 0}
    red = 0
    for _ in range(a.max_requests):
        with client.messages.stream(
            model=a.model,
            max_tokens=64000,
            system=SYSTEM,
            tools=tools,
            messages=messages,
            cache_control={"type": "ephemeral"},
        ) as stream:
            r = stream.get_final_message()
        u = r.usage
        total["input"] += u.input_tokens + (u.cache_creation_input_tokens or 0)
        total["cached"] += u.cache_read_input_tokens or 0
        total["output"] += u.output_tokens
        messages.append({"role": "assistant", "content": r.content})

        if r.stop_reason == "tool_use":
            results = []
            for block in r.content:
                if block.type != "tool_use":
                    continue
                if block.name == "edit":
                    text, failed = edit(root, **block.input)
                else:
                    text, failed = ctx.call(block.name, block.input)
                print(f"{block.name}: {'failed' if failed else 'ok'}", file=sys.stderr)
                results.append(
                    {"type": "tool_result", "tool_use_id": block.id, "content": text, "is_error": failed}
                )
            messages.append({"role": "user", "content": results})
            continue
        if r.stop_reason != "end_turn":
            sys.exit(f"ctx: model stopped early: {r.stop_reason}")

        print("".join(b.text for b in r.content if b.type == "text"))
        report, failed = ctx.call("ctx_verify", {})
        print(report, end="")
        if failed or report.startswith("GREEN") or red == a.rounds:
            print(f"tokens: {total}", file=sys.stderr)
            sys.exit(0 if not failed and report.startswith("GREEN") else 1)
        red += 1
        messages.append({"role": "user", "content": f"The gate rejected this. Fix it.\n\n{report}"})
    sys.exit("ctx: request limit reached, the work is not verified")


if __name__ == "__main__":
    main()
