//! Whose words are whose, where lines of more than one person may wait for one answer: what the model is
//! told of each beside the newest, and for whom a call of that answer keeps or forgets something.

use crate::held::StillOpen;
use crate::model::Call;
use crate::{EarlierLine, Line, Sayer, acts, remembered, tasks, work};
use serde_json::{Value, json};

/// Whether a line that waits and the newest one are one person's, and by what that is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Same {
    Seen(bool),
    /// By the number the ears gave each voice (contract 0.215).
    Heard(bool),
    /// A line with little speech has no such number, and neither has one like nobody's heard yet, or one said over the lamp's
    /// own voice.
    Unknown,
}

impl Same {
    pub(crate) fn of(earlier: &EarlierLine, line: &Line, world: Option<&Value>) -> Self {
        let now = Sayer::seen(line.face.as_deref(), world);
        if let Some(same) = Sayer::seen(earlier.face.as_deref(), world).is(&now, world) {
            return Self::Seen(same);
        }
        let earlier = known_voice(&earlier.line, earlier.told_apart_by(), world);
        match (
            earlier,
            known_voice(&line.line, line.told_apart_by(), world),
        ) {
            (Some(one), Some(two)) => Self::Heard(one == two),
            _ => Self::Unknown,
        }
    }

    /// The same of a line whose answer nobody heard.
    pub(crate) fn of_open(open: &StillOpen) -> Self {
        open.theirs.map_or(Self::Unknown, Self::Seen)
    }

    pub(crate) fn told(self) -> &'static str {
        match self {
            Self::Seen(true) => "the same person",
            Self::Seen(false) => "another person, not the one speaking to you now",
            Self::Heard(true) => "the same voice",
            Self::Heard(false) => "another voice than the one speaking to you now",
            Self::Unknown => "someone",
        }
    }
}

/// Whose voice said `line`, as it is known by now: that may be told better than with the line (`told`), once more of theirs
/// was heard (contract 0.512). Not where the number is known to be a guess: "No, five." was told as another voice's then.
fn known_voice(line: &str, told: Option<u64>, world: Option<&Value>) -> Option<u64> {
    let entries = world.and_then(|world| world["happened"]["entries"].as_array());
    let heard = entries.into_iter().flatten().rev();
    let mut its = heard.filter(|entry| entry["ref"] == line && entry["heard"].is_object());
    match its.next().map(|entry| &entry["heard"]["sound"]) {
        Some(sound) if sound.is_object() => {
            let sure = sound["sure"].as_u64();
            let sure = sure.and_then(|sure| u8::try_from(sure).ok());
            let voice = sound["voice"].as_u64();
            voice.filter(|_| !pai_msgs::HeardSound::a_guess(sure))
        }
        _ => told,
    }
}

/// What stands before the newest line in the talk, with others that wait before it: where nobody can tell
/// whether it was the same voice, it is someone's, as theirs are. With nothing said of that, "Eight." was
/// taken for a change of the timer another had just asked for; told in words that nobody can tell, the
/// model did half of what the same person had taken back (core-loop-m2's counts, 26 Dec).
pub(crate) fn now(all: &[Same]) -> &'static str {
    match all.contains(&Same::Unknown) {
        true => "(now, someone:) ",
        false => "(now:) ",
    }
}

/// The argument in which a call says which of the lines asks for it: one of them, letter for letter, as the
/// function lists them. A number was 1 whichever line it was. With the lines told there it wrote the very line
/// in 76 of 76; held to them by the function's `enum`, it named another person's in 5 of 64 plays, as its own first
/// word wasn't one of theirs (core-loop-m2's counts, 26 and 27 Dec).
pub(crate) const ASKED_IN: &str = "asked_in";

/// Whether what `name` does is done for one person: whoever asked for it.
fn for_one(name: &str) -> bool {
    acts::keeps(name)
        || [
            acts::FORGET,
            acts::FORGET_ME,
            remembered::RECALL,
            work::READ,
            tasks::REMOVE_SKILL,
        ]
        .contains(&name)
}

/// What identifies the speaker and their line, even before memory knows a name.
#[derive(Clone, Debug)]
pub(crate) struct Spoken {
    pub by: Sayer,
    pub line: String,
    pub ended_us: Option<u64>,
    words: String,
}

