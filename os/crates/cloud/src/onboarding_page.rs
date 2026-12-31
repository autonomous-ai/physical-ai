//! The app's onboarding pages, done on the lamp (#6076, the app owner's
//! ask; one line a page tied to the app, #6353): the app tells which page
//! is open with [`KIND`], `{"page": "try" | "add" | "create" | "done" |
//! null, "added"?: [id], "walk_id"?}`. The lamp says one line for the page
//! and pushes [`DONE_KIND`] once a page, as its first line is handed out,
//! one unasked `data` reply on `fd_channel`, `{"page", "how"?, "walk_id"?}`,
//! as `onboarding.step` is pushed.
//!
//! - **try:** the first Try line run while the page is open: the light
//!   turned on or to another colour since the page opened (`light/state`,
//!   `how: "turn_blue"` for blue, else `"light"`), or a dance of the
//!   library played to its end since (`act/progress`, `how: "dance"`). The lamp says [`TRY_COLOUR`]
//!   with the colour set ([`COLOUR_NAMES`]), else [`TRY_DONE`], and the
//!   page is done, once. A turn said to the lamp (`call/verdict`, open)
//!   with no light change [`NUDGE_WAIT`] after it gets [`TRY_NUDGE`], once
//!   a page, and never over a dance (`act/now`). Turns and outcomes are events,
//!   of which the bus keeps no last value, so the page listens to them while it
//!   is open (`Heard`). `world/state` tells both as well (`happened`), and for one
//!   build it is held beside them ([`Told`]): then the page takes them from there.
//! - **add:** one message a tap, `"added": [id]`: the skill's own name
//!   from the lamp's installed skills (`skills.list`'s `title`, never the
//!   app's words) in [`ADDED_FIRST`] for the page's first, [`ADDED_MORE`]
//!   after. An id not installed gets nothing; the lamp installs nothing.
//!   A #6076 app (`onboarding_page_version` < 2) sends its picks as it
//!   leaves: an `added` of none or several ids ends the page, done with
//!   the first installed id's line, or at once with no line if none is
//!   installed.
//! - **create:** nothing here: pai-voice says the made skill's own line
//!   (`made_skill::on_line`, "I made <Name>, and it's on.").
//! - **done:** [`DONE`], once.
//!
//! Each line is said as written (asked of `pai-act`, no chat) for an
//! English owner; otherwise to the mind as a note (`mind/hear`), which says
//! it in the person's language, these lines having no translation. Behind
//! `onboarding.done`'s state folder, with
//! `onboarding_page_supported: true` and [`VERSION`] in `system.info`. No
//! words heard.
use pai_ipc::speak::{self, Line, Says};
use pai_msgs::{
    ActNow, ActProgress, ActStatus, CallVerdict, Light, MindHearRequest, Went, WorldState,
    WorldView,
};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// The kind the app tells its open page by.
pub const KIND: &str = "onboarding.page";

/// The kind the lamp tells a page done by.
pub const DONE_KIND: &str = "onboarding.page_done";

/// `system.info`'s `onboarding_page_version`: 2 is this per-tap Add and
/// the `done` page (#6353); an app that reads none is a #6076 one.
pub const VERSION: u64 = 2;

/// Whose line it is, for the voice: a page of the app's.
pub(crate) const SAY_PART: &str = "app";

// The pages' lines (#6353), one place each: `{colour}` and `{name}` are
// filled in as said.

/// Said after the first Try line ran, the colour not known (a dance).
pub const TRY_DONE: &str = "That's your first skill. Tap Next in the app.";

/// Said after the light was turned on or to a colour on Try.
pub const TRY_COLOUR: &str = "{colour} it is! That's your first skill. Tap Next in the app.";

/// Said once a Try page to a turn that changed no light.
pub const TRY_NUDGE: &str = "Want to try a skill? Say turn blue.";

/// Said for the Add page's first skill added.
pub const ADDED_FIRST: &str =
    "{name} is on! Add more skills if you like, or tap Next to make your own.";

/// Said for each later skill added on the same Add page.
pub const ADDED_MORE: &str = "{name} is on too.";

/// Said once as the app's last page opens.
pub const DONE: &str =
    "You're a skill master now! Keep exploring, just say Hey Lamp anytime. Have fun!";

/// Each of `Light::COLOURS` as [`TRY_COLOUR`] says it.
pub const COLOUR_NAMES: [(&str, &str); 10] = [
    ("yellow", "Yellow"),
    ("red", "Red"),
    ("green", "Green"),
    ("blue", "Blue"),
    ("cyan", "Cyan"),
    ("purple", "Purple"),
    ("orange", "Orange"),
    ("pink", "Pink"),
    ("white", "White"),
    ("warm", "Warm white"),
];

/// How long the line may wait before it is let go.
const SAY_WAITS: Duration = Duration::from_secs(30);

/// How long an open page may wait to be done: an app killed or sent to the
/// background never sends `null`, and its page is let go after this.
const LAPSE: Duration = Duration::from_secs(10 * 60);

/// How long after a turn said to the lamp on Try the light may still
/// change before [`TRY_NUDGE`] is said: the turn's answer runs the light.
pub const NUDGE_WAIT: Duration = Duration::from_secs(8);

