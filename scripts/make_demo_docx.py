#!/usr/bin/env python3
"""Write assets/demo-manuscript.docx, the demo document for mauna's screenshots.

A short, invented scientific manuscript that exercises what mauna reads:
headings in Word's built-in styles, Zotero citation fields and a Zotero
bibliography, citations typed as text (one missing from the reference list),
tracked insertions and deletions by two authors, comments with a reply and
one marked done, a footnote and an endnote, an external hyperlink, two
figures with captions, a table with a caption, a numbered display equation,
inline equations, and bulleted and numbered lists.

Everything in it is fictional: the site, the people, the data and the works
cited (their DOIs use the 10.5555 test prefix). Standard library only; the
WordprocessingML is written by hand.

    python3 scripts/make_demo_docx.py [output.docx]
"""

import json
import math
import struct
import sys
import zipfile
import zlib
from pathlib import Path
from xml.sax.saxutils import escape, quoteattr

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "assets" / "demo-manuscript.docx"

TITLE = "Wind-driven migration of the Kestrel Spit dune field, 2015–2024"

# Who edited and commented, and when.
ELIN = ("Elin Marsh", "EM")
TOBIAS = ("Tobias Rennick", "TR")
SAANVI = ("Saanvi Iyer", "SI")

W_NS = (
    'xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
    'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
    'xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math" '
    'xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" '
    'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
    'xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture" '
    'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" '
    'xmlns:w14="http://schemas.microsoft.com/office/word/2010/wordml" '
    'xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" '
    'mc:Ignorable="w14 w15"'
)
XML_DECL = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n'

# --------------------------------------------------------------------------
# Pictures: PNGs drawn pixel by pixel.
# --------------------------------------------------------------------------


def png(width, height, rgb):
    """A PNG from `rgb`, a bytearray of width*height RGB triples."""

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body))

    stride = width * 3
    raw = b"".join(b"\x00" + bytes(rgb[y * stride : (y + 1) * stride]) for y in range(height))
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(raw, 9))
        + chunk(b"IEND", b"")
    )


def lerp(c1, c2, t):
    return tuple(a + (b - a) * t for a, b in zip(c1, c2))


def ramp(stops, t):
    """Colour at `t` in 0..1 along `stops`, a list of (position, rgb)."""
    t = min(max(t, 0.0), 1.0)
    for (p0, c0), (p1, c1) in zip(stops, stops[1:]):
        if t <= p1:
            return lerp(c0, c1, (t - p0) / (p1 - p0) if p1 > p0 else 0.0)
    return stops[-1][1]


def map_figure(width=600, height=300):
    """Figure 1: a shaded elevation model of a sand spit, its lagoon and the
    mainland marsh, with the five transects drawn across the dunes."""

    def spit(x):
        u = x / width
        return 64 + 170 * u**1.4, 38 - 20 * u  # centre line, half-width

    def coast(x):
        return 46 + 9 * math.sin(x / 60) + 3 * math.sin(x / 17)

    def creek(x, y):
        """Distance to the nearest tidal creek winding through the marsh."""
        return min(
            abs(x - (110 + 140 * k + 14 * math.sin(y / 6 + k))) for k in range(4)
        )

    def elevation(x, y):
        """Land elevation 0..1, or a negative water depth."""
        if y < coast(x):
            return None  # marsh, coloured on its own
        yc, hw = spit(min(x, 560))
        d = abs(y - yc) if x <= 560 else math.hypot(x - 560, y - yc)
        if d < hw:
            core = 1 - (d / hw) ** 2
            # Transverse dune ridges, sharp crests, lower to the south-east.
            ridge = (0.5 + 0.5 * math.sin(x / 8.5 + 1.2 * math.sin(y / 19))) ** 2
            north = 1 - 0.5 * (x / width)
            return core * (0.2 + 0.8 * ridge * north)
        if y < yc:  # lagoon between spit and marsh: shallow
            return -0.12 - 0.2 * min((d - hw) / 40, 1.0)
        return -min((d - hw) / 110, 1.0)

    grid = [[elevation(x, y) for x in range(width)] for y in range(height)]
    land = [
        (0.0, (238, 224, 178)),
        (0.3, (218, 198, 130)),
        (0.55, (156, 176, 100)),
        (0.8, (84, 130, 74)),
        (1.0, (36, 84, 58)),
    ]
    water = [(0.0, (160, 216, 222)), (0.35, (72, 152, 200)), (1.0, (22, 60, 128))]
    marsh = [(0.0, (92, 120, 70)), (0.5, (128, 146, 86)), (1.0, (164, 160, 104))]

    def value(x, y):
        e = grid[min(max(y, 0), height - 1)][min(max(x, 0), width - 1)]
        return 0.0 if e is None else max(e, 0.0)

    rgb = bytearray(width * height * 3)
    for y in range(height):
        for x in range(width):
            e = grid[y][x]
            if e is None:
                if creek(x, y) < 2.2:
                    c = (120, 182, 206)
                else:
                    tex = 0.5 + 0.3 * math.sin(x / 5 + math.sin(y / 3)) * math.sin(y / 4)
                    c = ramp(marsh, tex + 0.3 * (y / coast(x) - 0.5))
            elif e >= 0:
                # Hillshade, lit from the north-west.
                slope = value(x + 1, y + 1) - value(x - 1, y - 1)
                shade = min(max(1.0 - 7.0 * slope, 0.55), 1.3)
                c = tuple(v * shade for v in ramp(land, e / 0.85))
            else:
                c = ramp(water, -e)
            i = (y * width + x) * 3
            rgb[i : i + 3] = bytes(int(min(max(v, 0), 255)) for v in c)

    def rect(x0, y0, x1, y1, colour):
        for y in range(y0, y1):
            for x in range(x0, x1):
                i = (y * width + x) * 3
                rgb[i : i + 3] = bytes(colour)

    # Transects T1-T5, white lines across the spit, normal to its axis.
    for x0 in (90, 195, 300, 405, 505):
        yc, hw = spit(x0)
        dydx = (spit(x0 + 1)[0] - spit(x0 - 1)[0]) / 2
        nx, ny = -dydx / math.hypot(1, dydx), 1 / math.hypot(1, dydx)
        for s in range(-int(hw) - 4, int(hw) + 5):
            px, py = round(x0 + s * nx), round(yc + s * ny)
            rect(px - 1, py - 1, px + 1, py + 1, (255, 255, 255))

    # Scale bar (alternating black and white) and a north arrow.
    rect(18, 268, 142, 282, (255, 255, 255))
    for k in range(4):
        rect(22 + 30 * k, 272, 22 + 30 * (k + 1), 278, (20, 20, 20) if k % 2 == 0 else (255, 255, 255))
    for y in range(14, 46):
        half = (y - 14) * 9 // 32
        rect(width - 30 - half, y, width - 29 + half, y + 1, (20, 20, 20))
    return png(width, height, rgb)


