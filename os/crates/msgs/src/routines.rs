//! A person's routines as their page keeps them (the Dec 22 build, "Routines", #12464): one
//! fixed form, written by the night's tidy through memory and read by the stream's moment, so
//! that neither side searches prose for words (Reviewer 4 on #12536). A routine is one line:
//!
//! ```text
//! - HH:MM DAYS: what
//! ```
//!
//! `HH:MM` is 24-hour local time; `DAYS` is `daily`, `mon-fri`, `sat-sun`, or a comma list of
//! `mon`…`sun`; `what` is one line of 1 to [`MOST_WHAT_CHARS`] characters. A page's
//! `## Routines` section holds at most [`MOST`] of them. The grammar is the only judge: a line
//! that doesn't parse is not a routine, whatever it says.
use std::fmt;

/// The section's heading on a person's page.
pub const HEADING: &str = "## Routines";
/// Heads a day's comings and goings in a [`Read`]'s answer, before that day's notes: a line
/// `- HH:MM someone came` or `- HH:MM nobody there` for each, as the world said it. Never who.
pub const STAYS_HEADING: &str = "The lamp's place that day:";
/// How far apart the lamp looks whether someone is there, for [`There`]: on the hour and the half
/// hour, local time.
pub const LOOK_EVERY_MIN: u16 = 30;
/// The most routines a person's page keeps.
pub const MOST: usize = 8;
/// A routine's `what` is at most this many characters.
pub const MOST_WHAT_CHARS: usize = 120;

/// The days of the week, Monday first, as the form names them.
pub const DAY_NAMES: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// One routine: its local time, the days it holds on (Monday first), and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Routine {
    pub hour: u8,
    pub minute: u8,
    pub days: [bool; 7],
    pub what: String,
}

impl Routine {
    /// The routine a line says, if it is one, in the one form.
    pub fn parse(line: &str) -> Option<Self> {
        let rest = line.strip_prefix("- ")?;
        let (time, rest) = rest.split_once(' ')?;
        let (days, what) = rest.split_once(": ")?;
        let (hour, minute) = time.split_once(':')?;
        if hour.len() != 2 || minute.len() != 2 {
            return None;
        }
        let hour: u8 = hour.parse().ok().filter(|hour| *hour < 24)?;
        let minute: u8 = minute.parse().ok().filter(|minute| *minute < 60)?;
        let days = days_of(days)?;
        let what = what.trim();
        let chars = what.chars().count();
        if chars == 0 || chars > MOST_WHAT_CHARS || what.chars().any(char::is_control) {
            return None;
        }
        Some(Self {
            hour,
            minute,
            days,
            what: what.to_owned(),
        })
    }

    /// Whether it is due within `within_min` minutes either side of `minute_of_day` (0 to 1439)
    /// on `weekday` (0 = Monday). A routine near midnight is not carried across days.
    pub fn due(&self, weekday: usize, minute_of_day: u16, within_min: u16) -> bool {
        let at = u16::from(self.hour) * 60 + u16::from(self.minute);
        self.days.get(weekday).copied().unwrap_or(false) && at.abs_diff(minute_of_day) <= within_min
    }
}

impl fmt::Display for Routine {
    /// The line in the one form, its days in the shortest name the form has.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let days = match self.days {
            [true, true, true, true, true, true, true] => "daily".to_owned(),
            [true, true, true, true, true, false, false] => "mon-fri".to_owned(),
            [false, false, false, false, false, true, true] => "sat-sun".to_owned(),
            days => DAY_NAMES
                .iter()
                .zip(days)
                .filter(|(_, on)| *on)
                .map(|(name, _)| *name)
                .collect::<Vec<_>>()
                .join(","),
        };
        write!(
            out,
            "- {:02}:{:02} {days}: {}",
            self.hour, self.minute, self.what
        )
    }
}

/// The days a `DAYS` field names, or none if it isn't the form's.
fn days_of(field: &str) -> Option<[bool; 7]> {
    match field {
        "daily" => Some([true; 7]),
        "mon-fri" => Some([true, true, true, true, true, false, false]),
        "sat-sun" => Some([false, false, false, false, false, true, true]),
        list => {
            let mut days = [false; 7];
            for name in list.split(',') {
                let at = DAY_NAMES.iter().position(|day| *day == name)?;
                if std::mem::replace(&mut days[at], true) {
                    return None;
                }
            }
            Some(days)
        }
    }
}

