//! What the lamp remembers, said as it changes (#12831, `pai_msgs::memory_told`): `memory/today`,
//! `memory/week`, `memory/rules` and a topic for each person. Made again from the pages and the store after every
//! ask that may have changed them, a forget among them, so nothing is kept here but what was last
//! said. Said once a change, and once at the start.
use crate::ahead::Clock;
use crate::pages::{CLOCK_SET_UNIX_MS, Pages};
use crate::server::Memory;
use pai_bus::{Bus, Declaration, Publisher};
use pai_msgs::memory_told::{ABOUT_BYTES, ABOUT_LINES, MemoryTold};
use pai_msgs::{
    Chapter, LastLine, MemoryOfPerson, MemoryToday, MemoryWeek, Rules, known, routines,
};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// Memory's source on the bus.
const SOURCE: &str = "memory";

/// What the store has of a person for their topic: the week the night wrote, and their last lines ([`Memory::written_of`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// Their newest week.
    pub week: Option<Chapter>,
    /// The newest lines between them and the lamp, oldest first.
    pub last: Vec<LastLine>,
}

/// One topic and what was last said on it.
struct Said<T> {
    out: Publisher,
    last: T,
}

/// The topics' one writer.
pub struct ToldOut {
    bus: Bus,
    clock: Clock,
    today: Option<Said<MemoryToday>>,
    week: Option<Said<MemoryWeek>>,
    rules: Option<Said<Rules>>,
    /// When one of the room's wishes next ends by the clock alone.
    rules_end: Option<u64>,
    people: BTreeMap<String, Option<Said<MemoryOfPerson>>>,
    /// Those the talk follows: said also while nothing is known of them, so that a later start of
    /// memory finds their topic and goes on with it.
    followed: BTreeSet<String>,
    /// The day of the last look, none while the clock wasn't set.
    day: Option<String>,
    /// Something of the last look could not be read or said: it is still to tell.
    owing: bool,
    /// The bus the eyes answer on, on the host's clock.
    eyes: PathBuf,
    /// As the eyes last said it.
    names: Names,
    /// Who the owner was at the last look: another one has other wishes on the thinking's page.
    owner: Option<Owner>,
    /// No eyes were there when they were last asked, as when the lamp starts: they still owe the names.
    owed: bool,
}

/// Everybody in the eyes' answer to `{"list": true}`, by memory's id; none when it is no such answer.
fn named(said: &Value) -> Option<Names> {
    let list = |part: &str| said[part].as_array();
    let both = list("ids")?.iter().zip(list("people")?);
    let known = both.filter_map(|(id, name)| Some((id.as_str()?, name.as_str()?)));
    Some(
        known
            .filter(|(id, _)| known::is_person_id(id))
            .map(|(id, name)| (id.to_owned(), name.to_owned()))
            .collect(),
    )
}

impl ToldOut {
    /// On the bus at `root`, on `clock`. A person whose topic is there from an earlier run is said
    /// again too, emptied when memory no longer knows them.
    pub fn on_clock(root: &Path, clock: Clock) -> io::Result<Self> {
        let bus = clock.bus(root)?;
        let people = bus
            .topics()?
            .iter()
            .filter_map(|topic| pai_msgs::person_of_topic(&topic.name))
            .map(|id| (id, None))
            .collect();
        Ok(Self {
            bus,
            clock,
            today: None,
            week: None,
            rules: None,
            rules_end: None,
            people,
            followed: BTreeSet::new(),
            day: None,
            owing: false,
            eyes: root.to_owned(),
            names: Names::new(),
            owner: None,
            owed: false,
        })
    }

    /// Whether there is something to tell at `now_unix_ms` with no ask to say so: the last look could not
    /// tell it all, it is another day than it was then, so another page is today's, or it is past the end
    /// of a wish that `memory/rules` was told with.
    pub fn to_tell(&self, pages: &Pages, now_unix_ms: u64) -> bool {
        self.owing
            || now_unix_ms >= CLOCK_SET_UNIX_MS
                && (self.day.as_ref() != Some(&pages.day_name(now_unix_ms))
                    || self.rules_end.is_some_and(|end| end <= now_unix_ms))
    }

