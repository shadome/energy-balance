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
        charcut = "charcuteries et alternatives végétales | delicatessen meat and similar"
        self.assertTrue(c.veg_rule(self.MEAT_GROUP, charcut, "autres spécialités charcutières", "Bresaola"))
        self.assertTrue(c.veg_rule(self.MEAT_GROUP, charcut, "quenelles", "Quenelle nature, à cuire"))
        self.assertIsNone(c.veg_rule(self.MEAT_GROUP, charcut, "alternatives végétales aux charcuteries", "Fines tranches végétales"))
        self.assertIsNone(c.veg_rule(self.MEAT_GROUP, charcut, "alternatives végétales aux charcuteries",
                                     "Quenelle au tofu (ne convient pas aux véganes ou végétaliens), préemballée"))

    def test_names(self):
        drop = ["Lasagnes à la bolognaise", "Pâté de campagne", "Quiche lorraine", "Tarte flambée (flammekueche)",
                "Soupe de poisson", "Salade niçoise", "Pizza reine", "Bouillon de volaille, déshydraté",
                "Croque-monsieur", "Gélatine alimentaire", "Terrine de campagne", "Hachis parmentier", "Caviar, osciètre",
                "Nuggets ou croquette panée de poulet (contenant du soja)", "Thon au naturel, soja"]
        for name in drop:
            self.assertTrue(c.veg_rule("entrées et plats composés", "-", "-", name), name)
        keep = [("Langue de chat", "Cat tongue biscuit"), ("Mâche, crue", "Lamb's lettuce, raw"),
                ("Haricot rouge, cuit", "Red kidney bean, cooked"), ("Barre chocolatée", "Chocolate bar"),
                ("Pâte feuilletée, crue", "Puff pastry, raw"), ("Caviar d'aubergine", "Eggplant caviar"),
                ("Sauce tartare", "Tartare sauce"), ("Fond de tarte", "Pie crust"), ("Potage parmentier", "Leek soup"),
                ("Oignons confits", "Onion confit"), ("Steak végétal au blé", "Plant-based steak"),
                ("Terrine de légumes", "Vegetable terrine"), ("Chausson aux pommes", "Apple turnover"), ("Bretzel", "Pretzel"),
                ("Cervelle de canut", "Cervelle de canut"), ("Lasagnes aux légumes", "Vegetable lasagna"),
                ("Saucisse de soja", "Soy sausage"), ("Boulette végétale au soja et/ou blé", "Plant-based meatball"),
                ("Pané soja, blé et fromage, type cordon bleu", "Breaded soy, wheat and cheese, cordon bleu type"),
                ("Bouchées au soja et blé (ne convient pas aux véganes ou végétaliens)", "Soy and wheat bites"),
                ("Groseille à maquereau, crue", "Gooseberry, raw"), ("Champignon, pleurote, crue", "Mushroom, oyster mushroom, raw"),
                ("Tomate côtelée ou coeur de boeuf, crue", "Tomato, oxheart, raw"), ("Boulette d'Avesne", "Boulette d'Avesnes cheese"),
                ("Lait de poule, sans alcool", "Eggnog, non-alcoholic"), ("Pain pour burger ou hot dog (bun), préemballé", "Burger bun"),
                ("Sauce burger, préemballée", "Burger sauce"), ("Fromage pour tartiflette", "Cheese for tartiflette"),
                ("Falafel ou boulette de pois-chiche et/ou fève, préemballé", "Falafel or chickpea and/or broad bean ball, prepacked")]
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


