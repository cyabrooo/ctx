#!/usr/bin/env python3
"""What a run really cost, round by round, from the event stream of Claude Code.

    python bench/ledger.py LOG.jsonl ...      prints the sums, and the difference to the bill

Every model answer is one round with its own token counts. The bill in the final event only exists if
a run ends by itself; the rounds are there even if it was stopped. The one answer that was cut off
counts with its input, its output is unknown.
"""
import json
import sys

# USD per million tokens: list prices of the smallest model class, December 2026. Prompts over 100,000
# tokens cost five times as much. `check` compares the result with the bill of every finished run.
PRICE = {"in": 0.10, "out": 0.50, "read": 0.01, "write5m": 0.125, "write1h": 0.20}
LONG_PROMPT, LONG_FACTOR = 100_000, 5
KEYS = tuple(PRICE)
GATE = "Stop hook feedback:"


def usd(r):
    prompt = r["in"] + r["read"] + r["write5m"] + r["write1h"]
    return sum(r[k] * PRICE[k] for k in KEYS) * (LONG_FACTOR if prompt > LONG_PROMPT else 1) / 1e6


def events(lines):
    for line in lines:
        try:
            e = json.loads(line)
        except ValueError:
            continue
        if isinstance(e, dict):
            yield e


def _input(u):
    c = u.get("cache_creation") or {}
    hour = c.get("ephemeral_1h_input_tokens", 0)
    return {"in": u["input_tokens"], "read": u.get("cache_read_input_tokens", 0),
            "write5m": u.get("cache_creation_input_tokens", 0) - hour, "write1h": hour}


def rounds(lines):
    """One entry per model answer: tokens, called tools, and the gate block it follows (0: none)."""
    out, current, blocks = {}, {}, 0
    for e in events(lines):
        kind, agent = e.get("type"), e.get("parent_tool_use_id")
        if kind == "user" and GATE in json.dumps(e["message"]["content"])[:200]:
            blocks += 1
        elif kind == "stream_event":
            x = e["event"]
            if x["type"] == "message_start":
                current[agent] = x["message"]["id"]
                out.setdefault(current[agent], {"tools": [], "block": blocks, "cut": True, "out": 0}).update(
                    _input(x["message"]["usage"]))
            elif x["type"] == "message_delta" and agent in current:
                out[current[agent]].update(out=x["usage"]["output_tokens"], cut=False)
        elif kind == "assistant":
            m = e["message"]
            r = out.setdefault(m["id"], {"tools": [], "block": blocks, "cut": True, "out": 0, **_input(m["usage"])})
            r["tools"] += [c["name"] for c in m["content"] if c["type"] == "tool_use"]
    return list(out.values())


def total(rs):
    return {**{k: sum(r[k] for r in rs) for k in KEYS}, "usd": sum(map(usd, rs))}


def bill(lines):
    """The totals Claude Code reports itself, or nothing if the run was stopped."""
    end = [e for e in events(lines) if e.get("type") == "result"]
    if not end:
        return None
    m = end[-1].get("modelUsage", {}).values()
    write = sum(x["cacheCreationInputTokens"] for x in m)
    return {"in": sum(x["inputTokens"] for x in m), "out": sum(x["outputTokens"] for x in m),
            "read": sum(x["cacheReadInputTokens"] for x in m), "write": write, "usd": end[-1]["total_cost_usd"]}


def difference(t, b):
    """Empty if the rounds add up to the bill."""
    mine = {**{k: t[k] for k in ("in", "out", "read")}, "write": t["write5m"] + t["write1h"]}
    out = {k: mine[k] - b[k] for k in mine if mine[k] != b[k]}
    if abs(t["usd"] - b["usd"]) > 1e-6:
        out["usd"] = t["usd"] - b["usd"]
    return out


def main():
    bad = 0
    for path in sys.argv[1:]:
        with open(path, encoding="utf-8") as f:
            lines = f.readlines()
        rs, b = rounds(lines), bill(lines)
        t = total(rs)
        d = difference(t, b) if b else {}
        bad += bool(d)
        print(f"{path}: {len(rs)} rounds, {sum(t[k] for k in KEYS)} tokens, {t['usd']:.6f} USD, "
              + (f"DIFFERS from the bill: {d}" if d else "as billed" if b else "stopped, no bill"))
    print(f"{len(sys.argv) - 1 - bad} of {len(sys.argv) - 1} add up")
    return bool(bad)


if __name__ == "__main__":
    sys.exit(main())
