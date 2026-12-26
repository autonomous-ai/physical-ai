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
//! typed one. An answer to a line these subscribers never heard of stays back.

use crate::feeds::VoiceFrom;
use pai_bus::{Bus, Kind, Message, Subscriber};
use pai_msgs::{
    HearingLine, LineBy, LineSource, MindDecision, OwnLine, ReadAgain, SaidLine, Speech,
};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    hash::{DefaultHasher, Hash, Hasher},
    io,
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
/// The line ids kept, of those heard and of those marked.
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

/// The subscribers one topic is told from.
pub struct Talk {
    topic: &'static str,
    /// The topic itself, as it is on the bus.
    bus: Subscriber,
    hearing: Subscriber,
    /// The mind's decisions: the other lines an answer is to.
    decided: Subscriber,
    /// The speaking part's lines, for `voice/said`.
    speaking: Option<Subscriber>,
    from: VoiceFrom,
    told: Ids,
    known: Ids,
    marked: Ids,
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

impl Talk {
    /// `topic`, one of [`TOPICS`].
    pub fn on(bus: &Bus, topic: &'static str, from: VoiceFrom) -> io::Result<Self> {
        let part = |line: &str, type_name, writers| match from {
            VoiceFrom::Service => bus.subscribe_from(line, crate::feeds::NAME, type_name, writers),
            VoiceFrom::Simulator => bus.subscribe_typed(line, crate::feeds::NAME, type_name),
        };
        Ok(Self {
            topic,
            bus: bus.subscribe(topic, crate::feeds::NAME)?,
            hearing: part(HearingLine::TOPIC, HearingLine::TYPE, HEARD_BY)?,
            decided: part(
                MindDecision::TOPIC,
                MindDecision::TYPE,
                MindDecision::WRITERS,
            )?,
            speaking: (topic == SAID)
                .then(|| part(SaidLine::TOPIC, SaidLine::TYPE, SPEAK))
                .transpose()?,
            from,
            told: Ids::default(),
            known: Ids::default(),
            marked: Ids::default(),
        })
    }

    /// The next messages of the topic, waited for a moment.
    pub fn next(&mut self) -> Vec<Message> {
        let own = drain(&mut self.bus, WAIT);
        let speaking = self.speaking.as_mut();
        let speaking = speaking.map(|speaking| drain(speaking, Duration::ZERO));
        // Read after what may answer it, so that a mark is known by then.
        let mut told = self.hear();
        told.extend(own.into_iter().filter(|message| self.passes(message)));
        for message in speaking.into_iter().flatten() {
            if self.of(&message, "speak")
                && self.passes(&message)
                && let Ok(line) = message.parse::<SaidLine>()
                && let Some(words) = said(&line)
            {
                told.extend(old(SAID, message, &words));
            }
        }
        told
    }

    /// Whether `message` is the part `name`'s. A simulator's parts are told
    /// apart by name alone.
    fn of(&self, message: &Message, name: &str) -> bool {
        self.from == VoiceFrom::Service || message.header.source == name
    }

    /// The lines and decisions there are now: what is known and marked, and,
    /// for `voice/heard`, what the hearing part's own lines add to it.
    fn hear(&mut self) -> Vec<Message> {
        let mut told = Vec::new();
        for message in drain(&mut self.hearing, Duration::ZERO) {
            let Ok(line) = message.parse::<HearingLine>() else {
                continue;
            };
            self.known.add(&line.line);
            if marked(&line) {
                self.marked.add(&line.line);
            }
            if self.topic == HEARD
                && message.header.source == "hear"
                && let Some(words) = heard(&line)
                && self.told.add(&line.line)
            {
                told.extend(old(HEARD, message, &words));
            }
        }
        for message in drain(&mut self.decided, Duration::ZERO) {
            let Ok(decision) = message.parse::<MindDecision>() else {
                continue;
            };
            // Lines answered together: one marked marks the answer to all.
            let lines = || std::iter::once(&decision.cause_id).chain(&decision.also);
            if lines().any(|line| self.marked.has(line)) {
                for line in lines() {
                    self.marked.add(line);
                }
            }
        }
        told
    }

    /// Whether a program may get `message`: all but an answer to a line that is
    /// marked or was never heard of, and the lamp's own line that goes beside
    /// an answer to a marked one.
    fn passes(&self, message: &Message) -> bool {
        if message.header.type_name.as_deref() != Some(SaidLine::TYPE) {
            return true;
        }
        message.parse::<SaidLine>().is_ok_and(|line| {
            line.own != Some(OwnLine::Care)
                && line
                    .answers
                    .is_none_or(|id| self.known.has(&id) && !self.marked.has(&id))
        })
    }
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
        let mut talk = Talk::on(&bus, topic, VoiceFrom::Simulator).unwrap();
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
    fn an_answer_to_a_line_never_heard_of_stays_back() {
        let answer = says("speak", json!({"answers": "l1"}));
        assert_eq!(run(SAID, "au", &[answer]), [] as [Value; 0]);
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
        let mut talk = Talk::on(&bus, SAID, VoiceFrom::Simulator).unwrap();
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
