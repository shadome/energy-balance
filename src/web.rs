//! The browser side: draws the state into the page, turns clicks and typing into state changes,
//! keeps a copy in localStorage, talks to the sheet and to Open Food Facts, and runs the camera.

use crate::chart;
use crate::html::{kc, signed};
use crate::model::{Op, Tables};
use crate::off::{self, OffItem};
use crate::state::{Dlg, Form, Install, Live, State, Tab};
use crate::time::{self, Min};
use crate::view;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Document, Element, HtmlDialogElement, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlTextAreaElement, HtmlVideoElement, Window};

thread_local! {
    static ST: RefCell<Option<State>> = const { RefCell::new(None) };
    static AGAIN: Cell<bool> = const { Cell::new(false) };
    static SCAN_GEN: Cell<u32> = const { Cell::new(0) };
    static STREAM: RefCell<Option<web_sys::MediaStream>> = const { RefCell::new(None) };
}

const K_CFG: &str = "eb.cfg";
const K_TABLES: &str = "eb.tables";
const K_OUTBOX: &str = "eb.outbox";
const K_SYNC: &str = "eb.lastsync";
/// Where an earlier version kept a Claude API key: removed at start.
const K_AI: &str = "eb.ai";

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    ST.with(|s| f(s.borrow_mut().as_mut().expect("state not ready")))
}

fn win() -> Window {
    web_sys::window().expect("window")
}

fn doc() -> Document {
    win().document().expect("document")
}

fn el(id: &str) -> Option<Element> {
    doc().get_element_by_id(id)
}

fn set_html(id: &str, html: &str) {
    if let Some(e) = el(id) {
        e.set_inner_html(html);
    }
}

fn now() -> Min {
    let d = js_sys::Date::new_0();
    let day = time::days_from_civil(d.get_full_year() as i64, d.get_month() + 1, d.get_date());
    day * time::DAY + d.get_hours() as i64 * 60 + d.get_minutes() as i64
}

fn uuid() -> String {
    if let Ok(c) = win().crypto() {
        return c.random_uuid();
    }
    let hex: String = (0..32).map(|_| format!("{:x}", (js_sys::Math::random() * 16.0) as u8)).collect();
    format!("{}-{}-4{}-a{}-{}", &hex[..8], &hex[8..12], &hex[13..16], &hex[17..20], &hex[20..])
}

// ---------------------------------------------------------------- Storage

fn store() -> Option<web_sys::Storage> {
    win().local_storage().ok().flatten()
}

fn load(key: &str) -> Option<Value> {
    serde_json::from_str(&store()?.get_item(key).ok()??).ok()
}

fn put(key: &str, v: &Value) {
    if let Some(s) = store() {
        let _ = s.set_item(key, &v.to_string());
    }
}

fn save_all() {
    let (t, o, last) = with(|s| {
        (s.tables.to_json(), Value::Array(s.outbox.iter().map(Op::to_json).collect()), json!(s.last_sync))
    });
    put(K_TABLES, &t);
    put(K_OUTBOX, &o);
    put(K_SYNC, &last);
}

// ---------------------------------------------------------------- Drawing

fn render() {
    let (main, toast) = with(|s| (view::app(s), view::toast(s)));
    // Keep the caret in a search box across a redraw.
    let focus = doc()
        .active_element()
        .and_then(|a| a.dyn_into::<HtmlInputElement>().ok())
        .filter(|i| !i.id().is_empty() && i.closest("#app").ok().flatten().is_some())
        .map(|i| (i.id(), i.selection_start().ok().flatten()));
    let scrolled = scroll_state();
    set_html("app", &main);
    set_html("toast", &toast);
    restore_scroll(&scrolled);
    if let Some((id, pos)) = focus {
        if let Some(i) = el(&id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
            let _ = i.focus();
            if let Some(p) = pos {
                let _ = i.set_selection_range(p, p);
            }
        }
    }
}

/// The lists of the page that carry a `data-scroll` key, each with its scroll position and whether it was
/// scrolled to its end. A redraw (a sync redraws everything) would otherwise send them back to the top.
fn scroll_state() -> Vec<(String, i32, bool)> {
    scroll_lists()
        .into_iter()
        .map(|e| {
            let key = e.get_attribute("data-scroll").unwrap_or_default();
            let at_end = e.scroll_top() + e.client_height() >= e.scroll_height() - 4;
            (key, e.scroll_top(), at_end)
        })
        .collect()
}

/// Puts the lists back where they were: a list that was at its end stays at its end (a new entry shows), the
/// others keep their position. A list not drawn before (another day) opens at its end when it has `data-end`.
fn restore_scroll(saved: &[(String, i32, bool)]) {
    for e in scroll_lists() {
        let key = e.get_attribute("data-scroll").unwrap_or_default();
        match saved.iter().find(|s| s.0 == key) {
            Some((_, _, true)) => e.set_scroll_top(e.scroll_height()),
            Some((_, top, false)) => e.set_scroll_top(*top),
            None if e.has_attribute("data-end") => e.set_scroll_top(e.scroll_height()),
            None => {}
        }
    }
}

