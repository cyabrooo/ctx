# Ausgangslage der Entscheidungsrunde

Aufgenommen am Stand `1d34a93` und den Folge-Commits ohne Änderung am Binary, bevor in dieser Runde etwas geändert
wurde. Alle Angaben stammen aus Code, Tests und Rohdaten, nicht aus der bisherigen Doku.

## Komponenten

| Teil | Ort | Aufgabe |
|---|---|---|
| Parser | `ctx-parse` | Python und TypeScript/JavaScript in Definitionen, Verweise, Importe |
| Graph, Index | `ctx-core`: `resolve`, `graph`, `store`, `index` | Kanten mit Vertrauen, inkrementell in SQLite |
| Bündel | `ctx-core`: `seeds` → `expand` → `alloc` → `build` | Startpunkte, Best-first-Suche, Füllen des Budgets, Siegel |
| Gate | `ctx-verify` | geänderte Pfade, Signaturen, Invarianten, Tests |
| Hooks | `ctx-cli/src/hook.rs` | Sitzungsstart, Suche, Abschluss |
| MCP | `ctx-mcp` | `ctx_seed`, `ctx_expand`, `ctx_read`, `ctx_verify` |
| Router, Notizen | `ctx-core`: `route`, `memory` | aus M5 vorhanden, in dieser Runde nicht angefasst |
| Messung | `bench/` | Aufgaben, Agentenläufe, Bericht |

**Weg eines Bündels:** Aufgabe → Signale T, F, N, P, B, R → Seeds → Graphsuche mit Kosten je Kante → Seeds zuerst, dann
Tests aus 15 % Reserve, Invarianten aus 10 %, Rest nach Dichte → Ausgabe `<seeds>`, `<blocks>`, `<tests>`, …
Codeblöcke stehen also schon vor den Testblöcken.

**Weg durch das Gate:** Stop-Hook → gleicher Stand schon grün? → sonst `verify` → rot blockiert, bis dreimal derselbe
Stand oder acht Blockaden erreicht sind → danach endet die Sitzung mit einer Meldung.

## Was funktioniert

73 Tests aus M0 bis M3 plus die Tests aus M4 und M5, alle grün. Byte-gleiche Bündel, eingehaltenes Budget, Ablehnung
veralteter und veränderter Bündel, alle Verstoßarten des Gates sind durch Tests belegt
([ACCEPTANCE.md](ACCEPTANCE.md)).

## Korrekturen an den Annahmen des Auftrags

| Annahme | Tatsächlich |
|---|---|
| Dev-Benchmark mit „40 von 40 Aufgaben“ abgeschlossen | 40 *Läufe*: 20 Aufgaben in zwei Armen. Inzwischen 60 Läufe in drei Armen, dazu 60 auf dem Testsatz. |
| Mit MCP ungefähr 1,6-mal so viele Tokens | Zwischenstand nach 28 Läufen. Vollständig: 1,15 auf dem Dev-Satz, 1,11 auf dem Testsatz. |
| Gate-Runden und Erweiterungen nicht in den Kosten | In der Summe enthalten, denn sie laufen in derselben Sitzung. Es fehlte die **Aufschlüsselung**. Wirklich verloren gingen die Kosten von Läufen, die am Zeitlimit abbrachen: Sie zählten mit 0. In Runde 1 kam das nicht vor. |
| Suchsperren teilweise zu breit | Stimmt für einen früheren Stand. Seit `1d34a93` wird nur abgefangen, was das Bündel beantworten kann. S4 verlangt wieder die volle Sperre, siehe [Einwände](DECISION_PLAN.md). |

## Bekannte Fehler

1. Eine Klasse als Seed kommt ab 40 Zeilen nur mit Kopf ins Bündel, ihre Methoden nur nach eigener Bewertung. Für
   Klassen, die ein roter Test benutzt, seit `1d34a93` behoben, für andere Seeds nicht.
2. Lange Funktionen als Seed (ab 160 Zeilen) mit bekannter Zeile erscheinen nur als Ausschnitt.
3. `namespace` in TypeScript ist keine umschließende Struktur: `A.B.c` wird als `B.c` geführt, und gleichnamige Klassen
   in zwei Namespaces fallen zusammen.
4. Ein Test wird durch *eine* Kante verpflichtend. Der GIS-Fall ist behoben, wenn es einen besseren Test gibt, sonst
   nicht.
5. Coverage kommt nur als LCOV mit Testzuordnung hinein (`ctx index --coverage`), nicht als Cobertura-`coverage.xml`.
   Kanten entstehen je Testdatei und nur, wenn eine Zeile im *Rumpf* einer Definition lief.
6. Wird ein Test aus dem Bündel gelöscht, bemerkt das Gate ihn nicht: Fehlende Dateien fallen aus dem Testaufruf.
7. Gibt der Stop-Hook auf, steht das nur in einer Meldung. Es gibt keinen abfragbaren Endzustand.

## Fehlende Messmöglichkeiten

Kosten abgebrochener Läufe, Zeit und Tokens je Phase (Bündel, Erweiterung, Gate), Endzustand „nicht verifiziert“,
Vollständigkeit der Definitionen, falsch verpflichtende Tests.

## Standard-Permission-Modus

Geprüft mit Claude Code 2.1.355, nicht interaktiv, `--permission-mode` und `--allowedTools` nicht gesetzt, Ordner nicht
vertraut, Trust-Einstellungen unverändert:

- Der MCP-Server verbindet sich, die Hooks laufen.
- Die Freigaben aus `.claude/settings.json` werden ignoriert. `ctx_seed`, `Bash` und `Edit` werden abgelehnt.
- Der Agent findet den Fehler, kann ihn aber nicht beheben. Ohne ctx gilt dasselbe.
- **Folge:** Ohne Bündel tut das Gate nichts und sagt es niemandem. Der Adapter ist still abgeschaltet.

Der interaktive Standardmodus mit vertrautem Ordner ist hier nicht prüfbar, ohne die Trust-Einstellung zu ändern.

## Abweichungen zwischen Doku und Code

- `ctx index --coverage` ist in keiner Doku beschrieben.
- `FORMAT.md` nennt die Testreserve; dass Tests danach zusätzlich aus dem Rest aufgefüllt werden, steht dort nicht.
- `adapters/claude`: „Der Agent ruft zuerst `ctx_seed` auf“ gilt nur im vertrauten Ordner.

## Gesicherte Daten

`bench/results/round1/`: Agentenläufe Dev und Test (je 60), Trefferquote ohne Modell für beide Sätze.
