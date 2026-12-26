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
//! is said to it is told on neither `voice/said` nor `voice/line`.

use crate::feeds::VoiceFrom;
use pai_bus::{Bus, Kind, Message, Subscriber};
use pai_msgs::{HearingLine, LineBy, LineSource, OwnLine, ReadAgain, SaidLine, Speech};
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

/// The writers of the new lines, as their product units run them.
const HEAR: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];
const SPEAK: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-speak.service", "pai")];
/// The line ids kept, of those heard and of those marked.
const KEPT: usize = 256;
/// Each subscriber's wait in turn.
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
    /// The speaking part's lines, for `voice/said`.
    speaking: Option<Subscriber>,
    from: VoiceFrom,
    heard: Ids,
    marked: Ids,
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
            hearing: part(HearingLine::TOPIC, HearingLine::TYPE, HEAR)?,
            speaking: (topic == SAID)
                .then(|| part(SaidLine::TOPIC, SaidLine::TYPE, SPEAK))
                .transpose()?,
            from,
            heard: Ids::default(),
            marked: Ids::default(),
        })
    }

    /// The next messages of the topic, waited for a moment.
    pub fn next(&mut self) -> Vec<Message> {
        let take = |subscriber: &mut Subscriber, wait| match subscriber.recv(wait) {
            Ok(message) => message,
            Err(_) => {
                std::thread::sleep(WAIT);
                None
            }
        };
        // A simulator's parts are told apart by name alone: hear and speak.
        let from = self.from;
        let of = |message: &Message, part: &str| {
            from == VoiceFrom::Service || message.header.source == part
        };
        let mut told = Vec::new();
        // What is heard first, so that a mark is known before what answers it.
        let mut wait = WAIT;
        while let Some(message) = take(&mut self.hearing, wait) {
            wait = Duration::ZERO;
            let Ok(line) = message.parse::<HearingLine>() else {
                continue;
            };
            if !of(&message, "hear") {
                continue;
            }
            if marked(&line) {
                self.marked.add(&line.line);
            }
            if self.topic == HEARD
                && let Some(words) = heard(&line)
                && self.heard.add(&line.line)
            {
                told.extend(old(HEARD, message, &words));
            }
        }
        if let Some(message) = take(&mut self.bus, WAIT)
            && self.passes(&message)
        {
            told.push(message);
        }
        if let Some(speaking) = &mut self.speaking
            && let Some(message) = take(speaking, WAIT)
            && of(&message, "speak")
            && self.passes(&message)
            && let Ok(line) = message.parse::<SaidLine>()
            && let Some(words) = said(&line)
        {
            told.extend(old(SAID, message, &words));
        }
        told
    }

    /// Whether a program may get `message`: all but a line said to a marked one,
    /// and the lamp's own line that goes beside such an answer.
    fn passes(&self, message: &Message) -> bool {
        if self.topic != SaidLine::TOPIC
            && message.header.type_name.as_deref() != Some(SaidLine::TYPE)
        {
            return true;
        }
        message.parse::<SaidLine>().is_ok_and(|line| {
            line.own != Some(OwnLine::Care) && !line.answers.is_some_and(|id| self.marked.has(&id))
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
