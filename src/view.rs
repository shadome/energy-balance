//! The screens, written as HTML strings from the state. Elements carry `data-a` (an action on click),
//! `data-i` (an input to react to) and `data-f` (a form to submit); the browser layer dispatches them.

use crate::chart;
use crate::energy;
use crate::html::*;
use crate::model::*;
use crate::state::{Dlg, Install, State, Tab, ALL, FAVOURITES, UNTAGGED};
use crate::time::{self, DAY};
use std::fmt::Write;

macro_rules! w {
    ($o:expr, $($t:tt)*) => { let _ = write!($o, $($t)*); };
}

pub fn app(st: &State) -> String {
    let mut o = String::new();
    o.push_str(&header(st));
    // Day, Foods and Sport fit the screen and scroll inside their lists; Month and Settings scroll as a whole.
    let cls = match st.tab {
        Tab::Day => "main fit day",
        Tab::Month | Tab::Foods | Tab::Sport => "main fit",
        Tab::Settings => "main",
    };
    w!(o, r#"<main class="{cls}">"#);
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
    format!("<b>{}</b> kcal · Protein <b>{}</b> g · Fibre <b>{}</b> g", kc(n.kcal), gr(n.protein), gr(n.fibre))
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
    // Today counts only the food logged up to now, like the burn; what is logged for later shows under it.
    let eaten_label = if sum.burnt_now.is_some() { "Eaten so far" } else { "Eaten" };
    let planned = if sum.planned.kcal > 0.0 { format!("<i>+{} planned</i>", kc(sum.planned.kcal)) } else { String::new() };
    w!(o, r#"<div class="stats"><div class="st"><span>{eaten_label}</span><b>{}</b>{planned}</div>"#, kc(sum.eaten.kcal));
    // The whole day's burn, to bedtime, is where the chart's burnt line ends.
    let burnt_label = if sum.burnt_now.is_some() { "Burnt so far" } else { "Burnt" };
    w!(o, r#"<div class="st"><span>{burnt_label}</span><b>{}</b></div>"#, kc(burnt_main));
    w!(
        o,
        r#"<div class="st"><span>Balance</span><b class="{}">{}</b></div></div>"#,
        if bal > 0.0 { "pos" } else { "neg" },
        signed(bal)
    );
    // Chart.
    w!(
        o,
        r#"<div class="chartbox"><div class="legend"><span class="k kb"></span>Burnt<span class="k ke"></span>Eaten<span class="grow"></span><span id="chr">{}</span></div>{}</div>"#,
        if day == today { format!("now {}", time::fmt_hm(st.now)) } else { String::new() },
        chart::day_chart(d, day, st.now)
    );
    // Food and sport, as big as one another: the day's totals by their titles, what is logged, and a field that
    // opens the Add window.
    let entries: Vec<&FoodEntry> = d.food_entries(day).collect();
    let (food_total, food_cols) = if entries.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(r#"<em class="gx">Protein <b>{}</b> g · Fibre <b>{}</b> g</em>"#, gr(sum.eaten.protein), gr(sum.eaten.fibre)),
            format!("{} · P·Fibre g", entries.len()),
        )
    };
    w!(
        o,
        r#"<section class="grp pane pf"><div class="ghead"><span>Food{food_total}</span><span>{food_cols}</span></div><button type="button" class="add" data-a="add-food">{ICON_SEARCH}<span>Add food</span>{ICON_PLUS}</button>"#
    );
    // The newest entries are at the end: the list opens scrolled down to them (see web::render).
    w!(o, r#"<div class="scroll log" data-scroll="food-{day}" data-end>"#);
    if entries.is_empty() {
        o.push_str(r#"<p class="empty">Nothing logged.</p>"#);
    }
    for e in entries {
        // Logged for later today: not counted yet.
        let plan = if sum.burnt_now.is_some() && e.at > st.now { r#" plan" title="Planned: counted from its time""# } else { "" };
        w!(
            o,
            r#"<button type="button" class="lr{plan}" data-a="entry" data-id="{}"><span class="t">{}</span><span class="n">{}{}{}</span><span class="q">{}</span><span class="k">{}</span><span class="m">{}·{}</span></button>"#,
            esc(&e.id),
            time::fmt_hm(e.at),
            food_icon(d.food(&e.food_id)),
            esc(&e.food),
            vary_tag(e.size),
            if e.is_one_off() && e.unit == UNIT && e.qty == 1.0 { String::new() } else { measure_label(e.qty, &e.unit) },
            kc(e.n.kcal),
            gr(e.n.protein),
            gr(e.n.fibre)
        );
    }
    o.push_str("</div></section>");
    let sports: Vec<&SportEntry> = d.sport_entries(day).collect();
    let (sport_total, sport_cols) = if sports.is_empty() {
        (String::new(), "")
    } else {
        (format!(r#"<em class="gx"><b>{}</b></em>"#, minutes(sum.sport_min)), "kcal · above basal")
    };
    w!(
        o,
        r#"<section class="grp pane ps"><div class="ghead"><span>Sport{sport_total}</span><span>{sport_cols}</span></div><button type="button" class="add" data-a="add-sport">{ICON_SEARCH}<span>Add sport</span>{ICON_PLUS}</button><div class="scroll log sl" data-scroll="sport-{day}" data-end>"#
    );
    if sports.is_empty() {
        o.push_str(r#"<p class="empty">No sport logged.</p>"#);
    }
    for e in sports {
        let extra = energy::sport_extra(&d.settings, e);
        let tag = vary_tag(e.intensity);
        w!(
            o,
            r#"<button type="button" class="lr" data-a="sport" data-id="{}"><span class="t">{}</span><span class="n">{}{}{tag}</span><span class="q">{}</span><span class="k">{}</span><span class="m">+{}</span></button>"#,
            esc(&e.id),
            time::fmt_hm(e.start),
            act_icon(d.activity(&e.activity_id).map(|a| a.icon.as_str()).unwrap_or("")),
            esc(&e.activity),
            minutes(e.minutes),
            kc(e.kcal),
            kc(extra)
        );
    }
    o.push_str("</div></section>");
    o
}

// ---------------------------------------------------------------- Food list: the Foods tab and the Add window

/// The list of foods, the same in the Foods tab and in the Add food window (`log`): a search with Scan and New,
/// the tags, and the foods of the tag browsed or found by the search. A tap on a food logs it in the window and
/// opens its form in the tab. The Add sport window is the same list of activities, without tags or Scan.
pub fn browser(st: &State, sport: bool, log: bool) -> String {
    let b = st.browse(log);
    let mut o = String::new();
    let (n, what) = if sport { (st.data.activities.len(), "activities") } else { (st.data.foods.len(), "foods") };
    w!(
        o,
        r#"<div class="toolbar"><label class="search">{ICON_SEARCH}<input id="pick-q" data-i="pick-q" type="search" placeholder="Search {n} {what}" autocomplete="off"{} value="{}"></label>"#,
        // ↵ in the window's search logs the first match.
        if log { r#" enterkeyhint="go""# } else { "" },
        esc(&b.q)
    );
    if !sport {
        w!(o, r#"<button type="button" class="mini" data-a="{}">{ICON_SCAN}Scan</button>"#, if log { "scan-log" } else { "scan-dict" });
    }
    w!(o, r#"<button type="button" class="mini" data-a="{}">{ICON_PLUS}New</button></div>"#, new_action(sport, log));
    if !sport {
        // While typing, the search covers every food: the tags step aside.
        w!(o, r#"<div class="tags" id="ptags"{}>{}</div>"#, if b.q.trim().is_empty() { "" } else { " hidden" }, pick_tags(st, log));
    }
    w!(o, r#"<div class="plist" id="plist"{}>{}</div>"#, if log { "" } else { r#" data-scroll="foods""# }, pick_results(st, sport, log));
    o
}

/// New: in the window, the food or activity is logged once saved.
fn new_action(sport: bool, log: bool) -> &'static str {
    match (sport, log) {
        (true, _) => "new-act-log",
        (false, true) => "new-food-log",
        (false, false) => "new-food",
    }
}

/// The food list's tags: ★ Favourites, All, each tag of the foods (A→Z), and Other for foods without one.
pub fn pick_tags(st: &State, log: bool) -> String {
    let current = &st.browse(log).tag;
    let mut o = String::new();
    let mut chip = |v: &str, label: &str, n: Option<usize>| {
        let glyph = match v {
            FAVOURITES | ALL => String::new(),
            UNTAGGED => food_glyph(&crate::food_icons::DEFAULT),
            t => food_glyph(crate::food_icons::for_tag(t).unwrap_or(&crate::food_icons::DEFAULT)),
        };
        w!(
            o,
            r#"<button type="button" class="tag" data-a="ptag" data-v="{}" aria-pressed="{}">{glyph}{}{}</button>"#,
            esc(v),
            current == v,
            esc(label),
            n.map(|n| format!("<small>{n}</small>")).unwrap_or_default()
        );
    };
    chip(FAVOURITES, "★ Favourites", None);
    chip(ALL, "All", Some(st.data.foods.len()));
    for (t, n) in st.data.food_tags() {
        chip(&t, &tag_label(&t), Some(n));
    }
    let untagged = st.data.foods.iter().filter(|f| f.tags.is_empty()).count();
    if untagged > 0 {
        chip(UNTAGGED, "Other", Some(untagged));
    }
    o
}

/// One row of the list: a tap logs it (the Add window) or opens its form (the Foods tab).
fn pick_row(st: &State, sport: bool, id: &str, log: bool) -> String {
    let act = if log { "pick" } else if sport { "edit-act" } else { "edit-food" };
    let mut o = String::new();
    if sport {
        if let Some(a) = st.data.activity(id) {
            w!(
                o,
                r#"<button type="button" class="pr" data-a="{act}" data-id="{}"><span class="n">{}{}{}</span><span class="m">{} · {} kcal</span></button>"#,
                esc(id),
                act_icon(&a.icon),
                if a.pinned { "★ " } else { "" },
                esc(&a.name),
                minutes(a.default_min),
                kc(a.kcal_for(a.default_min))
            );
        }
    } else if let Some(f) = st.data.food(id) {
        let (qty, m) = f.default_amount();
        w!(
            o,
            r#"<button type="button" class="pr" data-a="{act}" data-id="{}"><span class="n">{}{}{}</span><span class="m">{} · {} kcal</span></button>"#,
            esc(id),
            food_icon(Some(f)),
            if f.pinned { "★ " } else { "" },
            esc(&f.name),
            esc(&measure_label(qty, &m)),
            kc(f.nutr_for(qty, &m).kcal)
        );
    }
    o
}

/// The list under the search: what the search finds (and a way to create what is not there yet), or, with
/// nothing typed, the tag browsed.
pub fn pick_results(st: &State, sport: bool, log: bool) -> String {
    let q = st.browse(log).q.trim();
    let mut o = String::new();
    if q.is_empty() {
        let list = st.pick_list(sport, log);
        for id in &list {
            o.push_str(&pick_row(st, sport, id, log));
        }
        if list.is_empty() {
            o.push_str(match (sport, st.browse(log).tag.as_str()) {
                (true, _) => r#"<p class="hint">No activities yet: tap New.</p>"#,
                (false, _) if st.data.foods.is_empty() => r#"<p class="hint">No foods yet: tap New, or Scan a barcode.</p>"#,
                (false, FAVOURITES) => r#"<p class="hint">Star foods (★ in their form) or log a few: they show here. Or pick a tag above.</p>"#,
                _ => r#"<p class="hint">No food with this tag.</p>"#,
            });
        }
        return o;
    }
    let matches = st.pick_matches(sport, log);
    for (id, _) in matches.iter().take(40) {
        o.push_str(&pick_row(st, sport, id, log));
    }
    if matches.is_empty() {
        w!(o, r#"<p class="empty">Nothing called “{}” yet.</p>"#, esc(q));
    }
    w!(
        o,
        r#"<button type="button" class="pr new" data-a="{}">{ICON_PLUS}<span class="n">New {} “{}”</span></button>"#,
        new_action(sport, log),
        if sport { "activity" } else { "food" },
        esc(q)
    );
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
        r#"<div class="nav"><button type="button" class="ib" data-a="mon-prev" aria-label="Previous month">{ICON_PREV}</button><button type="button" class="title" data-a="mon-today">{}</button><button type="button" class="ib" data-a="mon-next" aria-label="Next month">{ICON_NEXT}</button></div><div class="month"><div class="cal">"#,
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
    }
    o.push_str("</div>");
    o
}

// ---------------------------------------------------------------- Dictionaries

/// The Foods tab: the same list as the Add food window, where a tap opens the food's form.
fn foods_view(st: &State) -> String {
    browser(st, false, false)
}

fn sport_view(st: &State) -> String {
    let mut o = String::new();
    w!(
        o,
        r#"<div class="toolbar"><label class="search">{ICON_SEARCH}<input id="act-q" data-i="act-q" type="search" placeholder="Search {} activities" autocomplete="off" value="{}"></label><button type="button" class="mini" data-a="new-act">{ICON_PLUS}New</button></div>"#,
        st.data.activities.len(),
        esc(&st.act_q)
    );
    o.push_str(r#"<div class="tbl ta"><div class="th"><span>Activity</span><span>kcal/h</span><span>usual</span><span>Pin</span></div><div id="alist" class="scroll" data-scroll="activities">"#);
    o.push_str(&act_rows(st));
    o.push_str("</div></div>");
    w!(
        o,
        r#"<p class="note">kcal/h: the average burnt in an hour of it, basal included (the day only adds the part above basal), at your weight ({} kg, ⚙). A session can be logged 20 % lower or higher.</p>"#,
        fmt_qty(st.data.settings.weight)
    );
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
            r#"<div class="tr" data-a="edit-act" data-id="{0}" role="button" tabindex="0"><span class="n">{6}{1}</span><span>{2}</span><span>{3}</span><button type="button" class="pin" data-a="pin-act" data-id="{0}" aria-pressed="{4}" aria-label="Pin">{5}</button></div>"#,
            esc(&a.id),
            esc(&a.name),
            kc(a.kcal_per_hour),
            minutes(a.default_min),
            a.pinned,
            if a.pinned { "★" } else { "☆" },
            act_icon(&a.icon)
        );
    }
    o
}

// ---------------------------------------------------------------- Settings

fn settings_view(st: &State) -> String {
    let s = &st.data.settings;
    let (aw, sl) = energy::rates(s);
    let mut o = String::new();
    let opt = |v: f64| if v > 0.0 { fmt_qty(v) } else { String::new() };
    let mut sex = String::new();
    for (v, label) in [("", "–"), ("f", "Woman"), ("m", "Man")] {
        w!(sex, r#"<option value="{v}"{}>{label}</option>"#, if s.sex == v { " selected" } else { "" });
    }
    let mut daily = String::new();
    for (v, label) in DAILY_LEVELS {
        w!(daily, r#"<option value="{v}"{}>{label}</option>"#, if (s.daily - v).abs() < 1e-9 { " selected" } else { "" });
    }
    w!(
        o,
        r#"<section class="grp"><div class="ghead"><span>You and your energy</span></div><form class="form" data-f="settings">
<label class="fl">Weight · kg<input id="s-weight" data-i="s-prof" inputmode="decimal" value="{}"></label>
<label class="fl">Height · cm<input id="s-height" data-i="s-prof" inputmode="decimal" value="{}"></label>
<label class="fl">Age<input id="s-age" data-i="s-prof" inputmode="numeric" value="{}"></label>
<label class="fl">Sex<select id="s-sex" data-i="s-prof">{sex}</select></label>
<label class="fl w4">Daily life, without sport<select id="s-daily" data-i="s-prof">{daily}</select></label>
<p class="note w4" id="s-est">{}</p>
<label class="fl w2">Maintenance · kcal/day<input id="s-maint" data-i="s-prof" inputmode="decimal" placeholder="estimate" value="{}"></label>
<label class="fl w2">Asleep ÷ awake rate<input id="s-ratio" inputmode="decimal" value="{}"></label>
{}{}
<button class="btn primary w4">Save</button></form>
<p class="note">Your weight also sets the kcal per hour of your activities (Sport tab): a new weight rescales them. Awake {} kcal/h, asleep {} kcal/h. Burnt counts from bedtime to bedtime, so a day starts with the night before it; food days change at 04:00.</p></section>"#,
        fmt_qty(s.weight),
        opt(s.height),
        opt(s.age),
        estimate_note(s),
        s.maintenance_set.map(fmt_qty).unwrap_or_default(),
        fmt_qty(s.sleep_ratio),
        time_field("s-from", "Sleep from", s.sleep_from, None),
        time_field("s-to", "Sleep to", s.sleep_to, None),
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
    o.push_str(&install_section(st));
    o.push_str(r#"<p class="note">Shad Energy Balance · your data lives in your Google Sheet; this phone keeps a copy so the app works offline. Product lookups: Open Food Facts (ODbL).</p>"#);
    o
}

/// Settings, App: whether the browser offers to install the app, and the button that asks it to.
pub fn install_section(st: &State) -> String {
    let msg = match st.install {
        Install::Unsupported => "This browser does not offer installs from the page. On an iPhone: Share, then Add to Home Screen.",
        Install::Waiting => "The browser has not offered to install this page yet. It does once the page passes its install checks, sometimes only after you have used it for a little while. If the button stays off, either the app is already installed or the browser does not find the page installable.",
        Install::Offered => "The browser can install Shad Energy Balance as an app on this device.",
        Install::Asking => "Answer the browser's install dialog.",
        Install::Accepted => "Accepted: the browser is installing Shad Energy Balance.",
        Install::Dismissed => "Not installed. The button comes back when the browser offers the install again.",
        Install::Installed => "The browser has started the install: it should appear with your apps within a minute, as Shad Energy.",
        Install::Standalone => "You are using the installed app.",
    };
    let button = match st.install {
        Install::Waiting | Install::Offered | Install::Asking | Install::Dismissed => format!(
            r#"<button type="button" class="btn primary" data-a="install"{}>Install app</button>"#,
            if st.install == Install::Offered { "" } else { " disabled" }
        ),
        _ => String::new(),
    };
    let version = if st.version.is_empty() { String::new() } else { format!(" Version {}.", esc(&st.version)) };
    // The licence asks for the source to be named, and for changes to be said.
    let food_data = match &st.ciqual {
        Some(c) => format!(
            r#"<p class="note" id="ciqual">Food data: Anses, Ciqual table {} (DOI 10.57745/RDMHWY), Licence Ouverte / Etalab 2.0. {} foods, vegetarian: meat, fish and baby food left out, and reformatted.</p>"#,
            esc(&c.version),
            c.foods.len()
        ),
        None => String::new(),
    };
    format!(r#"<section class="grp" id="inst"><div class="ghead"><span>App</span></div>{button}<p class="note">{msg}{version}</p>{food_data}</section>"#)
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

/// The foot of a logged food or session: also Again, which logs it once more now.
fn log_foot(logged: bool) -> String {
    if !logged {
        return dlg_foot(false, "Save");
    }
    r#"<p class="err" id="f-err"></p><div class="df four"><button type="button" class="btn del" data-a="delete">Delete</button><button type="button" class="btn" data-a="again">Again now</button><button type="button" class="btn" data-a="close">Cancel</button><button class="btn primary">Save</button></div>"#.into()
}

fn when_fields(t: time::Min, label: &str) -> String {
    format!(
        r#"<label class="fl w2">{label} date<input id="f-date" data-i="f-date" type="date" value="{}"></label>{}"#,
        time::fmt_date(t.div_euclid(DAY)),
        time_field("f-time", &format!("{label} time"), t, Some("f-date"))
    )
}

/// A time chosen in half hours: ‹ and › step by 30 minutes (moving the date across midnight when
/// `date` names its field), and the time itself opens a grid of hours and half hours. The value sits in
/// a hidden input with the field's id, so forms read it like any other.
pub fn time_field(id: &str, label: &str, t: time::Min, date: Option<&str>) -> String {
    let v = time::fmt_hm(t);
    format!(
        r#"<div class="fl w2">{}<div class="tp"><button type="button" class="tpb" data-a="tp-step" data-id="{id}" data-v="-1" aria-label="30 minutes earlier">{ICON_PREV}</button><button type="button" class="tpv" data-a="tp-open" data-id="{id}" id="{id}-show">{v}</button><button type="button" class="tpb" data-a="tp-step" data-id="{id}" data-v="1" aria-label="30 minutes later">{ICON_NEXT}</button></div><input type="hidden" id="{id}" data-i="{id}" data-date="{}" value="{v}"></div><div class="tpp w4" id="{id}-pick" hidden></div>"#,
        esc(label),
        date.unwrap_or("")
    )
}

/// The grid that opens under a time field: the 24 hours, then :00 and :30.
pub fn time_panel(id: &str, hm: time::Min) -> String {
    let (h, m) = (hm.rem_euclid(DAY) / 60, hm.rem_euclid(DAY) % 60);
    let mut o = String::from(r#"<div class="tph">"#);
    for i in 0..24 {
        w!(o, r#"<button type="button" class="tpc{}" data-a="tp-h" data-id="{id}" data-v="{i}">{i:02}</button>"#, if i == h { " on" } else { "" });
    }
    o.push_str(r#"</div><div class="tpm">"#);
    for q in (0..60).step_by(time::STEP as usize) {
        w!(o, r#"<button type="button" class="tpc{}" data-a="tp-m" data-id="{id}" data-v="{q}">:{q:02}</button>"#, if q == m { " on" } else { "" });
    }
    o.push_str("</div>");
    o
}

/// The three values of a food, in the order nutrition labels list them (energy, fibre, protein), so they
/// can be typed straight down the table; the keyboard's ↵ goes to the next one.
fn nutr_fields(n: Option<&Nutr>) -> String {
    let mut o = String::new();
    for (i, label) in [(0, "kcal"), (2, "Fibre · g"), (1, "Protein · g")] {
        w!(
            o,
            r#"<label class="fl">{label}<input id="f-{}" inputmode="decimal" enterkeyhint="next" value="{}"></label>"#,
            NUTR_KEYS[i],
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
            w!(o, r#"<div class="fl w4">Quantity<div class="qbox" id="f-qbox">{}</div></div>"#, qty_box(qty, &measure));
            if measures.len() > 1 {
                let ug = food.and_then(|f| f.size_of(UNIT)).unwrap_or(0.0);
                w!(
                    o,
                    r#"<label class="fl w4">Counted in<select id="f-qu" data-i="f-qu"><option value="g"{}>grams</option><option value="unit"{}>units ({} g each)</option></select></label>"#,
                    if measure == "g" { " selected" } else { "" },
                    if measure == UNIT { " selected" } else { "" },
                    fmt_qty(ug)
                );
            }
            o.push_str("</div>");
            let size = old.map(|e| e.size).unwrap_or_default();
            w!(o, r#"<div id="f-sizebox">{}</div>"#, size_field(size, &measure));
            let n = st.entry_nutr(id.as_deref(), food_id, qty, &measure, size).unwrap_or_default();
            w!(o, r#"<p class="prev" id="f-prev">{}</p>"#, nutr_line(&n));
            o.push_str(r#"<p class="note">The values follow the quantity. To change them, edit the food in the Foods tab.</p>"#);
            o.push_str(&log_foot(old.is_some()));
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
                r#"<div class="fg"><div class="fl w4">Duration<div class="qbox">{}</div></div>"#,
                stepper("f-min", mins, "min", 15.0, 15.0)
            );
            o.push_str(&when_fields(start, "Start"));
            o.push_str("</div>");
            let int = old.map(|e| e.intensity).unwrap_or_default();
            o.push_str(&vary_field("f-int", "Intensity", ["Low", "Normal", "Extra"], int));
            let k = st.sport_kcal(id.as_deref(), activity_id, mins, int).unwrap_or(0.0);
            w!(o, r#"<p class="prev" id="f-prev">{}</p>"#, sport_line(k, mins));
            o.push_str(r#"<p class="note">Start follows “now − duration” until you change it. The kcal follow the duration at the activity's average rate; Low or Extra when the session felt easier or harder than usual.</p>"#);
            o.push_str(&log_foot(old.is_some()));
        }
        Dlg::Food { id, prefill, then_log } => {
            let old = id.as_deref().and_then(|id| data.food(id));
            // A new food belongs to the tag browsed in the list it was made from (the Add window or the Foods tab).
            let tag = &st.browse(*then_log).tag;
            let browsed = if [FAVOURITES, ALL, UNTAGGED].contains(&tag.as_str()) { Vec::new() } else { vec![tag.clone()] };
            let (name, unit, per, ug, (dq, dm), pinned, barcode, tags) = match (old, prefill) {
                (Some(f), _) => (f.name.clone(), f.unit, Some(f.per), f.unit_g, f.default_amount(), f.pinned, f.barcode.clone(), f.tags.clone()),
                (None, Some(p)) => {
                    let ug = if p.unit == Unit::G { p.portion.max(0.0) } else { 0.0 };
                    let amount = if p.unit == Unit::Pc || ug > 0.0 { (1.0, UNIT.to_string()) } else { (100.0, "g".to_string()) };
                    let per = if p.per == Nutr::default() { None } else { Some(p.per) };
                    (p.name.clone(), p.unit, per, ug, amount, false, p.code.clone(), browsed)
                }
                (None, None) => (String::new(), Unit::G, None, 0.0, (100.0, "g".into()), false, String::new(), browsed),
            };
            o.push_str(&dlg_head(if old.is_some() { "Food" } else if *then_log { "New food, then log it" } else { "New food" }));
            w!(
                o,
                r#"<div class="fg"><label class="fl w4">Name<input id="f-name" value="{}"></label><button type="button" class="btn w2" data-a="off-search">{ICON_SEARCH}Look up</button><button type="button" class="btn w2" data-a="paste-open">{ICON_PASTE}Paste label</button><div class="w4 paste" id="f-pastebox" hidden><textarea id="f-paste" data-i="f-paste" rows="4" placeholder="Copy the nutrition table with Google Lens (or Live Text on iPhone), then paste it here"></textarea><p class="note" id="f-pmsg"></p></div></div><div id="offres" class="offres">{}</div>"#,
                esc(&name),
                off_results(st)
            );
            w!(
                o,
                r#"<div class="fg"><label class="fl w4">Values given<select id="f-unit" data-i="f-unit">{}</select></label></div><div class="sub">Values <span id="f-basis">per {}</span></div><div class="fg nf">"#,
                unit_options(unit),
                unit.basis()
            );
            o.push_str(&nutr_fields(per.as_ref()));
            w!(o, r#"</div><div id="f-amt">{}</div>"#, food_amount(unit, ug, dq, dm == UNIT));
            w!(
                o,
                r#"<div class="sub">Tags · to find it in Add food</div><div class="tags" id="f-tagchips">{}</div><div class="fg"><label class="fl w4">Tags, comma-separated<input id="f-tags" data-i="f-tags" value="{}" placeholder="e.g. proteins, home cooked" autocapitalize="none"></label></div>"#,
                tag_toggles(data, &tags),
                esc(&tags.join(", "))
            );
            w!(
                o,
                r#"<div class="fg"><label class="fl w4">Barcode<input id="f-barcode" inputmode="numeric" value="{}"></label><label class="cb w4"><input type="checkbox" id="f-pin"{}>★ Favourite: first in Add food</label></div>"#,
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
                r#"<div class="fg"><label class="fl w4">Name<input id="f-name" data-i="f-name" value="{}"></label><label class="fl w2">Total kcal per hour<input id="f-kph" inputmode="decimal" value="{}"></label><label class="fl w2">Usual duration<span class="iu"><input id="f-dmin" inputmode="decimal" value="{}"><i>min</i></span></label><label class="cb w2"><input type="checkbox" id="f-pin"{}>★ Favourite: first in Add sport</label></div>"#,
                esc(old.map(|a| a.name.as_str()).unwrap_or(if *then_log { st.pick.q.trim() } else { "" })),
                old.map(|a| field_num(a.kcal_per_hour, false)).unwrap_or_default(),
                field_num(old.map(|a| a.default_min).unwrap_or(60.0), false),
                if old.map(|a| a.pinned).unwrap_or(false) { " checked" } else { "" }
            );
            // A new activity starts with the icon its name suggests.
            let icon = old.map(|a| a.icon.as_str()).unwrap_or_else(|| crate::sport_icons::guess(if *then_log { st.pick.q.trim() } else { "" }));
            w!(
                o,
                r#"<div class="fg"><div class="fl w4">Icon<div class="icons" id="f-icons">{}</div><input type="hidden" id="f-icon" data-i="f-icon" value="{}"></div></div>"#,
                icon_choices(icon),
                esc(icon)
            );
            let wt = data.settings.weight;
            let at = |met: f64| kc((met * wt).round());
            w!(
                o,
                r#"<p class="note">The average burnt in an hour of it, basal included, at your weight ({} kg, ⚙): it follows when your weight changes. Name it plainly (Cycling, not Cycling 18 km/h): a session can be logged 20 % lower or higher. Averages at {} kg: walking {}, cycling {}, swimming {}, badminton {}, running {}.</p>"#,
                fmt_qty(wt),
                fmt_qty(wt),
                at(3.5),
                at(6.8),
                at(5.8),
                at(7.0),
                at(9.8)
            );
            o.push_str(&dlg_foot(old.is_some(), if *then_log { "Save and log" } else { "Save" }));
        }
        Dlg::Add { sport } => {
            o.push_str(&dlg_head(if *sport { "Add sport" } else { "Add food" }));
            o.push_str(&browser(st, *sport, true));
        }
        Dlg::Scan { .. } => {
            o.push_str(&dlg_head("Scan a barcode or QR code"));
            w!(
                o,
                r#"<div class="scanbox"><video id="scanv" playsinline muted></video></div><p class="note" id="scanmsg">Starting the camera…</p><div class="fg"><label class="fl w3">Or type the code<input id="f-code" inputmode="numeric"></label><button class="btn offb">Look up</button><button type="button" class="btn w4" data-a="scan-new">{ICON_PLUS}No barcode: type it in</button></div>"#
            );
        }
    }
    o.push_str("</form>");
    o
}

/// What the maintenance is and where it comes from, under the profile in ⚙.
pub fn estimate_note(s: &Settings) -> String {
    match (s.estimate(), s.maintenance_set) {
        (Some(e), typed) => {
            let mut o = format!(
                "Estimate: <b>{}</b> kcal/day on a day without sport: resting {} kcal (Mifflin–St Jeor, from weight, height, age and sex) × {} for daily life. Sport comes on top, from the Sport tab.",
                kc(e),
                kc(s.resting().unwrap_or(0.0)),
                s.daily
            );
            match typed {
                Some(m) => {
                    w!(o, " You typed <b>{}</b>, which is used instead: empty the box to use the estimate (it then follows your weight).", kc(m));
                }
                None => o.push_str(" Used as your maintenance, and it follows your weight."),
            }
            o
        }
        (None, Some(m)) => format!("Using the <b>{}</b> kcal/day you typed. Add your height, age and sex for an estimate.", kc(m)),
        (None, None) => format!("Add your height, age and sex for an estimate of what you burn on a day without sport. Until then {} kcal/day is used.", kc(s.maintenance)),
    }
}

/// The options of the food dialog's unit select: per 100 g, or per unit for a food whose weight is unknown.
pub fn unit_options(unit: Unit) -> String {
    let mut o = String::new();
    for (u, label) in [(Unit::G, "per 100 g"), (Unit::Pc, "per unit (weight unknown)")] {
        w!(o, r#"<option value="{}"{}>{label}</option>"#, u.code(), if u == unit { " selected" } else { "" });
    }
    o
}

/// The options of the "usual amount counted in" select: grams, and units when a unit has a weight.
pub fn measure_options(has_unit: bool, units: bool) -> String {
    let mut o = format!(r#"<option value="g"{}>grams</option>"#, if units && has_unit { "" } else { " selected" });
    if has_unit {
        w!(o, r#"<option value="unit"{}>units</option>"#, if units { " selected" } else { "" });
    }
    o
}

/// The food dialog's amounts: what one unit weighs (for a food in grams) and the usual amount.
pub fn food_amount(unit: Unit, unit_g: f64, dq: f64, units: bool) -> String {
    let mut o = String::new();
    if unit == Unit::Pc {
        w!(
            o,
            r#"<div class="fg"><label class="fl w4">Usual amount<span class="iu"><input id="f-dq" inputmode="decimal" value="{}"><i>units</i></span></label><input type="hidden" id="f-dqu" value="unit"></div>"#,
            field_num(dq, false)
        );
        return o;
    }
    w!(
        o,
        r#"<div class="fg"><label class="fl w4">One unit weighs<span class="iu"><input id="f-ug" data-i="f-ug" inputmode="decimal" value="{}" placeholder="a croissant, a slice, a bar"><i>g</i></span></label><label class="fl w2">Usual amount<input id="f-dq" inputmode="decimal" value="{}"></label><label class="fl w2">Counted in<select id="f-dqu">{}</select></label></div>"#,
        field_num(unit_g, true),
        field_num(dq, false),
        measure_options(unit_g > 0.0, units)
    );
    o
}

/// Three buttons for an amount next to its average (−20 %, the average, +20 %), the choice in the hidden `id`.
fn vary_field(id: &str, label: &str, names: [&str; 3], v: Vary) -> String {
    let mut o = format!(r#"<div class="fg"><div class="fl">{label}<div class="seg">"#);
    for (i, name) in Vary::ALL.into_iter().zip(names) {
        let pct = if i == Vary::Normal { String::new() } else { format!(" {}", i.pct()) };
        w!(o, r#"<button type="button" data-a="choice" data-id="{id}" data-v="{}" aria-pressed="{}">{name}{pct}</button>"#, i.code(), i == v);
    }
    w!(o, r#"</div><input type="hidden" id="{id}" data-i="{id}" value="{}"></div></div>"#, v.code());
    o
}

/// The portion of the log form, smaller or bigger than usual: only for a count of units (grams are exact).
pub fn size_field(size: Vary, measure: &str) -> String {
    if norm_measure(measure) != UNIT {
        return String::new();
    }
    vary_field("f-size", "Portion", ["Smaller", "Usual", "Bigger"], size)
}

/// A food's glyph before its name: the one of its first tag that has a glyph, else the plain food glyph (also for
/// an entry whose food is gone, or a one-off entry).
fn food_icon(f: Option<&Food>) -> String {
    food_glyph(f.map(|f| crate::food_icons::for_tags(&f.tags)).unwrap_or(&crate::food_icons::DEFAULT))
}

fn food_glyph(i: &crate::food_icons::FoodIcon) -> String {
    format!(r#"<i class="si" title="{}">{}</i>"#, i.label, crate::food_icons::svg(i))
}

/// An activity's icon before its name, or nothing.
fn act_icon(key: &str) -> String {
    match crate::sport_icons::svg(key) {
        s if s.is_empty() => s,
        s => format!(r#"<i class="si">{s}</i>"#),
    }
}

/// The icon buttons of the activity form, `sel` pressed: None, then every icon.
pub fn icon_choices(sel: &str) -> String {
    let mut o = format!(r#"<button type="button" class="ico none" data-a="choice" data-id="f-icon" data-v="" aria-pressed="{}">None</button>"#, sel.is_empty());
    for i in crate::sport_icons::ICONS {
        w!(
            o,
            r#"<button type="button" class="ico" data-a="choice" data-id="f-icon" data-v="{}" aria-pressed="{}" aria-label="{}" title="{}">{}</button>"#,
            i.key,
            i.key == sel,
            i.label,
            i.label,
            crate::sport_icons::svg(i.key)
        );
    }
    o
}

/// " −20 %" or " +20 %" after a logged session or portion off its average.
fn vary_tag(v: Vary) -> String {
    if v == Vary::Normal {
        return String::new();
    }
    format!(r#" <i class="int {}">{}</i>"#, v.code(), v.pct())
}

/// A number with − and + around it, so the keyboard is rarely needed: each tap goes to the next multiple of
/// `step`, and − never below `min`.
fn stepper(id: &str, value: f64, unit: &str, step: f64, min: f64) -> String {
    format!(
        r#"<button type="button" class="stp" data-a="step" data-id="{id}" data-v="-{step}" data-m="{min}" aria-label="{step} {unit} less">−</button><span class="iu"><input id="{id}" data-i="{id}" inputmode="decimal" value="{}"><i>{unit}</i></span><button type="button" class="stp" data-a="step" data-id="{id}" data-v="{step}" data-m="{min}" aria-label="{step} {unit} more">+</button>"#,
        field_num(value, false)
    )
}

/// The quantity of the log form: − and + by one unit (down to half a unit), or by 5 g.
pub fn qty_box(qty: f64, measure: &str) -> String {
    if measure == UNIT {
        stepper("f-qty", qty, "unit", 1.0, 0.5)
    } else {
        stepper("f-qty", qty, "g", 5.0, 5.0)
    }
}

/// The food dialog's tag buttons: every tag in use, and those typed for this food, pressed when it has them.
pub fn tag_toggles(data: &Data, current: &[String]) -> String {
    let mut all: Vec<String> = data.food_tags().into_iter().map(|(t, _)| t).collect();
    for t in current {
        if !all.contains(t) {
            all.push(t.clone());
        }
    }
    let mut o = String::new();
    for t in &all {
        w!(o, r#"<button type="button" class="tag" data-a="tag" data-v="{}" aria-pressed="{}">{}</button>"#, esc(t), current.contains(t), esc(&tag_label(t)));
    }
    if all.is_empty() {
        o.push_str(r#"<p class="hint">No tags yet: type some below.</p>"#);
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
            r#"<button type="button" class="offr" data-a="off-pick" data-v="{i}"><span class="n">{}</span><span class="m">{} kcal · protein {} · fibre {}</span></button>"#,
            esc(&it.name),
            kc(it.per.kcal),
            gr(it.per.protein),
            gr(it.per.fibre)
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
            assert!(!h.contains("MET"), "activities show kcal/h only");
        }
        st.tab = Tab::Settings;
        for (i, button) in [
            (Install::Waiting, Some(false)),
            (Install::Offered, Some(true)),
            (Install::Dismissed, Some(false)),
            (Install::Standalone, None),
            (Install::Unsupported, None),
        ] {
            st.install = i;
            let h = app(&st);
            assert!(h.contains(r#"id="inst""#));
            match button {
                Some(on) => assert_eq!(h.contains(r#"data-a="install">"#), on, "{i:?}"),
                None => assert!(!h.contains(r#"data-a="install""#), "{i:?}"),
            }
        }
        for d in [
            Dlg::Entry { id: Some("id1".into()), food_id: "r".into() },
            Dlg::Sport { id: None, activity_id: "a".into() },
            Dlg::Food { id: Some("r".into()), prefill: None, then_log: false },
            Dlg::Food { id: None, prefill: Some(crate::off::OffItem { portion: 30.0, ..Default::default() }), then_log: true },
            Dlg::Activity { id: None, then_log: true },
            Dlg::Scan { then_log: true },
            Dlg::Add { sport: false },
            Dlg::Add { sport: true },
        ] {
            st.open(d);
            assert!(dialog(&st).starts_with("<form"));
            assert!(!dialog(&st).contains("MET"));
        }
        // The Add window: favourites first, then what the search finds, and a way to create it.
        st.open(Dlg::Add { sport: false });
        assert!(dialog(&st).contains(r#"data-a="pick" data-id="r""#), "a pinned food is a favourite");
        st.pick.q = "ric".into();
        let r = pick_results(&st, false, true);
        assert!(r.contains(r#"data-a="pick" data-id="r""#) && r.contains(r#"data-a="new-food-log""#) && r.contains("New food “ric”"), "{r}");
        st.pick.q = "zz".into();
        assert!(pick_results(&st, false, true).contains("Nothing called"));
        st.pick.q = "ru".into();
        assert!(pick_results(&st, true, true).contains(r#"data-id="a""#));
        // The Foods tab: the same list, where a tap opens the food's form, browsed on its own.
        st.close();
        st.tab = Tab::Foods;
        let h = app(&st);
        assert!(h.contains(r#"id="ptags""#) && h.contains(r#"data-a="edit-food" data-id="r""#) && h.contains(r#"data-a="scan-dict""#), "{h}");
        assert!(!h.contains(r#"data-a="pick""#) && !h.contains(r#"data-a="new-food-log""#));
        st.foods_tab.q = "ric".into();
        let h = app(&st);
        assert!(h.contains(r#"value="ric""#) && h.contains(r#"id="ptags" hidden"#) && h.contains(r#"data-a="new-food">"#), "{h}");
        // The sport form offers the two intensities around the average.
        st.open(Dlg::Sport { id: None, activity_id: "a".into() });
        let h = dialog(&st);
        assert!(h.contains(r#"data-v="low""#) && h.contains(r#"data-v="high""#) && h.contains(r#"id="f-int""#));
        assert!(h.contains("Extra +20 %") && h.contains(r#"data-a="choice" data-id="f-int""#));
        assert!(toast(&st).contains("Undo"));
        // A portion is smaller or bigger only when counted in units.
        assert!(size_field(Vary::High, "unit").contains(r#"data-id="f-size" data-v="high" aria-pressed="true">Bigger +20 %"#));
        assert_eq!(size_field(Vary::Normal, "g"), "");
    }
}
