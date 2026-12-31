//! The facts of a `world/state` one by one, each worded in one place, and a question's text as a list of them ([`write`]).
//!
//! **An order is all that a question has of its own.** What it asks, what it remembers and what it was told before are
//! whoever asks' own words and go in between ([`Say::Own`]).
use crate::ago as since;
use crate::now::{Now, for_how_long};
use crate::text::{Text, WORLD};
use pai_msgs::memory_record::Withheld;
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

/// What a moment's text is written from: a `world/state` with what is made of it once, and what comes beside it.
pub struct World<'a> {
    /// The `world/state` itself.
    pub state: &'a Value,
    pub now: &'a Now,
    pub now_us: u64,
    /// The gate, for who hears it directly ([`Now::words_with_gate`]).
    pub open: bool,
    /// The lamp's local time; empty when its clock isn't set.
    pub time: &'a str,
    pub due: &'a [String],
    /// [`picture`], or empty.
    pub picture: &'a str,
    pub who: &'a [String],
    /// What was asked of the lamp, and holds.
    pub asked: &'a [String],
    pub accounts: Option<&'a [String]>,
    pub talk: Option<&'a Talk>,
    /// Somebody here is in need, since when.
    pub in_need_us: Option<u64>,
    /// What its voice owes people, its agent's work among it.
    pub owes: &'a [Owed],
    pub waits_for: Option<&'a pai_msgs::TalkWait>,
    /// Its timers and reminders, in words.
    pub timers: &'a str,
}

/// One fact, or a few that are told together. Nothing for one that isn't so, or that nobody knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fact {
    Time,
    Routines,
    /// The view as it is, compact.
    Picture,
    Who,
    /// What was asked of the lamp.
    Asked,
    Alone,
    Accounts,
    /// How long things have been as they are ([`Now`]).
    Now,
    /// The same for whoever is told more of the touch beside it ([`Fact::Hand`]).
    NowButTouch,
    Hand,
    /// That somebody has just left the desk, and the air.
    Desk,
    /// How they sit, and music.
    Sits,
    InNeed,
    Talk,
    Owes,
    Timers,
    WaitsFor,
}

/// A piece of a question's text.
#[derive(Clone, Copy, Debug)]
pub enum Say<'a> {
    Is(Fact),
    /// The words of whoever asks, as they are.
    Own(&'a str),
    /// Words of theirs from what they read elsewhere, with its topic.
    From(&'static str, &'a str),
}

/// The text of a question: its pieces in this order, and nothing between them. `own` is the program that asks.
pub fn write(own: &'static str, order: &[Say], world: &World) -> Text {
    let mut text = Text::new(own);
    for say in order {
        match say {
            Say::Is(Fact::Owes) => {
                for owed in world.owes {
                    text.now_from(WORLD).push_str(&owed.told(world.now_us));
                }
            }
            Say::Is(fact) => text.now_from(fact.from()).push_str(&fact.told(world)),
            Say::Own(words) => text.now_from(own).push_str(words),
            Say::From(from, words) => text.now_from(from).push_str(words),
        }
    }
    text.now_from(own);
    text
}

/// Each on a line of its own.
fn lines(each: &[String]) -> String {
    each.iter().map(|one| format!("{one}\n")).collect()
}

impl Fact {
    /// Every one there is.
    pub const ALL: [Self; 17] = [
        Self::Time,
        Self::Routines,
        Self::Picture,
        Self::Who,
        Self::Asked,
        Self::Alone,
        Self::Accounts,
        Self::Now,
        Self::NowButTouch,
        Self::Hand,
        Self::Desk,
        Self::Sits,
        Self::InNeed,
        Self::Talk,
        Self::Owes,
        Self::Timers,
        Self::WaitsFor,
    ];

