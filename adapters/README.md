# Adapter

Voraussetzung überall: `ctx` liegt im `PATH`, und `.ctx/config.toml` nennt das Testkommando
(siehe [FORMAT.md](../docs/FORMAT.md#konfiguration)). Beides einmal einrichten und committen.

| Agent | Weg ins Modell | Gate |
|---|---|---|
| [Claude Code](#claude-code) | MCP-Server; der PreToolUse-Hook sperrt Suchen | Stop-Hook |
| [Codex und andere CLIs](#codex-und-andere-clis) | MCP-Server und `AGENTS.md`, oder `run.py` mit Bündel im Prompt | Stop-Hook oder `run.py` |
| [Cursor](#cursor) | Rule-Datei, Bündeldatei, MCP-Server | von Hand oder CI |
| [Copilot in VS Code](#copilot) | Instructions-Datei, Bündeldatei, MCP-Server | von Hand oder CI |
| [Rohe API](#rohe-api) | Bündel als erster Block, `ctx_expand` als Tool | eigener Loop |
| [CI](#ci) | – | Job schlägt fehl |

Die Dateien liegen jeweils unter `files/` in der Struktur, in der sie ins Projekt gehören. Gibt es dort schon eine
Datei gleichen Namens, den Inhalt zusammenführen statt überschreiben.

## Claude Code

1. Den Inhalt von `claude/files/` ins Projekt kopieren: `.mcp.json` und `.claude/settings.json`.
2. `claude` im Projekt einmal interaktiv starten und dem Ordner vertrauen. Vorher ignoriert Claude Code die
   Freigaben aus `.claude/settings.json`.
3. Aufgabe stellen. Der Agent ruft zuerst `ctx_seed` auf.

Was die Hooks tun:

- **SessionStart** vergisst das Bündel einer früheren Sitzung. Nach `/resume` und Kompaktierung bleibt es aktiv.
- **PreToolUse** sperrt die Suche (`Grep`, `Glob`, `grep`, `rg`, `find` … in Bash), sobald es ein Bündel gibt. Die
  Ablehnung nennt die Regel und liefert mit, was das Bündel zum Suchbegriff schon hat. Mehr gibt es nur über
  `ctx_expand` mit Begründung; sie steht samt Tokens im Protokoll. Einzelne Dateien zu lesen bleibt erlaubt und
  erscheint im Gate als Fremdzugriff. Ohne aktives Bündel tut der Hook nichts.
- **Stop** startet `ctx verify`, wenn es ungeprüfte Änderungen gibt, und schickt den Agenten bei Rot zurück. Ein
  unveränderter Stand wird nicht noch einmal getestet, und zwischen zwei Runden liegen mindestens fünf Sekunden. Nach
  drei Blockaden hintereinander darf der Agent aufhören; der Hook meldet dann `UNVERIFIED`, und `ctx verify --status`
  bleibt dabei. Deshalb startet der Server hier mit `--gate-hook`: Er bittet das Modell nicht mehr um `ctx_verify`, das
  wäre eine Runde ohne neue Erkenntnis. Muss nur noch ein Mensch entscheiden (Invariante, fehlendes Testkommando), blockiert er einmal.

## Codex und andere CLIs

**Mit Codex-Integration:**

1. Den Inhalt von `codex/files/` ins Projekt kopieren: `AGENTS.md`, `.codex/config.toml`, `.codex/hooks.json`.
2. Codex im Projekt starten, dem Projekt vertrauen und den Hook freigeben.

In der Codex-Sandbox ist `.git/` für Shell-Befehle schreibgeschützt. Die MCP-Tools und der Hook laufen außerhalb und
funktionieren; `ctx expand` in der Shell des Agenten nicht.

**Mit Runner, für jeden Agenten mit Kommandozeile:**

```
python adapters/run.py --task "…" -- codex exec -s workspace-write -
python adapters/run.py --task "…" -- claude -p --permission-mode acceptEdits
```

Der Runner baut das Bündel, gibt es dem Agenten im Prompt mit, prüft und wiederholt bei Rot bis zu dreimal. Sein
Exit-Code ist der von `ctx verify`.

## Cursor

1. Den Inhalt von `cursor/files/` ins Projekt kopieren: `.cursor/rules/ctx.mdc` und `.cursor/mcp.json`.
2. In den Einstellungen unter MCP den Server `ctx` einschalten.
3. Aufgabe stellen, danach `ctx verify` im Terminal oder in der CI.

Ohne MCP: vorher `ctx build --task "…"` ausführen, die Regel verweist auf `.ctx/current.xml`.

## Copilot

1. Den Inhalt von `copilot/files/` ins Projekt kopieren: `.github/copilot-instructions.md` und `.vscode/mcp.json`.
2. In VS Code den Server `ctx` in `.vscode/mcp.json` starten und den Agent-Modus wählen.
3. Aufgabe stellen, danach `ctx verify` im Terminal oder in der CI.

## Rohe API

```
pip install -r adapters/api/requirements.txt
python adapters/api/agent.py --model MODELL --task "…"
```

`agent.py` ist ein vollständiger kleiner Agent auf dem Anthropic-SDK und als Vorlage gedacht. Das Bündel ist der
erste Block der ersten Nachricht und bleibt unverändert, damit der Prompt-Cache greift. Zugangsdaten liest das SDK
selbst: `ant auth login` oder `ANTHROPIC_API_KEY`
([Anleitung](https://platform.claude.com/docs/en/cli-sdks-libraries/cli/quickstart)).

## CI

1. `ci/files/.github/workflows/ctx.yml` ins Projekt kopieren.
2. Die Repository-Variablen `CTX_URL` (Adresse des statischen Linux-Binarys) und `CTX_SHA256` setzen.
3. Im Workflow die Einrichtung ergänzen, die das Testkommando braucht.
4. `.ctx/current.json` und `.ctx/current.xml` mit der Änderung committen, dazu `.ctx/acks.json`, falls vorhanden.

Der Job vergleicht den Branch mit der Abzweigung vom Zielbranch. Das Bündel muss genau dort gebaut sein; nach einem
Rebase also neu bauen. Ein Pull Request ohne Bündel schlägt fehl. Zwei parallele Pull Requests ändern dieselben
Bündeldateien, der zweite bekommt deshalb einen Merge-Konflikt. Wer das nicht will, löscht die Bündeldateien vor
dem Merge.

## Nachweis

`python adapters/e2e/run.py` prüft alle Adapter an einem kleinen Projekt. Was davon echt und was gespielt ist, steht
in [E2E.md](../docs/E2E.md).