/// An app page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Try,
    Add,
    Create,
    Done,
}

impl Page {
    fn name(self) -> &'static str {
        match self {
            Self::Try => "try",
            Self::Add => "add",
            Self::Create => "create",
            Self::Done => "done",
        }
    }
}

/// A bus message's key: its publisher's boot and seq.
pub type Key = (String, u64);

/// What the lamp showed as a page opened, and what it read later.
#[derive(Clone, Copy, Default)]
pub struct Seen<'a> {
    /// `light/state`.
    pub light: Option<&'a Light>,
    /// The last dance `act/progress` said was played to its end.
    pub danced: Option<&'a Key>,
    /// `call/verdict`'s last line for the lamp.
    pub turn: Option<&'a Key>,
    /// A dance plays now.
    pub dancing: bool,
}

/// The names `pai-cloud` takes the open Try page's two topics under.
const ACTS_NAME: &str = "cloud_page_acts";
const TURNS_NAME: &str = "cloud_page_turns";

/// What an open Try page hears. An act's end and a turn's verdict are
/// events: the bus keeps no last one to look up, so they are listened to
/// from the page's opening to its end, and nothing from before it counts.
#[derive(Default)]
struct Heard {
    acts: Option<pai_bus::Subscriber>,
    turns: Option<pai_bus::Subscriber>,
    danced: Option<Key>,
    turn: Option<Key>,
    /// From when on what happened counts, on this boot's clock.
    from_us: Option<u64>,
    /// What `world/state` has told of since then, and what of it is held beside the source already.
    told: Told,
    beside: Told,
}

/// Whether there was a dance or a turn, by whoever tells it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Told {
    dance: bool,
    turn: bool,
}

impl Told {
    /// What of it `world` says happened after `from_us`.
    fn by_the_world(world: &WorldView, from_us: u64) -> Self {
        let happened = world.happened.iter().flat_map(|happened| &happened.entries);
        let mut told = Self::default();
        for one in happened.filter(|one| one.at_us > from_us) {
            told.dance |= one.went.as_ref().is_some_and(|went| {
                went.outcome == Went::Did && went.what.strip_prefix("act.").is_some_and(is_dance)
            });
            let called = (one.heard.as_ref().and_then(|line| line.called)).or(one.judged);
            told.turn |= called.is_some_and(|called| called.open);
        }
        told
    }

    /// As `pai-world` says it on `bus` now. Nothing where it says nothing: then nobody knows of any.
    fn now(bus: &pai_bus::Bus, from_us: u64) -> Self {
        let world = bus.latest(WorldState::TOPIC).ok().flatten();
        let world = world.and_then(|message| message.parse().ok());
        world.map_or(Self::default(), |world| Self::by_the_world(&world, from_us))
    }
}

/// What the journal is told of `what`, which its `source` and the `world` were asked for.
fn beside(what: &str, source: bool, world: bool) -> String {
    let how = match (source, world) {
        (true, true) => "world/state says it as its source does",
        (true, false) => "its source says it, and world/state doesn't",
        (false, true) => "world/state says it, and its source doesn't",
        (false, false) => "neither says it",
    };
    format!("pai-cloud: the try page, {what}: {how}")
}

impl Heard {
    /// Listens on `bus` where it does not yet; one that fails is tried
    /// again on the next tick.
    fn listen(&mut self, bus: &pai_bus::Bus) {
        self.from_us.get_or_insert_with(pai_ipc::monotonic_us);
        if self.acts.is_none() {
            self.acts = pai_ipc::act_ends::subscribe(bus, ACTS_NAME).ok();
        }
        if self.turns.is_none() {
            self.turns = bus
                .subscribe_typed(CallVerdict::TOPIC, TURNS_NAME, CallVerdict::TYPE)
                .ok();
        }
    }

    /// Takes in what has come since the last tick, waiting for nothing.
    fn take_in(&mut self) {
        if let Some(acts) = self.acts.as_mut() {
            while let Ok(Some(message)) = acts.recv(Duration::ZERO) {
                if message.parse::<ActProgress>().is_ok_and(|act| {
                    act.status == ActStatus::Done
                        && act.what.strip_prefix("act.").is_some_and(is_dance)
                }) {
                    self.danced = Some((message.header.boot.clone(), message.header.seq));
                }
            }
        }
        if let Some(turns) = self.turns.as_mut() {
            while let Ok(Some(message)) = turns.recv(Duration::ZERO) {
                if message
                    .parse::<CallVerdict>()
                    .is_ok_and(|verdict| verdict.settled && verdict.called.open)
                {
                    self.turn = Some((message.header.boot.clone(), message.header.seq));
                }
            }
        }
    }
}