MIGRATION = [3.6, 2.9, 3.8, 4.4, 4.0, 4.6, 5.8, 3.9, 3.9]  # m/yr, 2015-16 .. 2023-24
STORM_WINTERS = {5, 6}  # 2020-21 and 2021-22


def bar_figure(width=600, height=300):
    """Figure 2: annual crest migration as bars, the mean as a dashed line."""
    rgb = bytearray(b"\xff" * (width * height * 3))

    def rect(x0, y0, x1, y1, colour):
        for y in range(max(y0, 0), min(y1, height)):
            for x in range(max(x0, 0), min(x1, width)):
                i = (y * width + x) * 3
                rgb[i : i + 3] = bytes(colour)

    left, right, top, bottom = 50, width - 20, 20, height - 40
    scale = (bottom - top) / 7.0  # 0..7 m/yr
    for v in range(1, 8):  # grid lines
        y = round(bottom - v * scale)
        rect(left, y, right, y + 1, (225, 225, 225))
        rect(left - 6, y, left, y + 1, (60, 60, 60))  # ticks
    slot = (right - left) / len(MIGRATION)
    for k, v in enumerate(MIGRATION):
        x0 = round(left + k * slot + slot * 0.18)
        x1 = round(left + (k + 1) * slot - slot * 0.18)
        y0 = round(bottom - v * scale)
        colour = (68, 1, 84) if k in STORM_WINTERS else (33, 145, 140)
        rect(x0, y0, x1, bottom, colour)
        rect(x0, y0, x1, y0 + 3, (253, 231, 37) if k in STORM_WINTERS else (94, 201, 98))
    mean = sum(MIGRATION) / len(MIGRATION)
    y = round(bottom - mean * scale)
    for x in range(left, right, 14):
        rect(x, y - 1, x + 8, y + 2, (230, 110, 30))
    rect(left, top, left + 2, bottom + 1, (40, 40, 40))  # axes
    rect(left, bottom, right, bottom + 2, (40, 40, 40))
    return png(width, height, rgb)


# --------------------------------------------------------------------------
# WordprocessingML pieces.
# --------------------------------------------------------------------------


class Ids:
    """Counters for revision and drawing ids."""

    def __init__(self):
        self.revision = 100
        self.drawing = 0

    def next_revision(self):
        self.revision += 1
        return self.revision

    def next_drawing(self):
        self.drawing += 1
        return self.drawing


IDS = Ids()


def t(text, bold=False, italic=False, size=None):
    """A run of text."""
    props = ""
    if bold:
        props += "<w:b/>"
    if italic:
        props += "<w:i/>"
    if size:
        props += f'<w:sz w:val="{size}"/><w:szCs w:val="{size}"/>'
    rpr = f"<w:rPr>{props}</w:rPr>" if props else ""
    return f'<w:r>{rpr}<w:t xml:space="preserve">{escape(text)}</w:t></w:r>'


def ins(who, date, *parts):
    """A tracked insertion of `parts` (text or runs)."""
    body = "".join(p if p.startswith("<") else t(p) for p in parts)
    return (
        f'<w:ins w:id="{IDS.next_revision()}" w:author={quoteattr(who[0])} '
        f'w:date="{date}">{body}</w:ins>'
    )


def dele(who, date, text):
    """A tracked deletion of `text`."""
    return (
        f'<w:del w:id="{IDS.next_revision()}" w:author={quoteattr(who[0])} w:date="{date}">'
        f'<w:r><w:delText xml:space="preserve">{escape(text)}</w:delText></w:r></w:del>'
    )


def p(*parts, style=None, num=None, jc=None, keep_next=False):
    """A paragraph; plain strings become runs."""
    props = ""
    if style:
        props += f'<w:pStyle w:val="{style}"/>'
    if keep_next:
        props += "<w:keepNext/>"
    if num:
        num_id, level = num
        props += f'<w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{num_id}"/></w:numPr>'
    if jc:
        props += f'<w:jc w:val="{jc}"/>'
    ppr = f"<w:pPr>{props}</w:pPr>" if props else ""
    body = "".join(part if part.startswith("<") else t(part) for part in parts)
    return f"<w:p>{ppr}{body}</w:p>"


def fld_begin():
    return '<w:r><w:fldChar w:fldCharType="begin"/></w:r>'


def fld_separate():
    return '<w:r><w:fldChar w:fldCharType="separate"/></w:r>'


def fld_end():
    return '<w:r><w:fldChar w:fldCharType="end"/></w:r>'


def instr(text, chunk=240):
    """Field instruction text, split over runs as Word stores long ones."""
    pieces = [text[i : i + chunk] for i in range(0, len(text), chunk)]
    return "".join(
        f'<w:r><w:instrText xml:space="preserve">{escape(piece)}</w:instrText></w:r>'
        for piece in pieces
    )


def comment_start(cid):
    return f'<w:commentRangeStart w:id="{cid}"/>'


def comment_end(cid):
    return (
        f'<w:commentRangeEnd w:id="{cid}"/>'
        f'<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr>'
        f'<w:commentReference w:id="{cid}"/></w:r>'
    )


def footnote_ref(nid):
    return (
        '<w:r><w:rPr><w:rStyle w:val="FootnoteReference"/></w:rPr>'
        f'<w:footnoteReference w:id="{nid}"/></w:r>'
    )


def endnote_ref(nid):
    return (
        '<w:r><w:rPr><w:rStyle w:val="EndnoteReference"/></w:rPr>'
        f'<w:endnoteReference w:id="{nid}"/></w:r>'
    )


