#!/usr/bin/env python3
"""Turns the official Ciqual 2025 table into the vegetarian food bundle the app loads (data/ciqual-*.json).

Source: Anses. 2025. Table de composition nutritionnelle des aliments Ciqual. DOI 10.57745/RDMHWY.
Licence Ouverte / Etalab 2.0. The files are fetched into data/raw by the "Fetch Ciqual" GitHub Action.

    python3 tools/ciqual.py            # reads data/raw/*.xlsx, writes data/ciqual-*.json and the reports
    python3 -m unittest tools/test_ciqual.py

Needs openpyxl (pip install openpyxl).

What it writes, in data/:
- ciqual-index.json: per food its code, French and English names, group codes, and kcal, protein, carbs, fat and
  fibre per 100 g. Small, loaded at start for search.
- ciqual-nutrients.json: every component per food, by column. Loaded only by the nutrient views.
- ciqual-groups.json: the category tree (group, subgroup, sub-subgroup), with the number of foods under each.
- ciqual-components.json: each component's short key, Ciqual label and unit.
- ciqual-excluded.tsv: the foods left out (meat, fish, baby food) and the rule that matched, for review.
Hand fixes to the vegetarian filter go in data/ciqual-veg-overrides.tsv (code, keep or drop, note).

A value is a number, null (unknown: "-" or empty in Ciqual), "t" (traces) or "<x" (less than x).
"""

import argparse
import json
import re
import sys
import unicodedata
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CITATION = "Anses. 2025. Table de composition nutritionnelle des aliments Ciqual. DOI 10.57745/RDMHWY"
LICENCE = "Licence Ouverte / Etalab 2.0"
NOTE = "Filtered (vegetarian: no meat, fish or seafood; no baby food) and reformatted for Energy Balance."
# The per-100 g values the index carries, in this order after the names and group codes.
INDEX_KEYS = ["kcal", "protein", "carbs", "fat", "fibre"]


# ---------------------------------------------------------------------------------------------------------------
# Text


def norm(s):
    """Lowercase, without accents, œ → oe, single spaces: for matching names and labels."""
    s = str(s or "").replace("œ", "oe").replace("Œ", "oe").replace("æ", "ae").replace("’", "'")
    s = unicodedata.normalize("NFKD", s.lower())
    s = "".join(c for c in s if not unicodedata.combining(c))
    return re.sub(r"\s+", " ", s).strip()


def clean(s):
    """A name as shown: trimmed, single spaces."""
    return re.sub(r"\s+", " ", str(s or "")).strip()


# ---------------------------------------------------------------------------------------------------------------
# Values


def parse_value(v):
    """A Ciqual cell: a float, None (unknown), "t" (traces) or "<x" (less than x)."""
    if v is None:
        return None
    if isinstance(v, bool):
        raise ValueError(f"not a value: {v!r}")
    if isinstance(v, (int, float)):
        return float(v)
    s = str(v).replace("\u00a0", " ").strip()
    if s in ("", "-", "–"):
        return None
    if norm(s) in ("traces", "trace"):
        return "t"
    if s.startswith("<"):
        return "<" + fmt(num(s[1:]))
    return num(s)


def num(s):
    s = str(s).replace("\u00a0", "").replace(" ", "").replace(",", ".")
    try:
        return float(s)
    except ValueError:
        raise ValueError(f"not a number: {s!r}") from None


def fmt(x):
    """A float as short as it can be written: 12.0 → "12", 0.30000000000000004 → "0.3"."""
    t = f"{x:.6g}"
    return t if "e" not in t else repr(x)


def jsonable(v):
    """A parsed value for the JSON files: whole numbers as integers, others with 6 significant digits."""
    if isinstance(v, float):
        t = fmt(v)
        return int(t) if re.fullmatch(r"-?\d+", t) else float(t)
    return v


def amount(v):
    """A parsed value as a number for totals: traces and "less than" count as 0, unknown stays None."""
    if v is None:
        return None
    if isinstance(v, str):
        return 0.0
    return v


# ---------------------------------------------------------------------------------------------------------------
# Components

# "(kcal/100 g)", or "(kcal 100g)" in the 2025 table, whose titles have line breaks for the slashes ("100mg" once, a typo).
UNIT = re.compile(r"\(\s*([^()]*?)\s*(?:/|\s)\s*100\s*m?g\s*\)\s*$", re.I)