fn scroll_lists() -> Vec<Element> {
    let Some(list) = el("app").and_then(|a| a.query_selector_all("[data-scroll]").ok()) else { return Vec::new() };
    (0..list.length()).filter_map(|i| list.item(i)?.dyn_into::<Element>().ok()).collect()
}

fn dialog_el() -> Option<HtmlDialogElement> {
    el("dlg").and_then(|e| e.dyn_into().ok())
}

fn open_dialog() {
    let html = with(|s| view::dialog(s));
    if let Some(d) = dialog_el() {
        d.set_inner_html(&html);
        if !d.open() {
            let _ = d.show_modal();
        }
    }
}

fn close_dialog() {
    stop_scan();
    with(|s| s.close());
    if let Some(d) = dialog_el() {
        if d.open() {
            d.close();
        }
        d.set_inner_html("");
    }
}

fn apply_live(lives: Vec<Live>) {
    for l in lives {
        match l {
            Live::Value(id, v) => {
                if let Some(e) = el(id) {
                    if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
                        i.set_value(&v);
                    } else if let Some(s) = e.dyn_ref::<HtmlSelectElement>() {
                        s.set_value(&v);
                    }
                }
                // A time field shows its value on its button.
                if let Some(show) = el(&format!("{id}-show")) {
                    show.set_text_content(Some(&v));
                }
            }
            Live::Html(id, h) => set_html(id, &h),
        }
    }
}

// ---------------------------------------------------------------- Time fields (quarter hours)

fn input_el(id: &str) -> Option<HtmlInputElement> {
    el(id).and_then(|e| e.dyn_into().ok())
}

fn time_of(id: &str) -> Min {
    input_el(id).and_then(|i| time::parse_hm(&i.value())).unwrap_or(0)
}

/// Tells the page an input changed, as if it had been typed in, so the dialog reacts to it.
fn fire_input(i: &HtmlInputElement) {
    let init = web_sys::EventInit::new();
    init.set_bubbles(true);
    if let Ok(ev) = web_sys::Event::new_with_event_init_dict("input", &init) {
        let _ = i.dispatch_event(&ev);
    }
}

/// Sets a time field, moving its date by `days` when it has one.
fn set_time(id: &str, hm: Min, days: i64) {
    let Some(i) = input_el(id) else { return };
    let v = time::fmt_hm(hm);
    i.set_value(&v);
    if let Some(show) = el(&format!("{id}-show")) {
        show.set_text_content(Some(&v));
    }
    if days != 0 {
        let date = i.get_attribute("data-date").filter(|d| !d.is_empty()).and_then(|d| input_el(&d));
        if let Some(d) = date {
            if let Some(day) = time::parse_date(&d.value()) {
                d.set_value(&time::fmt_date(day + days));
                fire_input(&d);
            }
        }
    }
    fire_input(&i);
    if let Some(p) = el(&format!("{id}-pick")).and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
        if !p.hidden() {
            p.set_inner_html(&view::time_panel(id, hm));
        }
    }
}

fn close_pickers(except: &str) {
    if let Ok(list) = doc().query_selector_all(".tpp") {
        for i in 0..list.length() {
            if let Some(p) = list.get(i).and_then(|n| n.dyn_into::<HtmlElement>().ok()) {
                if p.id() != except {
                    p.set_hidden(true);
                }
            }
        }
    }
}

fn set_timeout(ms: i32, f: impl FnOnce() + 'static) {
    let cb = Closure::once_into_js(f);
    let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(cb.unchecked_ref(), ms);
}

async fn sleep(ms: i32) {
    let p = js_sys::Promise::new(&mut |res, _| {
        let _ = win().set_timeout_with_callback_and_timeout_and_arguments_0(&res, ms);
    });
    let _ = JsFuture::from(p).await;
}

fn arm_toast() {
    let seq = with(|s| s.toast.as_ref().map(|t| t.seq));
    if let Some(seq) = seq {
        set_timeout(7000, move || {
            let gone = with(|s| {
                if s.toast.as_ref().map(|t| t.seq) == Some(seq) {
                    s.toast = None;
                    true
                } else {
                    false
                }
            });
            if gone {
                set_html("toast", "");
            }
        });
    }
}

/// After any change: keep it on the phone, send it, redraw.
fn changed() {
    save_all();
    render();
    arm_toast();
    spawn_local(sync(false));
}

// ---------------------------------------------------------------- Network