    /// Where it comes from: a topic, and two while what is told together has two.
    fn from(self) -> &'static str {
        match self {
            Fact::Time => "the clock",
            Fact::Routines | Fact::Asked => "memory/page",
            Fact::Who => "world/state and memory/page",
            Fact::Accounts => "services/linked",
            Fact::Now | Fact::NowButTouch => "world/state and act/now",
            Fact::Owes => WORLD,
            Fact::Picture | Fact::Alone | Fact::Hand | Fact::Desk | Fact::Sits | Fact::InNeed => {
                WORLD
            }
            Fact::Talk | Fact::Timers | Fact::WaitsFor => WORLD,
        }
    }

    /// In words, each line ended.
    pub fn told(self, of: &World) -> String {
        match self {
            Fact::Time if of.time.is_empty() => String::new(),
            Fact::Time => format!("It is {}.\n", of.time),
            Fact::Routines => (of.due.iter())
                .map(|routine| format!("A routine due now, from their page: {routine}\n"))
                .collect(),
            Fact::Picture => format!("The picture: {}\n", of.picture),
            Fact::Who => lines(of.who),
            Fact::Asked => lines(of.asked),
            Fact::Alone => who_is_alone(of.state),
            Fact::Accounts => accounts(of.accounts),
            Fact::Now => of.now.words_with_gate(of.now_us, of.open),
            Fact::NowButTouch => (of.now.clone())
                .without_the_touch(of.state)
                .words_with_gate(of.now_us, of.open),
            Fact::Hand => crate::now::hand_told(of.state, of.now_us),
            Fact::Desk => of_the_desk(of.state, of.now_us, true),
            Fact::Sits => as_they_sit(of.state, of.now, of.now_us),
            Fact::InNeed => of.in_need_us.map_or_else(String::new, |said_us| {
                let ago = ago(of.now_us.saturating_sub(said_us));
                format!("Somebody is in need: {ago} {IN_NEED}\n")
            }),
            Fact::Talk => of.talk.map_or_else(String::new, Talk::told),
            Fact::Owes => of.owes.iter().map(|owed| owed.told(of.now_us)).collect(),
            Fact::Timers => of.timers.to_owned(),
            Fact::WaitsFor => of.waits_for.map_or_else(String::new, |wait| {
                let long = for_how_long(of.now_us.saturating_sub(wait.since_us));
                format!("You are waiting for {}, for {long} now.\n", wait.what)
            }),
        }
    }
}

/// How long ago, said simply.
fn ago(us: u64) -> String {
    since(Duration::from_micros(us))
}

/// What the thinking is told, after how long ago, while somebody is in need ([`World::in_need_us`]).
pub const IN_NEED: &str = "they said words that may mean they might harm themselves. Your body keeps \
still beside them.";

/// The line of a person's its voice is answering, and how far the answer is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    /// What the person said, from `happened`; empty when that isn't told.
    pub words: String,
    /// The answer so far; empty before its first words.
    pub said: String,
    /// Words of it are ones the record may not have.
    pub withheld: Option<Withheld>,
    /// The newest forget those words know of (contract 0.238); none while it has said none.
    pub forgot_us: Option<u64>,
}

impl Talk {
    /// The talk in `world/state`; none while the voice answers nobody.
    pub fn of(state: &Value) -> Option<Self> {
        let talk =
            serde_json::from_value::<pai_msgs::WorldTalk>(state["signals"]["talk"].clone()).ok()?;
        let (words, care) = heard_as(state, &talk.line);
        Some(Self {
            words,
            said: talk.said.trim().to_owned(),
            withheld: talk.withheld.or(care.then_some(Withheld::Care)),
            forgot_us: (!talk.said.is_empty()).then(|| talk.forgot_us.unwrap_or(0)),
        })
    }

    /// In words, as core-loop-m2 counted them (#12831): a thought begun meanwhile knows that somebody
    /// has its attention, and what its own voice is telling them. What to do about it is the model's
    /// to judge.
    pub fn told(&self) -> String {
        let mut text = "They are talking with you, and your voice is answering them".to_owned();
        if !self.words.is_empty() {
            text.push_str(&format!(": \"{}\"", quoted(&self.words)));
        }
        text.push('.');
        if !self.said.is_empty() {
            // Not by both its ends while it is told: that kept a danger to itself in 2 of 5, against 0 of 5
            // (`os/tools/brain-counts/long_story`, 27 Dec).
            text.push_str(&format!(" It has said so far: \"{}\"", quoted(&self.said)));
        }
        text.push('\n');
        text
    }
}