# (pattern on the label without its unit, key). The first match wins; energy is keyed by its unit below.
COMPONENTS = [
    (r"^(eau|water)$", "water"),
    (r"^(proteines?|protein)s?\b.*jones", "protein"),
    (r"^(proteines?|protein)s?\b.*6[.,]25", "protein_625"),
    (r"^(proteines?|proteins?)$", "protein"),
    (r"^(glucides|carbohydrates?)$", "carbs"),
    (r"^(lipides|fat|total fat)$", "fat"),
    (r"^(sucres|sugars?|sucres totaux|total sugars)$", "sugars"),
    (r"^fructose$", "fructose"),
    (r"^galactose$", "galactose"),
    (r"^glucose$", "glucose"),
    (r"^lactose$", "lactose"),
    (r"^maltose$", "maltose"),
    (r"^(saccharose|sucrose)$", "sucrose"),
    (r"^(amidon|starch)$", "starch"),
    (r"^(fibres alimentaires|dietary fibres?|fibres?|fibers?)$", "fibre"),
    (r"^polyols", "polyols"),
    (r"^(cendres|ash)$", "ash"),
    (r"^(alcool|alcohol)$", "alcohol"),
    (r"^(acides organiques|organic acids)$", "organic_acids"),
    (r"^(ag|fa) satur", "sat_fat"),
    (r"^(ag|fa) mono", "mufa"),
    (r"^(ag|fa) poly", "pufa"),
    (r"^cholesterol", "cholesterol"),
    (r"^(sel|salt)\b", "salt"),
    (r"^calcium", "calcium"),
    (r"^(chlorure|chloride)", "chloride"),
    (r"^(cuivre|copper)", "copper"),
    (r"^(fer|iron)\b", "iron"),
    (r"^(iode|iodine)", "iodine"),
    (r"^magnesium", "magnesium"),
    (r"^manganese", "manganese"),
    (r"^(phosphore|phosphorus)", "phosphorus"),
    (r"^potassium", "potassium"),
    (r"^selenium", "selenium"),
    (r"^sodium", "sodium"),
    (r"^zinc", "zinc"),
    (r"^retinol$", "retinol"),
    (r"^(beta[- ]?carotene)", "beta_carotene"),
    (r"^alpha[- ]?tocopherol", "alpha_tocopherol"),
    (r"^(vitamine|vitamin) d2\b", "vit_d2"),
    (r"^(vitamine|vitamin) d3\b", "vit_d3"),
    (r"^(vitamine|vitamin) b9\b.*\b(dfe|equivalents?)\b", "vit_b9_dfe"),
    (r"^(folates? intrinseques?|intrinsic folates?)", "folate_intrinsic"),
    (r"^(acide folique|folic acid)", "folic_acid"),
    (r"^(vitamine|vitamin) a\b|equivalents? retinol|activite vitaminique a", "vit_a"),
    (r"^(vitamine|vitamin) d\b", "vit_d"),
    (r"^(vitamine|vitamin) e\b", "vit_e"),
    (r"^(vitamine|vitamin) k1\b", "vit_k1"),
    (r"^(vitamine|vitamin) k2\b", "vit_k2"),
    (r"^(vitamine|vitamin) c\b", "vit_c"),
    (r"^(vitamine|vitamin) b12\b", "vit_b12"),
    (r"^(vitamine|vitamin) b1\b", "vit_b1"),
    (r"^(vitamine|vitamin) b2\b", "vit_b2"),
    (r"^(vitamine|vitamin) b3\b", "vit_b3"),
    (r"^(vitamine|vitamin) b5\b", "vit_b5"),
    (r"^(vitamine|vitamin) b6\b", "vit_b6"),
    (r"^(vitamine|vitamin) b9\b", "vit_b9"),
]


def split_label(header):
    """A component header → (label without unit, unit), or None when the column is not a component."""
    h = clean(header)
    m = UNIT.search(h)
    if not m:
        return None
    unit = m.group(1).replace("μ", "µ")
    if unit.lower() in ("ug", "mcg"):
        unit = "µg"
    return h[: m.start()].strip().rstrip(","), unit


def slug(s):
    s = re.sub(r"[^a-z0-9]+", "_", norm(s)).strip("_")
    return s[:40].rstrip("_") or "x"