def hyperlink(rid, text):
    return (
        f'<w:hyperlink r:id="{rid}" w:history="1">'
        f'<w:r><w:rPr><w:rStyle w:val="Hyperlink"/></w:rPr>'
        f'<w:t xml:space="preserve">{escape(text)}</w:t></w:r></w:hyperlink>'
    )


def picture(rid, name, descr, width_px, height_px):
    """An inline picture, sized at 96 dpi."""
    n = IDS.next_drawing()
    cx, cy = width_px * 9525, height_px * 9525
    return (
        "<w:r><w:drawing>"
        '<wp:inline distT="0" distB="0" distL="0" distR="0">'
        f'<wp:extent cx="{cx}" cy="{cy}"/>'
        '<wp:effectExtent l="0" t="0" r="0" b="0"/>'
        f'<wp:docPr id="{n}" name="Picture {n}" descr={quoteattr(descr)}/>'
        '<wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect="1"/></wp:cNvGraphicFramePr>'
        '<a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture">'
        "<pic:pic>"
        f'<pic:nvPicPr><pic:cNvPr id="{n}" name="{name}"/><pic:cNvPicPr/></pic:nvPicPr>'
        f'<pic:blipFill><a:blip r:embed="{rid}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>'
        '<pic:spPr><a:xfrm><a:off x="0" y="0"/>'
        f'<a:ext cx="{cx}" cy="{cy}"/></a:xfrm>'
        '<a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr>'
        "</pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"
    )


# Office Math.


def mr(text):
    return f"<m:r><m:t>{escape(text)}</m:t></m:r>"


def msup(base, sup):
    return f"<m:sSup><m:e>{base}</m:e><m:sup>{sup}</m:sup></m:sSup>"


def msubsup(base, sub, sup):
    return f"<m:sSubSup><m:e>{base}</m:e><m:sub>{sub}</m:sub><m:sup>{sup}</m:sup></m:sSubSup>"


def mfrac(num, den):
    return f"<m:f><m:num>{num}</m:num><m:den>{den}</m:den></m:f>"


def msqrt(body):
    return f'<m:rad><m:radPr><m:degHide m:val="1"/></m:radPr><m:deg/><m:e>{body}</m:e></m:rad>'


def omath(*parts):
    return "<m:oMath>" + "".join(parts) + "</m:oMath>"


# --------------------------------------------------------------------------
# Works cited.
# --------------------------------------------------------------------------

WORKS = {
    "halvorsen2018": {
        "id": 101,
        "key": "H7K2QW9D",
        "type": "article-journal",
        "title": "Landward dune migration and coastal infrastructure: a review",
        "container-title": "Coastal Dynamics Letters",
        "volume": "12",
        "page": "101-118",
        "DOI": "10.5555/cdl.2018.101",
        "author": [("Halvorsen", "Ingrid"), ("Brekke", "Sander"), ("Dahl", "Marit")],
        "year": 2018,
    },
    "achebe2020": {
        "id": 102,
        "key": "A3P8ZL2M",
        "type": "article-journal",
        "title": "Wind regime and sand supply as joint controls on coastal dune migration",
        "container-title": "Journal of Dune Studies",
        "volume": "45",
        "page": "2210-2224",
        "DOI": "10.5555/jds.2020.2210",
        "author": [("Achebe", "Nneka"), ("Lund", "Karin")],
        "year": 2020,
    },
    "petrov2021": {
        "id": 103,
        "key": "P9V4TX6R",
        "type": "article-journal",
        "title": "Vegetation cover and the slowing of migrating dunes",
        "container-title": "Shoreline Science",
        "volume": "48",
        "page": "e2021SS0931",
        "DOI": "10.5555/ss.2021.0931",
        "author": [("Petrov", "Dmitri"), ("Haugen", "Lise"), ("Nkosi", "Thandi")],
        "year": 2021,
    },
    "ferreira2017": {
        "id": 104,
        "key": "F2J7NB5C",
        "type": "article-journal",
        "title": "Calibrating Bagnold-type flux relations for coastal winds",
        "container-title": "Annals of Aeolian Processes",
        "volume": "26",
        "page": "41-52",
        "DOI": "10.5555/aap.2017.041",
        "author": [("Ferreira", "Rui"), ("Wójcik", "Anna")],
        "year": 2017,
    },
    "nakamura2022": {
        "id": 105,
        "key": "N6D3GH8Y",
        "type": "article-journal",
        "title": "Structure-from-motion surveys of mobile dunes: accuracy and repeatability",
        "container-title": "Survey and Mapping Review",
        "volume": "401",
        "page": "108-121",
        "DOI": "10.5555/smr.2022.108",
        "author": [("Nakamura", "Hiro"), ("Silva", "Paula"), ("Grant", "Ewan")],
        "year": 2022,
    },
    "okonjo2023": {
        "id": 106,
        "key": "K5R1WE4S",
        "type": "article-journal",
        "title": "Vegetation recovery and sand trapping on restored foredunes",
        "container-title": "Restoration Coastlines",
        "volume": "39",
        "page": "512-526",
        "DOI": "10.5555/rc.2023.512",
        "author": [("Okonjo", "Adaeze")],
        "year": 2023,
    },
}

# Works whose citations were typed as text, listed by hand.
TYPED_WORKS = [
    "Moreau, C., Ito, K., 2019. Seventy years of dune advance at Kestrel Spit from archival "
    "aerial photographs. Journal of Coastal Archives 7, 33–51. "
    "https://doi.org/10.5555/jca.2019.033",
]


def item_data(key):
    w = WORKS[key]
    return {
        "id": w["id"],
        "type": w["type"],
        "title": w["title"],
        "container-title": w["container-title"],
        "volume": w["volume"],
        "page": w["page"],
        "DOI": w["DOI"],
        "author": [{"family": f, "given": g} for f, g in w["author"]],
        "issued": {"date-parts": [[w["year"]]]},
    }


def short_cite(key):
    w = WORKS[key]
    names = [f for f, _ in w["author"]]
    if len(names) == 1:
        who = names[0]
    elif len(names) == 2:
        who = f"{names[0]} and {names[1]}"
    else:
        who = f"{names[0]} et al."
    return f"{who}, {w['year']}"