/// An answer its voice still owes somebody: the one that said "let me look" is over long before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Owed {
    /// What they asked, from `happened`; empty when that isn't told.
    pub words: String,
    /// Since when its voice looks it up, or its agent works on it.
    pub since_us: u64,
    pub from: OwedFrom,
    /// What its voice looks up for it (contract 0.417), so that the rest of what they asked isn't taken for forgotten.
    pub what: Vec<String>,
    /// They asked in a care turn.
    pub care: bool,
}

/// Where what its voice will tell them comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwedFrom {
    /// Its voice looks it up on the web (`signals.looking`, contract 0.315).
    Web,
    /// Its agent works on it (`tasks/progress`).
    Agent,
    /// It is asked for and waits its turn: nobody has begun with it (contract 0.217).
    Turn,
    /// Its agent has said something while the work stands so, and they weren't told it yet: they may be out
    /// of the room.
    AgentSaid(pai_msgs::WorkStatus),
    /// A stop was requested. Its outcome is separate from the job's end.
    Stop(&'static str),
    /// Its agent asks them something, and they weren't told that yet.
    Question,
    /// Its agent asked them something, and they were told that.
    TheirAnswer,
    /// Its computer asks them something by itself, and whether they were told that.
    AskedThere(bool),
}

pub fn stop_of(work: &pai_msgs::TaskWork) -> Option<&'static str> {
    if work.awaiting_stop() {
        Some("a stop was requested and has not been confirmed")
    } else if work.why.as_deref() == Some(pai_msgs::TaskWork::NOT_STOPPED) {
        Some("the stop failed and the work is still running")
    } else {
        None
    }
}

/// The line dates the request, even if the job had to wait its turn.
pub fn requested_when(now_us: u64, line_us: u64) -> String {
    match line_us {
        pai_msgs::TaskWork::BEFORE_THIS_START => "before this boot".to_owned(),
        _ => format!("{} ago", for_how_long(now_us.saturating_sub(line_us))),
    }
}

impl Owed {
    /// Those in `world/state`, the oldest first.
    pub fn of(state: &Value) -> Vec<Self> {
        let looking = Vec::<pai_msgs::TalkLook>::deserialize(&state["signals"]["looking"]);
        (looking.unwrap_or_default().into_iter())
            .map(|look| {
                let (words, care) = heard_as(state, &look.line);
                Self {
                    words,
                    since_us: look.since_us,
                    from: OwedFrom::Web,
                    what: look.what,
                    care,
                }
            })
            .collect()
    }

