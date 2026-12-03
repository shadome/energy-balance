//! The data the app keeps, and how each record maps to a row of the spreadsheet.
//! Rows are JSON objects keyed by the sheet's column headers. Reading is lenient (numbers may arrive as
//! text, flags as "x" or TRUE) because the sheet can be edited by hand.

use crate::time::{self, Min};
use serde_json::{json, Map, Value};
use std::ops::{Add, AddAssign};

pub type Row = Map<String, Value>;

pub fn text(r: &Row, k: &str) -> String {
    match r.get(k) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

pub fn parse_num(s: &str) -> Option<f64> {
    let s = s.trim().replace(',', ".");
    if s.is_empty() {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

pub fn num(r: &Row, k: &str) -> f64 {
    match r.get(k) {
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(Value::String(s)) => parse_num(s).unwrap_or(0.0),
        _ => 0.0,
    }
}

pub fn flag(r: &Row, k: &str) -> bool {
    match r.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().unwrap_or(0.0) != 0.0,
        Some(Value::String(s)) => matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "x" | "1" | "yes" | "y"),
        _ => false,
    }
}

/// Pinned items are marked "x" in the sheet (anything like TRUE, 1 or yes also counts).
fn pin(b: bool) -> &'static str {
    if b {
        "x"
    } else {
        ""
    }
}

/// Rounds to at most two decimals so the sheet stays readable.
pub fn r2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn obj(v: Value) -> Row {
    match v {
        Value::Object(m) => m,
        _ => Row::new(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    G,
    Ml,
    Pc,
}

impl Unit {
    pub fn parse(s: &str) -> Unit {
        match s.trim().to_ascii_lowercase().as_str() {
            "ml" | "l" | "cl" => Unit::Ml,
            "pc" | "pcs" | "piece" | "pieces" | "unit" | "u" | "portion" | "serving" => Unit::Pc,
            _ => Unit::G,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Unit::G => "g",
            Unit::Ml => "ml",
            Unit::Pc => "pc",
        }
    }
    /// What the nutrition values of a food refer to.
    pub fn basis(self) -> &'static str {
        match self {
            Unit::G => "100 g",
            Unit::Ml => "100 ml",
            Unit::Pc => "piece",
        }
    }
    /// Multiplier from the per-basis values to `qty` of this unit.
    pub fn factor(self, qty: f64) -> f64 {
        match self {
            Unit::Pc => qty,
            _ => qty / 100.0,
        }
    }
    pub fn qty_label(self, qty: f64) -> String {
        let q = fmt_qty(qty);
        match self {
            Unit::Pc => format!("×{q}"),
            u => format!("{q} {}", u.code()),
        }
    }
}

pub fn fmt_qty(q: f64) -> String {
    if (q - q.round()).abs() < 1e-9 {
        format!("{}", q.round() as i64)
    } else {
        let s = format!("{:.2}", q);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// Energy and macronutrients. Grams except kcal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nutr {
    pub kcal: f64,
    pub protein: f64,
    pub carbs: f64,
    pub fat: f64,
    pub fibre: f64,
}

pub const NUTR_KEYS: [&str; 5] = ["kcal", "protein", "carbs", "fat", "fibre"];

impl Nutr {
    pub fn scale(self, f: f64) -> Nutr {
        Nutr { kcal: self.kcal * f, protein: self.protein * f, carbs: self.carbs * f, fat: self.fat * f, fibre: self.fibre * f }
    }
    pub fn get(&self, i: usize) -> f64 {
        [self.kcal, self.protein, self.carbs, self.fat, self.fibre][i]
    }
    pub fn set(&mut self, i: usize, v: f64) {
        match i {
            0 => self.kcal = v,
            1 => self.protein = v,
            2 => self.carbs = v,
            3 => self.fat = v,
            _ => self.fibre = v,
        }
    }
    fn read(r: &Row) -> Nutr {
        let mut n = Nutr::default();
        for (i, k) in NUTR_KEYS.iter().enumerate() {
            n.set(i, num(r, k));
        }
        n
    }
    fn write(&self, r: &mut Row) {
        for (i, k) in NUTR_KEYS.iter().enumerate() {
            r.insert(k.to_string(), json!(r2(self.get(i))));
        }
    }
}

impl Add for Nutr {
    type Output = Nutr;
    fn add(self, o: Nutr) -> Nutr {
        Nutr {
            kcal: self.kcal + o.kcal,
            protein: self.protein + o.protein,
            carbs: self.carbs + o.carbs,
            fat: self.fat + o.fat,
            fibre: self.fibre + o.fibre,
        }
    }
}

impl AddAssign for Nutr {
    fn add_assign(&mut self, o: Nutr) {
        *self = *self + o;
    }
}

/// A food of the dictionary. `per` is per 100 g / 100 ml, or per piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Food {
    pub id: String,
    pub name: String,
    pub unit: Unit,
    pub per: Nutr,
    pub default_qty: f64,
    pub pinned: bool,
    pub barcode: String,
}

impl Food {
    pub fn from_row(r: &Row) -> Option<Food> {
        let name = text(r, "name");
        let id = text(r, "id");
        if name.is_empty() || id.is_empty() {
            return None;
        }
        let unit = Unit::parse(&text(r, "unit"));
        let dq = num(r, "default_qty");
        Some(Food {
            id,
            name,
            unit,
            per: Nutr::read(r),
            default_qty: if dq > 0.0 { dq } else if unit == Unit::Pc { 1.0 } else { 100.0 },
            pinned: flag(r, "pinned"),
            barcode: text(r, "barcode"),
        })
    }
    pub fn to_row(&self) -> Row {
        let mut r = obj(json!({
            "id": self.id, "name": self.name, "unit": self.unit.code(), "default_qty": r2(self.default_qty),
            "pinned": pin(self.pinned), "barcode": self.barcode,
        }));
        self.per.write(&mut r);
        r
    }
    pub fn nutr_for(&self, qty: f64) -> Nutr {
        self.per.scale(self.unit.factor(qty))
    }
}

/// An activity of the dictionary. `kcal_per_hour` is the total burnt, basal included.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub id: String,
    pub name: String,
    pub kcal_per_hour: f64,
    pub default_min: f64,
    pub pinned: bool,
}

