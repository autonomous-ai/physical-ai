//! `voice/heard` and `voice/said` as released programs read them: the old
//! voice's own while it says them, and, once it is gone, made from the lines of
//! the parts that hear and speak. Those two parts' lines alone are taken (the
//! old voice writes `hearing/line` and `voice/line` too, beside its own
//! words), so nothing is told twice. `voice/line` itself passes through here.
//!
//! Only what was in the old topics is made: the words, that they are whole, and
//! the request, a number made from the heard line's id on both so that a program
//! can pair them. Never who spoke, or anything else
//! a line carries.
//!
//! A line marked `care` or `harm` reads as one with no words made out, and what
//! is said to it is told on neither `voice/said` nor `voice/line`. Whoever writes
//! `hearing/line` marks it: the hearing part, the old voice, or the mind for a
//! typed one. The marks are kept once for the whole bridge, from its start
//! ([`Marks`]), so a program that subscribes late misses none. An answer to
//! anything else, the lamp's own note or a task's news, is told, unless the
//! newest line heard with words is a marked one: the mind's own word that it is
//! still here is such a note. Until the bridge has heard a line since it started
//! it can't know which is which, and tells no answer to any.
//!
//! `mind/decision` passes without its `withheld` ([`for_programs`]).

use crate::feeds::VoiceFrom;
use pai_bus::{Bus, Kind, Message, Subscriber};
use pai_msgs::{
    HearingLine, LineBy, LineSource, MindCause, MindDecision, OwnLine, ReadAgain, SaidLine, Speech,
    memory_record::Withheld,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    io,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

/// The topics told here, each with its type.
pub const TOPICS: [(&str, &str); 3] = [
    (Speech::TOPICS[0], Speech::TYPE),
    (Speech::TOPICS[1], Speech::TYPE),
    (SaidLine::TOPIC, SaidLine::TYPE),
];
const HEARD: &str = Speech::TOPICS[0];
const SAID: &str = Speech::TOPICS[1];

/// The writers of the lines, as their product units run them.
const HEARD_BY: &[pai_bus::Writer] = &[
    pai_bus::Writer::new("pai-hear.service", "pai"),
    pai_bus::Writer::new("pai-voice.service", "root"),
    pai_bus::Writer::new("pai-mind.service", "pai"),
];
const SPEAK: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-speak.service", "pai")];
/// The line ids kept, of those told and of those marked.
const KEPT: usize = 256;
/// The wait for the topic itself, the others read without one.
const WAIT: Duration = Duration::from_millis(20);

fn marked(line: &HearingLine) -> bool {
    line.care || line.harm
}

/// The request number of the heard line `id`, one a program's JSON reader holds
/// exactly.
fn request(id: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    hasher.finish() >> 11
}

/// What `hearing/line` adds to `voice/heard`: a line that is over, its second
/// reading too. One with no words made out has an empty text, as the old voice
/// told it, and a marked one reads the same.
fn heard(line: &HearingLine) -> Option<Value> {
    if !line.r#final || line.words_unknown || line.again == Some(ReadAgain::Coming) {
        return None;
    }
    let words = line.words.as_deref().filter(|_| !marked(line));
    Some(json!({
        "text": words.unwrap_or_default(),
        "finished": true,
        "request": request(&line.line),
    }))
}

/// What `voice/line` adds to `voice/said`: the lamp's answer, never a
/// computer's or a skill's line or one of the lamp's fixed ones.
fn said(line: &SaidLine) -> Option<Value> {
    if line.by != LineBy::Lamp || line.source != LineSource::Reply || line.text.is_empty() {
        return None;
    }
    let mut said = json!({"text": line.text, "finished": true});
    if let Some(request) = line.answers.as_deref().map(request).or(line.request) {
        said["request"] = request.into();
    }
    Some(said)
}

/// `message` as the old `topic` has it, saying `words`.
fn old(topic: &str, mut message: Message, words: &Value) -> Option<Message> {
    message.header.topic = topic.to_owned();
    message.header.kind = Kind::Event;
    message.header.type_name = Some(Speech::TYPE.to_owned());
    message.payload = serde_json::to_vec(words).ok()?;
    Some(message)
}

