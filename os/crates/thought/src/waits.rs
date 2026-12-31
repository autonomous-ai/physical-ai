//! What the thinking waits for. It sees, hears and feels all the time without its model, and asks it only to understand something new or to decide about
//! something it was waiting for (the product owner, 30 December, #13196). What is always such a thing is [`crate::weigh::always`]'s; the rest a thought says itself, on
//! its record's line `waits for:`, by the names it is given there. Each stands by itself until it has come and a whole thought was told, or until
//! a thought says "no more" of it: another that is about something else forgets none.
//!
//! Its hours are for what does *not* happen ("at 17:50 whether they are back"), and its minutes for when it looks up though nothing came. The words of an
//! hour are told back to it and begin nothing: no model's wording ever does. **Its own wish** is the same for minutes: "again in 10, what is in the box" says what
//! for, stands whatever comes between, and is told when it is time; another stands beside it if it comes sooner. Wiped by the next thought, as it was, it came to one twice in an
//! hour of 89 thoughts (Light and Mood 2 on #13331, 31 December). Minutes that say nothing more are only the longest it stays without a thought.
use pai_mind::now::for_how_long;
use pai_msgs::WorldEventKind;
use serde_json::{Value, json};

/// Each by the name the record gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum On {
    Another,
    Call,
    Talk,
    Laughter,
    Eats,
    Stretch,
    Air,
    Light,
    Music,
    Thing,
    Room,
}

/// `os/deploy/robots/lamp/thought/record.md` lists them in this order.
pub const NAMES: [(&str, On); 11] = [
    ("another person", On::Another),
    ("their call", On::Call),
    ("their talk", On::Talk),
    ("laughter", On::Laughter),
    ("food or drink", On::Eats),
    ("a stretch", On::Stretch),
    ("the air", On::Air),
    ("the light", On::Light),
    ("music", On::Music),
    // One that is moved, gone, lit or open now, by a look. One that wasn't there before is new here, and comes whether it is waited for or not.
    ("a thing that moves", On::Thing),
    ("the room", On::Room),
];

impl On {
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(_, on)| *on == self)
            .map_or("", |(name, _)| name)
    }

    pub fn named(name: &str) -> Option<Self> {
        NAMES
            .iter()
            .find(|(one, _)| *one == name)
            .map(|(_, on)| *on)
    }

    /// What an event of the world is the coming of.
    pub fn of(kind: WorldEventKind) -> Option<Self> {
        match kind {
            WorldEventKind::FaceCame => Some(Self::Another),
            WorldEventKind::Laughed => Some(Self::Laughter),
            _ => None,
        }
    }

    /// What of `world/state` it is held against, part by part, null where nobody can tell just now. None for one that comes as an event or a line.
    fn stands(self, world: &Value) -> Vec<Value> {
        let known = |value: &Value| match value.as_str() {
            Some("unknown") => Value::Null,
            _ => value.clone(),
        };
        let more = &world["signals"]["desk"]["seen_more"];
        // Of somebody who is seen, no yawn yet is known as well.
        let last = |at: &Value| match more.is_object() {
            true => json!(at.as_u64().unwrap_or(0)),
            false => Value::Null,
        };
        let (heard, light) = (&world["heard"], &world["self"]["light"]);
        match self {
            Self::Eats => vec![more["drank_times"].clone(), more["ate_times"].clone()],
            Self::Stretch => vec![last(&more["yawned_us"]), last(&more["stretched_us"])],
            Self::Air => vec![known(&world["air"]["feel"]), known(&world["air"]["dust"])],
            Self::Light => vec![
                world["seen"]["light"]["dark"].clone(),
                // While the lamp shows a light of its own over theirs, nobody can tell how theirs is.
                match light["whose"].as_str() {
                    Some("person") => json!([light["on"], light["colour"], light["level"]]),
                    _ => Value::Null,
                },
            ],
            Self::Music if heard["music_playing_s"].is_u64() => vec![json!(true)],
            Self::Music if heard["music_stopped_ms_ago"].is_u64() => vec![json!(false)],
            Self::Music => vec![Value::Null],
            Self::Room => vec![known(&world["room"])],
            Self::Another | Self::Call | Self::Talk | Self::Laughter | Self::Thing => vec![],
        }
    }

    /// Whether a part that `was` so and `is` so now has come: only more is more and only later is later.
    fn is_come(self, was: &Value, is: &Value) -> bool {
        if is.is_null() {
            return false;
        }
        match self {
            // The first music there is comes, too: before it nobody can tell that there was none.
            Self::Music => *is != json!(was == true),
            _ if was.is_null() => false,
            Self::Eats | Self::Stretch => is.as_u64() > was.as_u64(),
            _ => is != was,
        }
    }
}

/// The line `waits for:` as it is written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub names: Vec<On>,
    /// After how many minutes it looks up by itself.
    pub again: Option<u32>,
    /// What for, in its own words.
    pub again_for: Option<String>,
    /// A minute of the day, and what about it.
    pub hours: Vec<(u16, String)>,
    pub over: Vec<On>,
    /// The minutes of the hours it wants no more.
    pub hours_over: Vec<u16>,
    /// What else it wants no more, in its own words: one of its wishes, if it is one.
    pub wishes_over: Vec<String>,
}

