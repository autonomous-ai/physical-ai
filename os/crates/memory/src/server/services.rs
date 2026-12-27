//! Bus calls share the sockets' single store owner. The service library checks
//! the datagram's unit and uid, deadline and call_id before delivery. Never
//! trust the source header or a field in the caller's JSON for authorization.
mod night;

use super::{Memory, Server};
use crate::protocol;
use pai_bus::{
    Bus,
    service::{self, Writer},
};
use pai_msgs::memory_moment::Moment;
use pai_msgs::memory_told::SaidOfSetUp;
use serde_json::Value;
use std::{io, path::Path, time::Duration};

const CLOUD: Writer = Writer::new("pai-cloud.service", "pai");
const CONTROL: Writer = Writer::new("pai-control.service", "pai");
/// Brain v3's mind (`pai-mind`, run as `pai`): it recalls, takes
/// what was recalled ahead of the turn (`crate::ahead`), keeps what a person
/// asks it to keep (`remember`) and journals each line it answers (`append`,
/// on `memory/remember`: the talk has no other writer in Brain v3, the PM's
/// 21:18 item 3 on #12464), and has one thing of the room's forgotten when a
/// person asks (`forget_about`, contract 0.105). It also keeps what a person
/// asks of the lamp from then on (`asked`) and takes one back (`asked_back`,
/// `crate::asked`), and has everything of one person's forgotten when they ask
/// ([`forgets_them`], contract 0.297). No other forget.
const MIND: Writer = Writer::new("pai-mind.service", "pai");
/// `memory/person`'s one caller (#10709's A42): `pai-skills`, run as `pai`,
/// for a skill's read gate.
const SKILLS: Writer = Writer::new("pai-skills.service", "pai");
/// The stream (the Dec 22 build, contract 0.33), root's as the voice is:
/// `memory/page`'s one caller (piece 13), and, for its opening, a caller of
/// `memory/recall` too. Its one write is a moment kept for good with its
/// picture (`memory/remember`'s `moment`, contract 0.103). Its one forget takes one back that was asked for once
/// (`asked_back`, contract 0.433), when somebody has heard it.
const THOUGHT: Writer = Writer::new("pai-thought.service", "root");
/// The tasks' runner, the night's tidy among its runs: a person's routines (`memory/routines`).
const TASKS: Writer = Writer::new("pai-tasks.service", "pai");
/// What `pai-learn` learns about the people (contract 0.100), root's as the
/// stream is, since it reads the voice's model settings: it reads the talk
/// that's new (`said_after`, on `memory/recall`), reads its own list
/// back (`memory/page`'s `learned`), and writes it (`learned`, on
/// `memory/remember`), which replaces the `learned` page. And it has the days that are over written
/// down (`memory/night`, contract 0.295). Nothing else.
const LEARN: Writer = Writer::new("pai-learn.service", "root");
/// The shared action layer (the Dec 22 build, piece A): the one writer of each part's request, the
/// stream's notes among them (`memory/note`).
const ACT: Writer = Writer::new("pai-act.service", "pai");

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    Remember,
    Recall,
    Forget,
    /// A person's name, to its named caller alone (#10709's A42).
    Person,
    /// A page of what the lamp remembers, to the stream alone (piece 13).
    Page,
    /// A person's routines, from the night's tidy in `pai-tasks` alone ("Routines").
    Routines,
    /// A note the stream keeps, from `pai-act` alone (piece I).
    Note,
    /// A row of what the lamp did and why (contract 0.124), from the three that ask and act.
    Record,
    /// What is still to be written about the people, from `pai-learn` alone (contract 0.295).
    Night,
}

impl Operation {
    pub(super) fn descriptor(self) -> (&'static str, &'static str, &'static [Writer]) {
        match self {
            Self::Remember => (
                "memory/remember",
                "pai_msgs/Remember",
                &[MIND, LEARN, THOUGHT],
            ),
            Self::Recall => (
                "memory/recall",
                "pai_msgs/Recall",
                &[MIND, THOUGHT, LEARN, CONTROL],
            ),
            Self::Forget => (
                "memory/forget",
                "pai_msgs/Forget",
                &[CLOUD, CONTROL, MIND, THOUGHT],
            ),
            Self::Person => (
                pai_msgs::memory_person::SERVICE,
                pai_msgs::memory_person::TYPE,
                &[SKILLS],
            ),
            Self::Page => (
                pai_msgs::memory_page::SERVICE,
                pai_msgs::memory_page::TYPE,
                &[THOUGHT, MIND, LEARN],
            ),
            Self::Routines => (
                pai_msgs::routines::SERVICE,
                pai_msgs::routines::TYPE,
                &[TASKS],
            ),
            Self::Note => (
                pai_msgs::memory_note::SERVICE,
                pai_msgs::memory_note::TYPE,
                &[ACT],
            ),
            Self::Record => (
                pai_msgs::memory_record::SERVICE,
                pai_msgs::memory_record::TYPE,
                &[THOUGHT, MIND, ACT],
            ),
            Self::Night => (
                pai_msgs::memory_night::SERVICE,
                pai_msgs::memory_night::TYPE,
                &[LEARN],
            ),
        }
    }

