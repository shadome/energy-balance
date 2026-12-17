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
    /// The full-screen "Add food" / "Add sport": favourites, a search of the list, and "New".
    Add { sport: bool },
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
    /// The Add window's search, and the tag it browses in Add food.
    pub pick: Browse,
    /// The Foods tab's: the same list as Add food, a tap opens the food's form. Kept while you switch tabs.
    pub foods_tab: Browse,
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
    /// The Ciqual food table bundled with the app, once loaded (not kept in localStorage).
    pub ciqual: Option<crate::ciqual::Ciqual>,
    idgen: Box<dyn FnMut() -> String>,
}

fn f(form: &Form, k: &str) -> String {
    form.get(k).map(|s| s.trim().to_string()).unwrap_or_default()
}

/// The portion size of the log form: smaller or bigger only for a count of units, grams being exact.
fn entry_size(form: &Form, measure: &str) -> Vary {
    if norm_measure(measure) == UNIT { Vary::parse(&f(form, "f-size")) } else { Vary::Normal }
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
            pick: Browse::default(),
            foods_tab: Browse::default(),
            act_q: String::new(),
            toast: None,
            dlg: None,
            dirty: BTreeSet::new(),
            qu_prev: String::new(),
            off: Vec::new(),
            off_msg: String::new(),
            install: Install::Waiting,
            version: String::new(),
            ciqual: None,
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
                // The name and the tags: "pastr" finds the pastries too.
                let n = format!("{} {}", f.name.to_lowercase(), f.tags.join(" "));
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
            size: Vary::Normal,
            n: food.nutr_for(qty, measure),
        };
        self.put_entry(e)
    }

    /// Saves a log entry. One of the same food, counted the same way at the same time (and the same portion
    /// size), takes it in instead: a croissant ×1 at 08:00 logged again makes one croissant ×2. Returns the entry kept.
    fn put_entry(&mut self, e: FoodEntry) -> (FoodEntry, Vec<Op>) {
        let same = |o: &FoodEntry| {
            o.id != e.id && o.at == e.at && o.unit == e.unit && o.size == e.size && if e.is_one_off() { o.is_one_off() && o.food == e.food } else { o.food_id == e.food_id }
        };
        match self.data.food_log.iter().find(|o| same(o)).cloned() {
            Some(o) => {
                let m = FoodEntry { qty: o.qty + e.qty, n: o.n + e.n, ..o };
                let mut ops = vec![Op::put("food_log", m.to_row())];
                if self.data.food_log.iter().any(|x| x.id == e.id) {
                    ops.push(Op::del("food_log", &e.id));
                }
                let undo = self.commit(ops);
                (m, undo)
            }
            None => {
                let undo = self.commit(vec![Op::put("food_log", e.to_row())]);
                (e, undo)
            }
        }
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
        if let Dlg::Add { .. } = d {
            self.pick = Browse::default();
        }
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
        self.pick.q.clear();
    }

    /// Whether the food list on screen is the Add window's (a tap logs) or the Foods tab's (a tap edits).
    pub fn logging(&self) -> bool {
        matches!(self.dlg, Some(Dlg::Add { .. }))
    }

    pub fn browse(&self, log: bool) -> &Browse {
        if log {
            &self.pick
        } else {
            &self.foods_tab
        }
    }

    pub fn browse_mut(&mut self, log: bool) -> &mut Browse {
        if log {
            &mut self.pick
        } else {
            &mut self.foods_tab
        }
    }

    /// What a list shows under its search (the Add window's, or the Foods tab's when not `log`): the matches,
    /// best first (names that start with the words typed before the others).
    pub fn pick_matches(&self, sport: bool, log: bool) -> Vec<(String, String)> {
        let q = self.browse(log).q.trim().to_lowercase();
        if q.is_empty() {
            return Vec::new();
        }
        let mut v: Vec<(bool, String, String)> = if sport {
            self.search_activities(&q).into_iter().map(|a| (a.name.to_lowercase().starts_with(&q), a.id.clone(), a.name.clone())).collect()
        } else {
            self.search_foods(&q).into_iter().map(|f| (f.name.to_lowercase().starts_with(&q), f.id.clone(), f.name.clone())).collect()
        };
        v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.2.to_lowercase().cmp(&b.2.to_lowercase())));
        v.into_iter().map(|(_, id, name)| (id, name)).collect()
    }

    /// What a list shows when nothing is typed: for sport the favourites then the other activities;
    /// for food the foods of the tag browsed (the favourites, all of them, a tag, or those without a tag).
    pub fn pick_list(&self, sport: bool, log: bool) -> Vec<String> {
        if sport {
            let mut v: Vec<String> = self.quick_activities().iter().map(|a| a.id.clone()).collect();
            v.extend(self.data.activities.iter().filter(|a| !v.contains(&a.id)).map(|a| a.id.clone()).collect::<Vec<_>>());
            return v;
        }
        let foods = &self.data.foods;
        match self.browse(log).tag.as_str() {
            FAVOURITES => self.quick_foods().iter().map(|f| f.id.clone()).collect(),
            ALL => foods.iter().map(|f| f.id.clone()).collect(),
            UNTAGGED => foods.iter().filter(|f| f.tags.is_empty()).map(|f| f.id.clone()).collect(),
            t => foods.iter().filter(|f| f.tags.iter().any(|x| x == t)).map(|f| f.id.clone()).collect(),
        }
    }

    /// The amount form for something picked in the Add window.
    pub fn pick(&mut self, sport: bool, id: &str) {
        let d = if sport { Dlg::Sport { id: None, activity_id: id.into() } } else { Dlg::Entry { id: None, food_id: id.into() } };
        self.open(d);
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
            Some(Dlg::Sport { id, activity_id }) if field == "f-min" || field == "f-int" => {
                let Ok(min) = fnum(form, "f-min") else { return out };
                if field == "f-min" && !self.dirty.contains("f-time") && !self.dirty.contains("f-date") {
                    let s = self.sport_start_for(min);
                    out.push(Live::Value("f-date", time::fmt_date(s.div_euclid(DAY))));
                    out.push(Live::Value("f-time", time::fmt_hm(s)));
                }
                if let Some(k) = self.sport_kcal(id.as_deref(), &activity_id, min, Vary::parse(&f(form, "f-int"))) {
                    out.push(Live::Html("f-prev", crate::view::sport_line(k, min)));
                }
            }
            Some(Dlg::Entry { id, food_id }) if ["f-qty", "f-qu", "f-size"].contains(&field) => {
                let mut qty = fnum(form, "f-qty").unwrap_or(0.0);
                let measure = if form.contains_key("f-qu") { f(form, "f-qu") } else { self.qu_prev.clone() };
                let mut size = entry_size(form, &measure);
                if field == "f-qu" && measure != self.qu_prev {
                    // Same amount of food, counted the new way: ×2 croissants become 110 g, ×1 bigger 66 g.
                    let food = self.data.food(&food_id);
                    if let Some((a, b)) = food.and_then(|f| Some((f.size_of(&self.qu_prev)?, f.size_of(&measure)?))) {
                        qty = round_qty(qty * a / b * entry_size(form, &self.qu_prev).factor(), &measure);
                    }
                    out.push(Live::Html("f-qbox", crate::view::qty_box(qty, &measure)));
                    size = Vary::Normal;
                    out.push(Live::Html("f-sizebox", crate::view::size_field(size, &measure)));
                    self.qu_prev = measure.clone();
                }
                if let Some(n) = self.entry_nutr(id.as_deref(), &food_id, qty, &measure, size) {
                    out.push(Live::Html("f-prev", crate::view::nutr_line(&n)));
                }
            }
            Some(Dlg::Food { .. }) if field == "f-unit" => out = unit_lives(form),
            Some(Dlg::Food { .. }) if field == "f-ug" => {
                let units = f(form, "f-dqu") == UNIT;
                out.push(Live::Html("f-dqu", crate::view::measure_options(fnum(form, "f-ug").unwrap_or(0.0) > 0.0, units)));
            }
            Some(Dlg::Food { .. }) if field == "f-tags" => {
                out.push(Live::Html("f-tagchips", crate::view::tag_toggles(&self.data, &parse_tags(&f(form, "f-tags")))));
            }
            Some(Dlg::Food { .. }) if field == "f-paste" => out = paste_fill(form),
            // A new activity's icon follows its name ("Vélo" → bike) until one is picked.
            Some(Dlg::Activity { id: None, .. }) if field == "f-name" && !self.dirty.contains("f-icon") => {
                let icon = crate::sport_icons::guess(&f(form, "f-name"));
                out.push(Live::Html("f-icons", crate::view::icon_choices(icon)));
                out.push(Live::Value("f-icon", icon.into()));
            }
            _ => {}
        }
        out
    }

    /// Kcal of `minutes` of a logged session (at its own rate, its intensity taken out) or of a dictionary
    /// activity, at `intensity`.
    pub fn sport_kcal(&self, id: Option<&str>, activity_id: &str, minutes: f64, intensity: Vary) -> Option<f64> {
        if let Some(e) = id.and_then(|id| self.data.sport_log.iter().find(|e| e.id == id)) {
            if e.minutes > 0.0 {
                return Some((e.kcal / e.intensity.factor() * intensity.factor() * minutes / e.minutes).round());
            }
        }
        self.data.activity(activity_id).map(|a| (a.kcal_for(minutes) * intensity.factor()).round())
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

    /// Totals for `qty` × `measure` of a logged entry (rescaled from its own values, its portion size taken
    /// out) or of a dictionary food, for a portion of `size`.
    pub fn entry_nutr(&self, id: Option<&str>, food_id: &str, qty: f64, measure: &str, size: Vary) -> Option<Nutr> {
        let food = self.data.food(food_id);
        if let Some(e) = id.and_then(|id| self.data.food_log.iter().find(|e| e.id == id)) {
            if e.qty > 0.0 {
                let k = size.factor() / e.size.factor();
                if norm_measure(measure) == e.unit {
                    return Some(e.n.scale(qty / e.qty * k));
                }
                let f = food?;
                let (a, b) = (f.size_of(&e.unit)?, f.size_of(measure)?);
                return Some(e.n.scale(qty * b / (e.qty * a) * k));
            }
        }
        food.map(|f| f.nutr_for(qty, measure).scale(size.factor()))
    }

    /// Fills the open food dialog from an Open Food Facts result.
    pub fn off_fill(&self, i: usize) -> Vec<Live> {
        self.off.get(i).map(|it| self.item_fill(it)).unwrap_or_default()
    }

    /// Form updates that fill the food dialog with a found food. An empty name or barcode leaves the field
    /// as it is; a serving size becomes the weight of one unit, and the usual amount 1 unit.
    pub fn item_fill(&self, it: &OffItem) -> Vec<Live> {
        let mut v = vec![
            Live::Html("f-unit", crate::view::unit_options(it.unit)),
            Live::Value("f-unit", it.unit.code().into()),
            Live::Html("f-basis", format!("per {}", it.unit.basis())),
        ];
        if !it.name.is_empty() {
            v.push(Live::Value("f-name", it.name.clone()));
        }
        let keys: [&'static str; 3] = ["f-kcal", "f-protein", "f-fibre"];
        for (i, k) in keys.iter().enumerate() {
            v.push(Live::Value(k, crate::html::field_num(r2(it.per.get(i)), false)));
        }
        if !it.code.is_empty() {
            v.push(Live::Value("f-barcode", it.code.clone()));
        }
        // A serving size becomes the weight of a unit; without one, an edited food keeps its own.
        let kept = match &self.dlg {
            Some(Dlg::Food { id: Some(id), .. }) => self.data.food(id).map(|f| f.unit_g).unwrap_or(0.0),
            _ => 0.0,
        };
        let ug = if it.unit == Unit::G && it.portion > 0.0 { r2(it.portion) } else if it.unit == Unit::G { kept } else { 0.0 };
        let (dq, units) = if it.unit == Unit::Pc || (it.portion > 0.0 && ug > 0.0) { (1.0, true) } else { (100.0, false) };
        v.push(Live::Html("f-amt", crate::view::food_amount(it.unit, ug, dq, units)));
        v
    }

    /// Saves the open dialog. Ok(true) closes it; Ok(false) goes on to the dialog now in `dlg`.
    pub fn save(&mut self, form: &Form) -> Result<bool, String> {
        self.save_as(form, false)
    }

    /// Logs the open food or sport entry again, as the form shows it, at the current time (today; a session
    /// ends now): a new entry, the logged one left as it was. Its values come from the logged one, as an edit's do.
    pub fn again(&mut self, form: &Form) -> Result<bool, String> {
        let today = self.today();
        let at = match &self.dlg {
            Some(Dlg::Entry { id: Some(_), .. }) => time::floor_step(self.now),
            Some(Dlg::Sport { id: Some(_), .. }) => time::floor_step(self.now - fnum(form, "f-min")?.round() as Min),
            _ => return Ok(true),
        };
        let mut form = form.clone();
        form.insert("f-date".into(), time::fmt_date(at.div_euclid(DAY)));
        form.insert("f-time".into(), time::fmt_hm(at));
        let r = self.save_as(&form, true);
        if r.is_ok() {
            self.goto_day(today);
        }
        r
    }

    /// Saves the open dialog; `copy` saves a log entry as a new one instead of changing it.
    fn save_as(&mut self, form: &Form, copy: bool) -> Result<bool, String> {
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
                let size = entry_size(form, &measure);
                let n = self.entry_nutr(id.as_deref(), &food_id, qty, &measure, size).ok_or("This food is no longer in the list")?;
                let is_new = id.is_none() || copy;
                let e = match id.as_deref().and_then(|id| self.data.food_log.iter().find(|e| e.id == id)).cloned() {
                    Some(old) if copy => FoodEntry { id: self.new_id(), at, qty, n, unit: measure, size, ..old },
                    Some(old) => FoodEntry { at, qty, n, unit: measure, size, ..old },
                    None => {
                        let food = self.data.food(&food_id).ok_or("This food is no longer in the list")?.clone();
                        FoodEntry {
                            id: self.new_id(),
                            at,
                            food_id: food.id.clone(),
                            food: food.name.clone(),
                            qty,
                            unit: measure,
                            size,
                            n,
                        }
                    }
                };
                let before = e.qty;
                let (e, undo) = self.put_entry(e);
                if is_new || e.qty != before {
                    let size = if e.size == Vary::Normal { String::new() } else { format!(" {}", e.size.pct()) };
                    let text = format!("{} {}{size} · {} kcal", e.food, measure_label(e.qty, &e.unit), crate::html::kc(e.n.kcal));
                    self.toast(text, undo, Some(Dlg::Entry { id: Some(e.id.clone()), food_id: e.food_id.clone() }));
                }
            }
            Dlg::Sport { id, activity_id } => {
                let minutes = fnum(form, "f-min")?;
                if minutes <= 0.0 {
                    return Err("Duration?".into());
                }
                let start = fat(form)?;
                let intensity = Vary::parse(&f(form, "f-int"));
                let kcal = self.sport_kcal(id.as_deref(), &activity_id, minutes, intensity).ok_or("This activity is no longer in the list")?;
                let old = id.as_deref().and_then(|id| self.data.sport_log.iter().find(|e| e.id == id)).cloned();
                let e = match old {
                    Some(o) if copy => SportEntry { id: String::new(), start, minutes, kcal, intensity, ..o },
                    Some(o) => SportEntry { start, minutes, kcal, intensity, ..o },
                    None => {
                        let a = self.data.activity(&activity_id).ok_or("This activity is no longer in the list")?;
                        SportEntry { id: String::new(), start, minutes, activity_id: a.id.clone(), activity: a.name.clone(), kcal, intensity }
                    }
                };
                let is_new = e.id.is_empty();
                let e = if is_new { SportEntry { id: self.new_id(), ..e } } else { e };
                let undo = self.commit(vec![Op::put("sport_log", e.to_row())]);
                if is_new {
                    let text = format!("{} {} min · {} kcal", e.activity, fmt_qty(e.minutes), crate::html::kc(e.kcal));
                    self.toast(text, undo, Some(Dlg::Sport { id: Some(e.id.clone()), activity_id: e.activity_id.clone() }));
                }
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
                let unit_g = if unit == Unit::G { fnum(form, "f-ug")? } else { 0.0 };
                let units = unit == Unit::Pc || (unit_g > 0.0 && f(form, "f-dqu") == UNIT);
                let dq = fnum(form, "f-dq")?;
                let food = Food {
                    id: food_id,
                    name,
                    unit,
                    per: fnutr(form)?,
                    unit_g,
                    default_qty: if dq > 0.0 { dq } else if units { 1.0 } else { 100.0 },
                    default_units: units,
                    pinned: f(form, "f-pin") == "1",
                    barcode: f(form, "f-barcode"),
                    tags: parse_tags(&f(form, "f-tags")),
                };
                self.commit(vec![Op::put("foods", food.to_row())]);
                if then_log {
                    // On to its amount, as when it is picked in the Add window.
                    self.open(Dlg::Entry { id: None, food_id: food.id.clone() });
                    return Ok(false);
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
                    icon: crate::sport_icons::find(&f(form, "f-icon")).map(|i| i.key.to_string()).unwrap_or_default(),
                };
                self.commit(vec![Op::put("activities", a.to_row())]);
                if then_log {
                    self.open(Dlg::Sport { id: None, activity_id: a.id.clone() });
                    return Ok(false);
                }
            }
            Dlg::Scan { .. } => {}
            Dlg::Add { sport } => {
                // ↵ in the search: the first match.
                let Some((id, _)) = self.pick_matches(sport, true).into_iter().next() else {
                    return Err(if sport { "No activity matches: tap New activity" } else { "No food matches: tap New food" }.into());
                };
                self.pick(sport, &id);
                return Ok(false);
            }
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

/// The food dialog's parts that follow its unit: the basis of the values, and the unit weight and usual
/// amount (re-drawn from what is typed in them).
fn unit_lives(form: &Form) -> Vec<Live> {
    let u = Unit::parse(&f(form, "f-unit"));
    let ug = fnum(form, "f-ug").unwrap_or(0.0);
    let units = u == Unit::Pc || (ug > 0.0 && f(form, "f-dqu") == UNIT);
    let dq = fnum(form, "f-dq").ok().filter(|q| *q > 0.0).unwrap_or(if units { 1.0 } else { 100.0 });
    vec![Live::Html("f-basis", format!("per {}", u.basis())), Live::Html("f-amt", crate::view::food_amount(u, ug, dq, units))]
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
    for (i, id, name) in [(0, "f-kcal", "kcal"), (2, "f-fibre", "fibre"), (1, "f-protein", "protein")] {
        match found.per[i] {
            Some(x) => {
                let v = crate::html::field_num(r2(x), false);
                got.push(if i == 0 { format!("{v} kcal") } else { format!("{name} {v}") });
                out.push(Live::Value(id, v));
            }
            None => missing.push(name),
        }
    }
    // Values per 100 ml are taken as per 100 g: liquids are weighed too.
    let mut relabel = false;
    if !got.is_empty() && f(&form, "f-unit") != "g" {
        out.push(Live::Value("f-unit", "g".into()));
        form.insert("f-unit".into(), "g".into());
        relabel = true;
    }
    let mut portion_note = String::new();
    if let Some(p) = found.portion {
        // A printed portion is the unit when the food has none yet, and the usual amount becomes 1 unit.
        if fnum(&form, "f-ug").unwrap_or(0.0) <= 0.0 {
            form.insert("f-ug".into(), crate::html::field_num(r2(p), false));
            form.insert("f-dqu".into(), UNIT.into());
            form.insert("f-dq".into(), "1".into());
            relabel = true;
        }
        portion_note = format!("; a portion is {} g", crate::html::field_num(r2(p), false));
    }
    if relabel {
        out.extend(unit_lives(&form));
    }
    let msg = if text.trim().is_empty() {
        String::new()
    } else if got.is_empty() {
        "Nothing found yet: the text should hold lines such as “Énergie … kcal” and “Protéines … g”.".to_string()
    } else {
        let mut m = format!("Found per 100 {}: {}{portion_note}.", if found.ml { "ml, taken as 100 g" } else { "g" }, got.join(", "));
        if !missing.is_empty() {
            m.push_str(&format!(" Not found: {}.", missing.join(", ")));
        }
        m.push_str(" Check them against the label.");
        m
    };
    out.push(Live::Html("f-pmsg", crate::html::esc(&msg)));
    out
}

/// What a food list browses, in the Add window or the Foods tab: what is typed in its search, and its tag.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browse {
    pub q: String,
    /// FAVOURITES, ALL, UNTAGGED or one of the foods' tags.
    pub tag: String,
}

/// A food list's first choice: favourites and often logged foods.
pub const FAVOURITES: &str = "";
/// Every food, A→Z.
pub const ALL: &str = "*";
/// The last choice: the foods without a tag.
pub const UNTAGGED: &str = "~";

/// A number after a tap on − or + (`step` below 0 for −): to the next multiple of the step up or down, so
/// 1.5 units go to 2 or 1 and 123 g to 125 or 120. − never goes below `min`, and never up.
pub fn step_by(q: f64, step: f64, min: f64) -> f64 {
    let s = step.abs();
    if s == 0.0 {
        return q;
    }
    if step > 0.0 {
        (((q / s) + 1e-9).floor() + 1.0) * s
    } else {
        ((((q / s) - 1e-9).ceil() - 1.0) * s).max(min.min(q))
    }
}

/// A converted quantity, rounded the way people count it: whole grams, quarter units.
pub fn round_qty(q: f64, measure: &str) -> f64 {
    match measure {
        "g" if q >= 10.0 => q.round(),
        "g" => (q * 10.0).round() / 10.0,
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
        let bag = json!({"id":"bag","name":"Baguette","unit":"g","kcal":274,"protein":9,"carbs":56,"fat":1.2,"fibre":2.7,"default_qty":1,"default_portion":"unit","unit_g":250,"tags":"bread"});
        let mut t = Tables::default();
        t.foods.push(rice.as_object().unwrap().clone());
        t.foods.push(bag.as_object().unwrap().clone());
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
        // Harder than usual: +20 %; easier: −20 %, the harder one's +20 % taken out.
        let id = s.data.sport_log[0].id.clone();
        s.open(Dlg::Sport { id: Some(id), activity_id: "run".into() });
        let lv = s.live(&form(&[("f-min", "30"), ("f-int", "high")]), "f-int");
        assert!(lv.contains(&Live::Html("f-prev", crate::view::sport_line(420.0, 30.0))));
        s.save(&form(&[("f-min", "30"), ("f-int", "high"), ("f-date", "2026-12-01"), ("f-time", "10:00")])).unwrap();
        assert_eq!((s.data.sport_log[0].kcal, s.data.sport_log[0].intensity), (420.0, Vary::High));
        let id = s.data.sport_log[0].id.clone();
        s.open(Dlg::Sport { id: Some(id), activity_id: "run".into() });
        s.save(&form(&[("f-min", "30"), ("f-int", "low"), ("f-date", "2026-12-01"), ("f-time", "10:00")])).unwrap();
        assert_eq!(s.data.sport_log[0].kcal, 280.0);
    }

    #[test]
    fn activity_icons() {
        let mut s = state();
        // A new activity's icon follows its name until one is picked; an unknown key is no icon.
        s.open(Dlg::Activity { id: None, then_log: false });
        let lv = s.live(&form(&[("f-name", "Vélo")]), "f-name");
        assert!(lv.contains(&Live::Value("f-icon", "bike".into())));
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-icons", h) if h.contains(r#"data-v="bike" aria-pressed="true""#))));
        s.live(&form(&[("f-icon", "ski")]), "f-icon");
        assert!(s.live(&form(&[("f-name", "Vélo de route")]), "f-name").is_empty());
        s.save(&form(&[("f-name", "Vélo"), ("f-kph", "600"), ("f-icon", "ski")])).unwrap();
        assert_eq!(s.data.activities.iter().find(|a| a.name == "Vélo").unwrap().icon, "ski");
        s.open(Dlg::Activity { id: None, then_log: false });
        s.save(&form(&[("f-name", "Bad"), ("f-kph", "600"), ("f-icon", "nope")])).unwrap();
        assert_eq!(s.data.activities.iter().find(|a| a.name == "Bad").unwrap().icon, "");
        // An existing one keeps its own, whatever its name says.
        let id = s.data.activities.iter().find(|a| a.name == "Vélo").unwrap().id.clone();
        s.open(Dlg::Activity { id: Some(id), then_log: false });
        assert!(s.live(&form(&[("f-name", "Badminton")]), "f-name").is_empty());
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
        assert_eq!(s.save(&form(&[("f-name", "Hike"), ("f-kph", "450"), ("f-dmin", "120")])), Ok(false), "on to the session form");
        let hike = s.data.activities.iter().find(|a| a.name == "Hike").unwrap().clone();
        assert_eq!(hike.met, 6.0, "450 kcal/h at 75 kg");
        assert_eq!(s.dlg, Some(Dlg::Sport { id: None, activity_id: hike.id.clone() }));
        assert!(s.data.sport_log.is_empty(), "nothing logged until the amount is given");
        s.save(&form(&[("f-min", "120"), ("f-date", "2026-12-01"), ("f-time", "10:00")])).unwrap();
        let e = &s.data.sport_log[0];
        assert_eq!((e.activity.as_str(), e.minutes, e.kcal), ("Hike", 120.0, 900.0));
        assert_eq!(time::fmt_hm(e.start), "10:00");
        assert!(s.toast.as_ref().unwrap().edit.is_some());
    }

    #[test]
    fn units_in_the_log() {
        let mut s = state();
        // One tap: the usual amount, 1 unit.
        s.quick_food("bag");
        let e = s.data.food_log[0].clone();
        assert_eq!((e.qty, e.unit.as_str(), e.n.kcal), (1.0, "unit", 685.0));
        assert!(s.toast.as_ref().unwrap().text.contains("Baguette ×1"));
        // Switching to grams keeps the amount of food: 1 baguette = 250 g, and − / + go by 5 g instead of a unit.
        s.open(Dlg::Entry { id: Some(e.id.clone()), food_id: "bag".into() });
        assert_eq!(s.qu_prev, "unit");
        let lv = s.live(&form(&[("f-qty", "1"), ("f-qu", "g")]), "f-qu");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-qbox", h) if h.contains(r#"value="250""#) && h.contains(r#"data-v="5" data-m="5""#))), "{lv:?}");
        let lv = s.live(&form(&[("f-qty", "500"), ("f-qu", "unit")]), "f-qu");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-qbox", h) if h.contains(r#"value="2""#) && h.contains(r#"data-v="1" data-m="0.5""#))));
        s.save(&form(&[("f-qty", "3"), ("f-qu", "unit"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        let e = &s.data.food_log[0];
        assert_eq!((e.qty, e.unit.as_str(), e.n.kcal), (3.0, "unit", 2055.0));
        // A new entry in grams.
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "50"), ("f-qu", "g"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        assert_eq!(s.data.food_log.iter().find(|e| e.unit == "g").unwrap().n.kcal, 137.0);
        // − / +: one unit at a time, down to half a unit.
        let u = |q, d| step_by(q, d, 0.5);
        assert_eq!([u(1.0, 1.0), u(1.5, 1.0), u(0.5, 1.0), u(2.5, -1.0), u(1.0, -1.0), u(0.5, -1.0)], [2.0, 2.0, 1.0, 2.0, 0.5, 0.5]);
        // Grams by 5, minutes by 15, from whatever was typed; − stops at the step (or at a smaller typed value).
        let g = |q, d| step_by(q, d, 5.0);
        assert_eq!([g(123.0, 5.0), g(123.0, -5.0), g(125.0, 5.0), g(0.0, 5.0), g(5.0, -5.0), g(3.0, -5.0)], [125.0, 120.0, 130.0, 5.0, 5.0, 3.0]);
        let m = |q, d| step_by(q, d, 15.0);
        assert_eq!([m(60.0, 15.0), m(60.0, -15.0), m(50.0, -15.0), m(15.0, -15.0), m(10.0, 15.0)], [75.0, 45.0, 45.0, 15.0, 15.0]);
    }

    #[test]
    fn portion_size() {
        let mut s = state();
        // A baguette, bigger than usual: +20 %, shown in the toast.
        s.quick_food("bag");
        let id = s.data.food_log[0].id.clone();
        s.open(Dlg::Entry { id: Some(id.clone()), food_id: "bag".into() });
        let lv = s.live(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-size", "high")]), "f-size");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-prev", h) if h.contains("822"))), "{lv:?}");
        s.save(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-size", "high"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        let e = s.data.food_log[0].clone();
        assert_eq!((e.qty, e.size, e.n.kcal), (1.0, Vary::High, 822.0));
        // Edited, its own values are rescaled with the bigger size taken out: 2 smaller ones.
        s.open(Dlg::Entry { id: Some(id.clone()), food_id: "bag".into() });
        s.save(&form(&[("f-qty", "2"), ("f-qu", "unit"), ("f-size", "low"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        assert_eq!((s.data.food_log[0].size, s.data.food_log[0].n.kcal), (Vary::Low, 1096.0));
        // Counted in grams, a smaller baguette is its weight: 2 × 250 g × 0.8, and the portion buttons go.
        s.open(Dlg::Entry { id: Some(id.clone()), food_id: "bag".into() });
        let lv = s.live(&form(&[("f-qty", "2"), ("f-qu", "g"), ("f-size", "low")]), "f-qu");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-qbox", h) if h.contains(r#"value="400""#))), "{lv:?}");
        assert!(lv.contains(&Live::Html("f-sizebox", String::new())));
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-prev", h) if h.contains("1096"))), "{lv:?}");
        s.save(&form(&[("f-qty", "400"), ("f-qu", "g"), ("f-size", "low"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        assert_eq!((s.data.food_log[0].size, s.data.food_log[0].n.kcal), (Vary::Normal, 1096.0));
        // Back to units: the usual size again.
        s.open(Dlg::Entry { id: Some(id.clone()), food_id: "bag".into() });
        let lv = s.live(&form(&[("f-qty", "400"), ("f-qu", "unit")]), "f-qu");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-sizebox", h) if h.contains(r#"id="f-size""#))));
        // A usual and a bigger one at the same time stay two entries.
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-date", "2026-12-01"), ("f-time", "13:00")])).unwrap();
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-size", "high"), ("f-date", "2026-12-01"), ("f-time", "13:00")])).unwrap();
        assert_eq!(s.data.food_log.len(), 3);
        assert!(s.toast.as_ref().unwrap().text.contains("Baguette ×1 +20 % · 822 kcal"), "{:?}", s.toast);
    }

    #[test]
    fn again_now() {
        let mut s = state();
        let yday = time::fmt_date(s.today() - 1);
        // A bigger baguette yesterday at 08:00, logged again from its form: now, today, the same; the old one stays.
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        let fm = form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-size", "high"), ("f-date", yday.as_str()), ("f-time", "08:00")]);
        s.save(&fm).unwrap();
        let old = s.data.food_log[0].clone();
        s.goto_day(s.today() - 1);
        s.open(Dlg::Entry { id: Some(old.id.clone()), food_id: "bag".into() });
        assert!(s.again(&fm).unwrap());
        assert_eq!(s.data.food_log.len(), 2);
        let new = s.data.food_log.iter().find(|e| e.id != old.id).unwrap();
        assert_eq!((new.qty, new.unit.as_str(), new.size, new.n.kcal, new.at), (1.0, "unit", Vary::High, 822.0, time::floor_step(s.now)));
        assert_eq!(s.data.food_log.iter().find(|e| e.id == old.id), Some(&old));
        assert_eq!(s.day, s.today(), "the day shown is today, where the copy went");
        assert!(s.toast.as_ref().unwrap().text.contains("Baguette ×1 +20 %"));
        s.undo();
        assert_eq!(s.data.food_log, vec![old]);
        // A session: the same duration and intensity, ending now.
        s.open(Dlg::Sport { id: None, activity_id: "run".into() });
        let fm = form(&[("f-min", "60"), ("f-int", "high"), ("f-date", yday.as_str()), ("f-time", "10:00")]);
        s.save(&fm).unwrap();
        let run = s.data.sport_log[0].clone();
        s.open(Dlg::Sport { id: Some(run.id.clone()), activity_id: "run".into() });
        s.again(&fm).unwrap();
        let new = s.data.sport_log.iter().find(|e| e.id != run.id).unwrap();
        assert_eq!((new.minutes, new.kcal, new.intensity, new.start), (60.0, 840.0, Vary::High, time::floor_step(s.now - 60)));
        assert_eq!(s.data.sport_log.len(), 2);
    }

    #[test]
    fn same_time_merges() {
        let mut s = state();
        // Twice the same food, counted the same way, at the same time: one entry ×2.
        s.quick_food("bag");
        s.quick_food("bag");
        assert_eq!(s.data.food_log.len(), 1);
        let e = s.data.food_log[0].clone();
        assert_eq!((e.qty, e.n.kcal), (2.0, 1370.0));
        assert!(s.toast.as_ref().unwrap().text.contains("×2"));
        s.undo();
        assert_eq!((s.data.food_log.len(), s.data.food_log[0].qty), (1, 1.0), "undo takes the second one back out");
        // In grams it is another entry; moved to another time it stays apart.
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "50"), ("f-qu", "g"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        s.open(Dlg::Entry { id: None, food_id: "bag".into() });
        s.save(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-date", "2026-12-01"), ("f-time", "08:00")])).unwrap();
        assert_eq!(s.data.food_log.len(), 3);
        // Editing that one onto 12:00 merges it into the 12:00 unit entry, and the edited one goes.
        let early = s.data.food_log.iter().find(|e| time::fmt_hm(e.at) == "08:00").unwrap().id.clone();
        s.open(Dlg::Entry { id: Some(early.clone()), food_id: "bag".into() });
        s.save(&form(&[("f-qty", "1"), ("f-qu", "unit"), ("f-date", "2026-12-01"), ("f-time", "12:00")])).unwrap();
        assert_eq!(s.data.food_log.len(), 2);
        assert!(s.data.food_log.iter().all(|e| e.id != early));
        assert_eq!(s.data.food_log.iter().find(|e| e.unit == "unit").unwrap().qty, 2.0);
        s.undo();
        assert_eq!(s.data.food_log.len(), 3);
    }

    #[test]
    fn food_with_a_unit() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let base = [("f-name", "Pain de mie"), ("f-unit", "g"), ("f-kcal", "263"), ("f-protein", "8"), ("f-dq", "2"), ("f-dqu", "unit")];
        let with = |extra: &[(&'static str, &'static str)]| {
            let mut v: Vec<(&str, &str)> = base.to_vec();
            v.extend_from_slice(extra);
            form(&v)
        };
        assert!(s.save(&with(&[("f-ug", "x")])).is_err());
        s.save(&with(&[("f-ug", "27"), ("f-tags", "Bread, breakfast")])).unwrap();
        let f = s.data.foods.iter().find(|f| f.name == "Pain de mie").unwrap().clone();
        assert_eq!(f.measures(), vec!["g", "unit"]);
        assert_eq!(f.default_amount(), (2.0, "unit".to_string()));
        assert_eq!(f.tags, vec!["bread", "breakfast"]);
        // Without a unit weight, the usual amount is in grams.
        s.open(Dlg::Food { id: Some(f.id.clone()), prefill: None, then_log: false });
        s.save(&form(&[("f-name", "Pain de mie"), ("f-unit", "g"), ("f-kcal", "250"), ("f-ug", ""), ("f-dq", "2"), ("f-dqu", "unit"), ("f-tags", "bread, breakfast")])).unwrap();
        let f = s.data.food(&f.id).unwrap().clone();
        assert_eq!((f.measures(), f.default_amount()), (vec!["g".to_string()], (2.0, "g".to_string())));
        // A food per unit has no grams at all.
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        s.save(&form(&[("f-name", "Egg"), ("f-unit", "unit"), ("f-kcal", "72"), ("f-ug", "50"), ("f-dq", "")])).unwrap();
        let egg = s.data.foods.iter().find(|f| f.name == "Egg").unwrap();
        assert_eq!((egg.unit_g, egg.default_amount()), (0.0, (1.0, "unit".to_string())));
        // The unit select redraws the amounts; the unit weight redraws the usual amount's choices.
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let lv = s.live(&form(&[("f-unit", "unit"), ("f-dq", "")]), "f-unit");
        assert!(lv.contains(&Live::Html("f-basis", "per unit".into())));
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-amt", h) if !h.contains("f-ug"))));
        let lv = s.live(&form(&[("f-ug", "30"), ("f-dqu", "g")]), "f-ug");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-dqu", h) if h.contains(r#"value="unit""#))));
        // A new food needs its kcal per 100 g.
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        assert!(s.save(&form(&[("f-name", "X"), ("f-unit", "g"), ("f-kcal", ""), ("f-dq", "")])).unwrap_err().contains("per 100 g"));
        // A typed group shows as a pressed button.
        let lv = s.live(&form(&[("f-tags", "bread, snacks")]), "f-tags");
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-tagchips", h) if h.contains(r#"data-v="snacks" aria-pressed="true""#) && h.contains(r#"data-v="breakfast" aria-pressed="false""#))));
    }

    #[test]
    fn browse_by_group() {
        let mut s = state();
        s.open(Dlg::Add { sport: false });
        assert!(s.logging());
        assert_eq!(s.pick.tag, FAVOURITES);
        assert_eq!(s.pick_list(false, true), vec!["rice"], "the pinned food");
        s.pick.tag = ALL.into();
        assert_eq!(s.pick_list(false, true), vec!["bag", "rice"], "A→Z");
        s.pick.tag = "bread".into();
        assert_eq!(s.pick_list(false, true), vec!["bag"]);
        s.pick.tag = UNTAGGED.into();
        assert_eq!(s.pick_list(false, true), vec!["rice"]);
        // The search finds a group's foods by its name too.
        s.pick.q = "brea".into();
        assert_eq!(s.pick_matches(false, true), vec![("bag".to_string(), "Baguette".to_string())]);
        // The Foods tab browses on its own: the window leaves it as it was.
        assert_eq!(s.foods_tab, Browse::default());
        assert!(s.pick_matches(false, false).is_empty());
        // A food created from a group belongs to it, from the window or from the Foods tab.
        s.pick.tag = "bread".into();
        s.open(Dlg::Food { id: None, prefill: None, then_log: true });
        assert!(crate::view::dialog(&s).contains(r#"id="f-tags" data-i="f-tags" value="bread""#));
        s.foods_tab.tag = UNTAGGED.into();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        assert!(!s.logging());
        assert!(crate::view::dialog(&s).contains(r#"id="f-tags" data-i="f-tags" value="""#));
        s.foods_tab.tag = "bread".into();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        assert!(crate::view::dialog(&s).contains(r#"id="f-tags" data-i="f-tags" value="bread""#));
        assert_eq!(s.pick_list(true, true), vec!["run"]);
    }

    #[test]
    fn paste_a_label() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let mut fm = form(&[("f-unit", "unit"), ("f-dqu", "g"), ("f-ug", "")]);
        fm.insert("f-paste".into(), "Pour 100 ml | par verre (250 ml)\nÉnergie 190 kJ / 45 kcal\nGlucides 10,4 g\nProtéines 0,7 g".into());
        let lv = s.live(&fm, "f-paste");
        assert!(lv.contains(&Live::Value("f-kcal", "45".into())));
        assert!(lv.contains(&Live::Value("f-unit", "g".into())), "millilitres are taken as grams");
        assert!(lv.contains(&Live::Html("f-basis", "per 100 g".into())));
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-amt", h) if h.contains(r#"value="250""#))), "the glass is the unit");
        let msg = lv.iter().find_map(|l| if let Live::Html("f-pmsg", m) = l { Some(m.clone()) } else { None }).unwrap();
        assert!(msg.contains("45 kcal") && msg.contains("Not found: fibre") && msg.contains("taken as 100 g"), "{msg}");
    }

    #[test]
    fn fill_from_a_label() {
        let mut s = state();
        s.open(Dlg::Food { id: None, prefill: None, then_log: false });
        let it = OffItem { name: "Biscuits".into(), per: Nutr { kcal: 480.0, ..Default::default() }, unit: Unit::G, portion: 12.5, ..Default::default() };
        let lv = s.item_fill(&it);
        assert!(lv.iter().any(|l| matches!(l, Live::Html("f-amt", h) if h.contains(r#"id="f-ug" data-i="f-ug" inputmode="decimal" value="12.5""#) && h.contains(r#"<option value="unit" selected>"#))));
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