/// Reads it. What is none of its parts is passed over: a name nobody gave it is nothing that could come.
pub fn read(line: &str) -> Said {
    let mut said = Said::default();
    let line = line.trim().trim_matches(['"', '*', '.']);
    // Where the hour just read begins: a comma or an "and" in its words ends none of them.
    let mut hour_from = None;
    // The same for what the minutes just read are for.
    let mut wish_from: Option<(usize, bool)> = None;
    for part in line
        .split([';', ','])
        .flat_map(|part| part.split(". "))
        .flat_map(|part| part.split(" and "))
    {
        let part = part.trim_matches(|c: char| c.is_whitespace() || "\"'.()*".contains(c));
        if part.is_empty() {
            continue;
        }
        let from = part.as_ptr() as usize - line.as_ptr() as usize;
        let of_an_hour = hour_from.take().filter(|at| !line[*at..from].contains(';'));
        let of_a_wish = wish_from
            .take()
            .filter(|(at, _)| !line[*at..from].contains(';'));
        let small = part.to_lowercase();
        if let Some(rest) = (small.strip_prefix("again in ")).or(small.strip_prefix("again after "))
        {
            said.again = minutes(rest);
            said.again_for = None;
            // "Again in 10 whether the box is open", with no comma.
            let begun = small.find(" whether ").filter(|_| part.is_ascii());
            if said.again.is_some() {
                said.again_for = begun.map(|at| part[at + 1..].to_owned());
                wish_from = Some(begun.map_or((from, false), |at| (from + at + 1, true)));
            }
        } else if let Some(name) = small.strip_prefix("no more ") {
            said.over.extend(On::named(name));
            let name = name.strip_prefix("at ").unwrap_or(name);
            let over = hour(&format!("at {name}"));
            match over {
                Some((minute, _)) => said.hours_over.push(minute),
                None if On::named(name).is_none() => said.wishes_over.push(name.to_owned()),
                None => {}
            }
        } else if let Some(hour) = hour(part) {
            said.hours.push(hour);
            hour_from = Some(from);
        } else if let Some(on) = On::named(&small) {
            if !said.names.contains(&on) {
                said.names.push(on);
            }
        } else if let Some(at) = of_an_hour
            && let Some(whole) = hour(&line[at..from + part.len()])
            && let Some(last) = said.hours.last_mut()
        {
            *last = whole;
            hour_from = Some(at);
        } else if let Some((at, begun)) = of_a_wish {
            let at = if begun { at } else { from };
            said.again_for = Some(line[at..from + part.len()].to_owned());
            wish_from = Some((at, true));
        }
    }
    said
}

/// A number as it writes one: "10", "1.5", "ten", "forty five".
fn number(words: &[&str]) -> Option<(f64, usize)> {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    let small = |word: &&str| SMALL.iter().position(|one| one == word);
    let first = words.first()?;
    if let Some(tens) = TENS.iter().position(|one| one == first) {
        let ones = (words.get(1).and_then(small)).filter(|ones| (1..10).contains(ones));
        let number = (tens + 2) * 10 + ones.unwrap_or(0);
        return Some((number as f64, 1 + usize::from(ones.is_some())));
    }
    let number = (first.parse::<f64>().ok()).or_else(|| small(first).map(|n| n as f64))?;
    number.is_finite().then_some((number, 1))
}

/// "10", "ten minutes", "half an hour", "2 hours", "about 5", "5-10": it writes them all (Quiet 2, 30 December). Of two the sooner; a number alone is minutes.
fn minutes(text: &str) -> Option<u32> {
    // "15min" and "5-10" are two words each.
    let mut apart = String::new();
    let mut last = ' ';
    for c in text.chars() {
        let c = if c.is_alphanumeric() || c == '.' {
            c
        } else {
            ' '
        };
        if last.is_ascii_digit() && c.is_alphabetic() {
            apart.push(' ');
        }
        apart.push(c);
        last = c;
    }
    let words: Vec<&str> = (apart.split_whitespace())
        .map(|word| word.trim_end_matches('.'))
        .skip_while(|word| {
            ["about", "around", "maybe", "perhaps", "some", "the", "next"].contains(word)
        })
        .collect();
    let (number, rest) = match *words.first()? {
        "half" => (Some(0.5), &words[1..]),
        "quarter" => (Some(0.25), &words[1..]),
        "a" | "an" => match *words.get(1)? {
            "half" => (Some(0.5), &words[2..]),
            "quarter" => (Some(0.25), &words[2..]),
            // "A while" is no time.
            "hour" | "minute" | "min" | "second" | "day" | "week" => (Some(1.0), &words[1..]),
            _ => (None, &words[1..]),
        },
        _ => match number(&words) {
            Some((number, n)) => (Some(number), &words[n..]),
            None => (None, &words[1..]),
        },
    };
    let unit = rest.iter().enumerate().find(|(n, word)| {
        let passed = ["to", "or", "so", "more", "of", "a", "an"].contains(word);
        !passed && self::number(&rest[*n..]).is_none()
    });
    let (number, part) = (number?, number.is_some_and(|n| n < 1.0));
    let each = match unit.map(|(_, word)| *word) {
        Some("h" | "hr" | "hrs" | "hour" | "hours") => 60.0,
        Some("s" | "sec" | "secs" | "second" | "seconds") => 1.0 / 60.0,
        Some("d" | "day" | "days") => DAY_MIN as f64,
        Some("week" | "weeks") => 7.0 * DAY_MIN as f64,
        Some("quarters") => 15.0,
        Some("m" | "min" | "mins" | "minute" | "minutes") => 1.0,
        // "Again in 10, if they aren't back": but half of nothing is no time.
        _ if part => return None,
        _ => 1.0,
    };
    let minutes = number * each;
    // Not past a day, which it can't mean.
    (minutes > 0.0 && minutes <= DAY_MIN as f64).then(|| minutes.ceil() as u32)
}