    // Select the operation *before* handing anything to the common decoder.
    // In particular a read cannot smuggle a write or bypass deduplication.
    pub(super) fn line(self, unit: Option<&str>, mut body: Value) -> Result<Vec<u8>, String> {
        let denied = || "not allowed".to_owned();
        // What a person asked of the lamp from then on, and one of it taken back
        // (`crate::asked`): the mind's, each in its one shape. The stream takes back what was asked for once.
        let stream = unit == Some(THOUGHT.unit);
        if unit == Some(MIND.unit) || stream && self == Self::Forget {
            use pai_msgs::memory_asked::{KEEP, TAKE_BACK};
            let own = match (self, body["op"].as_str()) {
                (Self::Remember, Some(KEEP)) => Some(crate::asked::keep(&body)),
                (Self::Forget, Some(TAKE_BACK)) => Some(crate::asked::take_back(&body)),
                _ => None,
            };
            if let Some(own) = own {
                return own
                    .map(|line| line.to_string().into_bytes())
                    .ok_or_else(denied);
            }
        }
        let object = body.as_object_mut().ok_or_else(denied)?;
        let op = object.get("op").and_then(Value::as_str);
        match self {
            Self::Recall if unit == Some(MIND.unit) || unit == Some(THOUGHT.unit) => {
                if object.contains_key("op") && op != Some("recall") {
                    return Err(denied());
                }
                object.insert("op".into(), "recall".into());
            }
            // The mind's two writes, on the one write service: a thing kept
            // (`remember`, the default) or a line it answered (`append`),
            // with who said it once the eyes know them (`whose`) and what was
            // looked up for it once that is told (`found`).
            Self::Remember if unit == Some(MIND.unit) => match op {
                // In place of a kept thing, by the number a recall gave it (0.239).
                None | Some("remember") if object.contains_key("replaces") => {
                    object.insert("op".into(), "correct".into());
                }
                // What somebody says again in the same words is one kept thing, of the last time.
                None | Some("remember") => {
                    object.insert("op".into(), "keep".into());
                }
                Some("append" | "whose" | "found") => {}
                Some(_) => return Err(denied()),
            },
            // `pai-learn`'s two reads of the store: the talk after the last
            // exchange it read, of whoever is asked (the room's when none),
            // and who said something, to begin near each one's newest.
            // Its `learned` write never reaches the store (`Server::call`).
            Self::Recall
                if unit == Some(LEARN.unit) && matches!(op, Some("said_after" | "said_by")) => {}
            // One thing of the room's, by its key words, or all of the person's who asks, and no
            // other forget.
            Self::Forget if unit == Some(MIND.unit) => {
                if forgets_them(object).is_none() && forgotten_subjects(object).is_none() {
                    return Err(denied());
                }
            }
            Self::Forget if stream => return Err(denied()),
            Self::Forget
                if (unit == Some(CLOUD.unit) && op == Some("forget_person"))
                    || (unit == Some(CONTROL.unit)
                        && op == Some(pai_msgs::app_fact::FORGET_OP)) =>
            {
                // The same strict shape and ID checks as forget.sock, with
                // each caller limited to its own operation.
                return protocol::narrow(body.to_string().as_bytes()).map_err(|_| denied());
            }
            _ => return Err(denied()),
        }
        Ok(body.to_string().into_bytes())
    }

    pub(super) fn result(self, line: &str) -> Result<Value, String> {
        let mut value: Value = serde_json::from_str(line).map_err(|_| "bad response")?;
        if value["ok"] != true {
            // Only a code may appear in the public completion receipt.
            return Err(value["error"].as_str().unwrap_or("failed").to_owned());
        }
        if self == Self::Forget {
            // The socket answer can also carry history continuation tokens.
            // Keep those and any future private fields off the reply.
            value
                .as_object_mut()
                .ok_or("bad response")?
                .retain(|key, _| matches!(key.as_str(), "ok" | "removed" | "rules" | "unseen"));
        }
        Ok(value)
    }
}

/// The folded key words of a `forget_about`, `{"op", "about": [[word]], "speaker"?}`
/// exactly, `speaker` being who asked it (contract 0.278): at most 4 subjects of at most 6 words of at most 64 bytes, and at
/// least one of each. None for any other shape.
fn forgotten_subjects(ask: &serde_json::Map<String, Value>) -> Option<Vec<Vec<String>>> {
    let speaker = ask.get("speaker");
    if ask.len() != 2 + usize::from(speaker.is_some())
        || ask.get("op")?.as_str()? != "forget_about"
        || speaker.is_some_and(|who| !who.is_string())
    {
        return None;
    }
    let about: Vec<Vec<String>> = serde_json::from_value(ask.get("about")?.clone()).ok()?;
    let subjects = crate::subjects::subjects_of(&about);
    let fits = (1..=4).contains(&about.len())
        && subjects.len() == about.len()
        && about
            .iter()
            .all(|words| words.len() <= 6 && words.iter().all(|word| word.len() <= 64));
    fits.then_some(subjects)
}