async fn fetch_text(url: &str, body: Option<String>) -> Result<String, String> {
    let init = web_sys::RequestInit::new();
    if let Some(b) = body {
        init.set_method("POST");
        init.set_body(&JsValue::from_str(&b));
        let h = web_sys::Headers::new().map_err(|_| "headers")?;
        let _ = h.set("Content-Type", "text/plain;charset=utf-8");
        init.set_headers(&h);
    }
    let resp = JsFuture::from(win().fetch_with_str_and_init(url, &init))
        .await
        .map_err(|_| "could not reach it (offline, or the web app is not shared with Anyone)".to_string())?;
    let resp: web_sys::Response = resp.dyn_into().map_err(|_| "bad response")?;
    if !resp.ok() {
        return Err(format!("HTTP {}", resp.status()));
    }
    let t = JsFuture::from(resp.text().map_err(|_| "unreadable response")?).await.map_err(|_| "unreadable response")?;
    t.as_string().ok_or_else(|| "unreadable response".into())
}

fn answer(t: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(t).map_err(|_| "the URL did not answer like the Energy Balance script".to_string())?;
    if v.get("ok") != Some(&Value::Bool(true)) {
        return Err(v.get("error").and_then(Value::as_str).unwrap_or("error").to_string());
    }
    Ok(v)
}

async fn run_sync(pull: bool) -> Result<(), String> {
    let (url, key, ops) = with(|s| (s.url.clone(), s.key.clone(), s.outbox.clone()));
    if !ops.is_empty() {
        let body = json!({ "key": key, "ops": ops.iter().map(Op::to_json).collect::<Vec<_>>() }).to_string();
        answer(&fetch_text(&url, Some(body)).await?)?;
        with(|s| {
            let n = ops.len().min(s.outbox.len());
            s.outbox.drain(..n);
            s.last_sync = Some(s.now);
        });
        save_all();
    }
    if pull {
        let sep = if url.contains('?') { '&' } else { '?' };
        let get = format!("{url}{sep}key={}", String::from(js_sys::encode_uri_component(&key)));
        let v = answer(&fetch_text(&get, None).await?)?;
        let tables = Tables::from_json(v.get("tables").unwrap_or(&Value::Null));
        with(|s| {
            s.pulled(tables);
            s.last_sync = Some(now());
        });
        save_all();
    }
    Ok(())
}

async fn sync(pull: bool) {
    let go = with(|s| {
        if s.url.is_empty() {
            return false;
        }
        if s.busy {
            AGAIN.with(|a| a.set(true));
            return false;
        }
        if !pull && s.outbox.is_empty() {
            return false;
        }
        s.busy = true;
        true
    });
    if !go {
        return;
    }
    render_header();
    let res = run_sync(pull).await;
    with(|s| {
        s.busy = false;
        s.error = res.err();
    });
    render_soft();
    if AGAIN.with(|a| a.replace(false)) {
        spawn_local(sync(false));
    }
}

/// Redraws only the sync badge (no risk for whatever is being typed).
fn render_header() {
    let html = with(|s| view::app(s));
    if let (Some(old), Some(start), Some(end)) = (el("app").and_then(|a| a.query_selector(".sync").ok().flatten()), html.find(r#"<button type="button" class="sync"#), html.find("</header>")) {
        old.set_outer_html(&html[start..end]);
    }
}

/// Full redraw, unless the person is typing in the page (then just the badge).
fn render_soft() {
    let typing = doc()
        .active_element()
        .map(|a| a.closest("#app").ok().flatten().is_some() && matches!(a.tag_name().as_str(), "INPUT" | "SELECT"))
        .unwrap_or(false);
    if typing {
        render_header();
    } else {
        render();
    }
}

// ---------------------------------------------------------------- Open Food Facts and the camera

async fn off_search(q: String) {
    if q.trim().is_empty() {
        return;
    }
    with(|s| {
        s.off.clear();
        s.off_msg = "Searching Open Food Facts…".into();
    });
    set_html("offres", &with(|s| view::off_results(s)));
    let res = fetch_text(&off::search_url(&q), None).await;
    with(|s| match res.ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) {
        Some(v) => {
            s.off = off::parse_search(&v);
            s.off_msg = if s.off.is_empty() { "No match with energy values.".into() } else { String::new() };
        }
        None => s.off_msg = "Search failed (offline?).".into(),
    });
    set_html("offres", &with(|s| view::off_results(s)));
}

#[wasm_bindgen]
extern "C" {
    type BarcodeDetector;
    #[wasm_bindgen(constructor, catch)]
    fn new(opts: &JsValue) -> Result<BarcodeDetector, JsValue>;
    #[wasm_bindgen(method)]
    fn detect(this: &BarcodeDetector, src: &JsValue) -> js_sys::Promise;
}

fn scan_msg(t: &str) {
    if let Some(e) = el("scanmsg") {
        e.set_text_content(Some(t));
    }
}

fn stop_scan() {
    SCAN_GEN.with(|g| g.set(g.get() + 1));
    if let Some(stream) = STREAM.with(|s| s.borrow_mut().take()) {
        for t in stream.get_tracks().iter() {
            if let Ok(t) = t.dyn_into::<web_sys::MediaStreamTrack>() {
                t.stop();
            }
        }
    }
}