/// The routines in a page's [`HEADING`] section: each line that parses, in order, at most
/// [`MOST`]. Lines that don't parse are passed over; the section ends at the next heading.
pub fn of_page(page: &str) -> Vec<Routine> {
    page.lines()
        .skip_while(|line| line.trim_end() != HEADING)
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter_map(Routine::parse)
        .take(MOST)
        .collect()
}

/// `memory/routines` (contract 0.62): the night's tidy hands `pai-memory` one person's routines,
/// written whole as their page's section. Private: its one caller is `pai-tasks`, which runs the
/// tidy, and the answer goes to it alone.
pub const SERVICE: &str = "memory/routines";
/// Its message type.
pub const TYPE: &str = "pai_msgs/MemoryRoutines";

/// The ask: whose routines (memory's person id, `owner` for the owner) and each routine's line in
/// the one form, at most [`MOST`]. An empty list removes the section.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    pub who: String,
    pub routines: Vec<String>,
    /// The forgets as the tidy's [`Read`] found them ([`Pages::forgets`]): the write is refused
    /// (`why: "forgotten"`) if anything was forgotten since.
    pub forgets: u64,
}

impl Ask {
    /// Its own sense: a person id, and at most [`MOST`] lines, each a routine in the one form.
    pub fn check(&self) -> Result<Vec<Routine>, crate::Invalid> {
        if !crate::memory_page::person_id(&self.who) {
            return crate::invalid("who: one of memory's person ids".into());
        }
        if self.routines.len() > MOST {
            return crate::invalid(format!("routines: at most {MOST}"));
        }
        self.routines
            .iter()
            .map(|line| {
                Routine::parse(line)
                    .ok_or_else(|| crate::Invalid("routines: each a line in the one form".into()))
            })
            .collect()
    }
}

/// The most days the tidy reads back ([`Read`]).
pub const MOST_DAYS: u8 = 14;
/// Each day's page in a [`Read`]'s answer: its newest whole lines within this.
pub const READ_DAY_BYTES: usize = 2_560;
/// The person's page in a [`Read`]'s answer: its newest whole lines within this.
pub const READ_PERSON_BYTES: usize = 8 * 1024;

/// The tidy's read on the same service: `{who, days}` gives the person's page and the pages of
/// the last `days` days that have one (at most [`MOST_DAYS`]), so it can find routines in them.
/// Each is cut to its newest whole lines ([`READ_PERSON_BYTES`], [`READ_DAY_BYTES`]), so the
/// answer fits one message.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub who: String,
    pub days: u8,
}

impl Read {
    pub fn check(&self) -> Result<(), crate::Invalid> {
        if !crate::memory_page::person_id(&self.who) {
            return crate::invalid("who: one of memory's person ids".into());
        }
        if self.days == 0 || self.days > MOST_DAYS {
            return crate::invalid(format!("days: 1 to {MOST_DAYS}"));
        }
        Ok(())
    }
}

/// One day's page in a [`Pages`] answer.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayPage {
    /// `YYYY-MM-DD`, the lamp's local day.
    pub day: String,
    /// The day of the week, 0 for Monday, as in [`DAY_NAMES`].
    pub weekday: u8,
    pub text: String,
}

/// On how many of the days read someone was at the lamp's place at one time of day, and on how
/// many the lamp looked: the two apart are the days nobody was there. A day it didn't look at that
/// time, as when it was off, is in neither.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct There {
    /// Minutes since local midnight, a whole number of [`LOOK_EVERY_MIN`].
    pub minute: u16,
    /// The days someone was there, by the day of the week, Monday first.
    pub someone: [u8; 7],
    /// The days it looked, the same way.
    pub looked: [u8; 7],
}

/// A [`Read`]'s answer: the person's page, and each day's page, oldest first. A page not
/// there is empty, and a day with none is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pages {
    pub person: String,
    pub days: Vec<DayPage>,
    /// Over the same days, each time of day the lamp looked on at least one, earliest first.
    pub there: Vec<There>,
    /// How many forgets `pai-memory` had seen as it read, counted from its start: handed back
    /// with the write ([`Ask::forgets`]).
    pub forgets: u64,
}

