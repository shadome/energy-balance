//! Open Food Facts: product by barcode and search by name. Values are per 100 g.
//! Also: the product number inside a scanned barcode or QR code.

use crate::model::{Nutr, Unit};
use serde_json::Value;

pub const PRODUCT_URL: &str = "https://world.openfoodfacts.org/api/v2/product/";
pub const SEARCH_URL: &str = "https://search.openfoodfacts.org/search";
const FIELDS: &str = "code,product_name,brands,nutriments,serving_quantity,serving_quantity_unit";

/// A food found elsewhere (Open Food Facts, or a label photo), used to fill the food form.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OffItem {
    pub code: String,
    pub name: String,
    /// Values per 100 g, per 100 ml, or per piece.
    pub per: Nutr,
    pub unit: Unit,
    /// The size of one portion in g or ml, when known (0 otherwise), and what it is called ("slice", "biscuit").
    pub portion: f64,
    pub portion_name: String,
}

/// The product number (GTIN) in what a camera read or a person typed: a plain EAN/UPC barcode,
/// a GS1 Digital Link QR code (…/01/<GTIN>…), or a GS1 element string ((01)<GTIN>…).
/// None when there is no product number in it, as in most marketing QR codes.
pub fn gtin_from_scan(raw: &str) -> Option<String> {
    let mut t = raw.trim().trim_start_matches(|c: char| c.is_control());
    // A symbology identifier such as "]d2" or "]Q3" may come first.
    if t.starts_with(']') && t.len() >= 3 {
        t = t.get(3..).unwrap_or("");
    }
    let t = t.trim_start_matches(|c: char| c.is_control());
    let digits_ok = |d: &str| matches!(d.len(), 8 | 12 | 13 | 14) && d.bytes().all(|b| b.is_ascii_digit());
    let norm = |d: &str| -> String {
        // A 14-digit GTIN with a leading 0 is the 13-digit EAN that Open Food Facts uses.
        if d.len() == 14 && d.starts_with('0') { d[1..].to_string() } else { d.to_string() }
    };
    let plain: String = t.chars().filter(|c| !c.is_whitespace() && *c != '-').collect();
    if digits_ok(&plain) {
        return Some(norm(&plain));
    }
    // GS1 Digital Link: https://example.com/01/03017624010701/10/ABC?…
    if let Some(i) = t.find("/01/") {
        let d: String = t[i + 4..].chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits_ok(&d) {
            return Some(norm(&d));
        }
    }
    // GS1 element string, with or without brackets: (01)03017624010701(17)… or 0103017624010701…
    let e = t.strip_prefix("(01)").or_else(|| t.strip_prefix("01"));
    if let Some(rest) = e {
        let d: String = rest.chars().take(14).collect();
        if d.len() == 14 && digits_ok(&d) {
            return Some(norm(&d));
        }
    }
    None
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
        unit: Unit::G,
        portion: f(p, "serving_quantity").filter(|q| *q > 0.0 && *q < 5000.0).unwrap_or(0.0),
        portion_name: String::new(),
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
        assert_eq!(it.portion, 0.0);
        let p = json!({"status":1,"product":{"product_name":"Pain de mie","serving_quantity":"27.5","nutriments":{"energy-kcal_100g":263}}});
        assert_eq!(parse_product(&p, "1").unwrap().portion, 27.5);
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

    #[test]
    fn product_numbers_in_scans() {
        assert_eq!(gtin_from_scan("3017624010701").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan(" 3017 6240-10701 ").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("96385074").as_deref(), Some("96385074"));
        assert_eq!(gtin_from_scan("https://id.gs1.org/01/03017624010701").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("https://brand.example/01/03017624010701/10/AB12?17=271231").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("(01)03017624010701(17)271231").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("]d20103017624010701172712311012AB").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("\u{1d}0103017624010701").as_deref(), Some("3017624010701"));
        assert_eq!(gtin_from_scan("https://www.example.com/promo"), None);
        assert_eq!(gtin_from_scan("12345"), None);
        assert_eq!(gtin_from_scan(""), None);
    }
}
