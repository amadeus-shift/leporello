#!/usr/bin/env python3
"""Baut die Website nach website/dist/. Braucht nur Python.

Eine Sprache ist eine Datei in texte/. de.json liegt an der Wurzel, jede weitere
(fr.json, rm.json ...) in einem eigenen Ordner. Der Sprachwechsel erscheint von selbst.
"""
import html
import json
import re
import shutil
from pathlib import Path

HIER = Path(__file__).resolve().parent
REPO = HIER.parent
ZIEL = HIER / "dist"
ERSTE = "de"
ADRESSE = "https://amadeus-shift.github.io/leporello/"
VON_RECHTS = {"ar", "ckb", "fa", "he", "ur"}

texte = {p.stem: json.loads(p.read_text("utf-8")) for p in sorted((HIER / "texte").glob("*.json"))}
vorlage = (HIER / "seite.html").read_text("utf-8")
gebraucht = set(re.findall(r"{{(\w+)}}", vorlage)) - {"wurzel", "sprachen", "dir", "schrift", "adresse", "andere", "vorschau"}

shutil.rmtree(ZIEL, ignore_errors=True)
(ZIEL / "bilder").mkdir(parents=True)
shutil.copy(HIER / "stil.css", ZIEL)
shutil.copy(HIER / "thema.js", ZIEL)
shutil.copy(HIER / "zapstore.svg", ZIEL)
shutil.copy(HIER / "blaettern.js", ZIEL)
shutil.copy(HIER / "kopieren.js", ZIEL)
shutil.copy(HIER / "vorschau.png", ZIEL)
# Zeigt Google, wem die Seite gehört. Besucher laden sie nie.
for datei in HIER.glob("google*.html"):
    shutil.copy(datei, ZIEL)
shutil.copytree(HIER / "schrift", ZIEL / "schrift")
shutil.copy(REPO / "linux/data/io.github.amadeus_shift.leporello.svg", ZIEL / "bilder/logo.svg")
for bild in (REPO / "docs").glob("*.webp"):
    shutil.copy(bild, ZIEL / "bilder")


def adresse(k):
    return ADRESSE if k == ERSTE else f"{ADRESSE}{k}/"


# Für Suchmaschinen: jede Seite nennt sich selbst und alle anderen Sprachen. Google liest die Sitemap auf github.io oft nicht.
andere = "\n".join(
    f'<link rel="alternate" hreflang="{sprache}" href="{adresse(k)}">'
    # de-CH allein gälte nur für die Schweiz.
    for k, t in texte.items() for sprache in dict.fromkeys((t["lang"], k))
) + f'\n<link rel="alternate" hreflang="x-default" href="{adresse("en")}">'

for kuerzel, text in texte.items():
    if fehlt := gebraucht - text.keys():
        raise SystemExit(f"texte/{kuerzel}.json: es fehlt {', '.join(sorted(fehlt))}")
    wurzel = "./" if kuerzel == ERSTE else "../"

    def pfad(k):
        return wurzel if k == ERSTE else f"{wurzel}{k}/"

    links = "".join(
        f'<a href="{pfad(k)}" lang="{t["lang"]}" hreflang="{t["lang"]}"'
        + (' aria-current="page"' if k == kuerzel else "")
        + f'><bdi>{html.escape(t["sprache"])}</bdi></a>'
        for k, t in sorted(texte.items(), key=lambda e: e[1]["sprache"].casefold())
    )
    # Die eigene Schrift kennt nur einen Teil der lateinischen Zeichen. Wo ein Buchstabe fehlt,
    # nimmt die ganze Seite die Schrift des Geräts, statt mitten im Wort zu wechseln.
    fremd = any(c.isalpha() and ord(c) > 0xFF and c not in "œŒ" for v in text.values() for c in v)
    werte = {k: html.escape(v) for k, v in text.items()} | {
        "wurzel": wurzel,
        "adresse": adresse(kuerzel),
        "andere": andere,
        "vorschau": f"{ADRESSE}vorschau.png",
        "dir": "rtl" if kuerzel in VON_RECHTS else "ltr",
        "schrift": "geraet" if fremd else "eigen",
        "sprachen": f'<details class="sprachen"><summary><bdi>{html.escape(text["sprache"])}</bdi></summary><div>{links}</div></details>',
    }
    seite = re.sub(r"{{(\w+)}}", lambda m: werte[m[1]], vorlage)
    ordner = ZIEL if kuerzel == ERSTE else ZIEL / kuerzel
    ordner.mkdir(exist_ok=True)
    (ordner / "index.html").write_text(seite, "utf-8")

# Für Suchmaschinen: alle Seiten.
(ZIEL / "sitemap.xml").write_text(
    '<?xml version="1.0" encoding="UTF-8"?>\n'
    '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n'
    + "".join(f"<url><loc>{adresse(k)}</loc></url>\n" for k in texte)
    + "</urlset>\n",
    "utf-8",
)

print(f"{ZIEL}: {', '.join(texte)}")
