# End-to-End-Läufe der Adapter

Stand 22.12.2026, Linux. Wiederholen: `python adapters/e2e/run.py codex cursor copilot api ci` und, mit echtem Modell
und einigen Zehntel Cent Kosten, `CTX_E2E_MODEL=… python adapters/e2e/run.py claude`.

Aufgabe in allen Läufen: Im Projekt `adapters/e2e/demo` berechnet der Warenkorb nur ein Stück, obwohl mehrere bestellt
sind. Ein Test ist rot.

| Adapter | Agent | Modell | Ergebnis |
|---|---|---|---|
| Claude Code 2.1.355 | echt | **echt** (kleinste Modellklasse) | `ctx_seed` → lesen → ändern → `ctx_verify` GREEN, 6 bis 7 Runden, 0,003 bis 0,007 USD |
| `run.py` mit Claude Code | echt | **echt** | eine Runde, GREEN, Exit-Code 0 |
| Codex CLI 0.179.0 | echt | gespielt | `AGENTS.md` und Bündel erreichen das Modell; Streuänderung → Stop-Hook blockiert → Korrektur → GREEN |
| Rohe API, SDK 2.24.0 | echt | gespielt | Bündel als erster Block; neue Datei → RED → `ctx_expand` → GREEN; Schreiben außerhalb des Repositorys abgelehnt |
| CI | Shell-Schritt des Workflows, lokal | – | frischer Klon ohne `.git/ctx`: Streuänderung → Exit-Code 1, ohne sie → 0 |
| Cursor | **nicht gelaufen** | – | Dateien geprüft, MCP-Eintrag startet den Server, Änderung von Hand, Gate RED → GREEN |
| Copilot in VS Code | **nicht gelaufen** | – | wie Cursor |

„Gespielt“: Ein lokaler Server antwortet mit festen Werkzeugaufrufen. Das belegt, dass Konfiguration, Hooks und
MCP-Server im echten Client zusammenspielen, aber nicht, dass ein echtes Modell sich an die Regeln hält.

MCP zusätzlich geprüft mit den offiziellen Clients `@modelcontextprotocol/sdk` 1.32.3 (Handshake) und
`@modelcontextprotocol/client` 2.6.0 (Handshake und 2026-07-28).

## Was die Läufe gefunden haben

Diese Fehler hatte kein Unit-Test gezeigt; alle sind behoben und haben jetzt einen Test.

1. Das Gate machte den Agenten für Dateien verantwortlich, die sein eigener Testlauf erzeugt (`__pycache__`).
2. `.pyc`-Dateien unter `tests/` wurden als Testdateien übergeben.
3. Codex begrenzt Stop-Hooks nicht. Ein festgefahrener Agent lief 350 Runden in 50 Sekunden, bis die Zeitgrenze ihn
   beendete. Der Hook hat jetzt eine eigene Grenze.
4. Der Such-Hook behinderte die Kontrolle nach einer Umbenennung.
5. Der CI-Report lag im Arbeitsbaum und machte das Gate rot.