def reference(key):
    """The work as the bibliography lists it (Elsevier Harvard)."""
    w = WORKS[key]
    names = ", ".join(f"{f}, {g[0]}." for f, g in w["author"])
    pages = w["page"].replace("-", "–")
    return (
        f"{names}, {w['year']}. {w['title']}. {w['container-title']} {w['volume']}, "
        f"{pages}. https://doi.org/{w['DOI']}"
    )


CITATION_COUNTER = [0]


def zotero(*keys):
    """A Zotero citation field citing `keys`, showing "(Author, year; …)"."""
    CITATION_COUNTER[0] += 1
    shown = "(" + "; ".join(short_cite(k) for k in keys) + ")"
    payload = {
        "citationID": f"demo{CITATION_COUNTER[0]:02d}",
        "properties": {"formattedCitation": shown, "plainCitation": shown, "noteIndex": 0},
        "citationItems": [
            {
                "id": WORKS[k]["id"],
                "uris": [f"http://zotero.org/users/local/demoLib/items/{WORKS[k]['key']}"],
                "itemData": item_data(k),
            }
            for k in keys
        ],
        "schema": "https://github.com/citation-style-language/schema/raw/master/csl-citation.json",
    }
    code = " ADDIN ZOTERO_ITEM CSL_CITATION " + json.dumps(payload, ensure_ascii=False) + " "
    return fld_begin() + instr(code) + fld_separate() + t(shown) + fld_end()


# --------------------------------------------------------------------------
# The manuscript.
# --------------------------------------------------------------------------

NOV18 = "2026-11-18T09:14:00Z"
NOV19 = "2026-11-19T16:02:00Z"
NOV20 = "2026-11-20T11:37:00Z"
NOV21 = "2026-11-21T08:45:00Z"

# Comments: id, author, date, paraId, parent paraId, done, text.
COMMENTS = [
    (0, TOBIAS, NOV19, "1C0A0001", None, False,
     "Can we give the uncertainty of the mean rate here as well?"),
    (1, ELIN, NOV20, "1C0A0002", "1C0A0001", False,
     "Added ± 0.4 m yr⁻¹ from the repeat surveys; it matches Table 1."),
    (2, SAANVI, NOV19, "1C0A0003", None, False,
     "Castellanos (2015) is not in the reference list. Add it, or cut the citation?"),
    (3, SAANVI, NOV21, "1C0A0004", None, True,
     "Switched the bars to a colour-blind-safe palette."),
]

FIG_W, FIG_H = 600, 300


