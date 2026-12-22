# Abnahme je Meilenstein

Jede Zeile nennt den Nachweis. Gemessen auf einer VM mit 4 Kernen unter Linux.

## M0 – Gerüst

| Kriterium | Ergebnis | Nachweis |
|---|---|---|
| Index über 100k Zeilen unter 20 s | 112.001 Zeilen in 1,0 s (Debug-Build) | Test `indexes_100k_lines_within_limits` |
| Zweiter Lauf unter 2 s | 0,12 s | derselbe Test |
| Echter Code, Python | Django 5.2: 1,06 Mio. Zeilen in 2,0 s, zweiter Lauf 0,1 s | manuell, Release-Build |
| Echter Code, TypeScript | VS Code 1.90: 2,06 Mio. Zeilen in 4,1 s, zweiter Lauf 0,3 s | manuell, Release-Build |
| Grammatiken gepinnt | Build bricht bei abweichender SHA-256 ab | `crates/ctx-parse/build.rs` |
| Statisches Binary | musl, static-pie, 9,5 MB | CI-Job `static-binary` |

„Zeilen“ zählt alle Textdateien im Repository, auch solche ohne Grammatik.

## M1 – Bündel

| Kriterium | Ergebnis | Nachweis |
|---|---|---|
| Gleiche Eingabe, byte-identisches Bündel | erfüllt, auch bei anderer Index-Vorgeschichte und neu gebautem Index | `bundles_are_byte_identical` |
| Golden-Tests | 4 Fälle, je XML, Sidecar und volle Fassung | `golden_bundles` |
| Zehn Traceback-Formate | Python, pytest, V8, Gecko, Java, Go, Rust, Ruby, PHP, .NET | `all_ten_formats` |
| Tests je Signal | T, F, N, P, B, R | `signal_*`, `signals_b_and_r_break_ties` |
| Budget nie überschritten, Mindestbudget stimmt | 35 Budgets durchprobiert, genannte Minima funktionieren | `budget_is_never_exceeded_…` |

## M2 – Gate

| Verstoß | Fixture |
|---|---|
| Änderung außerhalb des Bündels | `violation_1_change_outside_the_bundle` |
| Ignorierte Relevanz | `violation_2_ignored_relevance` |
| Berührte Invariante | `violation_3_invariant_touched_until_acknowledged` |
| Tests rot | `violation_4_tests_fail` |
| dazu: veraltet, Entwurf, fehlendes Testkommando, gelockerte Konfiguration | übrige Tests in `verify.rs` |

## M3 – Integration

| Kriterium | Ergebnis | Nachweis |
|---|---|---|
| MCP-Server mit vier Tools | zwei Protokollgenerationen, gegen offizielle Clients geprüft | `ctx-mcp`, `mcp_*` in `agent.rs` |
| Claude-Code-Adapter, PreToolUse und Stop | echter Lauf mit echtem Modell | `searches_are_locked_…`, `stop_*`, `after_three_blocks_…`, [E2E.md](E2E.md) |
| End-to-End-Lauf in allen sechs Adaptern dokumentiert | dokumentiert; **Cursor und Copilot nur simuliert**, Codex und API mit gespieltem Modell | [E2E.md](E2E.md) |

## M4 – Bench

| Kriterium | Ergebnis | Nachweis |
|---|---|---|
| Runde 1: 20 Aufgaben, drei Arme | keine Ersparnis nachgewiesen | [BENCH.md](BENCH.md) |
| Runde 2: 50 Aufgaben, drei Arme, 150 Läufe | **Token-These nicht nachgewiesen**, MCP in zwei von drei Strata teurer | [DECISION_REPORT.md](DECISION_REPORT.md) |

## M5 – Router und Gedächtnis

| Kriterium | Ergebnis | Nachweis |
|---|---|---|
| Geänderter Code entwertet betroffene Einträge automatisch | erfüllt: nur die Notiz am geänderten Code, Verschieben zählt nicht | `changed_code_invalidates_exactly_the_notes_on_it` |
| Sprengradius aus Aufrufern, Tests, Invarianten | erfüllt | `the_route_grows_with_callers_missing_tests_and_invariants` |
| Empfehlung für Modell und Aufwand je Schritt | erfüllt; ob sie Geld spart, ist **nicht gemessen** | derselbe Test |
