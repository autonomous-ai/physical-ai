//! Reading the day's record (`memory/record_read`, contract 0.126), for the lamp's own local page
//! alone (`pai-peek`, in monitor mode): the latest things the lamp did, and all there is of one.
//!
//! **A thing** is all that hangs together by its ids: a line someone said and whether it was for the
//! lamp, the decision made of it, that decision's acts and how each ended. Every id names what it
//! came from (`cause`), or begins with it.
//!
//! It is read on a thread of its own, from the files as they are at the ask: a day of them takes a
//! while, and neither a recall nor a row's writing waits. A forget in between and nothing is told.
use crate::day_record::{Day, DayRecord, held};
use pai_bus::{Bus, service};
use pai_msgs::memory_record::{LOOSE, MOST_BYTES, READ_SERVICE, READ_TYPE, READER, Read, Shown};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, BufRead as _, BufReader, Read as _};
use std::os::unix::fs::FileExt as _;
use std::path::Path;
use std::sync::{Mutex, Weak};
use std::time::Duration;

/// The most things on one page.
const THINGS: usize = 50;
/// Room left in an answer for what is around its rows.
const AROUND: usize = 4096;
/// How often the thread looks whether the record is still kept, while nobody asks.
const LOOKS: Duration = Duration::from_secs(60);
/// What the model was given: a page of many things leaves it out.
const GIVEN: [&str; 4] = ["messages", "world", "tools", "offered"];

impl DayRecord {
    /// Answers `memory/record_read` on the bus at `root`, until the record is let go.
    pub fn answer_reads(&self, root: &Path, log: fn(&str)) -> io::Result<()> {
        let bus = Bus::new(root)?;
        let server =
            service::Server::bind_private(&bus, READ_SERVICE, READ_TYPE, "memory", READER)?;
        self.answer_on(server, log)
    }

    fn answer_on(&self, server: service::Server, log: fn(&str)) -> io::Result<()> {
        let day = self.day();
        std::thread::Builder::new()
            .name("day-read".to_owned())
            .spawn(move || answer(server, &day, log))
            .map(drop)
    }
}

fn answer(mut server: service::Server, day: &Weak<Mutex<Day>>, log: fn(&str)) {
    loop {
        let asked = server.recv(LOOKS);
        let Some(day) = day.upgrade() else { return };
        let replied = match asked {
            Ok(None) => continue,
            Ok(Some(request)) => {
                let read = serde_json::from_value::<Read>(request.body.clone())
                    .map_err(|_| "bad request".to_owned())
                    .and_then(|ask| shown(&day, &ask));
                match read {
                    Err(why) => server.reply(request, Err(why)),
                    Ok((since, bytes)) => {
                        // Held until it is sent, so a forget comes before it or after, never between.
                        let day = held(&day);
                        if day.since() == Some(since) {
                            server.reply_attached(request, Ok(json!({"ok": true})), Some(&bytes))
                        } else {
                            server.reply(request, Err("forgotten".to_owned()))
                        }
                    }
                }
            }
            Err(error) => {
                std::thread::sleep(LOOKS);
                Err(error)
            }
        };
        if let Err(error) = replied {
            log(&format!("the day's record was not read: {}", error.kind()));
        }
    }
}

fn shown(day: &Mutex<Day>, ask: &Read) -> Result<(u64, Vec<u8>), String> {
    let failed = |_| "failed".to_owned();
    let (since, files) = held(day).files().map_err(failed)?;
    let marks = Marks::of(files).map_err(failed)?;
    let shown = match (&ask.id, ask.before_ms) {
        (Some(id), None) => marks.whole(id),
        (None, Some(before_ms)) => marks.latest(before_ms),
        _ => return Err("bad request".to_owned()),
    };
    let bytes = serde_json::to_vec(&shown.map_err(failed)?).map_err(|_| "failed".to_owned())?;
    Ok((since, bytes))
}

/// What of a line says where it belongs. The rest is passed over unread.
#[derive(Deserialize)]
struct Tie {
    what: String,
    id: Option<String>,
    is: Option<String>,
    by: Option<String>,
    #[serde(default)]
    at_ms: u64,
    #[serde(default)]
    facts: Ties,
}

#[derive(Default, Deserialize)]
struct Ties {
    /// Of an act, the id it came from; of an answer, a code.
    cause: Option<Value>,
    cause_id: Option<Value>,
    /// The line a sentence of the lamp's was said to.
    answers: Option<Value>,
    asked: Option<Box<Ties>>,
}