async fn scan() {
    let gen = SCAN_GEN.with(|g| g.get());
    if !js_sys::Reflect::has(&win(), &"BarcodeDetector".into()).unwrap_or(false) {
        scan_msg("This browser cannot read barcodes: type the code below.");
        return;
    }
    let detector = |names: &[&str]| {
        let opts = js_sys::Object::new();
        let formats: js_sys::Array = names.iter().map(|n| JsValue::from_str(n)).collect();
        let _ = js_sys::Reflect::set(&opts, &"formats".into(), &formats);
        BarcodeDetector::new(&opts)
    };
    let barcodes = ["ean_13", "ean_8", "upc_a", "upc_e"];
    let Ok(det) = detector(&[&barcodes[..], &["qr_code", "data_matrix"]].concat()).or_else(|_| detector(&barcodes)) else {
        scan_msg("Barcode reading is not available: type the code below.");
        return;
    };
    let Ok(md) = win().navigator().media_devices() else {
        scan_msg("No camera access here: type the code below.");
        return;
    };
    let video_c = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&video_c, &"facingMode".into(), &"environment".into());
    let c = web_sys::MediaStreamConstraints::new();
    c.set_video(&video_c);
    c.set_audio(&JsValue::FALSE);
    let Ok(p) = md.get_user_media_with_constraints(&c) else { return };
    let stream = match JsFuture::from(p).await {
        Ok(s) => s.unchecked_into::<web_sys::MediaStream>(),
        Err(_) => {
            scan_msg("Camera refused or busy: type the code below.");
            return;
        }
    };
    if SCAN_GEN.with(|g| g.get()) != gen {
        for t in stream.get_tracks().iter() {
            t.unchecked_into::<web_sys::MediaStreamTrack>().stop();
        }
        return;
    }
    STREAM.with(|s| *s.borrow_mut() = Some(stream.clone()));
    let Some(video) = el("scanv").and_then(|e| e.dyn_into::<HtmlVideoElement>().ok()) else { return };
    video.set_src_object(Some(&stream));
    if let Ok(p) = video.play() {
        let _ = JsFuture::from(p).await;
    }
    scan_msg("Point the camera at the barcode or QR code.");
    loop {
        sleep(200).await;
        if SCAN_GEN.with(|g| g.get()) != gen {
            return;
        }
        if let Ok(found) = JsFuture::from(det.detect(&video)).await {
            let arr: js_sys::Array = found.unchecked_into();
            if arr.length() > 0 {
                if let Some(raw) = js_sys::Reflect::get(&arr.get(0), &"rawValue".into()).ok().and_then(|v| v.as_string()) {
                    if off::gtin_from_scan(&raw).is_some() {
                        stop_scan();
                        found_code(raw).await;
                        return;
                    }
                    scan_msg("That code holds no product number: try the barcode, or a photo of the nutrition table.");
                }
            }
        }
    }
}

/// A barcode from the camera or typed: log/edit the known food, or prefill a new one from Open Food Facts.
async fn found_code(raw: String) {
    let Some(code) = off::gtin_from_scan(&raw) else {
        scan_msg("No product number in that: type the 8 to 13 digits under the barcode.");
        return;
    };
    let then_log = with(|s| matches!(s.dlg, Some(Dlg::Scan { then_log: true })));
    if let Some(id) = with(|s| s.food_by_barcode(&code).map(|f| f.id.clone())) {
        if then_log {
            with(|s| s.open(Dlg::Entry { id: None, food_id: id }));
            open_dialog();
        } else {
            with(|s| s.open(Dlg::Food { id: Some(id), prefill: None, then_log: false }));
            open_dialog();
        }
        return;
    }
    scan_msg(&format!("{code}: looking it up…"));
    let item = match fetch_text(&off::product_url(&code), None).await {
        Ok(t) => serde_json::from_str::<Value>(&t).ok().and_then(|v| off::parse_product(&v, &code)),
        Err(_) => None,
    };
    let found = item.is_some();
    let prefill = item.unwrap_or(OffItem { code: code.clone(), ..Default::default() });
    with(|s| {
        s.open(Dlg::Food { id: None, prefill: Some(prefill), then_log });
        if !found {
            s.off_msg = format!("{code} is not in Open Food Facts (or no signal): type the label values.");
        }
    });
    open_dialog();
}

// ---------------------------------------------------------------- Events

fn form_values(root: &Element) -> Form {
    let mut f = Form::new();
    if let Ok(list) = root.query_selector_all("input[id], select[id], textarea[id]") {
        for i in 0..list.length() {
            let Some(n) = list.get(i) else { continue };
            if let Some(inp) = n.dyn_ref::<HtmlInputElement>() {
                let v = if inp.type_() == "checkbox" { if inp.checked() { "1".into() } else { String::new() } } else { inp.value() };
                f.insert(inp.id(), v);
            } else if let Some(sel) = n.dyn_ref::<HtmlSelectElement>() {
                f.insert(sel.id(), sel.value());
            } else if let Some(t) = n.dyn_ref::<HtmlTextAreaElement>() {
                f.insert(t.id(), t.value());
            }
        }
    }
    f
}

