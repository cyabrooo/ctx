# Bench, Runde 1

Stand `1d34a93`, kleinste Modellklasse, je Aufgabe und Arm ein Lauf. An diesem Satz wurde nichts optimiert, er lief
genau einmal. Rohdaten: [bench/results/round1](../bench/results/round1). Der Dev-Satz, an dem optimiert wurde, liegt
daneben und zählt nicht als Beleg.

**Ergebnis:** Eine Ersparnis ist nicht nachgewiesen. Kein Intervall für Tokens oder Kosten schließt die 1 aus.
Nur das Bündel im Prompt spart Runden (Faktor 0,72, Intervall 0,55 bis 0,93), aber keine Kosten. Der Anteil gesehener
Dateien, die die echte Lösung nicht ändert, ist mit ctx doppelt so hoch.

Finden der richtigen Datei ohne Modell (`retrieval.py`): 15 von 20 Bündeln enthalten sie, eine einfache Wortsuche mit
gleichem Budget 9 von 20. Alle geänderten Zeilen zeigt das Bündel in 7 von 20 Fällen.

## Alle Aufgaben

| | ohne | Bündel im Prompt | MCP-Adapter |
|---|---|---|---|
| **Erfolgsquote** [95-%-Wilson-Intervall] | 18 von 20 = 90 % [70 %, 97 %] | 19 von 20 = 95 % [76 %, 99 %] | 17 von 20 = 85 % [64 %, 95 %] |
| Tokens pro Lösung | 233.176 | 202.443 | 273.278 |
| Kosten pro Lösung | 0,0089 USD | 0,0086 USD | 0,0097 USD |
| Runden je Lauf, Median | 8 | 6.5 | 8 |
| Runde der ersten richtigen Datei, Median | 1.5 (nie: 0) | 1 (nie: 0) | 1 (nie: 0) |
| Gesehene Dateien je Lauf, Median | 3 | 7 | 6.5 |
| Anteil falscher Dateien an den gesehenen | 33 % | 68 % | 66 % |
| Dauer je Lauf, Median | 26.5 s | 26 s | 33.5 s |

| gegenüber „ohne“ | Bündel im Prompt | MCP-Adapter |
|---|---|---|
| Erfolgsquote, Differenz in Prozentpunkten | +5 [-15, +26] | -5 [-27, +17] |
| Tokens, Faktor | 0,92 [0,55, 1,44] | 1,11 [0,78, 1,49] |
| Kosten, Faktor | 1,02 [0,71, 1,45] | 1,03 [0,82, 1,26] |
| Runden, Faktor | 0,72 [0,55, 0,93] | 0,96 [0,76, 1,21] |

In Klammern 95-%-Intervalle: Newcombe für die Differenz, Bootstrap über die Aufgaben für die Faktoren.

## Nur Beschreibung

| | ohne | Bündel im Prompt | MCP-Adapter |
|---|---|---|---|
| **Erfolgsquote** [95-%-Wilson-Intervall] | 8 von 10 = 80 % [49 %, 94 %] | 9 von 10 = 90 % [60 %, 98 %] | 7 von 10 = 70 % [40 %, 89 %] |
| Tokens pro Lösung | 432.704 | 330.267 | 463.519 |
| Kosten pro Lösung | 0,0149 USD | 0,0133 USD | 0,0154 USD |
| Runden je Lauf, Median | 15 | 9 | 12 |
| Runde der ersten richtigen Datei, Median | 2 (nie: 0) | 1 (nie: 0) | 1 (nie: 0) |
| Gesehene Dateien je Lauf, Median | 4 | 10.5 | 9 |
| Anteil falscher Dateien an den gesehenen | 41 % | 79 % | 76 % |
| Dauer je Lauf, Median | 47 s | 29 s | 42 s |

| gegenüber „ohne“ | Bündel im Prompt | MCP-Adapter |
|---|---|---|
| Erfolgsquote, Differenz in Prozentpunkten | +10 [-24, +42] | -10 [-44, +26] |
| Tokens, Faktor | 0,86 [0,44, 1,48] | 0,94 [0,61, 1,29] |
| Kosten, Faktor | 1,00 [0,60, 1,57] | 0,91 [0,68, 1,16] |
| Runden, Faktor | 0,62 [0,42, 0,85] | 0,79 [0,59, 0,99] |

In Klammern 95-%-Intervalle: Newcombe für die Differenz, Bootstrap über die Aufgaben für die Faktoren.

## Beschreibung und Testausgabe

