//! Everything the app knows and every change it can make, free of any browser code so it can be tested.
//! Changes go through `commit`: applied to the local tables at once, queued in `outbox` for the sheet.

use crate::energy;
use crate::model::*;
use crate::off::OffItem;
use crate::time::{self, Min, DAY};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Day,
    Month,
    Foods,
    Sport,
    Settings,
}

impl Tab {
    pub fn parse(s: &str) -> Option<Tab> {
        Some(match s {
            "day" => Tab::Day,
            "month" => Tab::Month,
            "foods" => Tab::Foods,
            "sport" => Tab::Sport,
            "settings" => Tab::Settings,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dlg {
    /// A logged food. `id: None` logs `food_id` anew.
    Entry { id: Option<String>, food_id: String },
    /// A one-off food typed in with its totals.
    OneOff { id: Option<String>, name: String },
    /// A sport session; `activity_id` empty for an ad-hoc one.
    Sport { id: Option<String>, activity_id: String },
    /// A dictionary food. `then_log` adds it to the day once saved.
    Food { id: Option<String>, prefill: Option<OffItem>, then_log: bool },
    Activity { id: Option<String> },
    /// Barcode scanner. `then_log` adds the food to the day.
    Scan { then_log: bool },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Toast {
    pub seq: u32,
    pub text: String,
    pub undo: Vec<Op>,
    pub edit: Option<Dlg>,
}

/// Values of the open dialog's fields, by element id (checkboxes: "1" or "").
pub type Form = BTreeMap<String, String>;

/// A change the browser layer makes to an open dialog without redrawing it.
#[derive(Clone, Debug, PartialEq)]
pub enum Live {
    Value(&'static str, String),
    Html(&'static str, String),
}

pub struct State {
    pub tables: Tables,
    pub data: Data,
    pub outbox: Vec<Op>,
    pub url: String,
    pub key: String,
    /// Claude API key and model for reading label photos; kept on this phone only.
    pub ai_key: String,
    pub ai_model: String,
    pub tab: Tab,
    pub day: i64,
    pub month: (i64, u32),
    pub now: Min,
    pub busy: bool,
    pub error: Option<String>,
    pub last_sync: Option<Min>,
    pub food_q: String,
    pub dict_q: String,
    pub act_q: String,
    pub toast: Option<Toast>,
    pub dlg: Option<Dlg>,
    /// Fields the person has typed into since the dialog opened; prefills leave them alone.
    pub dirty: BTreeSet<String>,
    pub off: Vec<OffItem>,
    pub off_msg: String,
    idgen: Box<dyn FnMut() -> String>,
}

fn f(form: &Form, k: &str) -> String {
    form.get(k).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn fnum(form: &Form, k: &str) -> Result<f64, String> {
    let s = f(form, k);
    if s.is_empty() {
        return Ok(0.0);
    }
    parse_num(&s).filter(|v| *v >= 0.0).ok_or_else(|| format!("“{s}” is not a number"))
}

fn fat(form: &Form) -> Result<Min, String> {
    let d = time::parse_date(&f(form, "f-date")).ok_or("Pick a date")?;
    let t = time::parse_hm(&f(form, "f-time")).ok_or("Pick a time")?;
    Ok(d * DAY + t)
}

fn fnutr(form: &Form) -> Result<Nutr, String> {
    let mut n = Nutr::default();
    for (i, k) in NUTR_KEYS.iter().enumerate() {
        n.set(i, fnum(form, &format!("f-{k}"))?);
    }
    Ok(n)
}

impl State {
    pub fn new(now: Min, idgen: Box<dyn FnMut() -> String>) -> State {
        let day = time::day_of(now);
        let (y, m, _) = time::civil_from_days(day);
        State {
            tables: Tables::default(),
            data: Data::default(),
            outbox: Vec::new(),
            url: String::new(),
            key: String::new(),
            ai_key: String::new(),
            ai_model: crate::label::DEFAULT_MODEL.into(),
            tab: Tab::Day,
            day,
            month: (y, m),
            now,
            busy: false,
            error: None,
            last_sync: None,
            food_q: String::new(),
            dict_q: String::new(),
            act_q: String::new(),
            toast: None,
            dlg: None,
            dirty: BTreeSet::new(),
            off: Vec::new(),
            off_msg: String::new(),
            idgen,
        }
    }

    pub fn new_id(&mut self) -> String {
        (self.idgen)()
    }

    pub fn today(&self) -> i64 {
        time::day_of(self.now)
    }

    /// "Now" on the day being viewed: the current time, or the same clock time on another day.
    pub fn view_now(&self) -> Min {
        if self.day == self.today() {
            self.now
        } else {
            time::same_time_on(self.day, self.now)
        }
    }

    pub fn refresh(&mut self) {
        self.data = Data::from_tables(&self.tables);
    }

    /// Replaces the tables with what the sheet holds, then replays the changes not sent yet.
    pub fn pulled(&mut self, t: Tables) {
        self.tables = t;
        for op in &self.outbox {
            self.tables.apply(op);
        }
        self.refresh();
    }

    /// Applies changes locally and queues them. Returns the changes that undo them.
    pub fn commit(&mut self, ops: Vec<Op>) -> Vec<Op> {
        let mut undo = Vec::new();
        for op in ops {
            let col = id_col(&op.table);
            let old = self
                .tables
                .table_mut(&op.table)
                .and_then(|rows| rows.iter().find(|r| text(r, col) == op.id).cloned());
            undo.push(match old {
                Some(r) => Op::put(&op.table, r),
                None => Op::del(&op.table, &op.id),
            });
            self.tables.apply(&op);
            self.outbox.push(op);
        }
        undo.reverse();
        self.refresh();
        undo
    }

    fn toast(&mut self, text: String, undo: Vec<Op>, edit: Option<Dlg>) {
        let seq = self.toast.as_ref().map(|t| t.seq + 1).unwrap_or(1);
        self.toast = Some(Toast { seq, text, undo, edit });
    }

    pub fn undo(&mut self) {
        if let Some(t) = self.toast.take() {
            self.commit(t.undo);
        }
    }

    // ---------- Quick buttons and search ----------

    pub fn quick_foods(&self) -> Vec<&Food> {
        let d = &self.data;
        let ids = quick_ids(
            d.foods.iter().filter(|f| f.pinned).map(|f| f.id.as_str()),
            d.food_log.iter().map(|e| (e.food_id.as_str(), e.at)),
            |id| d.food(id).is_some(),
            self.now,
            15,
        );
        ids.iter().filter_map(|id| d.food(id)).collect()
    }

    pub fn quick_activities(&self) -> Vec<&Activity> {
        let d = &self.data;
        let ids = quick_ids(
            d.activities.iter().filter(|a| a.pinned).map(|a| a.id.as_str()),
            d.sport_log.iter().map(|e| (e.activity_id.as_str(), e.start)),
            |id| d.activity(id).is_some(),
            self.now,
            9,
        );
        ids.iter().filter_map(|id| d.activity(id)).collect()
    }

    pub fn search_foods(&self, q: &str) -> Vec<&Food> {
        let words: Vec<String> = q.split_whitespace().map(|w| w.to_lowercase()).collect();
        self.data
            .foods
            .iter()
            .filter(|f| {
                let n = f.name.to_lowercase();
                words.iter().all(|w| n.contains(w.as_str()))
            })
            .collect()
    }

    pub fn search_activities(&self, q: &str) -> Vec<&Activity> {
        let q = q.trim().to_lowercase();
        self.data.activities.iter().filter(|a| a.name.to_lowercase().contains(&q)).collect()
    }

    // ---------- Logging ----------

    fn log_food(&mut self, food: &Food, qty: f64, at: Min) -> (FoodEntry, Vec<Op>) {
        let e = FoodEntry {
            id: self.new_id(),
            at,
            food_id: food.id.clone(),
            food: food.name.clone(),
            qty,
            unit: food.unit,
            n: food.nutr_for(qty),
        };
        let undo = self.commit(vec![Op::put("food_log", e.to_row())]);
        (e, undo)
    }

    /// One tap on a food: its usual quantity, now (on the viewed day).
    pub fn quick_food(&mut self, food_id: &str) {
        let Some(food) = self.data.food(food_id).cloned() else { return };
        let (e, undo) = self.log_food(&food, food.default_qty, self.view_now());
        let text = format!("{} {} · {} kcal", food.name, food.unit.qty_label(e.qty), crate::html::kc(e.n.kcal));
        self.toast(text, undo, Some(Dlg::Entry { id: Some(e.id), food_id: food.id }));
    }

    /// A scanned barcode: logs the matching food, or says which product to create.
    pub fn food_by_barcode(&self, code: &str) -> Option<&Food> {
        let code = code.trim();
        self.data.foods.iter().find(|f| !f.barcode.is_empty() && f.barcode == code)
    }

    // ---------- Dictionary ----------

    pub fn toggle_pin_food(&mut self, id: &str) {
        if let Some(mut f) = self.data.food(id).cloned() {
            f.pinned = !f.pinned;
            self.commit(vec![Op::put("foods", f.to_row())]);
        }
    }

    pub fn toggle_pin_activity(&mut self, id: &str) {
        if let Some(mut a) = self.data.activity(id).cloned() {
            a.pinned = !a.pinned;
            self.commit(vec![Op::put("activities", a.to_row())]);
        }
    }

    pub fn save_settings(&mut self, form: &Form) -> Result<(), String> {
        let m = fnum(form, "s-maint")?;
        if m < 500.0 {
            return Err("Maintenance looks too low".into());
        }
        let from = time::parse_hm(&f(form, "s-from")).ok_or("Sleep start: HH:MM")?;
        let to = time::parse_hm(&f(form, "s-to")).ok_or("Sleep end: HH:MM")?;
        let ratio = fnum(form, "s-ratio")?;
        if !(0.2..=1.5).contains(&ratio) {
            return Err("Sleep ratio: between 0.2 and 1.5".into());
        }
        let s = Settings { maintenance: m, sleep_from: from, sleep_to: to, sleep_ratio: ratio };
        let ops = SETTING_KEYS
            .iter()
            .filter(|k| s.value_of(k) != self.data.settings.value_of(k) || !self.tables.settings.iter().any(|r| text(r, "key") == **k))
            .map(|k| Op::put("settings", s.row(k)))
            .collect::<Vec<_>>();
        if !ops.is_empty() {
            self.commit(ops);
        }
        Ok(())
    }

    // ---------- Dialogs ----------

    pub fn open(&mut self, d: Dlg) {
        self.dirty.clear();
        self.off.clear();
        self.off_msg.clear();
        if let Dlg::Sport { id: Some(_), .. } = d {
            // An existing session keeps its times and kcal as they are.
            for k in ["f-date", "f-time", "f-kcal"] {
                self.dirty.insert(k.into());
            }
        }
        self.dlg = Some(d);
    }

    pub fn close(&mut self) {
        self.dlg = None;
        self.dirty.clear();
        self.off.clear();
    }

    /// Start of a new sport session that ends now (on the viewed day).
    pub fn sport_start_for(&self, minutes: f64) -> Min {
        self.view_now() - minutes.round() as Min
    }

    /// Reacts to typing in the open dialog: keeps derived fields in step until the person edits them.
    pub fn live(&mut self, form: &Form, field: &str) -> Vec<Live> {
        self.dirty.insert(field.to_string());
        let mut out = Vec::new();
        match self.dlg.clone() {
            Some(Dlg::Sport { activity_id, .. }) if field == "f-min" => {
                let Ok(min) = fnum(form, "f-min") else { return out };
                if !self.dirty.contains("f-time") && !self.dirty.contains("f-date") {
                    let s = self.sport_start_for(min);
                    out.push(Live::Value("f-date", time::fmt_date(s.div_euclid(DAY))));
                    out.push(Live::Value("f-time", time::fmt_hm(s)));
                }
                if !self.dirty.contains("f-kcal") {
                    if let Some(a) = self.data.activity(&activity_id) {
                        out.push(Live::Value("f-kcal", crate::html::field_num(a.kcal_for(min).round(), false)));
                    }
                }
            }
            Some(Dlg::Entry { id, food_id }) if field == "f-qty" => {
                let qty = fnum(form, "f-qty").unwrap_or(0.0);
                if let Some(n) = self.entry_nutr(id.as_deref(), &food_id, qty) {
                    out.push(Live::Html("f-prev", crate::view::nutr_line(&n)));
                }
            }
            Some(Dlg::Food { .. }) if field == "f-unit" => {
                let u = Unit::parse(&f(form, "f-unit"));
                out.push(Live::Html("f-basis", format!("per {}", u.basis())));
                out.push(Live::Html("f-dqu", u.code().to_string()));
            }
            _ => {}
        }
        out
    }

    /// Totals for `qty` of a logged entry (rescaled from its own values) or of a dictionary food.
    pub fn entry_nutr(&self, id: Option<&str>, food_id: &str, qty: f64) -> Option<Nutr> {
        if let Some(e) = id.and_then(|id| self.data.food_log.iter().find(|e| e.id == id)) {
            if e.qty > 0.0 {
                return Some(e.n.scale(qty / e.qty));
            }
        }
        self.data.food(food_id).map(|f| f.nutr_for(qty))
    }

    /// Fills the open food dialog from an Open Food Facts result.
    pub fn off_fill(&self, i: usize) -> Vec<Live> {
        self.off.get(i).map(item_fill).unwrap_or_default()
    }

    /// Saves the open dialog. Ok(true) closes it.
    pub fn save(&mut self, form: &Form) -> Result<bool, String> {
        let Some(d) = self.dlg.clone() else { return Ok(true) };
        match d {
            Dlg::Entry { id, food_id } => {
                let qty = fnum(form, "f-qty")?;
                if qty <= 0.0 {
                    return Err("Quantity?".into());
                }
                let at = fat(form)?;
                let n = self.entry_nutr(id.as_deref(), &food_id, qty).ok_or("This food is no longer in the list")?;
                let e = match id.as_deref().and_then(|id| self.data.food_log.iter().find(|e| e.id == id)) {
                    Some(old) => FoodEntry { at, qty, n, ..old.clone() },
                    None => {
                        let food = self.data.food(&food_id).ok_or("This food is no longer in the list")?.clone();
                        FoodEntry {
                            id: self.new_id(),
                            at,
                            food_id: food.id.clone(),
                            food: food.name.clone(),
                            qty,
                            unit: food.unit,
                            n,
                        }
                    }
                };
                self.commit(vec![Op::put("food_log", e.to_row())]);
            }
            Dlg::OneOff { id, .. } => {
                let name = f(form, "f-name");
                if name.is_empty() {
                    return Err("Name?".into());
                }
                let at = fat(form)?;
                let n = fnutr(form)?;
                let mut ops = Vec::new();
                let old = id.as_deref().and_then(|id| self.data.food_log.iter().find(|e| e.id == id)).cloned();
                let mut e = FoodEntry {
                    id: old.as_ref().map(|o| o.id.clone()).unwrap_or_else(|| self.new_id()),
                    at,
                    food_id: old.as_ref().map(|o| o.food_id.clone()).unwrap_or_default(),
                    food: name.clone(),
                    qty: 1.0,
                    unit: Unit::Pc,
                    n,
                };
                if f(form, "f-keep") == "1" {
                    let food = Food {
                        id: self.new_id(),
                        name,
                        unit: Unit::Pc,
                        per: n,
                        default_qty: 1.0,
                        pinned: false,
                        barcode: String::new(),
                    };
                    e.food_id = food.id.clone();
                    ops.push(Op::put("foods", food.to_row()));
                }
                ops.push(Op::put("food_log", e.to_row()));
                self.commit(ops);
            }
            Dlg::Sport { id, activity_id } => {
                let minutes = fnum(form, "f-min")?;
                if minutes <= 0.0 {
                    return Err("Duration?".into());
                }
                let start = fat(form)?;
                let act = self.data.activity(&activity_id).cloned();
                let kcal_s = f(form, "f-kcal");
                let kcal = if kcal_s.is_empty() {
                    act.as_ref().map(|a| a.kcal_for(minutes)).ok_or("Kcal?")?
                } else {
                    fnum(form, "f-kcal")?
                };
                let old = id.as_deref().and_then(|id| self.data.sport_log.iter().find(|e| e.id == id)).cloned();
                let typed = f(form, "f-name");
                let name = if !typed.is_empty() {
                    typed
                } else if let Some(o) = &old {
                    o.activity.clone()
                } else {
                    act.as_ref().map(|a| a.name.clone()).unwrap_or_default()
                };
                if name.is_empty() {
                    return Err("Name?".into());
                }
                let mut ops = Vec::new();
                let mut e = SportEntry {
                    id: old.as_ref().map(|o| o.id.clone()).unwrap_or_else(|| self.new_id()),
                    start,
                    minutes,
                    activity_id: old.as_ref().map(|o| o.activity_id.clone()).unwrap_or(activity_id),
                    activity: name.clone(),
                    kcal,
                };
                if f(form, "f-keep") == "1" && e.activity_id.is_empty() {
                    let a = Activity {
                        id: self.new_id(),
                        name,
                        kcal_per_hour: kcal * 60.0 / minutes,
                        default_min: minutes,
                        pinned: false,
                    };
                    e.activity_id = a.id.clone();
                    ops.push(Op::put("activities", a.to_row()));
                }
                ops.push(Op::put("sport_log", e.to_row()));
                self.commit(ops);
            }
            Dlg::Food { id, then_log, .. } => {
                let name = f(form, "f-name");
                if name.is_empty() {
                    return Err("Name?".into());
                }
                let unit = Unit::parse(&f(form, "f-unit"));
                let dq = fnum(form, "f-dq")?;
                let food = Food {
                    id: id.clone().unwrap_or_else(|| self.new_id()),
                    name,
                    unit,
                    per: fnutr(form)?,
                    default_qty: if dq > 0.0 { dq } else if unit == Unit::Pc { 1.0 } else { 100.0 },
                    pinned: f(form, "f-pin") == "1",
                    barcode: f(form, "f-barcode"),
                };
                self.commit(vec![Op::put("foods", food.to_row())]);
                if then_log {
                    self.close();
                    self.quick_food(&food.id);
                    return Ok(true);
                }
            }
            Dlg::Activity { id } => {
                let name = f(form, "f-name");
                if name.is_empty() {
                    return Err("Name?".into());
                }
                let dm = fnum(form, "f-dmin")?;
                let a = Activity {
                    id: id.clone().unwrap_or_else(|| self.new_id()),
                    name,
                    kcal_per_hour: fnum(form, "f-kph")?,
                    default_min: if dm > 0.0 { dm } else { 60.0 },
                    pinned: f(form, "f-pin") == "1",
                };
                self.commit(vec![Op::put("activities", a.to_row())]);
            }
            Dlg::Scan { .. } => {}
        }
        self.close();
        Ok(true)
    }

    /// Deletes what the open dialog shows, with an undo.
    pub fn delete(&mut self) {
        let Some(d) = self.dlg.clone() else { return };
        let (table, id, what) = match &d {
            Dlg::Entry { id: Some(id), .. } | Dlg::OneOff { id: Some(id), .. } => {
                ("food_log", id.clone(), self.data.food_log.iter().find(|e| &e.id == id).map(|e| e.food.clone()))
            }
            Dlg::Sport { id: Some(id), .. } => {
                ("sport_log", id.clone(), self.data.sport_log.iter().find(|e| &e.id == id).map(|e| e.activity.clone()))
            }
            Dlg::Food { id: Some(id), .. } => ("foods", id.clone(), self.data.food(id).map(|f| f.name.clone())),
            Dlg::Activity { id: Some(id) } => ("activities", id.clone(), self.data.activity(id).map(|a| a.name.clone())),
            _ => return,
        };
        let undo = self.commit(vec![Op::del(table, &id)]);
        self.close();
        self.toast(format!("Deleted {}", what.unwrap_or_default()), undo, None);
    }

    // ---------- Navigation ----------

    pub fn goto_day(&mut self, day: i64) {
        self.day = day;
        let (y, m, _) = time::civil_from_days(day);
        self.month = (y, m);
    }

    pub fn shift_month(&mut self, delta: i32) {
        let (mut y, mut m) = self.month;
        let idx = y * 12 + m as i64 - 1 + delta as i64;
        y = idx.div_euclid(12);
        m = (idx.rem_euclid(12) + 1) as u32;
        self.month = (y, m);
    }

    pub fn summary(&self, day: i64) -> energy::DaySummary {
        energy::summarize(&self.data, day, self.now)
    }
}

/// Form updates that fill the food dialog with a found food. An empty name or barcode leaves the field as it is.
pub fn item_fill(it: &OffItem) -> Vec<Live> {
    let mut v = vec![
        Live::Value("f-unit", it.unit.code().into()),
        Live::Html("f-basis", format!("per {}", it.unit.basis())),
        Live::Html("f-dqu", it.unit.code().into()),
    ];
    if !it.name.is_empty() {
        v.push(Live::Value("f-name", it.name.clone()));
    }
    if it.qty > 0.0 {
        v.push(Live::Value("f-dq", crate::html::field_num(r2(it.qty), false)));
    }
    let keys: [&'static str; 5] = ["f-kcal", "f-protein", "f-carbs", "f-fat", "f-fibre"];
    for (i, k) in keys.iter().enumerate() {
        v.push(Live::Value(k, crate::html::field_num(r2(it.per.get(i)), false)));
    }
    if !it.code.is_empty() {
        v.push(Live::Value("f-barcode", it.code.clone()));
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn state() -> State {
        let mut n = 0;
        let now = time::parse_dt("2026-12-01T12:00:00").unwrap();
        let mut s = State::new(
            now,
            Box::new(move || {
                n += 1;
                format!("id{n}")
            }),
        );
        let rice = json!({"id":"rice","name":"Rice","unit":"g","kcal":130,"protein":2.7,"carbs":28,"fat":0.3,"fibre":0.4,"default_qty":250,"pinned":"x"});
        let run = json!({"id":"run","name":"Run","kcal_per_hour":700,"default_min":45});
        let mut t = Tables::default();
        t.foods.push(rice.as_object().unwrap().clone());
        t.activities.push(run.as_object().unwrap().clone());
        s.pulled(t);
        s
    }

    fn form(kv: &[(&str, &str)]) -> Form {
        kv.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }

    #[test]
    fn quick_add_and_undo() {
        let mut s = state();
        s.quick_food("rice");
        assert_eq!(s.data.food_log.len(), 1);
        assert_eq!(s.data.food_log[0].n.kcal, 325.0);
        assert_eq!(s.data.food_log[0].at, s.now);
        assert_eq!(s.outbox.len(), 1);
        assert!(s.toast.as_ref().unwrap().text.contains("250 g"));
        s.undo();
        assert!(s.data.food_log.is_empty());
        assert_eq!(s.outbox.len(), 2);
        assert_eq!(s.outbox[1], Op::del("food_log", "id1"));
    }

    #[test]
    fn quick_on_past_day_uses_same_clock_time() {
        let mut s = state();
        s.goto_day(s.today() - 1);
        s.quick_food("rice");
        assert_eq!(time::fmt_dt(s.data.food_log[0].at), "2026-11-30T12:00:00");
    }

    #[test]
    fn edit_entry_rescales_snapshot() {
        let mut s = state();
        s.quick_food("rice");
        let id = s.data.food_log[0].id.clone();
        s.open(Dlg::Entry { id: Some(id.clone()), food_id: "rice".into() });
        s.save(&form(&[("f-qty", "100"), ("f-date", "2026-12-01"), ("f-time", "13:00")])).unwrap();
        let e = &s.data.food_log[0];
        assert_eq!(e.n.kcal, 130.0);
        assert_eq!(time::fmt_hm(e.at), "13:00");
        assert!(s.dlg.is_none());
    }

    #[test]
    fn sport_prefill_until_dirty() {
        let mut s = state();
        s.open(Dlg::Sport { id: None, activity_id: "run".into() });
        let lv = s.live(&form(&[("f-min", "30")]), "f-min");
        assert!(lv.contains(&Live::Value("f-time", "11:30".into())));
        assert!(lv.contains(&Live::Value("f-kcal", "350".into())));
        s.live(&form(&[]), "f-time");
        let lv = s.live(&form(&[("f-min", "60")]), "f-min");
        assert!(!lv.iter().any(|l| matches!(l, Live::Value("f-time", _))));
        assert!(lv.contains(&Live::Value("f-kcal", "700".into())));
        s.save(&form(&[("f-min", "60"), ("f-date", "2026-12-01"), ("f-time", "10:00"), ("f-kcal", "")])).unwrap();
        assert_eq!(s.data.sport_log[0].kcal, 700.0);
        assert_eq!(s.data.sport_log[0].activity, "Run");
    }

    #[test]
    fn one_off_kept_as_food() {
        let mut s = state();
        s.open(Dlg::OneOff { id: None, name: String::new() });
        assert!(s.save(&form(&[("f-name", ""), ("f-date", "2026-12-01"), ("f-time", "13:00")])).is_err());
        s.save(&form(&[("f-name", "Kebab"), ("f-date", "2026-12-01"), ("f-time", "13:00"), ("f-kcal", "900"), ("f-protein", "40"), ("f-keep", "1")]))
            .unwrap();
        assert_eq!(s.data.foods.len(), 2);
        let k = s.data.foods.iter().find(|f| f.name == "Kebab").unwrap();
        assert_eq!(k.unit, Unit::Pc);
        assert_eq!(s.data.food_log[0].food_id, k.id);
    }

    #[test]
    fn delete_and_settings() {
        let mut s = state();
        s.open(Dlg::Food { id: Some("rice".into()), prefill: None, then_log: false });
        s.delete();
        assert!(s.data.foods.is_empty());
        s.undo();
        assert_eq!(s.data.foods.len(), 1);
        s.save_settings(&form(&[("s-maint", "2400"), ("s-from", "00:30"), ("s-to", "08:30"), ("s-ratio", "0.6")])).unwrap();
        assert_eq!(s.data.settings.maintenance, 2400.0);
        assert_eq!(s.data.settings.sleep_from, 30);
        assert_eq!(s.tables.settings.len(), 4);
        // Pulling keeps changes not yet sent.
        s.pulled(Tables::default());
        assert_eq!(s.data.foods.len(), 1);
        assert_eq!(s.data.settings.maintenance, 2400.0);
    }
}