/// The answer: `taken` once the section is written, else `why` (`full`, `none`, `failed`, or
/// `forgotten` when something was forgotten since the tidy's read).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Answer {
    pub taken: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tidys_ask_holds_a_person_and_routines_in_the_form_only() {
        let ask = |who: &str, lines: &[&str]| Ask {
            who: who.into(),
            routines: lines.iter().map(|line| (*line).to_owned()).collect(),
            forgets: 0,
        };
        assert_eq!(
            ask("owner", &["- 09:30 mon-fri: coffee"])
                .check()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(ask("owner", &[]).check().unwrap().len(), 0);
        assert!(ask("The Owner", &[]).check().is_err());
        assert!(ask("owner", &["coffee around 9:30"]).check().is_err());
        let many: Vec<String> = (0..=MOST)
            .map(|n| format!("- {n:02}:00 daily: thing"))
            .collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        assert!(ask("owner", &many).check().is_err());
    }

    #[test]
    fn a_routine_is_one_line_in_one_form_and_reads_back_the_same() {
        for line in [
            "- 09:30 mon-fri: coffee",
            "- 07:00 daily: stretch",
            "- 18:15 sat-sun: a walk outside",
            "- 12:00 mon,wed,fri: lunch at the desk",
        ] {
            let routine = Routine::parse(line).unwrap_or_else(|| panic!("{line}"));
            assert_eq!(routine.to_string(), line);
        }
        let coffee = Routine::parse("- 09:30 mon-fri: coffee").unwrap();
        assert_eq!(
            (coffee.hour, coffee.minute, coffee.what.as_str()),
            (9, 30, "coffee")
        );
        // Days written as a list that is one of the short names read back short.
        let week = Routine::parse("- 09:30 mon,tue,wed,thu,fri: coffee").unwrap();
        assert_eq!(week.to_string(), "- 09:30 mon-fri: coffee");
    }

    #[test]
    fn prose_and_near_misses_are_not_routines() {
        for line in [
            "coffee around 9:30 on weekdays",
            "- 9:30 mon-fri: coffee",
            "- 09:30 weekdays: coffee",
            "- 09:30 every day except weekends: coffee",
            "- 24:00 daily: midnight",
            "- 09:60 daily: never",
            "- 09:30 mon,mon: twice",
            "- 09:30 Mon-Fri: capitals",
            "- 09:30 mon-fri:",
            "- 09:30 mon-fri: two\tparts",
            "  - 09:30 mon-fri: indented",
        ] {
            assert_eq!(Routine::parse(line), None, "{line}");
        }
        let long = format!("- 09:30 daily: {}", "x".repeat(MOST_WHAT_CHARS + 1));
        assert_eq!(Routine::parse(&long), None);
    }

    #[test]
    fn a_routine_is_due_near_its_time_on_its_days() {
        let coffee = Routine::parse("- 09:30 mon-fri: coffee").unwrap();
        let tuesday = 1;
        let saturday = 5;
        assert!(coffee.due(tuesday, 9 * 60 + 31, 5));
        assert!(coffee.due(tuesday, 9 * 60 + 25, 5));
        assert!(!coffee.due(tuesday, 9 * 60 + 36, 5));
        assert!(!coffee.due(saturday, 9 * 60 + 30, 5));
        assert!(!coffee.due(9, 9 * 60 + 30, 5), "no such weekday");
    }

    #[test]
    fn a_pages_routines_are_its_sections_lines_that_parse() {
        let page = "# the person\n- 08:12 likes tea black\n\n## Routines\n- 09:30 mon-fri: coffee\n\
                    coffee around 9:30\n- 07:00 daily: stretch\n## Other\n- 10:00 daily: not a routine here\n";
        let routines = of_page(page);
        let lines: Vec<String> = routines.iter().map(ToString::to_string).collect();
        assert_eq!(lines, ["- 09:30 mon-fri: coffee", "- 07:00 daily: stretch"]);
        assert!(of_page("# no section\n- 09:30 daily: coffee\n").is_empty());
        let many: String = (0..MOST + 3)
            .map(|n| format!("- {:02}:00 daily: thing {n}\n", n))
            .collect();
        assert_eq!(of_page(&format!("{HEADING}\n{many}")).len(), MOST);
    }
}
