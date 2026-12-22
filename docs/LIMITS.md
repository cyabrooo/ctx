# Grenzen

## Was der Graph nicht weiß

- **Nur Python und TypeScript/JavaScript** werden zerlegt. Andere Textdateien sind bekannt und können Seeds sein
  (Traceback, Pfad), haben aber keine Symbole und keine Kanten.
- **Typen werden nicht berechnet**, nur abgelesen: `x = Foo()`, Annotationen, Felder. Der Rückgabewert einer Funktion
  hat keinen bekannten Typ. Solche Aufrufe werden über den Namen verknüpft (0.4) oder landen unter `<uncertainty>`.
- **Methoden eingebauter Typen** (`get`, `append`, `map`, …) werden ohne bekannten Empfänger gar nicht verknüpft und
  auch nicht gemeldet. Wer eigene Methoden so nennt, verliert diese Kanten stillschweigend.
- **Dynamik**: Registries, Dekoratoren mit Seiteneffekt, Dependency Injection, Monkeypatching und Strings als
  Klassennamen bleiben unsichtbar, soweit sie nicht als dynamischer Aufruf erkennbar sind.
- **Pfadaliase** werden nur für `@/`, `~/`, `#/`, `src/` und Paketnamen im Repository geraten; `tsconfig.json` wird
  nicht gelesen.
- Dateien über 2 MB, Binärdateien, Symlinks, Submodule und minifizierte Dateien bleiben draußen.
- Verschachtelte Funktionen gehören zu ihrer äußeren Funktion.
- Eine LSP-Anbindung (im Konzept optional) gibt es nicht.

## Was das Bündel nicht leistet

- Ohne Traceback, Test, Pfad oder Bezeichner bleibt nur der Wortabgleich mit Symbol- und Dateinamen. Das ist die
  schwächste Stufe (0.4) und kann komplett danebenliegen.
- Das Budget ist eine Schätzung mit 3 Bytes pro Token, siehe [FORMAT.md](FORMAT.md#budget).
- Byte-Gleichheit gilt für gleiches Repository, gleichen Arbeitsstand, gleiche Historie, gleiche Anfrage und gleiche
  ctx-Version. Ein flacher Klon hat eine andere Historie und damit andere Signale B und R.

## Was das Gate nicht beweist

- Geprüft wird auf **Pfadebene**: Eine Änderung außerhalb der gezeigten Zeilen, aber in einer Bündeldatei, ist grün.
- „Ignorierte Relevanz“ erkennt geänderte oder entfernte *Signaturen* mit sicheren Aufrufern (ab 0.7). Geänderte
  Bedeutung bei gleicher Signatur gibt nur eine Warnung.
- Eine Invariante ist Text. ctx erkennt, dass ihr Code berührt wurde, nicht, ob sie verletzt ist.
- War eine Datei beim Bau des Bündels schon uncommittet verändert und wird danach weiter geändert, vergleicht das Gate
  mit dem Commit und nicht mit dem Zwischenstand.
- Grün heißt: Die konfigurierten Tests liefen durch. Schlechte Tests machen ein schlechtes Grün.
- Claude Code beendet eine Runde trotz roten Stop-Hooks, wenn er achtmal in Folge ohne Werkzeugaufruf blockiert hat.
