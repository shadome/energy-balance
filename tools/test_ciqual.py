"""Tests for tools/ciqual.py: python3 -m unittest tools/test_ciqual.py (needs openpyxl)."""

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import ciqual as c  # noqa: E402

FR_HEAD = ["alim_grp_code", "alim_ssgrp_code", "alim_ssssgrp_code", "alim_grp_nom_fr", "alim_ssgrp_nom_fr",
           "alim_ssssgrp_nom_fr", "alim_code", "alim_nom_fr", "alim_nom_sci",
           "Energie, Règlement UE N° 1169/2011 (kJ/100 g)", "Energie, Règlement UE N° 1169/2011 (kcal/100 g)",
           "Eau (g/100 g)", "Protéines, N x facteur de Jones (g/100 g)", "Protéines, N x 6.25 (g/100 g)",
           "Glucides (g/100 g)", "Lipides (g/100 g)", "Sucres (g/100 g)", "Fibres alimentaires (g/100 g)",
           "AG saturés (g/100 g)", "AG 18:3 c9,c12,c15 (n-3), alpha-linolénique (g/100 g)",
           "Sel chlorure de sodium (g/100 g)", "Fer (mg/100 g)", "Iode (µg/100 g)", "Vitamine C (mg/100 g)",
           "Vitamine B1 ou Thiamine (mg/100 g)", "Vitamine B12 (µg/100 g)", "Nouveau composant (mg/100 g)"]
EN_HEAD = [h.replace("_fr", "_eng") for h in FR_HEAD[:9]] + [
    "Energy, Regulation EU No 1169/2011 (kJ/100g)", "Energy, Regulation EU No 1169/2011 (kcal/100g)", "Water (g/100g)",
    "Protein, N x Jones' factor (g/100g)", "Protein, crude, N x 6.25 (g/100g)", "Carbohydrate (g/100g)",
    "Fat (g/100g)", "Sugars (g/100g)", "Fibres (g/100g)", "FA saturated (g/100g)", "FA 18:3 n-3 (g/100g)",
    "Salt (g/100g)", "Iron (mg/100g)", "Iodine (µg/100g)", "Vitamin C (mg/100g)", "Vitamin B1 or Thiamin (mg/100g)",
    "Vitamin B12 (µg/100g)", "New component (mg/100g)"]
VALS = ["1500", "357", "10,2", "12", "12,5", "60,1", "4", "traces", "7,5", "0,8", "< 0,05", "0,02", "2,1", "-", "1",
        "0,3", "0", "-"]
# (group codes, group names, code, French name, English name)
FOODS = [
    ((1, 101, 0), ("céréales et produits céréaliers", "pains et assimilés", "-"), 7110, "Pain, baguette, courante", "Bread, French bread"),
    ((4, 401, 0), ("viandes, œufs, poissons et assimilés", "viandes cuites", "-"), 6100, "Boeuf, steak, grillé", "Beef, steak, grilled"),
    ((4, 410, 0), ("viandes, œufs, poissons et assimilés", "œufs", "-"), 22000, "Oeuf de caille, cru", "Quail egg, raw"),
    ((4, 411, 0), ("viandes, œufs, poissons et assimilés", "substituts de produits carnés", "-"), 25601, "Steak de soja", "Soy steak"),
    ((2, 201, 20101), ("entrées et plats composés", "plats composés", "plats de légumes"), 25500, "Lasagnes à la bolognaise", "Lasagna bolognese"),
    ((2, 201, 20101), ("entrées et plats composés", "plats composés", "plats de légumes"), 25501, "Lasagnes aux légumes", "Vegetable lasagna"),
    ((3, 301, 0), ("produits sucrés", "biscuits", "-"), 24000, "Langue de chat", "Cat tongue biscuit"),
    ((9, 901, 0), ("aliments infantiles", "petits pots", "-"), 13000, "Petit pot carottes", "Baby food, carrots"),
]


def write_table(path, head, foods, en=False):
    from openpyxl import Workbook

    wb = Workbook()
    ws = wb.active
    ws.append(["Table Ciqual 2025"])  # a title above the header, as in some releases
    ws.append(head)
    for (g, sg, ssg), names, code, fr, eng in foods:
        names = [f"{n} (en)" if en and n != "-" else n for n in names]
        ws.append([f"{g:02d}", f"{sg:04d}", f"{ssg:06d}", *names, code, eng if en else fr, "-", *VALS])
    wb.save(path)


