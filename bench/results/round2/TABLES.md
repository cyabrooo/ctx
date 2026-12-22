150 Läufe, 50 von 50 Aufgaben vollständig, zusammen 1,70 USD.

### A: known_path (10 Aufgaben)

| Kennzahl | Baseline | Prompt | MCP |
|---|---|---|---|
| Erfolgsquote [Wilson 95 %] | 6/10 = 60 % [31–83] | 6/10 = 60 % [31–83] | 7/10 = 70 % [40–89] |
| Differenz in Prozentpunkten, gepaart [95 %] | – | +0 [-34 bis +34] | +10 [-21 bis +40] |
| nur dieser Arm gelöst / nur Baseline | – | 1 / 1 | 1 / 0 |
| Kosten Median, US-Cent | 0,86 | 0,76 | 1,01 |
| Kosten Mittelwert, US-Cent | 0,97 | 0,99 | 1,44 |
| Kosten je gelöster Aufgabe, US-Cent | 1,62 | 1,65 | 2,06 |
| **Kostenverhältnis, gepaart [95 %]** | – | **1,02 [0,86–1,26]** | **1,27 [0,96–1,81]** |
| Verhältnis der Kostensummen [95 %] | – | 1,02 [0,86–1,28] | 1,49 [0,94–2,39] |
| Tokenverhältnis, gepaart [95 %] | – | 0,99 [0,78–1,29] | 1,48 [1,00–2,40] |
| Rundenverhältnis, gepaart [95 %] | – | 0,93 [0,77–1,14] | 1,28 [0,94–1,83] |
| Agentenrunden, Median | 10.5 | 9 | 13.5 |
| Agentenlaufzeit ohne Gate, Median | 54 s | 40 s | 53 s |
| Gate-Laufzeit, Mittelwert | – | 7,8 s | 4,6 s |
| Gate-Blockaden | – | – | 4 |
| Kosten nach der ersten Blockade | – | – | 18 % |
| Erweiterungen (davon abgelehnt) | – | – | 18 (0) |
| Gesperrte Suchen | – | – | 9 |
| gelöst und, wo es ein Gate gibt, verifiziert | 6 | 3 | 6 |
| Unverified: gelöst, Gate nicht grün | 0 | 3 | 1 |
| Fehlgeschlagen | 4 | 4 | 3 |
| Abgebrochen | 0 | 0 | 0 |
| Lauf ohne Bündel | – | 1 | 0 |
| Kosten der nicht gelösten Läufe, US-Cent | 4,71 | 4,50 | 3,42 |

Entscheidungsregel: Prompt **B** (keine Ersparnis nachgewiesen); MCP **B** (keine Ersparnis nachgewiesen).

### B: unknown_path (20 Aufgaben)

| Kennzahl | Baseline | Prompt | MCP |
|---|---|---|---|
| Erfolgsquote [Wilson 95 %] | 13/20 = 65 % [43–82] | 14/20 = 70 % [48–85] | 10/20 = 50 % [30–70] |
| Differenz in Prozentpunkten, gepaart [95 %] | – | +5 [-16 bis +27] | -15 [-36 bis +4] |
| nur dieser Arm gelöst / nur Baseline | – | 2 / 1 | 0 / 3 |
| Kosten Median, US-Cent | 0,83 | 0,99 | 1,21 |
| Kosten Mittelwert, US-Cent | 1,06 | 1,15 | 1,34 |
| Kosten je gelöster Aufgabe, US-Cent | 1,63 | 1,65 | 2,69 |
| **Kostenverhältnis, gepaart [95 %]** | – | **1,06 [0,90–1,24]** | **1,28 [1,08–1,52]** |
| Verhältnis der Kostensummen [95 %] | – | 1,09 [0,89–1,33] | 1,27 [1,06–1,55] |
| Tokenverhältnis, gepaart [95 %] | – | 1,07 [0,84–1,36] | 1,48 [1,20–1,84] |
| Rundenverhältnis, gepaart [95 %] | – | 0,86 [0,71–1,06] | 1,11 [0,94–1,32] |
| Agentenrunden, Median | 10.5 | 11 | 14 |
| Agentenlaufzeit ohne Gate, Median | 49 s | 52 s | 51 s |
| Gate-Laufzeit, Mittelwert | – | 4,3 s | 9,4 s |
| Gate-Blockaden | – | – | 9 |
| Kosten nach der ersten Blockade | – | – | 12 % |
| Erweiterungen (davon abgelehnt) | – | – | 38 (2) |
| Gesperrte Suchen | – | – | 20 |
| gelöst und, wo es ein Gate gibt, verifiziert | 13 | 4 | 10 |
| Unverified: gelöst, Gate nicht grün | 0 | 10 | 0 |
| Fehlgeschlagen | 7 | 6 | 10 |
| Abgebrochen | 0 | 0 | 0 |
| Lauf ohne Bündel | – | 0 | 0 |
| Kosten der nicht gelösten Läufe, US-Cent | 7,76 | 9,33 | 16,36 |

