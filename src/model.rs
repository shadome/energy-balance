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

/// Rounds to at most three decimals (a MET worked out from a kcal per hour).
pub fn r3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn obj(v: Value) -> Row {
    match v {
        Value::Object(m) => m,
        _ => Row::new(),
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
/// How a food is counted: by weight (values per 100 g), or by the unit (values per unit, its weight unknown).
/// There is no volume: a liquid is weighed too (a label "per 100 ml" is read as per 100 g).
pub enum Unit {
    #[default]
    G,
    Pc,
}

/// The one name for a counted amount: a croissant, a slice, a bar, an egg is 1 unit.
pub const UNIT: &str = "unit";

impl Unit {
    pub fn parse(s: &str) -> Unit {
        match s.trim().to_ascii_lowercase().as_str() {
            "pc" | "pcs" | "piece" | "pieces" | "unit" | "units" | "u" | "portion" | "serving" => Unit::Pc,
            _ => Unit::G,
        }
    }
    pub fn code(self) -> &'static str {
        match self {
            Unit::G => "g",
            Unit::Pc => UNIT,
        }
    }
    /// What the nutrition values of a food refer to.
    pub fn basis(self) -> &'static str {
        match self {
            Unit::G => "100 g",
            Unit::Pc => UNIT,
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
        measure_label(qty, self.code())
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

/// What the app follows of a food: energy, protein and fibre (grams). The sheet may also have carbs and
/// fat columns: the app neither shows, asks for nor writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Nutr {
    pub kcal: f64,
    pub protein: f64,
    pub fibre: f64,
}

pub const NUTR_KEYS: [&str; 3] = ["kcal", "protein", "fibre"];

/// Columns of `foods` and `food_log` the app leaves alone: dropped when the sheet is read.
pub const UNUSED_COLS: [&str; 2] = ["carbs", "fat"];

impl Nutr {
    pub fn scale(self, f: f64) -> Nutr {
        Nutr { kcal: self.kcal * f, protein: self.protein * f, fibre: self.fibre * f }
    }
    pub fn get(&self, i: usize) -> f64 {
        [self.kcal, self.protein, self.fibre][i]
    }
    pub fn set(&mut self, i: usize, v: f64) {
        match i {
            0 => self.kcal = v,
            1 => self.protein = v,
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
        Nutr { kcal: self.kcal + o.kcal, protein: self.protein + o.protein, fibre: self.fibre + o.fibre }
    }
}

impl AddAssign for Nutr {
    fn add_assign(&mut self, o: Nutr) {
        *self = *self + o;
    }
}

/// A food of the dictionary. `per` is per 100 g, or per unit.
#[derive(Clone, Debug, PartialEq)]
pub struct Food {
    pub id: String,
    pub name: String,
    /// What `per` is for: 100 g, or one unit (when its weight is unknown).
    pub unit: Unit,
    pub per: Nutr,
    /// For a food counted by weight: what one unit weighs (a croissant, a slice), 0 when it has none.
    pub unit_g: f64,
    /// The usual quantity, in units when `default_units` (and the food has units), else in grams.
    pub default_qty: f64,
    pub default_units: bool,
    pub pinned: bool,
    pub barcode: String,
    /// What kind of food it is, to browse the Add window by: "proteins", "pastries", "home cooked"…
    /// Free words, lowercase, several allowed; the set is whatever the foods carry (see `Data::food_tags`).
    pub tags: Vec<String>,
}

/// Tags as written in the sheet ("Proteins, home cooked"): trimmed, lowercase, without repeats.
pub fn parse_tags(s: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for t in s.split([',', ';']) {
        let t = t.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
        if !t.is_empty() && !v.contains(&t) {
            v.push(t);
        }
    }
    v
}

/// A tag as shown: "home cooked" → "Home cooked".
pub fn tag_label(t: &str) -> String {
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The tags field with `tag` added, or taken out when it was there.
pub fn toggle_tag(list: &str, tag: &str) -> String {
    let mut v = parse_tags(list);
    let tag = tag.trim().to_lowercase();
    match v.iter().position(|t| *t == tag) {
        Some(i) => {
            v.remove(i);
        }
        None if !tag.is_empty() => v.push(tag),
        None => {}
    }
    v.join(", ")
}

/// How a quantity is counted in the log: "g", or "unit" for anything counted (older rows say "pc",
/// "piece", "slice"…). Millilitres count as grams.
pub fn norm_measure(s: &str) -> String {
    match s.trim().to_lowercase().as_str() {
        "" | "g" | "gram" | "grams" | "gr" | "ml" | "millilitre" | "millilitres" | "milliliter" | "milliliters" => "g".into(),
        _ => UNIT.into(),
    }
}

/// "250 g", or "×2" for units.
pub fn measure_label(qty: f64, measure: &str) -> String {
    let q = fmt_qty(qty);
    if norm_measure(measure) == "g" {
        format!("{q} g")
    } else {
        format!("×{q}")
    }
}

impl Food {
    pub fn from_row(r: &Row) -> Option<Food> {
        let name = text(r, "name");
        let id = text(r, "id");
        if name.is_empty() || id.is_empty() {
            return None;
        }
        let unit = Unit::parse(&text(r, "unit"));
        let unit_g = if unit == Unit::G { num(r, "unit_g").max(0.0) } else { 0.0 };
        let dq = num(r, "default_qty");
        // `default_portion` says "unit" when the usual amount is counted (older rows name a portion).
        let default_units = unit == Unit::Pc || (unit_g > 0.0 && !text(r, "default_portion").is_empty());
        Some(Food {
            id,
            name,
            unit,
            per: Nutr::read(r),
            unit_g,
            default_qty: if dq > 0.0 { dq } else if default_units { 1.0 } else { 100.0 },
            default_units,
            pinned: flag(r, "pinned"),
            barcode: text(r, "barcode"),
            tags: parse_tags(&text(r, "tags")),
        })
    }
    pub fn to_row(&self) -> Row {
        let mut r = obj(json!({
            "id": self.id, "name": self.name, "unit": self.unit.code(), "default_qty": r2(self.default_qty),
            "default_portion": if self.default_units && self.unit == Unit::G { UNIT } else { "" },
            "unit_g": if self.unit == Unit::G && self.unit_g > 0.0 { json!(r2(self.unit_g)) } else { json!("") },
            "pinned": pin(self.pinned), "barcode": self.barcode, "tags": self.tags.join(", "),
        }));
        self.per.write(&mut r);
        r
    }
    /// How much of the food's basis one `measure` is: 1 g of a food in grams, the weight of a unit, 1 unit
    /// of a food per unit; None when it cannot be counted that way.
    pub fn size_of(&self, measure: &str) -> Option<f64> {
        match (self.unit, norm_measure(measure).as_str()) {
            (Unit::G, "g") | (Unit::Pc, UNIT) => Some(1.0),
            (Unit::G, _) if self.unit_g > 0.0 => Some(self.unit_g),
            _ => None,
        }
    }
    /// The ways to count this food: grams, units, or both.
    pub fn measures(&self) -> Vec<String> {
        match self.unit {
            Unit::Pc => vec![UNIT.into()],
            Unit::G if self.unit_g > 0.0 => vec!["g".into(), UNIT.into()],
            Unit::G => vec!["g".into()],
        }
    }
    /// The usual quantity and how it is counted (a usual count in units of a food that lost its unit weight
    /// falls back to 100 g).
    pub fn default_amount(&self) -> (f64, String) {
        match self.size_of(UNIT) {
            Some(_) if self.default_units => (self.default_qty, UNIT.into()),
            None if self.default_units => (100.0, "g".into()),
            _ => (self.default_qty, "g".into()),
        }
    }
    pub fn nutr_for(&self, qty: f64, measure: &str) -> Nutr {
        let amount = qty * self.size_of(measure).unwrap_or(1.0);
        self.per.scale(self.unit.factor(amount))
    }
}

/// An activity of the dictionary. `kcal_per_hour` is the total burnt, basal included: the only rate shown or asked.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub id: String,
    pub name: String,
    pub kcal_per_hour: f64,
    /// Intensity as a multiple of resting energy (MET): `kcal_per_hour` ÷ the weight it was set at, never shown.
    /// It lets the kcal per hour follow the weight set in ⚙. 0 on a row from before (the sheet's `met` blank).
    pub met: f64,
    pub default_min: f64,
    pub pinned: bool,
    /// One of `sport_icons::ICONS`, or empty for none.
    pub icon: String,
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
            met: num(r, "met").max(0.0),
            default_min: if dm > 0.0 { dm } else { 60.0 },
            pinned: flag(r, "pinned"),
            icon: text(r, "icon"),
        })
    }
    pub fn to_row(&self) -> Row {
        obj(json!({
            "id": self.id, "name": self.name, "kcal_per_hour": r2(self.kcal_per_hour),
            "met": if self.met > 0.0 { json!(r3(self.met)) } else { json!("") },
            "default_min": r2(self.default_min), "pinned": pin(self.pinned), "icon": self.icon,
        }))
    }
    /// The MET of `kcal_per_hour` at `weight` kg.
    pub fn met_of(kcal_per_hour: f64, weight: f64) -> f64 {
        if weight > 0.0 { r3(kcal_per_hour / weight) } else { 0.0 }
    }
    /// The activity after a weight change from `from` to `to` kg: MET × the new weight. One without a MET yet gets
    /// the MET of its rate at the old weight, so every activity follows the weight.
    pub fn at_weight(&self, from: f64, to: f64) -> Activity {
        let met = if self.met > 0.0 { self.met } else { Activity::met_of(self.kcal_per_hour, from) };
        if met <= 0.0 || to <= 0.0 {
            return self.clone();
        }
        Activity { kcal_per_hour: (met * to).round(), met, ..self.clone() }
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
    /// "g" or "unit".
    pub unit: String,
    /// A portion smaller or bigger than usual, already in `n`; only for a count of units.
    pub size: Vary,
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
            unit: norm_measure(&text(r, "unit")),
            size: Vary::parse(&text(r, "size")),
            n: Nutr::read(r),
        })
    }
    pub fn to_row(&self) -> Row {
        let mut r = obj(json!({
            "id": self.id, "datetime": time::fmt_dt(self.at), "food_id": self.food_id, "food": self.food,
            "quantity": r2(self.qty), "unit": self.unit, "size": self.size.code(),
        }));
        self.n.write(&mut r);
        r
    }
    pub fn is_one_off(&self) -> bool {
        self.food_id.is_empty()
    }
}

