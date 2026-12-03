//! Reading a nutrition label from a photo with the Claude API (Anthropic). The phone sends the
//! shrunk photo straight to the API with the person's own key; nothing goes through the sheet.

use crate::model::{Nutr, Unit};
use crate::off::{gtin_from_scan, OffItem};
use serde_json::{json, Value};

pub const API_URL: &str = "https://api.anthropic.com/v1/messages";
pub const API_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";

/// (model id, label in the settings, $ per million input tokens, $ per million output tokens).
pub const MODELS: [(&str, &str, f64, f64); 3] = [
    ("claude-opus-5-5", "Claude Opus 5.5 (most accurate)", 4.0, 20.0),
    ("claude-sonnet-5-5", "Claude Sonnet 5.5", 2.0, 10.0),
    ("claude-haiku-5-5", "Claude Haiku 5.5 (cheapest)", 0.10, 0.50),
];
pub const DEFAULT_MODEL: &str = "claude-opus-5-5";

/// Longest side of the photo sent, in pixels, and the most bytes the encoded photo may take.
pub const MAX_SIDE: u32 = 1280;
pub const MAX_BYTES: usize = 250_000;

const SYSTEM: &str = "You read food packaging photos for a calorie-tracking app. The photo usually shows a \
nutrition table, sometimes with the front of the pack. Fill every field from what is printed:
- Prefer the per 100 g column (per 100 ml for drinks). Use per-portion values only when nothing per 100 g or 100 ml is printed: then basis is \"piece\".
- kcal: energy in kcal. If only kJ is printed, divide by 4.184.
- carbs is total carbohydrate as printed (not only sugars); fibre is dietary fibre. A value that is not printed is 0; \"traces\" or \"<0.5\" count as the number shown, or 0 for traces.
- portion: the size of one portion or piece in g or ml when printed (e.g. \"1 biscuit = 12.5 g\"), else 0.
- portion_name: what one portion is, in one or two words of the pack's language, singular (\"biscuit\", \"tranche\", \"bowl\"); \"portion\" if the pack does not say; empty when portion is 0.
- name: the product name and brand as printed on the pack, if visible, else an empty string. Keep the pack's language.
- barcode: the digits printed under a barcode, if visible, else an empty string.
- readable: false when the photo shows no legible nutrition values.";

fn schema() -> Value {
    let num = json!({"type": "number"});
    json!({
        "type": "object",
        "properties": {
            "readable": {"type": "boolean"},
            "name": {"type": "string"},
            "basis": {"type": "string", "enum": ["100g", "100ml", "piece"]},
            "kcal": num, "protein": num, "carbs": num, "fat": num, "fibre": num,
            "portion": num,
            "portion_name": {"type": "string"},
            "barcode": {"type": "string"}
        },
        "required": ["readable", "name", "basis", "kcal", "protein", "carbs", "fat", "fibre", "portion", "portion_name", "barcode"],
        "additionalProperties": false
    })
}

fn uses_fallback(model: &str) -> bool {
    model.starts_with("claude-opus") || model.starts_with("claude-sonnet")
}

/// The request headers (besides the key): API version, browser access, and the refusal fallback beta when used.
pub fn headers(model: &str) -> Vec<(&'static str, &'static str)> {
    let mut h = vec![
        ("content-type", "application/json"),
        ("anthropic-version", API_VERSION),
        ("anthropic-dangerous-direct-browser-access", "true"),
    ];
    if uses_fallback(model) {
        h.push(("anthropic-beta", FALLBACK_BETA));
    }
    h
}

/// The JSON body for one photo (`media_type` image/webp or image/jpeg, `data` base64).
pub fn request_body(model: &str, media_type: &str, data: &str) -> String {
    let mut body = json!({
        "model": model,
        "max_tokens": 8000,
        "system": SYSTEM,
        "output_config": {"effort": "low", "format": {"type": "json_schema", "schema": schema()}},
        "messages": [{"role": "user", "content": [
            {"type": "image", "source": {"type": "base64", "media_type": media_type, "data": data}},
            {"type": "text", "text": "Read this food label."}
        ]}]
    });
    if uses_fallback(model) {
        // On a refusal, the API re-runs the request on a suitable model within the same call.
        body["fallbacks"] = json!("default");
    }
    body.to_string()
}

/// What one read cost: (model that answered, input tokens, output tokens, estimated US dollars if the price is known).
#[derive(Clone, Debug, PartialEq)]
pub struct Usage {
    pub model: String,
    pub input: u64,
    pub output: u64,
    pub usd: Option<f64>,
}

impl Usage {
    pub fn describe(&self) -> String {
        let name = MODELS.iter().find(|m| self.model.starts_with(m.0)).map(|m| m.1.split(" (").next().unwrap_or(m.1)).unwrap_or(&self.model);
        let cost = match self.usd {
            Some(d) if d < 0.01 => format!(" ≈ {:.2} ¢", d * 100.0),
            Some(d) => format!(" ≈ {:.1} ¢", d * 100.0),
            None => String::new(),
        };
        format!("{name}, {} + {} tokens{cost}", self.input, self.output)
    }
}

fn usage(v: &Value) -> Usage {
    let model = v.get("model").and_then(Value::as_str).unwrap_or("").to_string();
    let u = v.get("usage").cloned().unwrap_or(Value::Null);
    let n = |k: &str| u.get(k).and_then(Value::as_u64).unwrap_or(0);
    let input = n("input_tokens") + n("cache_creation_input_tokens") + n("cache_read_input_tokens");
    let output = n("output_tokens");
    let usd = MODELS
        .iter()
        .find(|m| model.starts_with(m.0))
        .map(|m| (input as f64 * m.2 + output as f64 * m.3) / 1_000_000.0);
    Usage { model, input, output, usd }
}

fn api_error(v: &Value, status: u16) -> String {
    let msg = v.pointer("/error/message").and_then(Value::as_str).unwrap_or("");
    let kind = v.pointer("/error/type").and_then(Value::as_str).unwrap_or("");
    match (status, kind) {
        (401, _) | (_, "authentication_error") => "the Claude API key was refused: check it in ⚙".into(),
        (403, _) | (_, "permission_error") => format!("this key may not use that model ({msg})"),
        (429, _) | (_, "rate_limit_error") => "too many requests: try again in a minute".into(),
        (529, _) | (_, "overloaded_error") => "Claude is overloaded: try again shortly".into(),
        (_, "invalid_request_error") if msg.contains("credit") => format!("no API credit left ({msg})"),
        _ if !msg.is_empty() => msg.to_string(),
        _ => format!("HTTP {status}"),
    }
}

/// Turns the API's answer into a food to fill the form with, and what it cost.
pub fn parse_response(status: u16, text: &str) -> Result<(OffItem, Usage), String> {
    let v: Value = serde_json::from_str(text).map_err(|_| format!("unexpected answer (HTTP {status})"))?;
    if v.get("type").and_then(Value::as_str) == Some("error") || !(200..300).contains(&status) {
        return Err(api_error(&v, status));
    }
    let used = usage(&v);
    match v.get("stop_reason").and_then(Value::as_str) {
        Some("refusal") => return Err("Claude declined to read this photo".into()),
        Some("max_tokens") => return Err("the answer was cut off: try again".into()),
        _ => {}
    }
    let out = v
        .get("content")
        .and_then(Value::as_array)
        .and_then(|a| a.iter().rev().find(|b| b.get("type").and_then(Value::as_str) == Some("text")))
        .and_then(|b| b.get("text").and_then(Value::as_str))
        .ok_or("no answer in the reply")?;
    let r: Value = serde_json::from_str(out).map_err(|_| "the answer was not in the expected form".to_string())?;
    let f = |k: &str| r.get(k).and_then(Value::as_f64).filter(|x| x.is_finite() && *x >= 0.0).unwrap_or(0.0);
    if r.get("readable") == Some(&Value::Bool(false)) {
        return Err("no legible nutrition table in this photo: get closer, with the table filling the frame".into());
    }
    let mut unit = match r.get("basis").and_then(Value::as_str) {
        Some("100ml") => Unit::Ml,
        Some("piece") => Unit::Pc,
        _ => Unit::G,
    };
    let portion = f("portion");
    let mut per = Nutr { kcal: f("kcal"), protein: f("protein"), carbs: f("carbs"), fat: f("fat"), fibre: f("fibre") };
    if unit == Unit::Pc && portion > 0.0 {
        // Only per-portion values printed, but the portion's weight too: store per 100 g like the rest.
        per = per.scale(100.0 / portion);
        unit = Unit::G;
    }
    let item = OffItem {
        code: r.get("barcode").and_then(Value::as_str).and_then(gtin_from_scan).unwrap_or_default(),
        name: r.get("name").and_then(Value::as_str).unwrap_or("").trim().to_string(),
        per,
        unit,
        portion: if unit == Unit::Pc { 0.0 } else { portion },
        portion_name: r.get("portion_name").and_then(Value::as_str).unwrap_or("").trim().to_string(),
    };
    Ok((item, used))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(answer: Value) -> String {
        json!({
            "id": "msg_1", "type": "message", "role": "assistant", "model": "claude-opus-5-5",
            "content": [{"type": "thinking", "thinking": "", "signature": "x"}, {"type": "text", "text": answer.to_string()}],
            "stop_reason": "end_turn",
            "usage": {"input_tokens": 2000, "output_tokens": 500}
        })
        .to_string()
    }

    #[test]
    fn builds_the_request() {
        let b: Value = serde_json::from_str(&request_body("claude-opus-5-5", "image/webp", "AAAA")).unwrap();
        assert_eq!(b["model"], "claude-opus-5-5");
        assert_eq!(b["fallbacks"], "default");
        assert_eq!(b["output_config"]["format"]["type"], "json_schema");
        assert_eq!(b["messages"][0]["content"][0]["source"]["media_type"], "image/webp");
        assert!(headers("claude-opus-5-5").contains(&("anthropic-beta", FALLBACK_BETA)));
        let h: Value = serde_json::from_str(&request_body("claude-haiku-5-5", "image/jpeg", "AAAA")).unwrap();
        assert!(h.get("fallbacks").is_none());
        assert!(!headers("claude-haiku-5-5").iter().any(|(k, _)| *k == "anthropic-beta"));
    }

    #[test]
    fn reads_the_answer() {
        let ans = json!({"readable": true, "name": "Biscuits au chocolat", "basis": "100g", "kcal": 489, "protein": 6.2,
            "carbs": 63, "fat": 23, "fibre": 3.1, "portion": 12.5, "portion_name": "biscuit", "barcode": "3 017620 422003"});
        let (it, u) = parse_response(200, &reply(ans)).unwrap();
        assert_eq!(it.name, "Biscuits au chocolat");
        assert_eq!(it.unit, Unit::G);
        assert_eq!((it.portion, it.portion_name.as_str()), (12.5, "biscuit"));
        assert_eq!(it.per.kcal, 489.0);
        assert_eq!(it.code, "3017620422003");
        assert_eq!((u.input, u.output), (2000, 500));
        assert!((u.usd.unwrap() - 0.018).abs() < 1e-9);
        assert_eq!(u.describe(), "Claude Opus 5.5, 2000 + 500 tokens ≈ 1.8 ¢");

        let piece = json!({"readable": true, "name": "", "basis": "piece", "kcal": 95, "protein": 1, "carbs": 20,
            "fat": 1, "fibre": 0, "portion": 25, "portion_name": "bar", "barcode": ""});
        let (it, _) = parse_response(200, &reply(piece)).unwrap();
        assert_eq!((it.unit, it.portion, it.code.as_str()), (Unit::G, 25.0, ""));
        assert_eq!(it.per.kcal, 380.0);
        let piece = json!({"readable": true, "name": "", "basis": "piece", "kcal": 95, "protein": 1, "carbs": 20,
            "fat": 1, "fibre": 0, "portion": 0, "portion_name": "", "barcode": ""});
        let (it, _) = parse_response(200, &reply(piece)).unwrap();
        assert_eq!((it.unit, it.portion), (Unit::Pc, 0.0));

        let none = json!({"readable": false, "name": "", "basis": "100g", "kcal": 0, "protein": 0, "carbs": 0,
            "fat": 0, "fibre": 0, "portion": 0, "portion_name": "", "barcode": ""});
        assert!(parse_response(200, &reply(none)).unwrap_err().contains("no legible"));
    }

    #[test]
    fn explains_failures() {
        let e = json!({"type": "error", "error": {"type": "authentication_error", "message": "invalid x-api-key"}}).to_string();
        assert!(parse_response(401, &e).unwrap_err().contains("key was refused"));
        let refusal = json!({"type": "message", "model": "claude-opus-5-5", "content": [], "stop_reason": "refusal", "usage": {}}).to_string();
        assert!(parse_response(200, &refusal).unwrap_err().contains("declined"));
        assert!(parse_response(502, "<html>").is_err());
    }
}
