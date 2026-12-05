//! Energy burnt and eaten over an app day.
//!
//! Food belongs to the app day it was eaten on (04:00 → 04:00). Burnt counts from bedtime to bedtime: the
//! night before you wake up belongs to the day, so with sleep 01:00–09:00, 3 Dec burns from 3 Dec 01:00 to
//! 4 Dec 01:00 and its curve has the night's energy at 09:00 and stops at bedtime.
//!
//! Basal: the maintenance figure is spread over the 24 h so that an hour asleep burns `sleep_ratio` times
//! an hour awake, and the day adds up to exactly the maintenance figure.
//! Sport: entries hold the total burnt during the session, basal included; only the part above the basal
//! of that time is added, spread evenly over the session.

use crate::model::{Data, FoodEntry, Nutr, Settings, SportEntry};
use crate::time::{self, Min, DAY};

fn sleep_len(s: &Settings) -> i64 {
    (s.sleep_to - s.sleep_from).rem_euclid(DAY)
}

/// What day `day` burns over: from the bedtime before its wake-up to the next bedtime.
pub fn burn_window(s: &Settings, day: i64) -> (Min, Min) {
    let bed = time::at_on_day(day, s.sleep_to) - sleep_len(s);
    (bed, bed + DAY)
}

/// The awake part of day `day` (wake-up → bedtime): what the day chart shows.
pub fn awake_window(s: &Settings, day: i64) -> (Min, Min) {
    let (bed, end) = burn_window(s, day);
    (bed + sleep_len(s), end)
}

/// (awake, asleep) burn rates in kcal per minute.
pub fn rates(s: &Settings) -> (f64, f64) {
    let sl = sleep_len(s) as f64;
    let awake = s.maintenance / ((DAY as f64 - sl) + s.sleep_ratio * sl);
    (awake, awake * s.sleep_ratio)
}

pub fn asleep(s: &Settings, t: Min) -> bool {
    let m = t.rem_euclid(DAY);
    if s.sleep_from <= s.sleep_to {
        m >= s.sleep_from && m < s.sleep_to
    } else {
        m >= s.sleep_from || m < s.sleep_to
    }
}

/// Basal kcal burnt from `t0` to `t1`.
pub fn basal_between(s: &Settings, t0: Min, t1: Min) -> f64 {
    let (a, z) = rates(s);
    (t0..t1).map(|t| if asleep(s, t) { z } else { a }).sum()
}

/// The kcal a sport session adds on top of basal.
pub fn sport_extra(s: &Settings, e: &SportEntry) -> f64 {
    (e.kcal - basal_between(s, e.start, e.end())).max(0.0)
}

fn overlaps(e: &SportEntry, from: Min, to: Min) -> bool {
    e.start < to && e.end().max(e.start + 1) > from
}

/// Total burnt from the start of `day`'s burn window until `t` (clamped to the window).
pub fn burnt_until(s: &Settings, day: i64, sports: &[&SportEntry], t: Min) -> f64 {
    let (ds, de) = burn_window(s, day);
    let t = t.clamp(ds, de);
    let mut kcal = basal_between(s, ds, t);
    for e in sports {
        let (a, b) = (e.start, e.end());
        let extra = sport_extra(s, e);
        if b <= a {
            if a >= ds && a < t {
                kcal += extra;
            }
            continue;
        }
        let ov = (b.min(t) - a.max(ds)).max(0);
        kcal += extra * ov as f64 / (b - a) as f64;
    }
    kcal
}