    /// The work people asked for by a line that its agent is at, or that is over and not told them yet:
    /// it had answered one of these itself, and wrongly (on the lamp, 26 Dec). A skill's is told as the
    /// lamp's own doing.
    pub fn of_the_agent<'a>(
        works: Option<&'a pai_msgs::TasksProgress>,
        world: &'a Value,
    ) -> impl Iterator<Item = Self> + 'a {
        use pai_msgs::{
            WaitsFor::{Person, Turn},
            WorkStatus::Started,
        };
        let works = (works.into_iter()).flat_map(|works| &works.tasks);
        works
            .filter(|work| work.skill.is_none())
            .filter_map(|work| {
                if work.status != Started && work.untold.is_none() {
                    return None;
                }
                let (words, care) = heard_as(world, work.cause.as_deref()?);
                Some(Self {
                    words,
                    since_us: work.line_us,
                    from: stop_of(work).map(OwedFrom::Stop).unwrap_or(
                        match (work.untold, work.waits_for) {
                            (_, Some(Turn)) => OwedFrom::Turn,
                            (untold, Some(Person)) if work.asks_there() => {
                                OwedFrom::AskedThere(untold.is_none())
                            }
                            (Some(_), Some(Person)) => OwedFrom::Question,
                            (Some(_), None) => OwedFrom::AgentSaid(work.status),
                            (None, Some(Person)) => OwedFrom::TheirAnswer,
                            (None, None) => OwedFrom::Agent,
                        },
                    ),
                    what: Vec::new(),
                    care,
                })
            })
    }

    pub fn told(&self, now_us: u64) -> String {
        let whom = match self.words.is_empty() {
            true => "somebody who asked".to_owned(),
            false => format!("\"{}\"", quoted(&self.words)),
        };
        let requested = || requested_when(now_us, self.since_us);
        let how = match self.from {
            OwedFrom::Web => {
                let what: Vec<String> = (self.what.iter())
                    .map(|what| format!("\"{}\"", quoted(what)))
                    .collect();
                let what = match what.is_empty() {
                    true => "it".to_owned(),
                    false => what.join(" and "),
                };
                let long = match self.since_us {
                    0 => "a long time".to_owned(),
                    since_us => for_how_long(now_us.saturating_sub(since_us)),
                };
                format!("it has been looking {what} up for {long}, and tells them itself what it finds")
            }
            OwedFrom::Stop(fact) => fact.to_owned(),
            OwedFrom::Agent => format!(
                "your agent is still at it (requested {}), and your voice tells them itself what comes of it",
                requested()
            ),
            OwedFrom::Turn => format!(
                "it was asked for {} and hasn't begun, as it waits its turn, and your voice tells them itself what comes of it",
                requested()
            ),
            // How the work stands: told only that there is something for them, it called work that still
            // went on ready (the test lamp, 26 Dec).
            OwedFrom::AgentSaid(status) => {
                use pai_msgs::WorkStatus::{Done, Failed, Started, Stopped, Unsure};
                let stands = match status {
                    Started => "your agent is still at it and has said how it goes",
                    Done => "your agent is done with it",
                    Failed => "your agent couldn't do it",
                    Unsure => "whether your agent began with it isn't known",
                    Stopped => "it was stopped",
                };
                format!("{stands}, and your voice tells them itself as soon as they are there, and says hello to them with it")
            }
            OwedFrom::Question => {
                "your agent asks them something back, and your voice asks them that itself as soon as \
                 they are there, and says hello to them with it"
                    .to_owned()
            }
            OwedFrom::AskedThere(told) => {
                let tells = match told {
                    true => "your voice has told them",
                    false => "your voice tells them that itself as soon as they are there",
                };
                format!("your agent waits for them at their computer, where alone it can be answered, and {tells}")
            }
            OwedFrom::TheirAnswer => {
                "your agent asked them something back, your voice has asked them that, and their answer \
                 is still to come"
                    .to_owned()
            }
        };
        format!("Your voice is answering {whom}: {how}.\n")
    }
}

/// The words of the line `line` as `world/state` has them, and whether it was said in a care turn.
fn heard_as(state: &Value, line: &str) -> (String, bool) {
    let heard = (state["happened"]["entries"].as_array().into_iter())
        .flatten()
        .find(|told| told["kind"] == "heard" && told["ref"] == line)
        .map(|told| &told["heard"]);
    let words = heard.and_then(|heard| heard["words"].as_str());
    let care = heard.is_some_and(|heard| heard["care"] == true);
    (words.unwrap_or_default().trim().to_owned(), care)
}

/// Whether they have their head down or are leaned in close, and since when, for how long it was down
/// before they looked up, and for how long music has played in the room: `world/state` has all of it, and
/// a skill may be for them ("once they look up").
pub fn as_they_sit(world: &Value, now: &Now, now_us: u64) -> String {
    let mut text = String::new();
    if let Some(desk) = now.desk {
        let is = match desk.state {
            pai_msgs::Activity::HeadDown => Some("had their head down"),
            pai_msgs::Activity::LeaningIn => Some("been leaned in close"),
            pai_msgs::Activity::AtDesk => Some("had their head up"),
            pai_msgs::Activity::Away => None,
        };
        if let Some(is) = is {
            let long = |from: u64, to: u64| crate::now::for_how_long(to.saturating_sub(from));
            let down = desk.head_down;
            // Through a glance up it is one time.
            let since = (down.filter(|down| down.until_us.is_none()))
                .map_or(desk.since_us, |down| down.since_us);
            text.push_str(&format!("They have {is} for {}", long(since, now_us)));
            if let Some((since, until)) =
                down.and_then(|down| Some((down.since_us, down.until_us?)))
            {
                let was = long(since, until);
                text.push_str(&format!("; before that it was down for {was}"));
            }
            text.push_str(".\n");
        }
    }
    if let Some(s) = world["heard"]["music_playing_s"].as_u64() {
        let long = crate::now::for_how_long(s.saturating_mul(1_000_000));
        text.push_str(&format!("Music has been playing here for {long}.\n"));
    }
    text
}

