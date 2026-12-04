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
    /// A logged food: only its time and quantity, the values follow. `id: None` logs `food_id` anew.
    Entry { id: Option<String>, food_id: String },
    /// A sport session: only its times, the kcal follow. `activity_id` is empty for an old ad-hoc one.
    Sport { id: Option<String>, activity_id: String },
    /// A dictionary food, with its values per 100 g or 100 ml. `then_log` adds it to the day once saved.
    Food { id: Option<String>, prefill: Option<OffItem>, then_log: bool },
    /// A dictionary activity, with its kcal per hour. `then_log` adds a session to the day once saved.
    Activity { id: Option<String>, then_log: bool },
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

/// Whether the browser offers to install the app (Settings, App).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Install {
    /// This browser never offers it from the page (Safari, Firefox).
    Unsupported,
    /// Not offered yet: the browser has not found the page installable.
    #[default]
    Waiting,
    /// The browser can install it: the button works.
    Offered,
    /// The browser's install dialog is open.
    Asking,
    /// Accepted in that dialog: the browser is installing it.
    Accepted,
    /// Closed without installing.
    Dismissed,
    /// The browser reported the install (on Android, when it starts, not when it is done).
    Installed,
    /// This is the installed app.
    Standalone,
}

pub struct State {
    pub tables: Tables,
    pub data: Data,
    pub outbox: Vec<Op>,
    pub url: String,
    pub key: String,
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
    /// In the log dialog: the measure the quantity is currently counted in, to convert it when that changes.
    pub qu_prev: String,
    pub off: Vec<OffItem>,
    pub off_msg: String,
    pub install: Install,
    /// The build's version, shown in Settings.
    pub version: String,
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

/// The settings in the ⚙ form. An empty maintenance means "use the estimate".
pub fn settings_from_form(form: &Form, old: &Settings) -> Result<Settings, String> {
    let within = |k: &str, lo: f64, hi: f64, what: &str| -> Result<f64, String> {
        let v = fnum(form, k)?;
        if v != 0.0 && !(lo..=hi).contains(&v) {
            return Err(format!("{what}: between {lo} and {hi}"));
        }
        Ok(v)
    };
    let m = within("s-maint", 800.0, 6000.0, "Maintenance (kcal/day)")?;
    let weight = within("s-weight", 30.0, 300.0, "Weight (kg)")?;
    let ratio = fnum(form, "s-ratio")?;
    if !(0.2..=1.5).contains(&ratio) {
        return Err("Sleep ratio: between 0.2 and 1.5".into());
    }
    let mut s = Settings {
        maintenance: 0.0,
        maintenance_set: (m > 0.0).then_some(m),
        weight: if weight > 0.0 { weight } else { old.weight },
        height: within("s-height", 100.0, 250.0, "Height (cm)")?,
        age: within("s-age", 10.0, 110.0, "Age")?,
        sex: norm_sex(&f(form, "s-sex")),
        daily: parse_num(&f(form, "s-daily")).filter(|v| (1.0..=2.5).contains(v)).unwrap_or(old.daily),
        sleep_from: time::parse_hm(&f(form, "s-from")).ok_or("Sleep start?")?,
        sleep_to: time::parse_hm(&f(form, "s-to")).ok_or("Sleep end?")?,
        sleep_ratio: ratio,
    };
    s.settle();
    Ok(s)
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
            qu_prev: String::new(),
            off: Vec::new(),
            off_msg: String::new(),
            install: Install::Waiting,
            version: String::new(),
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
    /// The time new entries get: now on the viewed day, on the quarter hour (14:38 → 14:30).
    pub fn view_now(&self) -> Min {
        let t = if self.day == self.today() { self.now } else { time::same_time_on(self.day, self.now) };
        time::floor_step(t)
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
                Some(mut r) => {
                    // A column the change fills that the old row lacked was blank: the undo blanks it again.
                    for k in op.row.iter().flat_map(|n| n.keys()) {
                        r.entry(k.clone()).or_insert_with(|| serde_json::Value::String(String::new()));
                    }
                    Op::put(&op.table, r)
                }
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

    fn log_food(&mut self, food: &Food, qty: f64, measure: &str, at: Min) -> (FoodEntry, Vec<Op>) {
        let e = FoodEntry {
            id: self.new_id(),
            at,
            food_id: food.id.clone(),
            food: food.name.clone(),
            qty,
            unit: measure.to_string(),
            n: food.nutr_for(qty, measure),
        };
        let undo = self.commit(vec![Op::put("food_log", e.to_row())]);
        (e, undo)
    }

    /// A session of the usual duration, ending now (on the viewed day).
    pub fn quick_sport(&mut self, activity_id: &str) {
        let Some(a) = self.data.activity(activity_id).cloned() else { return };
        let e = SportEntry {
            id: self.new_id(),
            start: self.sport_start_for(a.default_min),
            minutes: a.default_min,
            activity_id: a.id.clone(),
            activity: a.name.clone(),
            kcal: a.kcal_for(a.default_min).round(),
        };
        let undo = self.commit(vec![Op::put("sport_log", e.to_row())]);
        let text = format!("{} {} min · {} kcal", a.name, fmt_qty(e.minutes), crate::html::kc(e.kcal));
        self.toast(text, undo, Some(Dlg::Sport { id: Some(e.id), activity_id: a.id }));
    }

    /// One tap on a food: its usual quantity, now (on the viewed day).
    pub fn quick_food(&mut self, food_id: &str) {
        let Some(food) = self.data.food(food_id).cloned() else { return };
        let (qty, measure) = food.default_amount();
        let (e, undo) = self.log_food(&food, qty, &measure, self.view_now());
        let text = format!("{} {} · {} kcal", food.name, measure_label(e.qty, &e.unit), crate::html::kc(e.n.kcal));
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

    /// Saves ⚙ → Energy. A new weight rescales the kcal per hour of every activity, with an undo.
    pub fn save_settings(&mut self, form: &Form) -> Result<(), String> {
        let s = settings_from_form(form, &self.data.settings)?;
        let old_weight = self.data.settings.weight;
        let mut ops = SETTING_KEYS
            .iter()
            .filter(|k| s.value_of(k) != self.data.settings.value_of(k) || !self.tables.settings.iter().any(|r| text(r, "key") == **k))
            .map(|k| Op::put("settings", s.row(k)))
            .collect::<Vec<_>>();
        let mut moved = 0;
        if s.weight != old_weight {
            for a in &self.data.activities {
                let b = a.at_weight(old_weight, s.weight);
                if b != *a {
                    ops.push(Op::put("activities", b.to_row()));
                    moved += 1;
                }
            }
        }
        self.toast = None;
        if !ops.is_empty() {
            let undo = self.commit(ops);
            if moved > 0 {
                let text = format!("At {} kg: new kcal per hour for {moved} activit{}", fmt_qty(s.weight), if moved == 1 { "y" } else { "ies" });
                self.toast(text, undo, None);
            }
        }
        Ok(())
    }

    // ---------- Dialogs ----------

    pub fn open(&mut self, d: Dlg) {
        self.dirty.clear();
        self.off.clear();
        self.off_msg.clear();
        if let Dlg::Sport { id: Some(_), .. } = d {
            // An existing session keeps its times as they are.
            for k in ["f-date", "f-time"] {
                self.dirty.insert(k.into());
            }
        }
        if let Dlg::Entry { id, food_id } = &d {
            self.qu_prev = self.entry_measures(id.as_deref(), food_id).1;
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
        time::floor_step(self.view_now() - minutes.round() as Min)
    }

    /// Reacts to typing in the open dialog: keeps derived fields in step until the person edits them.
    pub fn live(&mut self, form: &Form, field: &str) -> Vec<Live> {
        self.dirty.insert(field.to_string());
        let mut out = Vec::new();
        match self.dlg.clone() {
            _ if field == "s-prof" => {
                if let Ok(s) = settings_from_form(form, &self.data.settings) {
                    out.push(Live::Html("s-est", crate::view::estimate_note(&s)));
                }
            }
            Some(Dlg::Sport { id, activity_id }) if field == "f-min" => {
                let Ok(min) = fnum(form, "f-min") else { return out };
                if !self.dirty.contains("f-time") && !self.dirty.contains("f-date") {
                    let s = self.sport_start_for(min);
                    out.push(Live::Value("f-date", time::fmt_date(s.div_euclid(DAY))));
                    out.push(Live::Value("f-time", time::fmt_hm(s)));
                }
                if let Some(k) = self.sport_kcal(id.as_deref(), &activity_id, min) {
                    out.push(Live::Html("f-prev", crate::view::sport_line(k, min)));
                }
            }
            Some(Dlg::Entry { id, food_id }) if field == "f-qty" || field == "f-qu" => {
                let mut qty = fnum(form, "f-qty").unwrap_or(0.0);
                let measure = if form.contains_key("f-qu") { f(form, "f-qu") } else { self.qu_prev.clone() };
                if field == "f-qu" && measure != self.qu_prev {
                    // Same amount of food, counted the new way: 1× baguette becomes 250 g.
                    let food = self.data.food(&food_id);
                    if let Some((a, b)) = food.and_then(|f| Some((f.size_of(&self.qu_prev)?, f.size_of(&measure)?))) {
                        qty = round_qty(qty * a / b, &measure);
                        out.push(Live::Value("f-qty", crate::html::field_num(qty, false)));
                    }
                    self.qu_prev = measure.clone();
                }
                if let Some(n) = self.entry_nutr(id.as_deref(), &food_id, qty, &measure) {
                    out.push(Live::Html("f-prev", crate::view::nutr_line(&n)));
                }
            }
            Some(Dlg::Food { .. }) if field == "f-unit" || field == "f-pn" => out = unit_lives(form),
            Some(Dlg::Food { .. }) if field == "f-paste" => out = paste_fill(form),
            _ => {}
        }
        out
    }

    /// Kcal of `minutes` of a logged session (at its own rate) or of a dictionary activity.
    pub fn sport_kcal(&self, id: Option<&str>, activity_id: &str, minutes: f64) -> Option<f64> {
        if let Some(e) = id.and_then(|id| self.data.sport_log.iter().find(|e| e.id == id)) {
            if e.minutes > 0.0 {
                return Some((e.kcal * minutes / e.minutes).round());
            }
        }
        self.data.activity(activity_id).map(|a| a.kcal_for(minutes).round())
    }

    /// The ways the log dialog can count a food, and the current one. A logged entry keeps its own
    /// measure; it can switch to others only when the food still knows how big each one is.
    pub fn entry_measures(&self, id: Option<&str>, food_id: &str) -> (Vec<String>, String) {
        let food = self.data.food(food_id);
        match (id.and_then(|id| self.data.food_log.iter().find(|e| e.id == id)), food) {
            (Some(e), Some(f)) if f.size_of(&e.unit).is_some() => (f.measures(), e.unit.clone()),
            (Some(e), _) => (vec![e.unit.clone()], e.unit.clone()),
            (None, Some(f)) => (f.measures(), f.default_amount().1),
            (None, None) => (vec!["g".into()], "g".into()),
        }
    }

    /// Totals for `qty` × `measure` of a logged entry (rescaled from its own values) or of a dictionary food.
    pub fn entry_nutr(&self, id: Option<&str>, food_id: &str, qty: f64, measure: &str) -> Option<Nutr> {
        let food = self.data.food(food_id);
        if let Some(e) = id.and_then(|id| self.data.food_log.iter().find(|e| e.id == id)) {
            if e.qty > 0.0 {
                if norm_measure(measure) == e.unit {
                    return Some(e.n.scale(qty / e.qty));
                }
                let f = food?;
                let (a, b) = (f.size_of(&e.unit)?, f.size_of(measure)?);
                return Some(e.n.scale(qty * b / (e.qty * a)));
            }
        }
        food.map(|f| f.nutr_for(qty, measure))
    }

    /// Fills the open food dialog from an Open Food Facts result.
    pub fn off_fill(&self, i: usize) -> Vec<Live> {
        self.off.get(i).map(|it| self.item_fill(it)).unwrap_or_default()
    }

    /// Form updates that fill the food dialog with a found food. An empty name or barcode leaves the field
    /// as it is; a portion goes into the first empty portion row and becomes the usual quantity.
    pub fn item_fill(&self, it: &OffItem) -> Vec<Live> {
        let mut v = vec![
            Live::Html("f-unit", crate::view::unit_options(it.unit)),
            Live::Value("f-unit", it.unit.code().into()),
            Live::Html("f-basis", format!("per {}", it.unit.basis())),
        ];
        if !it.name.is_empty() {
            v.push(Live::Value("f-name", it.name.clone()));
        }
        let keys: [&'static str; 5] = ["f-kcal", "f-protein", "f-carbs", "f-fat", "f-fibre"];
        for (i, k) in keys.iter().enumerate() {
            v.push(Live::Value(k, crate::html::field_num(r2(it.per.get(i)), false)));
        }
        if !it.code.is_empty() {
            v.push(Live::Value("f-barcode", it.code.clone()));
        }
        let mut names: Vec<String> = match &self.dlg {
            Some(Dlg::Food { id: Some(id), .. }) => self.data.food(id).map(|f| f.portions.iter().map(|p| p.name.clone()).collect()).unwrap_or_default(),
            _ => Vec::new(),
        };
        let mut selected = it.unit.code().to_string();
        if it.portion > 0.0 && it.unit != Unit::Pc && names.len() < PN.len() {
            let name = if it.portion_name.trim().is_empty() { "portion".to_string() } else { it.portion_name.trim().to_lowercase() };
            if !names.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
                let i = names.len();
                v.push(Live::Value(PN[i], name.clone()));
                v.push(Live::Value(PQ[i], crate::html::field_num(r2(it.portion), false)));
                names.push(name.clone());
            }
            selected = name;
            v.push(Live::Value("f-dq", "1".into()));
        } else {
            v.push(Live::Value("f-dq", if it.unit == Unit::Pc { "1".into() } else { "100".into() }));
        }
        for id in PU.iter().take(names.len() + 2) {
            v.push(Live::Html(id, if it.unit == Unit::Pc { String::new() } else { it.unit.code().to_string() }));
        }
        v.push(Live::Html("f-dqu", crate::view::measure_options(it.unit, &names, &selected)));
        v.push(Live::Value("f-dqu", selected));
        v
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
                let measure = match f(form, "f-qu") {
                    m if m.is_empty() => self.entry_measures(id.as_deref(), &food_id).1,
                    m => norm_measure(&m),
                };
                let n = self.entry_nutr(id.as_deref(), &food_id, qty, &measure).ok_or("This food is no longer in the list")?;
                let e = match id.as_deref().and_then(|id| self.data.food_log.iter().find(|e| e.id == id)) {
                    Some(old) => FoodEntry { at, qty, n, unit: measure, ..old.clone() },
                    None => {
                        let food = self.data.food(&food_id).ok_or("This food is no longer in the list")?.clone();
                        FoodEntry {
                            id: self.new_id(),
                            at,
                            food_id: food.id.clone(),
                            food: food.name.clone(),
                            qty,
                            unit: measure,
                            n,
                        }
                    }
                };
                self.commit(vec![Op::put("food_log", e.to_row())]);
            }
            Dlg::Sport { id, activity_id } => {
                let minutes = fnum(form, "f-min")?;
                if minutes <= 0.0 {
                    return Err("Duration?".into());
                }
                let start = fat(form)?;
                let kcal = self.sport_kcal(id.as_deref(), &activity_id, minutes).ok_or("This activity is no longer in the list")?;
                let old = id.as_deref().and_then(|id| self.data.sport_log.iter().find(|e| e.id == id)).cloned();
                let e = match old {
                    Some(o) => SportEntry { start, minutes, kcal, ..o },
                    None => {
                        let a = self.data.activity(&activity_id).ok_or("This activity is no longer in the list")?;
                        SportEntry { id: String::new(), start, minutes, activity_id: a.id.clone(), activity: a.name.clone(), kcal }
                    }
                };
                let e = if e.id.is_empty() { SportEntry { id: self.new_id(), ..e } } else { e };
                self.commit(vec![Op::put("sport_log", e.to_row())]);
            }
            Dlg::Food { id, then_log, .. } => {
                let name = f(form, "f-name");
                if name.is_empty() {
                    return Err("Name?".into());
                }
                let unit = Unit::parse(&f(form, "f-unit"));
                if f(form, "f-kcal").is_empty() {
                    return Err(format!("kcal per {}?", unit.basis()));
                }
                let food_id = id.clone().unwrap_or_else(|| self.new_id());
                // Portion rows: the food's existing portions in order, then empty rows for new ones.
                let existing = id.as_deref().and_then(|id| self.data.food(id)).map(|f| f.portions.clone()).unwrap_or_default();
                let mut ops = Vec::new();
                let mut portions: Vec<Portion> = Vec::new();
                for i in (0..).take_while(|i| form.contains_key(&format!("f-pn-{i}"))) {
                    let pname = f(form, &format!("f-pn-{i}"));
                    let size = fnum(form, &format!("f-pq-{i}"))?;
                    let old = existing.get(i);
                    if pname.is_empty() || unit == Unit::Pc {
                        if let Some(o) = old {
                            ops.push(Op::del("portions", &o.id));
                        }
                        continue;
                    }
                    if matches!(norm_measure(&pname).as_str(), "g" | "ml" | "pc") {
                        return Err(format!("“{pname}” cannot be a portion name"));
                    }
                    if portions.iter().any(|p| p.name.eq_ignore_ascii_case(&pname)) {
                        return Err(format!("Two portions are called “{pname}”"));
                    }
                    if size <= 0.0 {
                        return Err(format!("How many {} in one “{pname}”?", unit.code()));
                    }
                    let pid = old.map(|o| o.id.clone()).unwrap_or_else(|| self.new_id());
                    portions.push(Portion { id: pid, food_id: food_id.clone(), food: name.clone(), name: pname, size });
                }
                let dm = f(form, "f-dqu");
                let default_portion = portions.iter().find(|p| p.name.eq_ignore_ascii_case(&dm)).map(|p| p.name.clone()).unwrap_or_default();
                let dq = fnum(form, "f-dq")?;
                let food = Food {
                    id: food_id,
                    name,
                    unit,
                    per: fnutr(form)?,
                    default_qty: if dq > 0.0 { dq } else if unit == Unit::Pc || !default_portion.is_empty() { 1.0 } else { 100.0 },
                    default_portion,
                    pinned: f(form, "f-pin") == "1",
                    barcode: f(form, "f-barcode"),
                    portions: Vec::new(),
                };
                ops.insert(0, Op::put("foods", food.to_row()));
                ops.extend(portions.iter().map(|p| Op::put("portions", p.to_row())));
                self.commit(ops);
                if then_log {
                    self.close();
                    self.quick_food(&food.id);
                    return Ok(true);
                }
            }
            Dlg::Activity { id, then_log } => {
                let name = f(form, "f-name");
                if name.is_empty() {
                    return Err("Name?".into());
                }
                // Only the kcal per hour is asked; its MET at your weight is kept so it follows the weight.
                let kph = fnum(form, "f-kph")?;
                if kph <= 0.0 {
                    return Err("Kcal per hour?".into());
                }
                let met = Activity::met_of(kph, self.data.settings.weight);
                let dm = fnum(form, "f-dmin")?;
                let a = Activity {
                    id: id.clone().unwrap_or_else(|| self.new_id()),
                    name,
                    kcal_per_hour: kph,
                    met,
                    default_min: if dm > 0.0 { dm } else { 60.0 },
                    pinned: f(form, "f-pin") == "1",
                };
                self.commit(vec![Op::put("activities", a.to_row())]);
                if then_log {
                    self.close();
                    self.quick_sport(&a.id);
                    return Ok(true);
                }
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
            Dlg::Entry { id: Some(id), .. } => {
                ("food_log", id.clone(), self.data.food_log.iter().find(|e| &e.id == id).map(|e| e.food.clone()))
            }
            Dlg::Sport { id: Some(id), .. } => {
                ("sport_log", id.clone(), self.data.sport_log.iter().find(|e| &e.id == id).map(|e| e.activity.clone()))
            }
            Dlg::Food { id: Some(id), .. } => ("foods", id.clone(), self.data.food(id).map(|f| f.name.clone())),
            Dlg::Activity { id: Some(id), .. } => ("activities", id.clone(), self.data.activity(id).map(|a| a.name.clone())),
            _ => return,
        };
        let mut ops = vec![Op::del(table, &id)];
        if let Dlg::Food { id: Some(fid), .. } = &d {
            // The food's portions go with it (and come back with an undo).
            ops.extend(self.data.food(fid).into_iter().flat_map(|f| f.portions.iter().map(|p| Op::del("portions", &p.id))));
        }
        let undo = self.commit(ops);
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

/// The food dialog's labels and choices that depend on its unit and portion names.
fn unit_lives(form: &Form) -> Vec<Live> {
    let u = Unit::parse(&f(form, "f-unit"));
    let mut out = vec![Live::Html("f-basis", format!("per {}", u.basis()))];
    let rows = (0..PN.len()).take_while(|i| form.contains_key(PN[*i])).count();
    for id in PU.iter().take(rows) {
        out.push(Live::Html(id, if u == Unit::Pc { String::new() } else { u.code().to_string() }));
    }
    let names: Vec<String> = (0..rows).map(|i| f(form, PN[i])).collect();
    out.push(Live::Html("f-dqu", crate::view::measure_options(u, &names, &f(form, "f-dqu"))));
    out
}

/// Fills the food dialog from nutrition-table text pasted into it, and says what was found.
fn paste_fill(form: &Form) -> Vec<Live> {
    let text = f(form, "f-paste");
    let found = crate::labeltext::parse(&text);
    let mut out = Vec::new();
    let mut form = form.clone();
    let mut got = Vec::new();
    let mut missing = Vec::new();
    // In the order of the label.
    for (i, id, name) in [(0, "f-kcal", "kcal"), (3, "f-fat", "fat"), (2, "f-carbs", "carbs"), (4, "f-fibre", "fibre"), (1, "f-protein", "protein")] {
        match found.per[i] {
            Some(x) => {
                let v = crate::html::field_num(r2(x), false);
                got.push(if i == 0 { format!("{v} kcal") } else { format!("{name} {v}") });
                out.push(Live::Value(id, v));
            }
            None => missing.push(name),
        }
    }
    let mut relabel = false;
    let unit = if found.ml { "ml" } else { "g" };
    if !got.is_empty() && f(&form, "f-unit") != unit {
        out.push(Live::Value("f-unit", unit.into()));
        form.insert("f-unit".into(), unit.into());
        relabel = true;
    }
    let mut portion_note = String::new();
    if let Some(p) = found.portion {
        let rows = (0..PN.len()).take_while(|i| form.contains_key(PN[*i])).count();
        let known = (0..rows).any(|i| parse_num(&f(&form, PQ[i])) == Some(p));
        if let Some(i) = (0..rows).find(|i| f(&form, PN[*i]).is_empty()).filter(|_| !known) {
            out.push(Live::Value(PN[i], "portion".into()));
            out.push(Live::Value(PQ[i], crate::html::field_num(r2(p), false)));
            form.insert(PN[i].into(), "portion".into());
            relabel = true;
        }
        portion_note = format!("; a portion is {} {unit}", crate::html::field_num(r2(p), false));
    }
    if relabel {
        out.extend(unit_lives(&form));
    }
    let msg = if text.trim().is_empty() {
        String::new()
    } else if got.is_empty() {
        "Nothing found yet: the text should hold lines such as “Énergie … kcal” and “Protéines … g”.".to_string()
    } else {
        let mut m = format!("Found per 100 {unit}: {}{portion_note}.", got.join(", "));
        if !missing.is_empty() {
            m.push_str(&format!(" Not found: {}.", missing.join(", ")));
        }
        m.push_str(" Check them against the label.");
        m
    };
    out.push(Live::Html("f-pmsg", crate::html::esc(&msg)));
    out
}

/// Ids of the portion rows of the food dialog (name, size, unit suffix).
pub const PN: [&str; 8] = ["f-pn-0", "f-pn-1", "f-pn-2", "f-pn-3", "f-pn-4", "f-pn-5", "f-pn-6", "f-pn-7"];
pub const PQ: [&str; 8] = ["f-pq-0", "f-pq-1", "f-pq-2", "f-pq-3", "f-pq-4", "f-pq-5", "f-pq-6", "f-pq-7"];
pub const PU: [&str; 8] = ["f-pu-0", "f-pu-1", "f-pu-2", "f-pu-3", "f-pu-4", "f-pu-5", "f-pu-6", "f-pu-7"];

/// A converted quantity, rounded the way people count it: whole grams, quarter portions.
pub fn round_qty(q: f64, measure: &str) -> f64 {
    match measure {
        "g" | "ml" if q >= 10.0 => q.round(),
        "g" | "ml" => (q * 10.0).round() / 10.0,
        _ => ((q * 4.0).round() / 4.0).max(0.25),
    }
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
        let bag = json!({"id":"bag","name":"Baguette","unit":"g","kcal":274,"protein":9,"carbs":56,"fat":1.2,"fibre":2.7,"default_qty":1,"default_portion":"piece"});
        let mut t = Tables::default();
        t.foods.push(rice.as_object().unwrap().clone());
        t.foods.push(bag.as_object().unwrap().clone());
        for (id, name, size) in [("pb", "piece", 250), ("ps", "slice", 25)] {
            t.portions.push(json!({"id":id,"food_id":"bag","food":"Baguette","portion":name,"size":size}).as_object().unwrap().clone());
        }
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
    fn sport_follows_duration() {
        let mut s = state();
        s.open(Dlg::Sport { id: None, activity_id: "run".into() });
        let lv = s.live(&form(&[("f-min", "30")]), "f-min");
        assert!(lv.contains(&Live::Value("f-time", "11:30".into())));
        assert!(lv.contains(&Live::Html("f-prev", crate::view::sport_line(350.0, 30.0))));
        s.live(&form(&[]), "f-time");
        let lv = s.live(&form(&[("f-min", "60")]), "f-min");
        assert!(!lv.iter().any(|l| matches!(l, Live::Value("f-time", _))));
        // A kcal typed in the form is not used: the kcal follow the activity's rate.
        s.save(&form(&[("f-min", "60"), ("f-date", "2026-12-01"), ("f-time", "10:00"), ("f-kcal", "5")])).unwrap();
        assert_eq!(s.data.sport_log[0].kcal, 700.0);
        assert_eq!(s.data.sport_log[0].activity, "Run");
        // Editing a session rescales it at its own rate, even if the activity's rate changed since.
        let id = s.data.sport_log[0].id.clone();
        s.open(Dlg::Activity { id: Some("run".into()), then_log: false });
        s.save(&form(&[("f-name", "Run"), ("f-kph", "800"), ("f-dmin", "45")])).unwrap();
        s.open(Dlg::Sport { id: Some(id), activity_id: "run".into() });
        s.save(&form(&[("f-min", "30"), ("f-date", "2026-12-01"), ("f-time", "10:00")])).unwrap();
        assert_eq!(s.data.sport_log[0].kcal, 350.0);
        assert_eq!(s.data.sport_log[0].minutes, 30.0);
    }

    #[test]
    fn weight_moves_every_activity() {
        let mut s = state();
        // Only a kcal per hour is asked; its MET at the weight (75 kg) is kept behind it.
        s.open(Dlg::Activity { id: None, then_log: false });
        s.save(&form(&[("f-name", "Cycling"), ("f-kph", "600"), ("f-dmin", "30")])).unwrap();
        let bike = s.data.activities.iter().find(|a| a.name == "Cycling").unwrap().clone();
        assert_eq!((bike.met, bike.kcal_per_hour), (8.0, 600.0));
        assert!(s.outbox.iter().any(|o| o.table == "activities" && o.row.as_ref().unwrap()["met"] == json!(8.0)), "the MET goes to the sheet");
        let base = [("s-maint", ""), ("s-from", "01:00"), ("s-to", "09:00"), ("s-ratio", "0.65"), ("s-height", "178"), ("s-age", "35"), ("s-sex", "m"), ("s-daily", "1.375")];
        // Saving ⚙ without a new weight leaves the activities alone, "Run" (no MET yet) included.
        let mut same = base.to_vec();
        same.push(("s-weight", "75"));
        s.save_settings(&form(&same)).unwrap();
        assert_eq!(s.data.activity("run").unwrap().met, 0.0);
        assert!(s.toast.is_none());
        // A new weight rescales every activity: "Run" (700 kcal/h at 75 kg) gets its MET too.
        let mut v = base.to_vec();
        v.push(("s-weight", "70"));
        s.save_settings(&form(&v)).unwrap();
        assert_eq!(s.data.activity(&bike.id).unwrap().kcal_per_hour, 560.0);
        let run = s.data.activity("run").unwrap();
        assert_eq!((run.met, run.kcal_per_hour), (9.333, 653.0));
        assert!(s.toast.as_ref().unwrap().text.contains("2 activities"));
        assert_eq!(s.data.settings.maintenance, 2260.0, "maintenance from the profile");
        s.undo();
        assert_eq!(s.data.activity(&bike.id).unwrap().kcal_per_hour, 600.0);
        assert_eq!((s.data.activity("run").unwrap().kcal_per_hour, s.data.activity("run").unwrap().met), (700.0, 0.0));
        assert_eq!(s.data.settings.weight, 75.0);
        let lv = s.live(&form(&v), "s-prof");
        assert!(matches!(&lv[0], Live::Html("s-est", h) if h.contains("2,260") || h.contains("2260")));
        let mut bad = base.to_vec();
        bad.push(("s-weight", "7"));
        assert!(s.save_settings(&form(&bad)).is_err());
    }

    #[test]
    fn new_activity_then_log() {
        let mut s = state();
        s.open(Dlg::Activity { id: None, then_log: true });
        assert!(s.save(&form(&[("f-name", "Hike"), ("f-kph", ""), ("f-dmin", "120")])).is_err());
        s.save(&form(&[("f-name", "Hike"), ("f-kph", "450"), ("f-dmin", "120")])).unwrap();
        assert_eq!(s.data.activities.iter().find(|a| a.name == "Hike").unwrap().met, 6.0, "450 kcal/h at 75 kg");
        let e = &s.data.sport_log[0];
        assert_eq!((e.activity.as_str(), e.minutes, e.kcal), ("Hike", 120.0, 900.0));
        assert_eq!(time::fmt_hm(e.start), "10:00");
        assert!(s.toast.as_ref().unwrap().edit.is_some());
    }

    #[test]
    fn portions_in_the_log() {
        let mut s = state();
        // One tap: the usual portion.
        s.quick_food("bag");
        let e = s.data.food_log[0].clone();
        assert_eq!((e.qty, e.unit.as_str(), e.n.kcal), (1.0, "piece", 685.0));
        assert!(s.toast.as_ref().unwrap().text.contains("1× piece"));
        // Switching the measure keeps the amount of food: 1 baguette = 250 g = 10 slices.
        s.open(Dlg::Entry { id: Some(e.id.clone()), food_id: "bag".into() });
        assert_eq!(s.qu_prev, "piece");
        let lv = s.live(&form(&[("f-qty", "1"), ("f-qu", "g")]), "f-qu");
        assert!(lv.contains(&Live::Value("f-qty", "250".into())));
        let lv = s.live(&form(&[("f-qty", "250"), ("f-qu", "slice")]), "f-qu");
        assert!(lv.contains(&Live::Value("f-qty", "10".into())));
        s.save(&form(&[("f-qty", "3"), ("f-qu", "slice"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        let e = &s.data.food_log[0];
        assert_eq!((e.qty, e.unit.as_str()), (3.0, "slice"));
        assert!((e.n.kcal - 205.5).abs() < 1e-9);
        // A new entry in grams.
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "50"), ("f-qu", "g"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        assert_eq!(s.data.food_log.iter().find(|e| e.unit == "g").unwrap().n.kcal, 137.0);
    }

    #[test]
    fn food_with_portions() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let base = [("f-name", "Pain de mie"), ("f-unit", "g"), ("f-kcal", "263"), ("f-protein", "8"), ("f-dq", "2"), ("f-dqu", "tranche")];
        let with = |extra: &[(&'static str, &'static str)]| {
            let mut v: Vec<(&str, &str)> = base.to_vec();
            v.extend_from_slice(extra);
            form(&v)
        };
        assert!(s.save(&with(&[("f-pn-0", "g"), ("f-pq-0", "10")])).unwrap_err().contains("cannot be a portion"));
        assert!(s.save(&with(&[("f-pn-0", "PC"), ("f-pq-0", "10")])).is_err());
        assert!(s.save(&with(&[("f-pn-0", "tranche"), ("f-pq-0", "")])).unwrap_err().contains("How many g"));
        assert!(s.save(&with(&[("f-pn-0", "tranche"), ("f-pq-0", "27"), ("f-pn-1", "Tranche"), ("f-pq-1", "30")])).is_err());
        s.save(&with(&[("f-pn-0", "tranche"), ("f-pq-0", "27"), ("f-pn-1", "paquet"), ("f-pq-1", "500"), ("f-pn-2", ""), ("f-pq-2", "")])).unwrap();
        let f = s.data.foods.iter().find(|f| f.name == "Pain de mie").unwrap().clone();
        assert_eq!(f.measures(), vec!["g", "tranche", "paquet"]);
        assert_eq!(f.default_amount(), (2.0, "tranche".to_string()));
        assert_eq!(s.tables.portions.len(), 4);
        // Editing: emptying a row deletes that portion; renaming the food renames its portions' food column.
        s.open(Dlg::Food { id: Some(f.id.clone()), prefill: None, then_log: false });
        let mut v = vec![("f-name", "Pain de mie complet"), ("f-unit", "g"), ("f-kcal", "250"), ("f-dq", "100"), ("f-dqu", "g")];
        v.extend([("f-pn-0", "tranche"), ("f-pq-0", "28"), ("f-pn-1", ""), ("f-pq-1", "500"), ("f-pn-2", ""), ("f-pq-2", ""), ("f-pn-3", ""), ("f-pq-3", "")]);
        s.save(&form(&v)).unwrap();
        let f = s.data.food(&f.id).unwrap().clone();
        assert_eq!(f.measures(), vec!["g", "tranche"]);
        assert_eq!(f.portions[0].size, 28.0);
        assert_eq!(f.default_amount(), (100.0, "g".to_string()));
        assert_eq!(s.tables.portions.iter().filter(|r| text(r, "food") == "Pain de mie complet").count(), 1);
        // A new food needs its kcal per 100 g.
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        assert!(s.save(&form(&[("f-name", "X"), ("f-unit", "g"), ("f-kcal", ""), ("f-dq", "")])).unwrap_err().contains("per 100 g"));
        // Deleting a food deletes its portions, and undo brings them back.
        s.open(Dlg::Food { id: Some("bag".into()), prefill: None, then_log: false });
        s.delete();
        assert_eq!(s.tables.portions.len(), 1);
        s.undo();
        assert_eq!(s.data.food("bag").unwrap().portions.len(), 2);
    }

    #[test]
    fn paste_a_label() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let mut fm = form(&[("f-unit", "g"), ("f-dqu", "g"), ("f-pn-0", ""), ("f-pq-0", ""), ("f-pn-1", ""), ("f-pq-1", "")]);
        fm.insert("f-paste".into(), "Pour 100 ml | par verre (250 ml)\nÉnergie 190 kJ / 45 kcal\nGlucides 10,4 g\nProtéines 0,7 g".into());
        let lv = s.live(&fm, "f-paste");
        assert!(lv.contains(&Live::Value("f-kcal", "45".into())));
        assert!(lv.contains(&Live::Value("f-carbs", "10.4".into())));
        assert!(lv.contains(&Live::Value("f-unit", "ml".into())));
        assert!(lv.contains(&Live::Value("f-pn-0", "portion".into())));
        assert!(lv.contains(&Live::Value("f-pq-0", "250".into())));
        assert!(lv.contains(&Live::Html("f-basis", "per 100 ml".into())));
        let msg = lv.iter().find_map(|l| if let Live::Html("f-pmsg", m) = l { Some(m.clone()) } else { None }).unwrap();
        assert!(msg.contains("45 kcal") && msg.contains("Not found: fat, fibre"), "{msg}");
    }

    #[test]
    fn fill_from_a_label() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let it = OffItem { name: "Biscuits".into(), per: Nutr { kcal: 480.0, ..Default::default() }, unit: Unit::G, portion: 12.5, portion_name: "Biscuit".into(), ..Default::default() };
        let lv = s.item_fill(&it);
        assert!(lv.contains(&Live::Value("f-pn-0", "biscuit".into())));
        assert!(lv.contains(&Live::Value("f-pq-0", "12.5".into())));
        assert!(lv.contains(&Live::Value("f-dqu", "biscuit".into())));
        assert!(lv.contains(&Live::Value("f-dq", "1".into())));
        assert!(lv.contains(&Live::Value("f-kcal", "480".into())));
    }

    #[test]
    fn delete_and_settings() {
        let mut s = state();
        s.open(Dlg::Food { id: Some("rice".into()), prefill: None, then_log: false });
        s.delete();
        assert_eq!(s.data.foods.len(), 1);
        s.undo();
        assert_eq!(s.data.foods.len(), 2);
        s.save_settings(&form(&[("s-maint", "2400"), ("s-from", "00:30"), ("s-to", "08:30"), ("s-ratio", "0.6")])).unwrap();
        assert_eq!(s.data.settings.maintenance, 2400.0);
        assert_eq!(s.data.settings.sleep_from, 30);
        assert_eq!(s.tables.settings.len(), SETTING_KEYS.len());
        // Pulling keeps changes not yet sent.
        s.pulled(Tables::default());
        assert_eq!(s.data.foods.iter().map(|f| f.id.as_str()).collect::<Vec<_>>(), ["rice"]);
        assert_eq!(s.data.settings.maintenance, 2400.0);
    }
}
