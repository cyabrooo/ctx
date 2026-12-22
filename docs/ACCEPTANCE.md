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