def component_key(label, unit):
    """The short, stable key of a component (see COMPONENTS), or None when it is not a known one."""
    b = norm(label)
    if b.startswith(("energie", "energy")):
        u = unit.lower()
        if u not in ("kcal", "kj"):
            return None
        return ("kcal" if u == "kcal" else "kj") + ("_jones" if "jones" in b else "")
    m = re.match(r"^(?:ag|fa) (\d+):(\d+)", b)
    if m:
        k = f"fa_{m.group(1)}_{m.group(2)}"
        if "n-3" in b:
            k += "_n3"
        elif "n-6" in b:
            k += "_n6"
        elif "n-9" in b:
            k += "_n9"
        return k
    for pat, key in COMPONENTS:
        if re.search(pat, b):
            return key
    return None


def same_title(label):
    """A component title reduced to its letters and digits, to match a column with its entry in the INFOODS sheet."""
    return re.sub(r"[^a-z0-9]", "", norm(label))


def match_infoods(headers, infoods):
    """For each component column, in order, its entry in the INFOODS sheet (same title and unit), or None. The sheet
    does not list the components in the order of the columns."""
    by_title = {}
    for x in infoods:
        lu = split_label(x[2])
        if lu:
            by_title.setdefault((same_title(lu[0]), lu[1].lower()), x)
    return [by_title.get((same_title(lu[0]), lu[1].lower())) for lu in (split_label(h) for h in headers) if lu]


def component_keys(headers, labels=None):
    """[(column, key, label, unit)] for the component columns, and the labels that got a made-up key. `labels` are
    cleaner titles for the same columns, in column order (None where there is none)."""
    cols = [(i, split_label(h)) for i, h in enumerate(headers)]
    cols = [(i, lu) for i, lu in cols if lu]
    if labels and len(labels) == len(cols):
        cols = [(i, split_label(x) if x and split_label(x) else lu) for (i, lu), x in zip(cols, labels)]
    out, used, unknown = [], set(), []
    for i, (label, unit) in cols:
        key = component_key(label, unit)
        if key is None or key in used:
            unknown.append(label)
            key = slug(label)
            base, n = key, 2
            while key in used:
                key, n = f"{base}_{n}", n + 1
        used.add(key)
        out.append((i, key, label, unit))
    return out, unknown


# ---------------------------------------------------------------------------------------------------------------
# Vegetarian filter

# Whole words on names without accents: French words on the French name, English words on the English one (so that
# "bar" the fish does not catch "chocolate bar"). Plurals are matched by an optional s, x or es. Words that also name
# vegetarian foods are left out on purpose: langue (de chat), caviar (d'aubergine), confit (d'oignon), tartare (sauce),
# parmentier (potage), cervelle (de canut), blanquette (de Limoux), bavette (pasta), kidney (beans), game, and in
# English tongue (cat tongue biscuits) and caviar (eggplant caviar: the French name catches real caviar).
MEAT_FR = """
boeuf veau porc porcelet agneau mouton chevreau poulet poule poularde coq chapon dinde dindonneau canard caneton oie
lapin lievre cheval gibier chevreuil sanglier cerf biche faisan perdrix pintade caille pigeon autruche kangourou
bison volaille viande jambon jambonneau lardon lard bacon saucisse saucisson chipolata chorizo merguez salami
mortadelle coppa pancetta cervelas knack andouille andouillette boudin rillettes rillons foie abats rognon tripe
tripoux gesier escalope cotelette entrecote tournedos faux-filet rumsteck gigot magret aiguillette pilon manchon
cordon-bleu carpaccio steak hachis boulette nugget kebab gyros burger hamburger cheeseburger hot-dog paupiette
galantine gelatine saindoux suif potee baeckeoffe tartiflette carbonara bolognaise chili-con-carne lorraine
croque-monsieur croque-madame flammekueche couscous-royal choucroute-garnie pot-au-feu cassoulet moussaka
""".split()
MEAT_EN = """
beef veal pork lamb mutton chicken hen turkey duck goose rabbit hare venison horse poultry meat ham bacon sausage
salami pepperoni liver offal tripe lard tallow gelatin gelatine meatball meatloaf hot-dog hamburger
cheeseburger burger nugget steak bolognese carbonara
""".split()
FISH_FR = """
poisson saumon thon cabillaud colin lieu merlu merlan sardine maquereau anchois hareng truite sole dorade daurade
bar loup lotte fletan eglefin haddock tilapia panga perche brochet carpe raie rouget espadon turbot limande plie
morue brandade tarama surimi crevette gambas langoustine homard langouste crabe tourteau moule huitre saint-jacques
petoncle bulot bigorneau palourde praire calamar calmar encornet seiche poulpe pieuvre escargot grenouille oursin
lump fruits-de-mer bouillabaisse sushi sashimi maki nicoise anguille esturgeon flet mulet sprat sandre
""".split()
FISH_EN = """
fish salmon tuna cod hake whiting sardine mackerel anchovy anchovies herring trout seabass sea-bream monkfish halibut
pollock shrimp prawn lobster crab mussel oyster scallop clam squid octopus cuttlefish snail frog roe seafood
shellfish crustacean mollusc eel
""".split()
# Names that say the food is a plant-based version: kept even with a meat word ("steak végétal", "thon végétal").
VEGGIE = re.compile(r"\b(vegetal\w*|vegetaux|vegetarien\w*|vegan\w*|vegetalien\w*|substitut\w*|alternatives?|"
                    r"vegetarian|plant-based|meat-free|meatless|imitation|sans viande)\b")
