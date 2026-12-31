//! What the talk takes from `world/state`, as the very messages its own topics gave it: a line heard, a line of the lamp's, how
//! the work stands, what is due, what the voice is at. So all that reads them stays as it is, and only where they come from
//! changes.
//!
//! For one release both ways run ([`beside`]): the old ones decide, and each message that comes by one way alone, or with another
//! field, is a line in the journal, by its topic and its field, without a word of anybody's. Then the old ones go, and
//! [`Beside`] with them.
use pai_msgs::{
    Happened, HearingLine, SaidLine, ScheduleDue, ScheduleNotice, ScheduleStands, ScheduleTold,
    TaskWork, TasksFrom, TasksProgress, VoiceNow, WorldHappened,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};

/// What of `world/state` is taken here. The rest of it is passed over.
#[derive(Default, Deserialize)]
pub(crate) struct Part {
    #[serde(default)]
    happened: Option<WorldHappened>,
    #[serde(default)]
    signals: Option<Signals>,
    #[serde(default, rename = "self")]
    lamp: Option<Lamp>,
}

#[derive(Default, Deserialize)]
struct Signals {
    #[serde(default)]
    voice: Option<VoiceNow>,
    #[serde(default)]
    schedule: Option<ScheduleStands>,
    #[serde(default)]
    due: Option<ScheduleNotice>,
    #[serde(default)]
    told: Vec<ScheduleTold>,
}

#[derive(Default, Deserialize)]
struct Lamp {
    #[serde(default)]
    tasks: Option<Vec<TaskWork>>,
    #[serde(default)]
    tasks_from: Option<TasksFrom>,
}

/// Something said, by whom, and when it was told.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Told {
    Heard(u64, HearingLine),
    Said(u64, Spoken),
}

/// A line of the lamp's as the talk keeps it: of [`SaidLine`] what it reads.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub(crate) struct Spoken {
    /// All that was written for it, heard or not.
    pub text: String,
    pub by: pai_msgs::LineBy,
    pub app: Option<String>,
    pub own: Option<pai_msgs::OwnLine>,
    pub answers: Option<String>,
    pub ask: Option<String>,
}

impl From<&SaidLine> for Spoken {
    fn from(line: &SaidLine) -> Self {
        Self {
            text: line.text.trim().to_owned(),
            by: line.by,
            app: line.app.clone(),
            own: line.own,
            answers: line.answers.clone(),
            ask: line.ask.clone(),
        }
    }
}

/// Which entries of the list were taken, so that each comes once however often the world is said.
#[derive(Default)]
pub(crate) struct Taken {
    /// The last number taken. Those of the list as it was first seen are from before: they come too, and whoever reads them
    /// knows by their time.
    n: u64,
    /// How the second reading of each line stood as it was taken last, by its number. A line that is over is called only then, or
    /// without its name, and read again from there on: that one was taken with no second reading in sight.
    again: BTreeMap<u64, Option<pai_msgs::ReadAgain>>,
    /// The asks of what nobody heard a word of: it has no entry of its own.
    unheard: VecDeque<String>,
}