impl Spoken {
    fn same_speaker(&self, other: &Self) -> bool {
        self.line == other.line
            || (self.by == other.by && (self.by.person.is_some() || self.by.face.is_some()))
    }
}

/// The lines one answer is to, oldest first, when they might belong to different people.
#[derive(Clone, Debug, Default)]
pub(crate) struct Several {
    lines: Vec<Spoken>,
    /// No identity and no evidence of a second speaker. A short continuation
    /// can lack both a face and a voice number.
    uncertain: bool,
    /// The newest forget as they were read.
    forgot_us: u64,
}

impl Several {
    pub(crate) fn of(
        line: &Line,
        open: &[StillOpen],
        world: Option<&Value>,
        forgot_us: u64,
    ) -> Self {
        // One that waits beside the newest is among the earlier.
        let open = || {
            open.iter()
                .filter(|one| !one.waits || !one.words.is_empty())
        };
        let same: Vec<Same> = (open().map(Same::of_open))
            .chain((line.earlier.iter()).map(|earlier| Same::of(earlier, line, world)))
            .collect();
        let one = (same.iter()).all(|same| matches!(same, Same::Seen(true) | Same::Heard(true)));
        let said = line.said().pieces.into_iter().map(|piece| {
            let by = Sayer::seen(piece.face.as_deref(), world);
            Spoken {
                by,
                line: piece.line,
                ended_us: piece.ended_us,
                words: on_one_line(&piece.words),
            }
        });
        let open = open().map(|one| Spoken {
            by: one.by.clone(),
            line: one.line.clone(),
            ended_us: one.ended_us,
            words: on_one_line(&one.words),
        });
        let lines: Vec<_> = open.chain(said).collect();
        if one || line.is_note() {
            return Self::default();
        }
        let uncertain = lines.iter().all(|one| one.by.person.is_none())
            && !same
                .iter()
                .any(|by| matches!(by, Same::Seen(false) | Same::Heard(false)));
        if uncertain {
            return Self {
                lines,
                uncertain,
                forgot_us,
            };
        }
        // Two people may say the same words: each is then told with who said it, as before the line in the talk.
        let who = (same.iter().map(|same| same.told())).chain(["the one speaking to you now"]);
        let told = lines.iter().zip(who).map(|(one, who)| {
            let mut told = one.clone();
            if lines
                .iter()
                .any(|other| other.words == one.words && !other.same_speaker(one))
            {
                told.words = format!("{} ({who})", one.words);
            }
            told
        });
        let lines = told.collect();
        Self {
            lines,
            uncertain,
            forgot_us,
        }
    }

    /// A private read cannot serve a reply to several different people.
    pub(crate) fn mixed(&self) -> bool {
        self.lines.iter().any(|one| one.by.person.is_some())
    }

    pub(crate) fn joined(&self) -> bool {
        !self.lines.is_empty()
    }

    /// Whether every line that waits is `person`'s. One line alone is whoever's asked.
    pub(crate) fn all_by(&self, person: &str) -> bool {
        (self.lines.iter()).all(|one| one.by.person.as_deref() == Some(person))
    }

    fn needs_line(&self, name: &str) -> bool {
        // A job also belongs to an unnamed face, found later by its line.
        self.joined()
            && (matches!(
                name,
                tasks::START_TASK | tasks::START_SKILL | tasks::STOP_TASK
            ) || (for_one(name) && self.mixed()))
    }

