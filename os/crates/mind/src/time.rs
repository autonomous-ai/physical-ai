//! The lamp's local time and date in the model's call, as today's voice tells its second route
//! (`voice/src/local_time.rs`, `told_asked`): the time exactly, the date, and the words a person
//! says it in, read as the line is asked. The model answers "what time is it?" from it, with no
//! round for a tool. The zone is the lamp's own (`pai_local_time`, the system's, followed as it
//! changes); a clock the kernel says is not set gives no time, and the model is told so.
use pai_local_time::{LocalTime, civil, day_of};
use serde_json::{Value, json};

/// What the model is told when the lamp's clock has not been set: the voice's own words.
pub const TOLD_UNSET: &str = "\n\nThe time\nYour clock has not been set yet, so you do not know the time or the date. If someone asks, say plainly that you do not know the time right now; never guess one.";

/// 1970-01-01 was a Thursday.
const DAYS: [&str; 7] = [
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
];
/// A day of the week by its number, 0 being Monday.
pub fn weekday(day: usize) -> &'static str {
    DAYS[(day + 4) % 7]
}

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
const NUMBERS: [&str; 13] = [
    "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    "eleven", "twelve",
];

/// The time in another place, asked of the zones the lamp has: a read, so no act of the decision.
/// Told the lamp's own distance from UTC instead, the model reckoned for itself and was right 0 of
/// 12 times for Tokyo (core-loop-m2's count, 25 Dec).
pub const THERE: &str = "the_time";

/// [`THERE`] as the model is given it, close to the words of today's voice
/// (`second_provider/worker.rs`, `TIME_ELSEWHERE`).
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": THERE,
        "description": "The time in another place; the time here you were told.",
        "parameters": {"type": "object", "properties": {"place": {
            "type": "string",
            "description": "IANA name, such as Europe/London"
        }}, "required": ["place"]}
    }})
}

/// What a call of [`THERE`] is told by the lamp's own zone and clock ([`zone_now`]): the time in its
/// place and how far that is from here, or why there is none. Never the lamp's own time as another
/// place's.
pub fn there(args: &Value, here: Option<&(LocalTime, u64)>) -> Value {
    let place = args["place"].as_str().map(str::trim).unwrap_or_default();
    let Some((home, now_ms)) = here else {
        return json!({"ok": false, "why": "clock_not_set"});
    };
    match LocalTime::zone(place) {
        Ok(zone @ LocalTime::Zone(_)) => {
            let far = zone.offset_minutes_at(*now_ms) - home.offset_minutes_at(*now_ms);
            json!({"ok": true, "place": place, "now": format!("It is {}.", said(&zone, *now_ms)),
                "from_here": from_here(far)})
        }
        _ => json!({"ok": false, "why": "no_such_time_zone"}),
    }
}

/// Which place a look-up is about, asked beside it and not of the call to search: a field for the zone there cost the questions about here.
/// Of 40 that said no place, 28 were marked as here without it, 18 with it required, and with one field in place of two one more wasn't
/// looked up (on Qwen, 30 Dec, #13165).
const WHICH_PLACE: &str = include_str!("which_place.md");

/// The question which place their words name, `they` as they said it and `query` as it is searched.
pub(crate) fn which_place(they: &str, query: &str) -> crate::model::Ask {
    let quoted = |words: &str| words.trim().replace('"', "'").replace(['\n', '\r'], " ");
    // Each place is filled once: words that look like one stay words.
    let (before, after) = WHICH_PLACE
        .split_once("{query}")
        .unwrap_or((WHICH_PLACE, ""));
    let text = before.replacen("{they}", &quoted(they), 1) + &quoted(query) + after.trim_end();
    crate::model::Ask {
        messages: vec![json!({"role": "user", "content": text})],
        ..crate::model::Ask::default()
    }
}

/// The clock of the place that something was looked up about, told beside what was found. Offered [`THERE`] in that turn, the
/// model read it in 1 of 40, and by the hour here a bank in London was shut at a quarter to four in the afternoon (on Qwen, 30 Dec, #13165).
#[derive(Debug)]
pub struct Elsewhere {
    zone: String,
    there: LocalTime,
    home: LocalTime,
}

impl Elsewhere {
    /// None for what is no zone (`none`), a zone that lies in no country (`Etc/UTC` is a clock and no place), or while the lamp's own
    /// clock isn't set. Blocking: it reads the system's tables.
    pub fn of(zone: &str) -> Option<Self> {
        pai_local_time::country_of(zone)?;
        let (home, _) = zone_now()?;
        let there = LocalTime::zone(zone).ok()?;
        matches!(there, LocalTime::Zone(_)).then(|| Self {
            zone: zone.to_owned(),
            there,
            home,
        })
    }

    /// What time it is there at `now_ms`; nothing where the clocks show the same as here, which it is told already.
    pub fn told(&self, now_ms: u64) -> Option<String> {
        let far = self.there.offset_minutes_at(now_ms) - self.home.offset_minutes_at(now_ms);
        (far != 0).then(|| {
            format!(
                "In {} it is now {}. That is {}.",
                self.zone,
                said(&self.there, now_ms),
                from_here(far)
            )
        })
    }
}

