//! Open Food Facts: product by barcode and search by name. Values are per 100 g.

use crate::model::Nutr;
use serde_json::Value;

pub const PRODUCT_URL: &str = "https://world.openfoodfacts.org/api/v2/product/";
pub const SEARCH_URL: &str = "https://search.openfoodfacts.org/search";
const FIELDS: &str = "code,product_name,brands,nutriments";

#[derive(Clone, Debug, PartialEq)]
pub struct OffItem {
    pub code: String,
    pub name: String,
    pub per: Nutr,
}

pub fn product_url(code: &str) -> String {
    let code: String = code.chars().filter(|c| c.is_ascii_digit()).collect();
    format!("{PRODUCT_URL}{code}?fields={FIELDS}")
}

pub fn search_url(q: &str) -> String {
    let mut enc = String::new();
    for b in q.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => enc.push(b as char),
            b' ' => enc.push('+'),
            _ => enc.push_str(&format!("%{b:02X}")),
        }
    }
    format!("{SEARCH_URL}?q={enc}&page_size=20&fields={FIELDS}")
}

fn f(n: &Value, k: &str) -> Option<f64> {
    match n.get(k)? {
        Value::Number(x) => x.as_f64(),
        Value::String(s) => crate::model::parse_num(s),
        _ => None,
    }
}

fn item(p: &Value) -> Option<OffItem> {
    let n = p.get("nutriments")?;
    let kcal = f(n, "energy-kcal_100g").or_else(|| f(n, "energy_100g").map(|kj| kj / 4.184))?;
    let name = p.get("product_name").and_then(Value::as_str).unwrap_or("").trim().to_string();
    let brand = match p.get("brands") {
        Some(Value::String(s)) => s.split(',').next().unwrap_or("").trim().to_string(),
        Some(Value::Array(a)) => a.first().and_then(Value::as_str).unwrap_or("").trim().to_string(),
        _ => String::new(),
    };
    let name = match (name.is_empty(), brand.is_empty()) {
        (true, true) => return None,
        (true, false) => brand,
        (false, true) => name,
        (false, false) if name.to_lowercase().contains(&brand.to_lowercase()) => name,
        (false, false) => format!("{name} ({brand})"),
    };
    Some(OffItem {
        code: p.get("code").and_then(Value::as_str).unwrap_or("").to_string(),
        name,
        per: Nutr {
            kcal,
            protein: f(n, "proteins_100g").unwrap_or(0.0),
            carbs: f(n, "carbohydrates_100g").unwrap_or(0.0),
            fat: f(n, "fat_100g").unwrap_or(0.0),
            fibre: f(n, "fiber_100g").unwrap_or(0.0),
        },
    })
}

/// The answer of the product endpoint, or None when the product or its kcal is unknown.
pub fn parse_product(v: &Value, code: &str) -> Option<OffItem> {
    if v.get("status").and_then(Value::as_i64) != Some(1) {
        return None;
    }
    let mut it = item(v.get("product")?)?;
    if it.code.is_empty() {
        it.code = code.to_string();
    }
    Some(it)
}

pub fn parse_search(v: &Value) -> Vec<OffItem> {
    v.get("hits").and_then(Value::as_array).map(|a| a.iter().filter_map(item).collect()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_product_and_search() {
        let p = json!({"status":1,"product":{"product_name":"Nutella","brands":"Ferrero","nutriments":{
            "energy-kcal_100g":539,"proteins_100g":6.3,"carbohydrates_100g":57.5,"fat_100g":30.9}}});
        let it = parse_product(&p, "3017624010701").unwrap();
        assert_eq!(it.name, "Nutella (Ferrero)");
        assert_eq!(it.code, "3017624010701");
        assert_eq!(it.per.kcal, 539.0);
        assert!(parse_product(&json!({"status":0}), "1").is_none());
        let s = json!({"hits":[
            {"code":"1","brands":["skyr"],"product_name":"Skyr citron","nutriments":{"energy-kcal_100g":89.0,"proteins_100g":8.9}},
            {"code":"2","product_name":"No energy","nutriments":{}},
            {"code":"3","product_name":"Kj only","nutriments":{"energy_100g":418.4,"fiber_100g":"3"}}
        ]});
        let r = parse_search(&s);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].name, "Skyr citron");
        assert!((r[1].per.kcal - 100.0).abs() < 1e-9);
        assert_eq!(r[1].per.fibre, 3.0);
        assert_eq!(search_url("pain de mie"), format!("{SEARCH_URL}?q=pain+de+mie&page_size=20&fields={FIELDS}"));
    }
}