class Values(unittest.TestCase):
    def test_parse(self):
        self.assertEqual(c.parse_value("12,3"), 12.3)
        self.assertEqual(c.parse_value(" 1 500,5 "), 1500.5)
        self.assertEqual(c.parse_value(7), 7.0)
        self.assertIsNone(c.parse_value("-"))
        self.assertIsNone(c.parse_value(""))
        self.assertIsNone(c.parse_value(None))
        self.assertEqual(c.parse_value("traces"), "t")
        self.assertEqual(c.parse_value("Traces"), "t")
        self.assertEqual(c.parse_value("< 0,5"), "<0.5")
        self.assertEqual(c.parse_value("<0,05"), "<0.05")
        with self.assertRaises(ValueError):
            c.parse_value("n.d.")

    def test_json_and_totals(self):
        self.assertEqual(c.jsonable(12.0), 12)
        self.assertEqual(c.jsonable(0.1 + 0.2), 0.3)
        self.assertEqual(c.jsonable("t"), "t")
        self.assertEqual(c.amount("t"), 0.0)
        self.assertEqual(c.amount("<0.5"), 0.0)
        self.assertIsNone(c.amount(None))


class Components(unittest.TestCase):
    def test_keys(self):
        comps, unknown = c.component_keys(FR_HEAD)
        keys = [k for _, k, _, _ in comps]
        self.assertEqual(keys[:8], ["kj", "kcal", "water", "protein", "protein_625", "carbs", "fat", "sugars"])
        for k in ("fibre", "sat_fat", "fa_18_3_n3", "salt", "iron", "iodine", "vit_c", "vit_b1", "vit_b12"):
            self.assertIn(k, keys)
        self.assertEqual(unknown, ["Nouveau composant"])
        self.assertEqual(keys[-1], "nouveau_composant")
        self.assertEqual(dict((k, u) for _, k, _, u in comps)["iodine"], "µg")
        en, unknown_en = c.component_keys(EN_HEAD)
        self.assertEqual([k for _, k, _, _ in en][:-1], keys[:-1], "English headers give the same keys")

    def test_vitamins_and_energy(self):
        self.assertEqual(c.component_key("Vitamine B12", "µg"), "vit_b12")
        self.assertEqual(c.component_key("Vitamine B1 ou Thiamine", "mg"), "vit_b1")
        self.assertEqual(c.component_key("Energie, N x facteur Jones, avec fibres", "kcal"), "kcal_jones")
        self.assertEqual(c.component_key("Vitamine A, équivalents rétinol", "µg"), "vit_a")
        self.assertIsNone(c.split_label("alim_nom_fr"))