/// "at 17:50 whether they are back".
fn hour(part: &str) -> Option<(u16, String)> {
    let rest = part.strip_prefix("at ").or(part.strip_prefix("At "))?;
    let (clock, about) = rest.split_once(' ').unwrap_or((rest, ""));
    let (hour, minute) = clock.split_once(':')?;
    let (hour, minute): (u16, u16) = (hour.parse().ok()?, minute.parse().ok()?);
    let about = about.trim();
    // "Pm" may stand before a comma.
    let half = about.split(|c: char| !c.is_alphabetic()).next();
    let half = half.unwrap_or_default().to_lowercase();
    let hour = match hour {
        1..=11 if half == "pm" => hour + 12,
        12 if half == "am" => 0,
        hour => hour,
    };
    (hour < 24 && minute < 60).then(|| (hour * 60 + minute, about.to_owned()))
}

#[derive(Clone, Debug, PartialEq)]
struct Wait {
    on: On,
    since_us: u64,
    /// How it stood for the last whole thought that was told, or when that could last be told ([`On::stands`]).
    stood: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq)]
struct Hour {
    due_us: u64,
    minute: u16,
    about: String,
}

/// Something it wants to look up for by itself, in its own words.
#[derive(Clone, Debug, PartialEq)]
struct Wish {
    due_us: u64,
    about: String,
}

/// All of them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Waits {
    each: Vec<Wait>,
    hours: Vec<Hour>,
    wishes: Vec<Wish>,
    /// When it looks up by itself at the latest, and after how many minutes it last said it would.
    again_us: Option<u64>,
    minutes: Option<u32>,
}

/// What of it a thought was begun with, to be let go once that is whole.
#[derive(Clone, Debug, Default)]
pub struct Came {
    pub on: Vec<On>,
    /// Up to when its hours were over.
    now_us: u64,
}

/// As many of its hours as it may keep: the first to come.
const HOURS_MOST: usize = 8;
const DAY_MIN: u64 = 24 * 60;

impl Waits {
    pub fn on(&self, on: On) -> bool {
        self.each.iter().any(|wait| wait.on == on)
    }

    /// What has come: of what the world holds by itself, of the rest where `came` says so.
    pub fn come(&self, world: &Value, came: impl Fn(On) -> bool) -> Vec<On> {
        let comes = |wait: &&Wait| match wait.on {
            On::Another | On::Call | On::Talk | On::Laughter | On::Thing => came(wait.on),
            on => {
                let is = on.stands(world);
                let mut parts = wait.stood.iter().zip(&is);
                parts.any(|(was, is)| on.is_come(was, is))
            }
        };
        self.each.iter().filter(comes).map(|wait| wait.on).collect()
    }

    /// The world as it is now, at each look. What nobody could tell before stands as it is first known, and a count that begins anew, as they sat down again, from there.
    pub fn sees(&mut self, world: &Value) {
        for wait in &mut self.each {
            for (was, is) in wait.stood.iter_mut().zip(wait.on.stands(world)) {
                let anew = wait.on == On::Eats && !is.is_null() && is.as_u64() < was.as_u64();
                if anew || was.is_null() && wait.on != On::Music {
                    *was = is;
                }
            }
        }
    }

    pub fn an_hour_is_due(&self, now_us: u64) -> bool {
        self.hours.iter().any(|hour| hour.due_us <= now_us)
    }

    pub fn looks_up(&self, now_us: u64) -> bool {
        self.again_us.is_some_and(|at| at <= now_us)
            || self.wishes.iter().any(|wish| wish.due_us <= now_us)
    }

    /// What a thought that begins now is told of, by [`Self::come`].
    pub fn begins(&self, on: Vec<On>, now_us: u64) -> Came {
        Came { on, now_us }
    }

