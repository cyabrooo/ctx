# s2-test-signals

Herkunft: django-9e2e5a31. Dort machte allein der Name einen GIS-Test verpflichtend. Er hatte mit der Änderung nichts
zu tun und kostete Gate-Läufe.

Seed ist `reproject` in `src/gis/transform.py`.

| Fall | Datei | Signale | Pflicht |
|---|---|---|---|
| A | `tests/db/test_transform_rows.py` | Name | nein, Vertrauen 0.4 |
| B | `tests/gis/test_transform.py` | Import + Name | ja |
| C | `tests/gis/test_reproject_command.py` | Coverage + Name | ja |
| D | `tests/gis/test_layers.py` | Import | nein, Vertrauen 0.4 |
| – | `tests/gis/test_transform_box.py` | Name; Coverage nur für `bounds` in derselben Datei | nein |

Die letzte Zeile prüft, dass Coverage der Datei nicht als Coverage der Definition gilt.

Die Gate-Schritte zeigen: Verschwindet ein Pflichttest oder nur ein Fall daraus, meldet das Gate das mit den Signalen,
auf denen die Pflicht beruht. Beim optionalen Test meldet es nur, was für jede Datei außerhalb des Bündels gilt.
