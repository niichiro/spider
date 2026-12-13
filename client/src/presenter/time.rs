//! Clock and calendar text, the way Slack shows times.

use crate::model::Timestamp;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

const SECONDS_PER_MINUTE: i64 = 60;
const SECONDS_PER_HOUR: i64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: i64 = 24 * SECONDS_PER_HOUR;

const MINUTES_PER_HOUR: u64 = 60;
const MINUTES_PER_DAY: u64 = 24 * MINUTES_PER_HOUR;

/// "10:24 AM".
pub fn clock(ts: Timestamp, utc_offset_hours: i32) -> String {
    let secs = local_secs(ts, utc_offset_hours).rem_euclid(SECONDS_PER_DAY);
    let (hour, minute) = (
        secs / SECONDS_PER_HOUR,
        (secs % SECONDS_PER_HOUR) / SECONDS_PER_MINUTE,
    );
    let part = if hour < 12 { "AM" } else { "PM" };
    let hour = match hour % 12 {
        0 => 12,
        hour => hour,
    };
    format!("{hour}:{minute:02} {part}")
}

/// "Today", "Yesterday", "March 8" or "March 8, 2025".
pub fn day_label(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    let day = |ts| local_secs(ts, utc_offset_hours).div_euclid(SECONDS_PER_DAY);
    if day(ts) == day(now) {
        return "Today".into();
    }
    if day(ts) == day(now.minutes_ago(MINUTES_PER_DAY)) {
        return "Yesterday".into();
    }
    let (year, month, date) = civil_from_days(day(ts));
    let month = MONTHS[(month - 1) as usize];
    if year == civil_from_days(day(now)).0 {
        format!("{month} {date}")
    } else {
        format!("{month} {date}, {year}")
    }
}

/// "just now", "5 minutes ago", "3 hours ago" or "Yesterday at 6:12 PM".
pub fn ago(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    match ts.minutes_until(now) {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        minutes @ 2..MINUTES_PER_HOUR => format!("{minutes} minutes ago"),
        minutes if minutes < 2 * MINUTES_PER_HOUR => "an hour ago".into(),
        minutes if minutes < MINUTES_PER_DAY => {
            format!("{} hours ago", minutes / MINUTES_PER_HOUR)
        }
        _ => format!(
            "{} at {}",
            day_label(ts, utc_offset_hours, now),
            clock(ts, utc_offset_hours)
        ),
    }
}

fn local_secs(ts: Timestamp, utc_offset_hours: i32) -> i64 {
    ts.as_secs() as i64 + i64::from(utc_offset_hours) * SECONDS_PER_HOUR
}

/// (year, month 1-12, day 1-31) from days since 1970-01-01, by the algorithm
/// Howard Hinnant published at http://howardhinnant.github.io/date_algorithms.html.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::from_millis(1_796_552_640_000);

    fn later(minutes: u64) -> Timestamp {
        Timestamp::from_millis(NOW.as_millis() + (minutes * 60_000))
    }

    #[test]
    fn times_read_like_slack() {
        assert_eq!(clock(NOW, 0), "10:24 AM");
        assert_eq!(clock(NOW, 3), "1:24 PM");
        // Ten days and 10h24m earlier lands on midnight.
        assert_eq!(clock(NOW.minutes_ago(15_024), 0), "12:00 AM");

        assert_eq!(day_label(NOW, 0, NOW), "Today");
        assert_eq!(day_label(NOW.minutes_ago(26 * 60), 0, NOW), "Yesterday");
        assert_eq!(
            day_label(NOW.minutes_ago(3 * 24 * 60), 0, NOW),
            "December 3"
        );
        assert_eq!(day_label(NOW, 0, later(400 * 24 * 60)), "December 6, 2026");

        assert_eq!(ago(NOW, 0, NOW), "just now");
        assert_eq!(ago(NOW, 0, later(1)), "a minute ago");
        assert_eq!(ago(NOW, 0, later(5)), "5 minutes ago");
        assert_eq!(ago(NOW, 0, later(61)), "an hour ago");
        assert_eq!(ago(NOW, 0, later(180)), "3 hours ago");
        assert_eq!(ago(NOW, 0, later(2 * 24 * 60)), "December 6 at 10:24 AM");
    }

    #[test]
    fn calendar_dates_convert_both_ways() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(20_793), (2026, 12, 6));
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
    }
}