/// A day of the calendar: which day of the week it is and how far from today. A read, as [`THERE`] is.
/// With nothing to ask, our Qwen counted for itself and was wrong ("Zero. It's Christmas!" on 27
/// December), or sent "days until New Year's Eve" to the web (core-loop-m2's count, 27 Dec, #12992).
pub const CALENDAR: &str = "the_calendar";

/// [`CALENDAR`] as the model is given it.
pub fn calendar_tool() -> Value {
    json!({"type": "function", "function": {
        "name": CALENDAR,
        "description": "Which weekday a date is, how many days until it, how many of each weekday between. Never count days yourself.",
        "parameters": {"type": "object", "properties": {"date": {
            "type": "string",
            "description": "YYYY-MM-DD; for what is left of a month or year, its last day"
        }}, "required": ["date"]}
    }})
}

/// What a call of [`CALENDAR`] is told, counted from today in the lamp's own zone ([`zone_now`]).
pub fn day(args: &Value, here: Option<&(LocalTime, u64)>) -> Value {
    let Some((home, now_ms)) = here else {
        return json!({"ok": false, "why": "clock_not_set"});
    };
    let asked = args["date"].as_str().map(str::trim).unwrap_or_default();
    let Some(then) = day_of(asked) else {
        return json!({"ok": false, "why": "no_such_date"});
    };
    let today = home.day(*now_ms);
    let (year, month, date) = civil(then);
    let next_month = (28..=31).find(|more| civil(then - date + more + 1).1 != month);
    let (first, last) = (today.min(then), today.max(then));
    // How many of the weekday that `of` days after 1970-01-01 was lie from the first to the last.
    let count = |of: i64| (last - of).div_euclid(7) - (first - 1 - of).div_euclid(7);
    let days: serde_json::Map<String, Value> = (DAYS.iter().zip(0..))
        .map(|(name, of)| ((*name).to_owned(), json!(count(of))))
        .collect();
    let working: i64 = [0, 1, 4, 5, 6].into_iter().map(count).sum();
    json!({"ok": true,
        "date": format!("{} {date} {} {year}", DAYS[then.rem_euclid(7) as usize], MONTHS[month - 1]),
        "from_today": from_today(then - today),
        "days_in_its_month": next_month,
        "from_today_to_then_both_counted": {"each": days, "monday_to_friday": working}})
}

/// How far a day is from today, in days and as weeks.
fn from_today(days: i64) -> String {
    let some = |count: i64, one: &str| match count {
        1 => format!("1 {one}"),
        more => format!("{more} {one}s"),
    };
    let far = days.abs();
    let weeks = match (far / 7, far % 7) {
        (0, _) => String::new(),
        (weeks, 0) => format!(", which is {}", some(weeks, "week")),
        (weeks, rest) => format!(
            ", which is {} and {}",
            some(weeks, "week"),
            some(rest, "day")
        ),
    };
    match days {
        0 => "today".to_owned(),
        1.. => format!("in {}{weeks}", some(far, "day")),
        _ => format!("{} ago{weeks}", some(far, "day")),
    }
}

/// How far a place's clock is from the lamp's, `minutes` ahead. Left out, the model added a
/// distance of its own in 8 of 28 answers, nearly always a wrong one (core-loop-m2's count, 25 Dec).
fn from_here(minutes: i32) -> String {
    let some = |count: i32, one: &str| match count {
        0 => None,
        1 => Some(format!("1 {one}")),
        more => Some(format!("{more} {one}s")),
    };
    let far = [
        some(minutes.abs() / 60, "hour"),
        some(minutes.abs() % 60, "minute"),
    ];
    let far = far.into_iter().flatten().collect::<Vec<_>>().join(" and ");
    match minutes {
        0 => "the same time as here".to_owned(),
        1.. => format!("{far} ahead of here"),
        _ => format!("{far} behind here"),
    }
}

/// The time paragraph for a line asked at `unix_ms` in `zone`.
pub fn told(zone: &LocalTime, unix_ms: u64) -> String {
    format!(
        "\n\nThe time\nIt is {}. Your clock read this as you were asked: when someone asks the time here or the date, or how long until something, answer from it.",
        said(zone, unix_ms)
    )
}

/// The time at `unix_ms` in `zone`, the date, and how the time is said aloud.
fn said(zone: &LocalTime, unix_ms: u64) -> String {
    let minute_of_day = i64::from(zone.minute_of_day(unix_ms));
    let days = zone.day(unix_ms);
    let (year, month, day) = civil(days);
    let (hour, minute) = (minute_of_day / 60, minute_of_day % 60);
    let part = part_of_day(hour);
    let weekday = DAYS[days.rem_euclid(7) as usize];
    let month = MONTHS[month - 1];
    let hour = by_twelve(hour);
    format!(
        "{hour}:{minute:02} {part}, {weekday} {day} {month} {year}. Said aloud: {} {part}",
        aloud(hour, minute)
    )
}

