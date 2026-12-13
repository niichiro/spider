//! Clock and calendar text, the way Slack shows times.

use jiff::{Timestamp, TimestampDifference, Unit, ZonedDateTime, tz::Offset};

/// How many minutes make an hour, and a day, to tell how long ago.
const MINUTES_PER_HOUR: i64 = 60;
const MINUTES_PER_DAY: i64 = 24 * MINUTES_PER_HOUR;

/// "10:24 AM".
pub fn clock(ts: Timestamp, utc_offset_hours: i32) -> String {
    local(ts, utc_offset_hours)
        .strftime("%-I:%M %p")
        .to_string()
}

/// "Today", "Yesterday", "March 8" or "March 8, 2025".
pub fn day_label(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    let day = local(ts, utc_offset_hours).date();
    let today = local(now, utc_offset_hours).date();
    if day == today {
        return "Today".into();
    }
    // A day before the first there is not: it is read as no yesterday.
    if day == today.yesterday().unwrap_or(today) {
        return "Yesterday".into();
    }
    if day.year() == today.year() {
        day.strftime("%B %-d").to_string()
    } else {
        day.strftime("%B %-d, %Y").to_string()
    }
}

/// "just now", "5 minutes ago", "3 hours ago" or "Yesterday at 6:12 PM".
pub fn ago(ts: Timestamp, utc_offset_hours: i32, now: Timestamp) -> String {
    let minutes = minutes_until(ts, now);
    match minutes {
        0 => "just now".into(),
        1 => "a minute ago".into(),
        2..MINUTES_PER_HOUR => format!("{minutes} minutes ago"),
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

/// Whole minutes from `ts` up to `now`, cut short; a `ts` from the future,
/// as by a clock that is ahead, is as good as now.
fn minutes_until(ts: Timestamp, now: Timestamp) -> i64 {
    ts.until(TimestampDifference::new(now).smallest(Unit::Minute))
        .unwrap_or_default()
        .get_minutes()
        .max(0)
}

/// The moment read where the member is: `utc_offset_hours` ahead of UTC. An
/// offset no place has is read as UTC.
fn local(ts: Timestamp, utc_offset_hours: i32) -> ZonedDateTime {
    let offset = i8::try_from(utc_offset_hours)
        .ok()
        .and_then(|hours| Offset::from_hours(hours).ok())
        .unwrap_or(Offset::UTC);
    ts.to_zoned_datetime(offset.to_time_zone())
}

#[cfg(test)]
mod tests {
    use jiff::ToSpan;

    use super::*;

    /// 2026-12-06 10:24:00 UTC.
    const NOW: Timestamp = Timestamp::constant(1_796_552_640, 0);

    fn minutes_ago(minutes: i64) -> Timestamp {
        NOW - minutes.minutes()
    }

    fn later(minutes: i64) -> Timestamp {
        NOW + minutes.minutes()
    }

    #[test]
    fn times_read_like_slack() {
        assert_eq!(clock(NOW, 0), "10:24 AM");
        assert_eq!(clock(NOW, 3), "1:24 PM");
        // Ten days and 10h24m earlier lands on midnight.
        assert_eq!(clock(minutes_ago(15_024), 0), "12:00 AM");
        assert_eq!(clock(minutes_ago(15_024 - 12 * 60), 0), "12:00 PM");

        assert_eq!(day_label(NOW, 0, NOW), "Today");
        assert_eq!(day_label(minutes_ago(26 * 60), 0, NOW), "Yesterday");
        assert_eq!(day_label(minutes_ago(3 * 24 * 60), 0, NOW), "December 3");
        assert_eq!(day_label(NOW, 0, later(400 * 24 * 60)), "December 6, 2026");

        assert_eq!(ago(NOW, 0, NOW), "just now");
        assert_eq!(ago(NOW, 0, later(1)), "a minute ago");
        assert_eq!(ago(NOW, 0, later(5)), "5 minutes ago");
        assert_eq!(ago(NOW, 0, later(61)), "an hour ago");
        assert_eq!(ago(NOW, 0, later(180)), "3 hours ago");
        assert_eq!(ago(NOW, 0, later(2 * 24 * 60)), "December 6 at 10:24 AM");
    }

    #[test]
    fn a_day_is_the_members_own() {
        // 23:30 UTC of the day before is already today in Kazan, three hours ahead.
        let late = minutes_ago(10 * 60 + 54);
        assert_eq!(clock(late, 3), "2:30 AM");
        assert_eq!(day_label(late, 0, NOW), "Yesterday");
        assert_eq!(day_label(late, 3, NOW), "Today");
        // Midnight UTC is still yesterday in New York, five hours behind.
        let midnight = later(13 * 60 + 36);
        assert_eq!(day_label(midnight, 0, NOW), "December 7");
        assert_eq!(day_label(midnight, -5, NOW), "Today");
    }

    #[test]
    fn what_is_under_a_minute_ago_is_just_now_and_a_future_message_too() {
        assert_eq!(ago(NOW - 59.seconds(), 0, NOW), "just now");
        assert_eq!(ago(NOW - 90.seconds(), 0, NOW), "a minute ago");
        // By a clock that is ahead.
        assert_eq!(ago(later(30), 0, NOW), "just now");
    }

    #[test]
    fn dates_need_no_padding_and_know_the_calendar() {
        // March 8 is a single digit, and 2000 had a February 29.
        let march: Timestamp = "2026-03-08T00:00:00Z".parse().expect("a moment");
        assert_eq!(
            local(march, 0).strftime("%B %-d, %Y").to_string(),
            "March 8, 2026"
        );
        let leap: Timestamp = "2000-02-29T00:00:00Z".parse().expect("a moment");
        assert_eq!(
            local(leap, 0).strftime("%B %-d, %Y").to_string(),
            "February 29, 2000"
        );
        assert_eq!(
            day_label(leap, 0, later(400 * 24 * 60)),
            "February 29, 2000"
        );
    }

    #[test]
    fn an_offset_no_place_has_is_read_as_utc() {
        assert_eq!(clock(NOW, 40), clock(NOW, 0));
        assert_eq!(clock(NOW, -40), clock(NOW, 0));
        assert_eq!(clock(NOW, i32::MAX), "10:24 AM");
    }

    #[test]
    fn the_edges_of_the_calendar_do_not_panic() {
        // The first moment there is, and the last: a day short of the year
        // 10000, as one somewhere ahead of UTC would already be in it.
        assert_eq!(day_label(Timestamp::MIN, 0, Timestamp::MIN), "Today");
        assert_eq!(
            local(Timestamp::MAX, 0).strftime("%B %-d, %Y").to_string(),
            "December 30, 9999"
        );
        assert_eq!(
            day_label(Timestamp::MAX, 0, Timestamp::MIN),
            "December 30, 9999"
        );
    }
}