class Build2025(unittest.TestCase):
    """The 2025 release as Zenodo has it: the English table (titles broken over lines, the slashes of the units
    replaced by line breaks, a sheet of component titles) and XML files with the French names."""

    COMPS = [(327, "ENERC", "Energy, Regulation EU No 1169/2011 (kJ/100g)", "Energie, Règlement UE N° 1169/2011 (kJ/100 g)"),
             (328, "ENERC", "Energy, Regulation EU No 1169/2011 (kcal/100g)", "Energie, Règlement UE N° 1169/2011 (kcal/100 g)"),
             (25000, "PROT", "Protein (g/100g)", "Protéines (g/100 g)"),
             (31000, "CHO", "Carbohydrate (g/100g)", "Glucides (g/100 g)"),
             (40000, "FAT", "Fat (g/100g)", "Lipides (g/100 g)"),
             (34100, "FIBT", "Fibres (g/100g)", "Fibres alimentaires (g/100 g)"),
             (56400, "FOLDFE", "Vitamin B9 or total folates, dietary folate equivalents, DFE (µg/100g)", "Vitamine B9, EFA (µg/100 g)"),
             (56700, "FOL", "Vitamin B9 or total folates (µg/100g)", "Vitamine B9 ou folates totaux (µg/100 g)"),
             (52100, "VITD2", "Vitamin D2 (ergocalciferol) (µg/100g)", "Vitamine D2 (µg/100 g)")]

    def write(self, raw):
        from openpyxl import Workbook

        wb = Workbook()
        ws = wb.active
        ws.title = "food composition"
        heads = [t.replace("/", "\n").replace(" ", "\n", 2) for _, _, t, _ in self.COMPS]
        ws.append(["alim_grp_code", "alim_ssgrp_code", "alim_ssssgrp_code", "alim_grp_nom_eng", "alim_ssgrp_nom_eng",
                   "alim_ssssgrp_nom_eng", "alim_code", "alim_nom_eng", "alim_nom_sci", *heads, "Jones\nfactor"])
        vals = ["1500", "357", "12", "60,1", "4", "7,5", "-", "< 0,2", "traces", "6.25"]
        ws.append(["00", "0000", "000000", None, None, None, "24999", "Dessert (average)", None, *vals])
        ws.append(["03", "0301", "000000", "cereal products", "breads", "-", "7110", "Bread, French bread", None, *vals])
        ws.append(["04", "0401", "000000", "meat, egg and fish", "cooked meat", "-", "6100", "Beef, steak,\ngrilled", None, *vals])
        ws.append(["04", "0410", "000000", "meat, egg and fish", "eggs", "-", "22000", "Quail egg, raw", None, *vals])
        info = wb.create_sheet("INFOODS codes")
        info.append(["INFDSTAG", "ORIGCPCD", "const_nom_eng"])
        for code, tag, en, _ in reversed(self.COMPS):  # not in the order of the columns, as in the real file
            info.append([tag, code, en])
        wb.save(raw / "Table Ciqual 2025_ENG_2025_11_03.xlsx")

        def xml(name, tag, recs):
            body = "".join("<%s>%s</%s>" % (tag, "".join(f"<{k}> {v} </{k}>" for k, v in r.items()), tag) for r in recs)
            (raw / name).write_text(f'<?xml version="1.0" encoding="UTF-8"?><TABLE>{body}</TABLE>', encoding="utf-8")

        xml("alim_2025_11_03.xml", "ALIM", [
            {"alim_code": 7110, "alim_nom_fr": "Pain, baguette, courante", "alim_nom_eng": "Bread, French bread"},
            {"alim_code": 6100, "alim_nom_fr": "Boeuf, steak, grillé", "alim_nom_eng": "Beef, steak, grilled"},
            {"alim_code": 22000, "alim_nom_fr": "Oeuf de caille, cru", "alim_nom_eng": "Quail egg, raw"},
            {"alim_code": 24999, "alim_nom_fr": "Dessert (aliment moyen)", "alim_nom_eng": "Dessert (average)"}])
        xml("alim_grp_2025_11_03.xml", "ALIM_GRP", [
            {"alim_grp_code": "03", "alim_grp_nom_fr": "produits céréaliers", "alim_grp_nom_eng": "cereal products",
             "alim_ssgrp_code": "0301", "alim_ssgrp_nom_fr": "pains", "alim_ssgrp_nom_eng": "breads"},
            {"alim_grp_code": "04", "alim_grp_nom_fr": "viandes, œufs, poissons", "alim_grp_nom_eng": "meat, egg and fish",
             "alim_ssgrp_code": "0410", "alim_ssgrp_nom_fr": "œufs", "alim_ssgrp_nom_eng": "eggs"}])
        xml("const_2025_11_03.xml", "CONST", [{"const_code": c, "const_nom_fr": fr.replace("&", "&amp;")} for c, _, _, fr in self.COMPS])

    def test_bundle(self):
        with tempfile.TemporaryDirectory() as d:
            raw, out = Path(d) / "raw", Path(d) / "out"
            raw.mkdir()
            out.mkdir()
            self.write(raw)
            stats = c.build(raw, out, log=lambda *_: None)
            self.assertEqual((stats["read"], stats["kept"], stats["excluded"]), (4, 3, 1))
            self.assertEqual(stats["unknown"], [])
            index = json.loads((out / "ciqual-index.json").read_text(encoding="utf-8"))
            self.assertEqual(index["version"], "2025-11-03")
            rows = {f[0]: f for f in index["foods"]}
            self.assertEqual(rows[7110][:6], [7110, "Pain, baguette, courante", "Bread, French bread", "03", "0301", ""])
            self.assertEqual(rows[7110][6:], [357, 12, 60.1, 4, 7.5])
            self.assertEqual(rows[24999][1:6], ["Dessert (aliment moyen)", "Dessert (average)", "", "", ""], "no group")
            self.assertIn(22000, rows, "an egg named after its bird stays")
            nut = json.loads((out / "ciqual-nutrients.json").read_text(encoding="utf-8"))
            self.assertEqual(nut["keys"], ["kj", "kcal", "protein", "carbs", "fat", "fibre", "vit_b9_dfe", "vit_b9", "vit_d2"])
            col = dict(zip(nut["keys"], nut["values"]))
            self.assertEqual((col["vit_b9_dfe"][0], col["vit_b9"][0], col["vit_d2"][0]), (None, "<0.2", "t"))
            comps = json.loads((out / "ciqual-components.json").read_text(encoding="utf-8"))["components"]
            self.assertEqual(comps[1], {"key": "kcal", "fr": "Energie, Règlement UE N° 1169/2011",
                                        "en": "Energy, Regulation EU No 1169/2011", "unit": "kcal"})
            groups = json.loads((out / "ciqual-groups.json").read_text(encoding="utf-8"))["groups"]
            self.assertEqual([(g["code"], g["fr"], g["en"], g["n"]) for g in groups],
                             [("03", "produits céréaliers", "cereal products", 1), ("04", "viandes, œufs, poissons", "meat, egg and fish", 1)])
            self.assertEqual(groups[1]["sub"][0]["fr"], "œufs")