/// Line ids, the oldest first.
#[derive(Default)]
struct Ids(VecDeque<String>);

impl Ids {
    fn has(&self, id: &str) -> bool {
        self.0.iter().any(|kept| kept == id)
    }

    /// Keeps `id`; false if it was kept already.
    fn add(&mut self, id: &str) -> bool {
        if self.has(id) {
            return false;
        }
        if self.0.len() == KEPT {
            self.0.pop_front();
        }
        self.0.push_back(id.to_owned());
        true
    }
}

/// Which lines are marked, read once for every feed from the bridge's start.
pub struct Marks {
    hearing: Subscriber,
    /// The mind's decisions: the other lines an answer is to, and the answers
    /// it keeps back for care.
    decided: Subscriber,
    /// The lines heard: an answer to any other id is to a note.
    known: Ids,
    marked: Ids,
    /// What answers these says a sign-in's code or account: lines, and the
    /// mind's decisions.
    secret: Ids,
    /// The newest line with words: when it began, and its id.
    newest: Option<(u64, String)>,
}

/// A part's subscription to `line`, taken from `writers` alone on a lamp.
fn part(
    bus: &Bus,
    from: VoiceFrom,
    line: &str,
    type_name: &str,
    writers: &'static [pai_bus::Writer],
) -> io::Result<Subscriber> {
    match from {
        VoiceFrom::Service => bus.subscribe_from(line, crate::feeds::NAME, type_name, writers),
        VoiceFrom::Simulator => bus.subscribe_typed(line, crate::feeds::NAME, type_name),
    }
}

/// All that is there, after waiting up to `wait` for the first.
fn drain(subscriber: &mut Subscriber, mut wait: Duration) -> Vec<Message> {
    let mut all = Vec::new();
    loop {
        match subscriber.recv(wait) {
            Ok(Some(message)) => all.push(message),
            Ok(None) => return all,
            Err(_) => {
                std::thread::sleep(WAIT);
                return all;
            }
        }
        wait = Duration::ZERO;
    }
}

impl Marks {
    pub fn on(bus: &Bus, from: VoiceFrom) -> io::Result<Arc<Mutex<Self>>> {
        Ok(Arc::new(Mutex::new(Self {
            hearing: part(bus, from, HearingLine::TOPIC, HearingLine::TYPE, HEARD_BY)?,
            decided: part(
                bus,
                from,
                MindDecision::TOPIC,
                MindDecision::TYPE,
                MindDecision::WRITERS,
            )?,
            known: Ids::default(),
            marked: Ids::default(),
            secret: Ids::default(),
            newest: None,
        })))
    }

    /// Takes in the lines and decisions there are now.
    pub fn read(&mut self) {
        for message in drain(&mut self.hearing, Duration::ZERO) {
            let Ok(line) = message.parse::<HearingLine>() else {
                continue;
            };
            self.known.add(&line.line);
            if marked(&line) {
                self.marked.add(&line.line);
            }
            // A sound with no words is no newer word of theirs, and neither is
            // an earlier line said again.
            if line.words.is_some()
                && (self.newest.as_ref()).is_none_or(|(start_us, _)| *start_us <= line.start_us)
            {
                self.newest = Some((line.start_us, line.line));
            }
        }
        for message in drain(&mut self.decided, Duration::ZERO) {
            let Ok(decision) = message.parse::<MindDecision>() else {
                continue;
            };
            // Lines answered together: one marked marks the answer to all.
            let lines = || std::iter::once(&decision.cause_id).chain(&decision.also);
            if decision.withheld == Some(Withheld::SignIn) {
                for id in lines().chain([&decision.id]) {
                    self.secret.add(id);
                }
            }
            if lines().any(|line| self.marked.has(line)) {
                for line in lines() {
                    self.marked.add(line);
                }
            }
        }
    }

    /// Whether what answers `id` may be told.
    fn may_answer(&self, id: &str) -> bool {
        let note = !self.known.has(id);
        let held = note && (self.newest.as_ref()).is_none_or(|(_, newest)| self.marked.has(newest));
        !self.marked.has(id) && !self.secret.has(id) && !held
    }