/// A sport session or a portion next to the average: 20 % less, the average, or 20 % more. A session felt
/// easier or harder; a meal counted in units was smaller or bigger than its usual size.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Vary {
    Low,
    #[default]
    Normal,
    High,
}

impl Vary {
    pub const ALL: [Vary; 3] = [Vary::Low, Vary::Normal, Vary::High];
    pub fn factor(self) -> f64 {
        match self {
            Vary::Low => 0.8,
            Vary::Normal => 1.0,
            Vary::High => 1.2,
        }
    }
    /// As kept in `sport_log.intensity` and `food_log.size`: "low", "high", or empty.
    pub fn code(self) -> &'static str {
        match self {
            Vary::Low => "low",
            Vary::Normal => "",
            Vary::High => "high",
        }
    }
    pub fn parse(s: &str) -> Vary {
        match s.trim().to_lowercase().as_str() {
            "low" => Vary::Low,
            "high" => Vary::High,
            _ => Vary::Normal,
        }
    }
    /// "−20 %", "" or "+20 %".
    pub fn pct(self) -> &'static str {
        match self {
            Vary::Low => "−20 %",
            Vary::Normal => "",
            Vary::High => "+20 %",
        }
    }
}

/// A session of sport. `kcal` is the total burnt during it, basal included, `intensity` already applied.
#[derive(Clone, Debug, PartialEq)]
pub struct SportEntry {
    pub id: String,
    pub start: Min,
    pub minutes: f64,
    pub activity_id: String,
    pub activity: String,
    pub kcal: f64,
    pub intensity: Vary,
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
            intensity: Vary::parse(&text(r, "intensity")),
        })
    }
    pub fn to_row(&self) -> Row {
        obj(json!({
            "id": self.id, "start": time::fmt_dt(self.start), "minutes": r2(self.minutes),
            "activity_id": self.activity_id, "activity": self.activity, "kcal": r2(self.kcal),
            "intensity": self.intensity.code(),
        }))
    }
    pub fn end(&self) -> Min {
        self.start + self.minutes.round() as Min
    }
}

