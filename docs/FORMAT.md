# Bündelformat, Version 2

`ctx build` schreibt zwei Dateien nach `.ctx/`:

| Datei | Rolle |
|---|---|
| `current.json` | Sidecar und maßgebliche Quelle. Enthält alles, auch Fingerabdrücke und den Zustand vor Beginn der Arbeit. |
| `current.xml` | Lesbare Sicht darauf, nur mit Verweisen. Muss sich Byte für Byte aus dem Sidecar ergeben. |

`ctx build` und `ctx show` geben zusätzlich die **volle Fassung** aus: dieselbe XML-Struktur, jeder Block mit Code
als CDATA. Das ist der Text, den ein Agent liest, und auf ihn bezieht sich das Budget.

## XML

```xml
<ctx version="2" commit="…40 Hex…" budget="12000" used="1153" hash="blake3:…">
<seeds>
  <seed why="traceback frame 1" conf="1.0">lib/backoff.ts:24</seed>
</seeds>
<blocks>
  <block path="lib/backoff.ts" lines="1-32" why="seed: traceback frame 1" conf="1.0"/>
</blocks>
<tests>
  <block path="billing/retry.test.ts" lines="1-12" why="covers chargeAll (import+name)" conf="0.7"/>
</tests>
<required>
  <test why="chargeAll: import+name">billing/retry.test.ts</test>
</required>
<invariants>
  <inv id="I-3" fp="sha1:…" at="lib/backoff.ts#withBackoff">withBackoff nie mit factor&lt;1 aufrufen</inv>
</invariants>
<memory>
  <note id="M-1" fp="sha1:…" at="pfad#symbol">…</note>
</memory>
<uncertainty>
  <item why="dynamic dispatch in lib/backoff.ts:19: task(…)" conf="0.2"/>
</uncertainty>
</ctx>
```

- Leere Abschnitte entfallen. Blöcke sind nach Pfad und Zeile sortiert, damit Diffs klein bleiben.
- `lines` ist 1-basiert und einschließlich. `0-0` kündigt eine Datei an, die erst angelegt wird.
- `state="draft"` am Wurzelelement: Bündel wartet auf den Pflichtschritt von `--expand auto`.
- `changed="since build"` an einem Block (nur volle Fassung): Der Code wurde seit dem Bau geändert.
- `hash` ist BLAKE3 über das kompakte Sidecar-JSON mit leerem `hash`-Feld. Er schützt vor versehentlicher und
  beiläufiger Änderung, ist aber **keine Signatur**: Wer schreiben darf, kann ihn neu berechnen.

## Vertrauen

| Wert | Name | Bedeutung |
|---|---|---|
| 1.0 | exakt | Ziel folgt aus der Syntax: gleiche Datei, expliziter Import, `self.x` |
| 0.7 | aufgelöst | eine Indirektion: Re-Export, erschlossener Typ, Vererbung, Pfadalias, Namenskonvention |
| 0.4 | abgeleitet | nur der Name passt, im Repository eindeutig |
| 0.2 | dynamisch | mehrere Kandidaten oder Ziel erst zur Laufzeit bekannt |

Kanten unter 0.4 holen nie Code ins Bündel. Sie stehen unter `<uncertainty>`; was dort nicht hineinpasst, wird als
„n more“ gezählt. Das Vertrauen eines Blocks ist das schwächste Glied auf dem Weg vom Seed, bei zusammengelegten
Blöcken das stärkste der Teile. Im Sidecar stehen Werte als Tausendstel (`700` = 0.7).

## Bewertung

`s(x) = 3.0*T + 2.0*F + 1.5*N + 1.0*P + 0.6*B + 0.4*R`