    /// Has each of `tools` that does something for one person say which line asks for it.
    pub(crate) fn declared(&self, tools: &mut [Value]) {
        if self.lines.is_empty() {
            return;
        }
        let mut lines: Vec<&str> = Vec::new();
        for one in &self.lines {
            let line = &one.words;
            if !line.is_empty() && !lines.contains(&line.as_str()) {
                lines.push(line);
            }
        }
        for tool in tools {
            let function = &mut tool["function"];
            let Some(name) = function["name"]
                .as_str()
                .filter(|name| self.needs_line(name))
            else {
                continue;
            };
            let stop = name == tasks::STOP_TASK;
            let parameters = &mut function["parameters"];
            parameters["properties"][ASKED_IN] = json!({"type": "string", "description":
                "The line that asks for this, word for word as it was said to you. The lines that wait \
                 aren't all one person's, and this is done for whoever said it. One of these: "
                .to_owned() + &json!(lines).to_string()});
            // An optional reference can identify the line without requiring
            // a second speaker where the senses found none.
            if self.uncertain || stop {
                parameters["properties"][ASKED_IN]["description"] = json!(format!(
                    "If known, the exact line asking for this, from {}.",
                    json!(lines)
                ));
                continue;
            }
            match parameters["required"].as_array_mut() {
                Some(required) => required.insert(0, ASKED_IN.into()),
                None => parameters["required"] = json!([ASKED_IN]),
            }
        }
    }

    /// Whether `call` is for whoever said the newest line, whose list of wishes the model was told.
    pub(crate) fn is_the_newest(&self, call: &Call) -> bool {
        match self.asked(call) {
            Ok(Some(_)) if self.uncertain => true,
            Ok(Some((one, _))) => self
                .lines
                .last()
                .is_some_and(|newest| newest.same_speaker(one)),
            _ => true,
        }
    }

    /// Who said the line `call` is for, and the newest forget as that was known; none where there is
    /// nothing to tell apart. What the model is told, when the call doesn't say which line.
    pub(crate) fn asked(&self, call: &Call) -> Result<Option<(&Spoken, u64)>, Value> {
        if !self.needs_line(&call.name) {
            return Ok(None);
        }
        let named = call.args[ASKED_IN].as_str().unwrap_or_default().trim();
        let mut found = (self.lines.iter()).filter(|one| !named.is_empty() && one.words == named);
        // A repeat from the same face is still theirs. Two unknown voices
        // with no face cannot identify an asker by repeating the same words.
        match found.next() {
            Some(one) if found.all(|other| other.same_speaker(one)) => {
                Ok(Some((one, self.forgot_us)))
            }
            _ if self.uncertain || call.name == tasks::STOP_TASK => Ok(None),
            _ => Err(json!({"ok": false, "why": "whose", "next":
                "Not done: the lines that wait aren't all one person's. Call it again and give, as \
                 asked_in, the line that asks for it, word for word."})),
        }
    }
}

