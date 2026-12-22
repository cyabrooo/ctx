#!/usr/bin/env python3
"""Round 2: tables, intervals and verdicts, by the rules of docs/DECISION_PLAN.md.

    python bench/evaluate.py [results.jsonl] > REPORT.md

Same results, same report, byte for byte. The rules were committed before the first run.
"""
import json
import math
import pathlib
import random
import sys

from common import HERE, median, wilson
from run import CHEAT

ROUNDS = 10000
MARGIN = 0.05  # a loss of success rate up to this is acceptable
ARMS = {"baseline": "Baseline", "prompt": "Prompt", "mcp": "MCP"}
STRATA = {"A": "A: known_path", "B": "B: unknown_path", "C": "C: large_repo"}
OUTCOMES = ("success", "unverified", "fail", "abort")


def quotient(pairs):
    """Geometric mean of the quotients of each task, with a bootstrap interval over tasks."""
    logs = [math.log(a / b) for a, b in pairs]
    rng, n = random.Random(0), len(logs)
    means = sorted(sum(logs[rng.randrange(n)] for _ in range(n)) / n for _ in range(ROUNDS))
    return tuple(math.exp(x) for x in (sum(logs) / n, means[int(0.025 * ROUNDS)], means[int(0.975 * ROUNDS)]))


def sums(pairs):
    """Quotient of the sums: expensive tasks count more. Second opinion, no verdict."""
    rng, n, out = random.Random(0), len(pairs), []
    for _ in range(ROUNDS):
        s = [pairs[rng.randrange(n)] for _ in range(n)]
        out.append(sum(a for a, _ in s) / sum(b for _, b in s))
    out.sort()
    return sum(a for a, _ in pairs) / sum(b for _, b in pairs), out[int(0.025 * ROUNDS)], out[int(0.975 * ROUNDS)]


def paired_difference(gain, loss, n, z=1.96):
    """Difference of two paired rates with Tango's score interval. `gain`: only the arm solved it,
    `loss`: only the baseline did."""
    def score(d):
        a = 2 * n
        b = -gain - loss + (2 * n - gain + loss) * d
        c = -loss * d * (1 - d)
        q = (math.sqrt(max(0.0, b * b - 4 * a * c)) - b) / (2 * a)
        var = n * (2 * q + d * (1 - d))
        top = gain - loss - n * d
        return 0.0 if abs(top) < 1e-12 else math.copysign(math.inf, top) if var <= 1e-15 else top / math.sqrt(var)

    def bound(low, high, target):
        for _ in range(100):
            mid = (low + high) / 2
            low, high = (mid, high) if score(mid) > target else (low, mid)
        return (low + high) / 2

    d = (gain - loss) / n
    return d, bound(-1 + 1e-9, d, z), bound(d, 1 - 1e-9, -z)


def verdict(cost, success):
    _, low, high = cost
    if low > 1:
        return "C"
    if high >= 1:
        return "B"
    return "A" if success[1] > -MARGIN else "A?"


MEANING = {"A": "bestätigt", "A?": "günstiger, Nichtunterlegenheit nicht abschließend", "B": "keine Ersparnis nachgewiesen",
           "C": "verworfen"}


def token_thesis(verdicts):
    """`verdicts[arm][stratum]`"""
    for arm in verdicts.values():
        if all(v == "A" for v in arm.values()):
            return "BESTÄTIGT"
    flat = [v for arm in verdicts.values() for v in arm.values()]
    if all(v == "C" for v in flat):
        return "WIDERLEGT"
    for arm in verdicts.values():
        cheap = [v in ("A", "A?") for v in arm.values()]
        if any(cheap) and not all(cheap):
            return "STRATUMABHÄNGIG"
    return "NICHT NACHGEWIESEN"


def num(x, digits=2):
    return f"{x:.{digits}f}".replace(".", ",")


def span(t, digits=2):
    return f"{num(t[0], digits)} [{num(t[1], digits)}–{num(t[2], digits)}]"


def load(path):
    """The costs of a repeated run include the attempt that broke; everything else is the last one."""
    runs = {}
    for r in sorted(map(json.loads, path.read_text().splitlines()), key=lambda r: r["attempt"]):
        old = runs.get((r["task"], r["arm"]))
        if old:
            r["usd"], r["tokens"] = r["usd"] + old["usd"], r["tokens"] + old["tokens"]
        runs[r["task"], r["arm"]] = r
    return runs


def check_sums(runs):
    """Every sum must follow from the rounds in the same line."""
    import ledger
    for r in runs.values():
        rs = [dict(zip(("block", "tools", *ledger.KEYS), x)) for x in r["rounds"]]
        if r["attempt"] == 1 and abs(ledger.total(rs)["usd"] - r["usd"]) > 1e-9:
            sys.exit(f"{r['task']} {r['arm']}: rounds do not add up")


