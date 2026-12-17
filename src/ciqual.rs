//! The Ciqual 2025 food table (Anses, Licence Ouverte / Etalab 2.0) as bundled in `data/` by `tools/ciqual.py`:
//! vegetarian, per 100 g. The index (names, groups, kcal, protein, carbs, fat, fibre) and the category tree are
//! loaded at start; every component is in a separate file, loaded only when a nutrient view needs it.
//! Held in memory, not in localStorage (which keeps the sheet's tables and is small).

use serde_json::Value;

pub const INDEX_URL: &str = "data/ciqual-index.json";
pub const GROUPS_URL: &str = "data/ciqual-groups.json";
pub const NUTRIENTS_URL: &str = "data/ciqual-nutrients.json";

#[derive(Clone, Debug, PartialEq)]
pub struct CiqualFood {
    pub code: u32,
    /// French name, as Ciqual writes it.
    pub fr: String,
    /// English name ("" when Ciqual has none).
    pub en: String,
    /// Group, subgroup and sub-subgroup codes ("01", "0101", "010101"); "" where there is none.
    pub grp: String,
    pub ssgrp: String,
    pub ssssgrp: String,
    /// Per 100 g. None where Ciqual has no value; traces and "less than" count as 0.
    pub kcal: Option<f64>,
    pub protein: Option<f64>,
    pub carbs: Option<f64>,
    pub fat: Option<f64>,
    pub fibre: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Group {
    pub code: String,
    pub fr: String,
    pub en: String,
    /// How many foods are under it, all levels below included.
    pub n: usize,
    pub sub: Vec<Group>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ciqual {
    /// The Ciqual release, "2025-11-03".
    pub version: String,
    /// In code order.
    pub foods: Vec<CiqualFood>,
    pub groups: Vec<Group>,
}

fn bad(what: &str) -> String {
    format!("Ciqual data: {what}")
}

fn opt_num(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64)
}

fn text(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or_default().to_string()
}

impl Ciqual {
    /// Reads `ciqual-index.json` and `ciqual-groups.json`.
    pub fn parse(index: &str, groups: &str) -> Result<Ciqual, String> {
        let ix: Value = serde_json::from_str(index).map_err(|_| bad("unreadable index"))?;
        let fields: Vec<&str> = ix["fields"].as_array().ok_or_else(|| bad("no fields"))?.iter().filter_map(Value::as_str).collect();
        let col = |name: &str| fields.iter().position(|f| *f == name);
        let at = |name: &str| col(name).ok_or_else(|| bad(&format!("no {name} field")));
        let (c_code, c_fr, c_en, c_g, c_sg, c_ssg) = (at("code")?, at("fr")?, at("en")?, at("grp")?, at("ssgrp")?, at("ssssgrp")?);
        let nums = ["kcal", "protein", "carbs", "fat", "fibre"].map(col);
        let mut foods = Vec::new();
        for row in ix["foods"].as_array().ok_or_else(|| bad("no foods"))? {
            let r = row.as_array().ok_or_else(|| bad("a food is not a list"))?;
            let code = r.get(c_code).and_then(Value::as_u64).ok_or_else(|| bad("a food without a code"))? as u32;
            let n = |i: usize| nums[i].and_then(|c| opt_num(r.get(c)));
            foods.push(CiqualFood {
                code,
                fr: text(r.get(c_fr)),
                en: text(r.get(c_en)),
                grp: text(r.get(c_g)),
                ssgrp: text(r.get(c_sg)),
                ssssgrp: text(r.get(c_ssg)),
                kcal: n(0),
                protein: n(1),
                carbs: n(2),
                fat: n(3),
                fibre: n(4),
            });
        }
        foods.sort_by_key(|f| f.code);
        let gv: Value = serde_json::from_str(groups).map_err(|_| bad("unreadable groups"))?;
        let groups = gv["groups"].as_array().map(|a| a.iter().map(group).collect()).unwrap_or_default();
        Ok(Ciqual { version: text(ix.get("version")), foods, groups })
    }

    pub fn food(&self, code: u32) -> Option<&CiqualFood> {
        self.foods.binary_search_by_key(&code, |f| f.code).ok().map(|i| &self.foods[i])
    }

    /// A group at any level, by its code.
    pub fn group(&self, code: &str) -> Option<&Group> {
        fn find<'a>(gs: &'a [Group], code: &str) -> Option<&'a Group> {
            gs.iter().find_map(|g| if g.code == code { Some(g) } else { find(&g.sub, code) })
        }
        find(&self.groups, code)
    }
}