    /// The same, asked again when `id` isn't among them: they may have met since.
    pub fn names_with(&mut self, id: &str) -> &Names {
        if !self.names.contains_key(id) {
            self.ask_the_eyes();
        }
        &self.names
    }

    /// Everybody the eyes have a name for, as they last said it.
    pub fn names(&self) -> &Names {
        &self.names
    }

    /// From now on `id`'s topic is said too: the talk asked for their page and follows it. Somebody
    /// new, or who only asked something of the lamp, is on no other list.
    pub fn follow(&mut self, id: &str) {
        self.people.entry(id.to_owned()).or_default();
        self.followed.insert(id.to_owned());
    }

    /// Says each topic that is no longer what `pages` and `store` hold at `now_unix_ms`. One that
    /// can't be read or said is still to tell ([`Self::to_tell`]), and the rest are said.
    pub fn tell(
        &mut self,
        pages: &Pages,
        store: &mut (impl Memory + ?Sized),
        now_unix_ms: u64,
    ) -> io::Result<()> {
        let told = self.tell_all(pages, store, now_unix_ms);
        self.owing = told.is_err();
        told
    }

    fn tell_all(
        &mut self,
        pages: &Pages,
        store: &mut (impl Memory + ?Sized),
        now_unix_ms: u64,
    ) -> io::Result<()> {
        let at = self.clock.now_us();
        // Before anything is read: what is read after it is without what that forget took.
        let forgot = pages.forgot();
        let mut failed = Ok(());
        // A lamp whose clock isn't set yet has no day.
        if now_unix_ms >= CLOCK_SET_UNIX_MS {
            self.day = Some(pages.day_name(now_unix_ms));
            let today = today(pages, store, now_unix_ms).and_then(|now| {
                let forgot = forgot.clone();
                let now = MemoryToday { forgot, ..now };
                let (name, declared) = (MemoryToday::TOPIC, MemoryToday::declaration());
                say(&self.bus, name, &declared, &mut self.today, now, at)
            });
            let week = pages.week(now_unix_ms).and_then(|days| {
                let forgot = forgot.clone();
                let earlier = pages.before(&days, now_unix_ms)?;
                let now = MemoryWeek {
                    days,
                    earlier,
                    forgot,
                };
                let (name, declared) = (MemoryWeek::TOPIC, MemoryWeek::declaration());
                say(&self.bus, name, &declared, &mut self.week, now, at)
            });
            failed = today.and(week);
        }
        failed = failed.and(self.tell_rules(store, now_unix_ms, at));
        if self.ask_the_eyes() {
            failed = failed.and(pages.set_up_among(|id| self.names.contains_key(id)));
        }
        let owner = owner_of(pages, &self.names);
        if self.owner != owner {
            self.owner.clone_from(&owner);
            pages.asked_changed();
        }
        match known_people(pages, store, now_unix_ms) {
            Ok(ids) => {
                for id in ids {
                    self.people.entry(id).or_default();
                }
            }
            Err(error) => failed = failed.and(Err(error)),
        }
        // Those only the owner's name file knows have a topic once something is known of them.
        if let Some((id, _)) = &owner {
            self.people.entry(id.clone()).or_default();
        }
        for (id, said) in &mut self.people {
            let who = who_is(id, owner.as_ref(), &self.names);
            let may = may_have_set_up(id, pages, &self.names);
            let now = person(pages, store, id, who, now_unix_ms);
            let read = said.is_some() || self.followed.contains(id);
            let forgot = forgot.clone();
            let told = now.and_then(|now| {
                let now = MemoryOfPerson {
                    forgot,
                    may_have_set_up: may,
                    ..now
                };
                say_of(&self.bus, id, said, read, now, at)
            });
            failed = failed.and(told);
        }
        failed
    }