fn part_of_day(hour: i64) -> &'static str {
    match hour {
        5..=11 => "in the morning",
        12..=16 => "in the afternoon",
        17..=20 => "in the evening",
        _ => "at night",
    }
}

fn by_twelve(hour: i64) -> i64 {
    if hour % 12 == 0 { 12 } else { hour % 12 }
}

/// Whether `hour` is one after midnight that is still called night: it belongs to the evening before.
fn after_midnight(hour: i64) -> bool {
    hour < 12 && part_of_day(hour) == part_of_day(0)
}

/// When something is due, as it is said aloud: "tomorrow, Thursday 24 December, twelve o'clock in the afternoon". The hours after
/// midnight are told as the night they are in, "tonight, in the night from Wednesday to Thursday 24 December, midnight": whoever hears
/// "tomorrow at twelve at night" thinks of the night after (Reviewer 1, #12964, 26 Dec).
fn due_in_words(zone: &LocalTime, now_ms: u64, due_ms: u64) -> String {
    let at = |ms: u64| {
        let minute_of_day = i64::from(zone.minute_of_day(ms));
        (zone.day(ms), minute_of_day / 60, minute_of_day % 60)
    };
    let ((today, hour_now, _), (days, hour, minute)) = (at(now_ms), at(due_ms));
    let ((this_year, ..), (year, month, day)) = (civil(today), civil(days));
    let weekday = |days: i64| DAYS[days.rem_euclid(7) as usize];
    let year = if year == this_year {
        String::new()
    } else {
        format!(" {year}")
    };
    let date = format!("{} {day} {}{year}", weekday(days), MONTHS[month - 1]);
    let clock = aloud(by_twelve(hour), minute);
    // Told the right hour alone, the talk did the sum itself and said another, 4 of 4 (Bench M2's count, #12964, 26 Dec).
    // Of one whose time is past there is nothing to add up.
    let ahead = due_ms.max(now_ms);
    let changed = match zone.offset_minutes_at(ahead) - zone.offset_minutes_at(now_ms) {
        0 => "",
        ..0 => ", as the clocks go back before that",
        1.. => ", as the clocks go forward before that",
    };
    if after_midnight(hour) {
        // By the evening each night begins with.
        let this_night = if after_midnight(hour_now) {
            today - 1
        } else {
            today
        };
        let near = if days - 1 == this_night {
            "tonight, "
        } else {
            ""
        };
        let clock = if (hour, minute) == (0, 0) {
            "midnight"
        } else {
            clock.as_str()
        };
        return format!(
            "{near}in the night from {} to {date}, {clock}{changed}",
            weekday(days - 1)
        );
    }
    let near = match days - today {
        0 => "today, ",
        1 => "tomorrow, ",
        _ => "",
    };
    // Of one weeks ahead nobody does a sum.
    let changed = if near.is_empty() { "" } else { changed };
    format!("{near}{date}, {clock} {}{changed}", part_of_day(hour))
}

/// Beside [`when_in_words`].
const SAY_WHEN: &str = "`when` is when it is due (first), as you say it aloud.";

/// What `pai-schedule` answered, with each time something is due in words (`when`) in place of its digits. By `"clock":
/// "14:35"` the talk said a wrong time for 7 of 12 short timers and none by the words, and only by its day did it see that
/// "next Wednesday" was set for tomorrow (Bench M2's count, #12964, 26 Dec). One asked for by its length has that (`runs_for`,
/// and `again_in` once it is snoozed) and no time beside it.
pub fn when_in_words(answer: &mut Value, zone: &LocalTime, now_ms: u64) {
    match answer {
        Value::Array(all) => {
            for one in all {
                when_in_words(one, zone, now_ms);
            }
        }
        Value::Object(fields) => {
            let due_ms = fields.get("due_unix_ms").and_then(Value::as_u64);
            if let Some(due_ms) = due_ms.filter(|_| fields.contains_key("clock")) {
                for digits in ["due_unix_ms", "local", "clock"] {
                    fields.remove(digits);
                }
                if !["runs_for", "again_in"]
                    .iter()
                    .any(|length| fields.contains_key(*length))
                {
                    fields.insert("when".into(), json!(due_in_words(zone, now_ms, due_ms)));
                }
                if let Some(say) = fields.get_mut("say") {
                    *say = json!(SAY_WHEN);
                }
            }
            for one in fields.values_mut() {
                when_in_words(one, zone, now_ms);
            }
        }
        _ => {}
    }
}

/// What a line's call adds to the time paragraph while `list_reminders` is offered: a person's own
/// timers and reminders are counted from when they are due, never guessed. A moment's call has no
/// tools, so it never carries this (Pipeline's P2 on #11984).
pub const REMINDERS_FIRST: &str = " For their own timers or reminders, call list_reminders first and count from when it says each is due.";