fn group(v: &Value) -> Group {
    Group {
        code: text(v.get("code")),
        fr: text(v.get("fr")),
        en: text(v.get("en")),
        n: v.get("n").and_then(Value::as_u64).unwrap_or(0) as usize,
        sub: v.get("sub").and_then(Value::as_array).map(|a| a.iter().map(group).collect()).unwrap_or_default(),
    }
}

/// One component of one food, as Ciqual gives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Amount {
    /// No value ("-" in Ciqual).
    Unknown,
    /// "traces".
    Trace,
    /// "< x": less than x.
    Below(f64),
    Value(f64),
}

impl Amount {
    pub fn parse(v: &Value) -> Result<Amount, String> {
        match v {
            Value::Null => Ok(Amount::Unknown),
            Value::Number(n) => n.as_f64().map(Amount::Value).ok_or_else(|| bad("a value out of range")),
            Value::String(s) if s == "t" => Ok(Amount::Trace),
            Value::String(s) if s.starts_with('<') => {
                s[1..].trim().parse().map(Amount::Below).map_err(|_| bad(&format!("not a value: {s}")))
            }
            _ => Err(bad(&format!("not a value: {v}"))),
        }
    }

    /// What it adds to a total: traces and "less than" count as 0, an unknown value as nothing.
    pub fn total(self) -> Option<f64> {
        match self {
            Amount::Unknown => None,
            Amount::Trace | Amount::Below(_) => Some(0.0),
            Amount::Value(x) => Some(x),
        }
    }

    /// Whether the value is fully known: a total that includes it is not complete otherwise.
    pub fn is_exact(self) -> bool {
        matches!(self, Amount::Value(_))
    }
}

/// Every component of every food, by column (`ciqual-nutrients.json`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Nutrients {
    pub version: String,
    pub codes: Vec<u32>,
    /// Component keys ("kcal", "protein", "iron", "vit_c"…), as in `ciqual-components.json`.
    pub keys: Vec<String>,
    values: Vec<Vec<Amount>>,
}

impl Nutrients {
    pub fn parse(json: &str) -> Result<Nutrients, String> {
        let v: Value = serde_json::from_str(json).map_err(|_| bad("unreadable nutrients"))?;
        let codes: Vec<u32> =
            v["codes"].as_array().ok_or_else(|| bad("no codes"))?.iter().map(|c| c.as_u64().unwrap_or(0) as u32).collect();
        let keys: Vec<String> = v["keys"].as_array().ok_or_else(|| bad("no keys"))?.iter().map(|k| text(Some(k))).collect();
        let mut values = Vec::new();
        for col in v["values"].as_array().ok_or_else(|| bad("no values"))? {
            let col = col.as_array().ok_or_else(|| bad("a column is not a list"))?;
            if col.len() != codes.len() {
                return Err(bad("a column of the wrong length"));
            }
            values.push(col.iter().map(Amount::parse).collect::<Result<Vec<_>, _>>()?);
        }
        if values.len() != keys.len() {
            return Err(bad("keys and columns do not match"));
        }
        Ok(Nutrients { version: text(v.get("version")), codes, keys, values })
    }