    /// Says `memory/rules`, also before the clock is set: the light may go out before then.
    fn tell_rules(
        &mut self,
        store: &mut (impl Memory + ?Sized),
        now_unix_ms: u64,
        at_us: u64,
    ) -> io::Result<()> {
        let (now, end) = crate::asked::rules(store, now_unix_ms)
            .ok_or_else(|| io::Error::other("the room's wishes could not be read"))?;
        let (name, declared) = (Rules::TOPIC, Rules::declaration());
        say(&self.bus, name, &declared, &mut self.rules, now, at_us)?;
        self.rules_end = end;
        Ok(())
    }

    /// Asks the eyes for everybody's name: whether they said them. Eyes that don't answer have told
    /// nothing new.
    fn ask_the_eyes(&mut self) -> bool {
        let within = crate::ahead::EYES_WITHIN;
        let said = pai_ipc::eyes_who::ask(&self.eyes, SOURCE, &json!({"list": true}), within);
        self.owed = matches!(&said, Err(error) if error.kind() == io::ErrorKind::NotConnected);
        let names = said.ok().as_ref().and_then(named);
        let answered = names.is_some();
        self.names = names.unwrap_or_else(|| std::mem::take(&mut self.names));
        answered
    }

    /// Whether eyes that weren't there when they were asked are there now, and have said the names.
    /// While they aren't, the ask ends at once.
    pub fn eyes_came(&mut self) -> bool {
        self.owed && self.ask_the_eyes()
    }

    /// Says `id`'s topic alone, if it is no longer what is known of them: after a line of theirs was
    /// kept, which changes nothing else that is told. The eyes are asked only for somebody who has
    /// no name yet, as they may have met since.
    pub fn tell_of(
        &mut self,
        id: &str,
        pages: &Pages,
        store: &mut (impl Memory + ?Sized),
        now_unix_ms: u64,
    ) -> io::Result<()> {
        let told = self.tell_one(id, pages, store, now_unix_ms);
        self.owing |= told.is_err();
        told
    }

    fn tell_one(
        &mut self,
        id: &str,
        pages: &Pages,
        store: &mut (impl Memory + ?Sized),
        now_unix_ms: u64,
    ) -> io::Result<()> {
        if !self.names.contains_key(id) {
            self.ask_the_eyes();
        }
        let at = self.clock.now_us();
        let forgot = pages.forgot();
        let owner = owner_of(pages, &self.names);
        let who = who_is(id, owner.as_ref(), &self.names);
        let now = person(pages, store, id, who, now_unix_ms)?;
        let now = MemoryOfPerson {
            forgot,
            may_have_set_up: may_have_set_up(id, pages, &self.names),
            ..now
        };
        let said = self.people.entry(id.to_owned()).or_default();
        let read = said.is_some() || self.followed.contains(id);
        say_of(&self.bus, id, said, read, now, at)
    }
}

/// Says `now` on `id`'s topic, unless it is what was last said there, or nothing ever was known and
/// nobody reads it (`read`: it was said before, or the talk follows it).
fn say_of(
    bus: &Bus,
    id: &str,
    said: &mut Option<Said<MemoryOfPerson>>,
    read: bool,
    now: MemoryOfPerson,
    at: u64,
) -> io::Result<()> {
    let topic = pai_msgs::person_topic(id).ok_or(io::ErrorKind::InvalidInput)?;
    if !read && now.nothing_known() && bus.latest(&topic)?.is_none() {
        return Ok(());
    }
    say(bus, &topic, &MemoryOfPerson::declaration(), said, now, at)
}

/// Everybody the eyes have a name for, by memory's id.
pub type Names = BTreeMap<String, String>;

/// The owner's id, and their name when there is one.
pub(crate) type Owner = (String, Option<String>);

/// The owner: whoever the eyes know by the name typed when the lamp was set up, else whoever said that it
/// was them (contract 0.366). The typed name goes first, so that nobody's yes stands in the way of the one
/// it is the name of. The eyes keep a person's id under a new name, and an id is made of the first one, so
/// a new name changes nothing.
pub(crate) fn owner_of(pages: &Pages, names: &Names) -> Option<Owner> {
    let typed = pages.owner_name();
    if let Some(typed) = &typed {
        let same = |of: &str| of.trim().to_lowercase() == typed.trim().to_lowercase();
        if let Some((id, _)) = names.iter().find(|(_, of)| same(of)) {
            return Some((id.clone(), Some(typed.clone())));
        }
        let id = known::person_id(typed);
        if let Some(now) = names.get(&id) {
            return Some((id, Some(now.clone())));
        }
    }
    if let Some(id) = pages.set_up().by {
        let name = names.get(&id).cloned();
        return Some((id, name));
    }
    typed.map(|typed| (known::person_id(&typed), Some(typed)))
}