/// How active a day is without its sport (which is logged on its own): the factor applied to the resting
/// rate, and what it means. Lower than the usual tables, which count exercise in.
pub const DAILY_LEVELS: [(f64, &str); 4] = [
    (1.2, "Mostly sitting: desk job, car"),
    (1.375, "Some walking: desk job, walking or cycling to places"),
    (1.55, "On your feet much of the day: teaching, shop, nursing"),
    (1.725, "Physical work: building, farming, moving"),
];

/// Energy settings, kept in the `settings` tab as key/value rows.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// Energy burnt on a day without sport, kcal: `maintenance_set`, else the estimate, else 2200.
    pub maintenance: f64,
    /// Maintenance typed in ⚙, or None to use the estimate from the profile below.
    pub maintenance_set: Option<f64>,
    /// Body weight, kg: for the estimate and for activities with a MET.
    pub weight: f64,
    /// Height in cm, age in years (0 when not given), and "m", "f" or "" (for the estimate's formula).
    pub height: f64,
    pub age: f64,
    pub sex: String,
    /// Daily-life activity factor, one of `DAILY_LEVELS`.
    pub daily: f64,
    /// Sleep window, minutes after midnight.
    pub sleep_from: i64,
    pub sleep_to: i64,
    /// How much an hour asleep burns compared with an hour awake.
    pub sleep_ratio: f64,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            maintenance: 2200.0,
            maintenance_set: None,
            weight: 75.0,
            height: 0.0,
            age: 0.0,
            sex: String::new(),
            daily: 1.375,
            sleep_from: 60,
            sleep_to: 540,
            sleep_ratio: 0.65,
        }
    }
}