def body():
    out = []
    add = out.append

    # Front matter. The abstract has a run-in label, as in Copernicus journals.
    add(p(t(TITLE, bold=True, size=36), style="Title"))
    add(p("Elin Marsh¹, Tobias Rennick², Saanvi Iyer¹", style="Authors"))
    add(p("¹ School of Coastal Science, Northbay University · "
          "² Harbour Survey Institute, Port Calder", style="Affiliation"))
    add(p(
        t("Abstract. ", bold=True),
        "Coastal dune fields migrate inland when onshore winds exceed the threshold for sand "
        "transport, but the rates are rarely measured for more than a few years at a time. We "
        "combine ten annual drone surveys of the Kestrel Spit dune field with a nearby wind "
        "record to measure crest migration between 2015 and 2024. Crests moved inland at "
        "4.1 ± 0.4 m yr⁻¹ on average, more than twice as fast on the bare northern transects "
        "as on the vegetated southern ones. Year-to-year changes follow the potential sand flux "
        "computed from the wind record (",
        omath(msup(mr("r"), mr("2")), mr("=0.78")),
        "). The results suggest that vegetation cover, not wind strength, sets the long-term "
        "pace of dune advance at the site.",
    ))
    add(p(t("Keywords:", italic=True),
          " coastal dunes; aeolian sand transport; drone photogrammetry; vegetation"))

    # 1 Introduction.
    add(p("1. Introduction", style="Heading1"))
    add(p(
        "Coastal dunes store the sand that beaches draw on during storms, and their landward "
        "migration can bury roads, wetlands and buildings ", zotero("halvorsen2018"),
        ". Migration rates depend on the wind regime, on the supply of dry sand from the beach "
        "and on how much of the dune surface is held by vegetation ",
        zotero("achebe2020", "petrov2021"),
        ". Most measurements come from aerial photographs taken years or decades apart, which "
        "give reliable long-term averages but hide the variability between years.",
    ))
    add(p(
        "Kestrel Spit", footnote_ref(1),
        " is a 6 km sand spit whose dune field has advanced over a coastal marsh since at least "
        "the 1950s. Moreau and Ito (2019) traced the dune front on archival photographs and "
        "found a mean advance of 3–5 m yr⁻¹, ",
        dele(ELIN, NOV18, "similar to"), ins(ELIN, NOV18, "consistent with"),
        " rates reported for other exposed spits ",
        comment_start(2), "(Castellanos, 2015)", comment_end(2),
        ". Their record ends in 2012, before a marsh restoration scheme changed the vegetation "
        "on the southern half of the spit.",
    ))
    add(p("Here we use ten annual drone surveys to ask three questions:", keep_next=True))
    for q in [
        "How fast did dune crests migrate between 2015 and 2024, and how much did the rate "
        "vary from year to year?",
        "Does the potential sand flux from the local wind record explain that variation?",
        "Did the restored vegetation slow the southern dunes relative to the bare northern ones?",
    ]:
        add(p(q, style="ListParagraph", num=(2, 0)))

    # 2 Methods.
    add(p("2. Methods", style="Heading1"))
    add(p("2.1 Surveys and processing", style="Heading2"))
    add(p(
        "Each March from 2015 to 2024 we flew a fixed-wing drone along the same flight plan and "
        "processed the photographs into digital elevation models with structure-from-motion "
        "software ", zotero("nakamura2022"), ". The surveys used:", keep_next=True,
    ))
    for item in [
        "a fixed-wing drone with a 24-megapixel camera, flown at 120 m above the beach;",
        "18 ground control points surveyed with RTK GNSS to ±2 cm;",
        "hourly wind speed and direction from the Port Calder harbour station, 4 km inland.",
    ]:
        add(p(item, style="ListParagraph", num=(1, 0)))
    add(p(
        "We picked the crest of each dune along every transect and measured its shift between "
        "consecutive surveys. Repeat flights in 2019 and 2023 give a crest-position uncertainty "
        "of ±0.4 m, which sets the uncertainty of the annual rates.",
    ))

    add(p("2.2 Potential sand flux", style="Heading2"))
    # The display equation sits in the paragraph that introduces it, as pandoc
    # writes it, and carries its number inside the math.
    add(p(
        "We estimated the potential sand flux q from the hourly winds with a Bagnold-type "
        "relation ", zotero("ferreira2017"), ":",
        "<m:oMathPara>"
        + omath(
            mr("q="), mr("C"),
            msqrt(mfrac(mr("d"), mr("D"))),
            mfrac(mr("ρ"), mr("g")),
            msubsup(mr("u"), mr("*"), mr("3")),
            mr("\u2003\u2003(1)"),
        )
        + "</m:oMathPara>",
    ))
    add(p(
        "where u* is the shear velocity derived from the wind speed, d is the median grain size "
        "(0.31 mm at the site), D = 0.25 mm is a reference grain size, ρ is the air density "
        "and g is the gravitational acceleration. We used C = 1.8 and summed q over the hours "
        "in which the shear velocity exceeded the threshold for transport.",
    ))

    add(p("2.3 Study area and transects", style="Heading2"))
    add(p(
        "The spit lies on a mesotidal coast exposed to westerly winds. Its northern half is "
        "bare sand with dunes up to 9 m high; the southern half was planted with marram grass "
        "in 2013 and is now about 60 % vegetated. We divided the dune field into ",
        dele(ELIN, NOV18, "six"), ins(ELIN, NOV18, "five"),
        " shore-normal transects, T1 in the north to T5 in the south (Fig. 1), each crossing "
        "the full width of the dune field.",
    ))
    add(p(picture("rIdImage1", "figure1.png",
                  "Shaded elevation model of Kestrel Spit", FIG_W, FIG_H),
          jc="center", keep_next=True))
    add(p(
        "Figure 1. Shaded elevation model of Kestrel Spit from the March 2024 survey. Colours "
        "show elevation above mean sea level, from submerged sand (blue) to dune crests (dark "
        "green). White lines mark transects T1 (north-west) to T5; the salt marsh is at the top.",
        style="Caption",
    ))

    # 3 Results.
    add(p("3. Results", style="Heading1"))
    add(p("3.1 Migration rates", style="Heading2"))
    add(p(
        "Crests on all five transects moved inland ", dele(TOBIAS, NOV19, "steadily"),
        ins(TOBIAS, NOV19, "in every year of the record"),
        " (Table 1). The mean rate was ",
        comment_start(0), comment_start(1),
        "4.1", ins(ELIN, NOV20, " ± 0.4"), " m yr⁻¹",
        comment_end(0), comment_end(1),
        ", with the bare northern transects T1 and T2 moving ",
        dele(TOBIAS, NOV19, "almost "), ins(TOBIAS, NOV19, "more than "),
        "twice as fast as the vegetated T4 and T5. Volume change was small on every transect, "
        "which shows that the dunes migrated rather than grew.",
    ))
    add(p(
        "Table 1. Dune crest migration along the five transects, March 2015 to March 2024. "
        "Rates are means of the nine annual intervals; ± is the repeat-survey uncertainty.",
        style="Caption", keep_next=True,
    ))
    add(table(
        ["Transect", "Vegetation (%)", "Crest height (m)", "Migration (m yr⁻¹)",
         "Volume change (m³ m⁻¹)"],
        [
            ["T1", "4", "8.7", "6.2 ± 0.4", "+1.9"],
            ["T2", "9", "7.9", "5.6 ± 0.4", "+0.8"],
            ["T3", "31", "6.4", "4.0 ± 0.4", "−0.6"],
            ["T4", "58", "5.1", "2.6 ± 0.4", "−1.2"],
            ["T5", "66", "4.8", "2.1 ± 0.4", "−0.4"],
            ["Mean", "34", "6.6", "4.1 ± 0.4", "+0.1"],
        ],
    ))

    add(p("3.2 Year-to-year variation", style="Heading2"))
    add(p(
        "Migration varied from 2.9 m yr⁻¹ in 2016–17 to 5.8 m yr⁻¹ in 2021–22 (Fig. 2). The "
        "annual potential sand flux explains 78 % of this variance (r² = 0.78, n = 9), and the "
        "two winters with the most storm days ", ins(TOBIAS, NOV19, "also "),
        "show the fastest migration.",
    ))
    add(p(picture("rIdImage2", "figure2.png",
                  "Bar chart of annual crest migration", FIG_W, FIG_H),
          jc="center", keep_next=True))
    add(p(
        comment_start(3), "Figure 2 Mean annual crest migration", comment_end(3),
        " across the five transects for each survey interval, 2015–16 to 2023–24. The dark "
        "bars mark the two winters with more than ten storm days; the dashed line is the mean "
        "of 4.1 m yr⁻¹.",
        style="Caption",
    ))

    # 4 Discussion.
    add(p("4. Discussion", style="Heading1"))
    add(p(
        "The northern and southern halves of the spit share the same wind and sand supply, so "
        "the difference in their migration rates points to vegetation as the main control. The "
        "planted marram grass traps sand on the windward slopes and lowers the flux that "
        "reaches the crests, as reported for other restored dune fields ",
        zotero("petrov2021", "okonjo2023"), ".",
    ))
    add(p(
        "Our mean rate of 4.1 m yr⁻¹ falls within the 3–5 m yr⁻¹ found from archival "
        "photographs (Moreau and Ito, 2019), which suggests that the dune field has advanced at "
        "a similar pace ", dele(ELIN, NOV20, "since the 1950s"),
        ins(ELIN, NOV20, "for at least seventy years"),
        ". The annual surveys add what the photographs could not resolve: rates in single years "
        "range from 70 % to 140 % of the mean, following the winter storms.", endnote_ref(1),
    ))
    add(p(
        "Two limitations apply. The wind station is 4 km inland and may underestimate the winds "
        "on the spit, and the transects sample only about a fifth of the dune field. Neither "
        "affects the contrast between the bare and vegetated halves, which is the main result.",
    ))

    add(p("Data availability", style="Heading1"))
    add(p(
        "The elevation models, crest positions and wind record are available at ",
        hyperlink("rIdLink1", "https://doi.org/10.5555/kestrel.dunes.2025"),
        " (synthetic data made for this demonstration document).",
    ))

    # References: a Zotero bibliography field, with the typed work listed too.
    add(p("References", style="Heading1"))
    entries = sorted(
        [reference(k) for k in WORKS] + TYPED_WORKS, key=lambda e: e.lower()
    )
    bib_code = (' ADDIN ZOTERO_BIBL {"uncited":[],"omitted":[],"custom":[]} '
                "CSL_BIBLIOGRAPHY ")
    for n, entry in enumerate(entries):
        parts = []
        if n == 0:
            parts += [fld_begin(), instr(bib_code), fld_separate()]
        parts.append(t(entry))
        if n == len(entries) - 1:
            parts.append(fld_end())
        add(p(*parts, style="Bibliography"))

    sect = (
        "<w:sectPr>"
        '<w:pgSz w:w="11906" w:h="16838"/>'
        '<w:pgMar w:top="1440" w:right="1304" w:bottom="1440" w:left="1304" '
        'w:header="709" w:footer="709" w:gutter="0"/>'
        "</w:sectPr>"
    )
    return f"{XML_DECL}<w:document {W_NS}><w:body>{''.join(out)}{sect}</w:body></w:document>"