/// That somebody has just left the desk and after how long (`signals.stood_up`, there for the few seconds
/// in which it happens), and how the air feels: a skill may be for them. The talk has the air among its
/// own facts already, so these two stand in the skill question alone (contract 0.326).
pub fn of_the_desk(world: &Value, now_us: u64, readings: bool) -> String {
    let mut text = String::new();
    if let Some(sat_s) = world["signals"]["stood_up"]["sitting_s"].as_u64() {
        let long = crate::now::for_how_long(sat_s.saturating_mul(1_000_000));
        text.push_str(&format!(
            "Someone has just stood up and left the desk, after sitting there for {long}.\n"
        ));
    }
    if let Ok(air) = serde_json::from_value(world["air"].clone()) {
        text.push_str(&how_the_air_is(&air, now_us));
        // A fresh number is useful when asking, but is not itself a reason to ask again.
        if readings {
            if let Some(ppm) = air.co2_ppm {
                text.push_str(&format!("CO₂: {ppm} ppm.\n"));
            }
            if let Some(pm) = air.pm2_5_ug_m3 {
                text.push_str(&format!("PM2.5: {pm} µg/m³"));
                if let Some(times) = air.pm2_5_times_dust_mark {
                    let comparison = crate::now::dust_comparison(f64::from(times));
                    text.push_str(&format!(" ({comparison})"));
                }
                text.push_str(".\n");
            }
        }
    }
    text
}

/// Whether the one in view is there alone: some skills are for somebody alone.
fn who_is_alone(world: &Value) -> String {
    let alone = world["people"]
        .as_array()
        .is_some_and(|people| people.len() == 1);
    if alone {
        "Nobody else is in view.\n".to_owned()
    } else {
        String::new()
    }
}

/// These are independent judgments by the sensor. Only the CO₂ band has a duration.
fn how_the_air_is(air: &pai_msgs::WorldAir, now_us: u64) -> String {
    use pai_msgs::AirDust;
    let mut text =
        crate::now::stuffiness(air, now_us).map_or_else(String::new, |told| format!("{told}.\n"));
    match air.dust {
        Some(AirDust::Dusty) => text.push_str("The air is dusty.\n"),
        Some(AirDust::NotElevated) => text.push_str("Fine dust is not elevated.\n"),
        None => {}
    }
    text
}

/// The accounts that are linked, by name; nothing while that isn't known.
pub fn accounts(names: Option<&[String]>) -> String {
    match names {
        None => String::new(),
        Some([]) => {
            "No account is linked, so no skill of yours can read a calendar or mail.\n".to_owned()
        }
        Some(names) => format!(
            "Linked accounts, which your skills can read: {}.\n",
            names.join(", ")
        ),
    }
}

/// The most characters of one of them told.
pub const SAID_CHARS: usize = 300;

/// Words of a line in a moment: on one line, at most [`SAID_CHARS`], with no quote mark of their own.
pub fn quoted(words: &str) -> String {
    let words: String = words.chars().take(SAID_CHARS).collect();
    words.replace('"', "'").replace(['\n', '\r'], " ")
}

/// What is so of the air in every picture, whatever it reads. Said once for all, a picture needs only what was read ([`read_alone`]).
pub const ABOUT_THE_AIR: &str = "In a picture's \"air\", dust is dusty above 35 \u{b5}g/m\u{b3}, and what temperature and humidity the room has you don't know: \
\"inside_warm_lamp_base\" is measured in your own base, where your heat raises the temperature and lowers the relative humidity.";