| Signal | Quelle |
|---|---|
| T | Traceback-Rahmen, innerster zuerst: 1, 0.8, 0.67, … |
| F | fehlschlagender Test, übergeben oder aus der Testausgabe gelesen |
| N | Bezeichner aus der Aufgabe (geteilt durch √Treffer), wörtlich zitierte Meldungen, schwächer: Wörter der Aufgabe in Symbolnamen (höchstens 0.6) |
| P | Pfad, Zeile oder Symbol in der Aufgabe |
| B | Datei wurde im selben Commit geändert wie die Seed-Zeilen |
| R | Datei wurde in den letzten 50 Commits geändert |

Der Aufschluss multipliziert den Wert je Kante mit Kantenart und Vertrauen und dämpft viel benutzten Code. Nachbarn
unter 20 % des besten Seeds entfallen: Das Bündel wird nicht aufgefüllt, nur weil Budget übrig ist.

**Rumpfpflicht:** Jeder Seed, der eine Definition ist, steht vollständig im Bündel und vor allen Tests, dazu die Köpfe
der Klassen und Namespaces, in denen er liegt. Passt das nicht ins Budget, bricht der Lauf mit Exit-Code 3 ab und nennt
die Größen. Fehlt ein Rumpf aus einem anderen Grund, endet er mit Exit-Code 2 und „definition body missing“.
Ausgenommen sind Module (sie haben keinen Rumpf) und fehlschlagende Tests.

Von einer Klasse, die ein roter Test benutzt, kommen auch die Methoden ins Bündel.
Gerechnet wird ganzzahlig, damit das Ergebnis auf jeder Plattform gleich ist.

## Tests

`<required>` nennt die Testdateien, die das Gate ausführt. Verpflichtend sind fehlschlagende Tests aus der Aufgabe und
Tests mit zwei unabhängigen Signalen für einen Seed:

| Signal | Woher | Was es nicht ansieht |
|---|---|---|
| `import` | statische Auflösung: Die Testdatei importiert oder benutzt etwas aus der Datei des Seeds (Vertrauen ab 0.7) | Namen der Tests |
| `coverage` | Bericht eines echten Laufs dieser Testdatei: Eine Zeile im Rumpf des Seeds lief | Namen und Importe |
| `name` | Test, Testgruppe oder Testdatei heißt wie der Seed, seine Klasse oder seine Datei | Inhalt und Importe |

Verpflichtend machen `import+name` und `coverage+name`. Ein Signal allein ergibt nur einen Hinweis mit Vertrauen 0.4
unter `<uncertainty>`. Höchstens sechs verknüpfte Dateien sind Pflicht, weitere werden gezählt. Als Code erscheinen
nur Fälle, die den Seed berühren, abdecken oder nach ihm (oder seiner Klasse) benannt sind.

Fehlt am Ende eine Pflichtdatei oder einer ihrer vermerkten Testfälle, meldet das Gate `required_test_removed`.

Coverage kommt als LCOV mit `TN:` oder als Cobertura-`coverage.xml` hinein:
`ctx index --coverage coverage.xml --coverage-test tests/test_x.py`. Berichte über inzwischen geänderte Dateien zählen
nicht mehr.

## Budget

Geschätzt wird mit 3 Bytes pro Token, ohne Tokenizer und damit offline und deterministisch. Gemessen an 276 Dateien aus Django
und VS Code braucht der Tokenizer `o200k_base` im Mittel 4,1 bis 4,6 Bytes pro Token; bei 6 Dateien lag die Schätzung zu
niedrig (viele Sonderzeichen oder Zahlen). „Budget wird nie überschritten“ gilt also für die Schätzung.
Für Text in nicht-lateinischer Schrift kann sie zu niedrig sein.

Reihenfolge: Seeds, dann Invarianten (höchstens 10 %), dann alles Übrige, auch Tests, nach Wert pro Byte. Für Tests ist
nichts reserviert; die Pflichtliste gilt auch für Tests, deren Code nicht mehr hineinpasst. 5 % bleiben frei, sie
vergibt nur `ctx expand`. Passen die Seeds nicht, endet
`ctx build` mit Code 3 und nennt das Mindestbudget.

## Erweiterung