class Vegetarian(unittest.TestCase):
    MEAT_GROUP = "viandes, œufs, poissons et assimilés"

    def test_groups(self):
        self.assertTrue(c.veg_rule(self.MEAT_GROUP, "viandes cuites", "-", "Boeuf, steak, grillé"))
        self.assertTrue(c.veg_rule(self.MEAT_GROUP, "poissons crus", "-", "Cabillaud, cru"))
        self.assertIsNone(c.veg_rule(self.MEAT_GROUP, "œufs", "-", "Oeuf de caille, cru", "Quail egg, raw"))
        self.assertIsNone(c.veg_rule(self.MEAT_GROUP, "substituts de produits carnés", "-", "Saucisse végétale"))
        self.assertTrue(c.veg_rule("aliments infantiles", "-", "-", "Petit pot légumes"))

    def test_names(self):
        drop = ["Lasagnes à la bolognaise", "Pâté de campagne", "Quiche lorraine", "Tarte flambée (flammekueche)",
                "Soupe de poisson", "Salade niçoise", "Pizza reine", "Bouillon de volaille, déshydraté",
                "Croque-monsieur", "Gélatine alimentaire", "Terrine de campagne", "Hachis parmentier", "Caviar, osciètre"]
        for name in drop:
            self.assertTrue(c.veg_rule("entrées et plats composés", "-", "-", name), name)
        keep = [("Langue de chat", "Cat tongue biscuit"), ("Mâche, crue", "Lamb's lettuce, raw"),
                ("Haricot rouge, cuit", "Red kidney bean, cooked"), ("Barre chocolatée", "Chocolate bar"),
                ("Pâte feuilletée, crue", "Puff pastry, raw"), ("Caviar d'aubergine", "Eggplant caviar"),
                ("Sauce tartare", "Tartare sauce"), ("Fond de tarte", "Pie crust"), ("Potage parmentier", "Leek soup"),
                ("Oignons confits", "Onion confit"), ("Steak végétal au blé", "Plant-based steak"),
                ("Terrine de légumes", "Vegetable terrine"), ("Streusel", "Streusel"), ("Bretzel", "Pretzel"),
                ("Cervelle de canut", "Cervelle de canut"), ("Lasagnes aux légumes", "Vegetable lasagna")]
        for fr, en in keep:
            self.assertIsNone(c.veg_rule("entrées et plats composés", "-", "-", fr, en), fr)

    def test_overrides(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "o.tsv"
            p.write_text("# code\tkeep|drop\tnote\n24000\tdrop\tcontains gelatin\n6100\tkeep\n", encoding="utf-8")
            self.assertEqual(c.read_overrides(p), {24000: (False, "contains gelatin"), 6100: (True, "")})
            p.write_text("1\tmaybe\n", encoding="utf-8")
            with self.assertRaises(ValueError):
                c.read_overrides(p)


class Build(unittest.TestCase):
    def test_bundle(self):
        with tempfile.TemporaryDirectory() as d:
            raw, out = Path(d) / "raw", Path(d) / "out"
            raw.mkdir()
            write_table(raw / "Table Ciqual 2025_FR_2025_11_03.xlsx", FR_HEAD, FOODS)
            write_table(raw / "Table Ciqual 2025_ENG_2025_11_03.xlsx", EN_HEAD, FOODS, en=True)
            out.mkdir()
            (out / "ciqual-veg-overrides.tsv").write_text("24000\tdrop\ttest\n", encoding="utf-8")
            stats = c.build(raw, out, log=lambda *_: None)
            self.assertEqual((stats["read"], stats["kept"], stats["excluded"]), (8, 4, 4))
            index = json.loads((out / "ciqual-index.json").read_text(encoding="utf-8"))
            self.assertEqual(index["version"], "2025-11-03")
            self.assertIn("Etalab", index["licence"])
            self.assertEqual(index["fields"][:6], ["code", "fr", "en", "grp", "ssgrp", "ssssgrp"])
            codes = [f[0] for f in index["foods"]]
            self.assertEqual(codes, [7110, 22000, 25501, 25601])
            bread = index["foods"][0]
            self.assertEqual(bread[:6], [7110, "Pain, baguette, courante", "Bread, French bread", "01", "0101", ""])
            # kcal, protein (Jones), carbs, fat, fibre: traces count as 0 in the index.
            self.assertEqual(bread[6:], [357, 12, 60.1, 4, 7.5])
            nut = json.loads((out / "ciqual-nutrients.json").read_text(encoding="utf-8"))
            self.assertEqual(nut["codes"], codes)
            col = dict(zip(nut["keys"], nut["values"]))
            self.assertEqual(col["sugars"][0], "t")
            self.assertEqual(col["fa_18_3_n3"][0], "<0.05")
            self.assertIsNone(col["iodine"][0])
            self.assertEqual(col["vit_c"][0], 1)
            groups = json.loads((out / "ciqual-groups.json").read_text(encoding="utf-8"))["groups"]
            self.assertEqual([(g["code"], g["n"]) for g in groups], [("01", 1), ("02", 1), ("04", 2)])
            self.assertEqual(groups[1]["sub"][0]["sub"][0]["fr"], "plats de légumes")
            self.assertEqual((groups[0]["fr"], groups[0]["en"]), ("céréales et produits céréaliers", "céréales et produits céréaliers (en)"))
            comps = json.loads((out / "ciqual-components.json").read_text(encoding="utf-8"))["components"]
            self.assertEqual(comps[1], {"key": "kcal", "fr": "Energie, Règlement UE N° 1169/2011",
                                        "en": "Energy, Regulation EU No 1169/2011", "unit": "kcal"})
            excluded = (out / "ciqual-excluded.tsv").read_text(encoding="utf-8").splitlines()
            self.assertEqual(len(excluded), 5)
            self.assertTrue(any(line.startswith("24000\t") and "override: test" in line for line in excluded))


if __name__ == "__main__":
    unittest.main()
