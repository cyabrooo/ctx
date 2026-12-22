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

## Ablauf

```
python bench/common.py                      # Projekte holen und einrichten, ca. 15 s, 100 MB + 850 MB
python bench/check.py                       # alle Aufgaben: vorher rot, nachher grün? ca. 1 min
python bench/retrieval.py test              # Teil 1: Findet das Bündel die richtigen Dateien? ohne Modell, ca. 1 min
python bench/run.py --model MODELL --budget 5 --out work/neu.jsonl     # Teil 2: Agent, alle Arme
python bench/report.py bench/work/neu.jsonl
python -m unittest discover -s bench        # Tests der Statistik
```

`ctx` muss im `PATH` liegen. `run.py` benutzt Claude Code, mischt die Reihenfolge mit festem Startwert, startet
keinen Lauf mehr, wenn das Geldlimit erreicht werden könnte, und setzt einen abgebrochenen Bench fort.

## Arme

| | `plain` | `bundle` | `ctx` |
|---|---|---|---|
| Modell, Commit, Aufgabe, Limits | gleich | gleich | gleich |
| zusätzlich | – | das Bündel steht im Prompt | die Dateien aus [adapters/claude](../adapters/claude/files) |

`bundle` misst den Wert des Bündels allein, `ctx` den ganzen Adapter mit MCP-Server und Hooks. Dort nennt der
Aufgabentext ctx nicht. Gemessen wird also auch, ob der Agent es von selbst richtig benutzt. `bundle` hat kein Gate.

## Messgrößen

- **Erfolg**: Die Tests der echten Lösung laufen nach dem Lauf durch.
- **Tokens**: alles, was das Modell verarbeitet hat, einschließlich der aus dem Cache gelesenen. Diese sind billiger,
  deshalb stehen die Kosten daneben.
- **Gesehene Dateien**: gelesen, geändert, in einem Befehl genannt oder im Bündel enthalten. Trefferlisten von Suchen
  zählen nicht mit. Das begünstigt den Arm ohne Bündel.
- **Falsche Dateien**: gesehen, aber von der echten Lösung nicht geändert. Eine Datei kann trotzdem nützlich gewesen
  sein.

Zugriffe auf Cache, Netz oder Aufgabendateien meldet der Bericht als Auffälligkeit.
