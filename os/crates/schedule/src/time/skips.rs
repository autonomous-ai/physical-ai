//! Calendar exceptions belong to a series, in its own zone and at its requested civil time.
use super::*;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Omission {
    pub(crate) from: String,
    pub(crate) through: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) time: Option<String>,
}

fn day_on_or_after(value: &str, today: Date, start: Date) -> Result<Date, TimeError> {
    match value {
        "today" => Ok(today),
        "tomorrow" => add_days(today, 1),
        _ => {
            if let Ok(weekday) = serde_json::from_value::<Weekday>(serde_json::json!(value)) {
                let offset =
                    (weekday.index() - start.weekday().to_monday_zero_offset()).rem_euclid(7);
                add_days(start, i64::from(offset))
            } else {
                parse_date(value)
            }
        }
    }
}

fn named_day(s: &str) -> String {
    parse_date(s).map_or_else(|_| s.to_owned(), |d| d.strftime("%A %F").to_string())
}

impl Omission {
    /// A single skipped time doesn't silence the whole day.
    pub(crate) fn last_silent_day(&self) -> Option<String> {
        self.time.is_none().then(|| named_day(&self.through))
    }

    /// As shown beside the series, in its local calendar, even when the
    /// next occurrence hasn't moved.
    pub(crate) fn days(&self) -> String {
        let first = named_day(&self.from);
        match &self.time {
            Some(t) => format!("{first} at {t}"),
            None if self.from == self.through => first,
            None => format!("{first} through {}", named_day(&self.through)),
        }
    }

    pub(crate) fn valid(&self) -> bool {
        parse_date(&self.from).is_ok()
            && parse_date(&self.through).is_ok()
            && self.through >= self.from
            && self
                .time
                .as_ref()
                .is_none_or(|t| self.from == self.through && parse_time(t).is_ok())
    }

    /// A valid break can contain no remaining occurrences. Otherwise return
    /// the exception and whether it takes the currently offered delivery.
    pub(crate) fn resolve(
        first: &Deadline,
        snooze: Option<&Deadline>,
        now: &ClockSample,
        day: &str,
        back_on: Option<&str>,
        through: Option<&str>,
        time: Option<&str>,
    ) -> Result<Option<(Self, bool)>, TimeError> {
        let repeat = first.repeat.as_ref().ok_or(TimeError::InvalidDeadline)?;
        let (clock, zone, date, _) = repeat.parts();
        // A snooze changes this one occurrence's time, never the cadence.
        let (date, clock) = if let Some(until) = snooze {
            let at = timestamp(until.unix_ms)?.to_zoned(named_zone(zone)?);
            (
                at.date().to_string(),
                format!("{:02}:{:02}", at.hour(), at.minute()),
            )
        } else {
            (date.to_owned(), clock.to_owned())
        };
        let range = through.is_some() || back_on.is_some();
        if day == "next" && !range && time.is_none() {
            return Ok(Some((
                Self {
                    from: date.clone(),
                    through: date,
                    time: Some(clock),
                },
                true,
            )));
        }
        if !now.wall_trusted {
            return Err(TimeError::UntrustedClock);
        }
        let today = timestamp(now.unix_ms)?.to_zoned(named_zone(zone)?).date();
        let (start, last) = match day {
            "this_week" if !range && time.is_none() => {
                (today, day_on_or_after("sunday", today, today)?)
            }
            _ => {
                let start = day_on_or_after(day, today, today)?;
                // A return day is outside the pause. Subtract a calendar
                // day in the series' zone, even across a clock change.
                let last = match (through, back_on) {
                    (Some(d), None) => day_on_or_after(d, today, start)?,
                    (None, Some(d)) => add_days(day_on_or_after(d, today, start)?, -1)?,
                    (None, None) => start,
                    _ => return Err(TimeError::InvalidDay),
                };
                (start, last)
            }
        };
        if start < today || last < start || (time.is_some() && range) {
            return Err(TimeError::InvalidDay);
        }
        let skip = Self {
            from: start.to_string(),
            through: last.to_string(),
            time: time.map(str::to_owned),
        };
        if let Some(t) = time {
            parse_time(t)?;
        }
        if skip.contains(&date, &clock) {
            return Ok(Some((skip, true)));
        }
        let regular = if snooze.is_some() {
            next_ahead(first, now)?.ok_or(TimeError::InvalidDeadline)?
        } else {
            first.clone()
        };
        let mut candidate = on_or_after(&regular, start)?;
        if let Some(t) = time {
            while let Some(r) = candidate.repeat.as_ref() {
                let (at, _, d, _) = r.parts();
                if d != skip.from || at >= t {
                    break;
                }
                candidate = advance(&candidate)?.ok_or(TimeError::InvalidDeadline)?;
            }
        }
        if !skip.includes(&candidate) {
            return Ok(None);
        }
        // Also for a future break, the series must have a representable
        // occurrence after it. A bad end date must not strand a later Ack.
        allowed(candidate, std::slice::from_ref(&skip))?;
        Ok(Some((skip, false)))
    }

