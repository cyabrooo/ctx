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