/// Whether it may have been `id` who set the lamp up: the eyes know them, and nobody they know is the owner,
/// and `id` hasn't said that it wasn't them. The typed name itself is told to nobody.
pub(crate) fn may_have_set_up(id: &str, pages: &Pages, names: &Names) -> bool {
    let known = |id: &str| names.contains_key(id);
    known(id)
        && !owner_of(pages, names).is_some_and(|(owner, _)| known(&owner))
        && !pages.set_up().not_by.iter().any(|not| not == id)
}

/// The name of `id`, if there is one, and whether they are the owner.
pub(crate) fn who_is<'a>(
    id: &str,
    owner: Option<&'a Owner>,
    names: &'a Names,
) -> (Option<&'a str>, bool) {
    let own = owner.filter(|(owner, _)| owner == id);
    let name = own.and_then(|(_, name)| name.as_ref());
    let name = name.or_else(|| names.get(id));
    (name.map(String::as_str), own.is_some())
}

/// The speaker's name for their own learned page, even before their first list exists.
/// Use the same identity mapping as the person topic, without exposing the rest of the profile.
pub(crate) fn learned_name(pages: &Pages, id: &str, names: &Names) -> Option<String> {
    let owner = owner_of(pages, names);
    who_is(id, owner.as_ref(), names).0.map(str::to_owned)
}

/// All of it as it is at `now_unix_ms`, `who`'s too when asked for: read as the topics' are, and
/// answered to the one who asked, so a reader that starts late has it at once.
pub fn now(
    pages: &Pages,
    store: &mut (impl Memory + ?Sized),
    who: Option<&str>,
    names: &Names,
    now_unix_ms: u64,
) -> io::Result<MemoryTold> {
    let forgot = pages.forgot();
    let owner = owner_of(pages, names);
    let person = who.map(|id| {
        let who = who_is(id, owner.as_ref(), names);
        person(pages, store, id, who, now_unix_ms).map(|now| MemoryOfPerson {
            forgot: forgot.clone(),
            may_have_set_up: may_have_set_up(id, pages, names),
            ..now
        })
    });
    let person = person.transpose()?;
    // A lamp whose clock isn't set yet has no day.
    if now_unix_ms < CLOCK_SET_UNIX_MS {
        return Ok(MemoryTold {
            person,
            today: MemoryToday {
                forgot: forgot.clone(),
                ..MemoryToday::default()
            },
            week: MemoryWeek {
                forgot,
                ..MemoryWeek::default()
            },
        });
    }
    let days = pages.week(now_unix_ms)?;
    Ok(MemoryTold {
        person,
        today: MemoryToday {
            forgot: forgot.clone(),
            ..today(pages, store, now_unix_ms)?
        },
        week: MemoryWeek {
            earlier: pages.before(&days, now_unix_ms)?,
            days,
            forgot,
        },
    })
}

/// Says `now` on `topic` unless it is what was last said.
fn say<T: PartialEq + Serialize>(
    bus: &Bus,
    topic: &str,
    declared: &Declaration,
    said: &mut Option<Said<T>>,
    now: T,
    at_us: u64,
) -> io::Result<()> {
    if said.as_ref().is_some_and(|said| said.last == now) {
        return Ok(());
    }
    // Opened again after a failure, so that the next call says it whole.
    let mut out = match said.take() {
        Some(said) => said.out,
        None => bus.publisher_declared(topic, declared, SOURCE)?,
    };
    out.publish_json(at_us, &now)?;
    *said = Some(Said { out, last: now });
    Ok(())
}