    /// The amount of `key` per 100 g of food `code`; Unknown when either is not in the table.
    pub fn get(&self, code: u32, key: &str) -> Amount {
        let (Ok(i), Some(k)) = (self.codes.binary_search(&code), self.keys.iter().position(|x| x == key)) else {
            return Amount::Unknown;
        };
        self.values[k][i]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INDEX: &str = r#"{"version":"2025-11-03","fields":["code","fr","en","grp","ssgrp","ssssgrp","kcal","protein","carbs","fat","fibre"],
        "foods":[[25601,"Steak de soja","Soy steak","04","0411","",210,17.5,6,12,4.2],
                 [7110,"Pain, baguette, courante","Bread, French bread","01","0101","",272,9.5,56,1.2,null]]}"#;
    const GROUPS: &str = r#"{"version":"2025-11-03","groups":[{"code":"01","fr":"produits céréaliers","en":"cereal products","n":1,
        "sub":[{"code":"0101","fr":"pains","en":"breads","n":1,"sub":[]}]},{"code":"04","fr":"œufs et substituts","en":"","n":1,"sub":[]}]}"#;

    #[test]
    fn index_and_groups() {
        let c = Ciqual::parse(INDEX, GROUPS).unwrap();
        assert_eq!(c.version, "2025-11-03");
        assert_eq!(c.foods.iter().map(|f| f.code).collect::<Vec<_>>(), vec![7110, 25601], "in code order");
        let bread = c.food(7110).unwrap();
        assert_eq!((bread.fr.as_str(), bread.en.as_str(), bread.ssgrp.as_str()), ("Pain, baguette, courante", "Bread, French bread", "0101"));
        assert_eq!((bread.kcal, bread.protein, bread.fibre), (Some(272.0), Some(9.5), None));
        assert!(c.food(1).is_none());
        assert_eq!(c.group("0101").map(|g| g.en.as_str()), Some("breads"));
        assert_eq!(c.groups[0].n, 1);
        assert!(c.group("99").is_none());
        assert!(Ciqual::parse("{}", GROUPS).is_err());
        assert!(Ciqual::parse("not json", GROUPS).is_err());
    }

    #[test]
    fn amounts() {
        let a = |s: &str| Amount::parse(&serde_json::from_str(s).unwrap());
        assert_eq!(a("12.3"), Ok(Amount::Value(12.3)));
        assert_eq!(a("0"), Ok(Amount::Value(0.0)));
        assert_eq!(a("null"), Ok(Amount::Unknown));
        assert_eq!(a(r#""t""#), Ok(Amount::Trace));
        assert_eq!(a(r#""<0.5""#), Ok(Amount::Below(0.5)));
        assert!(a(r#""x""#).is_err());
        assert!(a(r#""<a""#).is_err());
        assert_eq!(Amount::Trace.total(), Some(0.0));
        assert_eq!(Amount::Below(0.5).total(), Some(0.0));
        assert_eq!(Amount::Unknown.total(), None);
        assert!(Amount::Value(1.0).is_exact() && !Amount::Trace.is_exact() && !Amount::Below(1.0).is_exact());
    }

    #[test]
    fn nutrients_by_column() {
        let n = Nutrients::parse(r#"{"version":"2025-11-03","codes":[7110,25601],"keys":["kcal","vit_c"],"values":[[272,210],[null,"t"]]}"#).unwrap();
        assert_eq!(n.get(7110, "kcal"), Amount::Value(272.0));
        assert_eq!(n.get(25601, "vit_c"), Amount::Trace);
        assert_eq!(n.get(7110, "vit_c"), Amount::Unknown);
        assert_eq!(n.get(1, "kcal"), Amount::Unknown);
        assert_eq!(n.get(7110, "iron"), Amount::Unknown);
        assert!(Nutrients::parse(r#"{"codes":[1],"keys":["kcal"],"values":[[1,2]]}"#).is_err(), "wrong length");
        assert!(Nutrients::parse(r#"{"codes":[1],"keys":["kcal","iron"],"values":[[1]]}"#).is_err(), "missing column");
    }

    /// The bundle in data/, when the import has been run: it parses, and is vegetarian.
    #[test]
    fn bundle_in_repository() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data");
        let (Ok(ix), Ok(gr)) = (std::fs::read_to_string(dir.join("ciqual-index.json")), std::fs::read_to_string(dir.join("ciqual-groups.json")))
        else {
            return;
        };
        let c = Ciqual::parse(&ix, &gr).unwrap();
        assert!(c.foods.len() > 2000, "{} foods", c.foods.len());
        assert!(c.foods.iter().all(|f| !f.fr.is_empty()));
        let n = Nutrients::parse(&std::fs::read_to_string(dir.join("ciqual-nutrients.json")).unwrap()).unwrap();
        assert_eq!(n.codes, c.foods.iter().map(|f| f.code).collect::<Vec<_>>());
        // Kept: baguette, tofu, falafel, gooseberry ("groseille à maquereau"). Left out: chicken nuggets with soy,
        // Cantonese rice, ham sandwich.
        for code in [7001, 20904, 25590, 13020] {
            assert!(c.food(code).is_some(), "{code} kept");
        }
        for code in [1033, 25088, 25517] {
            assert!(c.food(code).is_none(), "{code} left out");
        }
        let bread = c.food(7001).unwrap();
        assert_eq!((bread.kcal, bread.protein, bread.carbs), (Some(287.0), Some(8.27), Some(58.3)));
        assert_eq!(n.get(7111, "iodine"), Amount::Below(2.5));
        assert!(c.foods.iter().all(|f| !f.fr.starts_with("Jambon") && !f.fr.starts_with("Poulet") && !f.fr.starts_with("Saumon")));
    }
}
