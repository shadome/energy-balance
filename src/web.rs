//! The browser side: draws the state into the page, turns clicks and typing into state changes,
//! keeps a copy in localStorage, talks to the sheet and to Open Food Facts, runs the camera, and
//! sends label photos to the Claude API when a key is set.

use crate::chart;
use crate::html::{kc, signed};
use crate::label;
use crate::model::{Op, Tables};
use crate::off::{self, OffItem};
use crate::state::{Dlg, Form, Live, State, Tab};
use crate::time::{self, Min};
use crate::view;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{Document, Element, HtmlDialogElement, HtmlElement, HtmlInputElement, HtmlSelectElement, HtmlVideoElement, Window};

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
    set_html("app", &main);
    set_html("toast", &toast);
    if let Some((id, pos)) = focus {
        if let Some(i) = el(&id).and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
            let _ = i.focus();
            if let Some(p) = pos {
                let _ = i.set_selection_range(p, p);
            }
        }
    }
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
            }
            Live::Html(id, h) => set_html(id, &h),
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
            close_dialog();
            with(|s| s.quick_food(&id));
            changed();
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

// ---------------------------------------------------------------- Label photos (Claude API)

/// A progress or error line in whichever dialog asked for the photo.
fn photo_msg(t: &str) {
    if with(|s| matches!(s.dlg, Some(Dlg::Scan { .. }))) {
        scan_msg(t);
    } else {
        with(|s| {
            s.off.clear();
            s.off_msg = t.to_string();
        });
        set_html("offres", &with(|s| view::off_results(s)));
    }
}

/// Shrinks the photo: at most `label::MAX_SIDE` pixels on its long side, in greyscale, as WebP (or JPEG
/// where WebP cannot be encoded), lowering quality then size until it fits in `label::MAX_BYTES`.
/// Returns (media type, base64 data, size in bytes).
async fn shrink(file: &web_sys::File) -> Result<(String, String, usize), String> {
    let url = web_sys::Url::create_object_url_with_blob(file).map_err(|_| "cannot open the photo")?;
    let img = web_sys::HtmlImageElement::new().map_err(|_| "cannot open the photo")?;
    img.set_src(&url);
    let decoded = JsFuture::from(img.decode()).await;
    let _ = web_sys::Url::revoke_object_url(&url);
    decoded.map_err(|_| "this file is not a photo the browser can read")?;
    let (w, h) = (img.natural_width() as f64, img.natural_height() as f64);
    if w < 1.0 || h < 1.0 {
        return Err("empty photo".into());
    }
    let canvas: web_sys::HtmlCanvasElement = doc().create_element("canvas").map_err(|_| "canvas")?.unchecked_into();
    let mut side = label::MAX_SIDE as f64;
    let mut best = None;
    for _ in 0..4 {
        let k = (side / w.max(h)).min(1.0);
        let (cw, ch) = ((w * k).round().max(1.0), (h * k).round().max(1.0));
        canvas.set_width(cw as u32);
        canvas.set_height(ch as u32);
        let ctx: web_sys::CanvasRenderingContext2d =
            canvas.get_context("2d").ok().flatten().ok_or("canvas")?.unchecked_into();
        ctx.set_filter("grayscale(1)");
        ctx.draw_image_with_html_image_element_and_dw_and_dh(&img, 0.0, 0.0, cw, ch).map_err(|_| "cannot draw the photo")?;
        for q in [0.8, 0.6] {
            let mut url = canvas.to_data_url_with_type_and_encoder_options("image/webp", &JsValue::from_f64(q)).unwrap_or_default();
            if !url.starts_with("data:image/webp") {
                url = canvas.to_data_url_with_type_and_encoder_options("image/jpeg", &JsValue::from_f64(q)).unwrap_or_default();
            }
            let Some((head, data)) = url.split_once(',') else { continue };
            let media = head.trim_start_matches("data:").trim_end_matches(";base64").to_string();
            let bytes = data.len() / 4 * 3;
            let fits = bytes <= label::MAX_BYTES;
            best = Some((media, data.to_string(), bytes));
            if fits {
                return Ok(best.unwrap());
            }
        }
        side *= 0.8;
    }
    best.ok_or_else(|| "cannot encode the photo".into())
}