impl Activity {
    pub fn from_row(r: &Row) -> Option<Activity> {
        let (id, name) = (text(r, "id"), text(r, "name"));
        if id.is_empty() || name.is_empty() {
            return None;
        }
        let dm = num(r, "default_min");
        Some(Activity {
            id,
            name,
            kcal_per_hour: num(r, "kcal_per_hour"),
            default_min: if dm > 0.0 { dm } else { 60.0 },
            pinned: flag(r, "pinned"),
        })
    }
    pub fn to_row(&self) -> Row {
        obj(json!({
            "id": self.id, "name": self.name, "kcal_per_hour": r2(self.kcal_per_hour),
            "default_min": r2(self.default_min), "pinned": pin(self.pinned),
        }))
    }
    pub fn kcal_for(&self, minutes: f64) -> f64 {
        self.kcal_per_hour * minutes / 60.0
    }
}

/// Something eaten. `n` holds the totals for `qty`, copied from the dictionary when it was logged,
/// so later dictionary edits never rewrite history. `food_id` is empty for a one-off.
#[derive(Clone, Debug, PartialEq)]
pub struct FoodEntry {
    pub id: String,
    pub at: Min,
    pub food_id: String,
    pub food: String,
    pub qty: f64,
    pub unit: Unit,
    pub n: Nutr,
}

impl FoodEntry {
    pub fn from_row(r: &Row) -> Option<FoodEntry> {
        let id = text(r, "id");
        let at = time::parse_dt(&text(r, "datetime"))?;
        if id.is_empty() {
            return None;
        }
        Some(FoodEntry {
            id,
            at,
            food_id: text(r, "food_id"),
            food: text(r, "food"),
            qty: num(r, "quantity"),
            unit: Unit::parse(&text(r, "unit")),
            n: Nutr::read(r),
        })
    }
    pub fn to_row(&self) -> Row {
        let mut r = obj(json!({
            "id": self.id, "datetime": time::fmt_dt(self.at), "food_id": self.food_id, "food": self.food,
            "quantity": r2(self.qty), "unit": self.unit.code(),
        }));
        self.n.write(&mut r);
        r
    }
    pub fn is_one_off(&self) -> bool {
        self.food_id.is_empty()
    }
}

