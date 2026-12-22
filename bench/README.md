# Bench

Löst ein Agent mit Bündel echte Fehler mindestens so oft wie ohne, und braucht er dafür weniger? Dieser Ordner ist
nicht Teil des ctx-Binarys: Er braucht Netz (einmalig), Python und Node und im zweiten Teil einen Agenten mit Zugang.

## Aufgaben

Je 20 im Testsatz (`tasks/test.json`) und im Dev-Satz (`tasks/dev.json`), halb Django (Python), halb Hono
(TypeScript). Es sind echte Fehlerbehebungen, nach fester Regel aus der Historie gezogen und nicht von Hand
ausgesucht; die Regel steht in [mine.py](mine.py). Jede Aufgabe hat

- den Text der Commit-Nachricht, ohne Ticketnummern und Danksagungen,
- den Commit davor als Ausgangspunkt (spätere Commits kennt das Arbeitsverzeichnis nicht),
- die Tests der echten Lösung als Erfolgskriterium: vorher rot, nachher grün,
- die Dateien, die die echte Lösung geändert hat.

Bei der Hälfte (`trace`) liegen die roten Tests schon im Repository und ihre Ausgabe steht in der Aufgabe. Bei der
anderen (`issue`) gibt es nur den Text, und die Tests kommen erst zur Auswertung dazu.

ctx wurde nur mit dem Dev-Satz verbessert. Der Testsatz lief danach genau einmal. Das Ergebnis steht in
[docs/BENCH.md](../docs/BENCH.md).

Runde 2 hat 50 neue Aufgaben aus acht Projekten (`tasks/round2.json`) in drei Strata: Datei genannt (10), Datei nicht
genannt (20), Repository über 5.000 Dateien (20). Gezogen mit `python bench/mine.py round2`, alle geprüften Kandidaten
mit Ausschlussgrund stehen in `results/round2/mining.jsonl`. Plan und Regeln der Auswertung standen vor dem ersten Lauf
fest: [docs/DECISION_PLAN.md](../docs/DECISION_PLAN.md).

## Ablauf

```
python bench/common.py                      # Projekte holen und einrichten, ca. 15 s, 100 MB + 850 MB
python bench/check.py                       # alle Aufgaben: vorher rot, nachher grün? ca. 1 min
python bench/retrieval.py test              # Teil 1: Findet das Bündel die richtigen Dateien? ohne Modell, ca. 1 min
python bench/run.py --model MODELL --budget 5 --out work/neu.jsonl     # Teil 2: Agent, alle Arme
python bench/report.py                      # Bericht zu Runde 1
python bench/judge.py > bench/results/round2/runs.jsonl    # Runde 2 einheitlich bewerten
python bench/evaluate.py                    # Tabellen und Urteil zu Runde 2
python bench/required.py                    # Haben die Pflichttests mit den Seeds zu tun? ohne Modell
python -m unittest discover -s bench        # Tests der Statistik
```

`ctx` muss im `PATH` liegen. `run.py` benutzt Claude Code, mischt die Reihenfolge mit festem Startwert, startet
keinen Lauf mehr, wenn das Geldlimit erreicht werden könnte, und setzt einen abgebrochenen Bench fort.

## Arme

| | `baseline` | `prompt` | `mcp` |
|---|---|---|---|
| Modell, Commit, Aufgabe, Limits, eingebaute Werkzeuge | gleich | gleich | gleich |
| zusätzlich | – | das Bündel steht im Prompt | die Dateien aus [adapters/claude](../adapters/claude/files), vier ctx-Werkzeuge |

In Runde 1 hießen sie `plain`, `bundle` und `ctx`. `prompt` misst den Wert des Bündels allein, `mcp` den ganzen Adapter
mit MCP-Server, Suchsperre und Gate. Dort nennt der Aufgabentext ctx nicht. Gemessen wird also auch, ob der Agent es von
selbst richtig benutzt. `prompt` hat während der Arbeit kein Gate; `ctx verify` läuft einmal danach.

## Ausgang eines Laufs

| | Agent kam selbst zum Ende | Tests der echten Lösung | Gate |
|---|---|---|---|
| `success` | ja | grün | grün; `baseline` hat keins |
| `unverified` | ja | grün | rot, oder es gab kein Bündel |
| `fail` | ja | rot | egal |
| `abort` | nein: Zeit, Geld oder Fehler | egal | egal |

Das eigene Gate entscheidet also nie über den Erfolg. Alle vier Ausgänge gehen mit ihren Kosten in die Auswertung ein.

## Kosten

[ledger.py](ledger.py) rechnet jeden Lauf aus den einzelnen Modellantworten zusammen: Input, Output, Cache-Read und
Cache-Write, je mit Listenpreis. Damit sind auch abgebrochene Läufe erfasst, für die es keine Endabrechnung gibt. Jede
Ergebniszeile enthält alle Runden, die Summe ist also ohne das Rohprotokoll nachrechenbar. Zur Kontrolle vergleicht
`run.py` sie mit der Endabrechnung von Claude Code (`bill_difference`).

- `usd_after_block`: Kosten aller Runden nach der ersten Blockade, also was das Gate an Modellarbeit auslöst.
- `gate`: Bündel, Erweiterungen (auch abgelehnte, mit Grund), gesperrte Suchen, Blockaden, Prüfungen, mit Tokens und
  Millisekunden.
- `agent_seconds`: Laufzeit ohne die Prüfungen, `seconds` mit.

**Grenzen:** Wird ein Lauf mitten in einer Antwort abgebrochen, zählt sie mit ihrem Input; ihr Output ist unbekannt.
Rechenzeit von ctx hat keinen Preis und steht nur als Zeit da. Die Preise sind Listenpreise, nicht die eines Vertrags.

## Weitere Messgrößen

- **Gesehene Dateien**: gelesen, geändert, in einem Befehl genannt oder im Bündel enthalten. Trefferlisten von Suchen
  zählen nicht mit. Das begünstigt den Arm ohne Bündel.
- **Falsche Dateien**: gesehen, aber von der echten Lösung nicht geändert. Eine Datei kann trotzdem nützlich gewesen
  sein.

Zugriffe auf Cache, Netz oder Aufgabendateien meldet der Bericht als Auffälligkeit.