fn on_click(e: web_sys::Event) {
    let Some(target) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    if target.id() == "dlg" {
        // A tap on the backdrop.
        close_dialog();
        return;
    }
    let Some(a) = target.closest("[data-a]").ok().flatten() else { return };
    let act = a.get_attribute("data-a").unwrap_or_default();
    let id = a.get_attribute("data-id").unwrap_or_default();
    let v = a.get_attribute("data-v").unwrap_or_default();
    match act.as_str() {
        "tab" => {
            if let Some(t) = Tab::parse(&v) {
                with(|s| s.tab = t);
                render();
                win().scroll_to_with_x_and_y(0.0, 0.0);
            }
        }
        "sync" => spawn_local(sync(true)),
        "day-prev" | "day-next" | "day-today" => {
            with(|s| {
                let d = match act.as_str() {
                    "day-prev" => s.day - 1,
                    "day-next" => s.day + 1,
                    _ => s.today(),
                };
                s.goto_day(d);
            });
            render();
        }
        "mon-prev" => {
            with(|s| s.shift_month(-1));
            render();
        }
        "mon-next" => {
            with(|s| s.shift_month(1));
            render();
        }
        "mon-today" => {
            with(|s| {
                let (y, m, _) = time::civil_from_days(s.today());
                s.month = (y, m);
            });
            render();
        }
        "open-day" => {
            if let Ok(d) = v.parse::<i64>() {
                with(|s| {
                    s.goto_day(d);
                    s.tab = Tab::Day;
                });
                render();
                win().scroll_to_with_x_and_y(0.0, 0.0);
            }
        }
        "entry" => {
            let d = with(|s| {
                s.data.food_log.iter().find(|e| e.id == id).map(|e| Dlg::Entry { id: Some(id.clone()), food_id: e.food_id.clone() })
            });
            if let Some(d) = d {
                with(|s| s.open(d));
                open_dialog();
            }
        }
        "sport" => {
            let aid = with(|s| s.data.sport_log.iter().find(|e| e.id == id).map(|e| e.activity_id.clone()));
            if let Some(aid) = aid {
                with(|s| s.open(Dlg::Sport { id: Some(id), activity_id: aid }));
                open_dialog();
            }
        }
        "add-food" | "add-sport" => {
            with(|s| s.open(Dlg::Add { sport: act == "add-sport" }));
            open_dialog();
        }
        "pick" => {
            let sport = with(|s| matches!(s.dlg, Some(Dlg::Add { sport: true })));
            with(|s| s.pick(sport, &id));
            open_dialog();
        }
        "ptag" => {
            // A tag of the food list (Add food or the Foods tab): its foods, and the tag buttons redrawn.
            let (tags, list) = with(|s| {
                let log = s.logging();
                s.browse_mut(log).tag = v.clone();
                (view::pick_tags(s, log), view::pick_results(s, false, log))
            });
            set_html("ptags", &tags);
            set_html("plist", &list);
        }
        "tag" => {
            // A tag button of the food form: in or out of the comma-separated field (which redraws the buttons).
            if let Some(i) = input_el("f-tags") {
                i.set_value(&crate::model::toggle_tag(&i.value(), &v));
                fire_input(&i);
            }
        }
        "step" => {
            // − / + around a quantity or a duration: data-v is the step (below 0 for −), data-m the least it goes to.
            if let Some(i) = input_el(&id) {
                let q = crate::model::parse_num(&i.value()).unwrap_or(0.0);
                let min = a.get_attribute("data-m").and_then(|m| m.parse().ok()).unwrap_or(0.0);
                i.set_value(&crate::html::field_num(crate::state::step_by(q, v.parse().unwrap_or(1.0), min), false));
                fire_input(&i);
            }
        }
        "choice" => {
            // Buttons of which one is pressed (an intensity, a portion size, an icon): its value in the hidden input data-id.
            if let Some(seg) = a.parent_element() {
                if let Ok(list) = seg.query_selector_all("button") {
                    for i in 0..list.length() {
                        if let Some(b) = list.get(i).and_then(|n| n.dyn_into::<Element>().ok()) {
                            let _ = b.set_attribute("aria-pressed", if b == a { "true" } else { "false" });
                        }
                    }
                }
            }
            if let Some(i) = input_el(&id) {
                i.set_value(&v);
                fire_input(&i);
            }
        }
        "new-food" | "new-food-log" | "edit-food" | "new-act" | "new-act-log" | "edit-act" | "scan-log" | "scan-dict" => {
            let d = match act.as_str() {
                "new-food" | "new-food-log" => {
                    let log = act == "new-food-log";
                    Dlg::Food {
                        id: None,
                        // What was typed in the search becomes its name.
                        prefill: Some(OffItem { name: with(|s| s.browse(log).q.trim().to_string()), ..Default::default() }),
                        then_log: log,
                    }
                }
                "edit-food" => Dlg::Food { id: Some(id), prefill: None, then_log: false },
                "new-act" => Dlg::Activity { id: None, then_log: false },
                "new-act-log" => Dlg::Activity { id: None, then_log: true },
                "edit-act" => Dlg::Activity { id: Some(id), then_log: false },
                "scan-log" => Dlg::Scan { then_log: true },
                _ => Dlg::Scan { then_log: false },
            };
            let scanning = matches!(d, Dlg::Scan { .. });
            with(|s| s.open(d));
            open_dialog();
            if scanning {
                spawn_local(scan());
            }
        }
        "pin-act" => {
            with(|s| s.toggle_pin_activity(&id));
            changed();
        }
        "close" => close_dialog(),
        "again" => {
            // The open entry logged again now, as its form shows it.
            let values = a.closest("form").ok().flatten().map(|f| form_values(&f)).unwrap_or_default();
            saved(with(|s| s.again(&values)));
        }
        "delete" => {
            with(|s| s.delete());
            close_dialog();
            changed();
        }
        "off-search" => {
            let q = el("f-name").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            spawn_local(off_search(q));
        }
        "tp-open" => {
            let pick = format!("{id}-pick");
            close_pickers(&pick);
            if let Some(p) = el(&pick).and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                if p.hidden() {
                    p.set_inner_html(&view::time_panel(&id, time_of(&id)));
                }
                p.set_hidden(!p.hidden());
            }
        }
        "tp-h" | "tp-m" | "tp-step" => {
            let hm = time_of(&id);
            let n: i64 = v.parse().unwrap_or(0);
            match act.as_str() {
                "tp-h" => set_time(&id, n * 60 + time::floor_step(hm % 60), 0),
                "tp-m" => {
                    set_time(&id, hm / 60 * 60 + n, 0);
                    close_pickers("");
                }
                _ => {
                    let (t, days) = time::step_hm(hm, n);
                    set_time(&id, t, days);
                }
            }
        }
        "paste-open" => {
            if let Some(b) = el("f-pastebox").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                b.set_hidden(!b.hidden());
                if !b.hidden() {
                    if let Some(t) = el("f-paste").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                        let _ = t.focus();
                    }
                }
            }
        }
        "scan-new" => {
            stop_scan();
            let then_log = with(|s| matches!(s.dlg, Some(Dlg::Scan { then_log: true })));
            with(|s| s.open(Dlg::Food { id: None, prefill: None, then_log }));
            open_dialog();
        }
        "off-pick" => {
            if let Ok(i) = v.parse::<usize>() {
                apply_live(with(|s| s.off_fill(i)));
            }
        }
        "undo" => {
            with(|s| s.undo());
            changed();
        }
        "toast-edit" => {
            let d = with(|s| s.toast.take().and_then(|t| t.edit));
            set_html("toast", "");
            if let Some(d) = d {
                with(|s| s.open(d));
                open_dialog();
            }
        }
        "install" => install_click(),
        "discard" => {
            let n = with(|s| s.outbox.len());
            let ok = win().confirm_with_message(&format!("Forget {n} change(s) not sent to the sheet yet?")).unwrap_or(false);
            if ok {
                with(|s| s.outbox.clear());
                save_all();
                spawn_local(sync(true));
                render();
            }
        }
        _ => {}
    }
}