/// A session of sport. `kcal` is the total burnt during it, basal included.
#[derive(Clone, Debug, PartialEq)]
pub struct SportEntry {
    pub id: String,
    pub start: Min,
    pub minutes: f64,
    pub activity_id: String,
    pub activity: String,
    pub kcal: f64,
}

impl SportEntry {
    pub fn from_row(r: &Row) -> Option<SportEntry> {
        let id = text(r, "id");
        let start = time::parse_dt(&text(r, "start"))?;
        if id.is_empty() {
            return None;
        }
        Some(SportEntry {
            id,
            start,
            minutes: num(r, "minutes").max(0.0),
            activity_id: text(r, "activity_id"),
            activity: text(r, "activity"),
            kcal: num(r, "kcal"),
        })
    }
    pub fn to_row(&self) -> Row {
        obj(json!({
            "id": self.id, "start": time::fmt_dt(self.start), "minutes": r2(self.minutes),
            "activity_id": self.activity_id, "activity": self.activity, "kcal": r2(self.kcal),
        }))
    }
    pub fn end(&self) -> Min {
        self.start + self.minutes.round() as Min
    }
}

/// Energy settings, kept in the `settings` tab as key/value rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Energy burnt on a day without sport, kcal.
    pub maintenance: f64,
    /// Sleep window, minutes after midnight.
    pub sleep_from: i64,
    pub sleep_to: i64,
    /// How much an hour asleep burns compared with an hour awake.
    pub sleep_ratio: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { maintenance: 2200.0, sleep_from: 60, sleep_to: 540, sleep_ratio: 0.65 }
    }
}

pub const SETTING_KEYS: [&str; 4] = ["maintenance_kcal", "sleep_from", "sleep_to", "sleep_ratio"];

impl Settings {
    pub fn from_rows(rows: &[Row]) -> Settings {
        let mut s = Settings::default();
        for r in rows {
            let v = text(r, "value");
            match text(r, "key").as_str() {
                "maintenance_kcal" => s.maintenance = parse_num(&v).filter(|v| *v > 0.0).unwrap_or(s.maintenance),
                "sleep_from" => s.sleep_from = time::parse_hm(&v).unwrap_or(s.sleep_from),
                "sleep_to" => s.sleep_to = time::parse_hm(&v).unwrap_or(s.sleep_to),
                "sleep_ratio" => s.sleep_ratio = parse_num(&v).filter(|v| *v > 0.0 && *v <= 2.0).unwrap_or(s.sleep_ratio),
                _ => {}
            }
        }
        s
    }
    pub fn value_of(&self, key: &str) -> String {
        match key {
            "maintenance_kcal" => fmt_qty(self.maintenance),
            "sleep_from" => time::fmt_hm(self.sleep_from),
            "sleep_to" => time::fmt_hm(self.sleep_to),
            _ => fmt_qty(self.sleep_ratio),
        }
    }
    pub fn row(&self, key: &str) -> Row {
        obj(json!({ "key": key, "value": self.value_of(key) }))
    }
}

/// All the data, as rows exactly like the sheet holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tables {
    pub foods: Vec<Row>,
    pub activities: Vec<Row>,
    pub food_log: Vec<Row>,
    pub sport_log: Vec<Row>,
    pub settings: Vec<Row>,
}

pub const TABLES: [&str; 5] = ["foods", "activities", "food_log", "sport_log", "settings"];

/// The column that identifies a row of a table.
pub fn id_col(table: &str) -> &'static str {
    if table == "settings" {
        "key"
    } else {
        "id"
    }
}

fn rows_of(v: Option<&Value>) -> Vec<Row> {
    match v {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_object().cloned()).collect(),
        _ => Vec::new(),
    }
}