    /// Whether a program may get the lamp's line: not one of its own for care,
    /// nor an answer that may not be told ([`Self::may_answer`]). One that
    /// answers no line is known by the ask it says.
    fn may_say(&self, line: &SaidLine) -> bool {
        let asked = line.ask.as_deref().and_then(|ask| ask.rsplit_once("-s"));
        line.own != Some(OwnLine::Care)
            && line.answers.as_deref().is_none_or(|id| self.may_answer(id))
            && !asked.is_some_and(|(decision, _)| self.secret.has(decision))
    }

    /// `mind/decision` as programs get it, any other message as it is: none of
    /// an answer that may not be told, whole, and never `withheld`, which says
    /// in a word why something is missing.
    pub fn for_programs(&self, mut message: Message) -> Option<Message> {
        if message.header.topic != MindDecision::TOPIC {
            return Some(message);
        }
        let mut body = message.json().ok()?;
        let decision: MindDecision = serde_json::from_value(body.clone()).ok()?;
        let mut lines = std::iter::once(&decision.cause_id).chain(&decision.also);
        let told = decision.withheld != Some(Withheld::SignIn)
            && lines.all(|id| {
                !self.marked.has(id)
                    && !self.secret.has(id)
                    && (decision.cause != MindCause::Line || self.may_answer(id))
            });
        if !told {
            return None;
        }
        body.as_object_mut()?.remove("withheld");
        message.payload = serde_json::to_vec(&body).ok()?;
        Some(message)
    }
}

/// The subscribers one topic is told from.
pub struct Talk {
    topic: &'static str,
    /// The topic itself, as it is on the bus.
    bus: Subscriber,
    /// The hearing part's lines, for `voice/heard`.
    hearing: Option<Subscriber>,
    /// The speaking part's lines, for `voice/said`.
    speaking: Option<Subscriber>,
    from: VoiceFrom,
    told: Ids,
    marks: Arc<Mutex<Marks>>,
}

impl Talk {
    /// `topic`, one of [`TOPICS`].
    pub fn on(
        bus: &Bus,
        topic: &'static str,
        from: VoiceFrom,
        marks: Arc<Mutex<Marks>>,
    ) -> io::Result<Self> {
        Ok(Self {
            topic,
            bus: bus.subscribe(topic, crate::feeds::NAME)?,
            hearing: (topic == HEARD)
                .then(|| part(bus, from, HearingLine::TOPIC, HearingLine::TYPE, HEARD_BY))
                .transpose()?,
            speaking: (topic == SAID)
                .then(|| part(bus, from, SaidLine::TOPIC, SaidLine::TYPE, SPEAK))
                .transpose()?,
            from,
            told: Ids::default(),
            marks,
        })
    }

    /// The next messages of the topic, waited for a moment.
    pub fn next(&mut self) -> Vec<Message> {
        let own = drain(&mut self.bus, WAIT);
        let speaking = self.speaking.as_mut();
        let speaking = speaking.map(|speaking| drain(speaking, Duration::ZERO));
        let mut told = self.hear();
        // Read after what may answer them, so that a mark is known by then.
        let mut marks = self.marks.lock().unwrap_or_else(PoisonError::into_inner);
        marks.read();
        let lines = self.topic == SaidLine::TOPIC;
        told.extend(
            own.into_iter()
                .filter(|message| !lines || passes(&marks, message)),
        );
        for message in speaking.into_iter().flatten() {
            if (self.from == VoiceFrom::Service || message.header.source == "speak")
                && passes(&marks, &message)
                && let Ok(line) = message.parse::<SaidLine>()
                && let Some(words) = said(&line)
            {
                told.extend(old(SAID, message, &words));
            }
        }
        told
    }

    /// What the hearing part's own lines add to `voice/heard`.
    fn hear(&mut self) -> Vec<Message> {
        let mut told = Vec::new();
        let Some(hearing) = &mut self.hearing else {
            return told;
        };
        for message in drain(hearing, Duration::ZERO) {
            if message.header.source == "hear"
                && let Ok(line) = message.parse::<HearingLine>()
                && let Some(words) = heard(&line)
                && self.told.add(&line.line)
            {
                told.extend(old(HEARD, message, &words));
            }
        }
        told
    }
}

