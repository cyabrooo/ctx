# Entscheidungsrunde: Trägt die Token-These?

```
TOKEN-THESE: NICHT NACHGEWIESEN
PRODUKTNUTZEN: NICHT NACHGEWIESEN
```

- **Bündel im Prompt:** keine Ersparnis in keinem Stratum. Kosten zusammen Faktor 1,08 [0,99–1,18], also eher teurer.
  Es spart Runden (0,88 [0,79–0,98]), aber jede Runde trägt mehr Kontext.
- **MCP-Adapter:** in B und C nach Fall C der Entscheidungsregel **verworfen**. Er kostet dort 28 % und 32 % mehr, beide
  Intervalle liegen über 1. In A zeigt der Wert in dieselbe Richtung (1,27 [0,96–1,81]).
- **Erfolg:** ohne ctx 35, Prompt 36, MCP 32 von 50. Kein Unterschied ist belegt, auch keine Gleichwertigkeit.
- **Gate:** Von 17 nicht gelösten MCP-Läufen, die der Agent selbst beendet hat, endeten 14 als „verified“, 2 ohne Änderung
  und nur einer rot. Grün sagt in dieser Messung nichts darüber, ob die Aufgabe gelöst ist.

150 von 150 geplanten Läufen, 50 Aufgaben aus acht echten Repositories, kleinste Modellklasse, zusammen 1,70 USD. Regeln
und Plan standen vorher fest: [DECISION_PLAN.md](DECISION_PLAN.md). Rohdaten:
[runs.jsonl](../bench/results/round2/runs.jsonl). Nachrechnen: `python bench/evaluate.py`.
Die vollständigen Logs und Änderungen der Agenten liegen nicht im Repository: Sie enthalten Code der acht Projekte unter
anderen Lizenzen. Ohne sie lässt sich die Auswertung nachrechnen, die Bewertung der einzelnen Läufe aber nicht.

## Je Stratum

Eckige Klammern sind 95-%-Intervalle. Verhältnisse unter 1 heißen: billiger als ohne ctx.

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

Der Prompt-Arm hat während der Arbeit kein Gate, `ctx verify` lief einmal danach. „Unverified“ heißt dort meist, dass der
Agent eine Datei außerhalb des Bündels geändert hat, oft den neuen Test. Eine Möglichkeit zur Erweiterung hatte er nicht.

## Warum MCP teurer ist

US-Cent je Lauf im Mittel, nach Kostenart:

| | Baseline | Prompt | MCP |
|---|---|---|---|
| Kontext neu schreiben | 0,38 | 0,44 | 0,51 |
| Kontext erneut lesen | 0,26 | 0,28 | 0,39 |
| Ausgabe | 0,38 | 0,37 | 0,39 |

Der Aufschlag kommt fast ganz aus mehr Kontext, nicht aus mehr Ausgabe: 14,8 statt 12,6 Runden im Mittel, davon 3,2 mit
ctx-Werkzeugen. Blockaden erklären rund die Hälfte. Wäre alles nach der ersten Blockade kostenlos, läge der Faktor bei
1,15 [1,03–1,27]. In den 32 Läufen ohne Blockade ist er 1,11 [0,98–1,24]. Beides ist nachträglich gerechnet und nur eine
Beschreibung.

## Kontext und Pflichttests

| | Ergebnis |
|---|---|
| S1 (Rumpf der Seeds fehlt) | behoben, beide Fixtures grün. Nebenwirkung: 1 von 50 Aufgaben bekam gar kein Bündel, weil die vollständigen Seeds nicht ins Budget passten (`networkx-084e8148`) |
| S2 (unbeteiligte Pflichttests) | **nur teilweise behoben**. Beide Fixtures grün, aber in echten Repositories haben 18 von 58 prüfbaren Pflicht-Testdateien (31 %) nichts mit den Seeds zu tun: Sie bleiben grün, wenn man diese absichtlich kaputt macht |
| Pflichttests und die wirklich geänderten Funktionen | 31 von 62 merken deren Ausfall nicht |
| Alle geänderten Dateien im Bündel | 36 von 50 (A 9/10, B 17/20, C 10/20) |
| Alle geänderten Zeilen im Bündel | 22 von 50 (A 4/10, B 10/20, C 8/20). In 28 fehlt eine notwendige Definition ganz oder teilweise |
| Einfache Wortsuche mit 12.000 Tokens | alle Dateien in 20 von 50; das Bündel braucht im Median 4.359 Tokens, die Suche 11.737 |