impl Tables {
    pub fn from_json(v: &Value) -> Tables {
        Tables {
            foods: rows_of(v.get("foods")),
            activities: rows_of(v.get("activities")),
            food_log: rows_of(v.get("food_log")),
            sport_log: rows_of(v.get("sport_log")),
            settings: rows_of(v.get("settings")),
        }
    }
    pub fn to_json(&self) -> Value {
        json!({
            "foods": self.foods, "activities": self.activities, "food_log": self.food_log,
            "sport_log": self.sport_log, "settings": self.settings,
        })
    }
    pub fn table_mut(&mut self, t: &str) -> Option<&mut Vec<Row>> {
        Some(match t {
            "foods" => &mut self.foods,
            "activities" => &mut self.activities,
            "food_log" => &mut self.food_log,
            "sport_log" => &mut self.sport_log,
            "settings" => &mut self.settings,
            _ => return None,
        })
    }
    /// Applies one change. A put replaces the row with the same id (keeping columns it does not name)
    /// or appends it; a delete removes it.
    pub fn apply(&mut self, op: &Op) {
        let col = id_col(&op.table);
        let Some(rows) = self.table_mut(&op.table) else { return };
        let pos = rows.iter().position(|r| text(r, col) == op.id);
        match (&op.row, pos) {
            (Some(new), Some(i)) => {
                for (k, v) in new {
                    rows[i].insert(k.clone(), v.clone());
                }
            }
            (Some(new), None) => rows.push(new.clone()),
            (None, Some(i)) => {
                rows.remove(i);
            }
            (None, None) => {}
        }
    }
}

/// One change waiting to be sent to the sheet. `row: None` means delete.
#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub table: String,
    pub id: String,
    pub row: Option<Row>,
}

impl Op {
    pub fn put(table: &str, row: Row) -> Op {
        Op { table: table.into(), id: text(&row, id_col(table)), row: Some(row) }
    }
    pub fn del(table: &str, id: &str) -> Op {
        Op { table: table.into(), id: id.into(), row: None }
    }
    pub fn to_json(&self) -> Value {
        match &self.row {
            Some(r) => json!({ "op": "put", "table": self.table, "row": r }),
            None => json!({ "op": "del", "table": self.table, "id": self.id }),
        }
    }
    pub fn from_json(v: &Value) -> Option<Op> {
        let table = v.get("table")?.as_str()?.to_string();
        match v.get("op")?.as_str()? {
            "put" => Some(Op::put(&table, v.get("row")?.as_object()?.clone())),
            "del" => Some(Op::del(&table, v.get("id")?.as_str()?)),
            _ => None,
        }
    }
}

/// The parsed, typed view of the tables that the screens use.
#[derive(Clone, Debug, Default)]
pub struct Data {
    pub foods: Vec<Food>,
    pub activities: Vec<Activity>,
    pub food_log: Vec<FoodEntry>,
    pub sport_log: Vec<SportEntry>,
    pub settings: Settings,
}

impl Data {
    pub fn from_tables(t: &Tables) -> Data {
        let mut d = Data {
            foods: t.foods.iter().filter_map(Food::from_row).collect(),
            activities: t.activities.iter().filter_map(Activity::from_row).collect(),
            food_log: t.food_log.iter().filter_map(FoodEntry::from_row).collect(),
            sport_log: t.sport_log.iter().filter_map(SportEntry::from_row).collect(),
            settings: Settings::from_rows(&t.settings),
        };
        d.foods.sort_by_key(|f| f.name.to_lowercase());
        d.activities.sort_by_key(|a| a.name.to_lowercase());
        d.food_log.sort_by_key(|e| e.at);
        d.sport_log.sort_by_key(|e| e.start);
        d
    }
    pub fn food(&self, id: &str) -> Option<&Food> {
        self.foods.iter().find(|f| f.id == id)
    }
    pub fn activity(&self, id: &str) -> Option<&Activity> {
        self.activities.iter().find(|a| a.id == id)
    }
    pub fn food_entries(&self, day: i64) -> impl Iterator<Item = &FoodEntry> {
        self.food_log.iter().filter(move |e| time::day_of(e.at) == day)
    }
    pub fn sport_entries(&self, day: i64) -> impl Iterator<Item = &SportEntry> {
        self.sport_log.iter().filter(move |e| time::day_of(e.start) == day)
    }
}