async fn read_label(file: web_sys::File) {
    let (key, model) = with(|s| (s.ai_key.clone(), s.ai_model.clone()));
    photo_msg("Shrinking the photo…");
    let (media, data, bytes) = match shrink(&file).await {
        Ok(x) => x,
        Err(e) => return photo_msg(&format!("Could not use the photo: {e}.")),
    };
    photo_msg(&format!("Sending {} KB to Claude…", (bytes + 512) / 1024));
    let init = web_sys::RequestInit::new();
    init.set_method("POST");
    init.set_body(&JsValue::from_str(&label::request_body(&model, &media, &data)));
    let Ok(h) = web_sys::Headers::new() else { return };
    let _ = h.set("x-api-key", &key);
    for (k, v) in label::headers(&model) {
        let _ = h.set(k, v);
    }
    init.set_headers(&h);
    let reply = async {
        let resp: web_sys::Response = JsFuture::from(win().fetch_with_str_and_init(label::API_URL, &init))
            .await
            .map_err(|_| "could not reach the Claude API (offline?)".to_string())?
            .unchecked_into();
        let text = JsFuture::from(resp.text().map_err(|_| "unreadable reply")?).await.map_err(|_| "unreadable reply")?;
        label::parse_response(resp.status(), &text.as_string().unwrap_or_default())
    }
    .await;
    let (item, used) = match reply {
        Ok(x) => x,
        Err(e) => return photo_msg(&format!("Label not read: {e}.")),
    };
    let note = format!("Read by {} ({} KB sent). Check the values against the label.", used.describe(), (bytes + 512) / 1024);
    match with(|s| s.dlg.clone()) {
        Some(Dlg::Scan { then_log }) => {
            with(|s| {
                s.open(Dlg::Food { id: None, prefill: Some(item), then_log });
                s.off_msg = note;
            });
            open_dialog();
        }
        Some(Dlg::Food { .. }) => {
            apply_live(crate::state::item_fill(&item));
            photo_msg(&note);
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- Events

fn form_values(root: &Element) -> Form {
    let mut f = Form::new();
    if let Ok(list) = root.query_selector_all("input[id], select[id]") {
        for i in 0..list.length() {
            let Some(n) = list.get(i) else { continue };
            if let Some(inp) = n.dyn_ref::<HtmlInputElement>() {
                let v = if inp.type_() == "checkbox" { if inp.checked() { "1".into() } else { String::new() } } else { inp.value() };
                f.insert(inp.id(), v);
            } else if let Some(sel) = n.dyn_ref::<HtmlSelectElement>() {
                f.insert(sel.id(), sel.value());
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
        "qf" => {
            with(|s| s.quick_food(&id));
            changed();
        }
        "entry" => {
            let d = with(|s| {
                s.data.food_log.iter().find(|e| e.id == id).map(|e| {
                    if e.is_one_off() {
                        Dlg::OneOff { id: Some(id.clone()), name: String::new() }
                    } else {
                        Dlg::Entry { id: Some(id.clone()), food_id: e.food_id.clone() }
                    }
                })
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
        "qs" | "adhoc" | "one-off" | "new-food" | "new-food-log" | "edit-food" | "new-act" | "edit-act" | "scan-log" | "scan-dict" => {
            let d = match act.as_str() {
                "qs" => Dlg::Sport { id: None, activity_id: id },
                "adhoc" => Dlg::Sport { id: None, activity_id: String::new() },
                "one-off" => Dlg::OneOff { id: None, name: v },
                "new-food" => Dlg::Food { id: None, prefill: None, then_log: false },
                "new-food-log" => Dlg::Food {
                    id: None,
                    prefill: Some(OffItem { name: v, ..Default::default() }),
                    then_log: true,
                },
                "edit-food" => Dlg::Food { id: Some(id), prefill: None, then_log: false },
                "new-act" => Dlg::Activity { id: None },
                "edit-act" => Dlg::Activity { id: Some(id) },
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
        "pin-food" => {
            with(|s| s.toggle_pin_food(&id));
            changed();
        }
        "pin-act" => {
            with(|s| s.toggle_pin_activity(&id));
            changed();
        }
        "close" => close_dialog(),
        "delete" => {
            with(|s| s.delete());
            close_dialog();
            changed();
        }
        "off-search" => {
            let q = el("f-name").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()).map(|i| i.value()).unwrap_or_default();
            spawn_local(off_search(q));
        }
        "label-photo" => {
            if with(|s| s.ai_key.is_empty()) {
                photo_msg("To read label photos, add a Claude API key in ⚙ (Label photos).");
            } else if let Some(i) = el("labelpic").and_then(|e| e.dyn_into::<HtmlInputElement>().ok()) {
                stop_scan(); // the phone's camera app needs the camera
                scan_msg("Take the photo with the nutrition table filling the frame.");
                i.set_value("");
                // Opened once this click handler has returned: the picker's own click would re-enter it.
                set_timeout(0, move || i.click());
            }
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
            match with(|s| s.save(&values)) {
                Ok(_) => {
                    close_dialog();
                    changed();
                }
                Err(msg) => set_html("f-err", &crate::html::esc(&msg)),
            }
        }
        "settings" => match with(|s| s.save_settings(&values)) {
            Ok(()) => {
                with(|s| s.toast = None);
                changed();
            }
            Err(msg) => {
                let _ = win().alert_with_message(&msg);
            }
        },
        "ai" => {
            with(|s| {
                s.ai_key = values.get("a-key").cloned().unwrap_or_default().trim().to_string();
                s.ai_model = values.get("a-model").cloned().unwrap_or_else(|| label::DEFAULT_MODEL.into());
            });
            put(K_AI, &with(|s| json!({ "key": s.ai_key, "model": s.ai_model })));
            if let Some(a) = doc().active_element().and_then(|a| a.dyn_into::<HtmlElement>().ok()) {
                let _ = a.blur();
            }
            render();
        }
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
        "food-q" => {
            let h = with(|s| {
                s.food_q = value;
                view::food_chips(s)
            });
            set_html("fchips", &h);
        }
        "dict-q" => {
            let h = with(|s| {
                s.dict_q = value;
                view::dict_rows(s)
            });
            set_html("dlist", &h);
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
    let x = chart::minute_at(sx);
    let (geo, vals, day) = with(|s| (chart::cross(&s.data, s.day, s.now, x), chart::values_at(&s.data, s.day, x), s.day));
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
    let at = time::day_start(day) + x;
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
    if let Some(a) = load(K_AI) {
        st.ai_key = a.get("key").and_then(Value::as_str).unwrap_or("").to_string();
        if let Some(m) = a.get("model").and_then(Value::as_str).filter(|m| label::MODELS.iter().any(|x| x.0 == *m)) {
            st.ai_model = m.to_string();
        }
    }
    st.outbox = load(K_OUTBOX).and_then(|v| v.as_array().map(|a| a.iter().filter_map(Op::from_json).collect())).unwrap_or_default();
    st.last_sync = load(K_SYNC).and_then(|v| v.as_i64());
    let tables = load(K_TABLES).map(|v| Tables::from_json(&v)).unwrap_or_default();
    st.pulled(tables);
    if st.url.is_empty() {
        st.tab = Tab::Settings;
    }
    ST.with(|s| *s.borrow_mut() = Some(st));
    render();

    let d: web_sys::EventTarget = doc().into();
    listen(&d, "click", on_click);
    listen(&d, "submit", on_submit);
    listen(&d, "input", on_input);
    listen(&d, "change", |e| {
        let Some(i) = e.target().and_then(|t| t.dyn_into::<HtmlInputElement>().ok()) else { return };
        if i.id() == "labelpic" {
            if let Some(f) = i.files().and_then(|l| l.get(0)) {
                spawn_local(read_label(f));
            }
        }
    });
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
    let every = Closure::<dyn FnMut()>::new(|| {
        tick();
        spawn_local(sync(false));
    });
    let _ = win().set_interval_with_callback_and_timeout_and_arguments_0(every.as_ref().unchecked_ref(), 30_000);
    every.forget();
    spawn_local(sync(true));
}