Das Bündel findet die richtigen Dateien also klar öfter als eine Wortsuche und mit weniger Text. In Kosten oder Erfolg
schlägt sich das nicht nieder. Selbst bei den 22 Aufgaben mit vollständigem Bündel lösen die Arme etwa gleich viel
(18 ohne, 19 Prompt, 17 MCP). Der Agent findet die Stelle hier auch allein. Die Pflichttests sind nur in
Python-Projekten geprüft (`bench/required.py`, 32 Aufgaben).

## Fehlgeschlagene Läufe

Baseline 15, Prompt 14, MCP 18 (davon einer am Zeitlimit). Zehn Aufgaben hat kein Arm gelöst. Durchgesehen sind die
Aufgaben, die nur ein ctx-Arm verfehlt hat, und die Läufe ohne Änderung. Die Ursachen sind Einschätzungen aus Log und
Vergleich mit der echten Lösung:

| Lauf | Ursache | Durch ctx? |
|---|---|---|
| ansible-78c337b8, Prompt | behebt eine andere Stelle als die echte Lösung | möglich: Im Bündel stand 1 von 8 Zeilen |
| scrapy-bb6dc3ee, Prompt | gleiche Idee, aber anders gebaut | nein, eher Zufall |
| sphinx-2ac430c6, Prompt und MCP | sehr knapper Text, falsche Stelle geändert | möglich: Die Datei fehlte im Bündel |
| django-102c3c32, MCP | weist ungültige Werte ab, statt sie umzurechnen | nein |
| hono-24f5adac, MCP | falsche Datei geändert, obwohl die richtige im Bündel stand | nein |
| vue-374a046f, MCP | richtige Datei, falsche Funktion | möglich: Die Datei war im Bündel, die 2 nötigen Zeilen nicht |
| django-5d6d1f05, MCP | gibt auf: „Grep und rg sind gesperrt, das Bündel ist voll“ | **ja**, Suchsperre. Die anderen Arme scheiterten auch |
| sphinx-f578eedb, MCP | ändert nichts, hält die Aufgabe für unklar | nein, Baseline scheiterte auch |
| prettier-35a7fb93, MCP | Zeitlimit nach einer Blockade | möglich; die Baseline scheiterte auch |

Kosten bis zum Ende oder Abbruch stehen bei jedem Lauf:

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

## Ausschlüsse und Abweichungen

- **Aufgaben:** Alle 121 geprüften Kandidaten mit Grund stehen in
  [mining.jsonl](../bench/results/round2/mining.jsonl). Aus dem Ergebnis ist keine Aufgabe und kein Lauf ausgeschlossen.
- **Wiederholungen:** keine. Der Dienst fiel nie aus.
- **Bewertung berichtigt, nach 8 Läufen:** Tests des Agenten entscheiden nicht mehr mit. Das ändert drei Läufe derselben
  Aufgabe (`prettier-089c328c`), einen je Arm, und damit keinen Vergleich.
- **Bewertung berichtigt, nach dem Ende:** In einem Lauf (`vue-374a046f`, Baseline) hatte der Agent selbst committet. Seine
  Änderung war deshalb nicht gespeichert, und die Nachbewertung sah nichts. Hier gilt die erste Bewertung
  (`success`), die auf dem echten Stand lief. Ohne diese Korrektur hätte die Baseline 34 statt 35.
- **Gemeinsame Umgebung:** Ein MCP-Lauf (`scrapy-63d5ce62`) hat in der scrapy-Umgebung ein Paket nachinstalliert. Spätere
  scrapy-Läufe aller Arme sahen es. Die Nachbewertung kam bei allen scrapy-Läufen zum selben Ergebnis.
