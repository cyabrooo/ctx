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
- Der Stop-Hook blockiert höchstens dreimal hintereinander. Danach darf der Agent aufhören, der Stand bleibt
  `unverified`. Ohne diese Grenze liefe ein festgefahrener Agent beliebig lange.
- Dasselbe Ergebnis gilt, solange sich Änderungen, Bündel, Bestätigungen und Konfiguration nicht ändern. Ein
  zufällig roter Test wird vom Hook also nicht wiederholt; `ctx verify` von Hand testet immer neu.
- Die Suchsperre erkennt Suchen in einem Bash-Befehl nur ungefähr. Python-Einzeiler und Skripte sieht sie nicht. Eine
  einzelne Datei zu lesen ist erlaubt und wird vermerkt.
- Gesperrt ist auch die Suche nach Text, den kein Symbol und kein Pfad benennt. Dafür gibt es keinen
  Erweiterungswunsch; der Agent muss dann Dateien einzeln lesen.
- Committet der Agent mitten in der Arbeit, gehört das Bündel zu einem alten Commit und die Sperre endet. Das Gate
  meldet das als `stale_bundle`.
- Wer einen verpflichtenden Test umbenennt, bekommt `required_test_removed`, auch wenn der Inhalt gleich blieb.
- Dateien, die während des Testlaufs neu entstehen, rechnet das Gate den Tests zu, nicht dem Agenten.
- `ctx route` zählt Aufrufer bis zur zweiten Ebene, Seeds ohne Test und Invarianten. Gewichte und Schwellen (25, 60)
  sind gesetzt, nicht gemessen. Kein Adapter wechselt das Modell von selbst.
- Eine Notiz (`ctx remember`) hängt am Text *einer* Definition. Ändert sich nur, was diese aufruft, bleibt sie gültig.
- Cursor und Copilot haben kein automatisches Gate. Ob sie sich an die Regel halten, ist nicht gemessen.
