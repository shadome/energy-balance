//! The day chart: cumulative kcal burnt (basal + sport) and eaten, from 04:00 to 04:00, as inline SVG.
//! Burnt is solid up to now and dashed where it is projected; eaten is a step curve.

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

/// Points of a curve: (minutes since 04:00, kcal).
type Pts = Vec<(i64, f64)>;

fn px(min: i64) -> f64 {
    L + (W - L - R) * min as f64 / DAY as f64
}

fn py(k: f64, ymax: f64) -> f64 {
    T + (H - T - B) * (1.0 - k / ymax)
}

/// Minutes since 04:00 for a horizontal position in SVG units.
pub fn minute_at(svg_x: f64) -> i64 {
    (((svg_x - L) / (W - L - R)) * DAY as f64).round().clamp(0.0, DAY as f64) as i64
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

fn path(pts: &[(i64, f64)], ymax: f64) -> String {
    let mut d = String::new();
    for (i, (x, k)) in pts.iter().enumerate() {
        let _ = write!(d, "{}{:.1},{:.1}", if i == 0 { "M" } else { "L" }, px(*x), py(*k, ymax));
    }
    d
}

struct Series {
    burnt: Vec<(i64, f64)>,
    eaten: Vec<(i64, f64)>,
    now_x: Option<i64>,
    future: bool,
    ymax: f64,
    step: f64,
}

fn series(data: &Data, day: i64, now: Min) -> Series {
    let ds = time::day_start(day);
    let today_day = time::day_of(now);
    let now_x = (today_day == day).then(|| now - ds);
    let sports = energy::sports_in(data, day);
    let burnt = energy::burnt_series(&data.settings, day, &sports, now_x.map(|x| ds + x));
    let entries: Vec<&FoodEntry> = data.food_entries(day).collect();
    let eaten = energy::eaten_series(day, &entries, now_x.unwrap_or(DAY));
    let top = burnt.last().map(|p| p.1).unwrap_or(0.0).max(eaten.last().map(|p| p.1).unwrap_or(0.0));
    let (ymax, step) = scale(top);
    Series { burnt, eaten, now_x, future: day > today_day, ymax, step }
}

/// The values under a given minute (since 04:00): (burnt, eaten).
pub fn values_at(data: &Data, day: i64, x: i64) -> (f64, f64) {
    let ds = time::day_start(day);
    let sports = energy::sports_in(data, day);
    let burnt = energy::burnt_until(&data.settings, day, &sports, ds + x);
    let eaten = data.food_entries(day).filter(|e| e.at - ds <= x).map(|e| e.n.kcal).sum();
    (burnt, eaten)
}

/// Crosshair geometry for minute `x`: (svg x, burnt y, eaten y).
pub fn cross(data: &Data, day: i64, now: Min, x: i64) -> (f64, f64, f64) {
    let s = series(data, day, now);
    let (b, e) = values_at(data, day, x);
    (px(x), py(b, s.ymax), py(e, s.ymax))
}

pub fn day_chart(data: &Data, day: i64, now: Min) -> String {
    let s = series(data, day, now);
    let st = &data.settings;
    let mut o = String::new();
    let _ = write!(
        o,
        r#"<svg id="chart" viewBox="0 0 {W} {H}" role="img" aria-label="Cumulative kcal burnt and eaten over the day">"#
    );
    // Sleep window(s), shaded.
    let start = (st.sleep_from - time::DAY_START).rem_euclid(DAY);
    let len = (st.sleep_to - st.sleep_from).rem_euclid(DAY);
    let bands = if start + len <= DAY { vec![(start, start + len)] } else { vec![(start, DAY), (0, start + len - DAY)] };
    for (a, b) in bands {
        let _ = write!(
            o,
            r#"<rect class="sleep" x="{:.1}" y="{T}" width="{:.1}" height="{:.1}"/>"#,
            px(a),
            px(b) - px(a),
            H - T - B
        );
    }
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
    for i in 0..=6 {
        let x = i * 240;
        let h = (time::DAY_START + x).rem_euclid(DAY) / 60;
        let anchor = match i {
            0 => "start",
            6 => "end",
            _ => "middle",
        };
        let _ = write!(o, r#"<text class="ax" x="{:.1}" y="{:.1}" text-anchor="{anchor}">{h:02}</text>"#, px(x), H - 4.0);
    }
    if let Some(n) = s.now_x {
        let _ = write!(o, r#"<line class="now" x1="{0:.1}" x2="{0:.1}" y1="{T}" y2="{1:.1}"/>"#, px(n), H - B);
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
        let _ = write!(o, r#"<path class="burnt proj" d="{}"/>"#, path(&todo, s.ymax));
    }
    if done.len() > 1 {
        let _ = write!(o, r#"<path class="burnt" d="{}"/>"#, path(&done, s.ymax));
    }
    let _ = write!(o, r#"<path class="eaten" d="{}"/>"#, path(&s.eaten, s.ymax));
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
        if ex >= DAY - 30 { W - R + 4.0 } else { px(ex) + 4.0 },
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
        assert_eq!(minute_at(px(600)), 600);
        assert_eq!(minute_at(-5.0), 0);
        let data = Data::default();
        let day = time::parse_date("2026-12-01").unwrap();
        let svg = day_chart(&data, day, time::day_start(day) + 600);
        assert!(svg.starts_with("<svg") && svg.ends_with("</svg>"));
        assert!(svg.contains("burnt proj"));
    }
}