Entscheidungsregel: Prompt **B** (keine Ersparnis nachgewiesen); MCP **C** (verworfen).

### C: large_repo (20 Aufgaben)

| Kennzahl | Baseline | Prompt | MCP |
|---|---|---|---|
| Erfolgsquote [Wilson 95 %] | 16/20 = 80 % [58–92] | 16/20 = 80 % [58–92] | 15/20 = 75 % [53–89] |
| Differenz in Prozentpunkten, gepaart [95 %] | – | +0 [-20 bis +20] | -5 [-24 bis +12] |
| nur dieser Arm gelöst / nur Baseline | – | 1 / 1 | 0 / 1 |
| Kosten Median, US-Cent | 0,69 | 0,71 | 0,93 |
| Kosten Mittelwert, US-Cent | 1,00 | 1,06 | 1,16 |
| Kosten je gelöster Aufgabe, US-Cent | 1,25 | 1,32 | 1,55 |
| **Kostenverhältnis, gepaart [95 %]** | – | **1,13 [1,00–1,29]** | **1,32 [1,05–1,63]** |
| Verhältnis der Kostensummen [95 %] | – | 1,06 [0,94–1,23] | 1,16 [0,83–1,62] |
| Tokenverhältnis, gepaart [95 %] | – | 1,10 [0,92–1,32] | 1,53 [1,14–2,01] |
| Rundenverhältnis, gepaart [95 %] | – | 0,87 [0,76–0,99] | 1,19 [0,96–1,45] |
| Agentenrunden, Median | 8.5 | 7 | 11 |
| Agentenlaufzeit ohne Gate, Median | 30 s | 36 s | 52 s |
| Gate-Laufzeit, Mittelwert | – | 20,1 s | 28,0 s |
| Gate-Blockaden | – | – | 16 |
| Kosten nach der ersten Blockade | – | – | 17 % |
| Erweiterungen (davon abgelehnt) | – | – | 41 (7) |
| Gesperrte Suchen | – | – | 19 |
| gelöst und, wo es ein Gate gibt, verifiziert | 16 | 7 | 11 |
| Unverified: gelöst, Gate nicht grün | 0 | 9 | 4 |
| Fehlgeschlagen | 4 | 4 | 4 |
| Abgebrochen | 0 | 0 | 1 |
| Lauf ohne Bündel | – | 0 | 0 |
| Kosten der nicht gelösten Läufe, US-Cent | 8,61 | 6,41 | 7,28 |

Entscheidungsregel: Prompt **B** (keine Ersparnis nachgewiesen); MCP **C** (verworfen).

### Alle Strata zusammen, nur zur Beschreibung (50 Aufgaben)