/// `picture` ([`picture`]) without what [`ABOUT_THE_AIR`] says of each of them.
pub fn read_alone(picture: &str) -> String {
    let Ok(Value::Object(mut picture)) = serde_json::from_str(picture) else {
        return picture.to_owned();
    };
    for (part, fixed) in [
        (
            "air",
            &["dusty_above_ug_m3", "room_temperature", "room_humidity"][..],
        ),
        ("inside_warm_lamp_base", &["heat_from_lamp"]),
    ] {
        if let Some(Value::Object(part)) = picture.get_mut(part) {
            part.retain(|field, _| !fixed.contains(&field.as_str()));
        }
    }
    Value::Object(picture).to_string()
}

/// The picture of now, compact, from `world/state`'s JSON: the fields that say who is here and
/// what is going on, the rest left out.
pub fn picture(world: &Value) -> String {
    let mut picture = serde_json::Map::new();
    for field in [
        "people_in_view",
        "known_in_view",
        "facing_lamp",
        "someone_talking",
        "talking_to",
        "conversation_open",
        "room",
        "people",
        "here",
        "focus",
        "touch",
        "air",
        "air_unavailable",
        // A laugh in the room in the last minute (`heard{laughed_ms_ago}`, the Dec 22 build's
        // piece 16): the step it started is told `laughed`, the steps after it see it here.
        // With it, how long since anyone spoke (`spoke_ms_ago`, contract 0.90), and for
        // how long music has been playing (`music_playing_s`, with its
        // likeliest styles, a guess in order, contract 0.102).
        "heard",
        // A hand raised to the lamp in the last minute (`seen{raised_hand_ms_ago}`), the same way.
        // With it, how long ago a face was last in view, and where (`face_ms_ago`, `face_at`).
        "seen",
        // What changed lately, in one line of `pai-world`'s.
        "news",
        // For how long it has watched: an age that isn't there hasn't happened in that time.
        "watching_s",
    ] {
        if let Some(value) = world.get(field)
            && !value.is_null()
        {
            picture.insert(field.to_owned(), value.clone());
        }
    }
    crate::now::air_for_model(&mut picture);
    // That music has stopped is told in words, to the question that waits for something.
    if let Some(Value::Object(heard)) = picture.get_mut("heard") {
        heard.remove("music_stopped_ms_ago");
        if heard.is_empty() {
            picture.remove("heard");
        }
    }
    // Where it is: the country of the time zone a person gave it, never the zone's name, which is one
    // town's for all that share its clock and was taken for the lamp's own (26 Dec).
    if let Some(country) = world["zone"].as_str().and_then(pai_local_time::country_of) {
        picture.insert("country".to_owned(), Value::String(country));
    }
    if let Some(mood) = world.get("self").and_then(|lamp| lamp.get("mood")) {
        // Never the feeling's name, nor what goes with it: told its own word the stream names it again,
        // and a small sadness no longer ends (contract 0.116). `breath` is for what breathes.
        let told = ["energy", "warmth"].map(|field| (field.to_owned(), mood[field].clone()));
        let told = told.into_iter().filter(|(_, value)| !value.is_null());
        picture.insert("mood".to_owned(), Value::Object(told.collect()));
    }
    // What the lamp is doing, the line someone is saying (`turn`), the times of `here` and whether it
    // is dark before its eyes are told in words ([`Now`]): a monotonic time means nothing to the model.
    if let Some(Value::Object(air)) = picture.get_mut("air") {
        air.remove("since_us");
        air.remove("stuffy_since_us");
    }
    if let Some(Value::Object(here)) = picture.get_mut("here") {
        here.retain(|field, _| field == "someone");
    }
    if let Some(Value::Object(seen)) = picture.get_mut("seen") {
        seen.remove("light");
    }
    // Which passing ids a face has had, and memory's id for them, are for the programs that match
    // a line to its person; how long they had been away is told in words (`pai-thought`'s `who`).
    if let Some(Value::Array(people)) = picture.get_mut("people") {
        for person in people.iter_mut().filter_map(Value::as_object_mut) {
            for field in ["ids", "face", "person", "away_s", "photo", "visit"] {
                person.remove(field);
            }
        }
    }
    crate::now::facing_for_model(&mut picture);
    Value::Object(picture).to_string()
}