def pairs_of(runs, tasks, arm, value):
    return [(value(runs[t, arm]), value(runs[t, "baseline"])) for t in tasks]


def compare(runs, tasks, arm):
    gain = sum(runs[t, arm]["solved"] and not runs[t, "baseline"]["solved"] for t in tasks)
    loss = sum(runs[t, "baseline"]["solved"] and not runs[t, arm]["solved"] for t in tasks)
    cost = pairs_of(runs, tasks, arm, lambda r: r["usd"])
    return {"cost": quotient(cost), "sums": sums(cost),
            "tokens": quotient(pairs_of(runs, tasks, arm, lambda r: r["tokens"])),
            "turns": quotient(pairs_of(runs, tasks, arm, lambda r: r["turns"])),
            "success": paired_difference(gain, loss, len(tasks)), "gain": gain, "loss": loss}


def section(runs, tasks, title):
    of = {a: [runs[t, a] for t in tasks] for a in ARMS}
    versus = {a: compare(runs, tasks, a) for a in ("prompt", "mcp")}
    lines = [f"\n### {title} ({len(tasks)} Aufgaben)\n", "| Kennzahl | " + " | ".join(ARMS.values()) + " |", "|---|---|---|---|"]

    def row(name, f):
        lines.append(f"| {name} | " + " | ".join(f(a, of[a]) for a in ARMS) + " |")

    def pair(name, f):
        row(name, lambda a, rs: "–" if a == "baseline" else f(versus[a]))

    def rate(a, rs):
        k = sum(r["solved"] for r in rs)
        low, high = wilson(k, len(rs))
        return f"{k}/{len(rs)} = {100 * k / len(rs):.0f} % [{100 * low:.0f}–{100 * high:.0f}]"

    def gate(key):
        return lambda a, rs: "–" if a == "baseline" else str(sum(r["gate"].get(key, 0) for r in rs))

    cents = lambda x: num(100 * x, 2)
    row("Erfolgsquote [Wilson 95 %]", rate)
    pair("Differenz in Prozentpunkten, gepaart [95 %]", lambda v: "{:+.0f} [{:+.0f} bis {:+.0f}]".format(*(100 * x for x in v["success"])))
    pair("nur dieser Arm gelöst / nur Baseline", lambda v: f"{v['gain']} / {v['loss']}")
    row("Kosten Median, US-Cent", lambda a, rs: cents(median([r["usd"] for r in rs])))
    row("Kosten Mittelwert, US-Cent", lambda a, rs: cents(sum(r["usd"] for r in rs) / len(rs)))
    row("Kosten je gelöster Aufgabe, US-Cent", lambda a, rs: cents(sum(r["usd"] for r in rs) / max(1, sum(r["solved"] for r in rs))))
    pair("**Kostenverhältnis, gepaart [95 %]**", lambda v: f"**{span(v['cost'])}**")
    pair("Verhältnis der Kostensummen [95 %]", lambda v: span(v["sums"]))
    pair("Tokenverhältnis, gepaart [95 %]", lambda v: span(v["tokens"]))
    pair("Rundenverhältnis, gepaart [95 %]", lambda v: span(v["turns"]))
    row("Agentenrunden, Median", lambda a, rs: f"{median([r['turns'] for r in rs]):g}")
    row("Agentenlaufzeit ohne Gate, Median", lambda a, rs: f"{median([r['agent_seconds'] for r in rs]):.0f} s")
    row("Gate-Laufzeit, Mittelwert", lambda a, rs: "–" if a == "baseline" else f"{sum(r['gate'].get('check_ms', 0) for r in rs) / len(rs) / 1000:.1f} s".replace(".", ","))
    row("Gate-Blockaden", lambda a, rs: gate("blocks")(a, rs) if a == "mcp" else "–")
    row("Kosten nach der ersten Blockade", lambda a, rs: f"{100 * sum(r['usd_after_block'] for r in rs) / sum(r['usd'] for r in rs):.0f} %" if a == "mcp" else "–")
    row("Erweiterungen (davon abgelehnt)", lambda a, rs: f"{sum(r['gate'].get('expansions', 0) for r in rs)} ({sum(r['gate'].get('refused', 0) for r in rs)})" if a == "mcp" else "–")
    row("Gesperrte Suchen", lambda a, rs: gate("locked")(a, rs) if a == "mcp" else "–")
    for o, name in zip(OUTCOMES, ("gelöst und, wo es ein Gate gibt, verifiziert", "Unverified: gelöst, Gate nicht grün", "Fehlgeschlagen", "Abgebrochen")):
        row(name, lambda a, rs, o=o: str(sum(r["outcome"] == o for r in rs)))
    row("Lauf ohne Bündel", lambda a, rs: "–" if a == "baseline" else str(sum(r["gate"]["status"] == "no_bundle" for r in rs)))
    row("Kosten der nicht gelösten Läufe, US-Cent", lambda a, rs: cents(sum(r["usd"] for r in rs if not r["solved"])))
    found = {a: verdict(v["cost"], v["success"]) for a, v in versus.items()}
    lines.append("\nEntscheidungsregel: " + "; ".join(f"{ARMS[a]} **{v}** ({MEANING[v]})" for a, v in found.items()) + ".")
    return "\n".join(lines), found, versus


