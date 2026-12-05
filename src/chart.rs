//! The day chart: cumulative kcal burnt (basal + sport) and eaten over the awake hours (wake-up → bedtime),
//! as inline SVG. Burnt starts at what the night burnt; it is solid up to now and dashed where it is
//! projected. Eaten rises over the half hour after each food, the time it takes to feel full.

use crate::energy;
use crate::html::kc;
use crate::model::{Data, FoodEntry};
use crate::time::{self, Min, DAY};
use std::fmt::Write;

pub const W: f64 = 360.0;
pub const H: f64 = 150.0;
const L: f64 = 30.0;
const R: f64 = 36.0;
const T: f64 = 8.0;
const B: f64 = 15.0;

/// Points of a curve: (minutes since wake-up, kcal).
type Pts = Vec<(i64, f64)>;

/// What the chart of `day` spans: (wake-up, minutes until bedtime).
pub fn frame(data: &Data, day: i64) -> (Min, i64) {
    let (a, b) = energy::awake_window(&data.settings, day);
    (a, (b - a).max(60))
}

fn px(min: i64, len: i64) -> f64 {
    L + (W - L - R) * min as f64 / len as f64
}

fn py(k: f64, ymax: f64) -> f64 {
    T + (H - T - B) * (1.0 - k / ymax)
}

/// Minutes since wake-up for a horizontal position in SVG units, on a chart `len` minutes wide.
pub fn minute_at(svg_x: f64, len: i64) -> i64 {
    (((svg_x - L) / (W - L - R)) * len as f64).round().clamp(0.0, len as f64) as i64
}

fn hour_label(t: Min) -> String {
    let m = t.rem_euclid(DAY);
    if m % 60 == 0 {
        format!("{:02}", m / 60)
    } else {
        time::fmt_hm(m)
    }
}

fn scale(v: f64) -> (f64, f64) {
    let raw = v.max(400.0) * 1.06;
    let step = if raw <= 1000.0 {
        250.0
    } else if raw <= 2500.0 {
        500.0
    } else {
        1000.0
    };
    ((raw / step).ceil() * step, step)
}

fn path(pts: &[(i64, f64)], len: i64, ymax: f64) -> String {
    let mut d = String::new();
    for (i, (x, k)) in pts.iter().enumerate() {
        let _ = write!(d, "{}{:.1},{:.1}", if i == 0 { "M" } else { "L" }, px(*x, len), py(*k, ymax));
    }
    d
}

struct Series {
    from: Min,
    len: i64,
    burnt: Vec<(i64, f64)>,
    eaten: Vec<(i64, f64)>,
    now_x: Option<i64>,
    future: bool,
    ymax: f64,
    step: f64,
}

fn series(data: &Data, day: i64, now: Min) -> Series {
    let (from, len) = frame(data, day);
    let today_day = time::day_of(now);
    let now_x = (today_day == day).then(|| (now - from).clamp(0, len));
    let sports = energy::sports_in(data, day);
    let burnt = energy::burnt_series(&data.settings, day, &sports, now_x.map(|x| from + x));
    let entries: Vec<&FoodEntry> = data.food_entries(day).collect();
    let eaten = energy::eaten_series(from, len, &entries, now_x.unwrap_or(len));
    let top = burnt.last().map(|p| p.1).unwrap_or(0.0).max(eaten.last().map(|p| p.1).unwrap_or(0.0));
    let (ymax, step) = scale(top);
    Series { from, len, burnt, eaten, now_x, future: day > today_day, ymax, step }
}

/// The values under a given minute since wake-up: (burnt, eaten), as the curves show them.
pub fn values_at(data: &Data, day: i64, x: i64) -> (f64, f64) {
    let (from, len) = frame(data, day);
    let sports = energy::sports_in(data, day);
    let burnt = energy::burnt_until(&data.settings, day, &sports, from + x);
    let entries: Vec<&FoodEntry> = data.food_entries(day).collect();
    (burnt, energy::eaten_at(&entries, from + len, from + x))
}

/// Crosshair geometry for minute `x`: (svg x, burnt y, eaten y).
pub fn cross(data: &Data, day: i64, now: Min, x: i64) -> (f64, f64, f64) {
    let s = series(data, day, now);
    let (b, e) = values_at(data, day, x);
    (px(x, s.len), py(b, s.ymax), py(e, s.ymax))
}

