#!/usr/bin/env python3
"""Write the public example-book pages from the 2010 cartons."""

from __future__ import annotations

import html
import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
CARTONS = ROOT / "evals" / "exemples" / "cartons"
NS = {"v": "http://barrelorgandiscovery.org/virtualbook/2010"}

COPY = {
    "fr": {
        "lang": "fr",
        "title": "Cartons d’exemple — APrint Studio NG",
        "description": "Cartons d’orgue publics, droits ouverts, arrangés par IA pour le 52 Limonaire Fournier.",
        "home": "./",
        "css": "site.css",
        "studio": "studio/",
        "scripting": "scripting/",
        "mcp": "mcp/README.md",
        "books": "exemples/books/",
        "langs": [
            ("./exemples.html", "fr", "Français", True),
            ("en/exemples.html", "en", "English", False),
            ("de/exemples.html", "de", "Deutsch", False),
            ("nl/exemples.html", "nl", "Nederlands", False),
        ],
        "h1": "Cartons d’exemple",
        "lede": "Des cartons publics pour le 52 Limonaire Fournier, à ouvrir dans le studio.",
        "intro": [
            "Ces fichiers <code>.book</code> sont des arrangements faits par IA. Chaque carton nomme l’œuvre, la source et la licence.",
            "Les droits sont ouverts : domaine public, ou licence Creative Commons. Quand la licence demande le partage dans les mêmes conditions, le carton suit cette licence. Trois sources de Liszt sont en CC BY-NC-SA 4.0 : pas d’usage commercial.",
            "Ouvrez un carton dans le studio en ligne, ou téléchargez-le pour le bureau. L’orgue entendu est le paquet 52 Limonaire Fournier.",
        ],
        "open_studio": "Ouvrir le studio dans le navigateur",
        "cols": ("Œuvre", "Auteur", "Licence", "Carton"),
        "download": "Télécharger",
        "open": "Ouvrir",
        "nc": "pas d’usage commercial",
        "public": "domaine public",
        "nav_home": "Accueil",
        "nav_studio": "Studio dans le navigateur",
        "nav_player": "Lecteur en ligne",
        "player": "lecteur.html",
        "nav_scripting": "Guide des scripts",
        "nav_mcp": "Tutoriel MCP",
        "source": "Source",
        "footer": "Copyright (C) 2026 Patrice Freydiere. L’interface du studio est en anglais, en français, en néerlandais et en allemand.",
        "lang_label": "Langue",
        "hreflang": {
            "fr": "exemples.html",
            "en": "en/exemples.html",
            "de": "de/exemples.html",
            "nl": "nl/exemples.html",
        },
    },
    "en": {
        "lang": "en",
        "title": "Example books — APrint Studio NG",
        "description": "Public barrel-organ books, open rights, arranged by AI for the 52 Limonaire Fournier.",
        "home": "./",
        "css": "../site.css",
        "studio": "../studio/",
        "scripting": "scripting/",
        "mcp": "../mcp/README.md",
        "books": "../exemples/books/",
        "langs": [
            ("../exemples.html", "fr", "Français", False),
            ("./exemples.html", "en", "English", True),
            ("../de/exemples.html", "de", "Deutsch", False),
            ("../nl/exemples.html", "nl", "Nederlands", False),
        ],
        "h1": "Example books",
        "lede": "Public books for the 52 Limonaire Fournier, ready to open in the studio.",
        "intro": [
            "These <code>.book</code> files are arrangements made by AI. Each book names the work, the source, and the license.",
            "The rights are open: public domain, or a Creative Commons license. When the license asks for share-alike, the book keeps that license. Three Liszt sources are CC BY-NC-SA 4.0: no commercial use.",
            "Open a book in the online studio, or download it for the desktop. The organ you hear is the 52 Limonaire Fournier bundle.",
        ],
        "open_studio": "Open the studio in the browser",
        "cols": ("Work", "Author", "License", "Book"),
        "download": "Download",
        "open": "Open",
        "nc": "no commercial use",
        "public": "public domain",
        "nav_home": "Home",
        "nav_studio": "Studio in the browser",
        "nav_player": "Online player",
        "player": "lecteur.html",
        "nav_scripting": "Scripting guide",
        "nav_mcp": "MCP tutorial",
        "source": "Source",
        "footer": "Copyright (C) 2026 Patrice Freydiere. The studio interface is English, French, Dutch, and German.",
        "lang_label": "Language",
        "hreflang": {
            "fr": "../exemples.html",
            "en": "exemples.html",
            "de": "../de/exemples.html",
            "nl": "../nl/exemples.html",
        },
    },
    "de": {
        "lang": "de",
        "title": "Beispielbücher — APrint Studio NG",
        "description": "Öffentliche Drehorgelbücher, offene Rechte, von KI arrangiert für die 52er Limonaire Fournier.",
        "home": "./",
        "css": "../site.css",
        "studio": "../studio/",
        "scripting": "scripting/",
        "mcp": "../mcp/README.md",
        "books": "../exemples/books/",
        "langs": [
            ("../exemples.html", "fr", "Français", False),
            ("../en/exemples.html", "en", "English", False),
            ("./exemples.html", "de", "Deutsch", True),
            ("../nl/exemples.html", "nl", "Nederlands", False),
        ],
        "h1": "Beispielbücher",
        "lede": "Öffentliche Bücher für die 52er Limonaire Fournier, zum Öffnen im Studio.",
        "intro": [
            "Diese <code>.book</code>-Dateien sind Arrangements, die von KI geschrieben wurden. Jedes Buch nennt das Werk, die Quelle und die Lizenz.",
            "Die Rechte sind offen: gemeinfrei oder Creative Commons. Verlangt die Lizenz die Weitergabe unter gleichen Bedingungen, behält das Buch diese Lizenz. Drei Liszt-Quellen stehen unter CC BY-NC-SA 4.0: keine kommerzielle Nutzung.",
            "Öffnen Sie ein Buch im Online-Studio, oder laden Sie es für den Desktop herunter. Die Orgel, die Sie hören, ist das Bündel 52 Limonaire Fournier.",
        ],
        "open_studio": "Studio im Browser öffnen",
        "cols": ("Werk", "Autor", "Lizenz", "Buch"),
        "download": "Herunterladen",
        "open": "Öffnen",
        "nc": "keine kommerzielle Nutzung",
        "public": "gemeinfrei",
        "nav_home": "Startseite",
        "nav_studio": "Studio im Browser",
        "nav_player": "Online-Player",
        "player": "lecteur.html",
        "nav_scripting": "Skriptanleitung",
        "nav_mcp": "MCP-Anleitung",
        "source": "Quelle",
        "footer": "Copyright (C) 2026 Patrice Freydiere. Die Studio-Oberfläche gibt es auf Englisch, Französisch, Niederländisch und Deutsch.",
        "lang_label": "Sprache",
        "hreflang": {
            "fr": "../exemples.html",
            "en": "../en/exemples.html",
            "de": "exemples.html",
            "nl": "../nl/exemples.html",
        },
    },
    "nl": {
        "lang": "nl",
        "title": "Voorbeeldboeken — APrint Studio NG",
        "description": "Openbare draaiorgelboeken, open rechten, door AI gearrangeerd voor de 52 Limonaire Fournier.",
        "home": "./",
        "css": "../site.css",
        "studio": "../studio/",
        "scripting": "scripting/",
        "mcp": "../mcp/README.md",
        "books": "../exemples/books/",
        "langs": [
            ("../exemples.html", "fr", "Français", False),
            ("../en/exemples.html", "en", "English", False),
            ("../de/exemples.html", "de", "Deutsch", False),
            ("./exemples.html", "nl", "Nederlands", True),
        ],
        "h1": "Voorbeeldboeken",
        "lede": "Openbare boeken voor de 52 Limonaire Fournier, te openen in de studio.",
        "intro": [
            "Deze <code>.book</code>-bestanden zijn arrangementen gemaakt door AI. Elk boek noemt het werk, de bron en de licentie.",
            "De rechten zijn open: publiek domein, of een Creative Commons-licentie. Vraagt de licentie om delen onder dezelfde voorwaarden, dan houdt het boek die licentie. Drie Liszt-bronnen zijn CC BY-NC-SA 4.0: geen commercieel gebruik.",
            "Open een boek in de online studio, of download het voor het bureaublad. Het orgel dat u hoort is de bundel 52 Limonaire Fournier.",
        ],
        "open_studio": "Open de studio in de browser",
        "cols": ("Werk", "Auteur", "Licentie", "Boek"),
        "download": "Downloaden",
        "open": "Openen",
        "nc": "geen commercieel gebruik",
        "public": "publiek domein",
        "nav_home": "Home",
        "nav_studio": "Studio in de browser",
        "nav_player": "Online speler",
        "player": "lecteur.html",
        "nav_scripting": "Scripthandleiding",
        "nav_mcp": "MCP-handleiding",
        "source": "Bron",
        "footer": "Copyright (C) 2026 Patrice Freydiere. De studio-interface is Engels, Frans, Nederlands en Duits.",
        "lang_label": "Taal",
        "hreflang": {
            "fr": "../exemples.html",
            "en": "../en/exemples.html",
            "de": "../de/exemples.html",
            "nl": "exemples.html",
        },
    },
}

