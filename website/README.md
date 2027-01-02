# Website

Eine Seite aus HTML und CSS (JavaScript nur für den Hell/Dunkel-Schalter, `thema.js`, und das Durchblättern der App-Bilder beim Scrollen, `blaettern.js`, und den Knopf zum Kopieren der Lightning-Adresse, `kopieren.js`), mit eigener Schriftdatei und ohne Anfragen an andere Server.

```
python3 website/build.py
python3 -m http.server 8087 --directory website/dist
```

- `seite.html` Aufbau und das gezeichnete Leporello
- `stil.css` Gestaltung, hell und dunkel nach Einstellung des Geräts oder Wahl am Schalter
- `texte/de.json` alle Texte
- `schrift/` Google Sans Flex (OFL), gekürzt auf lateinische Zeichen; was fehlt, zeigt die Schrift des Geräts

App-Bilder und Logo kopiert `build.py` aus `docs/` und `linux/data/`. Neue Bilder dort ablegen genügt.

**Veröffentlichen:** `./publish.sh` baut und legt die Seite in den Zweig `gh-pages`, neben die Linux-Updates (`repo/`). Nicht zwischen `release.sh` und `updates.sh` laufen lassen, sonst ist danach wieder die ältere Seite online.

**Neue Sprache:** `texte/de.json` als `texte/fr.json` kopieren und übersetzen, `lang` und `sprache` anpassen, neu bauen.

Das Sprachmenü entsteht aus allen Dateien in `texte/`. Rechts-nach-links-Sprachen stehen in `build.py` (`VON_RECHTS`). Braucht eine Sprache Buchstaben, die die eigene Schrift nicht hat, nimmt ihre Seite die Schrift des Geräts. Alle Sprachen ausser Deutsch und Englisch sind maschinell übersetzt und von niemandem gegengelesen.
Fehlt ein Text, sagt es `build.py`.

**Google:** `google….html` bestätigt der Search Console, wem die Seite gehört. Nicht löschen, sonst verfällt die Bestätigung. Sie misst nichts.

**Suchmaschinen:** `build.py` schreibt `sitemap.xml` und in jede Seite ihre Adresse und alle anderen Sprachen von selbst, auch für neue. `vorschau.png` erscheint, wenn jemand den Link teilt.