pub const SETTING_KEYS: [&str; 9] =
    ["maintenance_kcal", "weight_kg", "height_cm", "age", "sex", "daily_activity", "sleep_from", "sleep_to", "sleep_ratio"];

impl Settings {
    pub fn from_rows(rows: &[Row]) -> Settings {
        let mut s = Settings::default();
        let pos = |v: &str| parse_num(v).filter(|v| *v > 0.0);
        for r in rows {
            let v = text(r, "value");
            match text(r, "key").as_str() {
                "maintenance_kcal" => s.maintenance_set = pos(&v),
                "weight_kg" => s.weight = pos(&v).unwrap_or(s.weight),
                "height_cm" => s.height = pos(&v).unwrap_or(0.0),
                "age" => s.age = pos(&v).unwrap_or(0.0),
                "sex" => s.sex = norm_sex(&v),
                "daily_activity" => s.daily = pos(&v).filter(|v| *v >= 1.0 && *v <= 2.5).unwrap_or(s.daily),
                "sleep_from" => s.sleep_from = time::parse_hm(&v).unwrap_or(s.sleep_from),
                "sleep_to" => s.sleep_to = time::parse_hm(&v).unwrap_or(s.sleep_to),
                "sleep_ratio" => s.sleep_ratio = parse_num(&v).filter(|v| *v > 0.0 && *v <= 2.0).unwrap_or(s.sleep_ratio),
                _ => {}
            }
        }
        s.settle();
        s
    }
    /// Works out `maintenance` from what is set.
    pub fn settle(&mut self) {
        self.maintenance = self.maintenance_set.or_else(|| self.estimate()).unwrap_or(2200.0);
    }
    /// Resting energy (Mifflin–St Jeor) × the daily-life factor, to the nearest 10 kcal; None until the
    /// weight, height, age and sex are known.
    pub fn estimate(&self) -> Option<f64> {
        let s = match self.sex.as_str() {
            "m" => 5.0,
            "f" => -161.0,
            _ => return None,
        };
        if self.weight <= 0.0 || self.height <= 0.0 || self.age <= 0.0 {
            return None;
        }
        Some(((10.0 * self.weight + 6.25 * self.height - 5.0 * self.age + s) * self.daily / 10.0).round() * 10.0)
    }
    /// Resting energy alone (what the body burns lying still), when the estimate is possible.
    pub fn resting(&self) -> Option<f64> {
        self.estimate().map(|e| e / self.daily)
    }
    pub fn value_of(&self, key: &str) -> String {
        let opt = |v: f64| if v > 0.0 { fmt_qty(v) } else { String::new() };
        match key {
            "maintenance_kcal" => self.maintenance_set.map(fmt_qty).unwrap_or_else(|| "auto".into()),
            "weight_kg" => fmt_qty(self.weight),
            "height_cm" => opt(self.height),
            "age" => opt(self.age),
            "sex" => self.sex.clone(),
            "daily_activity" => self.daily.to_string(), // 1.375: more decimals than fmt_qty keeps
            "sleep_from" => time::fmt_hm(self.sleep_from),
            "sleep_to" => time::fmt_hm(self.sleep_to),
            _ => fmt_qty(self.sleep_ratio),
        }
    }
    pub fn row(&self, key: &str) -> Row {
        obj(json!({ "key": key, "value": self.value_of(key) }))
    }
}

