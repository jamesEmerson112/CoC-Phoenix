//! Pure rules for the campaign's game clock, and for the action timeline of an encounter, in which
//! each actor acts as often as its speed allows.
//!
//! APIs:
//! - `GameTime`, `game_time`, `world_seconds`: the clock's seconds as a day and a time, and back
//! - `parse_time`, `parse_when`: a time such as `18:00`, with or without a day
//! - `parse_span`: a length of time such as `1 h 30 min`
//! - `time_text`, `span_text`: a time and a length of time in words for the screens
//! - `EncounterClock`, `Reading`: a clock that may be running, and what it shows at a moment
//! - `Actor`: one actor of an encounter, with the time of its next action
//! - `interval_ms`, `rescaled_next`, `delayed_next`: when an actor acts next
//! - `sort_actors`, `first_due`: whose action comes first, and when
//! - `whole_minutes`, `seconds_text`: an encounter's time for the game clock and for the feed
//! - `MINUTE_SECONDS`, `DAY_SECONDS`, `LAST_DAY`: the clock's units and its last day

use chrono::{DateTime, Utc};
use uuid::Uuid;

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

/// Description: An encounter's clock as the database stores it.
/// Fields:
/// - `base_ms`: what the clock showed when it was last stored, in milliseconds.
/// - `running_since`: when it began to run from there, or `None` while it stands still.
/// - `rate`: how many encounter seconds pass in one real second.
/// - `pause_on_due`: whether the clock stops by itself when an action comes due.
#[derive(Debug, Clone, PartialEq)]
pub struct EncounterClock {
    pub base_ms: i64,
    pub running_since: Option<DateTime<Utc>>,
    pub rate: f64,
    pub pause_on_due: bool,
}

/// Description: What an encounter's clock shows at one moment.
/// Fields:
/// - `now_ms`: the time since the encounter began, in milliseconds.
/// - `running`: false when the clock stands still, also when it stopped at a due action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reading {
    pub now_ms: i64,
    pub running: bool,
}

/// Description: One actor of an encounter.
/// Fields:
/// - `id`: the actor's id.
/// - `investigator_id`: the investigator it stands for, or `None` for an actor the Keeper typed.
/// - `name`: the name the Keeper sees.
/// - `speed`: how fast it acts. Twice the speed acts twice as often.
/// - `next_ms`: when its next action comes due on the encounter's clock, in milliseconds.
/// - `actions`: how many actions it has taken.
/// - `hidden`: whether the phones must not learn who it is.
#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    pub id: Uuid,
    pub investigator_id: Option<Uuid>,
    pub name: String,
    pub speed: i32,
    pub next_ms: i64,
    pub actions: i32,
    pub hidden: bool,
}

impl EncounterClock {
    /// Description: Works out what the clock shows from when it began to run and at what rate.
    /// Inputs:
    /// - `first_due`: when the soonest action comes due, or `None` with no actors.
    /// - `now`: the real time.
    /// Outputs: the reading.
    /// Constraints: with `pause_on_due` the clock never passes `first_due`. A change to an actor
    /// must therefore store the reading first, or the clock would leap over the time it stood
    /// still.
    pub fn read(&self, first_due: Option<i64>, now: DateTime<Utc>) -> Reading {
        let Some(since) = self.running_since else {
            return Reading { now_ms: self.base_ms, running: false };
        };
        let real_ms = (now - since).num_milliseconds().max(0);
        let now_ms = self.base_ms + (real_ms as f64 * self.rate) as i64;
        match first_due.map(|due| due.max(self.base_ms)) {
            Some(stop) if self.pause_on_due && now_ms >= stop => Reading { now_ms: stop, running: false },
            _ => Reading { now_ms, running: true },
        }
    }
}

/// Description: Gives the time between two actions of an actor.
/// Inputs:
/// - `k`: the campaign's action constant.
/// - `speed`: the actor's speed.
/// Outputs: `k / speed` seconds, in whole milliseconds and never less than one.
/// Constraints: a speed below 1 counts as 1.
pub fn interval_ms(k: i32, speed: i32) -> i64 {
    let seconds = f64::from(k) / f64::from(speed.max(1));
    ((seconds * 1000.0).round() as i64).max(1)
}