/// A line's words as the talk is told them.
fn on_one_line(words: &str) -> String {
    words.replace(['\n', '\r'], " ").trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::line;

    const ANA: &str = "p-00000000000000a1";

    fn two(
        first: (&str, Option<&str>, Option<u64>),
        then: (&str, Option<&str>, Option<u64>),
    ) -> Line {
        let mut newer = line("l-2", then.0);
        (newer.face, newer.voice) = (then.1.map(str::to_owned), then.2);
        newer.earlier = vec![EarlierLine {
            line: "l-1".into(),
            words: first.0.into(),
            who: None,
            face: first.1.map(str::to_owned),
            called: pai_msgs::Called {
                open: true,
                why: Some(pai_msgs::CalledWhy::Name),
            },
            ended_us: None,
            start_us: 1,
            early: false,
            voice: first.2,
            sure: None,
        }];
        newer
    }

    fn world() -> Value {
        json!({"people": [
            {"track": "f1", "ids": ["f1"], "person": ANA, "face": {"n": 1, "ids": ["f1"]}},
            {"track": "f2", "ids": ["f2"], "face": {"n": 2, "ids": ["f2"]}}]})
    }

    /// The eyes first, then the ears; and where neither can tell, that nobody can.
    #[test]
    fn two_lines_are_one_persons_by_the_eyes_then_by_the_ears() {
        let world = world();
        for (first, then, is) in [
            (
                (Some("f1"), Some(5)),
                (Some("f1"), Some(9)),
                Same::Seen(true),
            ),
            (
                (Some("f1"), Some(5)),
                (Some("f2"), Some(5)),
                Same::Seen(false),
            ),
            ((Some("f1"), Some(5)), (None, Some(5)), Same::Heard(true)),
            ((None, Some(5)), (None, Some(9)), Same::Heard(false)),
            ((None, Some(5)), (None, None), Same::Unknown),
            ((None, None), (None, None), Same::Unknown),
        ] {
            let line = two(("Dim it.", first.0, first.1), ("Eight.", then.0, then.1));
            let found = Same::of(&line.earlier[0], &line, Some(&world));
            assert_eq!(found, is, "{first:?} {then:?}");
            assert_eq!(now(&[found]) == "(now:) ", is != Same::Unknown);
        }
    }

    /// The number of a short word is a guess, and is another's now and then: it says neither that they are one nor that they are
    /// two. Of a number that nobody can say it of, it counts as before.
    #[test]
    fn a_guess_tells_nobody_apart() {
        for (sure, one, two) in [
            (Some(98), Same::Unknown, Same::Unknown),
            (Some(99), Same::Heard(true), Same::Heard(false)),
            (None, Same::Heard(true), Same::Heard(false)),
        ] {
            for (voice, is) in [(5, one), (9, two)] {
                let mut line = two_unseen(voice);
                line.sure = sure;
                assert_eq!(
                    Same::of(&line.earlier[0], &line, None),
                    is,
                    "{sure:?} {voice}"
                );
                // The world has it with the line, as told since.
                let entry = json!({"kind": "heard", "ref": "l-2", "heard": {"sound": {"voice": voice, "sure": sure}}});
                let world = json!({"people": [], "happened": {"entries": [entry]}});
                line.sure = None;
                assert_eq!(
                    Same::of(&line.earlier[0], &line, Some(&world)),
                    is,
                    "{sure:?} {voice}"
                );
                line.sure = sure;
                let whole = line.said().theirs().words();
                assert_eq!(
                    whole == "For the children.\nMake a handout.",
                    is != Same::Heard(false),
                    "{whole}"
                );
            }
        }
    }

    /// Two lines of nobody in view, the first by the voice 5.
    fn two_unseen(voice: u64) -> Line {
        two(
            ("For the children.", None, Some(5)),
            ("Make a handout.", None, Some(voice)),
        )
    }

    /// A call says which line asks for it, and is for whoever said that one. One that doesn't, or that says
    /// something nobody said, isn't done.
    #[test]
    fn a_call_is_for_whoever_said_the_line_it_names() {
        let world = world();
        let (first, then) = ("Remember that I hate olives.", "And I love them!");
        let line = two((first, Some("f1"), None), (then, Some("f2"), None));
        let several = Several::of(&line, &[], Some(&world), 7);
        let call = |name: &str, words: &str| Call {
            id: "c-1".into(),
            name: name.into(),
            args: json!({"text": "x", ASKED_IN: words}),
        };
        let by = |words: &str| {
            let call = call("remember", words);
            let asked = several
                .asked(&call)
                .map(|by| by.map(|(one, _)| one.by.face_n));
            asked.ok().flatten()
        };
        assert_eq!(by(first), Some(Some(1)));
        assert_eq!(by(then), Some(Some(2)));
        for nobodys in ["", "I", "remember that I hate olives"] {
            assert_eq!(by(nobodys), None, "{nobodys}");
        }
        // What isn't done for one person asks nothing more.
        assert!(matches!(several.asked(&call("light", "")), Ok(None)));
        let mut tools = vec![
            json!({"function": {"name": "remember", "parameters":
                {"properties": {"text": {}}, "required": ["text"]}}}),
            json!({"function": {"name": "light", "parameters": {"properties": {}}}}),
        ];
        several.declared(&mut tools);
        let required = &tools[0]["function"]["parameters"]["required"];
        assert_eq!(required, &json!([ASKED_IN, "text"]));
        let asked_in = &tools[0]["function"]["parameters"]["properties"][ASKED_IN];
        let told = asked_in["description"].as_str().unwrap();
        assert!(told.ends_with(&json!([first, then]).to_string()), "{told}");
        assert!(tools[1]["function"]["parameters"]["required"].is_null());
    }

    /// Two people ask for the same in the same words: each line is told with who said it, and each has its own.
    #[test]
    fn the_same_words_of_two_people_are_told_apart() {
        let world = world();
        let words = "Remember that I hate olives.";
        let line = two((words, Some("f1"), None), (words, Some("f2"), None));
        let several = Several::of(&line, &[], Some(&world), 7);
        let by = |named: &str| {
            let call = Call {
                id: "c-1".into(),
                name: "remember".into(),
                args: json!({"text": "x", ASKED_IN: named}),
            };
            let asked = several
                .asked(&call)
                .map(|by| by.map(|(one, _)| one.by.face_n));
            asked.ok().flatten()
        };
        let mut tools = vec![json!({"function": {"name": "remember", "parameters": {}}})];
        several.declared(&mut tools);
        let asked_in = &tools[0]["function"]["parameters"]["properties"][ASKED_IN];
        let told = asked_in["description"].as_str().unwrap();
        let hers = format!("{words} (another person, not the one speaking to you now)");
        let theirs = format!("{words} (the one speaking to you now)");
        assert!(told.ends_with(&json!([hers, theirs]).to_string()), "{told}");
        assert_eq!((by(&hers), by(&theirs)), (Some(Some(1)), Some(Some(2))));
        // Which of the two isn't said.
        assert_eq!(by(words), None);
    }

    #[test]
    fn a_stop_is_optional_to_attribute_even_when_two_speakers_are_unknown() {
        let line = two(("Find a book.", None, Some(2)), ("Stop.", None, Some(5)));
        let several = Several::of(&line, &[], None, 0);
        let mut tools = vec![
            json!({"function":{"name":tasks::STOP_TASK,"parameters":{"properties":{}}}}),
            json!({"function":{"name":tasks::START_TASK,"parameters":{"properties":{}}}}),
        ];
        several.declared(&mut tools);
        let stop = &tools[0]["function"]["parameters"];
        assert!(stop["properties"][ASKED_IN].is_object());
        assert!(stop["required"].is_null());
        assert_eq!(
            tools[1]["function"]["parameters"]["required"],
            json!([ASKED_IN])
        );
        let job = Call {
            id: "c-1".into(),
            name: tasks::START_TASK.into(),
            args: json!({ASKED_IN:"Find a book."}),
        };
        assert_eq!(several.asked(&job).unwrap().unwrap().0.line, "l-1");
        assert!(!several.is_the_newest(&job));
    }

    /// Memory needs no extra argument for one speaker or when nobody is known.
    #[test]
    fn one_persons_lines_are_told_apart_by_nobody() {
        let world = world();
        let of = |line: &Line| Several::of(line, &[], Some(&world), 0).needs_line("remember");
        let (one, two_) = ("Dim it.", "No, leave it.");
        assert!(!of(&line("l-1", one)));
        assert!(!of(&two((one, Some("f1"), None), (two_, Some("f1"), None))));
        assert!(!of(&two((one, Some("f1"), Some(5)), (two_, None, Some(5)))));
        assert!(!of(&two((one, None, None), (two_, Some("f2"), None))));
        assert!(of(&two((one, Some("f1"), None), (two_, None, None))));
    }

    /// What Ana asked, with nobody hearing the answer, is still hers in the answer to who speaks next.
    #[test]
    fn a_wish_whose_answer_nobody_heard_stays_its_own_persons() {
        let world = world();
        let mut now = line("l-2", "What's the time?");
        now.face = Some("f2".into());
        let open = |theirs| StillOpen {
            line: "l-1".into(),
            words: "Remember that I hate olives.".into(),
            waits: false,
            by: Sayer::seen(Some("f1"), Some(&world)),
            theirs,
            ended_us: Some(13),
            at_us: 17,
            asked_for: String::new(),
            care: false,
        };
        let several = Several::of(&now, &[open(Some(false))], Some(&world), 0);
        let call = Call {
            id: "c-1".into(),
            name: "remember".into(),
            args: json!({ASKED_IN: "Remember that I hate olives."}),
        };
        let (one, _) = several.asked(&call).unwrap().unwrap();
        assert_eq!(one.by.person.as_deref(), Some(ANA));
        assert_eq!(one.line, "l-1");
        assert_eq!(one.ended_us, Some(13));
        assert!(
            Several::of(&now, &[open(Some(true))], Some(&world), 0)
                .lines
                .is_empty()
        );
    }
}