impl Heard {
    /// [`Self::take_in`], and once a page for each thing whether `world/state` tells it too. The source comes first, so the
    /// world is given one more of its messages to say it: by then this page may be over.
    fn take_in_beside(&mut self, bus: &pai_bus::Bus) {
        let from_us = self.from_us.unwrap_or_default();
        // The world is read first: what it tells by now, its source has told already.
        let now = Told::now(bus, from_us);
        self.told.dance |= now.dance;
        self.told.turn |= now.turn;
        self.take_in();
        type Of = fn(&mut Told) -> &mut bool;
        let both: [(&'static str, bool, Of); 2] = [
            ("a dance", self.danced.is_some(), |told| &mut told.dance),
            ("a turn", self.turn.is_some(), |told| &mut told.turn),
        ];
        for (what, source, of) in both {
            let world = *of(&mut self.told);
            if !(source || world) || std::mem::replace(of(&mut self.beside), true) {
                continue;
            }
            if world {
                eprintln!("{}", beside(what, source, world));
                continue;
            }
            let bus = bus.clone();
            std::thread::spawn(move || {
                std::thread::sleep(WorldState::EVERY);
                let world = *of(&mut Told::now(&bus, from_us));
                eprintln!("{}", beside(what, source, world));
            });
        }
    }
}

/// Whether the act `name` is one of the library's dances, by the names they have (`os/acts/acts`).
pub(crate) fn is_dance(name: &str) -> bool {
    name.starts_with("dance_") || name.starts_with("music_")
}

/// Whether `pai-act` says on `bus` that a dance plays now.
fn dancing(bus: &pai_bus::Bus) -> bool {
    crate::by_the_world::DANCE.beside(Some(bus));
    let said = bus.latest(ActNow::TOPIC).ok().flatten();
    let now = said.filter(|message| !message.expired);
    let now = now.and_then(|message| message.parse::<ActNow>().ok());
    now.is_some_and(|now| crate::by_the_world::dances(&now))
}

/// The page open, and what the lamp showed as it opened.
struct Open {
    page: Page,
    walk_id: Option<Value>,
    /// `light/state`'s on and colour as the page opened.
    light: Option<(bool, String)>,
    /// The last dance's end as the page opened.
    danced: Option<Key>,
    /// The last answered turn looked at, and when a new one was seen.
    turn: Option<Key>,
    heard_at: Option<Instant>,
    nudged: bool,
    /// Skills added on this Add page.
    added: usize,
    /// Lines owed, in order.
    lines: VecDeque<String>,
    /// [`DONE_KIND`] pushed for this page.
    told: bool,
    /// A #6076 leave with no id installed: done with no line.
    end: bool,
    /// When the page opened, for [`LAPSE`].
    opened_at: Instant,
    /// What a Try page hears; gone with the page.
    heard: Heard,
}

/// The page the app has open.
#[derive(Default)]
pub struct Pages {
    open: Option<Open>,
}

/// The one pai-cloud's open page: one app, one walk at a time.
// ponytail: one process-wide page; keyed by app if two apps ever onboard one lamp.
pub static PAGES: Mutex<Pages> = Mutex::new(Pages { open: None });

/// A line due now: the [`DONE_KIND`] reply's `data` when the page is done
/// with it, and the words (none for a #6076 leave with nothing installed).
pub type Due = (Option<Value>, String);

/// The skill `id`'s own name in `skills.list`'s reply (`catalogue`), with
/// nothing that could close a quoted line; none for one not installed.
pub fn name_in(catalogue: &Value, id: &str) -> Option<String> {
    let row = catalogue["skills"]
        .as_array()?
        .iter()
        .find(|row| row["name"] == id)?;
    let name: String = row["title"]
        .as_str()
        .unwrap_or(id)
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '"' | '«' | '»'))
        .collect();
    Some(name.trim().to_owned()).filter(|name| !name.is_empty())
}

impl Pages {
    /// The app's `data`, with what the lamp shows now and the installed
    /// skills' names (`name`, an Add page's only).
    pub fn open(
        &mut self,
        data: &Value,
        seen: Seen,
        name: impl Fn(&str) -> Option<String>,
    ) -> Result<Value, String> {
        let page = match data.get("page") {
            None | Some(Value::Null) => {
                self.open = None;
                return Ok(json!({}));
            }
            Some(Value::String(page)) => match page.as_str() {
                "try" => Page::Try,
                "add" => Page::Add,
                "create" => Page::Create,
                "done" => Page::Done,
                _ => return Err(PAGE.into()),
            },
            Some(_) => return Err(PAGE.into()),
        };
        let same = self.is_open() && self.open.as_ref().is_some_and(|open| open.page == page);
        // Add's taps and a done sent again go on the page already open.
        if !(same && matches!(page, Page::Add | Page::Done)) {
            self.open = Some(Open {
                page,
                walk_id: data.get("walk_id").filter(|id| id.is_u64()).cloned(),
                light: seen.light.map(|light| (light.on, light.colour.clone())),
                danced: seen.danced.cloned(),
                turn: seen.turn.cloned(),
                heard_at: None,
                nudged: false,
                added: 0,
                lines: if page == Page::Done {
                    VecDeque::from([DONE.to_owned()])
                } else {
                    VecDeque::new()
                },
                told: false,
                end: false,
                opened_at: Instant::now(),
                heard: Heard::default(),
            });
        }
        let open = self.open.as_mut().ok_or(PAGE)?;
        if page == Page::Add {
            let added = data.get("added").and_then(Value::as_array);
            let ids: Vec<&str> = added
                .map(|ids| ids.iter().filter_map(Value::as_str).collect())
                .unwrap_or_default();
            // An `added` of none or several ids is a #6076 app's picks on
            // leaving: the page ends with them (a per-tap app sends one).
            let left = added.is_some_and(|added| added.len() != 1);
            let before = open.added;
            for &id in &ids {
                if let Some(name) = name(id) {
                    let line = if open.added == 0 {
                        ADDED_FIRST
                    } else {
                        ADDED_MORE
                    };
                    open.lines.push_back(line.replace("{name}", &name));
                    open.added += 1;
                }
            }
            open.end |= left && open.added == before;
        }
        Ok(json!({}))
    }