    /// The thought that `came` with it and was given `world` is whole, at `now_us` and the local minute `clock`: what had come has been told, and is waited for no more unless
    /// `said` names it anew.
    pub fn told(
        &mut self,
        came: &Came,
        said: Said,
        world: &Value,
        clock: Option<u16>,
        now_us: u64,
    ) {
        self.each
            .retain(|wait| !came.on.contains(&wait.on) && !said.over.contains(&wait.on));
        self.hours.retain(|hour| hour.due_us > came.now_us);
        let over = &said.hours_over;
        self.hours.retain(|hour| !over.contains(&hour.minute));
        self.wishes.retain(|wish| wish.due_us > came.now_us);
        let over = &said.wishes_over;
        self.wishes
            .retain(|wish| !over.iter().any(|over| same_words(over, &wish.about)));
        // One stands if it comes sooner than those that do. Told that its wish stands, it writes it down once more in 26 of 30 thoughts, seven seconds later and in
        // other words (print 4702): that comes later, and is none. A look tells all that stands, and what it still wonders about it writes again behind it.
        let wish = said.again_for.zip(said.again);
        if let Some((about, minutes)) = wish.clone() {
            let due_us = now_us + u64::from(minutes) * 60_000_000;
            if self.wishes.iter().all(|wish| due_us < wish.due_us) {
                self.wishes.retain(|wish| !same_words(&about, &wish.about));
                self.wishes.insert(0, Wish { due_us, about });
                self.wishes.truncate(HOURS_MOST);
            }
        }
        for on in said.names {
            if !self.on(on) {
                self.each.push(Wait {
                    on,
                    since_us: now_us,
                    stood: vec![],
                });
            }
        }
        for wait in &mut self.each {
            let is = wait.on.stands(world);
            wait.stood.resize(is.len(), Value::Null);
            for (was, is) in wait.stood.iter_mut().zip(is) {
                if !is.is_null() {
                    *was = is;
                }
            }
        }
        if let Some(clock) = clock {
            for (minute, about) in said.hours {
                let left = (DAY_MIN + u64::from(minute) - u64::from(clock)) % DAY_MIN;
                // One that has just gone by, within the hour, is no wish for tomorrow. In the evening "at 08:00" is.
                if left == 0 || left > DAY_MIN - 60 {
                    continue;
                }
                self.hours.retain(|hour| hour.minute != minute);
                self.hours.push(Hour {
                    due_us: now_us + left * 60_000_000,
                    minute,
                    about,
                });
            }
            self.hours.sort_by_key(|hour| hour.due_us);
            self.hours.truncate(HOURS_MOST);
        }
        // Where it says none, or none that can be read, it is as long as it had said before: nothing else begins a thought in an empty room, and one badly written word would leave it
        // silent for good (Builder 3 on #13196, 30 December).
        // Where none ever said one it is an hour, the most that a time of its own was meant to be: an empty room is never silent for good (Radio and the PM there).
        // The minutes of a wish are that wish's alone: in a silent room it would else go on looking up as often as the kettle had needed.
        let again = said.again.filter(|_| wish.is_none());
        self.minutes = again.or(self.minutes).or(Some(60));
        let next = (self.minutes).map(|minutes| now_us + u64::from(minutes) * 60_000_000);
        // A time that it named stands until it has come, as its hours do: "again in 2" was put off by each thought about something else, a laugh or a hand, which knew nothing of it
        // (the PM on #13392, 1 January: whoever looks again in two minutes and does it after six isn't alive).
        let stands = self.again_us.filter(|at| *at > now_us);
        self.again_us = stands.into_iter().chain(next).min();
    }

    /// As it lies on disk over a new start of the program, its times by the wall's clock: none with nothing waited for.
    pub fn kept(&self, now_us: u64, wall_ms: u64) -> Option<Value> {
        if *self == Self::default() {
            return None;
        }
        let wall = |at_us: u64| {
            (wall_ms + at_us.saturating_sub(now_us) / 1_000)
                .saturating_sub(now_us.saturating_sub(at_us) / 1_000)
        };
        let each = |wait: &Wait| json!([wait.on.name(), wall(wait.since_us), wait.stood]);
        let hours = |hour: &Hour| json!([wall(hour.due_us), hour.minute, hour.about]);
        let wishes = |wish: &Wish| json!([wall(wish.due_us), wish.about]);
        Some(json!({
            "at_ms": wall_ms,
            "each": self.each.iter().map(each).collect::<Vec<_>>(),
            "hours": self.hours.iter().map(hours).collect::<Vec<_>>(),
            "wishes": self.wishes.iter().map(wishes).collect::<Vec<_>>(),
            "again_ms": self.again_us.map(wall),
            "minutes": self.minutes,
        }))
    }

    /// Taken up again as [`Self::kept`] wrote it, whatever of it can be read: an hour that went by meanwhile is due.
    pub fn taken_up(kept: &Value, now_us: u64, wall_ms: u64) -> Self {
        let us = |at: &Value| {
            let at_ms = at.as_u64()?;
            let ahead = now_us + at_ms.saturating_sub(wall_ms) * 1_000;
            Some(ahead.saturating_sub(wall_ms.saturating_sub(at_ms) * 1_000))
        };
        let list = |name: &str| kept[name].as_array().into_iter().flatten();
        let each = list("each").filter_map(|one| {
            let on = On::named(one[0].as_str()?)?;
            let mut stood = one[2].as_array().cloned().unwrap_or_default();
            stood.resize(on.stands(&Value::Null).len(), Value::Null);
            // A time of the clock before the whole lamp's start is later than any to come.
            if on == On::Stretch && stood.iter().any(|at| at.as_u64() > Some(now_us)) {
                stood.fill(Value::Null);
            }
            Some(Wait {
                on,
                since_us: us(&one[1])?,
                stood,
            })
        });
        let hours = list("hours").filter_map(|one| {
            Some(Hour {
                due_us: us(&one[0])?,
                minute: u16::try_from(one[1].as_u64()?)
                    .ok()
                    .filter(|at| u64::from(*at) < DAY_MIN)?,
                about: one[2].as_str()?.to_owned(),
            })
        });
        let wishes = list("wishes").filter_map(|one| {
            Some(Wish {
                due_us: us(&one[0])?,
                about: one[1].as_str()?.to_owned(),
            })
        });
        Self {
            each: each.collect(),
            hours: hours.take(HOURS_MOST).collect(),
            wishes: wishes.take(HOURS_MOST).collect(),
            again_us: us(&kept["again_ms"]),
            minutes: kept["minutes"].as_u64().and_then(|n| u32::try_from(n).ok()),
        }
    }

