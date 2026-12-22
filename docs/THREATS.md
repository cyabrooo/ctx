# Bedrohungsmodell

ctx läuft lokal mit den Rechten des Benutzers. Es schützt vor **Versehen und Bequemlichkeit** eines Agenten, nicht vor
einem Angreifer mit Schreibrecht im Repository.

| Risiko | Umgang |
|---|---|
| **Fremdes Repository führt Code aus.** `ctx verify` startet das Testkommando aus `.ctx/config.toml`. | Wie bei `npm test`: nur in Repositories verwenden, denen man vertraut. `index`, `build`, `show` und `expand` führen nichts aus dem Repository aus. Git läuft mit abgeschaltetem `fsmonitor` und ohne externe Diff-Programme. |
| **Befehlsinjektion über Dateinamen.** | Keine Shell. Testkommandos sind Argumentlisten, Namen mit führendem `-` bekommen `./` vorangestellt. |
| **Prompt-Injection über Code im Bündel.** Kommentare können Anweisungen an den Agenten enthalten. | Nicht gelöst. Das Bündel zeigt dieselben Dateien, die der Agent sonst selbst öffnen würde. Inhalt kann das XML nicht verlassen (CDATA und Attribute sind maskiert). |
| **Agent lockert das Gate.** Er ändert `.ctx/config.toml`, das Sidecar oder die Tests. | Änderungen an `config.toml` sind ein Verstoß, solange die Datei nicht im Bündel ist. Beiläufige Änderungen am Bündel fallen über den Hash auf. Ein Agent mit Shell-Zugriff kann trotzdem den Hash neu berechnen, ein neues Bündel bauen, `ctx ack` aufrufen oder Tests abschwächen. Dagegen hilft nur ein Lauf außerhalb seiner Reichweite, also `ctx verify --base` in der CI, und ein Review von Teständerungen. |
| **Geheimnisse im Bündel.** | ctx liest nur Dateien, die Git verfolgt oder nicht ignoriert. Eine nicht ignorierte `.env` kann im Bündel landen. |
| **Datenabfluss.** | Kein Netzwerkcode, keine Telemetrie. Das Protokoll für `ctx stats` liegt in `.git/ctx/log.jsonl` und verlässt den Rechner nicht. Es enthält Dateinamen und Suchmuster. |
| **Vergiftete Notizen.** `.ctx/memory.json` geht ins Bündel. | Wie jede Datei im Repository gehört sie ins Review. Notizen sind auf 500 Bytes begrenzt und stehen im Bündel als solche gekennzeichnet. MCP bietet kein Werkzeug zum Schreiben an. |
| **MCP und Hooks.** | Der Server liest nur aus dem Repository, in dem er gestartet wurde, und bietet kein `ack` an. Die mitgelieferte Konfiguration gibt die vier ctx-Tools frei; `ctx_verify` startet dabei das konfigurierte Testkommando ohne Rückfrage. |
| **Pfade nach außen.** Symlinks, `..` in Anfragen. | Symlinks werden nicht verfolgt, Pfade außerhalb des Repositorys abgelehnt. |