    /// Whether a page is open, a page open longer than [`LAPSE`] let go.
    pub fn is_open(&mut self) -> bool {
        if self
            .open
            .as_ref()
            .is_some_and(|open| open.opened_at.elapsed() > LAPSE)
        {
            self.open = None;
        }
        self.open.is_some()
    }

    /// Has an open Try page listen on `bus`: called as the page opens, so
    /// what is said from then on is heard.
    pub fn listen(&mut self, bus: Option<&pai_bus::Bus>) {
        if let (Some(open), Some(bus)) = (self.open.as_mut(), bus)
            && open.page == Page::Try
        {
            open.heard.listen(bus);
        }
    }

    /// [`Self::done`] with the `light` shown now and what the page heard on
    /// `bus` since it opened.
    pub fn due(&mut self, light: Option<&Light>, bus: Option<&pai_bus::Bus>) -> Option<Due> {
        self.listen(bus);
        let mut heard = std::mem::take(&mut self.open.as_mut()?.heard);
        match bus {
            Some(bus) => heard.take_in_beside(bus),
            None => heard.take_in(),
        }
        let due = self.done(Seen {
            light,
            danced: heard.danced.as_ref(),
            turn: heard.turn.as_ref(),
            dancing: bus.is_some_and(dancing),
        });
        // A page that ended stops listening here.
        if let Some(open) = self.open.as_mut() {
            open.heard = heard;
        }
        due
    }

    /// The line due now, if any: an owed one (Add, done) in turn; Try's
    /// once the light changed or a dance ran since it opened, closing the
    /// page, or its nudge; nothing once the page has lapsed.
    pub fn done(&mut self, seen: Seen) -> Option<Due> {
        if !self.is_open() {
            return None;
        }
        let open = self.open.as_mut()?;
        if let Some(line) = open.lines.pop_front() {
            return Some((open.told(None), line));
        }
        if std::mem::take(&mut open.end) {
            return Some((open.told(None), String::new()));
        }
        if open.page != Page::Try {
            return None;
        }
        let danced = seen.danced.is_some() && open.danced.as_ref() != seen.danced;
        // ponytail: a light already blue as the page opened is not
        // seen to turn blue; the dance still counts.
        let lit = seen.light.filter(|light| {
            light.on && open.light.as_ref() != Some(&(light.on, light.colour.clone()))
        });
        let (how, line) = match (danced, lit) {
            (true, _) => ("dance", TRY_DONE.to_owned()),
            (false, Some(light)) => (
                if light.colour == "blue" {
                    "turn_blue"
                } else {
                    "light"
                },
                COLOUR_NAMES
                    .iter()
                    .find(|(id, _)| *id == light.colour)
                    .map_or(TRY_DONE.to_owned(), |(_, name)| {
                        TRY_COLOUR.replace("{colour}", name)
                    }),
            ),
            (false, None) => return open.nudge(seen.turn, seen.dancing),
        };
        let data = open.told(Some(how));
        self.open = None;
        Some((data, line))
    }
}

impl Open {
    /// This page's [`DONE_KIND`] `data`, the first time only.
    fn told(&mut self, how: Option<&str>) -> Option<Value> {
        if std::mem::replace(&mut self.told, true) {
            return None;
        }
        let mut data = json!({"page": self.page.name()});
        if let Some(how) = how {
            data["how"] = json!(how);
        }
        if let Some(walk_id) = &self.walk_id {
            data["walk_id"] = walk_id.clone();
        }
        Some(data)
    }

    /// Try's nudge: once a page, [`NUDGE_WAIT`] after a new answered turn
    /// that changed no light. Held while a dance asked for is under way:
    /// it is what they try, and its end does the page.
    fn nudge(&mut self, turn: Option<&Key>, dancing: bool) -> Option<Due> {
        if self.nudged {
            return None;
        }
        if turn.is_some() && self.turn.as_ref() != turn {
            self.turn = turn.cloned();
            self.heard_at = Some(Instant::now());
        }
        if self.heard_at?.elapsed() < NUDGE_WAIT || dancing {
            return None;
        }
        self.nudged = true;
        Some((None, TRY_NUDGE.to_owned()))
    }
}

/// Why a page is refused.
const PAGE: &str = "page is try, add, create, done or null";

/// The note that has the mind say `line` in the person's language.
fn note(line: &str) -> String {
    format!("(Say only this, nothing before or after it: \"{line}\")")
}