class Published(unittest.TestCase):
    """The extract in data/, which the food-entries skill reads to estimate micronutrients."""

    def test_extract(self):
        data = Path(__file__).resolve().parent.parent / "data"
        if not (data / "ciqual-index.json").exists():
            self.skipTest("no extract in data/")
        index = json.loads((data / "ciqual-index.json").read_text(encoding="utf-8"))
        nut = json.loads((data / "ciqual-nutrients.json").read_text(encoding="utf-8"))
        foods = {f[0]: dict(zip(index["fields"], f)) for f in index["foods"]}
        self.assertGreater(len(foods), 2000)
        self.assertTrue(all(f["fr"] for f in foods.values()))
        self.assertEqual(nut["codes"], [f[0] for f in index["foods"]])
        # Kept: baguette, tofu, falafel, gooseberry ("groseille à maquereau").
        # Left out: chicken nuggets with soy, Cantonese rice, ham sandwich.
        for code in (7001, 20904, 25590, 13020):
            self.assertIn(code, foods)
        for code in (1033, 25088, 25517):
            self.assertNotIn(code, foods)
        bread = foods[7001]
        self.assertEqual((bread["kcal"], bread["protein"], bread["carbs"]), (287, 8.27, 58.3))
        col = dict(zip(nut["keys"], nut["values"]))
        self.assertEqual(col["iodine"][nut["codes"].index(7111)], "<2.5")
        for key in ("sugars", "sat_fat", "salt", "calcium", "iron", "magnesium", "potassium", "zinc",
                    "iodine", "selenium", "vit_a", "vit_d", "vit_b12", "vit_c", "vit_b9", "vit_e"):
            self.assertIn(key, col, "a key the skill names")
        self.assertFalse(any(f["fr"].startswith(("Jambon", "Poulet", "Saumon")) for f in foods.values()))


if __name__ == "__main__":
    unittest.main()