/// Description: Moves an actor's next action when its speed changes. The part of the wait that is
/// left shrinks or grows with the speed.
/// Inputs:
/// - `next_ms`: when the action was coming due.
/// - `now_ms`: what the clock shows.
/// - `old_speed`, `new_speed`: the speed before and after.
/// Outputs: the new time of the action. An action that is already due stays where it is.
pub fn rescaled_next(next_ms: i64, now_ms: i64, old_speed: i32, new_speed: i32) -> i64 {
    let left = next_ms - now_ms;
    if left <= 0 {
        return next_ms;
    }
    let scaled = left as f64 * f64::from(old_speed) / f64::from(new_speed.max(1));
    now_ms + (scaled.round() as i64).max(1)
}

/// Description: Pushes an actor's next action back.
/// Inputs:
/// - `next_ms`: when the action was coming due.
/// - `now_ms`: what the clock shows.
/// - `delay_ms`: how far to push it.
/// Outputs: the new time of the action. A delay of an action that is already due counts from now.
pub fn delayed_next(next_ms: i64, now_ms: i64, delay_ms: i64) -> i64 {
    next_ms.max(now_ms) + delay_ms
}

/// Description: Puts actors in the order they act: the soonest action first, then the higher
/// speed, then the name.
/// Inputs:
/// - `actors`: the actors to sort in place.
/// Outputs: none.
pub fn sort_actors(actors: &mut [Actor]) {
    actors.sort_by(|a, b| {
        a.next_ms
            .cmp(&b.next_ms)
            .then(b.speed.cmp(&a.speed))
            .then_with(|| a.name.cmp(&b.name))
    });
}

/// Description: Finds when the soonest action comes due.
/// Inputs:
/// - `actors`: the actors, in any order.
/// Outputs: the time in milliseconds, or `None` with no actors.
pub fn first_due(actors: &[Actor]) -> Option<i64> {
    actors.iter().map(|actor| actor.next_ms).min()
}

/// Description: Gives the part of an encounter's time that the game clock takes over.
/// Inputs:
/// - `now_ms`: what the encounter's clock shows.
/// Outputs: the whole minutes, rounded down.
pub fn whole_minutes(now_ms: i64) -> i64 {
    now_ms / 60_000
}