/// Up to `max` ids for the one-tap buttons: pinned first (by name), then the most logged in the 30 days
/// before `now`.
pub fn quick_ids<'a>(
    pinned: impl Iterator<Item = &'a str>,
    used: impl Iterator<Item = (&'a str, Min)>,
    exists: impl Fn(&str) -> bool,
    now: Min,
    max: usize,
) -> Vec<String> {
    let mut out: Vec<String> = pinned.map(String::from).collect();
    let mut counts: Vec<(String, usize, Min)> = Vec::new();
    for (id, at) in used {
        if id.is_empty() || at > now || at < now - 30 * time::DAY || !exists(id) {
            continue;
        }
        match counts.iter_mut().find(|c| c.0 == id) {
            Some(c) => {
                c.1 += 1;
                c.2 = c.2.max(at);
            }
            None => counts.push((id.to_string(), 1, at)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    for (id, _, _) in counts {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out.truncate(max);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(v: Value) -> Row {
        obj(v)
    }

    #[test]
    fn lenient_rows() {
        let f = Food::from_row(&row(json!({
            "id": "a", "name": "Rice", "unit": "g", "kcal": "130", "protein": 2.7, "carbs": "28,2",
            "fat": "", "fibre": null, "default_qty": 250, "pinned": "x"
        })))
        .unwrap();
        assert_eq!(f.per.kcal, 130.0);
        assert_eq!(f.per.carbs, 28.2);
        assert!(f.pinned);
        assert_eq!(f.nutr_for(250.0).kcal, 325.0);
        let egg = Food::from_row(&row(json!({"id":"e","name":"Egg","unit":"pc","kcal":75}))).unwrap();
        assert_eq!(egg.default_qty, 1.0);
        assert_eq!(egg.nutr_for(2.0).kcal, 150.0);
        assert!(Food::from_row(&row(json!({"id":"","name":"x"}))).is_none());
    }

    #[test]
    fn rows_roundtrip() {
        let e = FoodEntry {
            id: "1".into(),
            at: time::parse_dt("2026-12-01T08:00:00").unwrap(),
            food_id: "a".into(),
            food: "Rice".into(),
            qty: 250.0,
            unit: Unit::G,
            n: Nutr { kcal: 325.0, protein: 6.75, carbs: 70.5, fat: 0.0, fibre: 1.0 },
        };
        assert_eq!(FoodEntry::from_row(&e.to_row()).unwrap(), e);
        assert_eq!(text(&e.to_row(), "datetime"), "2026-12-01T08:00:00");
    }

    #[test]
    fn ops_apply() {
        let mut t = Tables::default();
        t.apply(&Op::put("foods", row(json!({"id":"a","name":"A","extra":"keep"}))));
        t.apply(&Op::put("foods", row(json!({"id":"a","name":"B"}))));
        assert_eq!(t.foods.len(), 1);
        assert_eq!(text(&t.foods[0], "name"), "B");
        assert_eq!(text(&t.foods[0], "extra"), "keep");
        let op = Op::put("settings", row(json!({"key":"sleep_ratio","value":"0.7"})));
        assert_eq!(op.id, "sleep_ratio");
        assert_eq!(Op::from_json(&op.to_json()), Some(op.clone()));
        t.apply(&op);
        t.apply(&Op::del("foods", "a"));
        assert!(t.foods.is_empty());
        assert_eq!(Settings::from_rows(&t.settings).sleep_ratio, 0.7);
    }

    #[test]
    fn quick_order() {
        let now = 100 * time::DAY;
        let used = vec![("b", now - 10), ("c", now - 20), ("c", now - 30), ("old", now - 40 * time::DAY), ("gone", now - 5)];
        let ids = quick_ids(["p"].into_iter(), used.into_iter(), |id| id != "gone", now, 3);
        assert_eq!(ids, vec!["p", "c", "b"]);
    }
}