pub fn day_chart(data: &Data, day: i64, now: Min) -> String {
    let s = series(data, day, now);
    let len = s.len;
    let mut o = String::new();
    let _ = write!(
        o,
        r#"<svg id="chart" viewBox="0 0 {W} {H}" role="img" aria-label="Cumulative kcal burnt and eaten over the day">"#
    );
    // Grid and axes.
    let mut k = 0.0;
    while k <= s.ymax + 0.1 {
        let y = py(k, s.ymax);
        let _ = write!(
            o,
            r#"<line class="{}" x1="{L}" x2="{:.1}" y1="{y:.1}" y2="{y:.1}"/><text class="ax" x="{:.1}" y="{:.1}" text-anchor="end">{}</text>"#,
            if k == 0.0 { "base" } else { "grid" },
            W - R,
            L - 4.0,
            y + 3.0,
            kc(k)
        );
        k += s.step;
    }
    // Hours on the clock: every 3 h (4 h for a long day), plus wake-up and bedtime when no tick is near them.
    let step = if len <= 18 * 60 { 180 } else { 240 };
    let mut ticks: Vec<i64> = Vec::new();
    let mut t = s.from + (step - s.from.rem_euclid(step)) % step;
    while t <= s.from + len {
        ticks.push(t - s.from);
        t += step;
    }
    for edge in [0, len] {
        if ticks.iter().all(|x| (x - edge).abs() >= 75) {
            ticks.push(edge);
        }
    }
    for x in ticks {
        let anchor = if x < 30 { "start" } else if len - x < 30 { "end" } else { "middle" };
        let _ = write!(
            o,
            r#"<text class="ax" x="{:.1}" y="{:.1}" text-anchor="{anchor}">{}</text>"#,
            px(x, len),
            H - 4.0,
            hour_label(s.from + x)
        );
    }
    if let Some(n) = s.now_x {
        let _ = write!(o, r#"<line class="now" x1="{0:.1}" x2="{0:.1}" y1="{T}" y2="{1:.1}"/>"#, px(n, len), H - B);
    }
    // Burnt: solid until now, dashed after.
    let (done, todo): (Pts, Pts) = match s.now_x {
        Some(n) => (
            s.burnt.iter().copied().filter(|p| p.0 <= n).collect(),
            s.burnt.iter().copied().filter(|p| p.0 >= n).collect(),
        ),
        None if s.future => (Vec::new(), s.burnt.clone()),
        None => (s.burnt.clone(), Vec::new()),
    };
    if todo.len() > 1 {
        let _ = write!(o, r#"<path class="burnt proj" d="{}"/>"#, path(&todo, len, s.ymax));
    }
    if done.len() > 1 {
        let _ = write!(o, r#"<path class="burnt" d="{}"/>"#, path(&done, len, s.ymax));
    }
    let _ = write!(o, r#"<path class="eaten" d="{}"/>"#, path(&s.eaten, len, s.ymax));
    // End labels, pushed apart when they would overlap.
    let (bk, ek) = (s.burnt.last().map(|p| p.1).unwrap_or(0.0), s.eaten.last().map(|p| p.1).unwrap_or(0.0));
    let (mut yb, mut ye) = (py(bk, s.ymax), py(ek, s.ymax));
    if (yb - ye).abs() < 10.0 {
        let mid = (yb + ye) / 2.0;
        let (lo, hi) = (mid - 5.0, mid + 5.0);
        if bk >= ek {
            yb = lo;
            ye = hi;
        } else {
            ye = lo;
            yb = hi;
        }
    }
    let ex = s.eaten.last().map(|p| p.0).unwrap_or(0);
    let _ = write!(
        o,
        r#"<text class="lbl" x="{:.1}" y="{:.1}">{}</text><text class="lbl" x="{:.1}" y="{:.1}">{}</text>"#,
        W - R + 4.0,
        yb + 3.0,
        kc(bk),
        if ex >= len - 30 { W - R + 4.0 } else { px(ex, len) + 4.0 },
        ye + 3.0,
        kc(ek)
    );
    // Crosshair (moved by the pointer handler) and a hit area over the plot.
    let _ = write!(
        o,
        r#"<g id="cx" visibility="hidden"><line class="cxl" x1="0" x2="0" y1="{T}" y2="{:.1}"/><circle class="cxb" r="3.5" cx="0" cy="0"/><circle class="cxe" r="3.5" cx="0" cy="0"/></g><rect id="chit" x="{L}" y="0" width="{:.1}" height="{H}" fill="transparent"/></svg>"#,
        H - B,
        W - L - R
    );
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_and_positions() {
        assert_eq!(scale(2200.0), (2500.0, 500.0));
        assert_eq!(scale(3000.0), (4000.0, 1000.0));
        assert_eq!(scale(0.0), (500.0, 250.0));
        assert_eq!(minute_at(px(600, 960), 960), 600);
        assert_eq!(minute_at(-5.0, 960), 0);
        let data = Data::default();
        let day = time::parse_date("2026-12-01").unwrap();
        let svg = day_chart(&data, day, time::day_start(day) + 600);
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(svg.contains("burnt proj"));
        assert!(!svg.contains("sleep"), "no sleep bands");
        // Sleep 01:00–09:00: 09 at the left edge, then 12 15 18 21 00, and bedtime 01 is near 00 so has no label.
        let hours: Vec<&str> = svg.split(r#"text-anchor="#).skip(1).filter_map(|s| s.split('>').nth(1)).map(|s| s.trim_end_matches("</text")).filter(|s| s.len() == 2).collect();
        assert_eq!(hours, vec!["09", "12", "15", "18", "21", "00"]);
        assert_eq!(frame(&data, day).1, 960);
    }
}