- **Kein Lauf** hat auf Lösungen, Aufgabendateien oder das Netz nach einer Lösung zugegriffen (alle 150 Logs durchsucht).
- **Default-Permission-Modus:** getrennt geprüft, siehe [DECISION_BASELINE.md](DECISION_BASELINE.md). Dort lehnt Claude Code
  ohne Nachfrage `ctx_seed`, Bash und Edit ab, der Adapter wirkt also nicht. Interaktiv ist er **nicht geprüft**.

## Was diese Zahlen nicht sagen

- **Nur die kleinste Modellklasse**, ein Lauf je Aufgabe. Größere Modelle können anders reagieren.
- **Bestätigung war nicht erreichbar:** Fünf Prozentpunkte sind mit 50 Aufgaben nicht zeigbar (Einwand E7).
- **Kleine Änderungen:** höchstens 60 Zeilen in höchstens vier Dateien. Über große Umbauten sagt der Test nichts.
- **Öffentliche Projekte:** Das Modell kennt den Code womöglich. Das trifft alle Arme, kann aber den Wert von Kontext
  verkleinern. Für privaten Code ist die Frage offen.
- **Coverage-Kanten** kamen nicht vor, weil keine Aufgabe einen Coverage-Bericht mitbringt.
- **Sechs Intervalle ohne Korrektur.** Mit einer strengen Korrektur (Bonferroni) hielte für MCP
  Stratum B stand, C knapp nicht. Beide Strata und die Zusammenfassung zeigen aber in dieselbe Richtung.

## Zehn Fragen zur Selbstprüfung

1. **Hat ctx Tokenkosten gesenkt?** Nein. Prompt 1,08, MCP 1,29.
2. **Wo?** In keinem Stratum. Runden sinken im Prompt-Arm, Kosten nicht.
3. **Blieb die Erfolgsquote erhalten?** Offen. Prompt +2 Punkte [−10 bis +14], MCP −6 [−17 bis +4].
4. **Ist der Kontext vollständiger?** Als bei einer Wortsuche ja (36 statt 20 von 50). Vollständig ist er in 22 von 50.
5. **Weniger irrelevante Pflichttests?** In den Fixtures ja, in echten Repositories sind noch 31 % unbeteiligt.
6. **Verursacht das Gate Kosten?** Ja. 15 % der MCP-Kosten fallen nach der ersten Blockade an, dazu 16 s Testzeit je Lauf.
7. **Ist Prompt wirtschaftlicher als MCP?** In dieser Messung ja, in jedem Stratum. Ein direkter Test war nicht geplant.
8. **Hat ctx eigenständigen Nutzen ohne Ersparnis?** Nicht nachgewiesen. Der Kandidat dafür, das Gate, trennt gelöst nicht
   von ungelöst.
9. **Welche Entscheidungen sind zu hinterfragen?** Die Suchsperre, die Blockade wegen `outside_bundle`: 17 der 18
   beanstandeten Dateien waren Tests, meist der neue Test, um den die Aufgabe bat. Außerdem Pflichttests aus Namen
   und Importen und MCP als Standardweg.
10. **Was ist rational als Nächstes?** Siehe unten.

## Entscheidung

Nach der Regel im Auftrag (Fall B für Prompt, Fall C für MCP):

1. **Kein weiteres Token-Tuning** und keine Aussage „spart Tokens“, nirgends.
2. **Der MCP-Adapter in dieser Form wird nicht empfohlen.** Wer ctx nutzen will, gibt das Bündel in den Prompt.
3. **Kein Ausbau**, bis ein eigener Nutzen belegt ist. Die einzige offene Hypothese mit Substanz ist Änderungssicherheit:
   Findet ctx übersehene Aufrufer und Tests bei Änderungen über mehrere Dateien? Diese Runde konnte das nicht testen, ihre
   Aufgaben sind zu klein.
4. **Vorschlag für die eine nächste Messung:** 30 Aufgaben mit geänderter Signatur und mindestens drei Aufrufdateien.
   Einziges Kriterium, vorher festgelegt: Meldet das Gate unvollständige Änderungen deutlich öfter rot als vollständige?
   Wenn nein, das Projekt als abgeschlossenes Experiment veröffentlichen.
