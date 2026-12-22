# Akzeptanz-Fixtures

```
export PATH="$PWD/tools:$PWD/target/release:$PATH"
fixtures run                  # alle
fixtures run s1-seed-body     # eines
```

Unter Windows: `python tools\fixtures run`. Voraussetzung ist ein gebautes `ctx` (`cargo build --release`).

Jedes Fixture enthält `repo/` (mit 30 Dateien ohne Bezug zur Aufgabe), `task.txt`, `coverage.xml` und
`expected.json`. Die Coverage ist von Hand geschrieben, kein Testlauf erzeugt sie.

`expected.json` ist die Wahrheit. Der Runner vergleicht damit und nennt bei einer Abweichung Datei und Feld:

| Feld | Bedeutung |
|---|---|
| `coverage` | Bericht und die Testdatei, von der er stammt; Cobertura sagt das selbst nicht |
| `runs.<name>.args` | Argumente für `ctx build` |
| `….exit`, `….stderr` | Exit-Code und die vollständige Fehlerausgabe |
| `….seeds`, `….blocks`, `….tests` | vollständige, geordnete Listen; ein Block zu viel ist auch ein Fehler |
| `….definitions` | Zeilenbereiche, deren Text am Stück *vor* dem ersten Test stehen muss |
| `….required` | Testdateien, die das Gate verlangt, mit den Signalen dafür |
| `….uncertainty` | Hinweise auf Offenes |
| `….free_percent_min` | so viel vom Budget bleibt mindestens frei |
| `gate.<name>` | Änderung am Repo und die Verstöße, die `ctx verify --no-tests` melden muss |

Jedes Fixture läuft in zwei frischen Repositories, beide Ergebnisse müssen byte-gleich sein. Grenzen: 2 Sekunden je
Fixture, 10 Sekunden für alle.