/// After the dialog saved: closed, on to its next step (a new food's amount, say), or the error shown.
fn saved(r: Result<bool, String>) {
    match r {
        Ok(true) => {
            close_dialog();
            changed();
        }
        Ok(false) => {
            changed();
            open_dialog();
        }
        Err(msg) => set_html("f-err", &crate::html::esc(&msg)),
    }
}

fn on_submit(e: web_sys::Event) {
    let Some(form) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(kind) = form.get_attribute("data-f") else { return };
    e.prevent_default();
    let values = form_values(&form);
    match kind.as_str() {
        "dlg" => {
            if with(|s| matches!(s.dlg, Some(Dlg::Scan { .. }))) {
                let code = values.get("f-code").cloned().unwrap_or_default();
                stop_scan();
                spawn_local(found_code(code));
                return;
            }
            saved(with(|s| s.save(&values)));
        }
        "settings" => match with(|s| s.save_settings(&values)) {
            Ok(()) => changed(),
            Err(msg) => {
                let _ = win().alert_with_message(&msg);
            }
        },
        "cfg" => {
            with(|s| {
                s.url = values.get("c-url").cloned().unwrap_or_default().trim().to_string();
                s.key = values.get("c-key").cloned().unwrap_or_default().trim().to_string();
                s.error = None;
            });
            let cfg = with(|s| json!({ "url": s.url, "key": s.key }));
            put(K_CFG, &cfg);
            if let Some(a) = doc().active_element().and_then(|a| a.dyn_into::<HtmlElement>().ok()) {
                let _ = a.blur();
            }
            render();
            spawn_local(sync(true));
        }
        _ => {}
    }
}