def table(header, rows):
    widths = [1500, 1700, 1800, 2100, 2200]
    border = '<w:{0} w:val="single" w:sz="8" w:space="0" w:color="000000"/>'

    def cell(text, width, bold=False, right=False):
        jc = '<w:jc w:val="right"/>' if right else ""
        return (
            f'<w:tc><w:tcPr><w:tcW w:w="{width}" w:type="dxa"/></w:tcPr>'
            f'<w:p><w:pPr><w:pStyle w:val="TableText"/>{jc}</w:pPr>{t(text, bold=bold)}</w:p></w:tc>'
        )

    head = "".join(cell(h, w, bold=True) for h, w in zip(header, widths))
    out = [
        "<w:tbl><w:tblPr>"
        '<w:tblStyle w:val="TableGrid"/><w:tblW w:w="9300" w:type="dxa"/><w:jc w:val="center"/>'
        "<w:tblBorders>" + border.format("top") + border.format("bottom") + "</w:tblBorders>"
        '<w:tblLook w:val="04A0" w:firstRow="1" w:lastRow="0" w:firstColumn="1" '
        'w:lastColumn="0" w:noHBand="0" w:noVBand="1"/>'
        "</w:tblPr><w:tblGrid>"
        + "".join(f'<w:gridCol w:w="{w}"/>' for w in widths)
        + "</w:tblGrid>",
        '<w:tr><w:trPr><w:tblHeader/></w:trPr>' + head + "</w:tr>",
    ]
    for row in rows:
        out.append(
            "<w:tr>"
            + "".join(cell(v, w, bold=row[0] == "Mean", right=i > 0)
                      for i, (v, w) in enumerate(zip(row, widths)))
            + "</w:tr>"
        )
    out.append("</w:tbl>")
    return "".join(out)


# --------------------------------------------------------------------------
# The other parts.
# --------------------------------------------------------------------------


def comments_xml():
    out = []
    for cid, who, date, para_id, _parent, _done, text in COMMENTS:
        out.append(
            f'<w:comment w:id="{cid}" w:author={quoteattr(who[0])} w:date="{date}" '
            f'w:initials="{who[1]}">'
            f'<w:p w14:paraId="{para_id}" w14:textId="77777777">'
            '<w:pPr><w:pStyle w:val="CommentText"/></w:pPr>'
            '<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:annotationRef/></w:r>'
            f"{t(text)}</w:p></w:comment>"
        )
    return f"{XML_DECL}<w:comments {W_NS}>{''.join(out)}</w:comments>"


def comments_extended_xml():
    out = []
    for _cid, _who, _date, para_id, parent, done, _text in COMMENTS:
        parent_attr = f' w15:paraIdParent="{parent}"' if parent else ""
        out.append(
            f'<w15:commentEx w15:paraId="{para_id}"{parent_attr} w15:done="{int(done)}"/>'
        )
    return (
        f"{XML_DECL}<w15:commentsEx "
        'xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" '
        'xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml" mc:Ignorable="w15">'
        f"{''.join(out)}</w15:commentsEx>"
    )


def notes_xml(kind, notes):
    """footnotes.xml or endnotes.xml: the two separators, then `notes`."""
    tag = kind  # "footnote" or "endnote"
    ref_style = "FootnoteReference" if kind == "footnote" else "EndnoteReference"
    text_style = "FootnoteText" if kind == "footnote" else "EndnoteText"
    out = [
        f'<w:{tag} w:type="separator" w:id="-1"><w:p><w:pPr><w:spacing w:after="0" '
        'w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:separator/></w:r></w:p></w:' + tag + ">",
        f'<w:{tag} w:type="continuationSeparator" w:id="0"><w:p><w:pPr><w:spacing w:after="0" '
        'w:line="240" w:lineRule="auto"/></w:pPr><w:r><w:continuationSeparator/></w:r></w:p></w:'
        + tag + ">",
    ]
    for nid, text in notes:
        out.append(
            f'<w:{tag} w:id="{nid}"><w:p><w:pPr><w:pStyle w:val="{text_style}"/></w:pPr>'
            f'<w:r><w:rPr><w:rStyle w:val="{ref_style}"/></w:rPr><w:{tag}Ref/></w:r>'
            f"{t(' ' + text)}</w:p></w:{tag}>"
        )
    return f"{XML_DECL}<w:{tag}s {W_NS}>{''.join(out)}</w:{tag}s>"


