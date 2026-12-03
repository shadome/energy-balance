//! The screens, written as HTML strings from the state. Elements carry `data-a` (an action on click),
//! `data-i` (an input to react to) and `data-f` (a form to submit); the browser layer dispatches them.

use crate::chart;
use crate::energy;
use crate::html::*;
use crate::model::*;
use crate::state::{Dlg, State, Tab};
use crate::time::{self, DAY};
use std::fmt::Write;

macro_rules! w {
    ($o:expr, $($t:tt)*) => { let _ = write!($o, $($t)*); };
}

pub fn app(st: &State) -> String {
    let mut o = String::new();
    o.push_str(&header(st));
    o.push_str(r#"<main class="main">"#);
    o.push_str(&match st.tab {
        Tab::Day => day_view(st),
        Tab::Month => month_view(st),
        Tab::Foods => foods_view(st),
        Tab::Sport => sport_view(st),
        Tab::Settings => settings_view(st),
    });
    o.push_str("</main>");
    o
}

fn sync_badge(st: &State) -> (String, &'static str) {
    if st.url.is_empty() {
        ("Set up".into(), "warn")
    } else if st.busy {
        ("Syncing".into(), "busy")
    } else if st.error.is_some() {
        (if st.outbox.is_empty() { "Error".into() } else { format!("{} unsent", st.outbox.len()) }, "warn")
    } else if !st.outbox.is_empty() {
        (format!("{} unsent", st.outbox.len()), "busy")
    } else if let Some(t) = st.last_sync {
        (format!("✓ {}", time::fmt_hm(t)), "ok")
    } else {
        ("Not synced".into(), "busy")
    }
}

fn header(st: &State) -> String {
    let mut o = String::from(r#"<header class="top"><nav class="tabs">"#);
    for (t, v, label) in [(Tab::Day, "day", "Day"), (Tab::Month, "month", "Month"), (Tab::Foods, "foods", "Foods"), (Tab::Sport, "sport", "Sport")] {
        w!(o, r#"<button type="button" data-a="tab" data-v="{v}" aria-pressed="{}">{label}</button>"#, st.tab == t);
    }
    w!(
        o,
        r#"<button type="button" class="gear" data-a="tab" data-v="settings" aria-label="Settings" aria-pressed="{}">{ICON_GEAR}</button></nav>"#,
        st.tab == Tab::Settings
    );
    let (txt, cls) = sync_badge(st);
    w!(o, r#"<button type="button" class="sync {cls}" data-a="sync" title="Sync with the sheet">{}</button></header>"#, esc(&txt));
    o
}

pub fn nutr_line(n: &Nutr) -> String {
    format!(
        "<b>{}</b> kcal · P <b>{}</b> · C <b>{}</b> · F <b>{}</b> · Fibre <b>{}</b>",
        kc(n.kcal),
        gr(n.protein),
        gr(n.carbs),
        gr(n.fat),
        gr(n.fibre)
    )
}

fn minutes(m: f64) -> String {
    let m = m.round() as i64;
    if m >= 60 {
        format!("{}h{:02}", m / 60, m % 60)
    } else {
        format!("{m}′")
    }
}

// ---------------------------------------------------------------- Day

fn day_view(st: &State) -> String {
    let d = &st.data;
    let day = st.day;
    let today = st.today();
    let sum = st.summary(day);
    let mut o = String::new();
    let tag = match day - today {
        0 => "Today",
        -1 => "Yesterday",
        1 => "Tomorrow",
        _ => "",
    };
    w!(
        o,
        r#"<div class="nav"><button type="button" class="ib" data-a="day-prev" aria-label="Previous day">{ICON_PREV}</button><button type="button" class="title" data-a="day-today">{}{}</button><button type="button" class="ib" data-a="day-next" aria-label="Next day">{ICON_NEXT}</button></div>"#,
        time::day_label(day),
        if tag.is_empty() { String::new() } else { format!(" <small>{tag}</small>") }
    );
    // Totals.
    let burnt_main = sum.burnt_now.unwrap_or(sum.burnt);
    let bal = sum.balance();
    w!(o, r#"<div class="stats"><div class="st"><span>Eaten</span><b>{}</b></div>"#, kc(sum.eaten.kcal));
    match sum.burnt_now {
        Some(_) => {
            w!(o, r#"<div class="st"><span>Burnt so far</span><b>{}</b><i>/ {} by 04:00</i></div>"#, kc(burnt_main), kc(sum.burnt));
        }
        None => {
            w!(o, r#"<div class="st"><span>Burnt</span><b>{}</b></div>"#, kc(burnt_main));
        }
    }
    w!(
        o,
        r#"<div class="st"><span>Balance</span><b class="{}">{}</b></div></div>"#,
        if bal > 0.0 { "pos" } else { "neg" },
        signed(bal)
    );
    w!(
        o,
        r#"<div class="macros">P <b>{}</b> · C <b>{}</b> · F <b>{}</b> · Fibre <b>{}</b> g<span class="grow"></span>Sport <b>{}</b></div>"#,
        gr(sum.eaten.protein),
        gr(sum.eaten.carbs),
        gr(sum.eaten.fat),
        gr(sum.eaten.fibre),
        if sum.sport_min > 0.0 { minutes(sum.sport_min) } else { "–".into() }
    );
    // Chart.
    w!(
        o,
        r#"<div class="chartbox"><div class="legend"><span class="k kb"></span>Burnt<span class="k ke"></span>Eaten<span class="grow"></span><span id="chr">{}</span></div>{}</div>"#,
        if day == today { format!("now {}", time::fmt_hm(st.now)) } else { String::new() },
        chart::day_chart(d, day, st.now)
    );
    // Food.
    w!(
        o,
        r#"<section class="grp"><div class="ghead"><span>Food</span><span class="acts"><button type="button" class="mini" data-a="scan-log">{ICON_SCAN}Scan</button><button type="button" class="mini" data-a="new-food-log">{ICON_PLUS}New</button></span></div><label class="search">{ICON_SEARCH}<input id="food-q" data-i="food-q" type="search" placeholder="Search foods" autocomplete="off" value="{}"></label><div class="chips" id="fchips">{}</div>"#,
        esc(&st.food_q),
        food_chips(st)
    );
    let entries: Vec<&FoodEntry> = d.food_entries(day).collect();
    if entries.is_empty() {
        o.push_str(r#"<p class="empty">Nothing logged. Tap a food above.</p>"#);
    } else {
        o.push_str(r#"<div class="log"><div class="lh"><span>Time</span><span>Food</span><span></span><span>kcal</span><span>P·C·F</span></div>"#);
        for e in entries {
            w!(
                o,
                r#"<button type="button" class="lr" data-a="entry" data-id="{}"><span class="t">{}</span><span class="n">{}</span><span class="q">{}</span><span class="k">{}</span><span class="m">{}·{}·{}</span></button>"#,
                esc(&e.id),
                time::fmt_hm(e.at),
                esc(&e.food),
                if e.is_one_off() && e.unit == "pc" && e.qty == 1.0 { String::new() } else { measure_label(e.qty, &e.unit) },
                kc(e.n.kcal),
                gr(e.n.protein),
                gr(e.n.carbs),
                gr(e.n.fat)
            );
        }
        o.push_str("</div>");
    }
    o.push_str("</section>");
    // Sport.
    o.push_str(r#"<section class="grp"><div class="ghead"><span>Sport</span><span class="acts">"#);
    w!(o, r#"<button type="button" class="mini" data-a="new-act-log">{ICON_PLUS}New</button></span></div><div class="chips">"#);
    let quick = st.quick_activities();
    if quick.is_empty() {
        o.push_str(r#"<span class="hint">Add activities in the Sport tab.</span>"#);
    }
    for a in quick {
        w!(
            o,
            r#"<button type="button" class="chip" data-a="qs" data-id="{}">{}<small>{}</small></button>"#,
            esc(&a.id),
            esc(&a.name),
            minutes(a.default_min)
        );
    }
    o.push_str("</div>");
    let sports: Vec<&SportEntry> = d.sport_entries(day).collect();
    if !sports.is_empty() {
        o.push_str(r#"<div class="log sl">"#);
        for e in sports {
            let extra = energy::sport_extra(&d.settings, e);
            w!(
                o,
                r#"<button type="button" class="lr" data-a="sport" data-id="{}"><span class="t">{}</span><span class="n">{}</span><span class="q">{}</span><span class="k">{}</span><span class="m">+{} net</span></button>"#,
                esc(&e.id),
                time::fmt_hm(e.start),
                esc(&e.activity),
                minutes(e.minutes),
                kc(e.kcal),
                kc(extra)
            );
        }
        o.push_str("</div>");
    }
    o.push_str("</section>");
    o
}

/// The food buttons of the day view: usual foods, or search results.
pub fn food_chips(st: &State) -> String {
    let mut o = String::new();
    let q = st.food_q.trim();
    let list: Vec<&Food> = if q.is_empty() { st.quick_foods() } else { st.search_foods(q).into_iter().take(30).collect() };
    for f in &list {
        let (qty, m) = f.default_amount();
        w!(
            o,
            r#"<button type="button" class="chip{}" data-a="qf" data-id="{}">{}<small>{} · {}</small></button>"#,
            if f.pinned { " pinned" } else { "" },
            esc(&f.id),
            esc(&f.name),
            esc(&measure_label(qty, &m)),
            kc(f.nutr_for(qty, &m).kcal)
        );
    }
    if q.is_empty() {
        if list.is_empty() && st.data.foods.is_empty() {
            o.push_str(r#"<span class="hint">No foods yet: tap New, or Scan a pack.</span>"#);
        } else if list.is_empty() {
            o.push_str(r#"<span class="hint">Search, or pin foods with ★ in Foods: pinned and most-logged foods show here.</span>"#);
        }
    } else {
        w!(o, r#"<button type="button" class="chip ghost" data-a="new-food-log" data-v="{0}">{ICON_PLUS}New food “{0}”</button>"#, esc(q));
    }
    o
}

// ---------------------------------------------------------------- Month

fn month_view(st: &State) -> String {
    let (y, m) = st.month;
    let first = time::days_from_civil(y, m, 1);
    let n = time::days_in_month(y, m) as i64;
    let today = st.today();
    let mut o = String::new();
    w!(
        o,
        r#"<div class="nav"><button type="button" class="ib" data-a="mon-prev" aria-label="Previous month">{ICON_PREV}</button><button type="button" class="title" data-a="mon-today">{}</button><button type="button" class="ib" data-a="mon-next" aria-label="Next month">{ICON_NEXT}</button></div><div class="cal">"#,
        time::month_label(y, m)
    );
    for i in 0..7 {
        w!(o, r#"<span class="wd">{}</span>"#, &time::weekday_short(i)[..2]);
    }
    for _ in 0..time::weekday(first) {
        o.push_str(r#"<span class="blank"></span>"#);
    }
    let (mut days, mut eaten, mut bal, mut sport, mut prot) = (0, 0.0, 0.0, 0.0, 0.0);
    for i in 0..n {
        let day = first + i;
        let s = st.summary(day);
        let mut cls = String::from("cell");
        if day == today {
            cls.push_str(" today");
        }
        if day == st.day {
            cls.push_str(" sel");
        }
        if day > today {
            cls.push_str(" future");
        }
        w!(o, r#"<button type="button" class="{cls}" data-a="open-day" data-v="{day}"><span class="dn">{}</span>"#, i + 1);
        if s.sport_min > 0.0 {
            w!(o, r#"<span class="sp">{}</span>"#, minutes(s.sport_min));
        }
        if s.entries > 0 {
            let b = s.balance();
            let pct = (b.abs() / 1000.0).min(1.0) * 100.0;
            w!(
                o,
                r#"<b class="bal">{}</b><span class="ek">{}</span><i class="bar {}" style="width:{pct:.0}%"></i>"#,
                signed(b),
                kc(s.eaten.kcal),
                if b > 0.0 { "pos" } else { "neg" }
            );
            if day < today {
                days += 1;
                eaten += s.eaten.kcal;
                bal += b;
                prot += s.eaten.protein;
            }
        }
        sport += s.sport_min;
        o.push_str("</button>");
    }
    o.push_str("</div>");
    o.push_str(r#"<div class="calkey"><span class="k kb"></span>deficit<span class="k ke"></span>surplus<span class="grow"></span>bar full at 1000 kcal</div>"#);
    if days > 0 {
        let dn = days as f64;
        w!(
            o,
            r#"<div class="msum"><div class="st"><span>Full days</span><b>{days}</b></div><div class="st"><span>Avg eaten</span><b>{}</b></div><div class="st"><span>Avg balance</span><b>{}</b></div><div class="st"><span>Avg protein</span><b>{}</b></div><div class="st"><span>Sport</span><b>{}</b></div></div>"#,
            kc(eaten / dn),
            signed(bal / dn),
            gr(prot / dn),
            minutes(sport)
        );
        w!(o, r#"<p class="note">Averages over the days before today that have food logged; balance total {}.</p>"#, signed(bal));
    }
    o
}

// ---------------------------------------------------------------- Dictionaries

fn foods_view(st: &State) -> String {
    let mut o = String::new();
    w!(
        o,
        r#"<div class="toolbar"><label class="search">{ICON_SEARCH}<input id="dict-q" data-i="dict-q" type="search" placeholder="Search {} foods" autocomplete="off" value="{}"></label><button type="button" class="mini" data-a="scan-dict">{ICON_SCAN}Scan</button><button type="button" class="mini" data-a="new-food">{ICON_PLUS}New</button></div>"#,
        st.data.foods.len(),
        esc(&st.dict_q)
    );
    o.push_str(r#"<div class="tbl tf"><div class="th"><span>Food</span><span>per</span><span>kcal</span><span>P</span><span>C</span><span>F</span><span>Fi</span><span>Pin</span></div><div id="dlist">"#);
    o.push_str(&dict_rows(st));
    o.push_str("</div></div>");
    o
}

pub fn dict_rows(st: &State) -> String {
    let mut o = String::new();
    let list = st.search_foods(&st.dict_q);
    if list.is_empty() {
        o.push_str(r#"<p class="empty">No foods. Tap New, or Scan a barcode.</p>"#);
    }
    for f in list {
        w!(
            o,
            r#"<div class="tr" data-a="edit-food" data-id="{0}" role="button" tabindex="0"><span class="n">{1}</span><span class="u">{2}</span><span>{3}</span><span>{4}</span><span>{5}</span><span>{6}</span><span>{7}</span><button type="button" class="pin" data-a="pin-food" data-id="{0}" aria-pressed="{8}" aria-label="Pin">{9}</button></div>"#,
            esc(&f.id),
            esc(&f.name),
            if f.unit == Unit::Pc { "pc".to_string() } else { format!("100 {}", f.unit.code()) },
            kc(f.per.kcal),
            gr(f.per.protein),
            gr(f.per.carbs),
            gr(f.per.fat),
            gr(f.per.fibre),
            f.pinned,
            if f.pinned { "★" } else { "☆" }
        );
    }
    o
}

fn sport_view(st: &State) -> String {
    let mut o = String::new();
    w!(
        o,
        r#"<div class="toolbar"><label class="search">{ICON_SEARCH}<input id="act-q" data-i="act-q" type="search" placeholder="Search {} activities" autocomplete="off" value="{}"></label><button type="button" class="mini" data-a="new-act">{ICON_PLUS}New</button></div>"#,
        st.data.activities.len(),
        esc(&st.act_q)
    );
    o.push_str(r#"<div class="tbl ta"><div class="th"><span>Activity</span><span>kcal/h</span><span>usual</span><span>Pin</span></div><div id="alist">"#);
    o.push_str(&act_rows(st));
    o.push_str("</div></div>");
    o.push_str(r#"<p class="note">kcal/h is the total burnt during the activity, basal included: the day view only adds the part above your basal rate.</p>"#);
    o
}

pub fn act_rows(st: &State) -> String {
    let mut o = String::new();
    let list = st.search_activities(&st.act_q);
    if list.is_empty() {
        o.push_str(r#"<p class="empty">No activities. Tap New.</p>"#);
    }
    for a in list {
        w!(
            o,
            r#"<div class="tr" data-a="edit-act" data-id="{0}" role="button" tabindex="0"><span class="n">{1}</span><span>{2}</span><span>{3}</span><button type="button" class="pin" data-a="pin-act" data-id="{0}" aria-pressed="{4}" aria-label="Pin">{5}</button></div>"#,
            esc(&a.id),
            esc(&a.name),
            kc(a.kcal_per_hour),
            minutes(a.default_min),
            a.pinned,
            if a.pinned { "★" } else { "☆" }
        );
    }
    o
}

// ---------------------------------------------------------------- Settings

fn settings_view(st: &State) -> String {
    let s = &st.data.settings;
    let (aw, sl) = energy::rates(s);
    let mut o = String::new();
    w!(
        o,
        r#"<section class="grp"><div class="ghead"><span>Energy</span></div><form class="form" data-f="settings">
<label class="fl w2">Maintenance · kcal/day<input id="s-maint" inputmode="decimal" value="{}"></label>
<label class="fl">Sleep from<input id="s-from" type="time" value="{}"></label>
<label class="fl">Sleep to<input id="s-to" type="time" value="{}"></label>
<label class="fl w2">Asleep ÷ awake rate<input id="s-ratio" inputmode="decimal" value="{}"></label>
<button class="btn primary w2">Save</button></form>
<p class="note">Maintenance is what you burn on a day without sport. Awake {} kcal/h, asleep {} kcal/h. Days run from 04:00 to 04:00.</p></section>"#,
        fmt_qty(s.maintenance),
        time::fmt_hm(s.sleep_from),
        time::fmt_hm(s.sleep_to),
        fmt_qty(s.sleep_ratio),
        kc(aw * 60.0),
        kc(sl * 60.0)
    );
    let status = match (&st.error, st.last_sync) {
        (Some(e), _) => format!("Last attempt failed: {}", esc(e)),
        (None, Some(t)) => format!("Last sync {} {}", time::day_label(time::day_of(t)), time::fmt_hm(t)),
        (None, None) => "Not synced yet".into(),
    };
    w!(
        o,
        r#"<section class="grp"><div class="ghead"><span>Google Sheet</span></div><form class="form" data-f="cfg">
<label class="fl w4">Web app URL<input id="c-url" type="url" autocomplete="off" placeholder="https://script.google.com/macros/s/…/exec" value="{}"></label>
<label class="fl w4">Key<input id="c-key" type="password" autocomplete="off" value="{}"></label>
<button class="btn primary w4">Save and sync</button></form>
<p class="note">{status}. {} change(s) waiting to be sent.</p>
<div class="row2"><button type="button" class="btn" data-a="sync">{ICON_SYNC}Sync now</button><button type="button" class="btn" data-a="discard"{}>Discard unsent</button></div></section>"#,
        esc(&st.url),
        esc(&st.key),
        st.outbox.len(),
        if st.outbox.is_empty() || st.busy { " disabled" } else { "" }
    );
    w!(
        o,
        r#"<section class="grp"><div class="ghead"><span>Label photos · Claude</span></div><form class="form" data-f="ai">
<label class="fl w4">Claude API key<input id="a-key" type="password" autocomplete="off" placeholder="sk-ant-…" value="{}"></label>
<label class="fl w4">Model<select id="a-model">"#,
        esc(&st.ai_key)
    );
    for (id, label, _, _) in crate::label::MODELS {
        w!(o, r#"<option value="{id}"{}>{label}</option>"#, if st.ai_model == id { " selected" } else { "" });
    }
    o.push_str(r#"</select></label><button class="btn primary w4">Save</button></form>
<p class="note">Optional: reads a photo of a nutrition table into the food form. The key stays on this phone. Each photo is shrunk on the phone before it is sent to Anthropic (usually 30–100 KB, never over 250 KB); the cost of each read is shown after it. Create a key at console.anthropic.com (billed separately from a Claude subscription) and set a monthly spend limit there.</p></section>"#);
    o.push_str(r#"<p class="note">Energy Balance · your data lives in your Google Sheet; this phone keeps a copy so the app works offline. Product lookups: Open Food Facts (ODbL).</p>"#);
    o
}

// ---------------------------------------------------------------- Toast

pub fn toast(st: &State) -> String {
    let Some(t) = &st.toast else { return String::new() };
    let mut o = format!(r#"<div class="toast"><span class="tt">{}</span>"#, esc(&t.text));
    if t.edit.is_some() {
        o.push_str(r#"<button type="button" class="mini" data-a="toast-edit">Edit</button>"#);
    }
    if !t.undo.is_empty() {
        o.push_str(r#"<button type="button" class="mini" data-a="undo">Undo</button>"#);
    }
    o.push_str("</div>");
    o
}

// ---------------------------------------------------------------- Dialogs

fn dlg_head(title: &str) -> String {
    format!(
        r#"<div class="dh"><h2>{}</h2><button type="button" class="ib" data-a="close" aria-label="Close">{ICON_CLOSE}</button></div>"#,
        esc(title)
    )
}

fn dlg_foot(can_delete: bool, save: &str) -> String {
    format!(
        r#"<p class="err" id="f-err"></p><div class="df">{}<button type="button" class="btn" data-a="close">Cancel</button><button class="btn primary">{save}</button></div>"#,
        if can_delete { r#"<button type="button" class="btn del" data-a="delete">Delete</button>"# } else { "<span></span>" }
    )
}

fn when_fields(t: time::Min, label: &str) -> String {
    format!(
        r#"<label class="fl w2">{label} date<input id="f-date" data-i="f-date" type="date" value="{}"></label><label class="fl w2">{label} time<input id="f-time" data-i="f-time" type="time" value="{}"></label>"#,
        time::fmt_date(t.div_euclid(DAY)),
        time::fmt_hm(t)
    )
}

fn nutr_fields(n: Option<&Nutr>) -> String {
    let mut o = String::new();
    for (i, (k, label)) in NUTR_KEYS.iter().zip(["kcal", "Protein", "Carbs", "Fat", "Fibre"]).enumerate() {
        w!(
            o,
            r#"<label class="fl">{label}<input id="f-{k}" inputmode="decimal" value="{}"></label>"#,
            n.map(|n| field_num(r2(n.get(i)), true)).unwrap_or_default()
        );
    }
    o
}

pub fn dialog(st: &State) -> String {
    let Some(d) = &st.dlg else { return String::new() };
    let data = &st.data;
    let mut o = String::from(r#"<form class="dlgf" data-f="dlg" autocomplete="off">"#);
    match d {
        Dlg::Entry { id, food_id } => {
            let old = id.as_deref().and_then(|id| data.food_log.iter().find(|e| e.id == id));
            let food = data.food(food_id);
            let (measures, measure) = st.entry_measures(id.as_deref(), food_id);
            let (name, qty, at) = match (old, food) {
                (Some(e), _) => (e.food.clone(), e.qty, e.at),
                (None, Some(f)) => (f.name.clone(), f.default_amount().0, st.view_now()),
                (None, None) => ("?".into(), 0.0, st.view_now()),
            };
            o.push_str(&dlg_head(&name));
            o.push_str(r#"<div class="fg">"#);
            o.push_str(&when_fields(at, ""));
            if measures.len() > 1 {
                w!(
                    o,
                    r#"<label class="fl w2">Quantity<input id="f-qty" data-i="f-qty" inputmode="decimal" value="{}"></label><label class="fl w2">Of<select id="f-qu" data-i="f-qu">"#,
                    field_num(qty, false)
                );
                for m in &measures {
                    let label = match (m.as_str(), food) {
                        ("g" | "ml", _) => m.clone(),
                        ("pc", _) => "pieces".into(),
                        (_, Some(f)) => format!("{m} ({} {})", fmt_qty(f.size_of(m).unwrap_or(0.0)), f.unit.code()),
                        _ => m.clone(),
                    };
                    w!(o, r#"<option value="{}"{}>{}</option>"#, esc(m), if *m == measure { " selected" } else { "" }, esc(&label));
                }
                o.push_str("</select></label>");
            } else {
                w!(
                    o,
                    r#"<label class="fl w2">Quantity<span class="iu"><input id="f-qty" data-i="f-qty" inputmode="decimal" value="{}"><i>{}</i></span></label>"#,
                    field_num(qty, false),
                    esc(if measure == "pc" { "pieces" } else { &measure })
                );
            }
            o.push_str("</div>");
            let n = st.entry_nutr(id.as_deref(), food_id, qty, &measure).unwrap_or_default();
            w!(o, r#"<p class="prev" id="f-prev">{}</p>"#, nutr_line(&n));
            o.push_str(r#"<p class="note">The values follow the quantity. To change them, edit the food in the Foods tab.</p>"#);
            o.push_str(&dlg_foot(old.is_some(), "Save"));
        }
        Dlg::Sport { id, activity_id } => {
            let old = id.as_deref().and_then(|id| data.sport_log.iter().find(|e| e.id == id));
            let act = data.activity(activity_id);
            let mins = old.map(|e| e.minutes).or(act.map(|a| a.default_min)).unwrap_or(60.0);
            let start = old.map(|e| e.start).unwrap_or_else(|| st.sport_start_for(mins));
            let title = old.map(|e| e.activity.clone()).or(act.map(|a| a.name.clone())).unwrap_or_else(|| "?".into());
            o.push_str(&dlg_head(&title));
            w!(
                o,
                r#"<div class="fg"><label class="fl w2">Duration<span class="iu"><input id="f-min" data-i="f-min" inputmode="decimal" value="{}"><i>min</i></span></label><span class="w2"></span>"#,
                field_num(mins, false)
            );
            o.push_str(&when_fields(start, "Start"));
            o.push_str("</div>");
            let k = st.sport_kcal(id.as_deref(), activity_id, mins).unwrap_or(0.0);
            w!(o, r#"<p class="prev" id="f-prev">{}</p>"#, sport_line(k, mins));
            o.push_str(r#"<p class="note">Start follows “now − duration” until you change it. The kcal follow the duration; to change the rate, edit the activity in the Sport tab.</p>"#);
            o.push_str(&dlg_foot(old.is_some(), "Save"));
        }
        Dlg::Food { id, prefill, then_log } => {
            let old = id.as_deref().and_then(|id| data.food(id));
            let (name, unit, per, (dq, dm), pinned, barcode, portions) = match (old, prefill) {
                (Some(f), _) => (
                    f.name.clone(),
                    f.unit,
                    Some(f.per),
                    f.default_amount(),
                    f.pinned,
                    f.barcode.clone(),
                    f.portions.iter().map(|p| (p.name.clone(), p.size)).collect::<Vec<_>>(),
                ),
                (None, Some(p)) => {
                    let ps: Vec<(String, f64)> = if p.portion > 0.0 && p.unit != Unit::Pc {
                        let n = p.portion_name.trim().to_lowercase();
                        vec![(if n.is_empty() { "portion".into() } else { n }, p.portion)]
                    } else {
                        Vec::new()
                    };
                    let amount = match ps.first() {
                        Some((n, _)) => (1.0, n.clone()),
                        None if p.unit == Unit::Pc => (1.0, "pc".into()),
                        None => (100.0, p.unit.code().to_string()),
                    };
                    let per = if p.per == Nutr::default() { None } else { Some(p.per) };
                    (p.name.clone(), p.unit, per, amount, false, p.code.clone(), ps)
                }
                (None, None) => (String::new(), Unit::G, None, (100.0, "g".into()), false, String::new(), Vec::new()),
            };
            o.push_str(&dlg_head(if old.is_some() { "Food" } else if *then_log { "New food, then log it" } else { "New food" }));
            w!(
                o,
                r#"<div class="fg"><label class="fl w4">Name<input id="f-name" value="{}"></label><button type="button" class="btn w2" data-a="off-search">{ICON_SEARCH}Look up</button><button type="button" class="btn w2" data-a="label-photo">{ICON_CAMERA}Label photo</button></div><div id="offres" class="offres">{}</div>"#,
                esc(&name),
                off_results(st)
            );
            w!(
                o,
                r#"<div class="fg"><label class="fl w2">Measured in<select id="f-unit" data-i="f-unit">{}</select></label></div><div class="sub">Values <span id="f-basis">per {}</span></div><div class="fg g5">"#,
                unit_options(unit),
                unit.basis()
            );
            o.push_str(&nutr_fields(per.as_ref()));
            o.push_str(r#"</div><div class="sub">Portions · e.g. slice = 25 g</div><div class="fg">"#);
            let suffix = if unit == Unit::Pc { "" } else { unit.code() };
            let rows = (portions.len() + 2).min(crate::state::PN.len());
            for i in 0..rows {
                let (pn, pq) = portions.get(i).cloned().unwrap_or_default();
                w!(
                    o,
                    r#"<label class="fl w2">Portion<input id="f-pn-{i}" data-i="f-pn" value="{}" placeholder="{}"></label><label class="fl w2">Size<span class="iu"><input id="f-pq-{i}" inputmode="decimal" value="{}"><i id="f-pu-{i}">{suffix}</i></span></label>"#,
                    esc(&pn),
                    if i == 0 { "e.g. slice" } else { "" },
                    field_num(pq, true)
                );
            }
            let names: Vec<String> = portions.iter().map(|p| p.0.clone()).collect();
            w!(
                o,
                r#"</div><div class="fg"><label class="fl w2">Usual amount<input id="f-dq" inputmode="decimal" value="{}"></label><label class="fl w2">Of<select id="f-dqu">{}</select></label></div>"#,
                field_num(dq, false),
                measure_options(unit, &names, &dm)
            );
            w!(
                o,
                r#"<div class="fg"><label class="fl w2">Barcode<input id="f-barcode" inputmode="numeric" value="{}"></label><label class="cb w2"><input type="checkbox" id="f-pin"{}>Pinned (one-tap button)</label></div>"#,
                esc(&barcode),
                if pinned { " checked" } else { "" }
            );
            o.push_str(&dlg_foot(old.is_some(), if *then_log { "Save and log" } else { "Save" }));
        }
        Dlg::Activity { id, then_log } => {
            let old = id.as_deref().and_then(|id| data.activity(id));
            o.push_str(&dlg_head(if old.is_some() { "Activity" } else if *then_log { "New activity, then log it" } else { "New activity" }));
            w!(
                o,
                r#"<div class="fg"><label class="fl w4">Name<input id="f-name" value="{}"></label><label class="fl w2">Total kcal per hour<input id="f-kph" inputmode="decimal" value="{}"></label><label class="fl w2">Usual duration<span class="iu"><input id="f-dmin" inputmode="decimal" value="{}"><i>min</i></span></label><label class="cb w4"><input type="checkbox" id="f-pin"{}>Pinned (one-tap button)</label></div>"#,
                esc(old.map(|a| a.name.as_str()).unwrap_or("")),
                old.map(|a| field_num(a.kcal_per_hour, false)).unwrap_or_default(),
                field_num(old.map(|a| a.default_min).unwrap_or(60.0), false),
                if old.map(|a| a.pinned).unwrap_or(false) { " checked" } else { "" }
            );
            o.push_str(r#"<p class="note">Everything burnt in an hour of it, basal included: about MET × your weight in kg (brisk walk 4.3, easy cycling 6.8, running 10 km/h 9.8; at 75 kg, running ≈ 735 kcal/h).</p>"#);
            o.push_str(&dlg_foot(old.is_some(), if *then_log { "Save and log" } else { "Save" }));
        }
        Dlg::Scan { .. } => {
            o.push_str(&dlg_head("Scan a barcode or QR code"));
            w!(
                o,
                r#"<div class="scanbox"><video id="scanv" playsinline muted></video></div><p class="note" id="scanmsg">Starting the camera…</p><div class="fg"><label class="fl w3">Or type the code<input id="f-code" inputmode="numeric"></label><button class="btn offb">Look up</button><button type="button" class="btn w4" data-a="label-photo">{ICON_CAMERA}Photo of the nutrition table</button></div>"#
            );
        }
    }
    o.push_str("</form>");
    o
}

/// The options of the food dialog's unit select: grams or millilitres, and pieces only for a food already
/// counted that way (new foods always get values per 100 g or 100 ml).
pub fn unit_options(unit: Unit) -> String {
    let mut o = String::new();
    for (u, label) in [(Unit::G, "grams"), (Unit::Ml, "millilitres"), (Unit::Pc, "pieces (no weight)")] {
        if u != Unit::Pc || unit == Unit::Pc {
            w!(o, r#"<option value="{}"{}>{label}</option>"#, u.code(), if u == unit { " selected" } else { "" });
        }
    }
    o
}

/// The options of the "usual amount of" select: the unit, then each named portion.
pub fn measure_options(unit: Unit, names: &[String], selected: &str) -> String {
    let mut seen: Vec<String> = Vec::new();
    if unit != Unit::Pc {
        for n in names.iter().map(|n| n.trim()) {
            if !n.is_empty() && !matches!(norm_measure(n).as_str(), "g" | "ml" | "pc") && !seen.iter().any(|s| s.eq_ignore_ascii_case(n)) {
                seen.push(n.to_string());
            }
        }
    }
    let sel = seen.iter().position(|n| n.eq_ignore_ascii_case(selected.trim()));
    let mut o = format!(
        r#"<option value="{}"{}>{}</option>"#,
        unit.code(),
        if sel.is_none() { " selected" } else { "" },
        if unit == Unit::Pc { "pieces" } else { unit.code() }
    );
    for (i, n) in seen.iter().enumerate() {
        w!(o, r#"<option value="{0}"{1}>{0}</option>"#, esc(n), if sel == Some(i) { " selected" } else { "" });
    }
    o
}

/// The kcal of a sport session and the rate behind them.
pub fn sport_line(kcal: f64, minutes: f64) -> String {
    if minutes > 0.0 {
        format!("<b>{}</b> kcal · {} kcal/h", kc(kcal), kc(kcal * 60.0 / minutes))
    } else {
        format!("<b>{}</b> kcal", kc(kcal))
    }
}

pub fn off_results(st: &State) -> String {
    let mut o = String::new();
    if !st.off_msg.is_empty() {
        w!(o, r#"<p class="note">{}</p>"#, esc(&st.off_msg));
    }
    for (i, it) in st.off.iter().enumerate() {
        w!(
            o,
            r#"<button type="button" class="offr" data-a="off-pick" data-v="{i}"><span class="n">{}</span><span class="m">{} kcal · P {} · C {} · F {}</span></button>"#,
            esc(&it.name),
            kc(it.per.kcal),
            gr(it.per.protein),
            gr(it.per.carbs),
            gr(it.per.fat)
        );
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Tables;
    use serde_json::json;

    #[test]
    fn renders_every_screen() {
        let now = time::parse_dt("2026-12-01T12:00:00").unwrap();
        let mut n = 0;
        let mut st = State::new(
            now,
            Box::new(move || {
                n += 1;
                format!("id{n}")
            }),
        );
        let mut t = Tables::default();
        t.foods.push(json!({"id":"r","name":"Rice <b>","unit":"g","kcal":130,"default_qty":250,"pinned":"x"}).as_object().unwrap().clone());
        t.activities.push(json!({"id":"a","name":"Run","kcal_per_hour":700}).as_object().unwrap().clone());
        st.pulled(t);
        st.quick_food("r");
        for tab in [Tab::Day, Tab::Month, Tab::Foods, Tab::Sport, Tab::Settings] {
            st.tab = tab;
            let h = app(&st);
            assert!(h.contains("<main"));
            assert!(!h.contains("Rice <b>"), "names are escaped");
        }
        for d in [
            Dlg::Entry { id: Some("id1".into()), food_id: "r".into() },
            Dlg::Sport { id: None, activity_id: "a".into() },
            Dlg::Food { id: Some("r".into()), prefill: None, then_log: false },
            Dlg::Food { id: None, prefill: Some(crate::off::OffItem { portion: 30.0, ..Default::default() }), then_log: true },
            Dlg::Activity { id: None, then_log: true },
            Dlg::Scan { then_log: true },
        ] {
            st.open(d);
            assert!(dialog(&st).starts_with("<form"));
        }
        assert!(toast(&st).contains("Undo"));
    }
}