/// What a line's call adds, as [`THERE`] is always offered with it: of which place the time above is. Told as "the time"
/// alone it was the time in Tokyo too, once a talk was of Tokyo: "What time is it there right now?" got the time here, 10 of
/// 10, and whether it was a good time to ring them was never looked up, 0 of 30. With this and an example in
/// [`crate::PERSONA`] 150 of 150 asked [`THERE`], and 0 of 30 that were about the time here (27 Dec, #12992).
pub const ELSEWHERE: &str = " What time it is in another place it doesn't tell you: the_time does.";

/// The time paragraph for a line's call: [`ELSEWHERE`], and [`REMINDERS_FIRST`] when the call offers
/// `list_reminders`, added when the paragraph tells a time.
pub fn for_a_line(told: String, reminders: bool) -> String {
    if told == TOLD_UNSET {
        return told;
    }
    let reminders = if reminders { REMINDERS_FIRST } else { "" };
    told + ELSEWHERE + reminders
}

/// The moment `local` names in `zone`: `YYYY-MM-DDTHH:MM`, as a model writes a day and time.
pub fn unix_ms_of(zone: &LocalTime, local: &str) -> Option<u64> {
    let as_utc = pai_local_time::unix_of(&format!("{}:00Z", local.get(..16)?))?;
    let near = u64::try_from(as_utc).ok()? * 1000;
    let ahead = i64::from(zone.offset_minutes_at(near)) * 60;
    // By its own offset, not that of the hour the same digits name in UTC.
    let there = u64::try_from(as_utc - ahead).ok()? * 1000;
    let ahead = i64::from(zone.offset_minutes_at(there)) * 60;
    u64::try_from(as_utc - ahead).ok().map(|s| s * 1000)
}

/// `unix_ms` as [`unix_ms_of`] reads it, in `zone`.
pub fn local_of(zone: &LocalTime, unix_ms: u64) -> String {
    let (year, month, day) = civil(zone.day(unix_ms));
    let minute = zone.minute_of_day(unix_ms);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}",
        minute / 60,
        minute % 60
    )
}

/// The time paragraph now: the system's zone, and this process's wall clock
/// ([`crate::clock::wall_ms`], the scene's on the virtual lamp's scene clock). [`TOLD_UNSET`]
/// when the kernel says the host's clock is not set and the mind runs on it; nothing when the
/// zone can't be read. Blocking: it reads the zone's files.
pub fn told_now() -> Option<String> {
    told_at(crate::clock::wall_ms()?)
}

/// The same as it will be at `unix_ms`, for words that are said then.
pub fn told_at(unix_ms: u64) -> Option<String> {
    let synced = if crate::clock::other() {
        None
    } else {
        pai_ipc::clock_synced()
    };
    told_when(synced, &LocalTime::zone("system").ok()?, unix_ms)
}

/// [`told_at`]'s choice: [`TOLD_UNSET`] for a clock the kernel says is not set, else the time.
fn told_when(synced: Option<bool>, zone: &LocalTime, unix_ms: u64) -> Option<String> {
    if synced == Some(false) {
        return Some(TOLD_UNSET.to_owned());
    }
    Some(told(zone, unix_ms))
}

/// A time as a moment tells it: "09:32 on Tuesday".
pub fn at(zone: &LocalTime, unix_ms: u64) -> String {
    let minute = zone.minute_of_day(unix_ms);
    let day = DAYS[zone.day(unix_ms).rem_euclid(7) as usize];
    format!("{:02}:{:02} on {day}", minute / 60, minute % 60)
}

/// The same with its date: "09:32 on Tuesday 22 December 2026".
pub fn dated(zone: &LocalTime, unix_ms: u64) -> String {
    let (year, month, date) = civil(zone.day(unix_ms));
    let month = MONTHS[month - 1];
    format!("{} {date} {month} {year}", at(zone, unix_ms))
}

/// The lamp's zone and wall clock now, as [`told_now`] reads them: `None` when the kernel says
/// the host's clock is not set and the mind runs on it, or the zone can't be read. Blocking: it
/// reads the zone's files.
pub fn zone_now() -> Option<(LocalTime, u64)> {
    if !crate::clock::other() && pai_ipc::clock_synced() == Some(false) {
        return None;
    }
    Some((LocalTime::zone("system").ok()?, crate::clock::wall_ms()?))
}

/// A local calendar day, counted from 1970-01-01, without inventing a time of day.
pub fn named_day(day: i64) -> String {
    let (year, month, date) = civil(day);
    format!(
        "{} {date} {} {year}",
        DAYS[day.rem_euclid(7) as usize],
        MONTHS[month - 1]
    )
}

/// The day a line was said at `at_ms`, the day before it and the day after it, by date
/// arithmetic in `zone`: "Thursday 17 December (the day before was Wednesday 16 December; the
/// day after was Friday 18 December)", each with its year. So a time said in
/// the line ("yesterday", "tomorrow") reads from the day it was said, never from today. A day
/// after today (a clock set back) is today, and a line said today says no day after: its
/// "tomorrow" has not come.
pub fn said_day(zone: &LocalTime, now_ms: u64, at_ms: u64) -> String {
    let today = zone.day(now_ms);
    let day = zone.day(at_ms).min(today);
    let after = if day < today {
        format!("; the day after was {}", named_day(day + 1))
    } else {
        String::new()
    };
    format!(
        "{} (the day before was {}{after})",
        named_day(day),
        named_day(day - 1)
    )
}