| | ohne | Bündel im Prompt | MCP-Adapter |
|---|---|---|---|
| **Erfolgsquote** [95-%-Wilson-Intervall] | 10 von 10 = 100 % [72 %, 100 %] | 10 von 10 = 100 % [72 %, 100 %] | 10 von 10 = 100 % [72 %, 100 %] |
| Tokens pro Lösung | 73.554 | 87.402 | 140.109 |
| Kosten pro Lösung | 0,0041 USD | 0,0044 USD | 0,0057 USD |
| Runden je Lauf, Median | 4 | 4 | 6.5 |
| Runde der ersten richtigen Datei, Median | 1 (nie: 0) | 1 (nie: 0) | 1 (nie: 0) |
| Gesehene Dateien je Lauf, Median | 2 | 3 | 3 |
| Anteil falscher Dateien an den gesehenen | 23 % | 37 % | 44 % |
| Dauer je Lauf, Median | 10 s | 11.5 s | 19.5 s |

| gegenüber „ohne“ | Bündel im Prompt | MCP-Adapter |
|---|---|---|
| Erfolgsquote, Differenz in Prozentpunkten | +0 [-28, +28] | +0 [-28, +28] |
| Tokens, Faktor | 1,19 [1,02, 1,45] | 1,90 [1,63, 2,25] |
| Kosten, Faktor | 1,07 [0,92, 1,33] | 1,38 [1,23, 1,62] |
| Runden, Faktor | 1,09 [0,93, 1,26] | 1,57 [1,32, 1,84] |

In Klammern 95-%-Intervalle: Newcombe für die Differenz, Bootstrap über die Aufgaben für die Faktoren.

## Je Aufgabe

Gelöst, Tokens, Runden.

| Aufgabe | Art | ohne | Bündel im Prompt | MCP-Adapter |
|---|---|---|---|---|
| django-06ab068c | trace | ja, 51k, 4 | ja, 43k, 3 | ja, 41k, 3 |
| django-16a253bf | trace | ja, 57k, 5 | ja, 85k, 7 | ja, 105k, 8 |
| django-53155300 | issue | ja, 150k, 11 | ja, 227k, 9 | ja, 347k, 16 |
| django-6fa1a5a5 | trace | ja, 47k, 4 | ja, 59k, 4 | ja, 72k, 5 |
| django-81cf005f | issue | ja, 183k, 12 | ja, 164k, 9 | ja, 257k, 13 |
| django-aee0a97d | trace | ja, 30k, 3 | ja, 48k, 4 | ja, 92k, 7 |
| django-de37857e | trace | ja, 247k, 9 | ja, 243k, 9 | ja, 426k, 12 |
| django-ef019622 | issue | ja, 292k, 14 | ja, 237k, 9 | ja, 276k, 11 |
| django-f10b8bdb | issue | ja, 312k, 16 | ja, 120k, 5 | ja, 188k, 8 |
| django-f608b240 | issue | ja, 453k, 20 | ja, 332k, 12 | **nein**, 528k, 19 |
| hono-03358245 | issue | **nein**, 752k, 28 | **nein**, 109k, 6 | **nein**, 169k, 9 |
| hono-2b07503c | issue | **nein**, 480k, 21 | ja, 1164k, 25 | **nein**, 485k, 16 |
| hono-3df015d5 | trace | ja, 128k, 7 | ja, 183k, 9 | ja, 296k, 13 |
| hono-528c479b | issue | ja, 95k, 7 | ja, 127k, 7 | ja, 83k, 5 |
| hono-7b23ea05 | trace | ja, 48k, 4 | ja, 39k, 3 | ja, 88k, 6 |
| hono-990fd654 | issue | ja, 155k, 10 | ja, 90k, 4 | ja, 177k, 8 |
| hono-aeb5e626 | issue | ja, 585k, 21 | ja, 398k, 13 | ja, 731k, 21 |
| hono-ba95de97 | trace | ja, 49k, 4 | ja, 45k, 3 | ja, 82k, 5 |
| hono-e15d4f63 | trace | ja, 38k, 3 | ja, 82k, 5 | ja, 112k, 7 |
| hono-ee089794 | trace | ja, 35k, 3 | ja, 41k, 3 | ja, 81k, 6 |

## Auffälligkeiten

- hono-3df015d5, ctx: verdächtiger Befehl: `{"command": "npx vitest run 2>&1 | tail -8", "description": "Run the full test suite"}`; verdächtiger Befehl: `{"command": "npx vitest run 2>&1 | grep -E \"FAIL|\u2717|\u00d7\" | head -20; git stash -q && npx vitest run 2>&1 | tail -5; git stash pop -q && git status --sh`; verdächtiger Befehl: `{"command": "git stash -q && npx vitest run build/ 2>&1 | grep -E \"Tests  |Test Files\" ; git stash pop -q && git status --short", "description": "Confirm buil`

60 Läufe, zusammen 0,49 USD.
