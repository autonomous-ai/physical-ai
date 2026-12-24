//! The talk under way, as both halves have it: the line being answered, its words, and the answer
//! as far as it is written. The talking half writes it; the thinking half reads it, so a thought
//! begun meanwhile knows that somebody is talking with the lamp (the product owner, #12831,
//! 24 Dec: one mind with one attention).
//!
//! How long a talk lasts is never guessed: it is under way while its answer is written, and then
//! for as long as the voice says that it answers that line (`voice/now`, contract 0.120).
use std::sync::{Arc, Mutex};

/// A line of a person's, and the lamp's answer to it so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Talk {
    /// The line's id, as `mind/hear` and `voice/now` carry it.
    pub line: String,
    /// What the person said: empty for a sound with no words, and after a forget.
    pub words: String,
    /// The answer so far: empty before its first words, and after a forget.
    pub said: String,
    /// The line is of self-harm (`hearing/line`'s `care`).
    pub care: bool,
    pub began_us: u64,
    /// Whether words of it are still to come.
    written: bool,
    /// Memory forgot since it began: none of its words are kept any more.
    forgotten: bool,
}

/// The newest talk, shared by the two halves.
#[derive(Clone, Default)]
pub struct Talking(Arc<Mutex<Option<Talk>>>);

impl Talking {
    /// A line begins to be answered: the one before it is over. Its answer is being written for as
    /// long as what this gives is held.
    #[must_use]
    pub fn begins(&self, line: &str, words: &str, care: bool, began_us: u64) -> Writing {
        if let Ok(mut talk) = self.0.lock() {
            *talk = Some(Talk {
                line: line.to_owned(),
                words: words.trim().to_owned(),
                said: String::new(),
                care,
                began_us,
                written: false,
                forgotten: false,
            });
        }
        Writing(self.clone(), line.to_owned())
    }

    /// The talk on `line`, if no newer one took its place.
    fn on(&self, line: &str, change: impl FnOnce(&mut Talk)) {
        if let Ok(mut talk) = self.0.lock()
            && let Some(talk) = talk.as_mut().filter(|talk| talk.line == line)
        {
            change(talk);
        }
    }

    /// More of the answer to `line` went to the voice.
    pub fn says(&self, line: &str, text: &str) {
        self.on(line, |talk| {
            if !talk.forgotten {
                talk.said.push_str(text);
            }
        });
    }

    /// Memory forgot something at `forgot_us`: a talk from before it keeps none of its words, as
    /// any of them may hold it. The talk itself goes on.
    pub fn forget(&self, forgot_us: u64) {
        if let Ok(mut talk) = self.0.lock()
            && let Some(talk) = talk.as_mut().filter(|talk| talk.began_us <= forgot_us)
        {
            talk.words.clear();
            talk.said.clear();
            talk.forgotten = true;
        }
    }

    /// The talk under way: its answer is being written, or the voice, which now answers the line
    /// `answers`, is still saying it.
    pub fn under_way(&self, answers: Option<&str>) -> Option<Talk> {
        let talk = self.0.lock().ok()?;
        let on = |talk: &&Talk| !talk.written || answers == Some(talk.line.as_str());
        talk.as_ref().filter(on).cloned()
    }
}

/// The line the voice answers now, as it last said (`voice/now`); none once that has run out.
pub fn answers(bus: &pai_bus::Bus) -> Option<String> {
    let said = bus.latest(pai_msgs::VoiceNow::TOPIC).ok()??;
    let now = said.parse::<pai_msgs::VoiceNow>().ok()?;
    (!said.expired && now.check().is_ok())
        .then_some(now.answers)
        .flatten()
}

/// An answer being written. However that ends, none of its words are still to come then.
pub struct Writing(Talking, String);

impl Drop for Writing {
    fn drop(&mut self) {
        self.0.on(&self.1, |talk| talk.written = true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_talk_lasts_until_the_voice_has_said_it() {
        let talking = Talking::default();
        assert_eq!(talking.under_way(Some("l-1")), None);
        let writing = talking.begins("l-1", " tell me a story ", false, 5);
        // Before the voice says that it answers, and while it does.
        for answers in [None, Some("l-1")] {
            assert_eq!(talking.under_way(answers).unwrap().words, "tell me a story");
        }
        talking.says("l-1", "Once a fox ");
        talking.says("l-1", "found a lamp.");
        drop(writing);
        let talk = talking.under_way(Some("l-1")).unwrap();
        assert_eq!(talk.said, "Once a fox found a lamp.");
        assert_eq!(talking.under_way(None), None);
        assert_eq!(talking.under_way(Some("l-2")), None);
    }

    /// An older answer still ending changes nothing of the newer one.
    #[test]
    fn a_newer_line_takes_its_place() {
        let talking = Talking::default();
        let older = talking.begins("l-1", "tell me a story", false, 5);
        let _newer = talking.begins("l-2", "no, wait", true, 6);
        talking.says("l-1", "Once");
        drop(older);
        let talk = talking.under_way(None).unwrap();
        assert_eq!((talk.line.as_str(), talk.said.as_str()), ("l-2", ""));
        assert!(talk.care);
    }

    #[test]
    fn a_forget_takes_its_words_and_leaves_the_talk() {
        let talking = Talking::default();
        let _writing = talking.begins("l-1", "Linh is ill", false, 5);
        talking.says("l-1", "Poor Linh, ");
        talking.forget(4);
        assert_eq!(talking.under_way(None).unwrap().said, "Poor Linh, ");
        talking.forget(5);
        talking.says("l-1", "I hope Linh sleeps.");
        let talk = talking.under_way(None).unwrap();
        assert_eq!((talk.words.as_str(), talk.said.as_str()), ("", ""));
    }

    /// The voice's own word, off a real bus: the line while it answers, none once it has, and none
    /// from a voice that says nothing more.
    #[test]
    fn the_voice_says_whom_it_answers() {
        let root = std::env::temp_dir().join(format!("pai-talk-{}", std::process::id()));
        let now_us = Arc::new(std::sync::atomic::AtomicU64::new(1_000_000));
        let (wall, monotonic) = (now_us.clone(), now_us.clone());
        let order = std::sync::atomic::Ordering::SeqCst;
        let bus = pai_bus::Bus::new(&root).unwrap().clocks(
            move || wall.load(order) / 1_000,
            move || monotonic.load(order),
        );
        assert_eq!(answers(&bus), None);
        let mut out = bus
            .publisher_declared(
                pai_msgs::VoiceNow::TOPIC,
                &pai_msgs::VoiceNow::declaration(),
                "voice",
            )
            .unwrap();
        let mut says = |line: Option<&str>| {
            let at_us = now_us.load(order);
            let said = pai_msgs::VoiceNow {
                answers: line.map(str::to_owned),
                at_us,
            };
            out.publish_json(at_us, &said).unwrap();
        };
        says(Some("l-1"));
        assert_eq!(answers(&bus).as_deref(), Some("l-1"));
        says(None);
        assert_eq!(answers(&bus), None);
        says(Some("l-2"));
        now_us.fetch_add(3_100_000, order);
        assert_eq!(answers(&bus), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