    /// The camera, the memory or a person took back what it knew: the words of its hours may be theirs.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    /// What it is told of it at each thought: what stands, and what has come or is due.
    pub fn words(&self, came: &[On], now_us: u64) -> String {
        let mut text = String::new();
        let names = |some: &mut dyn Iterator<Item = &Wait>| {
            some.map(|wait| {
                let long = for_how_long(now_us.saturating_sub(wait.since_us));
                format!("{}, for {long}", wait.on.name())
            })
            .collect::<Vec<_>>()
            .join("; ")
        };
        let has = names(&mut self.each.iter().filter(|wait| came.contains(&wait.on)));
        if !has.is_empty() {
            text.push_str(&format!("What you were waiting for has come: {has}.\n"));
        }
        for hour in self.hours.iter().filter(|hour| hour.due_us <= now_us) {
            text.push_str(&format!(
                "It is {}, and you had wanted to look then{}.\n",
                clock(hour.minute),
                about(&hour.about)
            ));
        }
        for wish in self.wishes.iter().filter(|wish| wish.due_us <= now_us) {
            text.push_str(&format!(
                "You had wanted to look up by now: {}.\n",
                wish.about
            ));
        }
        let still = names(&mut self.each.iter().filter(|wait| !came.contains(&wait.on)));
        if !still.is_empty() {
            text.push_str(&format!("You are still waiting for: {still}.\n"));
        }
        for hour in self.hours.iter().filter(|hour| hour.due_us > now_us) {
            text.push_str(&format!(
                "At {} you want to look{}.\n",
                clock(hour.minute),
                about(&hour.about)
            ));
        }
        for wish in self.wishes.iter().filter(|wish| wish.due_us > now_us) {
            text.push_str(&format!(
                "In {} you want to look up: {}.\n",
                for_how_long(wish.due_us - now_us),
                wish.about
            ));
        }
        text
    }
}

/// Whether both say the same but for how it is written.
fn same_words(one: &str, other: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        (text.split(|c: char| !c.is_alphanumeric()))
            .filter(|word| !word.is_empty())
            .map(str::to_lowercase)
            .collect()
    };
    words(one) == words(other)
}

