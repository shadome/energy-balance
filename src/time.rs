//! Wall-clock time with no time zone. A moment is a count of minutes since 1970-01-01 00:00.
//! A "day" of the app runs from 04:00 to 04:00 the next morning and is named by the date it starts on.

pub type Min = i64;
pub const DAY: i64 = 1440;
/// The app's day starts at 04:00.
pub const DAY_START: i64 = 240;

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const MONTHS_LONG: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Days since 1970-01-01 for a calendar date (proleptic Gregorian).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// Calendar date for a count of days since 1970-01-01.
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

/// 0 = Monday … 6 = Sunday.
pub fn weekday(day: i64) -> usize {
    (day + 3).rem_euclid(7) as usize
}

pub fn days_in_month(y: i64, m: u32) -> u32 {
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    (days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1)) as u32
}

fn num(s: &str) -> Option<i64> {
    if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Parses `yyyy-MM-dd`.
pub fn parse_date(s: &str) -> Option<i64> {
    let mut it = s.trim().splitn(3, '-');
    let y = num(it.next()?)?;
    let m = num(it.next()?)? as u32;
    let d = num(it.next()?)? as u32;
    if !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Parses `HH:mm` or `HH:mm:ss` into minutes after midnight.
pub fn parse_hm(s: &str) -> Option<i64> {
    let mut it = s.trim().split(':');
    let h = num(it.next()?)?;
    let m = num(it.next()?)?;
    if let Some(sec) = it.next() {
        num(sec)?;
    }
    if h > 23 || m > 59 {
        return None;
    }
    Some(h * 60 + m)
}

/// Parses `yyyy-MM-ddTHH:mm:ss` (also accepts a space instead of `T`, and missing seconds).
pub fn parse_dt(s: &str) -> Option<Min> {
    let s = s.trim();
    let (d, t) = s.split_once('T').or_else(|| s.split_once(' '))?;
    Some(parse_date(d)? * DAY + parse_hm(t)?)
}

pub fn fmt_date(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn fmt_hm(t: Min) -> String {
    let m = t.rem_euclid(DAY);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// The strict sheet format `yyyy-MM-ddTHH:mm:ss`.
pub fn fmt_dt(t: Min) -> String {
    format!("{}T{}:00", fmt_date(t.div_euclid(DAY)), fmt_hm(t))
}

/// Times are picked in steps of a quarter of an hour.
pub const STEP: Min = 15;

/// The quarter hour at or before `t`.
pub fn floor_step(t: Min) -> Min {
    t - t.rem_euclid(STEP)
}

/// The clock time one step later (`dir` 1) or earlier (-1), on the quarter-hour grid, and how many days
/// that crossed (+1 past midnight, -1 before it). An off-grid time first snaps to the grid: 08:10 → 08:15 or 08:00.
pub fn step_hm(hm: Min, dir: i64) -> (Min, i64) {
    let t = if dir > 0 { floor_step(hm) + STEP } else { floor_step(hm - 1) };
    (t.rem_euclid(DAY), t.div_euclid(DAY))
}

/// The app day a moment belongs to.
pub fn day_of(t: Min) -> i64 {
    (t - DAY_START).div_euclid(DAY)
}

/// The first minute of an app day (04:00 on its date).
pub fn day_start(day: i64) -> Min {
    day * DAY + DAY_START
}

/// The moment on app day `day` whose clock reads `hm` (a time before 04:00 is the next morning).
pub fn at_on_day(day: i64, hm: i64) -> Min {
    day * DAY + hm + if hm < DAY_START { DAY } else { 0 }
}

/// The same clock time as `now`, moved onto app day `day`.
pub fn same_time_on(day: i64, now: Min) -> Min {
    day_start(day) + (now - DAY_START).rem_euclid(DAY)
}

/// "Tue 1 Dec"
pub fn day_label(day: i64) -> String {
    let (_, m, d) = civil_from_days(day);
    format!("{} {} {}", WEEKDAYS[weekday(day)], d, MONTHS[m as usize - 1])
}

/// "December 2026"
pub fn month_label(y: i64, m: u32) -> String {
    format!("{} {}", MONTHS_LONG[m as usize - 1], y)
}

pub fn weekday_short(i: usize) -> &'static str {
    WEEKDAYS[i]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quarter_hours() {
        assert_eq!(floor_step(14 * 60 + 38), 14 * 60 + 30);
        assert_eq!(floor_step(14 * 60 + 30), 14 * 60 + 30);
        assert_eq!(step_hm(14 * 60 + 30, 1), (14 * 60 + 45, 0));
        assert_eq!(step_hm(14 * 60 + 30, -1), (14 * 60 + 15, 0));
        assert_eq!(step_hm(8 * 60 + 10, 1), (8 * 60 + 15, 0));
        assert_eq!(step_hm(8 * 60 + 10, -1), (8 * 60, 0));
        assert_eq!(step_hm(23 * 60 + 45, 1), (0, 1));
        assert_eq!(step_hm(0, -1), (23 * 60 + 45, -1));
    }

    #[test]
    fn civil_roundtrip() {
        for z in -800_000..800_000i64 {
            if z % 997 != 0 {
                continue;
            }
            let (y, m, d) = civil_from_days(z);
            assert_eq!(days_from_civil(y, m, d), z);
        }
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(weekday(days_from_civil(2026, 12, 1)), 1); // Tuesday
    }

    #[test]
    fn parse_and_format() {
        let t = parse_dt("2026-12-01T13:05:00").unwrap();
        assert_eq!(fmt_dt(t), "2026-12-01T13:05:00");
        assert_eq!(parse_dt("2026-12-01 13:05"), Some(t));
        assert_eq!(parse_dt("2026-02-30T10:00:00"), None);
        assert_eq!(parse_dt("2026-12-01T24:00:00"), None);
        assert_eq!(parse_dt("garbage"), None);
        assert_eq!(parse_hm("7:30"), Some(450));
        assert_eq!(days_in_month(2024, 2), 29);
        assert_eq!(days_in_month(2026, 12), 31);
    }

    #[test]
    fn day_boundary_at_four() {
        let d = parse_date("2026-12-01").unwrap();
        assert_eq!(day_of(parse_dt("2026-12-01T04:00:00").unwrap()), d);
        assert_eq!(day_of(parse_dt("2026-12-02T03:59:00").unwrap()), d);
        assert_eq!(day_of(parse_dt("2026-12-01T03:59:00").unwrap()), d - 1);
        assert_eq!(at_on_day(d, 120), parse_dt("2026-12-02T02:00:00").unwrap());
        assert_eq!(at_on_day(d, 600), parse_dt("2026-12-01T10:00:00").unwrap());
        let now = parse_dt("2026-12-05T02:30:00").unwrap(); // belongs to Dec 4
        assert_eq!(fmt_dt(same_time_on(d, now)), "2026-12-02T02:30:00");
        assert_eq!(day_label(d), "Tue 1 Dec");
    }
}