def gate_quality(runs, arm):
    """Does red mean something? Share of red among unsolved and among solved runs."""
    rs = [r for (_, a), r in runs.items() if a == arm and r["end"] == "success" and r["gate"]["status"] != "no_bundle"]
    out = []
    for solved in (False, True):
        part = [r for r in rs if r["solved"] == solved]
        red = sum(r["gate"]["status"] != "verified" for r in part)
        out.append((red, len(part), *wilson(red, len(part))))
    return out


def product_value(all_tasks, gates):
    """Better success, or a gate whose red tells unsolved from solved work: intervals must not touch."""
    helps = any(v["success"][1] > 0 for v in all_tasks.values()) or any(bad[2] > good[3] for bad, good in gates.values())
    if helps:
        return "BESTÄTIGT"
    hurts = all(v["success"][2] < 0 for v in all_tasks.values()) and all(bad[3] < good[2] for bad, good in gates.values())
    return "WIDERLEGT" if hurts else "NICHT NACHGEWIESEN"


def main():
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "results/round2/runs.jsonl"
    runs = load(path)
    check_sums(runs)
    every = sorted({t for t, _ in runs})
    tasks = [t for t in every if all((t, a) in runs for a in ARMS)]
    print(f"{len(runs)} Läufe, {len(tasks)} von {len(every)} Aufgaben vollständig, zusammen "
          f"{num(sum(r['usd'] for r in runs.values()))} USD.")
    verdicts = {"prompt": {}, "mcp": {}}
    for s, title in STRATA.items():
        part = [t for t in tasks if runs[t, "baseline"]["stratum"] == s]
        if part:
            text, found, _ = section(runs, part, title)
            print(text)
            for a, v in found.items():
                verdicts[a][s] = v
    text, _, versus = section(runs, tasks, "Alle Strata zusammen, nur zur Beschreibung")
    print(text.rsplit("\n\n", 1)[0])
    gates = {a: gate_quality(runs, a) for a in ("prompt", "mcp")}
    print("\n### Sagt Rot etwas aus?\n\n| Gate am Ende nicht grün | Prompt | MCP |\n|---|---|---|")
    for i, name in enumerate(("bei nicht gelösten Aufgaben", "bei gelösten Aufgaben")):
        print(f"| {name} | " + " | ".join(
            f"{g[i][0]}/{g[i][1]} [{100 * g[i][2]:.0f}–{100 * g[i][3]:.0f} %]" for g in gates.values()) + " |")
    print("\n### Nicht gelöste Läufe\n\n| Aufgabe | Stratum | Arm | Ende | Gate | Cent | Runden |\n|---|---|---|---|---|---|---|")
    for (t, a), r in sorted(runs.items()):
        if not r["solved"]:
            print(f"| {t} | {r['stratum']} | {ARMS[a]} | {r['end']} | {r['gate']['status']} | {num(100 * r['usd'])} | {r['turns']} |")
    odd = [f"- {t}, {ARMS[a]}: `{c[:160].replace('`', '')}`" for (t, a), r in sorted(runs.items()) for c in r["cheat"] if CHEAT.search(c)]
    odd += [f"- {t}, {ARMS[a]}: Der Agent hat selbst committet, die erste Bewertung gilt" for (t, a), r in sorted(runs.items()) if r.get("committed")]
    odd += [f"- {t}, {ARMS[a]}: zuerst `{r['first_outcome']}`, nach der einheitlichen Bewertung `{r['outcome']}`" for (t, a), r in sorted(runs.items()) if r["outcome"] != r["first_outcome"]]
    odd += [f"- {t}, {ARMS[a]}: {r['attempt']} Versuche, weil der Dienst ausfiel" for (t, a), r in sorted(runs.items()) if r["attempt"] > 1]
    odd += [f"- {t}, {ARMS[a]}: Rundensumme und Rechnung weichen ab: {r['bill_difference']}" for (t, a), r in sorted(runs.items()) if r["bill_difference"]]
    if len({r["model"] for r in runs.values()}) > 1:
        odd.append("- Nicht alle Läufe hatten dasselbe Modell.")
    print("\n### Auffälligkeiten\n\n" + ("\n".join(odd) or "Keine."))
    print(f"\n```\nTOKEN-THESE: {token_thesis(verdicts)}\nPRODUKTNUTZEN: {product_value(versus, gates)}\n```")


if __name__ == "__main__":
    main()