/// How long the mind may take to say whether it takes a line.
const ANSWERS_WITHIN: Duration = Duration::from_secs(5);
/// How this part names itself on the bus.
pub(crate) const BUS_NAME: &str = "cloud";

/// Has `line` said, on a thread of its own: as written for an English owner, else worded by the
/// mind, as these lines have no translation. Nothing here waits for it to be said. With no bus, nothing is said.
pub fn say(bus: Option<&pai_bus::Bus>, line: &str, english: bool) {
    let Some(bus) = bus.cloned() else {
        return;
    };
    let line = line.to_owned();
    std::thread::spawn(move || {
        if english {
            let line = Line {
                part: SAY_PART,
                says: Says::Words(&line),
                waits: SAY_WAITS,
                first: false,
                voice: None,
                only_if_here: false,
            };
            let why = match speak::leave(&bus, BUS_NAME, &line) {
                Ok(Ok(())) => return,
                Ok(Err(why)) => why,
                Err(why) => why.to_string(),
            };
            eprintln!("pai-cloud: the page's line isn't said: {why}");
        } else if let Err(why) = worded(&bus, &line) {
            eprintln!("pai-cloud: the mind did not take the page's line: {why}");
        }
    });
}

/// `line` handed to the mind (`mind/hear`), which says it by a talk of its own.
fn worded(bus: &pai_bus::Bus, line: &str) -> Result<(), String> {
    let ask = MindHearRequest {
        line: pai_ipc::call_id::call_id("page"),
        words: note(line),
        care: false,
        again: false,
        none_heard: false,
    };
    let body = serde_json::to_value(&ask).map_err(|error| error.to_string())?;
    let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
    let mut mind = pai_bus::service::Client::new_private(bus, name, stem, BUS_NAME)
        .map_err(|error| error.to_string())?;
    let taken = mind.call(&ask.line, &body, ANSWERS_WITHIN);
    taken.map(drop).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(on: bool, colour: &str) -> Light {
        Light {
            on,
            colour: colour.into(),
            level: 3,
        }
    }

    fn lit(light: &Light) -> Seen<'_> {
        Seen {
            light: Some(light),
            ..Seen::default()
        }
    }

    /// The installed skills, as `skills.list` names them.
    fn installed(id: &str) -> Option<String> {
        let catalogue = json!({"skills": [
            {"name": "sip-of-water", "title": "Sip of water"},
            {"name": "rest-your-eyes", "title": "Rest your \"eyes\""},
        ]});
        name_in(&catalogue, id)
    }

    fn none(_: &str) -> Option<String> {
        None
    }

    /// #6076, #6353: Try is done by the light turned to a colour, said by
    /// its name, or by a dance ended after the page opened, once; nothing
    /// before it counts.
    #[test]
    fn try_names_the_colour_set_once() {
        let warm = light(true, "warm");
        let before: Key = ("b".into(), 4);
        let mut pages = Pages::default();
        let opened = Seen {
            light: Some(&warm),
            danced: Some(&before),
            ..Seen::default()
        };
        pages
            .open(&json!({"page": "try", "walk_id": 7}), opened, none)
            .unwrap();
        // The light unchanged and the dance from before: not yet.
        assert!(pages.done(opened).is_none());
        let blue = light(true, "blue");
        let (data, line) = pages.done(lit(&blue)).unwrap();
        assert_eq!(
            data,
            Some(json!({"page": "try", "how": "turn_blue", "walk_id": 7}))
        );
        assert_eq!(
            line,
            "Blue it is! That's your first skill. Tap Next in the app."
        );
        // Once.
        assert!(pages.done(lit(&light(true, "red"))).is_none());
        pages.open(&json!({"page": "try"}), opened, none).unwrap();
        let pink = light(true, "pink");
        assert_eq!(
            pages.done(lit(&pink)).unwrap().1,
            "Pink it is! That's your first skill. Tap Next in the app."
        );
        // A colour with no name here, and a dance: the line without one.
        pages.open(&json!({"page": "try"}), opened, none).unwrap();
        let (data, line) = pages.done(lit(&light(true, "teal"))).unwrap();
        assert_eq!(data, Some(json!({"page": "try", "how": "light"})));
        assert_eq!(line, TRY_DONE);
        pages.open(&json!({"page": "try"}), opened, none).unwrap();
        let danced: Key = ("b".into(), 5);
        let (data, line) = pages
            .done(Seen {
                danced: Some(&danced),
                ..opened
            })
            .unwrap();
        assert_eq!(data, Some(json!({"page": "try", "how": "dance"})));
        assert_eq!(line, TRY_DONE);
    }

    /// #6353, ask 4: a turn said to the lamp on Try that changes no light
    /// gets the nudge once a page, [`NUDGE_WAIT`] after it; never before,
    /// and never for the turn before the page opened.
    #[test]
    fn try_nudges_once_after_a_turn_with_no_light_change() {
        let warm = light(true, "warm");
        let before: Key = ("b".into(), 1);
        let mut pages = Pages::default();
        let opened = Seen {
            light: Some(&warm),
            turn: Some(&before),
            ..Seen::default()
        };
        pages.open(&json!({"page": "try"}), opened, none).unwrap();
        let back = |pages: &mut Pages| {
            let open = pages.open.as_mut().unwrap();
            if let Some(at) = open.heard_at.as_mut() {
                *at = Instant::now().checked_sub(NUDGE_WAIT).unwrap();
            }
        };
        // The turn from before the page: nothing.
        assert!(pages.done(opened).is_none());
        back(&mut pages);
        assert!(pages.done(opened).is_none());
        let asked: Key = ("b".into(), 2);
        let after = Seen {
            turn: Some(&asked),
            ..opened
        };
        // A new turn, the light may still change: not yet.
        assert!(pages.done(after).is_none());
        back(&mut pages);
        assert_eq!(pages.done(after), Some((None, TRY_NUDGE.to_owned())));
        // Once a page, whatever is said after.
        let again: Key = ("b".into(), 3);
        let later = Seen {
            turn: Some(&again),
            ..opened
        };
        assert!(pages.done(later).is_none());
        back(&mut pages);
        assert!(pages.done(later).is_none());
        // The page is still open: the light still does it, its page done.
        let blue = light(true, "blue");
        assert_eq!(
            pages.done(lit(&blue)).unwrap().0,
            Some(json!({"page": "try", "how": "turn_blue"}))
        );
    }

    /// On a real bus, which keeps no last value of an end or a turn: a dance played to its end after
    /// the page opened does it. One from before it, one that only began or was cut short,
    /// and a move that is no dance don't. The nudge owed to the turn that asked for the dance isn't said over it.
    #[test]
    fn try_hears_a_dance_on_the_bus_and_holds_its_nudge() {
        let folder = tempfile::tempdir().unwrap();
        let bus = pai_bus::Bus::new(folder.path()).unwrap();
        let ends = || {
            bus.publisher_declared(ActProgress::TOPIC, &ActProgress::declaration(), "act")
                .unwrap()
        };
        let end = |ends: &mut pai_bus::Publisher, what: &str, status: &str| {
            let end = json!({"id": "a1", "kind": "move", "what": what, "status": status,
                "at_us": 1, "took_ms": 1});
            ends.publish_json(1, &end).unwrap();
        };
        end(&mut ends(), "act.music_waltz", "done");
        let warm = light(true, "warm");
        let mut pages = Pages::default();
        pages
            .open(&json!({"page": "try", "walk_id": 7}), lit(&warm), none)
            .unwrap();
        pages.listen(Some(&bus));
        assert!(pages.due(Some(&warm), Some(&bus)).is_none());

        let verdict = json!({"line": "l-3", "called": {"open": true, "why": "for_me"}, "waited_ms": 0,
            "at_us": 1, "settled": true});
        bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "mind")
            .unwrap()
            .publish_json(1, &verdict)
            .unwrap();
        let mut ends = ends();
        let mut now = bus
            .publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
            .unwrap();
        let plays = json!({"head": {"now": {"id": "a2", "from": "talk", "what": "music_jazz",
                "since_us": 1}, "waiting": []},
            "voice": {"now": null, "waiting": []}, "skills": {"now": null, "waiting": []}});
        now.publish_json(1, &plays).unwrap();
        assert!(pages.due(Some(&warm), Some(&bus)).is_none());
        // The turn was heard, and its wait is over while the lamp dances.
        let heard_at = &mut pages.open.as_mut().unwrap().heard_at;
        assert!(heard_at.is_some(), "the answered turn was not heard");
        *heard_at = Instant::now().checked_sub(NUDGE_WAIT);
        assert!(pages.due(Some(&warm), Some(&bus)).is_none());
        for (what, status) in [
            ("act.music_jazz", "started"),
            ("act.music_jazz", "stopped"),
            ("act.greeting", "done"),
            ("act.light_show_music", "done"),
            ("move.music_sway", "done"),
        ] {
            end(&mut ends, what, status);
            assert!(pages.due(Some(&warm), Some(&bus)).is_none(), "{what}");
        }

        end(&mut ends, "act.music_jazz", "done");
        assert_eq!(
            pages.due(Some(&warm), Some(&bus)),
            Some((
                Some(json!({"page": "try", "how": "dance", "walk_id": 7})),
                TRY_DONE.to_owned()
            ))
        );
        // The page over, it listens no more.
        assert!(bus.subscribers(ActProgress::TOPIC).unwrap().is_empty());
        assert!(bus.subscribers(CallVerdict::TOPIC).unwrap().is_empty());
    }

    /// By `pai-world`'s own list: the same dances and turns count as by their sources, each from the page's opening on,
    /// and none where it says nothing.
    #[test]
    fn the_world_tells_a_dance_and_a_turn_as_their_sources_do() {
        let folder = tempfile::tempdir().unwrap();
        let bus = pai_bus::Bus::new(folder.path()).unwrap();
        assert_eq!(Told::now(&bus, 0), Told::default());
        let mut world = pai_world::World::new();
        let act = |id: &str, what: &str, status: &str, at_us: u64| -> ActProgress {
            serde_json::from_value(
                json!({"id": id, "kind": "move", "what": what, "status": status,
                "at_us": at_us, "took_ms": 1, "began": true}),
            )
            .unwrap()
        };
        let verdict = |line: &str, open: bool, at_us: u64| -> CallVerdict {
            let called = match open {
                true => json!({"open": true, "why": "for_me"}),
                false => json!({"open": false}),
            };
            serde_json::from_value(json!({"line": line, "called": called, "waited_ms": 0,
                "at_us": at_us, "settled": true}))
            .unwrap()
        };
        let mut now_us = 5_000_000;
        let mut told = |world: &mut pai_world::World| {
            now_us += 100_000;
            Told::by_the_world(&world.view(now_us, false), 2_000_000)
        };
        let neither = Told::default();
        for (n, (what, status)) in [
            ("act.music_waltz", "stopped"),
            ("act.greeting", "done"),
            ("act.light_show_music", "done"),
            ("move.music_sway", "done"),
        ]
        .into_iter()
        .enumerate()
        {
            world.act_goes(&act(&format!("a{n}"), what, status, 3_000_000));
            assert_eq!(told(&mut world), neither, "{what}");
        }
        // Played before the page opened.
        world.act_goes(&act("b1", "act.music_waltz", "done", 2_000_000));
        assert_eq!(told(&mut world), neither);
        world.act_goes(&act("b2", "act.music_jazz", "done", 3_000_000));
        let danced = Told {
            dance: true,
            ..neither
        };
        assert_eq!(told(&mut world), danced);
        let line = |line: &str| -> pai_msgs::HearingLine {
            serde_json::from_value(
                json!({"line": line, "start_us": 3_100_000, "until_us": 3_200_000,
                "words": "hello", "called": {"open": false}, "final": true}),
            )
            .unwrap()
        };
        world.line_over(&line("l-1"), 3_200_000);
        world.verdict(&verdict("l-1", false, 3_300_000), 3_300_000);
        assert_eq!(told(&mut world), danced);
        world.line_over(&line("l-2"), 3_400_000);
        world.verdict(&verdict("l-2", true, 3_500_000), 3_500_000);
        assert_eq!(
            told(&mut world),
            Told {
                dance: true,
                turn: true
            }
        );
        // And as it goes over the bus.
        let (topic, kind) = (WorldState::TOPIC, WorldState::declaration());
        let mut says = bus.publisher_declared(topic, &kind, "lamp_world").unwrap();
        says.publish_json(1, &world.view(9_000_000, false)).unwrap();
        assert!(Told::now(&bus, 2_000_000).dance && Told::now(&bus, 2_000_000).turn);
        assert_eq!(Told::now(&bus, 3_500_000), neither);
    }

    /// The library's dances are the acts whose own line calls them a dance.
    #[test]
    fn the_librarys_dances_have_a_dances_name() {
        let acts = concat!(env!("CARGO_MANIFEST_DIR"), "/../../acts/acts");
        let mut dances = 0;
        for file in std::fs::read_dir(acts).unwrap() {
            let path = file.unwrap().path();
            if path.extension().is_none_or(|kind| kind != "py") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let line = text.split("\"\"\"").nth(1).unwrap();
            let name = path.file_stem().unwrap().to_str().unwrap();
            assert_eq!(is_dance(name), line.contains(" dance"), "{name}: {line}");
            dances += usize::from(is_dance(name));
        }
        assert!(dances > 0);
    }

    /// #6353: Add says each tap's skill by its own installed name, the
    /// first of the page with what comes next, each later one short; its
    /// page done goes once, with the first.
    #[test]
    fn add_says_the_first_skill_then_each_later_one_short() {
        let mut pages = Pages::default();
        let tap = |pages: &mut Pages, id: &str| {
            pages
                .open(
                    &json!({"page": "add", "added": [id]}),
                    Seen::default(),
                    installed,
                )
                .unwrap();
        };
        tap(&mut pages, "sip-of-water");
        assert_eq!(
            pages.done(Seen::default()),
            Some((
                Some(json!({"page": "add"})),
                "Sip of water is on! Add more skills if you like, or tap Next to make your own."
                    .to_owned()
            ))
        );
        assert!(pages.done(Seen::default()).is_none());
        tap(&mut pages, "rest-your-eyes");
        assert_eq!(
            pages.done(Seen::default()),
            Some((None, "Rest your eyes is on too.".to_owned()))
        );
        // A new Add page starts over.
        pages
            .open(&json!({"page": null}), Seen::default(), none)
            .unwrap();
        tap(&mut pages, "rest-your-eyes");
        assert!(
            pages
                .done(Seen::default())
                .unwrap()
                .1
                .ends_with("make your own.")
        );
    }

    /// #6353: an id the lamp has not installed gets no line, and is not
    /// the page's first; nothing is installed.
    #[test]
    fn an_id_not_installed_gets_no_line() {
        let mut pages = Pages::default();
        pages
            .open(
                &json!({"page": "add", "added": ["glow-green"]}),
                Seen::default(),
                installed,
            )
            .unwrap();
        assert!(pages.done(Seen::default()).is_none());
        pages
            .open(
                &json!({"page": "add", "added": ["sip-of-water"]}),
                Seen::default(),
                installed,
            )
            .unwrap();
        assert!(
            pages
                .done(Seen::default())
                .unwrap()
                .1
                .ends_with("make your own.")
        );
    }

    /// #6366: a #6076 app's picks sent on leaving (none or several ids)
    /// still end the page: with the first installed id's line, else at
    /// once, no line. A page opened with no `added` waits for taps.
    #[test]
    fn an_old_apps_picks_on_leaving_end_the_page() {
        let mut pages = Pages::default();
        let leave = |pages: &mut Pages, ids: Value| {
            pages
                .open(
                    &json!({"page": "add", "added": ids}),
                    Seen::default(),
                    installed,
                )
                .unwrap();
        };
        pages
            .open(&json!({"page": "add"}), Seen::default(), installed)
            .unwrap();
        assert!(pages.done(Seen::default()).is_none());
        leave(&mut pages, json!([]));
        assert_eq!(
            pages.done(Seen::default()),
            Some((Some(json!({"page": "add"})), String::new()))
        );
        pages
            .open(&json!({"page": null}), Seen::default(), none)
            .unwrap();
        leave(&mut pages, json!(["glow-green", "glow-red"]));
        assert_eq!(
            pages.done(Seen::default()),
            Some((Some(json!({"page": "add"})), String::new()))
        );
        assert!(pages.done(Seen::default()).is_none());
        pages
            .open(&json!({"page": null}), Seen::default(), none)
            .unwrap();
        leave(
            &mut pages,
            json!(["glow-green", "sip-of-water", "rest-your-eyes"]),
        );
        let (data, line) = pages.done(Seen::default()).unwrap();
        assert_eq!(data, Some(json!({"page": "add"})));
        assert!(line.starts_with("Sip of water is on!"), "{line}");
    }

    /// #6353: Create says nothing here (pai-voice says the made line);
    /// done says its line once; `null` closes the page; an unknown page is
    /// refused.
    #[test]
    fn create_waits_done_says_once_and_null_closes() {
        let mut pages = Pages::default();
        let blue = light(true, "blue");
        pages
            .open(&json!({"page": "create"}), Seen::default(), none)
            .unwrap();
        assert!(pages.done(lit(&blue)).is_none());
        pages
            .open(&json!({"page": "done"}), Seen::default(), none)
            .unwrap();
        assert_eq!(
            pages.done(Seen::default()),
            Some((Some(json!({"page": "done"})), DONE.to_owned()))
        );
        pages
            .open(&json!({"page": "done"}), Seen::default(), none)
            .unwrap();
        assert!(pages.done(Seen::default()).is_none());
        pages
            .open(&json!({"page": "try"}), Seen::default(), none)
            .unwrap();
        pages
            .open(&json!({"page": null}), Seen::default(), none)
            .unwrap();
        assert!(pages.done(lit(&blue)).is_none());
        assert!(
            pages
                .open(&json!({"page": "next"}), Seen::default(), none)
                .is_err()
        );
    }

    /// Reviewer-lead's P2 on #6132: a Try page left open by an app killed
    /// before it sent `null` is let go after [`LAPSE`]; a light turned on
    /// later is no first skill.
    #[test]
    fn a_page_open_past_the_lapse_is_let_go() {
        let mut pages = Pages::default();
        let off = light(false, "warm");
        pages
            .open(&json!({"page": "try"}), lit(&off), none)
            .unwrap();
        assert!(pages.is_open());
        pages.open.as_mut().unwrap().opened_at = Instant::now()
            .checked_sub(LAPSE + Duration::from_secs(1))
            .unwrap();
        assert!(pages.done(lit(&light(true, "blue"))).is_none());
        assert!(!pages.is_open());
    }

    /// #6353: an English owner's line goes as written, no chat; any other owner's goes to the
    /// mind, these lines having no translation.
    #[test]
    fn a_line_that_has_no_translation_is_worded_by_the_mind() {
        use pai_bus::service::Server;
        let root = tempfile::tempdir_in("/tmp").unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let me = [pai_bus::Writer::same_user()];
        let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
        let mut mind = Server::bind_private(&bus, name, stem, "mind", &me).unwrap();
        say(Some(&bus), DONE, false);
        let asked = mind.recv(Duration::from_secs(10)).unwrap().expect("a note");
        let had: MindHearRequest = serde_json::from_value(asked.body.clone()).unwrap();
        had.check().unwrap();
        assert!(had.words.contains(DONE));
        mind.reply(asked, Ok(json!({"accepted": true}))).unwrap();
    }

    /// An English owner's page asks `pai-act` for its line, as it is written.
    #[test]
    fn a_pages_line_is_asked_of_pai_act() {
        let root = format!("/tmp/pagesay{}", std::process::id());
        std::fs::create_dir_all(&root).unwrap();
        let bus = pai_bus::Bus::new(&root).unwrap();
        let asks = pai_ipc::speak::fake_act(&bus, "pai-cloud.service", |_| "spoken");
        say(Some(&bus), DONE, true);
        let ask = asks.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(ask.source(), Some("part:app"));
        assert_eq!(ask.piece.unwrap().text, DONE);
        let _ = std::fs::remove_dir_all(&root);
    }
}