fn on_input(e: web_sys::Event) {
    let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(kind) = t.get_attribute("data-i") else { return };
    let value = t.dyn_ref::<HtmlInputElement>().map(|i| i.value()).or_else(|| t.dyn_ref::<HtmlSelectElement>().map(|s| s.value())).unwrap_or_default();
    match kind.as_str() {
        "pick-q" => {
            // The search of a list: the Add window's, or the Foods tab's.
            let (h, typing) = with(|s| {
                let log = s.logging();
                s.browse_mut(log).q = value;
                let sport = matches!(s.dlg, Some(Dlg::Add { sport: true }));
                (view::pick_results(s, sport, log), !s.browse(log).q.trim().is_empty())
            });
            set_html("plist", &h);
            // While typing, the search covers every food: the tags step aside.
            if let Some(f) = el("ptags").and_then(|e| e.dyn_into::<HtmlElement>().ok()) {
                f.set_hidden(typing);
            }
        }
        "act-q" => {
            let h = with(|s| {
                s.act_q = value;
                view::act_rows(s)
            });
            set_html("alist", &h);
        }
        field => {
            let Some(form) = t.closest("form").ok().flatten() else { return };
            let values = form_values(&form);
            let field = field.to_string();
            apply_live(with(|s| s.live(&values, &field)));
        }
    }
}

/// Finger or mouse over the chart: crosshair and the values at that time.
fn on_pointer(e: web_sys::Event) {
    let Some(t) = e.target().and_then(|t| t.dyn_into::<Element>().ok()) else { return };
    let Some(svg) = t.closest("#chart").ok().flatten() else { return };
    let Some(pe) = e.dyn_ref::<web_sys::MouseEvent>() else { return };
    let r = svg.get_bounding_client_rect();
    if r.width() <= 0.0 {
        return;
    }
    let sx = (pe.client_x() as f64 - r.left()) / r.width() * chart::W;
    let (from, len) = with(|s| chart::frame(&s.data, s.day));
    let x = chart::minute_at(sx, len);
    let (geo, vals) = with(|s| (chart::cross(&s.data, s.day, s.now, x), chart::values_at(&s.data, s.day, x)));
    let (cx, yb, ye) = geo;
    let set = |sel: &str, attrs: &[(&str, String)]| {
        if let Ok(Some(n)) = svg.query_selector(sel) {
            for (k, v) in attrs {
                let _ = n.set_attribute(k, v);
            }
        }
    };
    set("#cx", &[("visibility", "visible".into())]);
    set(".cxl", &[("x1", format!("{cx:.1}")), ("x2", format!("{cx:.1}"))]);
    set(".cxb", &[("cx", format!("{cx:.1}")), ("cy", format!("{yb:.1}"))]);
    set(".cxe", &[("cx", format!("{cx:.1}")), ("cy", format!("{ye:.1}"))]);
    let (b, ea) = vals;
    let at = from + x;
    set_html("chr", &format!("{} · burnt <b>{}</b> · eaten <b>{}</b> · <b>{}</b>", time::fmt_hm(at), kc(b), kc(ea), signed(ea - b)));
}

fn tick() {
    let redraw = with(|s| {
        let old_today = s.today();
        let n = now();
        let moved = n != s.now;
        s.now = n;
        if s.day == old_today && s.today() != old_today {
            s.goto_day(s.today());
        }
        moved && s.dlg.is_none() && matches!(s.tab, Tab::Day | Tab::Month)
    });
    if redraw {
        render_soft();
    }
}

// ---------------------------------------------------------------- Installing the app

/// A value the page's first script keeps on `window` (index.html).
fn page_global(name: &str) -> JsValue {
    js_sys::Reflect::get(&win(), &name.into()).unwrap_or(JsValue::UNDEFINED)
}

/// Redraws the App block of Settings only, so a half-typed form elsewhere is kept.
fn set_install(i: Install) {
    with(|s| {
        // The browser's "installed" can come before the dialog's answer; it wins.
        if !(s.install == Install::Installed && i == Install::Accepted) {
            s.install = i;
        }
    });
    if let Some(e) = el("inst") {
        e.set_outer_html(&with(|s| view::install_section(s)));
    }
}