fn clock(minute: u16) -> String {
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

fn about(words: &str) -> String {
    match words {
        "" => String::new(),
        words => format!(" {}", words.replace('"', "'").replace(['\n', '\r'], " ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MIN: u64 = 60_000_000;

    #[test]
    fn the_line_is_read_as_it_is_written() {
        let said = read("their call, the air; again in 10");
        assert_eq!(
            (said.names, said.again),
            (vec![On::Call, On::Air], Some(10))
        );
        let said = read(
            "\"Another person, music and the room; at 17:50 whether they are back; no more the air; again in 5 minutes\"",
        );
        assert_eq!(said.names, [On::Another, On::Music, On::Room]);
        assert_eq!((said.over, said.again), (vec![On::Air], Some(5)));
        assert_eq!(said.hours, [(17 * 60 + 50, "whether they are back".into())]);
        let said = read("Their call. Again in 10. At 17:50 the bus.");
        assert_eq!((said.names, said.again), (vec![On::Call], Some(10)));
        assert_eq!(said.hours, [(17 * 60 + 50, "the bus".into())]);
        // Its words are told back to it as it wrote them, and not to the first comma.
        for (line, about) in [
            (
                "at 17:50 whether the bread, the milk and the tea are there, the air; again in 10",
                "whether the bread, the milk and the tea are there",
            ),
            (
                "the air, at 17:50 whether both of them, or one, are back. Again in 10",
                "whether both of them, or one, are back",
            ),
            ("the air; at 17:50 the bus; the cat; again in 10", "the bus"),
            (
                "the air; at 5:50 pm, whether they are back, or one is; again in 10",
                "pm, whether they are back, or one is",
            ),
        ] {
            let said = read(line);
            assert_eq!((said.names, said.again), (vec![On::Air], Some(10)));
            assert_eq!(said.hours, [(17 * 60 + 50, about.into())], "{line}");
        }
        for none in [
            "",
            "nothing",
            "the cat; at 25:00 the bus; again in soon; again in 0",
        ] {
            assert_eq!(read(none), Said::default(), "{none}");
        }
    }

    #[test]
    fn a_time_in_words_is_read_too() {
        for (text, is) in [
            ("again in ten minutes", Some(10)),
            ("again in half an hour", Some(30)),
            ("again in a quarter of an hour", Some(15)),
            ("again in 2 hours", Some(120)),
            ("again in an hour", Some(60)),
            ("again in a minute", Some(1)),
            ("again in 30 seconds", Some(1)),
            ("again in about 5", Some(5)),
            ("again in 5-10", Some(5)),
            ("again in 5 to 10 minutes", Some(5)),
            ("again in 10 or so", Some(10)),
            ("again in 10 if nobody has come", Some(10)),
            ("again in 15min", Some(15)),
            ("again in 90 seconds", Some(2)),
            ("again in 1.5 hours", Some(90)),
            ("again in 1h", Some(60)),
            ("again in forty-five minutes", Some(45)),
            ("again in three quarters of an hour", Some(45)),
            ("again in half a minute", Some(1)),
            ("again in ten", Some(10)),
            ("again in a few minutes", None),
            ("again in a day", Some(1440)),
            ("again in 2 days", None),
            ("again in 1 week", None),
            ("again in the morning", None),
            ("again in -5", Some(5)),
            ("again in NaN minutes", None),
            ("again in 5", Some(5)),
            ("again in a while", None),
            ("again in 0", None),
            ("again in soon", None),
            ("again in 99999 hours", None),
        ] {
            assert_eq!(read(text).again, is, "{text}");
        }
    }

    #[test]
    fn its_minutes_say_what_for() {
        for (line, about) in [
            ("their call; again in 10", None),
            (
                "their call; again in 10, what is in the box",
                Some("what is in the box"),
            ),
            (
                "again in 10, What's in the box, and who put it there; the air",
                Some("What's in the box, and who put it there"),
            ),
            (
                "again in ten minutes, whether the bread and the milk are there",
                Some("whether the bread and the milk are there"),
            ),
            (
                "again in 10 whether they are back, or one is; the air",
                Some("whether they are back, or one is"),
            ),
            // A name is one of those, wherever it stands, and an hour is an hour.
            ("again in 10, the air", None),
            ("again in 10, at 17:50 whether they are back", None),
            ("again in 10, no more music", None),
            ("again in 10; what is in the box", None),
            ("again in a while, what is in the box", None),
        ] {
            let said = read(line);
            assert_eq!(said.again_for.as_deref(), about, "{line}");
        }
        let said = read("no more what is in the box; no more music; no more 17:50");
        assert_eq!(said.wishes_over, ["what is in the box"]);
        assert_eq!(
            (said.over, said.hours_over),
            (vec![On::Music], vec![17 * 60 + 50])
        );
    }

    /// It wondered what is in the box. Then a cup is moved, somebody laughs and a door goes, each is a thought of its own, and each writes the box down once more, in its own
    /// words: the box still comes when it is time, once, and is told in the first words it had for it. The kettle that boils sooner comes sooner; whether they are back in
    /// an hour is asked again behind the box.
    #[test]
    fn its_own_wish_stands_until_it_has_come() {
        let (mut waits, world) = (Waits::default(), json!({}));
        let thinks = |waits: &mut Waits, at: u64, line: &str| {
            let came = waits.begins(vec![], at * MIN);
            waits.told(&came, read(line), &world, None, at * MIN);
        };
        thinks(&mut waits, 0, "the air; again in 10, what is in the box");
        for (at, line) in [
            (1, "again in 5"),
            (2, "again in 10, what they put into that box"),
            (3, "again in 30, What is in the box?"),
            (4, "nothing; again in 60, whether they are back"),
            (5, "again in 2, the kettle"),
            (6, "again in 2, whether the kettle boils"),
        ] {
            thinks(&mut waits, at, line);
        }
        let both = "In 1 min you want to look up: the kettle.\nIn 4 min you want to look up: what is in the box.\n";
        assert_eq!(told_of_it(&waits, 6 * MIN), both);
        assert!(!waits.looks_up(7 * MIN - 1) && waits.looks_up(7 * MIN));
        thinks(&mut waits, 7, "nothing");
        assert!(!waits.looks_up(10 * MIN - 1) && waits.looks_up(10 * MIN));
        let due = "You had wanted to look up by now: what is in the box.\n";
        assert_eq!(told_of_it(&waits, 10 * MIN), due);
        // One that had begun before it was time doesn't take it along; the one that was told of it does, and what it still wonders about stands from then on.
        let mut early = waits.clone();
        let came = early.begins(vec![], 9 * MIN);
        early.told(&came, Said::default(), &world, None, 11 * MIN);
        assert!(early.looks_up(11 * MIN));
        let line = "again in 50, whether they are back";
        let came = waits.begins(vec![], 10 * MIN);
        waits.told(&came, read(line), &world, None, 11 * MIN);
        let back = "In 49 min you want to look up: whether they are back.\n";
        assert_eq!(told_of_it(&waits, 12 * MIN), back);
        // Sooner than it had wanted, it is the same one; and over for it, by its own word, with another beside it.
        thinks(&mut waits, 12, "again in 9, whether they are back");
        let sooner = back.replace("49", "8");
        assert_eq!(told_of_it(&waits, 13 * MIN), sooner);
        let line = "again in 2, the noise in the hall; no more whether they are back";
        thinks(&mut waits, 13, line);
        let hall = "In 1 min you want to look up: the noise in the hall.\n";
        assert_eq!(told_of_it(&waits, 14 * MIN), hall);
        // Kept over a new start.
        let kept = waits.kept(14 * MIN, 1_000_000_000).unwrap();
        let again = Waits::taken_up(&kept, 114 * MIN, 1_000_000_000);
        assert!(!again.looks_up(114 * MIN + MIN / 2) && again.looks_up(115 * MIN));
        assert_eq!(told_of_it(&again, 114 * MIN), hall);
        waits.forget();
        assert_eq!(waits.words(&[], 14 * MIN), "");
    }

    /// The lines of what it is told that are about a wish of its own.
    fn told_of_it(waits: &Waits, now_us: u64) -> String {
        let told = waits.words(&[], now_us);
        (told.split_inclusive('\n'))
            .filter(|line| line.contains("look up"))
            .collect()
    }

    /// The names the program knows are the ones the record gives, each once and in that order.
    #[test]
    fn the_record_gives_the_names_it_knows() {
        let record = include_str!("../../../deploy/robots/lamp/thought/record.md");
        let line = (record.lines()).find(|line| line.starts_with("waits for: ..."));
        let names = NAMES.map(|(name, _)| name).join(", ");
        assert!(
            line.unwrap()
                .contains(&format!("by these names: {names}. "))
        );
        for (name, on) in NAMES {
            assert_eq!((On::named(name), on.name()), (Some(on), name));
        }
    }

    /// They will be back in ten minutes, and a hand on its head two minutes later begins a thought that is about the hand: it says nothing of the ten minutes, and they stand.
    #[test]
    fn a_thought_about_something_else_forgets_none() {
        let (mut waits, world) = (Waits::default(), json!({"room": "quiet"}));
        let none = Came::default();
        let first = read("the room; at 15:10 whether they are back; again in 30");
        waits.told(&none, first, &world, Some(15 * 60), 0);
        waits.told(
            &none,
            read("nothing; again in 5"),
            &world,
            Some(15 * 60 + 2),
            2 * MIN,
        );
        assert!(
            waits.on(On::Room) && !waits.an_hour_is_due(9 * MIN) && waits.an_hour_is_due(10 * MIN)
        );
        assert!(!waits.looks_up(6 * MIN) && waits.looks_up(7 * MIN));
        // Nor is that put off by a longer one, or by one that names none: it looks up when it had said it would, and only then as long after as it says by then.
        for (line, next) in [("nothing; again in 20", 27), ("nothing", 12)] {
            let mut later = waits.clone();
            later.told(&none, read(line), &world, None, 6 * MIN);
            assert!(
                !later.looks_up(6 * MIN) && later.looks_up(7 * MIN),
                "{line}"
            );
            later.told(&none, read(line), &world, None, 7 * MIN);
            let (before, then) = (next * MIN - 1, next * MIN);
            assert!(!later.looks_up(before) && later.looks_up(then), "{line}");
        }
        // One that names no time looks up again after as long as the one before.
        let mut silent = waits.clone();
        silent.told(&none, read("again in a while"), &world, None, 7 * MIN);
        assert!(!silent.looks_up(11 * MIN) && silent.looks_up(12 * MIN));
        let told = waits.words(&[], 10 * MIN);
        assert!(
            told.contains("It is 15:10, and you had wanted to look then whether they are back.\n"),
            "{told}"
        );
        assert!(
            told.contains("You are still waiting for: the room, for 10 min.\n"),
            "{told}"
        );
        // The thought that was told of it is whole; one that began before the hour lets it stand.
        let mut early = waits.clone();
        early.told(
            &waits.begins(vec![], 9 * MIN),
            Said::default(),
            &world,
            None,
            11 * MIN,
        );
        assert!(early.an_hour_is_due(11 * MIN));
        waits.told(
            &waits.begins(vec![], 10 * MIN),
            Said::default(),
            &world,
            None,
            11 * MIN,
        );
        assert!(!waits.an_hour_is_due(60 * MIN));
    }

    /// It comes once it is other than the last thought was told, and is over with that; what creeps adds up, and what comes while it thinks isn't lost.
    #[test]
    fn what_it_waits_for_comes_once() {
        let air = |feel: &str| json!({"air": {"feel": feel}});
        let mut waits = Waits::default();
        waits.told(
            &Came::default(),
            read("the air, laughter"),
            &air("fresh"),
            None,
            0,
        );
        assert_eq!(waits.come(&air("fresh"), |_| false), []);
        assert_eq!(
            waits.come(&air("fresh"), |on| on == On::Laughter),
            [On::Laughter]
        );
        assert_eq!(waits.come(&air("stuffy"), |_| false), [On::Air]);
        // A thought that began in fresh air, whatever its end sees.
        waits.told(&Came::default(), Said::default(), &air("fresh"), None, MIN);
        assert_eq!(waits.come(&air("stuffy"), |_| false), [On::Air]);
        let came = waits.begins(vec![On::Air], MIN);
        waits.told(&came, Said::default(), &air("stuffy"), None, MIN);
        assert_eq!(waits.come(&air("fresh"), |_| true), [On::Laughter]);
        waits.told(
            &Came::default(),
            read("no more laughter; the air"),
            &air("stuffy"),
            None,
            MIN,
        );
        assert_eq!(waits.come(&air("fresh"), |_| true), [On::Air]);
    }

    /// It waits for `line`, having been told the first of `worlds`. Of what it sees behind that only the last is a coming.
    fn only_the_last_comes(line: &str, worlds: &[Value]) {
        let mut waits = Waits::default();
        waits.told(&Came::default(), read(line), &worlds[0], None, 0);
        for (n, world) in worlds.iter().enumerate().skip(1) {
            waits.sees(world);
            let comes = !waits.come(world, |_| false).is_empty();
            assert_eq!(comes, n + 1 == worlds.len(), "{line}: {n}, {world}");
        }
    }

    /// Nobody can tell for a while, or they sit down anew: nothing of that has come. More, later, or other than it was last known has.
    #[test]
    fn what_nobody_can_tell_has_not_come() {
        let no = || json!({});
        let desk = |more: Value| json!({"signals": {"desk": {"seen_more": more}}});
        let ate = |n: u32| desk(json!({"drank_times": n, "ate_times": 0}));
        only_the_last_comes("food or drink", &[ate(2), no(), ate(2), ate(0), ate(1)]);
        only_the_last_comes("food or drink", &[no(), ate(0), no(), ate(1)]);
        let at = |at: Option<u64>| desk(json!({"yawned_us": at}));
        let (none, first, later) = (at(None), at(Some(5)), at(Some(9)));
        let seen = [first.clone(), no(), none.clone(), first.clone(), later];
        only_the_last_comes("a stretch", &seen);
        only_the_last_comes("a stretch", &[none, no(), first]);
        let air = |feel: &str| json!({"air": {"feel": feel}});
        let seen = ["fresh", "unknown", "fresh", "stuffy"].map(air);
        only_the_last_comes("the air", &seen);
        only_the_last_comes("the air", &["unknown", "fresh", "stuffy"].map(air));
        let room = |room: &str| json!({"room": room});
        let seen = ["quiet", "unknown", "quiet", "busy"].map(room);
        only_the_last_comes("the room", &seen);
        let dark = |dark: bool| json!({"seen": {"light": {"dark": dark}}});
        let seen = [dark(false), no(), dark(false), dark(true)];
        only_the_last_comes("the light", &seen);
        let lit = |whose: &str, n: u32| json!({"self": {"light": {"whose": whose, "level": n}}});
        let theirs = |n: u32| lit("person", n);
        let seen = [lit("lamp", 3), lit("skill", 5), theirs(5), theirs(9)];
        only_the_last_comes("the light", &seen);
        let seen = [theirs(5), lit("lamp", 3), theirs(5), theirs(9)];
        only_the_last_comes("the light", &seen);
        let plays = || json!({"heard": {"music_playing_s": 12}});
        let over = json!({"heard": {"music_stopped_ms_ago": 5}});
        only_the_last_comes("music", &[no(), no(), plays()]);
        only_the_last_comes("music", &[plays(), no(), plays(), over]);
    }

    /// A whole thought about something else, begun while nobody could tell how the air was, forgets nothing of it.
    #[test]
    fn it_stands_as_it_was_last_known() {
        let air = |feel: &str| json!({"air": {"feel": feel}});
        let (mut waits, none) = (Waits::default(), Came::default());
        waits.told(&none, read("the air"), &air("fresh"), None, 0);
        waits.told(&none, Said::default(), &json!({}), None, MIN);
        assert!(waits.come(&air("fresh"), |_| false).is_empty());
        assert_eq!(waits.come(&air("stuffy"), |_| false), [On::Air]);
        // Nor is it their light that has come, once the lamp's own glow is over: a feeling, an act or a skill has it show another some forty times an hour.
        let lit = |whose: &str, n: u32| json!({"self": {"light": {"whose": whose, "level": n}}});
        waits.told(&none, read("the light"), &lit("person", 5), None, 2 * MIN);
        waits.told(&none, Said::default(), &lit("mood", 3), None, 3 * MIN);
        waits.sees(&lit("person", 5));
        assert!(waits.come(&lit("person", 5), |_| false).is_empty());
        assert_eq!(waits.come(&lit("person", 9), |_| false), [On::Light]);
    }

    /// They are back at 17:40, so nobody need look at 17:50 any more: that hour alone is over.
    #[test]
    fn an_hour_is_ended_by_its_time() {
        let (mut waits, world, none) = (Waits::default(), json!({}), Came::default());
        let first = read("at 17:50 whether they are back; at 18:10 the bus");
        waits.told(&none, first, &world, Some(17 * 60 + 30), 0);
        let over = read("no more at 17:50 whether they are back");
        assert_eq!(over.hours_over, [17 * 60 + 50]);
        assert_eq!(read("No more 17:50"), over);
        waits.told(&none, over, &world, Some(17 * 60 + 40), 10 * MIN);
        assert!(!waits.an_hour_is_due(39 * MIN) && waits.an_hour_is_due(40 * MIN));
    }

    /// Over a new start, and a start of the whole lamp, whose own clock begins at nothing: what stood stands, and an hour that went by meanwhile is due.
    #[test]
    fn it_is_taken_up_again_after_a_new_start() {
        let (mut waits, world, wall_ms) = (
            Waits::default(),
            json!({"room": "quiet"}),
            1_800_000_000_000,
        );
        assert_eq!(waits.kept(5, wall_ms), None);
        let line = read("the room; at 15:10 whether they are back; again in 30");
        waits.told(&Came::default(), line, &world, Some(15 * 60), 100 * MIN);
        let kept = waits.kept(102 * MIN, wall_ms).unwrap();
        let again = Waits::taken_up(&kept, 7 * MIN, wall_ms + 3 * 60_000);
        assert_eq!(again.come(&json!({"room": "busy"}), |_| false), [On::Room]);
        assert!(again.come(&world, |_| false).is_empty());
        assert!(!again.an_hour_is_due(12 * MIN - 1) && again.an_hour_is_due(12 * MIN));
        assert!(!again.looks_up(32 * MIN - 1) && again.looks_up(32 * MIN));
        let late = Waits::taken_up(&kept, 7 * MIN, wall_ms + 60 * 60_000);
        assert!(late.an_hour_is_due(7 * MIN) && late.looks_up(7 * MIN));
        assert_eq!(
            Waits::taken_up(&json!({"each": [["the cat", 1, 2], 5], "hours": 3}), 1, 1),
            Waits::default()
        );
    }

    #[test]
    fn an_hour_of_the_morning_is_said_in_the_evening() {
        let mut waits = Waits::default();
        let line = read("at 08:00 whether they come in; at 9:30 pm the light");
        waits.told(&Came::default(), line, &json!({}), Some(18 * 60 + 40), 0);
        assert!(!waits.an_hour_is_due(170 * MIN - 1) && waits.an_hour_is_due(170 * MIN));
        let evening = waits.begins(vec![], 170 * MIN);
        waits.told(&evening, Said::default(), &json!({}), None, 171 * MIN);
        assert!(!waits.an_hour_is_due(800 * MIN - 1) && waits.an_hour_is_due(800 * MIN));
    }

    #[test]
    fn an_hour_that_has_just_gone_is_none_for_tomorrow() {
        let mut waits = Waits::default();
        for at in ["at 14:58 the bus", "at 15:00 the bus"] {
            waits.told(&Came::default(), read(at), &json!({}), Some(15 * 60), 0);
        }
        assert!(!waits.an_hour_is_due(u64::MAX));
    }
}
