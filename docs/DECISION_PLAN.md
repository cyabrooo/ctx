# Entscheidungsrunde: Einwände und Festlegungen

Der Auftrag verlangt, Widerspruch zu dokumentieren statt still abzuweichen. Jeder Einwand nennt die Vorgabe, den
Einwand mit Begründung und was hier tatsächlich gemacht wird.

## E1: Vollständige Klasse und keine Geschwister (S1)

- **Vorgabe:** Der vollständige Rumpf jedes Seeds, einschließlich der umschließenden Klasse, aber keine unbeteiligten
  Geschwisterdefinitionen. Unabhängig vom freien Budget.
- **Einwand:** Ist der Seed eine Methode, widersprechen sich beide Sätze: Die vollständige Klasse *besteht* aus den
  Geschwistern. Und ein festes Budget kann nicht unabhängig vom Budget eingehalten werden.
- **Umsetzung:** Vollständig ist die Definition, auf die der Seed zeigt, also die ganze Klasse oder die ganze Methode.
  Was sie umschließt, erscheint mit seinem Kopf. Passt das nicht, bricht der Lauf ab und nennt das nötige Budget.
  Ein Bündel ohne Rumpf entsteht nie.
- **Preis:** Eine sehr große Klasse als Seed sprengt das Standardbudget. Auf dem Dev-Satz kam das in 20 Aufgaben nicht
  vor.

## E2: Coverage sagt nicht, welcher Test lief (S2)

- **Vorgabe:** Coverage plus Namensnähe macht einen Test verpflichtend, geprüft mit einer `coverage.xml`.
- **Einwand:** Cobertura nennt nur, *dass* eine Zeile lief, nicht durch welchen Test. Aus dem Bericht eines ganzen
  Testlaufs folgt für jeden namensähnlichen Test „Coverage + Name“, und der GIS-Fehler wäre wieder da.
- **Umsetzung:** Ein Bericht gehört zu genau einer Testdatei, `ctx index --coverage coverage.xml --coverage-test DATEI`.
  Ohne diese Angabe wird Cobertura abgelehnt. Gezählt wird je Definition und nur, wenn eine Zeile im Rumpf lief:
  Die `def`-Zeile läuft schon beim Import.
- **Folge:** Ohne eigens erzeugte Berichte je Testdatei gibt es in der Praxis nur Import + Name. In den
  Benchmark-Repositories liegt keine Coverage vor, der Benchmark misst diesen Weg also nicht.

## E3: Import ohne Namensbezug (S2, Fall D)

- **Vorgabe:** Nicht verpflichtend.
- **Einwand:** So fallen echte Tests weg, deren Titel ein Verhalten beschreiben statt eines Namens.
- **Umsetzung:** Wie vorgegeben, aber nicht still. Bis zu drei solche Dateien stehen mit Vertrauen 0.4 unter
  `<uncertainty>`, der Rest wird gezählt. Fehlschlagende Tests aus der Aufgabe sind immer verpflichtend. Sie sind kein
  Rückschluss, sondern die Aufgabe selbst.

## E4: Verpflichtend heißt nicht abgedruckt (S2, S3)

- Das Gate braucht die Testdatei, der Agent braucht ihren Text nur, wenn sie etwas über den Seed zeigt. Deshalb steht
  die Pflichtliste getrennt unter `<required>`. Als Code erscheinen nur Testfälle, die den Seed berühren, abdecken oder
  nach ihm benannt sind.
- Höchstens sechs verknüpfte Testdateien sind Pflicht, sonst liefe bei viel benutzten Klassen die halbe Suite. Weitere
  werden gezählt, nicht verschwiegen.

## E5: Suche vollständig sperren (S4)

- **Vorgabe:** Nach dem Bündel ist die Suche vollständig gesperrt, einzige Ausnahme ist der Erweiterungswunsch.
- **Einwand:** Der Auftrag nennt unter Problem E selbst „Suchsperren teilweise zu breit“. Eine volle Sperre setzt
  voraus, dass das Bündel richtig liegt. In Runde 1 fehlte in 3 von 20 Dev-Aufgaben die richtige Datei. Dann muss der
  Agent ein Symbol beim Namen nennen können, das er noch nicht kennt.
- **Umsetzung:** Wie vorgegeben, ohne Ausnahme für Wiederholung oder nach der ersten Änderung. „Suche“ sind `Grep`,
  `Glob` und Suchbefehle in Bash. Eine einzelne Datei zu lesen ist keine Suche und bleibt erlaubt, wird aber vermerkt.
  Sonst wäre ein falsches Bündel eine Sackgasse.
- **Alternative:** Suche freigeben, sobald ein Erweiterungswunsch nichts gefunden hat. Entscheiden sollte das die
  Zahl der abgelehnten Suchen in fehlgeschlagenen Läufen, sie wird in S7 berichtet.

## E6: Drei Blockaden und Mindestintervall (S4)

- **Vorgabe:** Höchstens drei Blockaden in Folge, mindestens fünf Sekunden Abstand, Idempotenz über den Diff-Hash.
- **Umsetzung:** Der Hash umfasst außer den Änderungen auch Commit, Bündel, bestätigte Invarianten und Konfiguration.
  Der Diff allein reicht nicht: Ein Erweiterungswunsch kann aus Rot Grün machen, ohne dass sich eine Datei ändert.
- **Lücke, die bleibt:** Lehnt der Benutzer `ctx_seed` ab oder ruft der Agent es nicht auf, gibt es kein Bündel und
  damit kein Gate. Im Benchmark zählt ein solcher Lauf als `unverified`, nicht als grün.