| Kennzahl | Baseline | Prompt | MCP |
|---|---|---|---|
| Erfolgsquote [Wilson 95 %] | 35/50 = 70 % [56–81] | 36/50 = 72 % [58–83] | 32/50 = 64 % [50–76] |
| Differenz in Prozentpunkten, gepaart [95 %] | – | +2 [-10 bis +14] | -6 [-17 bis +4] |
| nur dieser Arm gelöst / nur Baseline | – | 4 / 3 | 1 / 4 |
| Kosten Median, US-Cent | 0,80 | 0,78 | 1,11 |
| Kosten Mittelwert, US-Cent | 1,02 | 1,08 | 1,29 |
| Kosten je gelöster Aufgabe, US-Cent | 1,46 | 1,50 | 2,02 |
| **Kostenverhältnis, gepaart [95 %]** | – | **1,08 [0,99–1,18]** | **1,29 [1,14–1,47]** |
| Verhältnis der Kostensummen [95 %] | – | 1,06 [0,96–1,19] | 1,27 [1,05–1,54] |
| Tokenverhältnis, gepaart [95 %] | – | 1,06 [0,93–1,21] | 1,50 [1,27–1,78] |
| Rundenverhältnis, gepaart [95 %] | – | 0,88 [0,79–0,98] | 1,18 [1,04–1,34] |
| Agentenrunden, Median | 10 | 9.5 | 13.5 |
| Agentenlaufzeit ohne Gate, Median | 45 s | 40 s | 52 s |
| Gate-Laufzeit, Mittelwert | – | 11,3 s | 15,9 s |
| Gate-Blockaden | – | – | 29 |
| Kosten nach der ersten Blockade | – | – | 15 % |
| Erweiterungen (davon abgelehnt) | – | – | 97 (9) |
| Gesperrte Suchen | – | – | 48 |
| gelöst und, wo es ein Gate gibt, verifiziert | 35 | 14 | 27 |
| Unverified: gelöst, Gate nicht grün | 0 | 22 | 5 |
| Fehlgeschlagen | 15 | 14 | 17 |
| Abgebrochen | 0 | 0 | 1 |
| Lauf ohne Bündel | – | 1 | 0 |
| Kosten der nicht gelösten Läufe, US-Cent | 21,07 | 20,24 | 27,06 |

### Sagt Rot etwas aus?

| Gate am Ende nicht grün | Prompt | MCP |
|---|---|---|
| bei nicht gelösten Aufgaben | 11/14 [52–92 %] | 3/17 [6–41 %] |
| bei gelösten Aufgaben | 21/35 [44–74 %] | 5/32 [7–32 %] |

### Nicht gelöste Läufe

| Aufgabe | Stratum | Arm | Ende | Gate | Cent | Runden |
|---|---|---|---|---|---|---|
| ansible-78c337b8 | C | Prompt | success | verified | 1,88 | 16 |
| django-102c3c32 | C | MCP | success | verified | 1,12 | 13 |
| django-308b6d6a | C | Baseline | success | none | 0,29 | 5 |
| django-308b6d6a | C | MCP | success | verified | 0,78 | 9 |
| django-308b6d6a | C | Prompt | success | unverified | 0,61 | 7 |
| django-5d6d1f05 | C | Baseline | success | none | 1,77 | 20 |
| django-5d6d1f05 | C | MCP | success | unchanged | 0,70 | 7 |
| django-5d6d1f05 | C | Prompt | success | unverified | 1,35 | 14 |
| django-8e3dec67 | C | Baseline | success | none | 1,85 | 26 |
| django-8e3dec67 | C | MCP | success | verified | 2,55 | 26 |
| django-8e3dec67 | C | Prompt | success | unverified | 2,57 | 28 |
| hono-24f5adac | B | MCP | success | verified | 1,51 | 18 |
| hono-7d3fc310 | B | Baseline | success | none | 0,39 | 9 |
| hono-7d3fc310 | B | MCP | success | verified | 0,74 | 8 |
| hono-accfec97 | B | Baseline | success | none | 1,56 | 15 |
| hono-accfec97 | B | MCP | success | verified | 2,39 | 30 |
| hono-accfec97 | B | Prompt | success | unverified | 1,49 | 11 |
| networkx-78192bab | B | Baseline | success | none | 2,36 | 25 |
| networkx-78192bab | B | MCP | success | verified | 2,47 | 17 |
| networkx-78192bab | B | Prompt | success | unverified | 2,57 | 21 |
| networkx-a4dde6c9 | B | Baseline | success | none | 0,70 | 8 |
| networkx-a4dde6c9 | B | MCP | success | verified | 0,48 | 8 |
| networkx-c2da70be | A | Baseline | success | none | 0,75 | 9 |
| networkx-c2da70be | A | Prompt | success | verified | 0,64 | 6 |
| prettier-35a7fb93 | C | Baseline | success | none | 4,70 | 46 |
| prettier-35a7fb93 | C | MCP | timeout | unverified | 2,12 | 24 |
| scrapy-63d5ce62 | B | Baseline | success | none | 1,07 | 13 |
| scrapy-63d5ce62 | B | MCP | success | unverified | 3,05 | 28 |
| scrapy-63d5ce62 | B | Prompt | success | unverified | 1,10 | 13 |
| scrapy-bb6dc3ee | A | Prompt | success | unverified | 2,06 | 20 |
| scrapy-e8c708f8 | B | Baseline | success | none | 0,79 | 10 |
| scrapy-e8c708f8 | B | MCP | success | verified | 1,20 | 11 |
| scrapy-e8c708f8 | B | Prompt | success | verified | 0,96 | 9 |
| sphinx-2ac430c6 | B | MCP | success | verified | 2,02 | 24 |
| sphinx-2ac430c6 | B | Prompt | success | unverified | 2,02 | 23 |
| sphinx-f578eedb | A | Baseline | success | none | 1,98 | 20 |
| sphinx-f578eedb | A | MCP | success | unchanged | 1,49 | 17 |
| vue-0021d1b9 | A | Baseline | success | none | 0,72 | 10 |
| vue-0021d1b9 | A | MCP | success | verified | 1,05 | 14 |
| vue-0021d1b9 | A | Prompt | success | unverified | 0,68 | 6 |
| vue-2fec7d53 | A | Baseline | success | none | 1,24 | 17 |
| vue-2fec7d53 | A | MCP | success | verified | 0,88 | 9 |
| vue-2fec7d53 | A | Prompt | success | unverified | 1,12 | 18 |
| vue-374a046f | B | MCP | success | verified | 1,29 | 14 |
| vue-c38f697f | B | Baseline | success | none | 0,88 | 14 |
| vue-c38f697f | B | MCP | success | verified | 1,21 | 14 |
| vue-c38f697f | B | Prompt | success | unverified | 1,20 | 16 |