impl Tie {
    /// The id this one came from, as the row says it.
    fn from(&self) -> Option<&str> {
        let ties = &self.facts;
        let act = self.by.as_deref() == Some("act");
        let said = if act { &ties.cause } else { &ties.cause_id };
        let light = ties.asked.as_ref().and_then(|asked| asked.cause.as_ref());
        [said.as_ref(), light, ties.answers.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .find(|from| !from.is_empty() && self.id.as_deref() != Some(from))
    }
}

/// Where one line is.
#[derive(Clone, Copy)]
struct At {
    file: usize,
    from: u64,
    bytes: usize,
}

struct Mark {
    id: String,
    at_ms: u64,
    at: At,
}

/// Where each row and part of the day is, and what each came from.
#[derive(Default)]
struct Marks {
    files: Vec<File>,
    rows: Vec<Mark>,
    parts: HashMap<String, At>,
    from: HashMap<String, String>,
}

impl Marks {
    fn of(files: Vec<(File, u64)>) -> io::Result<Self> {
        let mut marks = Self::default();
        for (index, (file, written)) in files.into_iter().enumerate() {
            let mut lines = BufReader::new((&file).take(written));
            let (mut line, mut from) = (Vec::new(), 0);
            loop {
                line.clear();
                let bytes = lines.read_until(b'\n', &mut line)?;
                if bytes == 0 {
                    break;
                }
                let at = At {
                    file: index,
                    from,
                    bytes,
                };
                from += bytes as u64;
                // A line a power loss cut is passed over.
                if let Ok(tie) = serde_json::from_slice::<Tie>(&line) {
                    marks.add(tie, at);
                }
            }
            marks.files.push(file);
        }
        let ids: HashSet<&str> = marks.rows.iter().map(|row| row.id.as_str()).collect();
        // What no row is of ties nothing together: a face's track begins many steps, for hours.
        marks.from.retain(|_, from| ids.contains(from.as_str()));
        // An act's id begins with that of what asked it, also where no row says so.
        let begun: Vec<(String, String)> = ids
            .iter()
            .filter(|id| !marks.from.contains_key(**id))
            .filter_map(|id| {
                let asker = id
                    .rmatch_indices('-')
                    .map(|(at, _)| &id[..at])
                    .find(|asker| ids.contains(asker))?;
                Some(((*id).to_owned(), asker.to_owned()))
            })
            .collect();
        marks.from.extend(begun);
        Ok(marks)
    }

    fn add(&mut self, tie: Tie, at: At) {
        if tie.what == "part" {
            if let Some(is) = tie.is {
                self.parts.insert(is, at);
            }
            return;
        }
        let from = tie.from().map(str::to_owned);
        let Some(id) = tie.id else { return };
        // A loose one is told apart by where it is.
        let id = if LOOSE.contains(&id.as_str()) {
            format!("{id}@{}.{}", at.file, at.from)
        } else {
            id
        };
        if let Some(from) = from {
            self.from.entry(id.clone()).or_insert(from);
        }
        self.rows.push(Mark {
            id,
            at_ms: tie.at_ms,
            at,
        });
    }

    /// What it all began with: the id of the thing `id` is of.
    fn root<'a>(&'a self, id: &'a str) -> &'a str {
        let (mut at, mut seen) = (id, HashSet::new());
        while seen.insert(at) {
            match self.from.get(at) {
                Some(from) => at = from,
                None => return at,
            }
        }
        // Ids that name each other in a ring: the same one from wherever it is come at.
        let mut ring = at;
        let mut least = at;
        while let Some(from) = self.from.get(ring) {
            ring = from;
            least = least.min(from);
            if ring == at {
                break;
            }
        }
        least
    }

    fn line(&self, at: At) -> io::Result<Map<String, Value>> {
        let mut line = vec![0; at.bytes];
        self.files[at.file].read_exact_at(&mut line, at.from)?;
        Ok(serde_json::from_slice(&line)?)
    }

