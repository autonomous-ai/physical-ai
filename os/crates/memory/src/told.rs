//! What the lamp remembers, said as it changes (#12831, `pai_msgs::memory_told`): `memory/today`,
//! `memory/week` and a topic for each person. Made again from the pages and the store after every
//! ask that may have changed them, a forget among them, so nothing is kept here but what was last
//! said. Said once a change, and once at the start.
use crate::ahead::Clock;
use crate::pages::{CLOCK_SET_UNIX_MS, Pages};
use crate::server::Memory;
use pai_bus::{Bus, Declaration, Publisher};
use pai_msgs::memory_told::{ABOUT_BYTES, ABOUT_LINES};
use pai_msgs::{Chapter, LastLine, MemoryOfPerson, MemoryToday, MemoryWeek, known, routines};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

/// Memory's source on the bus.
const SOURCE: &str = "memory";

/// What the store has of a person for their topic: what the night wrote, and their last lines ([`Memory::written_of`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// Who they are, in a few sentences.
    pub summary: String,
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
    people: BTreeMap<String, Option<Said<MemoryOfPerson>>>,
    /// The day of the last look, none while the clock wasn't set.
    day: Option<String>,
    /// The bus the eyes answer on, on the host's clock.
    eyes: PathBuf,
    /// Everybody the eyes have a name for, by memory's id, as they last said it.
    names: BTreeMap<String, String>,
}

/// Everybody in the eyes' answer to `{"list": true}`, by memory's id; none when it is no such answer.
fn named(said: &Value) -> Option<BTreeMap<String, String>> {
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
            people,
            day: None,
            eyes: root.to_owned(),
            names: BTreeMap::new(),
        })
    }

    /// Whether `now_unix_ms` is on another day than the last look was, so another page is today's.
    pub fn day_turned(&self, pages: &Pages, now_unix_ms: u64) -> bool {
        now_unix_ms >= CLOCK_SET_UNIX_MS && self.day.as_ref() != Some(&pages.day_name(now_unix_ms))
    }

    /// Says each topic that is no longer what `pages` and `store` hold at `now_unix_ms`. One that
    /// can't be read or said is tried again at the next call, and the rest are said.
    pub fn tell(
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
                let now = MemoryWeek { days, forgot };
                let (name, declared) = (MemoryWeek::TOPIC, MemoryWeek::declaration());
                say(&self.bus, name, &declared, &mut self.week, now, at)
            });
            failed = today.and(week);
        }
        let owner = pages.owner_name();
        let within = crate::ahead::EYES_WITHIN;
        let said = pai_ipc::eyes_who::ask(&self.eyes, SOURCE, &json!({"list": true}), within);
        // Eyes that don't answer have told nothing new.
        if let Some(names) = said.ok().as_ref().and_then(named) {
            self.names = names;
        }
        // The eyes keep a person's id under a new name, so theirs goes first.
        let owner = owner.map(|name| {
            let kept = (self.names.iter())
                .find(|(_, of)| of.trim().to_lowercase() == name.trim().to_lowercase());
            let id = kept.map_or_else(|| known::person_id(&name), |(id, _)| id.clone());
            (id, name)
        });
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
            let own = owner.as_ref().filter(|(owner, _)| owner == id);
            let name = own.map(|(_, name)| name).or_else(|| self.names.get(id));
            let who = (name.map(String::as_str), own.is_some());
            let told = person(pages, store, id, who, now_unix_ms).and_then(|now| {
                let topic = pai_msgs::person_topic(id).ok_or(io::ErrorKind::InvalidInput)?;
                if said.is_none() && now.nothing_known() && self.bus.latest(&topic)?.is_none() {
                    return Ok(());
                }
                let forgot = forgot.clone();
                let now = MemoryOfPerson { forgot, ..now };
                say(
                    &self.bus,
                    &topic,
                    &MemoryOfPerson::declaration(),
                    said,
                    now,
                    at,
                )
            });
            failed = failed.and(told);
        }
        failed
    }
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
        about: about(&page, &written.summary),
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

/// A person's page and summary within a profile's bound: their routines first and whole, then who
/// they are, then the notes. When it is too long, the end of the summary and the oldest notes give
/// way, neither to less than half of the room when the other needs more.
pub fn about(page: &str, summary: &str) -> String {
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
    let room = ABOUT_BYTES - head.len();
    let needed: usize = notes.iter().map(|note| note.len() + 1).sum();
    let mut out = head;
    // Its line end, and one empty line after it.
    let summary = sentences(
        summary,
        (room / 2).max(room.saturating_sub(needed)).max(2) - 2,
    );
    if !summary.is_empty() {
        out.push_str(&summary);
        out.push_str("\n\n");
    }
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

/// `text` on one line, or as many of its first whole sentences as fit in `most` bytes.
fn sentences(text: &str, most: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.len() <= most {
        return text;
    }
    let end = text
        .char_indices()
        .take_while(|(at, _)| *at < most)
        .filter(|(at, c)| matches!(c, '.' | '!' | '?') && text[at + 1..].starts_with(' '))
        .last();
    end.map_or_else(String::new, |(at, _)| text[..=at].to_owned())
}

#[cfg(test)]
mod tests;
