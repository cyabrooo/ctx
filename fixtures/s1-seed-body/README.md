# s1-seed-body

Herkunft: hono-79bd2775. Dort zeigte ein Bündel nur den Kopf einer langen Klasse, um die es ging. Der Agent musste den
Rest nachladen.

Namespace `Routing` → Klasse `PatternRouter` → Methoden. Die Klasse muss vollständig im Bündel stehen, dazu der Kopf
des Namespace, beides vor dem Test. Die Klassen `StaticRouter` und `RouteTable` daneben gehören nicht hinein, obwohl
ihre Namen der Aufgabe ähneln.

- `tight-budget`: gleicher Inhalt auch dann, wenn fast nichts frei bleibt.
- `too-small`: passt der Rumpf nicht, bricht der Lauf ab und nennt das nötige Budget.
- `no-seed-body`: Negativkontrolle. Ohne den Rumpf muss die Prüfung anschlagen.