    /// The latest things whose last row is before `before_ms`, without what the model was given.
    fn latest(&self, before_ms: u64) -> io::Result<Shown> {
        let mut things: HashMap<&str, (u64, Vec<&Mark>)> = HashMap::new();
        for row in &self.rows {
            let thing = things.entry(self.root(&row.id)).or_default();
            thing.0 = thing.0.max(row.at_ms);
            thing.1.push(row);
        }
        let mut things: Vec<_> = things
            .into_iter()
            .filter(|(_, (last_ms, _))| *last_ms < before_ms)
            .collect();
        things.sort_unstable_by(|a, b| (b.1.0, b.0).cmp(&(a.1.0, a.0)));
        let mut shown = Shown {
            more: things.len() > THINGS,
            ..Shown::default()
        };
        let mut room = MOST_BYTES - AROUND;
        for (_, (_, rows)) in things.into_iter().take(THINGS) {
            let mut thing = Vec::new();
            for row in rows {
                let mut line = self.line(row.at)?;
                if let Some(Value::Object(words)) = line.get_mut("words") {
                    words.retain(|name, _| !GIVEN.contains(&name.as_str()));
                }
                thing.push(line);
            }
            // The latest is told also when it doesn't fit whole, or there would be no way past it.
            let bytes = thing.iter().map(size).sum::<io::Result<usize>>()?;
            if bytes > room && !shown.things.is_empty() {
                shown.more = true;
                break;
            }
            let bare = bare(&thing)?;
            let mut left = room.saturating_sub(bare);
            for line in &mut thing {
                left = fit(line, 0, left)?;
            }
            room = room.saturating_sub(bytes);
            shown.things.push(thing);
        }
        Ok(shown)
    }