impl Taken {
    /// What is new in `happened`, the oldest first.
    pub(crate) fn news(&mut self, happened: &WorldHappened) -> Vec<Told> {
        // The world began again without its last picture: it counts from the start.
        if happened.n < self.n {
            *self = Self::default();
        }
        let mut news = Vec::new();
        for entry in &happened.entries {
            let new = entry.n > self.n;
            let again = entry.heard.as_ref().map(|heard| heard.again);
            if let Some(again) = again
                && (new || self.again.get(&entry.n).is_some_and(|had| *had != again))
                && let Some(line) = entry.line()
            {
                self.again.insert(entry.n, again);
                news.push(Told::Heard(entry.at_us, line));
            }
            if new && let Some(said) = spoken(entry, &happened.unheard) {
                news.push(Told::Said(entry.at_us, said));
            }
        }
        // Forgotten, or gave way: its second reading comes to nobody.
        (self.again).retain(|n, _| happened.entries.iter().any(|entry| entry.n == *n));
        for written in &happened.unheard {
            let (Some(ask), Some(said)) = (&written.r#ref, &written.said) else {
                continue;
            };
            let told = written.n > 0 && written.n <= self.n;
            let heard = (happened.entries.iter())
                .any(|entry| entry.said.is_some() && entry.r#ref.as_ref() == Some(ask));
            if told || heard || self.unheard.contains(ask) || said.text.is_empty() {
                continue;
            }
            self.unheard.push_back(ask.clone());
            if self.unheard.len() > WorldHappened::ENTRIES_MOST {
                self.unheard.pop_front();
            }
            news.extend(spoken(written, &[]).map(|said| Told::Said(written.since_us, said)));
        }
        self.n = happened.n;
        news
    }
}

/// What the lamp said in `entry`, whole: where it was cut, as it was written.
fn spoken(entry: &Happened, unheard: &[Happened]) -> Option<Spoken> {
    let said = entry.said.as_ref()?;
    let written = (unheard.iter())
        .find(|one| one.r#ref.is_some() && one.r#ref == entry.r#ref)
        .and_then(|one| one.said.as_ref());
    Some(Spoken {
        text: written.unwrap_or(said).text.clone(),
        by: said.by,
        app: said.app.clone(),
        own: said.own,
        answers: said.answers.clone(),
        ask: entry.r#ref.clone(),
    })
}

impl Part {
    pub(crate) fn happened(&self) -> Option<&WorldHappened> {
        self.happened.as_ref()
    }

    pub(crate) fn voice(&self) -> Option<&VoiceNow> {
        self.signals.as_ref()?.voice.as_ref()
    }

    /// `tasks/progress`, while the tasks part says anything.
    pub(crate) fn works(&self) -> Option<TasksProgress> {
        let lamp = self.lamp.as_ref()?;
        let from = lamp.tasks_from.clone()?;
        Some(TasksProgress {
            store_id: from.store_id,
            since_us: from.since_us,
            tasks: lamp.tasks.clone()?,
        })
    }

    /// `schedule/due`, while the schedule says anything, as [`due_facts`] has it.
    pub(crate) fn due(&self) -> Option<Value> {
        let signals = self.signals.as_ref()?;
        let mut due = serde_json::to_value(signals.schedule.as_ref()?).ok()?;
        if let Some(oldest) = &signals.due {
            due["oldest"] = serde_json::to_value(oldest).ok()?;
        }
        if !signals.told.is_empty() {
            due["told"] = serde_json::to_value(&signals.told).ok()?;
        }
        Some(due)
    }
}

/// `due` without its clock and how late each notice is by now: what of it stands still while nothing changes.
fn due_facts(due: &ScheduleDue) -> Option<Value> {
    let mut facts = serde_json::to_value(ScheduleStands::of(due)).ok()?;
    if due.enabled && due.ready {
        if let Some(oldest) = &due.oldest {
            let oldest = ScheduleNotice {
                late_by_ms: None,
                ..oldest.clone()
            };
            facts["oldest"] = serde_json::to_value(oldest).ok()?;
        }
        if !due.told.is_empty() {
            facts["told"] = serde_json::to_value(&due.told).ok()?;
        }
    }
    Some(facts)
}

/// How long one way may be behind the other before it counts as not said.
const APART_US: u64 = 3_000_000;
/// How long a wait for any of the topics lasts before what is overdue is looked at.
const READ_EVERY: std::time::Duration = std::time::Duration::from_millis(500);
/// How often the count so far goes into the journal: that nothing differs is known only beside how much there was.
const COUNT_EVERY_US: u64 = 600_000_000;

/// The old way and the new one, held against each other.
#[derive(Default)]
pub(crate) struct Beside {
    taken: Taken,
    /// What came by one way and not yet by the other: its topic, its key, when, and its fields.
    old: Vec<Waits>,
    new: Vec<Waits>,
    /// What stands, by the old way.
    stands: BTreeMap<&'static str, Stands>,
    /// What was last said to differ, so that a standing difference is said once.
    apart: BTreeMap<&'static str, Value>,
    counts: BTreeMap<&'static str, Count>,
    began_us: u64,
    counted_us: u64,
}

struct Stands {
    since_us: u64,
    fields: Value,
    /// The world has had it since.
    met: bool,
}

struct Waits {
    topic: &'static str,
    key: String,
    at_us: u64,
    fields: Value,
}

#[derive(Default)]
struct Count {
    both: u32,
    differ: u32,
    latest_ms: u64,
}

const HEARD: &str = HearingLine::TOPIC;
const SAID: &str = SaidLine::TOPIC;

/// A line's fields but those the world knows better, as [`HearingLine::as_seen_in`] has them.
fn line_facts(line: &HearingLine) -> (String, Value) {
    let mut fields = serde_json::to_value(line).unwrap_or_default();
    for its_own in ["who", "face", "seen_by", "not_by", "faced"] {
        fields[its_own] = Value::Null;
    }
    if fields["sound"].is_object() {
        fields["sound"]["voice"] = Value::Null;
        fields["sound"]["sure"] = Value::Null;
    }
    // Each reading of it is a message of its own.
    let which = fields["again"].as_str().unwrap_or("once");
    (format!("{} {which}", line.line), fields)
}

fn said_facts(said: &Spoken) -> (String, Value) {
    let key = [&said.ask, &said.answers].map(|id| id.as_deref().unwrap_or("-"));
    (
        key.join(" "),
        serde_json::to_value(said).unwrap_or_default(),
    )
}

/// The names of the fields in which the two differ, never what is in them.
fn differing(one: &Value, other: &Value) -> Vec<String> {
    let names = |of: &Value| -> Vec<String> {
        of.as_object()
            .map(|all| all.keys().cloned().collect())
            .unwrap_or_default()
    };
    let mut all = names(one);
    all.extend(names(other));
    all.sort();
    all.dedup();
    all.retain(|name| one[name.as_str()] != other[name.as_str()]);
    all
}

impl Beside {
    pub(crate) fn new(now_us: u64) -> Self {
        Self {
            began_us: now_us,
            counted_us: now_us,
            ..Self::default()
        }
    }

    pub(crate) fn heard(&mut self, line: &HearingLine, at_us: u64) -> Vec<String> {
        if !line.r#final || line.check().is_err() {
            return Vec::new();
        }
        let (key, fields) = line_facts(line);
        self.meet(true, HEARD, key, at_us, fields)
    }

    pub(crate) fn said(&mut self, line: &SaidLine, at_us: u64) -> Vec<String> {
        // The world says that these were said. Their words the voice keeps to itself, on both ways.
        if line.private_read || line.text.trim().is_empty() {
            return Vec::new();
        }
        let (key, fields) = said_facts(&line.into());
        self.meet(true, SAID, key, at_us, fields)
    }

    pub(crate) fn works(&mut self, works: &TasksProgress, at_us: u64) {
        self.stood(
            TasksProgress::TOPIC,
            serde_json::to_value(works).ok(),
            at_us,
        );
    }

    pub(crate) fn due(&mut self, due: &ScheduleDue, at_us: u64) {
        self.stood(ScheduleDue::TOPIC, due_facts(due), at_us);
    }

    pub(crate) fn voice(&mut self, now: &VoiceNow, at_us: u64) {
        self.stood(VoiceNow::TOPIC, Some(voice_facts(now)), at_us);
    }

    fn stood(&mut self, topic: &'static str, fields: Option<Value>, at_us: u64) {
        let Some(fields) = fields else { return };
        let same = (self.stands.get(topic)).is_some_and(|stands| stands.fields == fields);
        if !same {
            let stands = Stands {
                since_us: at_us,
                fields,
                met: false,
            };
            self.stands.insert(topic, stands);
        }
    }

    /// What `world/state` said at `at_us`.
    pub(crate) fn world(&mut self, part: &Part, at_us: u64) -> Vec<String> {
        let mut told = Vec::new();
        let news = part.happened().map(|list| self.taken.news(list));
        for one in news.into_iter().flatten() {
            let (topic, (key, fields), of_us) = match &one {
                Told::Heard(of_us, line) => (HEARD, line_facts(line), *of_us),
                Told::Said(of_us, said) => (SAID, said_facts(said), *of_us),
            };
            if !fields["text"].is_null() && fields["text"] == "" {
                continue;
            }
            // From before this program listened: it can't have it by the old way.
            if of_us >= self.began_us {
                told.extend(self.meet(false, topic, key, at_us, fields));
            }
        }
        let works = part
            .works()
            .and_then(|works| serde_json::to_value(works).ok());
        self.held_against(TasksProgress::TOPIC, works, at_us, &mut told);
        self.held_against(ScheduleDue::TOPIC, part.due(), at_us, &mut told);
        let voice = part.voice().map(voice_facts);
        self.held_against(VoiceNow::TOPIC, voice, at_us, &mut told);
        told
    }

    /// Something that stands: the world may be behind, so what has stood for [`APART_US`] is held against it.
    fn held_against(
        &mut self,
        topic: &'static str,
        world: Option<Value>,
        at_us: u64,
        told: &mut Vec<String>,
    ) {
        let Some(stands) = self.stands.get_mut(topic) else {
            return;
        };
        let world = world.unwrap_or_default();
        let count = self.counts.entry(topic).or_default();
        let behind_us = at_us.saturating_sub(stands.since_us);
        if world == stands.fields {
            if self.apart.remove(topic).is_some() {
                told.push(format!("{topic} is the same again"));
            }
            if !std::mem::replace(&mut stands.met, true) {
                count.both += 1;
                count.latest_ms = count.latest_ms.max(behind_us / 1_000);
            }
        } else if behind_us > APART_US && self.apart.get(topic) != Some(&stands.fields) {
            count.differ += 1;
            let how = match &world {
                Value::Null => "the world hasn't got it".to_owned(),
                world => format!("differs in {}", differing(&stands.fields, world).join(", ")),
            };
            told.push(format!("{topic}: {how}"));
            self.apart.insert(topic, stands.fields.clone());
        }
    }

    /// A message by one of the two ways: with that of the other they are held against each other.
    fn meet(
        &mut self,
        old: bool,
        topic: &'static str,
        key: String,
        at_us: u64,
        fields: Value,
    ) -> Vec<String> {
        let (mine, theirs) = if old {
            (&mut self.old, &mut self.new)
        } else {
            (&mut self.new, &mut self.old)
        };
        let of_it = |one: &Waits| one.topic == topic && one.key == key;
        let Some(at) = theirs.iter().position(of_it) else {
            mine.push(Waits {
                topic,
                key,
                at_us,
                fields,
            });
            return Vec::new();
        };
        let other = theirs.remove(at);
        let count = self.counts.entry(topic).or_default();
        count.both += 1;
        count.latest_ms = (count.latest_ms).max(other.at_us.abs_diff(at_us) / 1_000);
        let differ = differing(&fields, &other.fields);
        if differ.is_empty() {
            return Vec::new();
        }
        count.differ += 1;
        vec![format!("{topic} {key}: differs in {}", differ.join(", "))]
    }

    /// What has waited too long for the other way, and now and then the count.
    pub(crate) fn overdue(&mut self, now_us: u64) -> Vec<String> {
        let mut told = Vec::new();
        for (waits, how) in [
            (&mut self.old, "the world hasn't got it"),
            (&mut self.new, "the world alone has it"),
        ] {
            for one in waits.extract_if(.., |one| now_us.saturating_sub(one.at_us) > APART_US) {
                self.counts.entry(one.topic).or_default().differ += 1;
                told.push(format!("{} {}: {how}", one.topic, one.key));
            }
        }
        if now_us.saturating_sub(self.counted_us) >= COUNT_EVERY_US {
            self.counted_us = now_us;
            let counts = self.counts.iter().map(|(topic, count)| {
                let Count {
                    both,
                    differ,
                    latest_ms,
                } = count;
                format!("{topic} {both} by both, {differ} differ, {latest_ms} ms apart at most")
            });
            told.push(format!("so far: {}", counts.collect::<Vec<_>>().join("; ")));
        }
        told
    }
}

/// `voice/now` without its clock: it is said each second.
fn voice_facts(now: &VoiceNow) -> Value {
    let mut fields = serde_json::to_value(now).unwrap_or_default();
    fields["at_us"] = Value::Null;
    fields
}

/// Holds the old ways against the world until `stop`, and says in the journal where they differ. It decides nothing: whatever goes
/// wrong here, the talk goes on by its own topics.
pub fn beside(bus: &pai_bus::Bus, stop: &std::sync::atomic::AtomicBool) -> std::io::Result<()> {
    use std::sync::atomic::Ordering;
    const NAME: &str = "mind_beside";
    let on = |topic: &str, kind: &str| bus.subscribe_typed(topic, NAME, kind);
    let mut lines = on(HearingLine::TOPIC, HearingLine::TYPE)?;
    let mut said = on(SaidLine::TOPIC, SaidLine::TYPE)?;
    let mut works = on(TasksProgress::TOPIC, TasksProgress::TYPE)?;
    let mut dues = on(ScheduleDue::TOPIC, ScheduleDue::TYPE)?;
    let mut voice = on(VoiceNow::TOPIC, VoiceNow::TYPE)?;
    let mut world = bus.subscribe(crate::WORLD_TOPIC, NAME)?;
    let mut two = Beside::new(crate::clock::now_us());
    while !stop.load(Ordering::SeqCst) {
        let _ = pai_bus::wait([&lines, &said, &works, &dues, &voice, &world], READ_EVERY);
        let mut told = Vec::new();
        while let Ok(Some(message)) = lines.recv(std::time::Duration::ZERO) {
            if let Ok(line) = message.parse() {
                told.extend(two.heard(&line, message.header.at_us));
            }
        }
        while let Ok(Some(message)) = said.recv(std::time::Duration::ZERO) {
            if let Ok(line) = message.parse() {
                told.extend(two.said(&line, message.header.at_us));
            }
        }
        while let Ok(Some(message)) = works.recv(std::time::Duration::ZERO) {
            if let Ok(now) = message.parse() {
                two.works(&now, message.header.at_us);
            }
        }
        while let Ok(Some(message)) = dues.recv(std::time::Duration::ZERO) {
            if let Ok(due) = message.parse() {
                two.due(&due, message.header.at_us);
            }
        }
        while let Ok(Some(message)) = voice.recv(std::time::Duration::ZERO) {
            if let Ok(now) = message.parse() {
                two.voice(&now, message.header.at_us);
            }
        }
        while let Ok(Some(message)) = world.recv(std::time::Duration::ZERO) {
            if let Ok(part) = message.parse::<Part>() {
                told.extend(two.world(&part, message.header.at_us));
            }
        }
        told.extend(two.overdue(crate::clock::now_us()));
        for one in told {
            eprintln!("pai-mind: beside the world: {one}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn part(world: Value) -> Part {
        serde_json::from_value(world).unwrap()
    }

    fn list(n: u64, entries: Value) -> WorldHappened {
        let happened = json!({"n": n, "entries": entries});
        part(json!({"happened": happened})).happened.unwrap()
    }

    fn heard(n: u64, again: Option<&str>, words: &str) -> Value {
        let mut heard = json!({"words": words, "faced": false, "person_sure": 97});
        if let Some(again) = again {
            heard["again"] = json!(again);
        }
        json!({"n": n, "kind": "heard", "at_us": 9 * S, "since_us": 8 * S, "ref": format!("l-{n}"), "heard": heard})
    }

    fn line(id: &str, again: Option<&str>, words: &str) -> HearingLine {
        let mut line = json!({"line": id, "final": true, "called": {"open": false}, "start_us": 8 * S,
            "words": words, "person_sure": 97});
        if let Some(again) = again {
            line["again"] = json!(again);
        }
        serde_json::from_value(line).unwrap()
    }

    fn said(n: u64, ask: &str, text: &str, cut: bool) -> Value {
        json!({"n": n, "kind": "said", "at_us": 9 * S, "since_us": 9 * S, "ref": ask,
            "said": {"text": text, "by": "lamp", "answers": "l-1", "cut": cut}})
    }

    /// However often the world is said, each line comes once, and once more as its second reading ends: also where that brought
    /// the same words.
    #[test]
    fn a_line_comes_once_and_again_as_its_second_reading_ends() {
        let mut taken = Taken::default();
        let first = list(1, json!([heard(1, Some("coming"), "Add six")]));
        let told = |of: HearingLine| vec![Told::Heard(9 * S, of)];
        assert_eq!(
            taken.news(&first),
            told(line("l-1", Some("coming"), "Add six"))
        );
        assert_eq!(taken.news(&first), []);
        for (n, how) in [(1, "not_read"), (3, "better")] {
            if n > 1 {
                let coming = list(n, json!([heard(n, Some("coming"), "Add six")]));
                assert_eq!(taken.news(&coming).len(), 1);
            }
            let ended = list(n, json!([heard(n, Some(how), "Add six")]));
            let id = format!("l-{n}");
            assert_eq!(taken.news(&ended), told(line(&id, Some(how), "Add six")));
            assert_eq!(taken.news(&ended), []);
        }
    }

    /// Called only by its words, or behind its end, a line is read again once it has been told: its better words come all the same.
    #[test]
    fn a_line_called_behind_its_end_comes_again_with_its_better_words() {
        for coming_was_seen in [true, false] {
            let mut taken = Taken::default();
            let mut comes = |again: Option<&str>, words: &str| {
                let news = taken.news(&list(1, json!([heard(1, again, words)])));
                assert_eq!(news, [Told::Heard(9 * S, line("l-1", again, words))]);
                let once = list(1, json!([heard(1, again, words)]));
                assert_eq!(taken.news(&once), [], "{again:?}");
            };
            comes(None, "Can it fry?");
            if coming_was_seen {
                comes(Some("coming"), "Can it fry?");
            }
            comes(Some("better"), "Can it fly?");
        }
    }

    /// Of an answer cut short the talk has all that was written, whether some of it was heard or none.
    #[test]
    fn what_was_cut_comes_as_it_was_written_and_once() {
        let whole = "It is six. Shall I set a timer?";
        let written = |ask: &str| {
            let mut one = said(0, ask, whole, true);
            one["n"] = json!(0);
            one["said"]["ended"] = json!({"heard": 7});
            one
        };
        let texts = |news: Vec<Told>| -> Vec<(Option<String>, String)> {
            let said = news.into_iter().map(|one| match one {
                Told::Said(_, said) => (said.ask, said.text),
                Told::Heard(..) => panic!("nobody was heard"),
            });
            said.collect()
        };
        let mut taken = Taken::default();
        let happened = json!({"n": 1, "entries": [said(1, "a-1", "It is six.", true)],
            "unheard": [written("a-1"), written("a-2")]});
        let world = part(json!({"happened": happened}));
        let news = texts(taken.news(world.happened().unwrap()));
        let all = ["a-1", "a-2"].map(|ask| (Some(ask.to_owned()), whole.to_owned()));
        assert_eq!(news, all);
        assert_eq!(texts(taken.news(world.happened().unwrap())), []);
    }

    /// The same by both ways is nothing to say, whichever comes first. A field that differs is named, and no word is told.
    #[test]
    fn the_two_ways_are_held_against_each_other_by_their_fields() {
        for old_first in [true, false] {
            for (words, differs) in [("Add six", false), ("Add sex", true)] {
                let mut two = Beside::new(S);
                let world = part(json!({"happened": {"n": 1, "entries": [heard(1, None, words)]}}));
                let mut told = Vec::new();
                if old_first {
                    told.extend(two.heard(&line("l-1", None, "Add six"), 9 * S));
                }
                told.extend(two.world(&world, 9 * S + 4_000));
                if !old_first {
                    told.extend(two.heard(&line("l-1", None, "Add six"), 9 * S + 5_000));
                }
                let want: &[&str] = if differs {
                    &["hearing/line l-1 once: differs in words"]
                } else {
                    &[]
                };
                assert_eq!(told, want);
                assert_eq!(two.overdue(20 * S), [""; 0]);
            }
        }
    }

    #[test]
    fn what_comes_by_one_way_alone_is_told_once_it_is_overdue() {
        let mut two = Beside::new(S);
        two.heard(&line("l-1", None, "Add six"), 9 * S);
        let world = part(json!({"happened": {"n": 2, "entries": [said(2, "a-1", "Six.", false)]}}));
        two.world(&world, 9 * S);
        assert_eq!(two.overdue(10 * S), [""; 0]);
        let told = two.overdue(13 * S);
        assert_eq!(
            told,
            [
                "hearing/line l-1 once: the world hasn't got it",
                "voice/line a-1 l-1: the world alone has it"
            ]
        );
        // From before this program listened: no difference.
        let mut late = Beside::new(30 * S);
        late.world(&world, 31 * S);
        assert_eq!(late.overdue(40 * S), [""; 0]);
    }

    /// What stands may be a moment behind. Once it is not, it is told by its fields, once, and that it is over.
    #[test]
    fn what_stands_is_given_its_time_and_told_once() {
        let mut two = Beside::new(S);
        let now = |owed: bool| -> VoiceNow {
            let now = json!({"answers": "l-1", "at_us": 2 * S, "owed": owed});
            serde_json::from_value(now).unwrap()
        };
        let world = |owed: bool| part(json!({"signals": {"voice": now(owed)}}));
        two.voice(&now(true), 2 * S);
        assert_eq!(two.world(&world(false), 3 * S), [""; 0]);
        let told = two.world(&world(false), 6 * S);
        assert_eq!(told, ["voice/now: differs in owed"]);
        assert_eq!(two.world(&world(false), 7 * S), [""; 0]);
        assert_eq!(
            two.world(&world(true), 8 * S),
            ["voice/now is the same again"]
        );
        let none = two.world(&part(json!({})), 9 * S);
        assert_eq!(none, ["voice/now: the world hasn't got it"]);
    }

    /// The work and the schedule put together from the world are the messages they came from.
    #[test]
    fn the_work_and_what_is_due_are_the_same_out_of_the_world() {
        let store = "a".repeat(32);
        let works = json!({"store_id": store, "since_us": 4, "tasks": [
            {"id": 3, "status": "started", "ask": "a-1", "line_us": 7}]});
        let due = json!({"stamp": {"clock_id": "boot", "at_us": 100, "sequence": 1}, "store_id": store,
            "revision": 2, "enabled": true, "ready": true, "pending": 1, "waiting_for_clock": 0, "missed_skill": true,
            "oldest": {"id": 1, "delivery": 1, "late": false, "late_by_ms": 40, "due_unix_ms": 1000,
                "words": {"kind": "timer", "text": "eggs"}}});
        let works: TasksProgress = serde_json::from_value(works).unwrap();
        let due: ScheduleDue = serde_json::from_value(due).unwrap();
        let oldest = ScheduleNotice {
            late_by_ms: None,
            ..due.oldest.clone().unwrap()
        };
        let world = part(json!({
            "self": {"tasks": works.tasks, "tasks_from": {"store_id": works.store_id, "since_us": works.since_us}},
            "signals": {"schedule": ScheduleStands::of(&due), "due": oldest}}));
        assert_eq!(world.works().unwrap(), works);
        assert_eq!(world.due(), due_facts(&due));
        let mut two = Beside::new(S);
        two.works(&works, 2 * S);
        two.due(&due, 2 * S);
        assert_eq!(two.world(&world, 9 * S), [""; 0]);
        assert_eq!(two.counts.values().map(|count| count.both).sum::<u32>(), 2);
    }
}