/// A 12-hour time as it is said: "seven thirty-two", "ten past three", "twelve o'clock".
fn aloud(hour: i64, minute: i64) -> String {
    let next = hour % 12 + 1;
    let hour_word = NUMBERS[hour as usize];
    match minute {
        0 => format!("{hour_word} o'clock"),
        30 => format!("half past {hour_word}"),
        5 | 10 | 15 | 20 | 25 => format!("{} past {hour_word}", minute_words(minute)),
        35 | 40 | 45 | 50 | 55 => format!(
            "{} to {}",
            minute_words(60 - minute),
            NUMBERS[next as usize]
        ),
        1..=9 => format!("{hour_word} oh {}", NUMBERS[minute as usize]),
        _ => format!("{hour_word} {}", minute_words(minute)),
    }
}

/// A minute from 1 to 59 as it is read off a clock: "five", "eleven", "forty-two".
fn minute_words(minute: i64) -> String {
    const TENS: [&str; 6] = ["", "", "twenty", "thirty", "forty", "fifty"];
    match minute {
        0..=12 => NUMBERS[minute as usize].to_owned(),
        13..=19 => [
            "thirteen",
            "fourteen",
            "fifteen",
            "sixteen",
            "seventeen",
            "eighteen",
            "nineteen",
        ][(minute - 13) as usize]
            .to_owned(),
        _ if minute % 10 == 0 => TENS[(minute / 10) as usize].to_owned(),
        _ => format!(
            "{}-{}",
            TENS[(minute / 10) as usize],
            NUMBERS[(minute % 10) as usize]
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time there beside a find: by its own zone at that moment, summer time with it, and nothing where the clocks agree.
    #[test]
    fn the_clock_of_the_place_that_was_looked_up() {
        let zone = |name: &str| LocalTime::zone(name).unwrap();
        let of = |there: &str| Elsewhere {
            zone: there.into(),
            there: zone(there),
            home: zone("Asia/Ho_Chi_Minh"),
        };
        let at = |utc: &str| u64::try_from(pai_local_time::unix_of(utc).unwrap()).unwrap() * 1000;
        let night = at("2026-12-29T15:48:00Z");
        assert_eq!(
            of("Europe/Lisbon").told(night).unwrap(),
            "In Europe/Lisbon it is now 3:48 in the afternoon, Tuesday 29 December 2026. Said aloud: three \
             forty-eight in the afternoon. That is 7 hours behind here."
        );
        assert!(
            of("Asia/Tokyo")
                .told(night)
                .unwrap()
                .contains("Wednesday 30 December")
        );
        assert!(
            of("Europe/Lisbon")
                .told(at("2026-07-01T12:00:00Z"))
                .unwrap()
                .ends_with("6 hours behind here.")
        );
        assert_eq!(of("Asia/Bangkok").told(night), None);
    }

    /// Sunday 27 December 2026, 14:20 in Vietnam.
    #[test]
    fn a_day_is_told_with_its_weekday_and_how_far_it_is() {
        let here = (
            LocalTime::zone("Asia/Ho_Chi_Minh").unwrap(),
            1_798_356_000_000,
        );
        let asked = |date: &str| day(&json!({"date": date}), Some(&here));
        for (date, told, far, month) in [
            ("2026-12-27", "Sunday 27 December 2026", "today", 31),
            (
                "2027-03-28",
                "Sunday 28 March 2027",
                "in 91 days, which is 13 weeks",
                31,
            ),
            (
                "2027-02-06",
                "Saturday 6 February 2027",
                "in 41 days, which is 5 weeks and 6 days",
                28,
            ),
            ("2026-12-26", "Saturday 26 December 2026", "1 day ago", 31),
            (
                "2026-01-01",
                "Thursday 1 January 2026",
                "360 days ago, which is 51 weeks and 3 days",
                31,
            ),
            (
                "2028-02-29",
                "Tuesday 29 February 2028",
                "in 429 days, which is 61 weeks and 2 days",
                29,
            ),
        ] {
            let answer = asked(date);
            assert_eq!(answer["date"], told);
            assert_eq!(answer["from_today"], far);
            assert_eq!(answer["days_in_its_month"], month, "{answer}");
        }
        // Until the month's end: no Friday, four days of work, and today is one of the Sundays.
        let left = &asked("2026-12-31")["from_today_to_then_both_counted"];
        assert_eq!(left["monday_to_friday"], 4);
        let each = |name: &str| left["each"][name].as_i64().unwrap();
        assert_eq!(
            (each("Friday"), each("Sunday"), each("Thursday")),
            (0, 1, 1)
        );
        assert_eq!(DAYS.map(each).iter().sum::<i64>(), 5);
        // The other way round it is counted the same.
        let since = &asked("2026-12-05")["from_today_to_then_both_counted"];
        assert_eq!(since["each"]["Sunday"], 4);
        assert_eq!(since["monday_to_friday"], 15);
        for none in ["2027-02-29", "Easter", ""] {
            assert_eq!(asked(none)["why"], "no_such_date", "{none}");
        }
        let unset = day(&json!({"date": "2026-12-31"}), None);
        assert_eq!(unset["why"], "clock_not_set");
    }

    /// In the nights the clocks change, why two hours from half past one is half past two.
    #[test]
    fn a_clock_that_changes_in_between_is_told_with_the_hour() {
        let zone = LocalTime::zone("Europe/Berlin").unwrap();
        let hour = 3_600_000;
        // Sunday 25 October 2026 and Sunday 28 March 2027, both at 01:30.
        for (now, hours, said) in [
            (
                1_792_884_600_000,
                2,
                "tonight, in the night from Saturday to Sunday 25 October, half past two, as the clocks go back before that",
            ),
            (
                1_806_193_800_000,
                1,
                "tonight, in the night from Saturday to Sunday 28 March, half past three, as the clocks go forward before that",
            ),
        ] {
            assert_eq!(due_in_words(&zone, now, now + hours * hour), said);
        }
        // Due before the clocks went back, and read after that.
        let past = due_in_words(&zone, 1_792_884_600_000 + 2 * hour, 1_792_884_600_000);
        assert!(!past.contains("clocks"), "{past}");
        // Half a year ahead it is the date that counts.
        let april = due_in_words(
            &zone,
            1_798_032_600_000,
            1_798_032_600_000 + 100 * 24 * hour,
        );
        assert_eq!(
            april,
            "Friday 2 April 2027, half past three in the afternoon"
        );
    }

    /// The hours after midnight are told as the night they are in, by whoever sets them the evening before, in the day or in that
    /// very night: never as "tomorrow".
    #[test]
    fn the_hours_after_midnight_belong_to_the_evening_before() {
        let zone = LocalTime::zone("Europe/Berlin").unwrap();
        // Thursday 24 December 2026, 00:00.
        let midnight = 1_798_066_800_000;
        let (minute, hour) = (60_000, 3_600_000);
        let night = "in the night from Wednesday to Thursday 24 December";
        // Set on Wednesday at 20:00, at 08:00, and at ten past midnight.
        for now in [
            midnight - 4 * hour,
            midnight - 16 * hour,
            midnight + 10 * minute,
        ] {
            let half_past_one = due_in_words(&zone, now, midnight + 90 * minute);
            assert_eq!(half_past_one, format!("tonight, {night}, half past one"));
        }
        let evening = midnight - 4 * hour;
        assert_eq!(
            due_in_words(&zone, evening, midnight),
            format!("tonight, {night}, midnight")
        );
        // The night after, from the evening and from after midnight.
        for now in [evening, midnight + 10 * minute] {
            assert_eq!(
                due_in_words(&zone, now, midnight + 24 * hour),
                "in the night from Thursday to Friday 25 December, midnight"
            );
        }
        assert_eq!(
            due_in_words(&zone, midnight + 10 * minute, midnight + 5 * hour),
            "today, Thursday 24 December, five o'clock in the morning"
        );
        assert_eq!(
            due_in_words(&zone, evening, midnight - hour),
            "today, Wednesday 23 December, eleven o'clock at night"
        );
    }

    /// What `pai-schedule` answers has its times in words, by the lamp's own zone and day, and nothing else of it changes.
    #[test]
    fn a_time_something_is_due_is_told_in_words_and_not_in_digits() {
        let zone = LocalTime::zone("Europe/Berlin").unwrap();
        // Wednesday 23 December 2026, 14:30.
        let now_ms = 1_798_032_600_000;
        let hour = 3_600_000;
        for (ms, said) in [
            (
                300_000,
                "today, Wednesday 23 December, twenty-five to three in the afternoon",
            ),
            (
                hour * 21 + hour / 2,
                "tomorrow, Thursday 24 December, twelve o'clock in the afternoon",
            ),
            (
                hour * 24 * 7 - 9_000_000,
                "Wednesday 30 December, twelve o'clock in the afternoon",
            ),
            (
                hour * 24 * 9 - 16_200_000,
                "Friday 1 January 2027, ten o'clock in the morning",
            ),
        ] {
            let mut answer = json!({"ok": true, "result": {"status": "committed", "id": 3, "due_unix_ms": now_ms + ms,
                "local": "x", "clock": "00:00", "message": "It is saved.", "say": "Say `clock`."}});
            when_in_words(&mut answer, &zone, now_ms);
            assert_eq!(
                answer,
                json!({"ok": true, "result": {"status": "committed", "id": 3, "when": said, "message": "It is saved.",
                    "say": SAY_WHEN}})
            );
        }
        // A list too, and what has no such time stays.
        let mut listed = json!({"result": {"items": [{"id": 1, "text": "tea", "due_unix_ms": now_ms, "local": "x",
            "clock": "14:30"}], "said_recently": [{"due_clock": "14:00"}]}});
        when_in_words(&mut listed, &zone, now_ms);
        assert_eq!(
            listed["result"],
            json!({"items": [{"id": 1, "text": "tea", "when": "today, Wednesday 23 December, half past two in the afternoon"}],
                "said_recently": [{"due_clock": "14:00"}]})
        );
        // By its length, as it was asked for, and no time.
        let mut timer = json!({"ok": true, "result": {"id": 4, "due_unix_ms": now_ms + 20_000, "local": "x", "clock": "14:30",
            "message": "It is saved.", "runs_for": "20 seconds"}});
        when_in_words(&mut timer, &zone, now_ms);
        assert_eq!(
            timer["result"],
            json!({"id": 4, "message": "It is saved.", "runs_for": "20 seconds"})
        );
        let mut snoozed = json!({"id": 4, "due_unix_ms": now_ms + 600_000, "local": "x", "clock": "14:40", "again_in": "10 minutes"});
        when_in_words(&mut snoozed, &zone, now_ms);
        assert_eq!(snoozed, json!({"id": 4, "again_in": "10 minutes"}));
        let refused = json!({"ok": false, "code": "bad_time"});
        let mut same = refused.clone();
        when_in_words(&mut same, &zone, now_ms);
        assert_eq!(same, refused);
    }

    #[test]
    fn the_time_is_told_exactly_with_the_date_and_how_it_is_said() {
        let zone = LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
        // 2026-12-20 12:32 UTC: 7:32 in the evening in Ho Chi Minh City.
        let told = told(&zone, 1_797_769_920_000);
        assert!(
            told.starts_with(
                "\n\nThe time\nIt is 7:32 in the evening, Sunday 20 December 2026. Said aloud: \
                 seven thirty-two in the evening. Your clock read this as you were asked"
            ),
            "{told}"
        );
        // Another place's, asked for by its zone: its own day too, and how far it is from here.
        let here = LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
        let here = Some(&(here, 1_797_769_920_000));
        for (place, said, far) in [
            (
                "Asia/Tokyo",
                "It is 9:32 at night, Sunday 20 December 2026. Said aloud: nine thirty-two at night.",
                "2 hours ahead of here",
            ),
            (
                "America/New_York",
                "It is 7:32 in the morning, Sunday 20 December 2026. Said aloud: seven thirty-two in the morning.",
                "12 hours behind here",
            ),
            (
                "Pacific/Auckland",
                "It is 1:32 at night, Monday 21 December 2026. Said aloud: one thirty-two at night.",
                "6 hours ahead of here",
            ),
        ] {
            let told = there(&json!({"place": place}), here);
            assert_eq!(
                told,
                json!({"ok": true, "place": place, "now": said, "from_here": far})
            );
        }
        let far = |place: &str| there(&json!({"place": place}), here)["from_here"].clone();
        assert_eq!(far("Asia/Kolkata"), "1 hour and 30 minutes behind here");
        assert_eq!(far("Asia/Yangon"), "30 minutes behind here");
        assert_eq!(far("Asia/Bangkok"), "the same time as here");
        // Never the lamp's own as another's, nor one of a clock that isn't set.
        for none in [
            json!({}),
            json!({"place": "system"}),
            json!({"place": "Atlantis"}),
            json!({"place": 9}),
        ] {
            assert_eq!(there(&none, here)["why"], "no_such_time_zone", "{none}");
        }
        assert_eq!(
            there(&json!({"place": "Asia/Tokyo"}), None)["why"],
            "clock_not_set"
        );
        // Midnight there, the next day.
        let midnight = told_at(&zone, 1_797_786_000_000);
        assert!(midnight.contains("It is 12:00 at night, Monday 21 December 2026. Said aloud: twelve o'clock at night."), "{midnight}");
        // The same instant in another zone is that zone's own time and day.
        let london = LocalTime::zone("Europe/London").unwrap();
        assert!(
            told_at(&london, 1_797_769_920_000)
                .contains("It is 12:32 in the afternoon, Sunday 20 December 2026.")
        );
    }

    /// On the scene's clock the mind is told the scene's wall time (Reviewer 4 on #11984), and
    /// the host's unset clock doesn't matter there; on the host's, an unset clock gives no time.
    #[test]
    fn a_day_and_time_is_the_moment_it_names_there() {
        let zone = LocalTime::zone("America/New_York").unwrap();
        for (local, utc) in [
            ("2026-12-26T15:10", "2026-12-26T20:10:00Z"),
            // The clocks go forward at 2:00 on this day, and back on the other.
            ("2026-03-08T03:30", "2026-03-08T07:30:00Z"),
            ("2026-03-08T00:30", "2026-03-08T05:30:00Z"),
            ("2026-11-01T04:00:00", "2026-11-01T09:00:00Z"),
        ] {
            let there = pai_local_time::unix_of(utc).unwrap() as u64 * 1000;
            assert_eq!(unix_ms_of(&zone, local), Some(there), "{local}");
        }
        for none in ["15:10", "tomorrow", "2026-02-30T10:00", "2026-12-26 15:10"] {
            assert_eq!(unix_ms_of(&zone, none), None, "{none}");
        }
    }

    #[test]
    fn the_time_is_the_clock_the_mind_runs_on() {
        let zone = LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
        let scene = told_when(None, &zone, 1_797_769_920_000).unwrap();
        assert!(scene.contains("It is 7:32 in the evening, Sunday 20 December 2026."));
        assert_eq!(
            told_when(Some(false), &zone, 1_797_769_920_000).as_deref(),
            Some(TOLD_UNSET)
        );
        assert_eq!(told_when(Some(true), &zone, 1_797_769_920_000), Some(scene));
    }

    #[test]
    fn a_lines_call_is_told_where_another_places_time_and_its_reminders_are_asked() {
        let zone = LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
        let plain = told(&zone, 1_797_769_920_000);
        assert!(!plain.contains("list_reminders"));
        assert!(plain.ends_with("answer from it."));
        assert!(plain.contains("the time here") && !plain.contains(THERE));
        assert!(ELSEWHERE.contains(THERE));
        assert_eq!(for_a_line(plain.clone(), false), plain.clone() + ELSEWHERE);
        assert_eq!(
            for_a_line(plain.clone(), true),
            plain + ELSEWHERE + REMINDERS_FIRST
        );
        assert_eq!(for_a_line(TOLD_UNSET.to_owned(), true), TOLD_UNSET);
    }

    /// A said day names the day before and the day after it, across a month's and a year's
    /// end, in the lamp's zone; a day after today is today, and today's says no day after.
    #[test]
    fn a_said_day_names_the_day_before_and_after_it() {
        let zone = LocalTime::zone("Asia/Ho_Chi_Minh").unwrap();
        // Now: 2026-12-20 12:32 UTC, Sunday 20 December 2026 there.
        const NOW: u64 = 1_797_769_920_000;
        const DAY: u64 = 86_400_000;
        assert_eq!(
            said_day(&zone, NOW, NOW - 3 * DAY),
            "Thursday 17 December 2026 (the day before was Wednesday 16 December 2026; the day after was \
             Friday 18 December 2026)"
        );
        // 2026-11-30 17:30 UTC is 00:30 on Tuesday 1 December there.
        assert_eq!(
            said_day(&zone, NOW, 1_796_059_800_000),
            "Tuesday 1 December 2026 (the day before was Monday 30 November 2026; the day after was \
             Wednesday 2 December 2026)"
        );
        // 2026-11-30 03:00 UTC, Monday 30 November there: the day after across a month's end.
        assert_eq!(
            said_day(&zone, NOW, 1_796_007_600_000),
            "Monday 30 November 2026 (the day before was Sunday 29 November 2026; the day after was \
             Tuesday 1 December 2026)"
        );
        // 2025-12-31 03:00 UTC, Wednesday 31 December 2025 there: across a year's end.
        assert_eq!(
            said_day(&zone, NOW, 1_767_150_000_000),
            "Wednesday 31 December 2025 (the day before was Tuesday 30 December 2025; the day \
             after was Thursday 1 January 2026)"
        );
        // 2026-01-01 03:00 UTC, Thursday 1 January there.
        assert_eq!(
            said_day(&zone, NOW, 1_767_236_400_000),
            "Thursday 1 January 2026 (the day before was Wednesday 31 December 2025; the day after \
             was Friday 2 January 2026)"
        );
        assert_eq!(
            said_day(&zone, NOW, NOW + 2 * DAY),
            "Sunday 20 December 2026 (the day before was Saturday 19 December 2026)"
        );
        // Said today: no day after, as its "tomorrow" has not come.
        assert_eq!(
            said_day(&zone, NOW, NOW),
            "Sunday 20 December 2026 (the day before was Saturday 19 December 2026)"
        );
        // Said yesterday: its day after is today.
        assert_eq!(
            said_day(&zone, NOW, NOW - DAY),
            "Saturday 19 December 2026 (the day before was Friday 18 December 2026; the day after was \
             Sunday 20 December 2026)"
        );
    }

    fn told_at(zone: &LocalTime, unix_ms: u64) -> String {
        told(zone, unix_ms)
    }

    #[test]
    fn a_time_is_said_as_a_person_reads_a_clock() {
        assert_eq!(aloud(3, 10), "ten past three");
        assert_eq!(aloud(3, 25), "twenty-five past three");
        assert_eq!(aloud(3, 45), "fifteen to four");
        assert_eq!(aloud(12, 55), "five to one");
        assert_eq!(aloud(9, 5), "five past nine");
        assert_eq!(aloud(9, 7), "nine oh seven");
        assert_eq!(aloud(11, 14), "eleven fourteen");
        assert_eq!(aloud(6, 23), "six twenty-three");
        assert_eq!(aloud(12, 0), "twelve o'clock");
    }
}