/// "m", "f" or "" from what may be typed in the sheet.
pub fn norm_sex(v: &str) -> String {
    match v.trim().to_lowercase().as_str() {
        "m" | "male" | "man" | "h" | "homme" => "m".into(),
        "f" | "female" | "woman" | "femme" => "f".into(),
        _ => String::new(),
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
        let lean = |rows: Vec<Row>| -> Vec<Row> {
            rows.into_iter()
                .map(|mut r| {
                    for c in UNUSED_COLS {
                        r.remove(c);
                    }
                    r
                })
                .collect()
        };
        Tables {
            foods: lean(rows_of(v.get("foods"))),
            activities: rows_of(v.get("activities")),
            food_log: lean(rows_of(v.get("food_log"))),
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
    /// Every tag the foods carry, A→Z, with how many foods carry it.
    pub fn food_tags(&self) -> Vec<(String, usize)> {
        let mut m: std::collections::BTreeMap<&str, usize> = Default::default();
        for t in self.foods.iter().flat_map(|f| f.tags.iter()) {
            *m.entry(t.as_str()).or_default() += 1;
        }
        m.into_iter().map(|(t, n)| (t.to_string(), n)).collect()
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
        assert_eq!(f.per.protein, 2.7);
        assert!(!f.to_row().contains_key("carbs") && !f.to_row().contains_key("fat"), "carbs and fat are never written");
        let t = Tables::from_json(&json!({"foods": [{"id": "a", "name": "Rice", "kcal": 130, "carbs": 28, "fat": 0.3}]}));
        assert!(!t.foods[0].contains_key("carbs") && !t.foods[0].contains_key("fat"), "nor kept");
        assert!(f.pinned);
        assert_eq!(f.nutr_for(250.0, "g").kcal, 325.0);
        let egg = Food::from_row(&row(json!({"id":"e","name":"Egg","unit":"pc","kcal":75}))).unwrap();
        assert_eq!(egg.default_qty, 1.0);
        assert_eq!(egg.nutr_for(2.0, "pc").kcal, 150.0);
        assert_eq!(egg.measures(), vec!["unit"]);
        assert!(Food::from_row(&row(json!({"id":"","name":"x"}))).is_none());
    }

    #[test]
    fn tags() {
        assert_eq!(parse_tags(" Proteins,home  cooked;; proteins ,"), vec!["proteins", "home cooked"]);
        assert_eq!(tag_label("home cooked"), "Home cooked");
        assert_eq!(toggle_tag("proteins, snacks", "Snacks"), "proteins");
        assert_eq!(toggle_tag("proteins", "home cooked"), "proteins, home cooked");
        assert_eq!(toggle_tag("", ""), "");
        let f = Food::from_row(&row(json!({"id":"a","name":"Tofu","kcal":144,"tags":"Proteins, home cooked"}))).unwrap();
        assert_eq!(f.tags, vec!["proteins", "home cooked"]);
        assert_eq!(text(&f.to_row(), "tags"), "proteins, home cooked");
        let t = Tables::from_json(&json!({"foods": [
            {"id": "a", "name": "Tofu", "tags": "proteins, home cooked"},
            {"id": "b", "name": "Egg", "tags": "proteins"},
            {"id": "c", "name": "Jam"},
        ]}));
        let d = Data::from_tables(&t);
        assert_eq!(d.food_tags(), vec![("home cooked".to_string(), 1), ("proteins".to_string(), 2)]);
    }

    #[test]
    fn rows_roundtrip() {
        let e = FoodEntry {
            id: "1".into(),
            at: time::parse_dt("2026-12-01T08:00:00").unwrap(),
            food_id: "a".into(),
            food: "Rice".into(),
            qty: 250.0,
            unit: "g".into(),
            size: Vary::Normal,
            n: Nutr { kcal: 325.0, protein: 6.75, fibre: 1.0 },
        };
        assert_eq!(FoodEntry::from_row(&e.to_row()).unwrap(), e);
        let big = FoodEntry { unit: UNIT.into(), qty: 1.0, size: Vary::High, ..e.clone() };
        assert_eq!(text(&big.to_row(), "size"), "high");
        assert_eq!(FoodEntry::from_row(&big.to_row()).unwrap(), big);
        assert_eq!(text(&e.to_row(), "datetime"), "2026-12-01T08:00:00");
    }

    #[test]
    fn units() {
        let mut t = Tables::default();
        t.foods.push(row(json!({"id":"b","name":"Croissant","unit":"g","kcal":420,"protein":8,"default_qty":2,"default_portion":"croissant","unit_g":55})));
        t.foods.push(row(json!({"id":"e","name":"Egg","unit":"pc","kcal":72,"default_qty":2})));
        t.foods.push(row(json!({"id":"m","name":"Milk","unit":"ml","kcal":46,"default_qty":200})));
        t.foods.push(row(json!({"id":"x","name":"Jam","unit":"g","kcal":250,"default_portion":"spoon"})));
        let d = Data::from_tables(&t);
        let b = d.food("b").unwrap();
        assert_eq!(b.measures(), vec!["g", "unit"]);
        assert_eq!(b.default_amount(), (2.0, "unit".to_string()));
        assert!((b.nutr_for(1.0, "unit").kcal - 231.0).abs() < 1e-9);
        assert_eq!(b.nutr_for(100.0, "g").kcal, 420.0);
        assert_eq!(text(&b.to_row(), "default_portion"), "unit");
        let e = d.food("e").unwrap();
        assert_eq!((e.unit.code(), e.measures(), e.default_amount()), ("unit", vec!["unit".to_string()], (2.0, "unit".to_string())));
        assert_eq!(e.size_of("g"), None);
        assert_eq!(d.food("m").unwrap().unit, Unit::G, "millilitres are grams");
        // A usual count in units without a unit weight falls back to 100 g.
        assert_eq!(d.food("x").unwrap().default_amount(), (100.0, "g".to_string()));
        assert_eq!(measure_label(2.0, "unit"), "×2");
        assert_eq!(measure_label(250.0, "g"), "250 g");
        // Older log rows: "pc", portion names and millilitres read back as units and grams.
        for (u, m) in [("Slice", "unit"), ("PC", "unit"), ("piece", "unit"), ("ml", "g"), ("", "g")] {
            let e = FoodEntry::from_row(&row(json!({"id":"1","datetime":"2026-12-01T08:00:00","food":"B","quantity":2,"unit":u,"kcal":1}))).unwrap();
            assert_eq!(e.unit, m, "{u}");
        }
    }

    #[test]
    fn maintenance_estimate() {
        let rows = |kv: &[(&str, &str)]| kv.iter().map(|(k, v)| row(json!({"key": k, "value": v}))).collect::<Vec<_>>();
        let s = Settings::from_rows(&rows(&[("maintenance_kcal", "auto"), ("weight_kg", "70")]));
        assert_eq!((s.maintenance, s.maintenance_set, s.weight), (2200.0, None, 70.0), "no estimate without the profile");
        // Mifflin–St Jeor, man, 70 kg, 178 cm, 35 y: 10×70 + 6.25×178 − 5×35 + 5 = 1642.5; × 1.375 ≈ 2260.
        let s = Settings::from_rows(&rows(&[("maintenance_kcal", ""), ("weight_kg", "70"), ("height_cm", "178"), ("age", "35"), ("sex", "Homme"), ("daily_activity", "1.375")]));
        assert_eq!((s.sex.as_str(), s.estimate(), s.maintenance), ("m", Some(2260.0), 2260.0));
        assert_eq!(s.value_of("maintenance_kcal"), "auto");
        let s = Settings::from_rows(&rows(&[("maintenance_kcal", "2450"), ("weight_kg", "62"), ("height_cm", "165"), ("age", "40"), ("sex", "f"), ("daily_activity", "1.2")]));
        // Woman: 620 + 1031.25 − 200 − 161 = 1290.25; × 1.2 ≈ 1550; a typed maintenance wins.
        assert_eq!((s.estimate(), s.maintenance), (Some(1550.0), 2450.0));
        let a = Activity::from_row(&row(json!({"id":"a","name":"Run","kcal_per_hour":735,"met":9.8}))).unwrap();
        assert_eq!((a.at_weight(75.0, 70.0).kcal_per_hour, a.at_weight(70.0, 75.0).kcal_per_hour), (686.0, 735.0));
        // A rate typed before (no MET) follows the weight too, and gets the MET of its rate.
        let w = Activity::from_row(&row(json!({"id":"w","name":"Watch","kcal_per_hour":610,"met":""}))).unwrap();
        let w2 = w.at_weight(70.0, 75.0);
        assert_eq!((w2.met, w2.kcal_per_hour), (8.714, 654.0));
        assert_eq!(w2.to_row()["met"], json!(8.714));
        assert_eq!(Activity::met_of(333.0, 95.0), 3.505);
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