# Plant proteins: they make a "saucisse de soja" or "steak de tofu" vegetarian, but not "nuggets de poulet (contenant du
# soja)". So they keep a food only when the meat word is a form (steak, saucisse), not an animal.
PLANT = re.compile(r"\b(soja|soy|soya|tofu|seitan|tempeh|ble|wheat|lentilles?|lentils?|pois[ -]chiches?|chick[ -]?peas?|feves?|"
                   r"broad beans?|falafels?|legumineuses?|pulses?)\b")
ANIMALS = set("""
boeuf veau porc porcelet agneau mouton chevreau poulet poule poularde coq chapon dinde dindonneau canard caneton oie
lapin lievre cheval gibier chevreuil sanglier cerf biche faisan perdrix pintade caille pigeon autruche kangourou
bison volaille jambon jambonneau lardon lard bacon foie abats rognon tripe tripoux gesier magret
beef veal pork lamb mutton chicken hen turkey duck goose rabbit hare venison horse poultry ham bacon liver offal tripe
""".split()) | set(FISH_FR) | set(FISH_EN)
# Names with a meat or fish word that are not meat or fish (checked on names without accents).
NOT_MEAT = re.compile(r"\bgroseilles? a maquereau|\boyster mushrooms?|\btomates?\b.*\bcoeur de boeuf|\bboulettes? d'avesnes?"
                      r"|\blait de poule\b|\beggnog\b|\bpains? pour (burger|hot[ -]dog)|\bburger buns?\b|\bbuns?\b.*\bburger"
                      r"|\bsauce (burger|kebab)\b|\b(burger|kebab) sauce\b|\bfromage pour tartiflette")
# "(ne convient pas aux véganes ou végétaliens)": vegetarian, not vegan; not a plant-based marker.
NOT_VEGAN = re.compile(r"\(?\s*(ne )?convient (pas )?aux veganes? ou vegetaliens?\s*\)?")
# Groups and subgroups left out whole, and the ones kept in the meat-egg-fish group.
DROP_GROUP = re.compile(r"\b(aliments infantiles|baby foods?|infant)\b")
MEAT_GROUP = re.compile(r"\b(viandes|meat)\b.*\b(poissons|fish)\b|\b(poissons|fish)\b.*\b(viandes|meat)\b")
KEEP_SUBGROUP = re.compile(r"\b(oeufs?|eggs?|substituts?|substitutes?|vegetal\w*|vegetaux)\b")
EGG_SUBGROUP = re.compile(r"\b(oeufs?|eggs?)\b")


def words_re(words):
    alts = sorted({re.escape(w).replace("\\-", "[ -]") for w in words}, key=len, reverse=True)
    return re.compile(r"(?<![a-z])(" + "|".join(alts) + r")(?:s|x|es)?(?![a-z'])")


