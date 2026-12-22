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

## Was die Entscheidungsrunde gezeigt hat

Gemessen mit 150 Läufen, Einzelheiten in [DECISION_REPORT.md](DECISION_REPORT.md):

- **ctx spart keine Tokenkosten.** Bündel im Prompt: Faktor 1,08 [0,99–1,18]. MCP-Adapter: 1,29 [1,14–1,47], also teurer.
- **Kleine Aufgaben mit bekanntem Pfad:** kein Vorteil (1,02 und 1,27). Der Agent liest die genannte Datei auch allein.
- **MCP-Overhead:** im Mittel 3,2 Runden mit ctx-Werkzeugen je Lauf und mehr Kontext in jeder weiteren Runde.
- **Grün heißt nicht gelöst.** 14 von 17 nicht gelösten MCP-Läufen endeten als „verified“.
- **Gate-Blockaden:** 29 in 18 von 50 Läufen, meist wegen eines neuen Tests, der nicht im Bündel stand.
- **Unverified** ist auch oft falscher Alarm: 5 von 32 gelösten MCP-Aufgaben, bei Bündel im Prompt 22 von 36.
- **Fehlende Definitionen:** In 28 von 50 Aufgaben fehlte mindestens eine Zeile, die die echte Lösung ändert, in 14 davon
  eine ganze Datei. In Repositories über 5.000 Dateien fehlte die Datei in 10 von 20.
- **Unbeteiligte Pflichttests:** 18 von 58 prüfbaren (31 %) haben nichts mit den Seeds zu tun, zum Beispiel `utils.py` und
  `__init__.py` in Testordnern.
- **Große Seeds:** Passen ihre vollständigen Definitionen nicht ins Budget, gibt es kein Bündel (1 von 50).
- **Suchsperre:** Steht die Stelle nicht im Bündel und ist es voll, kann der Agent festsitzen. In einem Lauf gab er deshalb
  auf.
- **Lücke im Gate:** Baut der Agent nach seinen Änderungen ein neues Bündel (`ctx_seed`), gelten diese als Ausgangsstand. Das
  Gate meldet dann `unchanged` und lässt ihn aufhören. Einmal beobachtet (`ansible-bf2610eb`), nicht behoben, weil in
  dieser Runde nach dem Start nichts mehr geändert werden durfte.

Nicht gemessen, also Vermutung:

- Repositories unter 500 Dateien: vermutlich noch weniger Nutzen, weil eine Suche dort fast nichts kostet. Das kleinste
  Projekt im Test hatte 561.
- Größere Modellklassen, große Umbauten und privater Code: Ergebnis offen.
- Unvollständige Coverage: Ein Bericht, der einen Test nicht enthält, erzeugt keine Kante und keinen Hinweis. Wie oft das
  schadet, ist offen, denn keine Aufgabe brachte Coverage mit.
- Mehrdeutige Importe werden als Unsicherheit gemeldet (Fixture `s1-nested-ambiguous`). Wie oft sie in der Praxis stören,
  ist offen.