/// Whether a program may get `message`, one of `voice/line`'s whatever type it
/// names: all but an answer that may not be told ([`Marks::may_answer`]), and
/// the lamp's own line that goes beside an answer to a marked one.
fn passes(marks: &Marks, message: &Message) -> bool {
    let line = message.json().ok();
    line.and_then(|line| serde_json::from_value::<SaidLine>(line).ok())
        .is_some_and(|line| marks.may_say(&line))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(more: Value) -> Value {
        let mut line = json!({
            "line": "l1", "final": true, "called": {"open": true}, "face": "f1", "faced": true,
            "start_us": 1, "words": "what is the time",
        });
        for (key, value) in more.as_object().unwrap() {
            line[key] = value.clone();
        }
        line
    }

    fn told(line: Value) -> Option<Value> {
        heard(&serde_json::from_value(line).unwrap())
    }

    fn words(text: &str) -> Value {
        json!({"text": text, "finished": true, "request": request("l1")})
    }

    #[test]
    fn a_line_that_is_over_is_heard_and_a_marked_one_as_one_with_no_words() {
        assert_eq!(told(line(json!({}))), Some(words("what is the time")));
        assert_eq!(told(line(json!({"final": false}))), None);
        assert_eq!(told(line(json!({"again": "coming"}))), None);
        let mut silent = line(json!({}));
        silent.as_object_mut().unwrap().remove("words");
        assert_eq!(told(silent.clone()), Some(words("")));
        // Nothing of it says why.
        assert_eq!(told(line(json!({"care": true}))), told(silent.clone()));
        assert_eq!(
            told(line(json!({"care": true, "harm": true}))),
            told(silent)
        );
    }

    /// What `topic` tells as `parts` say their messages in turn: each the
    /// topic, the part's name and the message.
    fn run(topic: &'static str, tag: &str, parts: &[(&str, &str, Value)]) -> Vec<Value> {
        // Short: a bus socket's path has a length limit.
        let root = std::env::temp_dir().join(format!("{tag}{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut talk = Talk::on(
            &bus,
            topic,
            VoiceFrom::Simulator,
            Marks::on(&bus, VoiceFrom::Simulator).unwrap(),
        )
        .unwrap();
        let mut publishers = Vec::new();
        let mut all = Vec::new();
        for (on, name, message) in parts {
            let declaration = match *on {
                MindDecision::TOPIC => MindDecision::declaration(),
                HearingLine::TOPIC => HearingLine::declaration(),
                SaidLine::TOPIC => SaidLine::declaration(),
                _ => Speech::declaration(),
            };
            let mut publisher = bus.publisher_declared(on, &declaration, name).unwrap();
            publisher
                .publish_json(pai_bus::monotonic_us(), message)
                .unwrap();
            publishers.push(publisher);
            for _ in 0..3 {
                all.extend(talk.next().iter().map(|message| {
                    assert_eq!(message.header.topic, topic);
                    message.json().unwrap()
                }));
            }
        }
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
        all
    }

    fn hears(more: Value) -> (&'static str, &'static str, Value) {
        (HearingLine::TOPIC, "hear", line(more))
    }

    #[test]
    fn a_line_is_heard_once_whoever_of_the_two_says_it() {
        let old = json!({"text": "what is the time", "finished": true, "request": 4});
        // The old voice: its own words, and its line beside them is left alone.
        let all = run(
            HEARD,
            "th",
            &[
                (HEARD, "voice", old.clone()),
                (HearingLine::TOPIC, "voice", line(json!({}))),
                hears(json!({})),
                // Its second reading: the same line, final again.
                hears(json!({"words": "what's the time", "again": "better"})),
            ],
        );
        assert_eq!(all, [old, words("what is the time")]);
    }

    #[test]
    fn a_line_read_again_waits_for_that_reading() {
        let better = hears(json!({"words": "turn off the light", "again": "better"}));
        let all = run(
            HEARD,
            "tr",
            &[
                hears(json!({"words": "turn of the light", "again": "coming"})),
                better.clone(),
                better,
            ],
        );
        assert_eq!(all, [words("turn off the light")]);
    }

    fn says(name: &'static str, more: Value) -> (&'static str, &'static str, Value) {
        let mut said = json!({"text": "Noon.", "by": "lamp", "source": "reply"});
        for (key, value) in more.as_object().unwrap() {
            said[key] = value.clone();
        }
        (SaidLine::TOPIC, name, said)
    }

    #[test]
    fn what_is_said_to_a_marked_line_is_on_neither_topic() {
        for (topic, tag, name) in [(SAID, "ts", "speak"), (SaidLine::TOPIC, "tl", "voice")] {
            let all = run(
                topic,
                tag,
                &[
                    hears(json!({"care": true})),
                    hears(json!({"line": "l2"})),
                    says(name, json!({"answers": "l1"})),
                    says(name, json!({"answers": "l2"})),
                ],
            );
            assert_eq!(all.len(), 1, "{topic}");
        }
        let care = says("voice", json!({"text": "", "own": "care"}));
        assert_eq!(run(SaidLine::TOPIC, "to", &[care]), [] as [Value; 0]);
    }

    #[test]
    fn a_mark_counts_whoever_of_the_three_writes_it() {
        for (writer, tag) in [("voice", "mv"), ("mind", "mm")] {
            let marked = (
                HearingLine::TOPIC,
                writer,
                line(json!({"care": true, "harm": true})),
            );
            let answer = says("voice", json!({"answers": "l1"}));
            let all = run(SaidLine::TOPIC, tag, &[marked, answer]);
            assert_eq!(all, [] as [Value; 0], "{writer}");
        }
    }

    #[test]
    fn a_note_s_answer_is_told_once_a_line_has_been_heard() {
        let note = says("speak", json!({"answers": "note-1"}));
        assert_eq!(
            run(SAID, "au", std::slice::from_ref(&note)),
            [] as [Value; 0]
        );
        assert_eq!(run(SAID, "an", &[hears(json!({})), note]).len(), 1);
    }

    #[test]
    fn a_note_waits_while_the_newest_words_heard_are_marked() {
        let note = || says("speak", json!({"answers": "note-1"}));
        let care = hears(json!({"care": true, "harm": true, "start_us": 5}));
        let mut sound = line(json!({"line": "l2", "start_us": 9}));
        sound.as_object_mut().unwrap().remove("words");
        let sound = (HearingLine::TOPIC, "hear", sound);
        let parts = [care.clone(), note(), sound, note()];
        assert_eq!(run(SAID, "nw", &parts), [] as [Value; 0]);
        let later = hears(json!({"line": "l3", "start_us": 12}));
        assert_eq!(run(SAID, "nf", &[care, later, note()]).len(), 1);
    }

    #[test]
    fn a_line_that_names_no_type_is_judged_too() {
        let root = std::env::temp_dir().join(format!("nt{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, VoiceFrom::Simulator).unwrap();
        let mut talk = Talk::on(&bus, SaidLine::TOPIC, VoiceFrom::Simulator, marks).unwrap();
        let mut voice = bus
            .publisher(SaidLine::TOPIC, Kind::Event, "voice")
            .unwrap();
        let care = json!({"text": "", "by": "lamp", "source": "reply", "own": "care"});
        voice.publish_json(pai_bus::monotonic_us(), &care).unwrap();
        assert!(talk.next().is_empty());
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn what_says_a_sign_in_is_told_by_neither_topic() {
        let decided = || {
            (
                MindDecision::TOPIC,
                "mind",
                json!({"id": "d1", "cause": "line", "cause_id": "l1", "said": true,
                       "withheld": "sign_in"}),
            )
        };
        // By the line it answers, and, answering none, by the ask it says.
        for (tag, answer) in [
            ("sl", json!({"answers": "l1"})),
            ("sa", json!({"ask": "d1-s1"})),
        ] {
            let answer = says("speak", answer);
            let all = run(SAID, tag, &[hears(json!({})), decided(), answer]);
            assert_eq!(all, [] as [Value; 0], "{tag}");
        }
    }

    #[test]
    fn a_decision_on_a_marked_line_or_a_sign_in_is_not_told_at_all() {
        let root = std::env::temp_dir().join(format!("dd{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let marks = Marks::on(&bus, VoiceFrom::Simulator).unwrap();
        let mut hearing = bus
            .publisher_declared(HearingLine::TOPIC, &HearingLine::declaration(), "hear")
            .unwrap();
        let mut decides = bus
            .publisher_declared(MindDecision::TOPIC, &MindDecision::declaration(), "mind")
            .unwrap();
        let mut reads = bus.subscribe(MindDecision::TOPIC, "test").unwrap();
        for more in [json!({"care": true}), json!({"line": "l2"})] {
            hearing
                .publish_json(pai_bus::monotonic_us(), &line(more))
                .unwrap();
        }
        let mut told = |more: Value| {
            let mut body = json!({"id": "d1", "cause": "line", "said": true});
            for (key, value) in more.as_object().unwrap() {
                body[key] = value.clone();
            }
            decides
                .publish_json(pai_bus::monotonic_us(), &body)
                .unwrap();
            let message = reads.recv(Duration::from_secs(1)).unwrap().unwrap();
            let mut marks = marks.lock().unwrap();
            marks.read();
            let message = marks.for_programs(message);
            message.map(|message| message.json().unwrap())
        };
        assert_eq!(told(json!({"cause_id": "l1"})), None);
        assert_eq!(told(json!({"cause_id": "l2", "withheld": "sign_in"})), None);
        // One that says no words and isn't marked goes on, without its why.
        let kept = told(json!({"cause_id": "l3", "cause": "moment", "withheld": "forgot"}));
        assert_eq!(kept.unwrap().get("withheld"), None);
        drop((reads, decides, hearing, marks));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_line_answered_with_a_marked_one_hides_the_answer() {
        let decided = json!({
            "id": "d1", "cause": "line", "cause_id": "l1", "also": ["l2"], "said": true,
        });
        let all = run(
            SAID,
            "am",
            &[
                (HearingLine::TOPIC, "hear", line(json!({"care": true}))),
                (HearingLine::TOPIC, "hear", line(json!({"line": "l2"}))),
                (MindDecision::TOPIC, "mind", decided),
                says("speak", json!({"answers": "l2"})),
            ],
        );
        assert_eq!(all, [] as [Value; 0]);
    }

    #[test]
    fn many_pieces_of_the_old_voice_come_at_once() {
        let root = std::env::temp_dir().join(format!("tm{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut talk = Talk::on(
            &bus,
            SAID,
            VoiceFrom::Simulator,
            Marks::on(&bus, VoiceFrom::Simulator).unwrap(),
        )
        .unwrap();
        let mut voice = bus
            .publisher_declared(SAID, &Speech::declaration(), "voice")
            .unwrap();
        for n in 0..50 {
            let piece = json!({"text": n.to_string(), "finished": false});
            voice.publish_json(pai_bus::monotonic_us(), &piece).unwrap();
        }
        // Far under a wait for each.
        assert_eq!(talk.next().len(), 50);
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_the_lamp_s_answers_are_said() {
        // The answer to a heard line carries that line's number.
        let answer = says("speak", json!({"answers": "l1"})).2;
        assert_eq!(
            said(&serde_json::from_value(answer).unwrap()).unwrap()["request"],
            words("")["request"]
        );
        assert!(request("l1") < 1 << 53 && request("l1") != request("l2"));
        let spoken = |by: &str, source: &str| {
            said(
                &serde_json::from_value(
                    says("speak", json!({"by": by, "source": source, "request": 7})).2,
                )
                .unwrap(),
            )
        };
        assert_eq!(
            spoken("lamp", "reply"),
            Some(json!({"text": "Noon.", "finished": true, "request": 7}))
        );
        for (by, source) in [
            ("computer", "exact"),
            ("skill", "exact"),
            ("lamp", "cached"),
            ("lamp", "recording"),
            ("lamp", "exact"),
        ] {
            assert_eq!(spoken(by, source), None, "{by} {source}");
        }
    }
}