def styles_xml():
    def para_style(sid, name, ppr="", rpr="", based="Normal", nxt="Normal", extra=""):
        based_on = f'<w:basedOn w:val="{based}"/>' if based else ""
        return (
            f'<w:style w:type="paragraph" w:styleId="{sid}"><w:name w:val="{name}"/>'
            f'{based_on}<w:next w:val="{nxt}"/>{extra}<w:qFormat/>'
            f"<w:pPr>{ppr}</w:pPr><w:rPr>{rpr}</w:rPr></w:style>"
        )

    def char_style(sid, name, rpr):
        return (
            f'<w:style w:type="character" w:styleId="{sid}"><w:name w:val="{name}"/>'
            f'<w:basedOn w:val="DefaultParagraphFont"/><w:uiPriority w:val="99"/>'
            f"<w:rPr>{rpr}</w:rPr></w:style>"
        )

    styles = [
        '<w:docDefaults><w:rPrDefault><w:rPr>'
        '<w:rFonts w:ascii="Cambria" w:hAnsi="Cambria" w:eastAsia="Cambria" w:cs="Times New Roman"/>'
        '<w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="en-GB"/>'
        "</w:rPr></w:rPrDefault><w:pPrDefault><w:pPr>"
        '<w:spacing w:after="120" w:line="300" w:lineRule="auto"/>'
        "</w:pPr></w:pPrDefault></w:docDefaults>",
        '<w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/>'
        '<w:qFormat/><w:pPr><w:jc w:val="both"/></w:pPr></w:style>',
        '<w:style w:type="character" w:default="1" w:styleId="DefaultParagraphFont">'
        '<w:name w:val="Default Paragraph Font"/><w:uiPriority w:val="1"/><w:semiHidden/></w:style>',
        '<w:style w:type="table" w:default="1" w:styleId="TableNormal"><w:name w:val="Normal Table"/>'
        '<w:semiHidden/><w:tblPr><w:tblInd w:w="0" w:type="dxa"/><w:tblCellMar>'
        '<w:top w:w="0" w:type="dxa"/><w:left w:w="108" w:type="dxa"/>'
        '<w:bottom w:w="0" w:type="dxa"/><w:right w:w="108" w:type="dxa"/>'
        "</w:tblCellMar></w:tblPr></w:style>",
        '<w:style w:type="numbering" w:default="1" w:styleId="NoList"><w:name w:val="No List"/>'
        "<w:semiHidden/></w:style>",
        para_style("Title", "Title", '<w:jc w:val="left"/><w:spacing w:after="240"/>',
                   '<w:b/><w:sz w:val="36"/><w:szCs w:val="36"/>'),
        para_style("Authors", "Authors", '<w:jc w:val="left"/><w:spacing w:after="60"/>'),
        para_style("Affiliation", "Affiliation", '<w:jc w:val="left"/><w:spacing w:after="240"/>',
                   '<w:i/><w:sz w:val="20"/><w:szCs w:val="20"/>'),
        para_style("Heading1", "heading 1",
                   '<w:keepNext/><w:spacing w:before="360" w:after="120"/><w:jc w:val="left"/>'
                   '<w:outlineLvl w:val="0"/>',
                   '<w:b/><w:sz w:val="28"/><w:szCs w:val="28"/>'),
        para_style("Heading2", "heading 2",
                   '<w:keepNext/><w:spacing w:before="240" w:after="80"/><w:jc w:val="left"/>'
                   '<w:outlineLvl w:val="1"/>',
                   '<w:b/><w:i/><w:sz w:val="24"/><w:szCs w:val="24"/>'),
        para_style("Caption", "caption", '<w:spacing w:before="60" w:after="240"/>',
                   '<w:sz w:val="20"/><w:szCs w:val="20"/>'),
        para_style("ListParagraph", "List Paragraph", '<w:ind w:left="720"/><w:contextualSpacing/>'),
        para_style("Bibliography", "Bibliography",
                   '<w:ind w:left="720" w:hanging="720"/><w:jc w:val="left"/>'),
        para_style("TableText", "Table Text", '<w:spacing w:before="40" w:after="40" w:line="240" '
                   'w:lineRule="auto"/><w:jc w:val="left"/>', '<w:sz w:val="20"/><w:szCs w:val="20"/>'),
        para_style("CommentText", "annotation text", "", '<w:sz w:val="20"/><w:szCs w:val="20"/>'),
        para_style("FootnoteText", "footnote text", '<w:spacing w:after="0"/>',
                   '<w:sz w:val="20"/><w:szCs w:val="20"/>'),
        para_style("EndnoteText", "endnote text", '<w:spacing w:after="0"/>',
                   '<w:sz w:val="20"/><w:szCs w:val="20"/>'),
        char_style("Hyperlink", "Hyperlink", '<w:color w:val="0563C1"/><w:u w:val="single"/>'),
        char_style("CommentReference", "annotation reference", '<w:sz w:val="16"/><w:szCs w:val="16"/>'),
        char_style("FootnoteReference", "footnote reference", '<w:vertAlign w:val="superscript"/>'),
        char_style("EndnoteReference", "endnote reference", '<w:vertAlign w:val="superscript"/>'),
        '<w:style w:type="table" w:styleId="TableGrid"><w:name w:val="Table Grid"/>'
        '<w:basedOn w:val="TableNormal"/><w:tblPr></w:tblPr></w:style>',
    ]
    return f"{XML_DECL}<w:styles {W_NS}>{''.join(styles)}</w:styles>"


def numbering_xml():
    def level(fmt, text, font=None):
        rpr = f'<w:rPr><w:rFonts w:ascii="{font}" w:hAnsi="{font}" w:hint="default"/></w:rPr>' if font else ""
        return (
            '<w:lvl w:ilvl="0"><w:start w:val="1"/>'
            f'<w:numFmt w:val="{fmt}"/><w:lvlText w:val="{text}"/><w:lvlJc w:val="left"/>'
            f'<w:pPr><w:ind w:left="720" w:hanging="360"/></w:pPr>{rpr}</w:lvl>'
        )

    return (
        f"{XML_DECL}<w:numbering {W_NS}>"
        '<w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/>'
        + level("bullet", "•", "Symbol")
        + "</w:abstractNum>"
        '<w:abstractNum w:abstractNumId="1"><w:multiLevelType w:val="hybridMultilevel"/>'
        + level("decimal", "%1.")
        + "</w:abstractNum>"
        '<w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num>'
        '<w:num w:numId="2"><w:abstractNumId w:val="1"/></w:num>'
        "</w:numbering>"
    )