/// The single store owner checks the current lines before a forget can invalidate
/// a page or the day's record. No other request runs between this and the write.
/// A number permits only a line which still matches the words of this ask.
fn check_whole(
    store: &(impl Memory + ?Sized),
    subjects: &[Vec<String>],
    whole: Value,
) -> Result<Option<Vec<u8>>, String> {
    let numbers: Vec<u64> = serde_json::from_value(whole).map_err(|_| "not allowed")?;
    let together = store.together(subjects).map_err(|_| "unavailable")?;
    if numbers
        .iter()
        .any(|number| !together.iter().any(|(id, _)| id == number))
    {
        return Err("changed_since".into());
    }
    if together.iter().all(|(id, _)| numbers.contains(id)) {
        return Ok(None);
    }
    let lines: Vec<_> = together
        .into_iter()
        .map(|(number, text)| serde_json::json!({"number":number,"text":text}))
        .collect();
    let reply = serde_json::to_vec(&lines).map_err(|_| "unavailable")?;
    if reply.len() > crate::days_protocol::ROOM_ANSWER {
        return Err("too_much".into());
    }
    Ok(Some(reply))
}

/// Whose everything the mind has forgotten, at their own "forget everything about me":
/// `{"op": "forget_person", "person": "p-…", "said": true}` exactly, so what they said in the room
/// goes too. None for any other shape.
fn forgets_them(ask: &serde_json::Map<String, Value>) -> Option<&str> {
    let person = ask.get("person")?.as_str()?;
    (ask.len() == 3
        && ask.get("op")?.as_str()? == "forget_person"
        && ask.get("said") == Some(&Value::Bool(true))
        && pai_msgs::known::is_person_id(person))
    .then_some(person)
}

/// `pai-learn`'s `learned` ask.
enum Learned {
    /// `{"op": "learned", "begin": true}`: the list's mark, before the talk is read.
    Begin,
    /// `{"op": "learned", "from": MARK, "list": [text]}`: the room's list made since that mark,
    /// or, with `person`, that person's.
    List(u64, Option<String>, Vec<String>, Option<u64>),
}

/// `body` as one of [`Learned`] exactly, at most [`crate::pages::MOST_LEARNED_ENTRIES`] texts;
/// none for any other shape.
fn learned_ask(body: &Value) -> Option<Learned> {
    let ask = body.as_object()?;
    if ask.get("op")?.as_str()? != "learned" {
        return None;
    }
    if ask.len() == 2 && ask.get("begin") == Some(&Value::Bool(true)) {
        return Some(Learned::Begin);
    }
    let person = match ask.get("person") {
        None => None,
        Some(id) => Some(
            id.as_str()
                .filter(|id| pai_msgs::memory_page::person_id(id))?
                .to_owned(),
        ),
    };
    let through = match ask.get("through") {
        None => None,
        Some(id) if person.is_some() => Some(id.as_u64().filter(|id| *id > 0)?),
        Some(_) => return None,
    };
    if ask.len() != 3 + usize::from(person.is_some()) + usize::from(through.is_some()) {
        return None;
    }
    let from = ask.get("from")?.as_u64()?;
    let list = ask.get("list")?.as_array()?;
    if list.len() > crate::pages::MOST_LEARNED_ENTRIES {
        return None;
    }
    let list: Option<Vec<String>> = list
        .iter()
        .map(|entry| entry.as_str().map(str::to_owned))
        .collect();
    Some(Learned::List(from, person, list?, through))
}

impl Server {
    pub fn bind_services(&mut self, root: &Path) -> io::Result<()> {
        let bus = Bus::new(root)?;
        self.bind_with(|op| {
            let (name, ty, writers) = op.descriptor();
            // Every service private, forget too (the PM's 14 Dec ruling: a
            // deletion request is private): only memory receives a forget ask, never an observer,
            // and a caller that names memory's own user as its server knows
            // the reply is memory's.
            service::Server::bind_private(&bus, name, ty, "memory", writers)
        })
    }

    fn bind_with(
        &mut self,
        mut bind: impl FnMut(Operation) -> io::Result<service::Server>,
    ) -> io::Result<()> {
        let mut services = Vec::new();
        for op in [
            Operation::Remember,
            Operation::Recall,
            Operation::Forget,
            Operation::Person,
            Operation::Page,
            Operation::Routines,
            Operation::Note,
            Operation::Record,
            Operation::Night,
        ] {
            services.push((op, bind(op)?));
        }
        self.listener.set_nonblocking(true)?;
        self.services = services;
        Ok(())
    }

    /// The owner's name from memory's credential: none without one, or with
    /// a file that holds no fit name. Never logged.
    fn owner_person(&self) -> pai_msgs::memory_person::Person {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        let read = self.owner_file.as_ref().is_some_and(|file| {
            std::fs::File::open(file)
                .and_then(|file| {
                    file.take(pai_msgs::memory_person::MOST_BYTES as u64 + 1)
                        .read_to_end(&mut bytes)
                })
                .is_ok()
        });
        if read {
            pai_msgs::memory_person::Person::of_file(&bytes)
        } else {
            pai_msgs::memory_person::Person::default()
        }
    }