fn today(
    pages: &Pages,
    store: &mut (impl Memory + ?Sized),
    now_unix_ms: u64,
) -> io::Result<MemoryToday> {
    let page = pages.answer(&pai_msgs::memory_page::Page::Today, now_unix_ms)?;
    Ok(MemoryToday {
        day: pages.day_name(now_unix_ms),
        text: page.text,
        asked: asked(store, None, now_unix_ms)?,
        ..MemoryToday::default()
    })
}

fn asked(
    store: &mut (impl Memory + ?Sized),
    person: Option<&str>,
    now_unix_ms: u64,
) -> io::Result<Vec<pai_msgs::memory_asked::Asked>> {
    crate::asked::list(store, person, now_unix_ms)
        .ok_or_else(|| io::Error::other("what was asked could not be read"))
}

/// Memory's ids of everybody the store or a page knows, or who was seen saying a line.
fn known_people(
    pages: &Pages,
    store: &mut (impl Memory + ?Sized),
    now_unix_ms: u64,
) -> io::Result<Vec<String>> {
    let answer = store.answer(json!({"op": "status"}).to_string().as_bytes(), now_unix_ms);
    let answer: Value = serde_json::from_str(&answer.line)?;
    let people = answer["people"]
        .as_array()
        .ok_or_else(|| io::Error::other("the people could not be read"))?;
    let mut ids = pages.people()?;
    // Somebody may have only talked: no page, and nothing kept of their own.
    ids.extend(store.heard_people()?);
    ids.extend(
        people
            .iter()
            .filter_map(|one| one["person"].as_str())
            .map(str::to_owned),
    );
    ids.retain(|id| known::is_person_id(id));
    Ok(ids)
}

/// Of an answer the one person alone, for the thinking (contract 0.245): the day and the week are the
/// talk's.
pub fn one_alone(told: MemoryTold) -> MemoryTold {
    MemoryTold {
        person: told.person,
        ..MemoryTold::default()
    }
}

/// What is known of `id`, whose name is `name` when there is one, and who is the owner or not.
/// Nothing known, or all of it forgotten, is nothing at all: the name isn't told alone.
fn person(
    pages: &Pages,
    store: &mut (impl Memory + ?Sized),
    id: &str,
    (name, owner): (Option<&str>, bool),
    now_unix_ms: u64,
) -> io::Result<MemoryOfPerson> {
    let mut page = String::new();
    // The owner's page is kept as the owner's, not by their id.
    if owner {
        page.push_str(&pages.page_of("owner")?);
    }
    page.push_str(&pages.page_of(id)?);
    let written = store.written_of(id)?;
    let known = MemoryOfPerson {
        about: about(&page),
        week: written.week,
        last: written.last,
        owner,
        asked: asked(store, Some(id), now_unix_ms)?,
        ..MemoryOfPerson::default()
    };
    let name = name.filter(|_| !known.nothing_known());
    Ok(MemoryOfPerson {
        name: name.map(str::to_owned),
        ..known
    })
}

/// A person's page within a profile's bound: their routines first and whole, then the notes. When it
/// is too long, the oldest notes give way. Who they are is `pai-learn`'s list alone (contract 0.287).
pub fn about(page: &str) -> String {
    let mut head = String::new();
    let usual = routines::of_page(page);
    if !usual.is_empty() {
        head.push_str(routines::HEADING);
        head.push('\n');
        for routine in usual.iter().take(routines::MOST) {
            let line = format!("{routine}\n");
            if head.len() + line.len() < ABOUT_BYTES {
                head.push_str(&line);
            }
        }
        head.push('\n');
    }
    let notes: Vec<&str> = page
        .lines()
        .filter(|line| {
            let line = line.trim();
            !line.is_empty() && !line.starts_with('#') && routines::Routine::parse(line).is_none()
        })
        .collect();
    let mut out = head;
    let mut bytes = ABOUT_BYTES - out.len();
    let lines = ABOUT_LINES - out.lines().count();
    let newest: Vec<&str> = notes
        .iter()
        .rev()
        .take(lines)
        .take_while(|note| {
            let fits = note.len() < bytes;
            bytes -= if fits { note.len() + 1 } else { 0 };
            fits
        })
        .copied()
        .collect();
    for note in newest.iter().rev() {
        out.push_str(note);
        out.push('\n');
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests;
