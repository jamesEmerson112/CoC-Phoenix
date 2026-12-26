//! Pure rules for the campaign's game clock: days and times, and the times and spans that a story
//! file writes.
//!
//! APIs:
//! - `GameTime`, `game_time`, `world_seconds`: the clock's seconds as a day and a time, and back
//! - `parse_time`, `parse_when`: a time such as `18:00`, with or without a day
//! - `parse_span`: a length of time such as `1 h 30 min`
//! - `time_text`, `span_text`: a time and a length of time in words for the screens
//! - `MINUTE_SECONDS`, `DAY_SECONDS`, `LAST_DAY`: the clock's units and its last day

/// Description: The seconds in a minute of game time.
pub const MINUTE_SECONDS: i64 = 60;

/// Description: The seconds in a day of game time.
pub const DAY_SECONDS: i64 = 86_400;

/// Description: The last day the clock can be set to.
pub const LAST_DAY: i64 = 9_999;

/// Description: The longest time cost a story can give an action, in minutes. It is one week.
const LONGEST_SPAN: u32 = 10_080;

/// Description: A moment on the game clock.
/// Fields:
/// - `day`: the day number, counted from 1.
/// - `minute`: the minutes since midnight, from 0 to 1439.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameTime {
    pub day: i64,
    pub minute: i64,
}

/// Description: Splits the clock's seconds into a day and a time.
/// Inputs:
/// - `seconds`: the seconds since midnight at the start of day 1.
/// Outputs: the day and the minute of the day.
pub fn game_time(seconds: i64) -> GameTime {
    GameTime {
        day: seconds.div_euclid(DAY_SECONDS) + 1,
        minute: seconds.rem_euclid(DAY_SECONDS) / MINUTE_SECONDS,
    }
}

/// Description: Gives the clock's seconds at a day and a time.
/// Inputs:
/// - `day`: the day number, counted from 1.
/// - `minute`: the minutes since midnight.
/// Outputs: the seconds since midnight at the start of day 1.
pub fn world_seconds(day: i64, minute: i64) -> i64 {
    (day - 1) * DAY_SECONDS + minute * MINUTE_SECONDS
}

/// Description: Reads the bold text of a timed event line.
/// Inputs:
/// - `text`: a time such as `18:00`, or a day and a time such as `day 2, 18:00`.
/// Outputs: the day and the minutes since midnight, or `None` for any other text. The day is 1
/// when the text names none.
pub fn parse_when(text: &str) -> Option<(u32, u32)> {
    let text = text.trim().to_lowercase();
    let Some(rest) = text.strip_prefix("day ") else {
        return parse_time(&text).map(|minute| (1, minute));
    };
    let (day, time) = rest.trim_start().split_once([' ', ','])?;
    let day = whole_number(day).filter(|d| (1..=LAST_DAY).contains(&i64::from(*d)))?;
    let minute = parse_time(time.trim_start_matches([' ', ',']))?;
    Some((day, minute))
}

/// Description: Reads a time of day on the 24-hour clock.
/// Inputs:
/// - `text`: one or two digits, a colon and two digits.
/// Outputs: the minutes since midnight, or `None` when the text is not a time.
pub fn parse_time(text: &str) -> Option<u32> {
    let (hour, minute) = text.trim().split_once(':')?;
    if hour.len() > 2 || minute.len() != 2 {
        return None;
    }
    let (hour, minute) = (whole_number(hour)?, whole_number(minute)?);
    (hour < 24 && minute < 60).then_some(hour * 60 + minute)
}

/// Description: Reads a length of time in hours and minutes.
/// Inputs:
/// - `text`: a number and a unit, or several such pairs, such as `30 min` or `1 h 30 min`.
/// Outputs: the length in minutes, or `None` when the text is anything else.
/// Constraints: the length must be from one minute to one week.
pub fn parse_span(text: &str) -> Option<u32> {
    let mut rest = text.trim();
    let mut total: u32 = 0;
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit())?;
        let number = whole_number(&rest[..digits])?;
        let after = rest[digits..].trim_start();
        let unit_end = after.find(|c: char| !c.is_ascii_alphabetic()).unwrap_or(after.len());
        let minutes = match after[..unit_end].to_lowercase().as_str() {
            "m" | "min" | "mins" | "minute" | "minutes" => 1,
            "h" | "hr" | "hrs" | "hour" | "hours" => 60,
            _ => return None,
        };
        total = total.checked_add(number.checked_mul(minutes)?)?;
        rest = after[unit_end..].trim_start();
    }
    (1..=LONGEST_SPAN).contains(&total).then_some(total)
}

/// Description: Writes a time of day on the 24-hour clock.
/// Inputs:
/// - `minute`: the minutes since midnight.
/// Outputs: text such as `17:45`.
pub fn time_text(minute: i64) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

/// Description: Writes a length of time in words.
/// Inputs:
/// - `minutes`: the length in minutes.
/// Outputs: text such as `1 hour 30 minutes`.
pub fn span_text(minutes: i64) -> String {
    let part = |count: i64, unit: &str| format!("{count} {unit}{}", if count == 1 { "" } else { "s" });
    match (minutes / 60, minutes % 60) {
        (0, m) => part(m, "minute"),
        (h, 0) => part(h, "hour"),
        (h, m) => format!("{} {}", part(h, "hour"), part(m, "minute")),
    }
}

/// Description: Reads a whole number made of digits only.
/// Inputs:
/// - `text`: the text to read.
/// Outputs: the number, or `None` for an empty text, a sign, or a number too large.
fn whole_number(text: &str) -> Option<u32> {
    if text.is_empty() || !text.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seconds_and_day_with_time_are_the_same_moment() {
        assert_eq!(game_time(0), GameTime { day: 1, minute: 0 });
        assert_eq!(game_time(DAY_SECONDS - 1), GameTime { day: 1, minute: 1439 });
        assert_eq!(world_seconds(2, 65), DAY_SECONDS + 3900);
        assert_eq!(game_time(world_seconds(3, 1065)), GameTime { day: 3, minute: 1065 });
    }

    #[test]
    fn times_are_read_on_the_24_hour_clock() {
        assert_eq!(parse_time("18:00"), Some(1080));
        assert_eq!(parse_time("6:05"), Some(365));
        for wrong in ["24:00", "18:60", "18", "18:5", "6pm", "-1:00", "", "018:00"] {
            assert_eq!(parse_time(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_timed_event_may_name_a_day() {
        assert_eq!(parse_when("18:00"), Some((1, 1080)));
        assert_eq!(parse_when("Day 2, 06:30"), Some((2, 390)));
        assert_eq!(parse_when("day 12 06:30"), Some((12, 390)));
        for wrong in ["day 0, 18:00", "day 2", "day two, 18:00", "dusk", "the gate"] {
            assert_eq!(parse_when(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn spans_are_read_in_hours_and_minutes() {
        assert_eq!(parse_span("30 min"), Some(30));
        assert_eq!(parse_span("1 h 30 min"), Some(90));
        assert_eq!(parse_span("2 hours"), Some(120));
        assert_eq!(parse_span("45min"), Some(45));
        for wrong in ["", "30", "min", "0 min", "hard", "30 min of quiet", "2 days", "99999999999 h"] {
            assert_eq!(parse_span(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn times_and_spans_are_written_in_words() {
        assert_eq!(time_text(1065), "17:45");
        assert_eq!(time_text(5), "00:05");
        assert_eq!(span_text(1), "1 minute");
        assert_eq!(span_text(60), "1 hour");
        assert_eq!(span_text(150), "2 hours 30 minutes");
    }
}