`ctx expand` liefert nur den Nachtrag. Ganze Dateien über 4000 Tokens kommen mit Kopf und Gliederung statt vollständig;
Zeilenbereiche und Symbole daraus lassen sich gezielt nachfordern. Was nicht mehr passt oder nicht existiert, steht
unter `<missing>`. Passt gar nichts, endet der Befehl mit Code 3.

## Invarianten

Eine Kommentar- oder Docstring-Zeile `@invariant ID: Text` gilt für die umschließende oder direkt folgende
Definition. `fp` ist SHA-1 über deren Text.

## Konfiguration

`.ctx/config.toml`, alle Angaben optional:

```toml
budget = 12000
# Argumentliste, keine Shell. Mehrere Kommandos: [["pytest", "{tests:.py}"], ["npx", "vitest", "run", "{tests:.ts}"]]
test = ["python", "-m", "pytest", "-q", "{tests}"]
test_timeout_s = 600

[router]          # Modellnamen für `ctx route`
small = "…"
medium = "…"
large = "…"
```

## Sprengradius

`ctx route` zählt, von wo aus die Seeds erreichbar sind (zwei Schritte rückwärts, Kanten ab 0.4), und rechnet:

| Teil | Punkte |
|---|---|
| Dateien mit Aufrufern | 10 je Verdopplung, höchstens 50 |
| Seeds ohne Test | Anteil × 25 |
| Invarianten | 10 je Stück, höchstens 25 |

Unter 25 gilt eine Änderung als klein, ab 60 als groß. Danach richten sich Modell und Aufwand für Ändern und Prüfen,
für das Verstehen dagegen nach der Sicherheit der Seeds. Die Modellnamen stehen in `[router]`.

## Notizen

`ctx remember --at pfad#symbol "Text"` hängt eine Notiz an eine Definition und speichert deren SHA-1. Stimmt er nicht
mehr, erscheint der Text nicht mehr im Bündel, sondern nur ein Hinweis unter `<uncertainty>`. Verschieben ändert den
Fingerabdruck nicht. Dieselbe Notiz noch einmal zu speichern bestätigt sie für den neuen Code. `ctx memory` zeigt den
Zustand, `ctx memory --prune` löscht Ungültiges.

## Weitere Dateien

| Datei | Inhalt | Committen? |
|---|---|---|
| `.ctx/acks.json` | bestätigte Invarianten mit Begründung und Fingerabdruck des bestätigten Codes | ja, die CI braucht sie |
| `.ctx/memory.json` | Notizen aus `ctx remember`, je mit SHA-1 des Codes, an dem sie hängen | ja, wenn das Team sie teilen soll |
| `.git/ctx/index.db` | Graph, jederzeit neu baubar | liegt außerhalb des Arbeitsbaums |
| `.git/ctx/log.jsonl` | Protokoll für `ctx stats` | – |
| `.git/ctx/receipt.json` | letzter grüner Stand, Grundlage von `ctx verify --status` | – |
| `.git/ctx/verdict.json` | letztes Ergebnis und der Hash des Stands, für den es gilt | – |

## Endzustand

`ctx verify --status` führt nichts aus und nennt den Stand der Arbeit:

| Ausgabe | Bedeutung | Code |
|---|---|---|
| `verified` | Genau dieser Stand hat das ganze Gate mit Tests durchlaufen | 0 |
| `unverified` | Es gibt Änderungen, für die das nicht gilt, auch wenn der Agent aufhören durfte | 1 |
| `unchanged` | keine Änderungen seit dem Bündel | 0 |

## Exit-Codes

| Code | Bedeutung |
|---|---|
| 0 | in Ordnung, bei `verify`: grün |
| 1 | `verify`: rot |
| 2 | Fehler: Aufruf, Repository, veraltetes oder verändertes Bündel |
| 3 | Budget zu klein, Mindestbudget steht in der Meldung |
| 4 | Aufgabe nennt nichts, was im Repository existiert |