ORDER = [
    "invention-bach",
    "menuet-bach",
    "ode-joie-beethoven",
    "canon-pachelbel",
    "gymnopedie-satie",
    "marche-turque-mozart",
    "prelude-chopin",
    "lettre-elise-beethoven",
    "greensleeves",
    "clair-de-lune-debussy",
    "petite-musique-mozart",
    "prelude-op23-5-rachmaninov",
    "prelude-op3-2-rachmaninov",
    "prelude-op23-4-rachmaninov",
    "fanfare-lemmens",
]


def text(md: ET.Element | None, tag: str) -> str:
    if md is None:
        return ""
    node = md.find(f"v:{tag}", NS)
    return (node.text or "").strip() if node is not None else ""


def license_of(description: str, public_label: str) -> str:
    source = description.split(". Arrangement par IA.", 1)[0]
    if source.lower().startswith("source :"):
        source = source[8:].strip()
    # Drop the file name; keep attribution and license.
    if "," in source:
        source = source.split(",", 1)[1].strip()
    if source == "domaine public":
        return public_label
    return source


def books() -> list[dict[str, str]]:
    found = []
    for path in CARTONS.glob("*.book"):
        root = ET.parse(path).getroot()
        md = root.find("v:metadata", NS)
        found.append(
            {
                "file": path.name,
                "stem": path.stem,
                "title": root.get("title") or path.stem,
                "author": text(md, "Author"),
                "description": text(md, "Description"),
            }
        )
    rank = {name: i for i, name in enumerate(ORDER)}

    def sort_key(item: dict[str, str]) -> tuple:
        if item["stem"] in rank:
            return (0, rank[item["stem"]], 0, 0, item["title"])
        match = re.fullmatch(r"etude-op(\d+)-(\d+)-chopin", item["stem"])
        if match:
            return (1, 0, int(match.group(1)), int(match.group(2)), item["title"])
        return (2, 0, 0, 0, f"{item['author']} {item['title']}")

    found.sort(key=sort_key)
    return found