MEAT_FR_RE, MEAT_EN_RE = words_re(MEAT_FR), words_re(MEAT_EN)
FISH_FR_RE, FISH_EN_RE = words_re(FISH_FR), words_re(FISH_EN)
# Accents matter here: pâté is meat, pâte is dough.
PATE_RE = re.compile(r"(?<![a-zà-ÿ])pâtés?(?![a-zà-ÿ])")
# Dishes named after a meat or fish ingredient without naming it.
DISH_RE = re.compile(r"\bpizza (reine|royale|calzone|4 saisons|quatre saisons)\b|\btarte flambee\b|\bsalade (cesar|caesar)\b"
                     r"|\bc(a)?esar salad\b|\bclub sandwich\b|\bpaella\b|\bworcestershire\b|\bnuoc[ -]mam\b|\bpissaladiere\b"
                     r"|\bfond brun\b|\bgravy\b")
# On the French name only, where the vegetable comes after ("terrine de légumes", "caviar d'aubergine").
DISH_FR_RE = re.compile(r"\bterrine\b(?!.*\blegume)|\bcaviar\b(?! d'aubergine| de legume| d'olive| de tomate| de courgette| de poivron)")


def veg_rule(group, subgroup, subsubgroup, name_fr, name_en=""):
    """Why a food is left out of a vegetarian bundle (the rule that matched), or None to keep it. Group names may
    hold the French and English names together ("œufs | eggs")."""
    g, sg, ssg = norm(group), norm(subgroup), norm(subsubgroup)
    if DROP_GROUP.search(g) or DROP_GROUP.search(sg):
        return "group: baby food"
    fr, en = NOT_VEGAN.sub(" ", norm(name_fr)), NOT_VEGAN.sub(" ", norm(name_en))
    if MEAT_GROUP.search(g):
        # Of the meat, egg and fish group, only the eggs and the plant-based alternatives (a subgroup, or a
        # sub-subgroup such as "alternatives végétales aux charcuteries").
        plant = KEEP_SUBGROUP.search(ssg) or (KEEP_SUBGROUP.search(sg) and not re.search(r"\b(charcut|viande|poisson|meat|fish)", sg))
        if not (EGG_SUBGROUP.search(sg) or plant):
            return f"subgroup: {clean(subsubgroup) or clean(subgroup) or clean(group)}"
        # An egg named after its bird (œuf de caille, de cane) is an egg.
        if EGG_SUBGROUP.search(sg) and re.match(r"(oeufs?|jaune|blanc)\b", fr):
            return None
    if VEGGIE.search(fr) or VEGGIE.search(en) or NOT_MEAT.search(fr) or NOT_MEAT.search(en):
        return None
    if PATE_RE.search(str(name_fr or "").lower()):
        return "meat: pâté"
    plant = PLANT.search(fr) or PLANT.search(en)
    for kind, rx, name in (("meat", MEAT_FR_RE, fr), ("fish", FISH_FR_RE, fr), ("meat", MEAT_EN_RE, en), ("fish", FISH_EN_RE, en)):
        for m in rx.finditer(name):
            if plant and m.group(1).replace(" ", "-") not in ANIMALS and m.group(1) not in ANIMALS:
                continue
            return f"{kind}: {m.group(1)}"
    m = DISH_RE.search(fr) or DISH_RE.search(en) or DISH_FR_RE.search(fr)
    if m:
        return f"dish: {m.group(0)}"
    return None


def read_overrides(path):
    """{code: (True to keep | False to drop, note)} from the hand-kept overrides file."""
    out = {}
    if not path.exists():
        return out
    for n, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        parts = line.split("\t")
        if len(parts) < 2 or parts[1].strip() not in ("keep", "drop"):
            raise ValueError(f"{path.name}:{n}: expected code<TAB>keep|drop<TAB>note")
        out[int(parts[0])] = (parts[1].strip() == "keep", parts[2].strip() if len(parts) > 2 else "")
    return out


# ---------------------------------------------------------------------------------------------------------------
# Reading the tables

META = {
    "alim_grp_code": "grp",
    "alim_ssgrp_code": "ssgrp",
    "alim_ssssgrp_code": "ssssgrp",
    "alim_grp_nom_fr": "grp_fr",
    "alim_ssgrp_nom_fr": "ssgrp_fr",
    "alim_ssssgrp_nom_fr": "ssssgrp_fr",
    "alim_grp_nom_eng": "grp_en",
    "alim_ssgrp_nom_eng": "ssgrp_en",
    "alim_ssssgrp_nom_eng": "ssssgrp_en",
    "alim_grp_nom_en": "grp_en",
    "alim_ssgrp_nom_en": "ssgrp_en",
    "alim_ssssgrp_nom_en": "ssssgrp_en",
    "alim_code": "code",
    "alim_nom_fr": "name_fr",
    "alim_nom_eng": "name_en",
    "alim_nom_en": "name_en",
}


