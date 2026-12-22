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

## E7: Fünf Prozentpunkte sind mit 50 Aufgaben nicht zeigbar (S7)

- **Vorgabe:** Bestätigt ist die Token-These nur, wenn die Erfolgsquote höchstens fünf Prozentpunkte schlechter ist.
- **Einwand:** Selbst wenn zwei Arme jede Aufgabe gleich lösen, reicht das gepaarte 95-%-Intervall (Tango) bei
  10 Aufgaben bis −28, bei 20 bis −16 und bei 50 bis −7 Prozentpunkte. Erst ab 73 Aufgaben je Stratum ohne eine einzige
  Abweichung läge es über −5. „BESTÄTIGT“ ist mit diesem Umfang also von vornherein unerreichbar.
- **Umsetzung:** Umfang und Grenze bleiben wie vorgegeben. Ist die Ersparnis belegt, die Nichtunterlegenheit aber nicht,
  heißt das Ergebnis „günstiger, Nichtunterlegenheit nicht abschließend“ und zählt nicht als bestätigt.
- **Alternative:** Etwa 150 Aufgaben je Stratum, oder eine weitere Grenze von 15 Punkten. Beides ist eine Entscheidung
  des Auftraggebers und darf nicht nach dem Lauf fallen.

## E8: „Problem C: Gate-Kosten fehlen“ stimmt nur zum Teil (S5)

Die Modellkosten der Gate-Runden waren in Runde 1 in der Summe enthalten, nur nicht einzeln ausgewiesen. Gefehlt haben
dagegen die Kosten von Läufen, die am Zeitlimit abbrechen: Sie wären mit 0 gebucht worden. In Runde 1 gab es keinen.
Beides ist behoben.

## Versuchsplan (S6), festgelegt vor dem ersten Lauf

1. **Aufgaben:** `bench/tasks/round2.json`, gezogen nach der Regel in `bench/mine.py`, keine aus Runde 1. Jede ist vorher
   rot und nachher grün, je Testlauf höchstens 30 s. Alle geprüften Kandidaten mit Ausschlussgrund stehen in
   `bench/results/round2/mining.jsonl`.
2. **Strata:** A und B kommen aus denselben fünf Repositories unter 5.000 Dateien, C aus dreien darüber. So überschneiden
   sie sich nicht. In A steht zusätzlich ein Satz mit den Dateien der echten Lösung; welche Aufgaben das sind, ist
   ausgelost. In B sind Texte ausgeschlossen, die eine dieser Dateien nennen.
3. **Arme:** `baseline`, `prompt`, `mcp`; gleicher Text, Commit, Modell, eingebaute Werkzeuge und Grenzen
   (600 s, 0,50 USD je Lauf). Modell ist die kleinste Klasse. Je Aufgabe und Arm ein Lauf, Reihenfolge gemischt mit
   Startwert 2, drei Läufe gleichzeitig.
4. **Wiederholt** wird nur, wenn der Dienst ausfällt und der Agent deshalb zu keinem Ende kommt, für alle Arme
   gleich, höchstens einmal. Beide Versuche werden bezahlt.
5. **Scheitert `ctx build`** an einer Aufgabe, läuft `prompt` ohne Bündel und zählt trotzdem mit.
6. **Berechtigungen:** Die Läufe geben die Werkzeuge mit `--allowedTools` frei, sonst käme kein Arm mit ctx zum Zug.
   Der normale Modus ist getrennt geprüft, siehe DECISION_BASELINE.md. Der Benchmark sagt über ihn nichts.
7. ctx wird nach dem Start nicht mehr geändert.

8. **Vor dem ersten Lauf berichtigt:** Beim ersten Ziehen scheiterten 20 Kandidaten aus networkx und 9 aus scrapy schon
   beim Start von pytest, weil die Testumgebung unvollständig war. Das hätte die Auswahl verzerrt. Beide Umgebungen
   sind berichtigt und beide Projekte mit derselben Regel neu gezogen. Die übrigen sechs blieben, wie sie waren.
9. **Dünne Aufgaben bleiben drin.** `scrapy-953a7f42` sagt nur „Fix a merge error“. Die Regel hat sie gezogen, und
   Aussortieren von Hand ist nicht erlaubt.

## Nachtrag nach acht von 150 Läufen: Die Bewertung wird berichtigt

Beim Durchsehen der ersten acht Läufe fiel eine richtige Lösung als `fail` auf (`prettier-089c328c`, `baseline`). Der
Agent hatte einen eigenen Test dazugelegt, und bei prettier läuft immer das ganze Testverzeichnis. Der Fehler liegt in der
Bewertung, nicht im Lauf, und trifft alle Arme.

- **Regel für alle 150 Läufe** (`bench/judge.py`): Vom Ergebnis des Agenten zählt nur, was er außerhalb von Tests
  geändert hat. Dazu kommen die Tests der echten Lösung.
- Kein Lauf wird dafür wiederholt oder angehalten. Die Änderungen jedes Laufs sind gespeichert.
- Beide Bewertungen stehen in den Ergebnissen (`outcome`, `first_outcome`), und der Bericht nennt jede Abweichung.
- Bekannt waren zu diesem Zeitpunkt die acht Läufe; die Regel ändert davon genau den einen.

## Auswertung (S7), festgelegt vor dem ersten Lauf

`bench/evaluate.py` rechnet, Regeln wie im Auftrag, mit diesen Festlegungen:

- **Gelöst** heißt: Der Agent kam selbst zum Ende und die Tests der echten Lösung laufen. Ob das Gate grün ist, steht
  daneben.
- **Kostenquotient:** geometrisches Mittel der Quotienten je Aufgabe in USD, Bootstrap über Aufgaben, 10.000 Ziehungen.
  Gescheiterte und abgebrochene Läufe zählen mit ihren Kosten mit. Das Verhältnis der Summen steht als Gegenprobe
  dabei, entscheidet aber nicht.
- **Nichtunterlegenheit:** untere Grenze der gepaarten Differenz über −5 Prozentpunkten.
- **Je Arm und Stratum:** A Intervall unter 1 und nicht unterlegen; A? Intervall unter 1, Unterlegenheit offen;
  B Intervall enthält 1; C Intervall über 1.
- **TOKEN-THESE:** BESTÄTIGT, wenn ein Arm in allen Strata A hat. WIDERLEGT, wenn beide Arme überall C haben.
  STRATUMABHÄNGIG, wenn ein Arm in einem Teil der Strata A oder A? hat. Sonst NICHT NACHGEWIESEN.
- **PRODUKTNUTZEN:** BESTÄTIGT, wenn ein Arm über alle Aufgaben mehr löst (Intervall über 0) oder das Gate bei ungelösten
  Aufgaben klar häufiger rot ist als bei gelösten (Wilson-Intervalle getrennt). WIDERLEGT, wenn für beide Arme das
  Gegenteil belegt ist. Sonst NICHT NACHGEWIESEN.
- **Mehrfachvergleiche:** Sechs Intervalle ohne Korrektur. Gäbe es keinen Effekt, läge mit rund 14 %
  Wahrscheinlichkeit trotzdem eines ganz unter 1. Ein einzelner Treffer ist deshalb ein Hinweis, kein Beweis.