def settings_xml():
    return (
        f"{XML_DECL}<w:settings {W_NS}>"
        '<w:trackRevisions/>'
        '<w:defaultTabStop w:val="720"/>'
        '<w:characterSpacingControl w:val="doNotCompress"/>'
        '<w:footnotePr><w:footnote w:id="-1"/><w:footnote w:id="0"/></w:footnotePr>'
        '<w:endnotePr><w:endnote w:id="-1"/><w:endnote w:id="0"/></w:endnotePr>'
        '<m:mathPr><m:mathFont m:val="Cambria Math"/><m:dispDef/></m:mathPr>'
        '<w:compat><w:compatSetting w:name="compatibilityMode" '
        'w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat>'
        "</w:settings>"
    )


REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def document_rels():
    rels = [
        ("rIdStyles", f"{REL}/styles", "styles.xml"),
        ("rIdNumbering", f"{REL}/numbering", "numbering.xml"),
        ("rIdSettings", f"{REL}/settings", "settings.xml"),
        ("rIdComments", f"{REL}/comments", "comments.xml"),
        ("rIdCommentsEx", "http://schemas.microsoft.com/office/2011/relationships/commentsExtended",
         "commentsExtended.xml"),
        ("rIdFootnotes", f"{REL}/footnotes", "footnotes.xml"),
        ("rIdEndnotes", f"{REL}/endnotes", "endnotes.xml"),
        ("rIdImage1", f"{REL}/image", "media/figure1.png"),
        ("rIdImage2", f"{REL}/image", "media/figure2.png"),
    ]
    out = [f'<Relationship Id="{i}" Type="{ty}" Target="{target}"/>' for i, ty, target in rels]
    out.append(
        f'<Relationship Id="rIdLink1" Type="{REL}/hyperlink" '
        'Target="https://doi.org/10.5555/kestrel.dunes.2025" TargetMode="External"/>'
    )
    return (
        f"{XML_DECL}<Relationships "
        'xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f"{''.join(out)}</Relationships>"
    )


def package_rels():
    return (
        f"{XML_DECL}<Relationships "
        'xmlns="http://schemas.openxmlformats.org/package/2006/relationships">'
        f'<Relationship Id="rId1" Type="{REL}/officeDocument" Target="word/document.xml"/>'
        '<Relationship Id="rId2" '
        'Type="http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties" '
        'Target="docProps/core.xml"/>'
        f'<Relationship Id="rId3" Type="{REL}/extended-properties" Target="docProps/app.xml"/>'
        "</Relationships>"
    )


def content_types():
    wml = "application/vnd.openxmlformats-officedocument.wordprocessingml"
    overrides = [
        ("/word/document.xml", f"{wml}.document.main+xml"),
        ("/word/styles.xml", f"{wml}.styles+xml"),
        ("/word/numbering.xml", f"{wml}.numbering+xml"),
        ("/word/settings.xml", f"{wml}.settings+xml"),
        ("/word/comments.xml", f"{wml}.comments+xml"),
        ("/word/commentsExtended.xml", f"{wml}.commentsExtended+xml"),
        ("/word/footnotes.xml", f"{wml}.footnotes+xml"),
        ("/word/endnotes.xml", f"{wml}.endnotes+xml"),
        ("/docProps/core.xml", "application/vnd.openxmlformats-package.core-properties+xml"),
        ("/docProps/app.xml", "application/vnd.openxmlformats-officedocument.extended-properties+xml"),
    ]
    return (
        f"{XML_DECL}<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">"
        '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
        '<Default Extension="xml" ContentType="application/xml"/>'
        '<Default Extension="png" ContentType="image/png"/>'
        + "".join(f'<Override PartName="{n}" ContentType="{c}"/>' for n, c in overrides)
        + "</Types>"
    )


def core_xml():
    return (
        f"{XML_DECL}<cp:coreProperties "
        'xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" '
        'xmlns:dcmitype="http://purl.org/dc/dcmitype/" '
        'xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">'
        f"<dc:title>{escape(TITLE)}</dc:title>"
        "<dc:subject>Demonstration manuscript for mauna (fictional content)</dc:subject>"
        "<dc:creator>Elin Marsh</dc:creator>"
        "<cp:lastModifiedBy>Saanvi Iyer</cp:lastModifiedBy>"
        '<dcterms:created xsi:type="dcterms:W3CDTF">2026-11-12T10:00:00Z</dcterms:created>'
        '<dcterms:modified xsi:type="dcterms:W3CDTF">2026-11-21T08:45:00Z</dcterms:modified>'
        "</cp:coreProperties>"
    )


def app_xml():
    return (
        f"{XML_DECL}<Properties "
        'xmlns="http://schemas.openxmlformats.org/officeDocument/2006/extended-properties">'
        "<Application>make_demo_docx.py</Application></Properties>"
    )


def build(out_path):
    parts = {
        "[Content_Types].xml": content_types(),
        "_rels/.rels": package_rels(),
        "docProps/core.xml": core_xml(),
        "docProps/app.xml": app_xml(),
        "word/document.xml": body(),
        "word/_rels/document.xml.rels": document_rels(),
        "word/styles.xml": styles_xml(),
        "word/numbering.xml": numbering_xml(),
        "word/settings.xml": settings_xml(),
        "word/comments.xml": comments_xml(),
        "word/commentsExtended.xml": comments_extended_xml(),
        "word/footnotes.xml": notes_xml("footnote", [
            (1, "Kestrel Spit, its dune field and every number in this manuscript are fictional; "
                "the document was made to demonstrate mauna."),
        ]),
        "word/endnotes.xml": notes_xml("endnote", [
            (1, "Flight logs and processing reports for each survey are archived with the data set."),
        ]),
    }
    out_path.parent.mkdir(parents=True, exist_ok=True)
    # Fixed timestamps keep the file identical from run to run.
    stamp = (2026, 11, 21, 8, 45, 0)
    with zipfile.ZipFile(out_path, "w", zipfile.ZIP_DEFLATED) as z:
        for name, text in parts.items():
            z.writestr(zipfile.ZipInfo(name, stamp), text.encode("utf-8"), zipfile.ZIP_DEFLATED)
        for name, data in [("word/media/figure1.png", map_figure(FIG_W, FIG_H)),
                           ("word/media/figure2.png", bar_figure(FIG_W, FIG_H))]:
            z.writestr(zipfile.ZipInfo(name, stamp), data, zipfile.ZIP_STORED)
    return out_path


if __name__ == "__main__":
    target = Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT_OUT
    print(build(target))