def read_table(path):
    """The rows of a Ciqual sheet: (headers, [dict of the META fields plus "cells": the raw row])."""
    from openpyxl import load_workbook

    wb = load_workbook(path, read_only=True, data_only=True)
    try:
        for ws in wb.worksheets:
            rows = ws.iter_rows(values_only=True)
            headers = None
            for row in rows:
                if any(norm(c) == "alim_code" for c in row if c is not None):
                    headers = [clean(c) for c in row]
                    break
            if headers is None:
                continue
            cols = {META[norm(h)]: i for i, h in enumerate(headers) if norm(h) in META}
            out = []
            for row in rows:
                if not row or row[cols["code"]] in (None, ""):
                    continue
                r = {k: row[i] if i < len(row) else None for k, i in cols.items()}
                r["code"] = int(num(r["code"]))
                r["cells"] = row
                out.append(r)
            return headers, out
    finally:
        wb.close()
    raise ValueError(f"{path.name}: no sheet with an alim_code column")


def read_infoods(path):
    """The 2025 table's component sheet: [(INFOODS tag, Ciqual const code, English title)], or [] without one."""
    from openpyxl import load_workbook

    wb = load_workbook(path, read_only=True, data_only=True)
    try:
        for ws in wb.worksheets:
            rows = ws.iter_rows(values_only=True)
            head = [norm(c) for c in next(rows, ())]
            if "origcpcd" in head and any(h.startswith("const_nom") for h in head):
                ic, it = head.index("origcpcd"), next(i for i, h in enumerate(head) if h.startswith("const_nom"))
                tag = head.index("infdstag") if "infdstag" in head else None
                return [(r[tag] if tag is not None else "", int(num(r[ic])), clean(r[it])) for r in rows if r and r[ic] is not None]
    finally:
        wb.close()
    return []


def read_xml(path):
    """The records of a Ciqual XML file (alim, alim_grp, const): [{lowercased tag: trimmed text}]."""
    import xml.etree.ElementTree as ET

    root = ET.parse(path).getroot()
    return [{c.tag.lower(): clean(c.text) for c in rec} for rec in root]


def xml_file(raw, stem):
    """data/raw/<stem>_<date>.xml, the newest, or None."""
    found = sorted(p for p in raw.glob(f"{stem}_*.xml") if re.fullmatch(rf"{stem}_[\d_]+\.xml", p.name))
    return found[-1] if found else None


def group_code(v, width):
    """Ciqual group codes as fixed-width strings ("01", "0101", "010101"); "" for none."""
    if v is None or str(v).strip() in ("", "-"):
        return ""
    s = str(v).strip()
    if re.fullmatch(r"\d+(\.0)?", s):
        s = str(int(float(s))).zfill(width)
    return "" if set(s) == {"0"} else s


def version_of(path):
    m = re.search(r"(20\d\d)[_ .-](\d\d)[_ .-](\d\d)", path.name)
    return f"{m.group(1)}-{m.group(2)}-{m.group(3)}" if m else ""


def find_tables(raw):
    """(French table, English table or None) among the xlsx files in `raw`, told apart by their name columns."""
    fr = en = None
    for p in sorted(raw.glob("*.xlsx")):
        try:
            headers, _ = read_header(p)
        except ValueError:
            continue
        hs = {norm(h) for h in headers}
        if "alim_nom_fr" in hs and fr is None:
            fr = p
        elif hs & {"alim_nom_eng", "alim_nom_en"} and en is None:
            en = p
    if fr is None and en is None:
        raise SystemExit(f"no Ciqual table (an xlsx with alim_code and alim_nom_fr or alim_nom_eng) in {raw}")
    return fr, en


def read_header(path):
    from openpyxl import load_workbook

    wb = load_workbook(path, read_only=True, data_only=True)
    try:
        for ws in wb.worksheets:
            for row in ws.iter_rows(values_only=True, max_row=20):
                if any(norm(c) == "alim_code" for c in row if c is not None):
                    return [clean(c) for c in row], ws.title
    finally:
        wb.close()
    raise ValueError(f"{path.name}: no alim_code header")