/// Sessions that burn energy during `day`'s burn window.
pub fn sports_in(data: &Data, day: i64) -> Vec<&SportEntry> {
    let (ds, de) = burn_window(&data.settings, day);
    data.sport_log.iter().filter(|e| overlaps(e, ds, de)).collect()
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DaySummary {
    pub eaten: Nutr,
    pub entries: usize,
    /// Burnt over the whole day (projected for today and future days).
    pub burnt: f64,
    /// Burnt so far, for today only.
    pub burnt_now: Option<f64>,
    pub sport_min: f64,
    pub sport_kcal: f64,
}

impl DaySummary {
    /// Eaten minus burnt; uses burnt-so-far for today.
    pub fn balance(&self) -> f64 {
        self.eaten.kcal - self.burnt_now.unwrap_or(self.burnt)
    }
    pub fn is_empty(&self) -> bool {
        self.entries == 0 && self.sport_min == 0.0
    }
}

pub fn summarize(data: &Data, day: i64, now: Min) -> DaySummary {
    let s = &data.settings;
    let mut sum = DaySummary::default();
    for e in data.food_entries(day) {
        sum.eaten += e.n;
        sum.entries += 1;
    }
    for e in data.sport_entries(day) {
        sum.sport_min += e.minutes;
        sum.sport_kcal += e.kcal;
    }
    let sports = sports_in(data, day);
    sum.burnt = burnt_until(s, day, &sports, burn_window(s, day).1);
    if time::day_of(now) == day {
        sum.burnt_now = Some(burnt_until(s, day, &sports, now));
    }
    sum
}

/// Cumulative burnt kcal over the awake part of the day at every point where the curve bends, as
/// (minutes since wake-up, kcal); it starts at what the night burnt. The curve is straight between points.
pub fn burnt_series(s: &Settings, day: i64, sports: &[&SportEntry], now: Option<Min>) -> Vec<(i64, f64)> {
    let (ds, de) = awake_window(s, day);
    let len = de - ds;
    let mut xs: Vec<i64> = vec![0, len];
    for e in sports {
        xs.push(e.start - ds);
        xs.push(e.end() - ds);
    }
    if let Some(n) = now {
        xs.push(n - ds);
    }
    xs.retain(|x| (0..=len).contains(x));
    xs.sort_unstable();
    xs.dedup();
    xs.into_iter().map(|x| (x, burnt_until(s, day, sports, ds + x))).collect()
}

/// How long food takes to count in full on the chart: about the time from eating to feeling full.
pub const MEAL_MIN: i64 = 30;

/// When an entry counts on the chart, (start, end): it rises over MEAL_MIN minutes from the time it was
/// eaten, and is complete at bedtime `to` at the latest; food eaten after bedtime counts at bedtime.
fn meal_span(at: Min, to: Min) -> (Min, Min) {
    let a = at.min(to);
    (a, (a + MEAL_MIN).min(to))
}

/// The share of an entry counted at `t`: none before it, then a smooth S (slow, faster, slow), then all of it.
fn meal_share((a, b): (Min, Min), t: Min) -> f64 {
    if t >= b {
        1.0
    } else if t <= a {
        0.0
    } else {
        let u = (t - a) as f64 / (b - a) as f64;
        u * u * (3.0 - 2.0 * u)
    }
}

/// Eaten kcal counted at `t` on the chart of the awake window ending at bedtime `to`.
pub fn eaten_at(entries: &[&FoodEntry], to: Min, t: Min) -> f64 {
    entries.iter().map(|e| e.n.kcal * meal_share(meal_span(e.at, to), t)).sum()
}

/// Cumulative eaten kcal over `len` minutes from `from` (the awake window), as (minutes since `from`, kcal)
/// from 0 to `end`, or further while the last food is still rising. Each entry rises over MEAL_MIN minutes,
/// sampled every 5; food eaten before wake-up has risen (or started to) by then.
pub fn eaten_series(from: Min, len: i64, entries: &[&FoodEntry], end: i64) -> Vec<(i64, f64)> {
    let to = from + len;
    let spans: Vec<(Min, Min)> = entries.iter().map(|e| meal_span(e.at, to)).collect();
    let end = spans.iter().map(|s| s.1 - from).fold(end, i64::max).clamp(0, len);
    let mut xs = vec![0, end];
    for &(a, b) in &spans {
        xs.extend((0..=6).map(|k| a - from + (b - a) * k / 6));
    }
    xs.retain(|x| (0..=end).contains(x));
    xs.sort_unstable();
    xs.dedup();
    let mut pts = Vec::new();
    for x in xs {
        let t = from + x;
        let v = eaten_at(entries, to, t);
        // Food eaten at bedtime or after counts at once: a step there.
        let step: f64 = entries.iter().zip(&spans).filter(|(_, s)| s.0 == t && s.1 == t).map(|(e, _)| e.n.kcal).sum();
        if step > 0.0 {
            pts.push((x, v - step));
        }
        pts.push((x, v));
    }
    pts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::parse_dt;

    fn approx(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn basal_adds_up_to_maintenance() {
        let s = Settings::default();
        let day = time::parse_date("2026-12-01").unwrap();
        let ds = time::day_start(day);
        assert!(approx(basal_between(&s, ds, ds + DAY), 2200.0));
        let (a, z) = rates(&s);
        assert!(approx(16.0 * 60.0 * a + 8.0 * 60.0 * z, 2200.0));
        assert!(approx(z / a, 0.65));
        // 04:00–09:00 asleep, 09:00–01:00 awake, 01:00–04:00 asleep.
        assert!(asleep(&s, ds));
        assert!(!asleep(&s, ds + 300));
        assert!(asleep(&s, ds + 21 * 60));
        // Burnt runs from 1 Dec 01:00 to 2 Dec 01:00; the chart shows 09:00 → 01:00, starting with the night.
        assert_eq!(burn_window(&s, day), (parse_dt("2026-12-01T01:00:00").unwrap(), parse_dt("2026-12-02T01:00:00").unwrap()));
        assert_eq!(awake_window(&s, day).0, parse_dt("2026-12-01T09:00:00").unwrap());
        let series = burnt_series(&s, day, &[], None);
        assert_eq!(series.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 960]);
        assert!(approx(series[0].1, 480.0 * z));
        assert!(approx(series[1].1, 2200.0));
        // A bedtime before midnight: the night starts the evening before.
        let late = Settings { sleep_from: 23 * 60, sleep_to: 7 * 60, ..Settings::default() };
        assert_eq!(burn_window(&late, day).0, parse_dt("2026-11-30T23:00:00").unwrap());
    }

    #[test]
    fn sport_counts_only_above_basal() {
        let s = Settings { maintenance: 1440.0, sleep_ratio: 1.0, ..Settings::default() }; // 1 kcal/min
        let day = time::parse_date("2026-12-01").unwrap();
        let run = SportEntry {
            id: "r".into(),
            start: parse_dt("2026-12-01T18:00:00").unwrap(),
            minutes: 60.0,
            activity_id: String::new(),
            activity: "Run".into(),
            kcal: 660.0,
            intensity: Default::default(),
        };
        assert!(approx(sport_extra(&s, &run), 600.0));
        let sports = [&run];
        let (ds, de) = burn_window(&s, day);
        assert!(approx(burnt_until(&s, day, &sports, de), 1440.0 + 600.0));
        assert!(approx(burnt_until(&s, day, &sports, ds + DAY + 60), 1440.0 + 600.0), "nothing after bedtime");
        // From 01:00 to 18:30 is 17 h 30 at 1 kcal/min, plus half the run.
        assert!(approx(burnt_until(&s, day, &sports, parse_dt("2026-12-01T18:30:00").unwrap()), 1050.0 + 300.0));
        let low = SportEntry { kcal: 10.0, ..run.clone() };
        assert!(approx(sport_extra(&s, &low), 0.0));
    }

    #[test]
    fn day_summary_and_eaten_curve() {
        let mut data = Data::default();
        let day = time::parse_date("2026-12-01").unwrap();
        for (at, kcal) in [("2026-12-01T08:00:00", 400.0), ("2026-12-01T13:00:00", 700.0), ("2026-12-02T02:00:00", 100.0)] {
            data.food_log.push(FoodEntry {
                id: at.into(),
                at: parse_dt(at).unwrap(),
                food_id: String::new(),
                food: "x".into(),
                qty: 1.0,
                unit: "pc".into(),
                n: Nutr { kcal, ..Nutr::default() },
            });
        }
        let now = parse_dt("2026-12-01T16:00:00").unwrap();
        let sum = summarize(&data, day, now);
        assert_eq!(sum.entries, 3);
        assert!(approx(sum.eaten.kcal, 1200.0));
        assert!(sum.burnt_now.unwrap() < sum.burnt);
        let entries: Vec<&FoodEntry> = data.food_entries(day).collect();
        let (from, to) = awake_window(&data.settings, day);
        let pts = eaten_series(from, to - from, &entries, 720);
        // 08:00 is before wake-up (09:00): it has risen by then. 02:00 the next night is after bedtime: a step at the right edge.
        assert_eq!(pts.first(), Some(&(0, 400.0)));
        let n = pts.len();
        assert_eq!(pts[n - 2], (960, 1100.0));
        assert_eq!(pts.last(), Some(&(960, 1200.0)));
        // 13:00 rises until 13:30, along an S: a quarter of the way in, under a quarter counted; halfway, half.
        let at = |hm: &str| eaten_at(&entries, to, parse_dt(&format!("2026-12-01T{hm}:00")).unwrap());
        assert!(approx(at("13:00"), 400.0) && approx(at("13:15"), 750.0) && approx(at("13:30"), 1100.0));
        assert!(at("13:07") < 400.0 + 700.0 * 0.25);
        assert!(pts.contains(&(4 * 60 + 15, 750.0)), "sampled every 5 minutes");
        assert!(pts.windows(2).all(|w| w[0].0 <= w[1].0 && w[0].1 <= w[1].1), "never goes down");
        // Today at 13:10: the curve goes on to 13:30, where the meal is all counted.
        let pts = eaten_series(from, to - from, &entries[..2], 250);
        assert_eq!(pts.last(), Some(&(270, 1100.0)));
        // Ten minutes before bedtime: complete at bedtime.
        assert!(approx(eaten_at(&entries, to, to), 1200.0));
        assert!(summarize(&data, day - 1, now).is_empty());
    }
}