### Auffälligkeiten

- hono-24f5adac, Prompt: `{"command": "npx --yes prettier@3 --no-semi --single-quote --jsx-single-quote --print-width 100 --trailing-comma es5 --tab-width 2 --end-of-line lf --write src/`
- hono-accfec97, Baseline: `{"command": "for f in src/client/utils.ts src/client/utils.test.ts src/client/client.test.ts; do git show HEAD:$f > /tmp/orig.ts; echo \"$f HEAD: $(npx prettier`
- prettier-4214da96, Prompt: `{"command": "sort -u /tmp/after.txt | sed 's/ (.*//' | head -30; npx eslint src/language-js/print/enum.js src/language-js/print/flow.js src/language-js/print/ob`
- scrapy-63d5ce62, MCP: `{"command": "git stash -q && ./run-tests tests/test_utils_request.py 2>&1 | tail -2; git stash pop -q && git status --short", "description": "Check whether the `
- scrapy-63d5ce62, MCP: `{"command": "/home/user/ctx/bench/cache/env/scrapy/venv/bin/python -m pip install -q \"httpx2[http2,socks]>=2.0.0\" 2>&1 | tail -5; /home/user/ctx/bench/cache/e`
- vue-2fec7d53, Baseline: `{"command": "npx prettier --write packages/vue-compat/__tests__/componentProps.spec.ts packages/runtime-core/src/componentProps.ts >/dev/null 2>&1; npx eslint p`
- vue-2fec7d53, Prompt: `{"command": "npx prettier --write packages/runtime-core/src/componentProps.ts packages/runtime-core/__tests__/componentProps.spec.ts >/dev/null 2>&1; git stash `
- vue-2fec7d53, Prompt: `{"command": "npx prettier --write packages/runtime-core/__tests__/componentProps.spec.ts >/dev/null 2>&1; git stash push packages/runtime-core/src/componentProp`
- vue-374a046f, Baseline: Der Agent hat selbst committet, die erste Bewertung gilt
- prettier-089c328c, Baseline: zuerst `fail`, nach der einheitlichen Bewertung `success`
- prettier-089c328c, MCP: zuerst `fail`, nach der einheitlichen Bewertung `unverified`
- prettier-089c328c, Prompt: zuerst `fail`, nach der einheitlichen Bewertung `unverified`

```
TOKEN-THESE: NICHT NACHGEWIESEN
PRODUKTNUTZEN: NICHT NACHGEWIESEN
```