# ---------------------------------------------------------------------------------------------------------------
# Building the bundle


def build(raw, out, overrides_path=None, log=print):
    """Reads the tables in `raw` and writes the bundle to `out`. The values come from the French table, or else the
    English one (all Recherche Data Gouv has, or Zenodo has, in 2025). French and English names come from the
    tables, or from Ciqual's XML files (alim, alim_grp, const) when a table is missing."""
    fr_path, en_path = find_tables(raw)
    main_path = fr_path or en_path
    version = version_of(main_path)
    headers, rows = read_table(main_path)
    infoods = match_infoods(headers, read_infoods(main_path))
    comps, unknown = component_keys(headers, [x[2] if x else None for x in infoods])
    other = {}
    if fr_path and en_path:
        other = {r["code"]: r for r in read_table(en_path)[1]}
    # Names from the XML files, when there.
    alim = {int(num(a["alim_code"])): a for a in read_xml(p)} if (p := xml_file(raw, "alim")) else {}
    grp_names = {}
    if p := xml_file(raw, "alim_grp"):
        for g in read_xml(p):
            for lvl in ("grp", "ssgrp", "ssssgrp"):
                code = g.get(f"alim_{lvl}_code", "")
                if code:
                    grp_names[(lvl, code)] = (g.get(f"alim_{lvl}_nom_fr", ""), g.get(f"alim_{lvl}_nom_eng", ""))
    const_fr = {int(num(c["const_code"])): c.get("const_nom_fr", "") for c in read_xml(p)} if (p := xml_file(raw, "const")) else {}
    # Component titles: French from the const file through the INFOODS codes, English from the English table.
    comp_fr, comp_en = {}, {}
    for (_, key, label, _), info in zip(comps, infoods):
        lab_fr = const_fr.get(info[1], "") if info else ""
        comp_fr[key] = (split_label(lab_fr) or (lab_fr, ""))[0] if lab_fr else (label if fr_path else "")
        comp_en[key] = label if not fr_path else ""
    if fr_path and en_path:
        en_heads, _ = read_table(en_path)
        for (_, key, _, _), lu in zip(comps, [split_label(h) for h in en_heads if split_label(h)]):
            comp_en[key] = lu[0]
    overrides = read_overrides(overrides_path or out / "ciqual-veg-overrides.tsv")

    def names_of(r):
        """(French name, English name, {level: (French group name, English group name)}) of a row."""
        a, o = alim.get(r["code"], {}), other.get(r["code"], {})
        fr = clean(r.get("name_fr") or a.get("alim_nom_fr"))
        en = clean(r.get("name_en") or o.get("name_en") or a.get("alim_nom_eng"))
        groups = {}
        for lvl, width in (("grp", 2), ("ssgrp", 4), ("ssssgrp", 6)):
            code = group_code(r.get(lvl), width)
            x_fr, x_en = grp_names.get((lvl, code), ("", "")) if code else ("", "")
            g_fr = clean(r.get(f"{lvl}_fr") or x_fr)
            g_en = clean(r.get(f"{lvl}_en") or o.get(f"{lvl}_en") or x_en)
            groups[lvl] = ("" if g_fr == "-" else g_fr, "" if g_en == "-" else g_en)
        return fr, en, groups

    kept, excluded = [], []
    for r in rows:
        name_fr, name_en, gnames = names_of(r)
        both = {lvl: " | ".join(x for x in gnames[lvl] if x) for lvl in gnames}
        rule = veg_rule(both["grp"], both["ssgrp"], both["ssssgrp"], name_fr, name_en)
        if r["code"] in overrides:
            keep, note = overrides[r["code"]]
            rule = None if keep else f"override: {note or 'drop'}"
        food = {
            "code": r["code"],
            "fr": name_fr or name_en,
            "en": name_en,
            "grp": group_code(r.get("grp"), 2),
            "ssgrp": group_code(r.get("ssgrp"), 4),
            "ssssgrp": group_code(r.get("ssssgrp"), 6),
            "names": gnames,
        }
        if rule:
            excluded.append((food, rule))
            continue
        vals = {}
        for i, key, label, _ in comps:
            cell = r["cells"][i] if i < len(r["cells"]) else None
            try:
                vals[key] = parse_value(cell)
            except ValueError as err:
                raise SystemExit(f"{main_path.name}, food {r['code']}, {label}: {err}")
        if vals.get("protein") is None and "protein_625" in vals:
            vals["protein"] = vals["protein_625"]
        food["vals"] = vals
        kept.append(food)
    kept.sort(key=lambda f: f["code"])

    out.mkdir(parents=True, exist_ok=True)
    meta = {"version": version, "source": CITATION, "licence": LICENCE, "note": NOTE}
    keys = [k for _, k, _, _ in comps]

    index = dict(meta)
    index["fields"] = ["code", "fr", "en", "grp", "ssgrp", "ssssgrp"] + INDEX_KEYS
    index["foods"] = [
        [f["code"], f["fr"], f["en"], f["grp"], f["ssgrp"], f["ssssgrp"]]
        + [jsonable(amount(f["vals"].get(k))) for k in INDEX_KEYS]
        for f in kept
    ]
    write_json(out / "ciqual-index.json", index)

    nutrients = dict(meta)
    nutrients["codes"] = [f["code"] for f in kept]
    nutrients["keys"] = keys
    nutrients["values"] = [[jsonable(f["vals"].get(k)) for f in kept] for k in keys]
    write_json(out / "ciqual-nutrients.json", nutrients)

    components = dict(meta)
    components["components"] = [
        {"key": k, "fr": comp_fr.get(k, ""), "en": comp_en.get(k, ""), "unit": unit} for _, k, _, unit in comps
    ]
    write_json(out / "ciqual-components.json", components, indent=1)

    groups = dict(meta)
    groups["groups"] = group_tree(kept)
    write_json(out / "ciqual-groups.json", groups, indent=1)

    with open(out / "ciqual-excluded.tsv", "w", encoding="utf-8", newline="\n") as fh:
        fh.write("code\tname\tgroup\tsubgroup\trule\n")
        for f, rule in sorted(excluded, key=lambda x: (x[1], x[0]["code"])):
            g, sg = (f["names"][lvl][0] or f["names"][lvl][1] for lvl in ("grp", "ssgrp"))
            fh.write(f"{f['code']}\t{f['fr']}\t{g}\t{sg}\t{rule}\n")

    rules = {}
    for _, rule in excluded:
        k = rule.split(":", 1)[0]
        rules[k] = rules.get(k, 0) + 1
    log(f"Ciqual {version}: {len(rows)} foods read from {main_path.name}" + (f" and {en_path.name}" if fr_path and en_path else "")
        + (f", names from {len(alim)} XML records" if alim else ""))
    log(f"  kept {len(kept)}, left out {len(excluded)} ({', '.join(f'{k} {n}' for k, n in sorted(rules.items()))})")
    log(f"  {len(keys)} components" + (f"; without a known key: {unknown}" if unknown else ""))
    return {"read": len(rows), "kept": len(kept), "excluded": len(excluded), "components": len(keys), "unknown": unknown}


def group_tree(foods):
    """[{code, fr, en, n, sub: [...]}] over the kept foods: group → subgroup → sub-subgroup, in code order."""
    root = {}
    for f in foods:
        node = root
        for lvl in ("grp", "ssgrp", "ssssgrp"):
            code = f[lvl]
            if not code:
                break
            fr, en = f["names"][lvl]
            if not (fr or en):
                break
            g = node.setdefault(code, {"code": code, "fr": fr or en, "en": en, "n": 0, "sub": {}})
            g["n"] += 1
            node = g["sub"]

    def listed(d):
        return [dict(g, sub=listed(g["sub"])) for _, g in sorted(d.items())]

    return listed(root)


def write_json(path, obj, indent=None):
    text = json.dumps(obj, ensure_ascii=False, indent=indent, separators=(",", ":") if indent is None else None)
    path.write_text(text + "\n", encoding="utf-8")


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--raw", type=Path, default=ROOT / "data" / "raw", help="folder with the Ciqual xlsx files")
    ap.add_argument("--out", type=Path, default=ROOT / "data", help="folder for the bundle")
    a = ap.parse_args(argv)
    build(a.raw, a.out)


if __name__ == "__main__":
    sys.exit(main())
