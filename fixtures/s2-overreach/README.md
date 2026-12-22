# s2-overreach

Ein fremdes Paket unter `packages/image` hat zufällig dieselben Namen: `transform.py`, `reproject`,
`test_transform.py`. Sein Test importiert das eigene Modul, und die Coverage gehört auch dorthin. Er darf für
`src/gis/transform.py` deshalb nicht verpflichtend werden, der echte Test schon.
