//! Energy burnt and eaten over an app day (04:00 → 04:00).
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

/// Total burnt from the start of `day` until `t` (clamped to the day).
pub fn burnt_until(s: &Settings, day: i64, sports: &[&SportEntry], t: Min) -> f64 {
    let ds = time::day_start(day);
    let t = t.clamp(ds, ds + DAY);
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

/// Sessions that burn energy during `day` (including one that started the evening before).
pub fn sports_in(data: &Data, day: i64) -> Vec<&SportEntry> {
    let ds = time::day_start(day);
    data.sport_log.iter().filter(|e| overlaps(e, ds, ds + DAY)).collect()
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
    let ds = time::day_start(day);
    sum.burnt = burnt_until(s, day, &sports, ds + DAY);
    if time::day_of(now) == day {
        sum.burnt_now = Some(burnt_until(s, day, &sports, now));
    }
    sum
}

/// Cumulative burnt kcal at every point where the curve bends, as (minutes since 04:00, kcal).
/// The curve is straight between these points.
pub fn burnt_series(s: &Settings, day: i64, sports: &[&SportEntry], now: Option<Min>) -> Vec<(i64, f64)> {
    let ds = time::day_start(day);
    let mut xs: Vec<i64> = vec![0, DAY];
    for b in [s.sleep_from, s.sleep_to] {
        xs.push((b - time::DAY_START).rem_euclid(DAY));
    }
    for e in sports {
        xs.push(e.start - ds);
        xs.push(e.end() - ds);
    }
    if let Some(n) = now {
        xs.push(n - ds);
    }
    xs.retain(|x| (0..=DAY).contains(x));
    xs.sort_unstable();
    xs.dedup();
    xs.into_iter().map(|x| (x, burnt_until(s, day, sports, ds + x))).collect()
}

/// Cumulative eaten kcal as a step curve: (minutes since 04:00, kcal) from 0 to `end`.
pub fn eaten_series(day: i64, entries: &[&FoodEntry], end: i64) -> Vec<(i64, f64)> {
    let ds = time::day_start(day);
    let mut pts = vec![(0, 0.0)];
    let mut total = 0.0;
    let mut es: Vec<&&FoodEntry> = entries.iter().collect();
    es.sort_by_key(|e| e.at);
    for e in es {
        let x = (e.at - ds).clamp(0, DAY);
        pts.push((x, total));
        total += e.n.kcal;
        pts.push((x, total));
    }
    let last = pts.last().map(|p| p.0).unwrap_or(0);
    pts.push((end.max(last), total));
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
        let series = burnt_series(&s, day, &[], None);
        assert_eq!(series.iter().map(|p| p.0).collect::<Vec<_>>(), vec![0, 300, 1260, 1440]);
        assert!(approx(series[1].1, 300.0 * z));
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
        };
        assert!(approx(sport_extra(&s, &run), 600.0));
        let sports = [&run];
        let ds = time::day_start(day);
        assert!(approx(burnt_until(&s, day, &sports, ds + DAY), 1440.0 + 600.0));
        assert!(approx(burnt_until(&s, day, &sports, parse_dt("2026-12-01T18:30:00").unwrap()), 870.0 + 300.0));
        let low = SportEntry { kcal: 10.0, ..run.clone() };
        assert!(approx(sport_extra(&s, &low), 0.0));
    }

    #[test]
    fn day_summary_and_eaten_steps() {
        let mut data = Data::default();
        let day = time::parse_date("2026-12-01").unwrap();
        for (at, kcal) in [("2026-12-01T08:00:00", 400.0), ("2026-12-01T13:00:00", 700.0), ("2026-12-02T02:00:00", 100.0)] {
            data.food_log.push(FoodEntry {
                id: at.into(),
                at: parse_dt(at).unwrap(),
                food_id: String::new(),
                food: "x".into(),
                qty: 1.0,
                unit: crate::model::Unit::Pc,
                n: Nutr { kcal, ..Nutr::default() },
            });
        }
        let now = parse_dt("2026-12-01T16:00:00").unwrap();
        let sum = summarize(&data, day, now);
        assert_eq!(sum.entries, 3);
        assert!(approx(sum.eaten.kcal, 1200.0));
        assert!(sum.burnt_now.unwrap() < sum.burnt);
        let entries: Vec<&FoodEntry> = data.food_entries(day).collect();
        let pts = eaten_series(day, &entries, 720);
        assert_eq!(pts.first(), Some(&(0, 0.0)));
        assert_eq!(pts.last(), Some(&(1320, 1200.0)));
        assert!(summarize(&data, day - 1, now).is_empty());
    }
}