/// Opens the browser's install dialog: the offer is kept by index.html and can be used once.
fn install_click() {
    let ev = page_global("ebInstall");
    if ev.is_null() || ev.is_undefined() {
        return;
    }
    let _ = js_sys::Reflect::set(&win(), &"ebInstall".into(), &JsValue::NULL);
    let Some(prompt) = js_sys::Reflect::get(&ev, &"prompt".into()).ok().and_then(|f| f.dyn_into::<js_sys::Function>().ok()) else { return };
    // Called right in the click: the browser only opens its dialog for a tap.
    if prompt.call0(&ev).is_err() {
        set_install(Install::Dismissed);
        return;
    }
    set_install(Install::Asking);
    spawn_local(async move {
        let choice = js_sys::Reflect::get(&ev, &"userChoice".into()).ok().and_then(|p| p.dyn_into::<js_sys::Promise>().ok());
        let outcome = match choice {
            Some(p) => JsFuture::from(p).await.ok().and_then(|c| js_sys::Reflect::get(&c, &"outcome".into()).ok()).and_then(|o| o.as_string()),
            None => None,
        };
        set_install(if outcome.as_deref() == Some("accepted") { Install::Accepted } else { Install::Dismissed });
    });
}

fn install_state() -> Install {
    if page_global("ebStandalone").as_bool() == Some(true) {
        Install::Standalone
    } else if !page_global("ebInstall").is_null() && !page_global("ebInstall").is_undefined() {
        Install::Offered
    } else if page_global("ebCanInstall").as_bool() == Some(false) {
        Install::Unsupported
    } else {
        Install::Waiting
    }
}

fn listen(target: &web_sys::EventTarget, ev: &str, f: impl FnMut(web_sys::Event) + 'static) {
    let cb = Closure::<dyn FnMut(web_sys::Event)>::new(f);
    let _ = target.add_event_listener_with_callback(ev, cb.as_ref().unchecked_ref());
    cb.forget();
}

#[wasm_bindgen(start)]
pub fn start() {
    std::panic::set_hook(Box::new(|info| web_sys::console::error_1(&info.to_string().into())));
    let mut st = State::new(now(), Box::new(uuid));
    if let Some(c) = load(K_CFG) {
        st.url = c.get("url").and_then(Value::as_str).unwrap_or("").to_string();
        st.key = c.get("key").and_then(Value::as_str).unwrap_or("").to_string();
    }
    if let Some(s) = store() {
        let _ = s.remove_item(K_AI);
    }
    // Changes waiting to be sent, minus any to a table the app no longer has (portions, before units).
    st.outbox = load(K_OUTBOX)
        .and_then(|v| v.as_array().map(|a| a.iter().filter_map(Op::from_json).filter(|op| crate::model::TABLES.contains(&op.table.as_str())).collect()))
        .unwrap_or_default();
    st.last_sync = load(K_SYNC).and_then(|v| v.as_i64());
    let tables = load(K_TABLES).map(|v| Tables::from_json(&v)).unwrap_or_default();
    st.pulled(tables);
    if st.url.is_empty() {
        st.tab = Tab::Settings;
    }
    st.install = install_state();
    st.version = page_global("ebVersion").as_string().unwrap_or_default();
    ST.with(|s| *s.borrow_mut() = Some(st));
    render();

    let d: web_sys::EventTarget = doc().into();
    listen(&d, "click", on_click);
    listen(&d, "submit", on_submit);
    listen(&d, "input", on_input);
    listen(&d, "pointerdown", on_pointer);
    listen(&d, "pointermove", on_pointer);
    if let Some(dlg) = dialog_el() {
        let t: web_sys::EventTarget = dlg.into();
        listen(&t, "close", |_| {
            stop_scan();
            with(|s| s.close());
        });
    }
    listen(&d, "visibilitychange", |_| {
        if doc().hidden() {
            stop_scan();
            return;
        }
        tick();
        let stale = with(|s| s.last_sync.map(|t| now() - t >= 1).unwrap_or(true));
        if stale {
            spawn_local(sync(true));
        }
    });
    let w: web_sys::EventTarget = win().into();
    listen(&w, "online", |_| spawn_local(sync(false)));
    listen(&w, "eb-install", |_| {
        if with(|s| s.install) != Install::Standalone {
            set_install(Install::Offered);
        }
    });
    listen(&w, "appinstalled", |_| {
        let _ = js_sys::Reflect::set(&win(), &"ebInstall".into(), &JsValue::NULL);
        set_install(Install::Installed);
    });
    let every = Closure::<dyn FnMut()>::new(|| {
        tick();
        spawn_local(sync(false));
    });
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(every.as_ref().unchecked_ref(), 30_000);
    every.forget();
    spawn_local(sync(true));
    spawn_local(load_ciqual());
}

/// The Ciqual food table, from the files served with the app (cached by the service worker for offline use).
async fn load_ciqual() {
    let index = fetch_text(crate::ciqual::INDEX_URL, None).await;
    let groups = fetch_text(crate::ciqual::GROUPS_URL, None).await;
    match index.and_then(|i| groups.and_then(|g| crate::ciqual::Ciqual::parse(&i, &g))) {
        Ok(c) => {
            with(|s| s.ciqual = Some(c));
            render_soft();
        }
        Err(e) => web_sys::console::warn_1(&format!("Ciqual not loaded: {e}").into()),
    }
}