    pub(crate) fn after(&self, said: &Deadline) -> bool {
        let Some(r) = &said.repeat else {
            return false;
        };
        let (clock, _, date, _) = r.parts();
        self.through.as_str() > date
            || (self.through == date && self.time.as_deref().is_some_and(|t| t > clock))
    }

    pub(crate) fn includes(&self, deadline: &Deadline) -> bool {
        let Some(r) = &deadline.repeat else {
            return false;
        };
        let (clock, _, date, _) = r.parts();
        self.contains(date, clock)
    }

    fn contains(&self, date: &str, clock: &str) -> bool {
        self.from.as_str() <= date
            && date <= self.through.as_str()
            && self.time.as_deref().is_none_or(|t| t == clock)
    }
}

/// First occurrence at or after a civil day. Jump by the calendar, so a week off
/// for a minute interval does not require thousands of zone conversions.
fn on_or_after(first: &Deadline, start: Date) -> Result<Deadline, TimeError> {
    let rule = first.repeat.as_ref().ok_or(TimeError::InvalidDeadline)?;
    let (clock, zone, date, weekday) = rule.parts();
    let date = parse_date(date)?;
    if start <= date {
        return Ok(first.clone());
    }
    let zone = named_zone(zone)?;
    let time = parse_time(clock)?;
    if let Repeat::Every {
        minutes, from, to, ..
    } = rule
    {
        let window = window(from.as_deref(), to.as_deref())?;
        let mut at = if let Some(w) = window {
            // The window can wrap into this day from yesterday.
            add_days(start, -1)?.to_datetime(w.start)
        } else {
            let days = date
                .until(start)
                .map_err(|_| TimeError::OutOfRange)?
                .get_days();
            let distance = i64::from(days) * 1440 - i64::from(minute_of_day(time));
            let step = i64::from(*minutes);
            let steps = (distance + step - 1) / step;
            date.to_datetime(time)
                .checked_add((steps * step).minutes())
                .map_err(|_| TimeError::OutOfRange)?
        };
        while at.date() < start {
            at = every_step(at, *minutes, window)?;
        }
        return every_deadline(at, &zone, *minutes, from.as_deref().zip(to.as_deref()));
    }
    let day = if let Some(weekday) = weekday {
        add_days(
            start,
            i64::from((weekday.index() - start.weekday().to_monday_zero_offset()).rem_euclid(7)),
        )?
    } else {
        start
    };
    let next = repeated_deadline(day, time, &zone, weekday)?;
    match rule {
        Repeat::Weekdays { .. } => on_days(next, None),
        Repeat::Days { days, .. } => on_days(next, Some(days)),
        _ => Ok(next),
    }
}

/// Put back the remaining occurrences of one local day. Keep both sides
/// of a longer break and never replay an occurrence that already passed.
pub(crate) fn restore(
    first: &Deadline,
    skipped: &[Omission],
    now: &ClockSample,
    day: &str,
) -> Result<Option<(Vec<Omission>, Deadline)>, TimeError> {
    if !now.wall_trusted {
        return Err(TimeError::UntrustedClock);
    }
    let rule = first.repeat.as_ref().ok_or(TimeError::InvalidDeadline)?;
    let today = timestamp(now.unix_ms)?
        .to_zoned(named_zone(rule.parts().1)?)
        .date();
    let target = day_on_or_after(day, today, today)?;
    if target < today {
        return Err(TimeError::InvalidDay);
    }
    let date = target.to_string();
    let mut remaining = Vec::new();
    let mut found = false;
    for skip in skipped {
        if skip.from > date || skip.through < date {
            remaining.push(skip.clone());
            continue;
        }
        found = true;
        if skip.from < date {
            remaining.push(Omission {
                through: add_days(target, -1)?.to_string(),
                ..skip.clone()
            });
        }
        if skip.through > date {
            remaining.push(Omission {
                from: add_days(target, 1)?.to_string(),
                ..skip.clone()
            });
        }
    }
    if !found {
        return Ok(None);
    }
    // Keep the ordinary series independent of the day being restored. A
    // later request can bring back an earlier day. Jump to today first so
    // a long break in a minute interval can't exhaust next_ahead's steps.
    let mut ordinary = on_or_after(first, today)?;
    if ordinary.unix_ms <= now.unix_ms {
        ordinary = next_ahead(&ordinary, now)?.ok_or(TimeError::InvalidDeadline)?;
    }
    let mut first_back = on_or_after(&ordinary, target)?;
    while let Some(r) = &first_back.repeat {
        if r.parts().2 != date {
            break;
        }
        if first_back.unix_ms > now.unix_ms && skipped.iter().any(|s| s.includes(&first_back)) {
            return Ok(Some((remaining, ordinary)));
        }
        first_back = advance(&first_back)?.ok_or(TimeError::InvalidDeadline)?;
    }
    Ok(None)
}

pub(crate) fn allowed(mut next: Deadline, skips: &[Omission]) -> Result<Deadline, TimeError> {
    while let Some(skip) = skips.iter().find(|s| s.includes(&next)) {
        next = if skip.time.is_some() {
            advance(&next)?.ok_or(TimeError::InvalidDeadline)?
        } else {
            on_or_after(&next, add_days(parse_date(&skip.through)?, 1)?)?
        };
    }
    Ok(next)
}