/// Description: Writes an encounter's time to a tenth of a second.
/// Inputs:
/// - `ms`: the time in milliseconds.
/// Outputs: text such as `12.3`.
pub fn seconds_text(ms: i64) -> String {
    let tenths = (ms + 50) / 100;
    format!("{}.{}", tenths / 10, tenths % 10)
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
    use chrono::TimeZone;

    /// Description: Gives a real time for a test.
    /// Inputs:
    /// - `ms`: the milliseconds after the test's start.
    /// Outputs: the time.
    fn real(ms: i64) -> DateTime<Utc> {
        Utc.timestamp_millis_opt(1_000_000_000_000 + ms).unwrap()
    }

    /// Description: Makes an actor that waits for its first action.
    /// Inputs:
    /// - `name`: the actor's name.
    /// - `speed`: the actor's speed.
    /// Outputs: the actor, due one interval after zero with the default constant.
    fn actor(name: &str, speed: i32) -> Actor {
        Actor {
            id: Uuid::new_v4(),
            investigator_id: None,
            name: name.to_string(),
            speed,
            next_ms: interval_ms(500, speed),
            actions: 0,
            hidden: false,
        }
    }

    #[test]
    fn a_clock_that_stands_still_shows_what_was_stored() {
        let clock = EncounterClock { base_ms: 4200, running_since: None, rate: 3.0, pause_on_due: true };
        assert_eq!(clock.read(Some(100), real(9999)), Reading { now_ms: 4200, running: false });
    }

    #[test]
    fn a_running_clock_counts_at_its_rate() {
        let clock = EncounterClock { base_ms: 1000, running_since: Some(real(0)), rate: 2.0, pause_on_due: true };
        assert_eq!(clock.read(Some(60_000), real(1500)), Reading { now_ms: 4000, running: true });
        assert_eq!(clock.read(None, real(1500)), Reading { now_ms: 4000, running: true });
        assert_eq!(clock.read(None, real(-500)), Reading { now_ms: 1000, running: true });
    }

    #[test]
    fn the_clock_stops_at_a_due_action_and_does_not_leap_after_it() {
        let mut clock = EncounterClock { base_ms: 0, running_since: Some(real(0)), rate: 1.0, pause_on_due: true };
        let stopped = clock.read(Some(3000), real(10_000));
        assert_eq!(stopped, Reading { now_ms: 3000, running: false });

        clock.base_ms = stopped.now_ms;
        clock.running_since = None;
        assert_eq!(clock.read(Some(6000), real(12_000)).now_ms, 3000);
        clock.running_since = Some(real(12_000));
        assert_eq!(clock.read(Some(6000), real(13_000)), Reading { now_ms: 4000, running: true });
    }

    #[test]
    fn without_the_switch_the_clock_runs_past_a_due_action() {
        let clock = EncounterClock { base_ms: 0, running_since: Some(real(0)), rate: 1.0, pause_on_due: false };
        assert_eq!(clock.read(Some(3000), real(10_000)), Reading { now_ms: 10_000, running: true });
    }

    #[test]
    fn a_switch_turned_on_late_stops_the_clock_where_it_is() {
        let clock = EncounterClock { base_ms: 5000, running_since: Some(real(0)), rate: 1.0, pause_on_due: true };
        assert_eq!(clock.read(Some(3000), real(2000)), Reading { now_ms: 5000, running: false });
    }

    #[test]
    fn three_times_the_speed_acts_three_times_as_often() {
        assert_eq!(interval_ms(500, 50), 10_000);
        assert_eq!(interval_ms(500, 150), 3333);
        assert_eq!(interval_ms(500, 0), 500_000);

        let mut actors = vec![actor("Slow", 50), actor("Fast", 150)];
        let mut order = Vec::new();
        while order.len() < 8 {
            sort_actors(&mut actors);
            let now = actors[0].next_ms;
            order.push(actors[0].name.clone());
            actors[0].next_ms = now + interval_ms(500, actors[0].speed);
        }
        assert_eq!(order, ["Fast", "Fast", "Fast", "Slow", "Fast", "Fast", "Fast", "Slow"]);
    }

    #[test]
    fn a_tie_goes_to_the_higher_speed_and_then_to_the_name() {
        let mut actors = vec![actor("Ben", 50), actor("Ada", 50), actor("Zed", 60)];
        for actor in &mut actors {
            actor.next_ms = 7000;
        }
        sort_actors(&mut actors);
        let names: Vec<&str> = actors.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Zed", "Ada", "Ben"]);
        assert_eq!(first_due(&actors), Some(7000));
        assert_eq!(first_due(&[]), None);
    }

    #[test]
    fn a_change_of_speed_scales_only_the_wait_that_is_left() {
        assert_eq!(rescaled_next(10_000, 4000, 50, 100), 7000);
        assert_eq!(rescaled_next(10_000, 4000, 50, 25), 16_000);
        assert_eq!(rescaled_next(4000, 4000, 50, 100), 4000);
    }

    #[test]
    fn a_delay_counts_from_now_for_an_action_that_is_already_due() {
        assert_eq!(delayed_next(10_000, 4000, 5000), 15_000);
        assert_eq!(delayed_next(4000, 6000, 5000), 11_000);
    }

    #[test]
    fn an_encounters_time_is_written_and_handed_over() {
        assert_eq!(seconds_text(3333), "3.3");
        assert_eq!(seconds_text(12_960), "13.0");
        assert_eq!(whole_minutes(59_999), 0);
        assert_eq!(whole_minutes(125_000), 2);
    }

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
