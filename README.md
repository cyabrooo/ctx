# ctx

Kontext-Compiler für Coding-Agenten. `ctx` erzeugt für eine Aufgabe ein kleines, belegtes Bündel aus
Dateien, Zeilenbereichen, Tests und Invarianten und prüft den Abschluss dagegen. Ein lokales Binary, kein
Netzwerk, keine Telemetrie, keine Embeddings, keine LLM-Aufrufe.

## Problem

Coding-Agenten suchen viel, bevor sie arbeiten: `grep`, `glob`, Datei öffnen, falsche Datei, von vorn. Das
kostet Tokens, füllt das Kontextfenster und führt zu Änderungen an der falschen Stelle.

Zur Beleglage, damit niemand Zahlen übernimmt, die wir nicht geprüft haben:

| Aussage | Quelle | Stand |
|---|---|---|
| Ob Language Server gegenüber grep Tokens sparen, ist offen | [arXiv 2608.13568](https://arxiv.org/abs/2608.13568) | Existenz und Titel bestätigt. Eine Sekundärquelle fasst das Ergebnis so zusammen, dass Language Server bei den meisten Aufgaben *mehr* Tokens kosten als grep. |
| grep verursacht 41 % des Tokenverbrauchs | [sverklo.com](https://sverklo.com/blog/14200-tokens-to-find-one-function/) | nicht geprüft |
| Ein grep-Lauf: 376 Dateien, 332.000 Tokens, 89 % falsch | [bytebell.ai](https://www.bytebell.ai/blog/grep-on-real-codebases/) | nicht geprüft |
| 631.000 Tokens und 23 Runden pro gelöstem SWE-Bench-Issue | [arXiv 2608.05886](https://arxiv.org/html/2608.05886) | nicht geprüft |
| 20+ Runden in die falsche Richtung | [ACL 2026.realm-1.80](https://aclanthology.org/2026.realm-1.80.pdf) | nicht geprüft |

„Nicht geprüft“ heißt: Die Seite war beim Bau nicht erreichbar, und eine Websuche fand die Zahl nicht. Der
Nutzen von ctx wird deshalb nicht aus diesen Zahlen abgeleitet, sondern gemessen.

## Gemessenes Ergebnis

**ctx spart nach heutigem Stand keine Tokenkosten.** 150 Läufe mit 50 echten Fehlern aus acht Projekten:

| | ohne ctx | Bündel im Prompt | MCP-Adapter |
|---|---|---|---|
| Gelöst | 35 von 50 | 36 von 50 | 32 von 50 |
| Kosten gegenüber ohne ctx | 1 | 1,08 [0,99–1,18] | 1,29 [1,14–1,47] |

Das Bündel findet die richtigen Dateien öfter als eine Wortsuche (36 statt 20 von 50) und mit weniger als halb so viel
Text. Einen Vorteil bei Kosten oder Erfolg konnten wir daraus nicht nachweisen. Den MCP-Adapter empfehlen wir so nicht.

[Entscheidungsbericht](docs/DECISION_REPORT.md) · [Runde 1](docs/BENCH.md) · [Bench selbst laufen lassen](bench/README.md)

## Benutzen

```
ctx build --task "withBackoff wartet zu lange" --trace fehler.txt   # Bündel bauen und ausgeben
ctx expand --symbol RetryPolicy --reason "legt die Pausen fest"     # Fehlendes nachfordern
ctx verify                                                          # Abschluss prüfen: GREEN oder RED
ctx ack I-3 --reason "Faktor unverändert"                           # berührte Invariante bestätigen (Mensch)
```

Dazu:

```
ctx route                                                           # Sprengradius, Modell und Aufwand je Schritt
ctx remember --at lib/retry.ts#retry "Pausen in Millisekunden"      # Notiz, gültig bis sich der Code ändert
ctx memory                                                          # Notizen und ob sie noch gelten
ctx stats                                                           # was das lokale Protokoll sagt
```

Mit einem Agenten: [adapters/](adapters/README.md) für Claude Code, Codex, Cursor, Copilot, die rohe API und CI.

Mehr dazu: [Format und Bewertung](docs/FORMAT.md) · [Grenzen](docs/LIMITS.md) · [Bedrohungsmodell](docs/THREATS.md) ·
[Abnahme](docs/ACCEPTANCE.md)

## Bauen

```
cargo build --release          # target/release/ctx
```

Voraussetzungen: Rust ab 1.91, ein C-Compiler, zur Laufzeit `git`.

## Lizenz

MIT. Die Grammatiken unter `grammars/` stammen aus dem tree-sitter-Projekt (ebenfalls MIT).