    /// All there is of the thing `id` is of. What doesn't fit is there without its words.
    fn whole(&self, id: &str) -> io::Result<Shown> {
        let root = self.root(id);
        let mut shown = Shown::default();
        let mut thing = self
            .rows
            .iter()
            .filter(|row| self.root(&row.id) == root)
            .map(|row| self.line(row.at))
            .collect::<io::Result<Vec<_>>>()?;
        let mut left = (MOST_BYTES - AROUND).saturating_sub(bare(&thing)?);
        for line in &mut thing {
            let mut named = Vec::new();
            parts_of(line.get("words").unwrap_or(&Value::Null), &mut named);
            let mut parts = Map::new();
            let mut bytes = 0;
            for is in named {
                if let Some(at) = self.parts.get(&is)
                    && !shown.parts.contains_key(&is)
                    && !parts.contains_key(&is)
                {
                    bytes += at.bytes;
                    parts.insert(is, self.line(*at)?.remove("text").unwrap_or_default());
                }
            }
            left = fit(line, bytes, left)?;
            if line.contains_key(TOO_LONG) {
                shown.more = true;
            } else {
                shown.parts.extend(parts);
            }
        }
        if !thing.is_empty() {
            shown.things.push(thing);
        }
        Ok(shown)
    }
}

type Line = Map<String, Value>;

/// On a row whose words didn't fit.
const TOO_LONG: &str = "too_long";

fn size(line: &Line) -> io::Result<usize> {
    Ok(serde_json::to_vec(line)?.len() + 1)
}

/// The bytes `lines` take without a word of theirs: room for these is kept first.
fn bare(lines: &[Line]) -> io::Result<usize> {
    let mut bytes = 0;
    for line in lines {
        let words = line.get("words").map(serde_json::to_vec).transpose()?;
        bytes += size(line)? - words.map_or(0, |words| words.len()) + TOO_LONG.len() + 8;
    }
    Ok(bytes)
}

/// Keeps the words of `line`, which name `parts` bytes of long texts, if they fit in `left`; else it
/// says that they didn't. What is left then.
fn fit(line: &mut Line, parts: usize, left: usize) -> io::Result<usize> {
    let words = line.get("words").map(serde_json::to_vec).transpose()?;
    let bytes = words.map_or(0, |words| words.len()) + parts;
    if let Some(left) = left.checked_sub(bytes) {
        return Ok(left);
    }
    line.remove("words");
    line.insert(TOO_LONG.to_owned(), json!(true));
    Ok(left)
}

/// The hashes of the parts `words` names.
fn parts_of(words: &Value, found: &mut Vec<String>) {
    match words {
        Value::Array(all) => all.iter().for_each(|value| parts_of(value, found)),
        Value::Object(fields) => {
            if let (1, Some(is)) = (fields.len(), fields.get("part").and_then(Value::as_str)) {
                found.push(is.to_owned());
            } else {
                fields.values().for_each(|value| parts_of(value, found));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::{caller::Caller, service::Client};
    use pai_msgs::memory_record::{Part, Row};
    use std::path::PathBuf;
    use std::time::Instant;

    const WAIT: Duration = Duration::from_secs(5);

    struct Lamp {
        dir: PathBuf,
        record: DayRecord,
        client: Client,
        asks: u32,
    }

    impl Lamp {
        fn new(name: &str) -> Self {
            // Short: a socket's path has little room.
            let dir = PathBuf::from(format!("/tmp/ldr{name}{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir(&dir).unwrap();
            let bus = Bus::new(dir.join("b")).unwrap();
            let record = DayRecord::open(&dir, |_| {}).unwrap();
            let caller = Caller {
                pid: std::process::id(),
                uid: 0,
                unit: Some(READER[0].unit.into()),
            };
            let reader = [pai_bus::Writer::new(READER[0].unit, "root")];
            let server = service::Server::bind_private_for_test(
                &bus,
                READ_SERVICE,
                READ_TYPE,
                "memory",
                &reader,
                caller,
            )
            .unwrap();
            record.answer_on(server, |_| {}).unwrap();
            let client = Client::new_private(&bus, READ_SERVICE, READ_TYPE, "peek").unwrap();
            Self {
                dir,
                record,
                client,
                asks: 0,
            }
        }

        fn row(
            &self,
            by: &'static str,
            id: &str,
            what: &str,
            at_ms: u64,
            facts: Value,
            words: Value,
        ) {
            let object = |value: Value| value.as_object().cloned().unwrap_or_default();
            let row = Row {
                id: id.to_owned(),
                what: what.to_owned(),
                at_ms,
                at_us: at_ms * 1000,
                began_us: pai_ipc::monotonic_us() + 1,
                withheld: None,
                facts: object(facts),
                words: object(words),
                parts: vec![Part {
                    is: "ab12".into(),
                    text: "you are a lamp".into(),
                }],
            };
            assert!(self.record.take(by, row));
        }

        fn ask(&mut self, ask: &Read) -> io::Result<Shown> {
            self.asks += 1;
            let ask = serde_json::to_value(ask)?;
            let (_, file) = self.client.call_attached(
                &format!("c{}", self.asks),
                &ask,
                None,
                MOST_BYTES,
                WAIT,
            )?;
            Ok(serde_json::from_slice(&file.unwrap_or_default())?)
        }

        /// The latest things once there are `count` rows in them: rows are written on a thread.
        fn latest(&mut self, before_ms: u64, count: usize) -> Shown {
            let until = Instant::now() + WAIT;
            loop {
                let shown = self
                    .ask(&Read {
                        before_ms: Some(before_ms),
                        ..Read::default()
                    })
                    .unwrap();
                if shown.things.iter().flatten().count() == count || Instant::now() > until {
                    return shown;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }

    impl Drop for Lamp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    fn whats(thing: &[Map<String, Value>]) -> Vec<&str> {
        thing
            .iter()
            .filter_map(|row| row["what"].as_str())
            .collect()
    }

    /// From any id of it, a thing is told whole: the line, the decision made of it, its act and how
    /// that ended, with what the model was given. The page of the latest leaves the last out.
    #[test]
    fn one_id_gives_all_there_is_of_a_thing() {
        let mut lamp = Lamp::new("w");
        let line = json!({"cause": "line", "cause_id": "line-7"});
        lamp.row(
            "act",
            "line-7",
            "verdict",
            1,
            json!({"line": "line-7"}),
            Value::Null,
        );
        let given = json!({"messages": [{"content": [{"part": "ab12"}, "now"]}, "nod"]});
        lamp.row("talker", "d-5-1", "asked", 2, line.clone(), given);
        lamp.row(
            "talker",
            "d-5-1",
            "answered",
            3,
            line,
            json!({"text": "Sure."}),
        );
        lamp.row(
            "act",
            "d-5-1-a1",
            "turn",
            4,
            json!({"cause": "d-5-1"}),
            Value::Null,
        );
        // An act's end that names nothing still has its asker's id at its front.
        lamp.row("act", "9-0", "did", 5, json!({"what": "look"}), Value::Null);
        lamp.row("stream", "9", "answered", 5, Value::Null, Value::Null);
        lamp.row(
            "act",
            "d-5-1-a1",
            "did",
            6,
            json!({"cause": "line-7", "what": "nod"}),
            Value::Null,
        );
        for at_ms in [7, 8] {
            lamp.row(
                "act",
                "voice",
                "said",
                at_ms,
                Value::Null,
                json!({"text": "hm"}),
            );
        }
        let shown = lamp.latest(100, 9);
        let things: Vec<_> = shown.things.iter().map(|thing| whats(thing)).collect();
        let whole = ["verdict", "asked", "answered", "turn", "did"];
        assert_eq!(
            things,
            [
                vec!["said"],
                vec!["said"],
                whole.to_vec(),
                vec!["did", "answered"]
            ]
        );
        assert!(shown.things[2][1]["words"].get("messages").is_none());
        assert_eq!(shown.things[2][2]["words"]["text"], "Sure.");
        assert!(!shown.more && shown.parts.is_empty());
        for id in ["line-7", "d-5-1", "d-5-1-a1"] {
            let one = lamp
                .ask(&Read {
                    id: Some(id.to_owned()),
                    ..Read::default()
                })
                .unwrap();
            assert_eq!(one.things.len(), 1);
            assert_eq!(whats(&one.things[0]), whole, "{id}");
            assert_eq!(one.things[0][1]["words"]["messages"][1], "nod");
            assert_eq!(one.parts["ab12"], "you are a lamp");
        }
        // The page before: what ended earlier.
        let earlier = lamp.latest(6, 2);
        assert_eq!(whats(&earlier.things[0]), ["did", "answered"]);
        assert_eq!(earlier.things.len(), 1);
    }

    /// Two steps the same face began are two things: no row is of the face's track.
    #[test]
    fn what_no_row_is_of_ties_nothing_together() {
        let mut lamp = Lamp::new("t");
        for (id, at_ms) in [("r1-1", 1), ("r1-2", 2)] {
            let facts = json!({"cause": "change", "cause_id": "track-4"});
            lamp.row("stream", id, "asked", at_ms, facts, Value::Null);
        }
        assert_eq!(lamp.latest(100, 2).things.len(), 2);
    }

    /// The latest thing is told also when its words are more than an answer holds, so what was
    /// earlier can still be come at.
    #[test]
    fn a_thing_too_long_for_the_page_is_told_without_its_words() {
        let mut lamp = Lamp::new("l");
        for at_ms in [2, 3] {
            let long = json!({"text": "a".repeat(MOST_BYTES / 2)});
            lamp.row("talker", "d-2", "answered", at_ms, Value::Null, long);
        }
        lamp.row("talker", "d-1", "answered", 1, Value::Null, Value::Null);
        // Written last, so all three are there with it.
        assert_eq!(lamp.latest(2, 1).things[0][0]["id"], "d-1");
        let shown = lamp.latest(100, 2);
        assert!(shown.more && shown.things.len() == 1);
        let id = Some("d-2".to_owned());
        let whole = lamp
            .ask(&Read {
                id,
                before_ms: None,
            })
            .unwrap();
        for thing in [&shown.things[0], &whole.things[0]] {
            let long: Vec<_> = thing.iter().map(|row| row.contains_key(TOO_LONG)).collect();
            assert_eq!(long, [false, true]);
        }
    }

    /// After a forget there is nothing to read, and a read of two things at once is refused.
    #[test]
    fn a_forget_leaves_nothing_to_read() {
        let mut lamp = Lamp::new("f");
        lamp.row(
            "talker",
            "d-1",
            "answered",
            2,
            Value::Null,
            json!({"text": "a"}),
        );
        assert_eq!(lamp.latest(100, 1).things.len(), 1);
        lamp.record.forget().unwrap();
        assert!(lamp.latest(100, 0).things.is_empty());
        let both = Read {
            id: Some("d-1".into()),
            before_ms: Some(1),
        };
        assert!(lamp.ask(&both).is_err());
        assert!(lamp.ask(&Read::default()).is_err());
    }

    /// Ids that name each other still end.
    #[test]
    fn a_ring_of_ids_ends() {
        let mut marks = Marks::default();
        for (id, from) in [("a", "b"), ("b", "c"), ("c", "b")] {
            marks.from.insert(id.into(), from.into());
        }
        assert_eq!(
            (marks.root("a"), marks.root("b"), marks.root("c")),
            ("b", "b", "b")
        );
    }
}