def lang_nav(copy: dict) -> str:
    parts = []
    for href, code, label, current in copy["langs"]:
        if current:
            parts.append(f"      <strong>{html.escape(label)}</strong>")
        else:
            parts.append(f'      <a href="{href}" hreflang="{code}">{html.escape(label)}</a>')
    return "\n".join(parts)


def page(lang: str, items: list[dict[str, str]]) -> str:
    copy = COPY[lang]
    rows = []
    for item in items:
        license_text = license_of(item["description"], copy["public"])
        extra = ""
        if "BY-NC" in item["description"]:
            extra = f' <span class="note">({html.escape(copy["nc"])})</span>'
        href = copy["books"] + item["file"]
        play = copy["studio"] + "?book=" + item["file"]
        rows.append(
            "        <tr>"
            f"<td>{html.escape(item['title'])}</td>"
            f"<td>{html.escape(item['author'])}</td>"
            f"<td>{html.escape(license_text)}{extra}</td>"
            f'<td><a href="{html.escape(play)}">{html.escape(copy["open"])}</a> '
            f'<a href="{html.escape(href)}" download>{html.escape(copy["download"])}</a></td>'
            "</tr>"
        )
    intros = "\n".join(f"    <p>{paragraph}</p>" for paragraph in copy["intro"])
    home = copy["home"]
    return f"""<!DOCTYPE html>
<html lang="{copy["lang"]}">
<head>
  <meta charset="utf-8">
  <meta name="viewport" content="width=device-width, initial-scale=1">
  <title>{html.escape(copy["title"])}</title>
  <meta name="description" content="{html.escape(copy["description"])}">
  <link rel="stylesheet" href="{copy["css"]}">
  <link rel="alternate" hreflang="fr" href="{copy["hreflang"]["fr"]}">
  <link rel="alternate" hreflang="en" href="{copy["hreflang"]["en"]}">
  <link rel="alternate" hreflang="de" href="{copy["hreflang"]["de"]}">
  <link rel="alternate" hreflang="nl" href="{copy["hreflang"]["nl"]}">
</head>
<body>
  <main>
    <nav class="langs" aria-label="{html.escape(copy["lang_label"])}">
{lang_nav(copy)}
    </nav>
    <p><a href="{home}">{html.escape(copy["nav_home"])}</a></p>
    <h1>{html.escape(copy["h1"])}</h1>
    <p class="lede">{html.escape(copy["lede"])}</p>
{intros}
    <p><a href="{copy["studio"]}">{html.escape(copy["open_studio"])}</a></p>
    <table class="books">
      <thead>
        <tr>
          <th>{html.escape(copy["cols"][0])}</th>
          <th>{html.escape(copy["cols"][1])}</th>
          <th>{html.escape(copy["cols"][2])}</th>
          <th>{html.escape(copy["cols"][3])}</th>
        </tr>
      </thead>
      <tbody>
{chr(10).join(rows)}
      </tbody>
    </table>
    <nav class="pages">
      <a href="{home}">{html.escape(copy["nav_home"])}</a>
      <a href="{copy["studio"]}">{html.escape(copy["nav_studio"])}</a>
      <a href="{copy["player"]}">{html.escape(copy["nav_player"])}</a>
      <a href="{copy["scripting"]}">{html.escape(copy["nav_scripting"])}</a>
      <a href="{copy["mcp"]}">{html.escape(copy["nav_mcp"])}</a>
      <a href="https://github.com/barrelorgandiscovery/aprintproject-rust">{html.escape(copy["source"])}</a>
      <a href="https://github.com/barrelorgandiscovery/aprintproject-rust/blob/main/LICENSE">GPL-3.0-or-later</a>
    </nav>
    <footer>
      {html.escape(copy["footer"])}
    </footer>
  </main>
</body>
</html>
"""


def main() -> None:
    items = books()
    if not items:
        raise SystemExit(f"no books in {CARTONS}")
    destinations = {
        "fr": ROOT / "docs" / "pages" / "exemples.html",
        "en": ROOT / "docs" / "pages" / "en" / "exemples.html",
        "de": ROOT / "docs" / "pages" / "de" / "exemples.html",
        "nl": ROOT / "docs" / "pages" / "nl" / "exemples.html",
    }
    for lang, path in destinations.items():
        path.write_text(page(lang, items), encoding="utf-8")
        print(path.relative_to(ROOT), len(items))


if __name__ == "__main__":
    main()
