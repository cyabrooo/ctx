#!/usr/bin/env python3
"""Turns the results of run.py into a report.   python bench/report.py [results.jsonl] > REPORT.md

The output depends on the input file only: same results, same report, byte for byte.
"""
import json
import pathlib
import random
import sys

from common import HERE, difference, median, wilson

ROUNDS = 10000


def pct(x):
    return f"{100 * x:.0f} %"


def by_arm(rows, arm):
    return [r for r in rows if r["arm"] == arm]


def ratio_interval(pairs):
    """Bootstrap interval for the ratio of sums, resampling tasks. Pairs are (ctx, plain)."""
    rng = random.Random(0)
    ratios = []
    for _ in range(ROUNDS):
        s = [pairs[rng.randrange(len(pairs))] for _ in pairs]
        ratios.append(sum(a for a, _ in s) / max(1e-12, sum(b for _, b in s)))
    ratios.sort()
    total = sum(a for a, _ in pairs) / max(1e-12, sum(b for _, b in pairs))
    return total, ratios[int(0.025 * ROUNDS)], ratios[int(0.975 * ROUNDS)]


NAMES = {"plain": "ohne", "bundle": "Bündel im Prompt", "ctx": "MCP-Adapter"}


def arms_in(rows):
    have = {r["arm"] for r in rows}
    return [a for a in NAMES if a in have]


def table(rows):
    arms = arms_in(rows)
    out = ["| | " + " | ".join(NAMES[a] for a in arms) + " |", "|---" * (len(arms) + 1) + "|"]

    def row(name, f):
        out.append(f"| {name} | " + " | ".join(f(by_arm(rows, a)) for a in arms) + " |")

    def success(rs):
        k, n = sum(r["success"] for r in rs), len(rs)
        low, high = wilson(k, n)
        return f"{k} von {n} = {pct(k / n)} [{pct(low)}, {pct(high)}]"

    def per_solution(key, form):
        return lambda rs: form(sum(r[key] for r in rs) / max(1, sum(r["success"] for r in rs)))

    def wrong(rs):
        return pct(sum(r["files_wrong"] for r in rs) / max(1, sum(r["files_seen"] for r in rs)))

    def first(rs):
        found = [r["first_right_turn"] for r in rs if r["first_right_turn"]]
        return f"{median(found):g} (nie: {len(rs) - len(found)})"

    row("**Erfolgsquote** [95-%-Wilson-Intervall]", success)
    row("Tokens pro Lösung", per_solution("tokens", lambda x: f"{x:,.0f}".replace(",", ".")))
    row("Kosten pro Lösung", per_solution("usd", lambda x: f"{x:.4f} USD".replace(".", ",")))
    row("Runden je Lauf, Median", lambda rs: f"{median([r['turns'] for r in rs]):g}")
    row("Runde der ersten richtigen Datei, Median", first)
    row("Gesehene Dateien je Lauf, Median", lambda rs: f"{median([r['files_seen'] for r in rs]):g}")
    row("Anteil falscher Dateien an den gesehenen", wrong)
    row("Dauer je Lauf, Median", lambda rs: f"{median([r['seconds'] for r in rs]):g} s")
    return "\n".join(out)


def comparison(rows):
    plain, tasks = by_arm(rows, "plain"), sorted({r["task"] for r in rows})
    out = ["| gegenüber „ohne“ | " + " | ".join(NAMES[a] for a in arms_in(rows)[1:]) + " |",
           "|---" * len(arms_in(rows)) + "|"]
    cells = {"Erfolgsquote, Differenz in Prozentpunkten": [], "Tokens, Faktor": [], "Kosten, Faktor": [],
             "Runden, Faktor": []}
    names = list(cells)
    for arm in arms_in(rows)[1:]:
        ctx = by_arm(rows, arm)
        d, low, high = difference(
            sum(r["success"] for r in ctx), len(ctx), sum(r["success"] for r in plain), len(plain))
        cells[names[0]].append(f"{100 * d:+.0f} [{100 * low:+.0f}, {100 * high:+.0f}]")
        for key, name in zip(("tokens", "usd", "turns"), names[1:]):
            pairs = []
            for t in tasks:
                a = [r[key] for r in ctx if r["task"] == t]
                b = [r[key] for r in plain if r["task"] == t]
                if a and b:
                    pairs.append((sum(a) / len(a), sum(b) / len(b)))
            r, low, high = ratio_interval(pairs)
            cells[name].append(f"{r:.2f} [{low:.2f}, {high:.2f}]".replace(".", ","))
    out += [f"| {name} | " + " | ".join(c) + " |" for name, c in cells.items()]
    out.append("\nIn Klammern 95-%-Intervalle: Newcombe für die Differenz, Bootstrap über die Aufgaben für die Faktoren.")
    return "\n".join(out)


def main():
    path = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else HERE / "results/round1/test.jsonl"
    rows = sorted((json.loads(x) for x in path.read_text().splitlines()),
                  key=lambda r: (r["task"], r["arm"], r["repeat"]))
    print("## Alle Aufgaben\n")
    print(table(rows) + "\n\n" + comparison(rows))
    for kind, name in (("issue", "Nur Beschreibung"), ("trace", "Beschreibung und Testausgabe")):
        part = [r for r in rows if r["kind"] == kind]
        if part:
            print(f"\n## {name}\n\n{table(part)}\n\n{comparison(part)}")
    arms = arms_in(rows)
    print("\n## Je Aufgabe\n\nGelöst, Tokens, Runden.\n")
    print("| Aufgabe | Art | " + " | ".join(NAMES[a] for a in arms) + " |\n" + "|---" * (len(arms) + 2) + "|")
    for t in sorted({r["task"] for r in rows}):
        cells = []
        for arm in arms:
            cells.append("; ".join(f"{'ja' if r['success'] else '**nein**'}, {r['tokens'] // 1000}k, {r['turns']}"
                                   for r in rows if r["task"] == t and r["arm"] == arm))
        kind = next(r["kind"] for r in rows if r["task"] == t)
        print(f"| {t} | {kind} | " + " | ".join(cells) + " |")
    odd = [r for r in rows if r["cheat"] or r["end"] != "success"]
    print("\n## Auffälligkeiten\n")
    for r in odd:
        what = [f"Ende: {r['end']}"] if r["end"] != "success" else []
        what += [f"verdächtiger Befehl: `{c[:160].replace('`', '')}`" for c in r["cheat"]]
        print(f"- {r['task']}, {r['arm']}: " + "; ".join(what))
    if not odd:
        print("Keine: kein Lauf brach ab, keiner griff auf Cache, Netz oder Aufgabendateien zu.")
    print(f"\n{len(rows)} Läufe, zusammen {sum(r['usd'] for r in rows):.2f} USD.".replace(".", ",", 1))


if __name__ == "__main__":
    main()
