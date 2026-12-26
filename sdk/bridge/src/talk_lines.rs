//! `voice/heard` and `voice/said` as released programs read them: the old
//! voice's own while it says them, and, once it is gone, made from the lines of
//! the parts that hear and speak. Those two parts' lines alone are taken (the
//! old voice writes `hearing/line` and `voice/line` too, beside its own
//! words), so nothing is told twice.
//!
//! Only what was in the old topics is made: the words, that they are whole, and
//! for what was said the request it answers. Never who spoke, or anything else
//! a line carries.

use crate::feeds::VoiceFrom;
use pai_bus::{Bus, Kind, Message, Subscriber};
use pai_msgs::{HearingLine, LineBy, LineSource, SaidLine, Speech};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// The two old topics.
pub const TOPICS: [&str; 2] = Speech::TOPICS;

/// The writers of the new lines, as their product units run them.
const HEAR: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-hear.service", "pai")];
const SPEAK: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-speak.service", "pai")];
/// Each of the two readers' wait in turn.
const WAIT: Duration = Duration::from_millis(20);

/// What `hearing/line` adds to `voice/heard`: a finished line's words.
fn heard(line: &Value) -> Option<Value> {
    let line: HearingLine = serde_json::from_value(line.clone()).ok()?;
    let words = line.words.filter(|_| line.r#final && !line.words_unknown)?;
    (!words.is_empty()).then(|| json!({"text": words, "finished": true}))
}

/// What `voice/line` adds to `voice/said`: the lamp's answer, never a
/// computer's or a skill's line or one of the lamp's fixed ones.
fn said(line: &Value) -> Option<Value> {
    let line: SaidLine = serde_json::from_value(line.clone()).ok()?;
    if line.by != LineBy::Lamp || line.source != LineSource::Reply || line.text.is_empty() {
        return None;
    }
    let mut said = json!({"text": line.text, "finished": true});
    if let Some(request) = line.request {
        said["request"] = request.into();
    }
    Some(said)
}

/// A new part's line as the old `topic` has it, if that had it.
fn old(topic: &str, mut message: Message) -> Option<Message> {
    let line = message.json().ok()?;
    let words = if topic == TOPICS[0] {
        heard(&line)?
    } else {
        said(&line)?
    };
    message.header.topic = topic.to_owned();
    message.header.kind = Kind::Event;
    message.header.type_name = Some(Speech::TYPE.to_owned());
    message.payload = serde_json::to_vec(&words).ok()?;
    Some(message)
}

/// The two subscribers one old topic is told from.
pub struct Talk {
    topic: &'static str,
    voice: Subscriber,
    new: Subscriber,
    from: VoiceFrom,
}

impl Talk {
    /// `topic`, one of [`TOPICS`].
    pub fn on(bus: &Bus, topic: &'static str, from: VoiceFrom) -> io::Result<Self> {
        let (line, type_name, writers) = if topic == TOPICS[0] {
            (HearingLine::TOPIC, HearingLine::TYPE, HEAR)
        } else {
            (SaidLine::TOPIC, SaidLine::TYPE, SPEAK)
        };
        let new = match from {
            VoiceFrom::Service => {
                bus.subscribe_from(line, crate::feeds::NAME, type_name, writers)?
            }
            VoiceFrom::Simulator => bus.subscribe_typed(line, crate::feeds::NAME, type_name)?,
        };
        Ok(Self {
            topic,
            voice: bus.subscribe(topic, crate::feeds::NAME)?,
            new,
            from,
        })
    }

    /// The next messages of the old topic, waited for a moment.
    pub fn next(&mut self) -> impl Iterator<Item = Message> + use<> {
        let take = |subscriber: &mut Subscriber| match subscriber.recv(WAIT) {
            Ok(message) => message,
            Err(_) => {
                std::thread::sleep(WAIT);
                None
            }
        };
        let voice = take(&mut self.voice);
        // A simulator's parts are told apart by name alone: hear and speak.
        let part = if self.topic == TOPICS[0] {
            "hear"
        } else {
            "speak"
        };
        let new = take(&mut self.new)
            .filter(|message| self.from == VoiceFrom::Service || message.header.source == part)
            .and_then(|message| old(self.topic, message));
        voice.into_iter().chain(new)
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

    #[test]
    fn a_finished_line_s_words_and_nothing_else_are_heard() {
        assert_eq!(
            heard(&line(json!({}))),
            Some(json!({"text": "what is the time", "finished": true}))
        );
        assert_eq!(heard(&line(json!({"final": false}))), None);
        let mut silent = line(json!({}));
        silent.as_object_mut().unwrap().remove("words");
        assert_eq!(heard(&silent), None);
    }

    #[test]
    fn a_line_is_heard_once_whoever_of_the_two_says_it() {
        // Short: a bus socket's path has a length limit.
        let root = std::env::temp_dir().join(format!("bt{}", std::process::id()));
        let bus = Bus::new(&root).unwrap();
        let mut talk = Talk::on(&bus, TOPICS[0], VoiceFrom::Simulator).unwrap();
        let mut as_part = |topic: &str, name: &str, said: Value| {
            let declaration = if topic == TOPICS[0] {
                Speech::declaration()
            } else {
                HearingLine::declaration()
            };
            let mut publisher = bus.publisher_declared(topic, &declaration, name).unwrap();
            publisher
                .publish_json(pai_bus::monotonic_us(), &said)
                .unwrap();
            let mut heard = Vec::new();
            for _ in 0..5 {
                heard.extend(talk.next().map(|message| {
                    assert_eq!(message.header.topic, TOPICS[0]);
                    message.json().unwrap()
                }));
            }
            heard
        };
        let old = json!({"text": "what is the time", "finished": true, "request": 4});
        // The old voice: its own words, and its line beside them is left alone.
        assert_eq!(as_part(TOPICS[0], "voice", old.clone()), [old]);
        assert_eq!(
            as_part(HearingLine::TOPIC, "voice", line(json!({}))),
            [] as [Value; 0]
        );
        assert_eq!(
            as_part(HearingLine::TOPIC, "hear", line(json!({}))),
            [json!({"text": "what is the time", "finished": true})]
        );
        drop(talk);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn only_the_lamp_s_answers_are_said() {
        let spoken = |by: &str, source: &str| {
            said(&json!({"text": "Noon.", "by": by, "source": source, "request": 7}))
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