    /// Memory's id of whose lamp it is, when it knows.
    fn owner_id(&self) -> Option<String> {
        let nobody = crate::told::Names::new();
        let names = self.told.as_ref().map_or(&nobody, |told| told.names());
        crate::told::owner_of(self.pages.as_deref()?, names).map(|(id, _)| id)
    }

    /// Lets go the answers kept for a retry of a read: one from before a forget
    /// or a write is never given again.
    pub(super) fn clear_recalls(&mut self) {
        for (op, server) in &mut self.services {
            if matches!(op, Operation::Recall | Operation::Page) {
                server.clear_replies();
            }
        }
    }

    /// Answers one call. True when it may have changed what is told (`crate::told`), to be told
    /// after it: a line of the talk kept is no such call, and every answer keeps one. A forget tells
    /// it itself, before it is said on `memory/forgot`.
    pub(super) fn call(
        &mut self,
        index: usize,
        store: &mut (impl Memory + ?Sized),
        clock: &mut dyn FnMut() -> u64,
        log: &mut dyn FnMut(&str),
        health: Option<&crate::health::State>,
    ) -> bool {
        let (op, server) = &mut self.services[index];
        let op = *op;
        let mut request = match server.recv(Duration::ZERO) {
            Ok(Some(request)) => request,
            Ok(None) => return false,
            Err(_) => {
                log("memory service receive failed");
                return false;
            }
        };
        // Before any other recall path, including a prefetched answer. The
        // door may ask only this one question, never for a name or words.
        let unit = request.caller.unit.as_deref();
        if op == Operation::Recall
            && (unit == Some(CONTROL.unit) || request.body.get("is_owner").is_some())
        {
            let id = request.body["is_owner"].as_str();
            let door_check = unit == Some(CONTROL.unit)
                && request
                    .body
                    .as_object()
                    .is_some_and(|fields| fields.len() == 1)
                && id.is_some_and(pai_msgs::known::is_person_id);
            let result = if door_check || unit == Some(MIND.unit) {
                let owner = self
                    .who_set_up()
                    .is_some_and(|(owner, _)| Some(owner.as_str()) == id);
                Ok(serde_json::json!({"owner":owner}))
            } else {
                Err("not allowed".to_owned())
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // A person's name (#10709's A42): only the owner's, only to
        // `pai-skills`, from memory's own credential, never the store. The
        // library already took the call only from the unit it names; this
        // checks again, as every other answer here does.
        if op == Operation::Person {
            let result = if request.caller.unit.as_deref() == Some(SKILLS.unit)
                && pai_msgs::memory_person::asks_owner(&request.body)
            {
                let person = self.owner_person();
                serde_json::to_value(person).map_err(|_| "failed".to_owned())
            } else {
                Err("not allowed".to_owned())
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // `pai-learn`'s list (contract 0.100): the whole `learned` page,
        // replaced, from it alone; never the store, and nothing else of its.
        if op == Operation::Remember && request.caller.unit.as_deref() == Some(LEARN.unit) {
            let result = match (learned_ask(&request.body), self.pages.as_ref()) {
                (Some(Learned::Begin), Some(pages)) => {
                    Ok(serde_json::json!({"ok": true, "from": pages.list_mark()}))
                }
                // Something was forgotten since the talk was read.
                (Some(Learned::List(from, ..)), Some(pages)) if from != pages.list_mark() => {
                    Err("forgotten".to_owned())
                }
                (Some(Learned::List(_, person, list, through)), Some(pages)) => pages
                    .learned_through(person.as_deref(), &list, through)
                    .map(|kept| serde_json::json!({"ok": true, "kept": kept}))
                    .map_err(|_| "failed".to_owned()),
                (Some(_), None) => Err("none".to_owned()),
                (None, _) => Err("not allowed".to_owned()),
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // A moment kept for good (contract 0.103), from the stream alone and
        // nothing else of its: the page and its picture, never the store.
        if op == Operation::Remember && request.caller.unit.as_deref() == Some(THOUGHT.unit) {
            let moment = serde_json::from_value::<Moment>(request.body.take());
            let picture = request.attachment(pai_msgs::memory_moment::MOST_BYTES);
            let result = match (moment, picture, self.pages.as_ref()) {
                (Ok(moment), Ok(Some(jpeg)), Some(pages)) if moment.check().is_ok() => pages
                    .moment(&moment, &jpeg)
                    .map(|()| serde_json::json!({"ok": true}))
                    .map_err(str::to_owned),
                (Ok(_), Ok(None), _) => Err("no_picture".to_owned()),
                (_, _, None) => Err("none".to_owned()),
                _ => Err("not allowed".to_owned()),
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // All that is told (contract 0.239), as it is now: to the talk alone, from the pages and
        // the store. The thinking has the one person it asks for, and neither the days nor the week
        // (0.245). The unit is checked again here, as for a page.
        let unit = request.caller.unit.as_deref();
        let talk = unit == Some(MIND.unit);
        if op == Operation::Page
            && (talk || unit == Some(THOUGHT.unit))
            && let Some(who) =
                pai_msgs::MemoryTold::asked(&request.body).filter(|who| talk || who.is_some())
        {
            if let (Some(id), Some(told)) = (&who, self.told.as_mut()) {
                told.follow(id);
            }
            let nobody = crate::told::Names::new();
            let names = self.told.as_ref().map_or(&nobody, |told| told.names());
            let result = match self.pages.as_deref() {
                Some(pages) => crate::told::now(pages, store, who.as_deref(), names, clock())
                    .map(|told| match talk {
                        true => told,
                        false => crate::told::one_alone(told),
                    })
                    .and_then(|told| Ok(serde_json::to_value(told)?))
                    .map_err(|_| "failed".to_owned()),
                None => Err("none".to_owned()),
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // A page (piece 13): to the stream, and to `pai-mind` and
        // `pai-learn` (contract 0.100), from the pages, never the store. No
        // page is an empty text, not an error.
        if op == Operation::Page {
            // The library took the call only from `THOUGHT`, unit and user: on a lamp by the
            // kernel's names (its uid, root's), on the virtual lamp by pai-sim's table, where a part
            // runs as the developer's own uid. So the unit is checked again here, as for a person's
            // name, and never a uid of its own.
            let stream = [THOUGHT.unit, MIND.unit, LEARN.unit]
                .contains(&request.caller.unit.as_deref().unwrap_or_default());
            use pai_msgs::memory_page::Page;
            let result = match (stream, Page::asked(&request.body), self.pages.as_ref()) {
                (true, Some(Page::LearnedOf(id)), Some(pages)) if unit == Some(LEARN.unit) => pages
                    .learned_page(&id)
                    .and_then(|(answer, through)| {
                        let mut reply = serde_json::to_value(answer)?;
                        let empty = crate::told::Names::new();
                        let names = self.told.as_ref().map_or(&empty, |told| told.names());
                        reply["who"] =
                            serde_json::json!(crate::told::learned_name(pages, &id, names));
                        reply["through"] = serde_json::json!(through);
                        Ok(reply)
                    })
                    .map_err(|_| "failed".to_owned()),
                (true, Some(Page::AskedByAll), Some(_)) if unit != Some(THOUGHT.unit) => {
                    Err("not allowed".to_owned())
                }
                (true, Some(page), Some(pages)) => match page {
                    Page::Asked => {
                        let owner = self.who_set_up();
                        crate::asked::page(store, owner.as_ref(), clock())
                            .ok_or_else(|| "failed".to_owned())
                    }
                    Page::AskedByAll => {
                        let empty = crate::told::Names::new();
                        let names = self.told.as_ref().map_or(&empty, |told| told.names());
                        let owner = crate::told::owner_of(pages, names);
                        crate::asked::page_of_all(store, owner.as_ref(), names, clock())
                            .ok_or_else(|| "failed".to_owned())
                    }
                    page => pages
                        .answer(&page, crate::pages::now_unix_ms())
                        .map_err(|_| "failed".to_owned()),
                }
                .and_then(|answer| serde_json::to_value(answer).map_err(|_| "failed".to_owned())),
                (true, Some(_), None) => Err("none".to_owned()),
                _ => Err("not allowed".to_owned()),
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // A note (piece I): only from `pai-act`, onto the pages, never the store. The unit is
        // checked again here, as for a page, and never a uid of its own.
        if op == Operation::Note {
            let act = request.caller.unit.as_deref() == Some(ACT.unit);
            let result = if act {
                take_note(
                    &request.body,
                    self.pages.as_deref(),
                    crate::pages::now_unix_ms(),
                )
            } else {
                Err("not allowed".to_owned())
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return true;
        }
        // A row of the day's record (contract 0.124), whose it is by the caller's own unit: never
        // the store.
        if op == Operation::Record {
            let by = match request.caller.unit.as_deref() {
                Some(unit) if unit == THOUGHT.unit => Some("stream"),
                Some(unit) if unit == MIND.unit => Some("talker"),
                Some(unit) if unit == ACT.unit => Some("act"),
                _ => None,
            };
            let row = request
                .attachment(pai_msgs::memory_record::MOST_BYTES)
                .ok()
                .flatten()
                .and_then(|bytes| {
                    serde_json::from_slice::<pai_msgs::memory_record::Row>(&bytes).ok()
                })
                .filter(|row| row.check().is_ok());
            let result = match (by, row, self.record.as_ref()) {
                (None, ..) => Err("not allowed".to_owned()),
                (_, None, _) => Err("bad request".to_owned()),
                (_, _, None) => Err("none".to_owned()),
                (Some(by), Some(row), Some(record)) => record
                    .take(by, row)
                    .then(|| serde_json::json!({"ok": true}))
                    .ok_or_else(|| "full".to_owned()),
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // The night (contract 0.295): only from `pai-learn`, each ask one of the store's own. The
        // unit is checked again here, as for a page.
        if op == Operation::Night {
            let ask = serde_json::from_value::<pai_msgs::memory_night::Ask>(request.body.take());
            let said = request
                .attachment(crate::protocol::MOST_LINE_BYTES)
                .ok()
                .flatten()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
            let owner = self.owner_id();
            let mut kept = false;
            let result = match ask {
                _ if request.caller.unit.as_deref() != Some(LEARN.unit) => {
                    Err("not allowed".to_owned())
                }
                Err(_) => Err("bad request".to_owned()),
                Ok(ask) => {
                    kept = matches!(ask, pai_msgs::memory_night::Ask::Keep { .. });
                    night::line(&ask, said, owner.as_deref()).and_then(|line| {
                        let line = line.to_string().into_bytes();
                        let answer = self.answer(&line, store, clock, health);
                        log(&answer.log);
                        night::told(&ask, op.result(&answer.line)?)
                    })
                }
            };
            if kept {
                self.clear_recalls();
            }
            let (result, text) = match result {
                Ok((body, text)) => (Ok(body), text),
                Err(why) => (Err(why), None),
            };
            if self.services[index]
                .1
                .reply_attached(request, result, text.as_deref())
                .is_err()
            {
                log("memory service reply failed");
            }
            return kept;
        }
        // A person's routines ("Routines"): only from `pai-tasks`, onto the pages, never the
        // store. The unit is checked again here, as for a page, and never a uid of its own.
        if op == Operation::Routines {
            // The night's tidy reads the days first, and that changes nothing.
            let read = request.body.get("days").is_some();
            let result = if request.caller.unit.as_deref() == Some(TASKS.unit) {
                if read {
                    read_for_tidy(&request.body, self.pages.as_deref())
                } else {
                    take_routines(&request.body, self.pages.as_deref())
                }
            } else {
                Err("not allowed".to_owned())
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return !read;
        }
        // Whether somebody is the one who set the lamp up, in their own words (contract 0.366). It goes to
        // the pages, never to the store, and no yes takes the place of an owner who is known.
        if op == Operation::Remember && request.body["op"] == SaidOfSetUp::OP {
            let result = match request.caller.unit.as_deref() == Some(MIND.unit) {
                true => self.said_of_set_up(request.body.take()),
                false => Err("not allowed".to_owned()),
            };
            let changes = result.is_ok();
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return changes;
        }
        // A recall asked `ahead`: what was kept for the line, never the store,
        // on the watcher's own clock (`crate::ahead::watch`).
        if op == Operation::Recall
            && let Some(ahead) = request.body.get("ahead").cloned()
        {
            // The person whose turn it is: what was kept goes only to them.
            let person = request.body["person"].as_str().map(str::to_owned);
            let unit = request.caller.unit.as_deref();
            let result = if unit == Some(MIND.unit) || unit == Some(THOUGHT.unit) {
                self.ahead
                    .as_ref()
                    .ok_or_else(|| "none".to_owned())
                    .and_then(|(kept, clock)| {
                        kept.lock().map_err(|_| "none".to_owned())?.answer(
                            &ahead,
                            person.as_deref(),
                            clock.now_us(),
                        )
                    })
            } else {
                Err("not allowed".to_owned())
            };
            if self.services[index].1.reply(request, result).is_err() {
                log("memory service reply failed");
            }
            return false;
        }
        // Whose each of a recall's entries is (the PM's 21:18 item 3, World's
        // ask on #12464): every request is for one person, so every entry of
        // an answer is the person the ask names (`this`), or the room's,
        // `everyone`'s or every person's, whose speaker memory can't tell
        // (`unknown`). Said on each entry, where the mind reads it.
        // One with the room's lines says it of each itself (0.239).
        let speaker = if op == Operation::Recall && request.body["with_room"] != true {
            match request.body.get("person").and_then(Value::as_str) {
                Some(person) if person != crate::Person::EVERYONE => Some("this"),
                _ => Some("unknown"),
            }
        } else {
            None
        };
        // Only the private talk may ask for a numbered line. An older server
        // rejects this field instead of forgetting a mixed line without checking.
        if op == Operation::Forget
            && unit == Some(MIND.unit)
            && request.body["op"] == "forget_about"
            && let Some(object) = request.body.as_object_mut()
        {
            let whole = object
                .remove("whole")
                .unwrap_or_else(|| Value::Array(Vec::new()));
            let checked = forgotten_subjects(object)
                .ok_or_else(|| "not allowed".to_owned())
                .and_then(|subjects| check_whole(store, &subjects, whole));
            // This writer keeps completed replies for idempotent retries. Send
            // the words as a private attachment so even a retry after erasure
            // cannot get them from that cache.
            if !matches!(checked, Ok(None)) {
                let (reply, lines) = match checked {
                    Ok(lines) => (Ok(serde_json::json!({"ok":false, "why":"together"})), lines),
                    Err(why) => (Err(why), None),
                };
                if self.services[index]
                    .1
                    .reply_attached(request, reply, lines.as_deref())
                    .is_err()
                {
                    log("memory service reply failed");
                }
                return false;
            }
        }
        // What the mind asks forgotten goes from the pages too, once the store
        // has forgotten it.
        let subjects = (op == Operation::Forget
            && request.caller.unit.as_deref() == Some(MIND.unit))
        .then(|| request.body.as_object().and_then(forgotten_subjects))
        .flatten();
        // Whether who asked is the one who set the lamp up: what was typed in then is theirs too, and
        // memory alone holds that name.
        let owner = (request.body.as_object())
            .filter(|_| op == Operation::Forget && unit == Some(MIND.unit))
            .and_then(forgets_them)
            .map(|person| {
                let owner = self.who_set_up();
                owner.is_some_and(|(owner, _)| owner == person)
            });
        // Keep the intermediate store mark out of memory/pages. The disk
        // still records every change so a crash can never hide a forget.
        let scoped = subjects.as_ref().and(self.pages.clone());
        let publishing = scoped.as_ref().map(|p| {
            p.publishing
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
        });
        let before = scoped.as_ref().map(|p| p.forgot());
        let deadline = request.deadline;
        let mut forgot = None;
        let mut changes = false;
        let mut result = op
            .line(request.caller.unit.as_deref(), request.body.take())
            .and_then(|line| {
                changes = op == Operation::Remember && super::may_change_what_is_told(&line);
                self.spoke = super::said_by(&line);
                let answer = self.answer(&line, store, clock, health);
                if op != Operation::Recall {
                    self.clear_recalls();
                }
                log(&answer.log);
                forgot = answer.forgot;
                op.result(&answer.line)
            })
            .map(|mut value| {
                let entries = value.get_mut("entries").and_then(Value::as_array_mut);
                if let (Some(speaker), Some(entries)) = (speaker, entries) {
                    for entry in entries.iter_mut().filter_map(Value::as_object_mut) {
                        entry.insert("speaker".into(), speaker.into());
                    }
                }
                if op == Operation::Recall {
                    self.name_speakers(&mut value);
                }
                if let Some(owner) = owner {
                    value["owner"] = owner.into();
                }
                value
            });
        // Told once the store is done, even if the pages then fail or nothing was found: what the
        // lamp saw is kept elsewhere, and memory can't tell what is in it.
        let one = subjects.is_some() && result.is_ok();
        if let (Some(subjects), Ok(value)) = (subjects.as_ref(), result.as_mut()) {
            match self
                .pages
                .as_ref()
                .map(|pages| pages.forget_about(subjects))
            {
                Some(Ok(lines)) => {
                    let removed = value["removed"].as_u64().unwrap_or(0) + lines as u64;
                    value["removed"] = removed.into();
                }
                Some(Err(_)) => {
                    log("a forget could not reach the pages");
                    result = Err("failed".to_owned());
                }
                None => {}
            }
        }
        // Before the answer too: who asked says that it is gone.
        if !self.pages_forget(forgot.as_ref(), log) {
            result = Err("failed".to_owned());
        }
        let scope = match (before, scoped.as_ref(), subjects) {
            (Some(before), Some(pages), Some(about)) if result.is_ok() => {
                Some(pai_msgs::thought_forget::ForgetChange {
                    before,
                    after: pages.forgot(),
                    about,
                })
            }
            _ => None,
        };
        if self.services[index].1.reply(request, result).is_err() {
            log("memory service reply failed");
        }
        let notice =
            scope.and_then(|change| self.forgot.as_ref()?.lock().ok()?.offer(change, deadline));
        drop(publishing);
        // What is told is without it first: a part told of the forget reads it again.
        if op == Operation::Forget {
            self.tell_what_is_known(store, clock(), log);
        }
        self.tell(forgot, one, notice, log);
        changes
    }
}

#[cfg(test)]
mod tests;

impl Server {
    /// Has each entry of a recall that another known person said tell their name in place of their
    /// id, when there is one: as the eyes have it, or the owner's (contract 0.239).
    fn name_speakers(&self, reply: &mut Value) {
        let nobody = crate::told::Names::new();
        let names = self.told.as_ref().map_or(&nobody, |told| told.names());
        let owner = self.who_set_up();
        named(reply, |id| crate::told::who_is(id, owner.as_ref(), names).0);
    }

    fn said_of_set_up(&mut self, said: Value) -> Result<Value, String> {
        let said: SaidOfSetUp = serde_json::from_value(said).map_err(|_| "bad request")?;
        said.check().map_err(|_| "bad request")?;
        let (Some(told), Some(pages)) = (self.told.as_mut(), self.pages.as_ref()) else {
            return Err("none".to_owned());
        };
        let names = told.names_with(&said.person);
        if !crate::told::may_have_set_up(&said.person, pages, names) {
            return Err("known_already".to_owned());
        }
        pages
            .said_of_set_up(&said.person, said.yes)
            .map_err(|_| "failed".to_owned())?;
        Ok(serde_json::json!({"ok": true}))
    }

    /// The id and name of the one who set the lamp up: also of one the eyes have under a new name.
    fn who_set_up(&self) -> Option<crate::told::Owner> {
        let nobody = crate::told::Names::new();
        let names = self.told.as_ref().map_or(&nobody, |told| told.names());
        (self.pages.as_ref()).and_then(|pages| crate::told::owner_of(pages, names))
    }
}

/// `reply` with no entry's `speaker_id` left, and the `name` that `name_of` gives for it. The names
/// stay within what one message of the bus takes: an entry that finds no room for one has none.
fn named<'a>(reply: &mut Value, name_of: impl Fn(&str) -> Option<&'a str>) {
    use crate::days_protocol::{ROOM_ANSWER, SPEAKER_ID};
    let mut room = ROOM_ANSWER.saturating_sub(reply.to_string().len());
    let entries = reply.get_mut("entries").and_then(Value::as_array_mut);
    for entry in entries.into_iter().flatten() {
        let id = entry.as_object_mut().and_then(|all| all.remove(SPEAKER_ID));
        let Some(name) = id.as_ref().and_then(Value::as_str).and_then(&name_of) else {
            continue;
        };
        let name = Value::from(name);
        let takes = r#","name":"#.len() + name.to_string().len();
        if takes <= room {
            room -= takes;
            entry["name"] = name;
        }
    }
}

/// A `memory/note` ask from `pai-act` (piece I), onto the pages at `at_unix_ms`: today's page, or
/// the person's page when it is `about` them. The answer is `{taken}`, or `{taken: false, why}`
/// (`full`, `none`, `failed`); an ask that isn't a note is a bad request.
pub(super) fn take_note(
    body: &Value,
    pages: Option<&crate::pages::Pages>,
    at_unix_ms: u64,
) -> Result<Value, String> {
    use pai_msgs::memory_note::{Answer, Note};
    let note = serde_json::from_value::<Note>(body.clone())
        .ok()
        .filter(|note| note.check().is_ok())
        .ok_or_else(|| "bad_request".to_owned())?;
    let answer = match pages {
        None => Answer {
            taken: false,
            why: Some("none".to_owned()),
        },
        Some(pages) => {
            let text = note.what.trim();
            let written = match &note.about {
                Some(who) => pages.note_about(who, at_unix_ms, text),
                None => pages.note(at_unix_ms, text),
            };
            match written {
                Ok(true) => Answer {
                    taken: true,
                    why: None,
                },
                Ok(false) => Answer {
                    taken: false,
                    why: Some("full".to_owned()),
                },
                Err(_) => Answer {
                    taken: false,
                    why: Some("failed".to_owned()),
                },
            }
        }
    };
    serde_json::to_value(answer).map_err(|_| "failed".to_owned())
}

/// The night's tidy's read on `memory/routines` (`{who, days}`, "Routines"): the person's page
/// and their last days' pages, cut to fit one message; `none` with no pages.
pub(super) fn read_for_tidy(
    body: &Value,
    pages: Option<&crate::pages::Pages>,
) -> Result<Value, String> {
    use pai_msgs::routines::Read;
    let read =
        serde_json::from_value::<Read>(body.clone()).map_err(|_| "bad_request".to_owned())?;
    read.check().map_err(|_| "bad_request".to_owned())?;
    let pages = pages.ok_or_else(|| "none".to_owned())?;
    let answer = pages
        .tidy_read(&read.who, read.days, crate::pages::now_unix_ms())
        .map_err(|_| "failed".to_owned())?;
    serde_json::to_value(answer).map_err(|_| "failed".to_owned())
}

/// A `memory/routines` ask from the night's tidy ("Routines"): the person's routines written whole
/// as their page's section. `{taken}`, or `{taken: false, why}` (`full`, `none`, `failed`); an ask
/// whose lines aren't routines in the one form is a bad request.
pub(super) fn take_routines(
    body: &Value,
    pages: Option<&crate::pages::Pages>,
) -> Result<Value, String> {
    use pai_msgs::routines::{Answer, Ask};
    let ask = serde_json::from_value::<Ask>(body.clone()).map_err(|_| "bad_request".to_owned())?;
    let list = ask.check().map_err(|_| "bad_request".to_owned())?;
    let answer = match pages
        .map(|pages| pages.set_routines_unless_forgotten(&ask.who, &list, ask.forgets))
    {
        None => Answer {
            taken: false,
            why: Some("none".to_owned()),
        },
        Some(Ok(Some(true))) => Answer {
            taken: true,
            why: None,
        },
        Some(Ok(Some(false))) => Answer {
            taken: false,
            why: Some("full".to_owned()),
        },
        Some(Ok(None)) => Answer {
            taken: false,
            why: Some("forgotten".to_owned()),
        },
        Some(Err(_)) => Answer {
            taken: false,
            why: Some("failed".to_owned()),
        },
    };
    serde_json::to_value(answer).map_err(|_| "failed".to_owned())
}
