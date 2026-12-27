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
    /// A line under a second and a half has no such number, and neither has one said over the lamp's own
    /// voice.
    Unknown,
}

impl Same {
    pub(crate) fn of(earlier: &EarlierLine, line: &Line, world: Option<&Value>) -> Self {
        let now = Sayer::seen(line.face.as_deref(), world);
        if let Some(same) = Sayer::seen(earlier.face.as_deref(), world).is(&now, world) {
            return Self::Seen(same);
        }
        match (earlier.voice, line.voice) {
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
            tasks::START_TASK,
            tasks::START_SKILL,
            tasks::STOP_TASK,
            tasks::REMOVE_SKILL,
        ]
        .contains(&name)
}

/// The lines one answer is to, the oldest first, each with who said it. None of them where all are one
/// person's, or nobody who said one is known: there is nothing to tell apart then.
#[derive(Clone, Debug, Default)]
pub(crate) struct Several {
    lines: Vec<(Sayer, String)>,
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
            (by, on_one_line(&piece.words))
        });
        let open = open().map(|one| (one.by.clone(), on_one_line(&one.words)));
        let lines: Vec<(Sayer, String)> = open.chain(said).collect();
        if one || line.is_note() || lines.iter().all(|(by, _)| by.person.is_none()) {
            return Self::default();
        }
        // Two people may say the same words: each is then told with who said it, as before the line in the talk.
        let who = (same.iter().map(|same| same.told())).chain(["the one speaking to you now"]);
        let told = lines.iter().zip(who).map(|((by, words), who)| {
            let anothers = |(other, said): &(Sayer, String)| said == words && other != by;
            let told = match lines.iter().any(anothers) {
                true => format!("{words} ({who})"),
                false => words.clone(),
            };
            (by.clone(), told)
        });
        let lines = told.collect();
        Self { lines, forgot_us }
    }

    /// A private read cannot serve a reply to several different people.
    pub(crate) fn mixed(&self) -> bool {
        !self.lines.is_empty()
    }

    /// Has each of `tools` that does something for one person say which line asks for it.
    pub(crate) fn declared(&self, tools: &mut [Value]) {
        if self.lines.is_empty() {
            return;
        }
        let mut lines: Vec<&str> = Vec::new();
        for (_, line) in &self.lines {
            if !line.is_empty() && !lines.contains(&line.as_str()) {
                lines.push(line);
            }
        }
        for tool in tools {
            let function = &mut tool["function"];
            if !function["name"].as_str().is_some_and(for_one) {
                continue;
            }
            let parameters = &mut function["parameters"];
            parameters["properties"][ASKED_IN] = json!({"type": "string", "description":
                "The line that asks for this, word for word as it was said to you. The lines that wait \
                 aren't all one person's, and this is done for whoever said it. One of these: "
                .to_owned() + &json!(lines).to_string()});
            match parameters["required"].as_array_mut() {
                Some(required) => required.insert(0, ASKED_IN.into()),
                None => parameters["required"] = json!([ASKED_IN]),
            }
        }
    }

    /// Whether `call` is for whoever said the newest line, whose list of wishes the model was told.
    pub(crate) fn is_the_newest(&self, call: &Call) -> bool {
        match self.asked(call) {
            Ok(Some((by, _))) => self.lines.last().is_some_and(|(newest, _)| newest == by),
            _ => true,
        }
    }

    /// Who said the line `call` is for, and the newest forget as that was known; none where there is
    /// nothing to tell apart. What the model is told, when the call doesn't say which line.
    pub(crate) fn asked(&self, call: &Call) -> Result<Option<(&Sayer, u64)>, Value> {
        if self.lines.is_empty() || !for_one(&call.name) {
            return Ok(None);
        }
        let named = call.args[ASKED_IN].as_str().unwrap_or_default().trim();
        let mut found = (self.lines.iter())
            .filter(|(_, line)| !named.is_empty() && line == named)
            .map(|(by, _)| by);
        // The same words said twice are one person's all the same.
        match found.next() {
            Some(by) if found.all(|other| other == by) => Ok(Some((by, self.forgot_us))),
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
            start_us: 1,
            early: false,
            voice: first.2,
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
            let asked = several.asked(&call).map(|by| by.map(|(by, _)| by.face_n));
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
            let asked = several.asked(&call).map(|by| by.map(|(by, _)| by.face_n));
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

    /// One person's lines, a line alone, and lines of nobody who is known are asked nothing more of.
    #[test]
    fn one_persons_lines_are_told_apart_by_nobody() {
        let world = world();
        let of = |line: &Line| Several::of(line, &[], Some(&world), 0).lines.len();
        let (one, two_) = ("Dim it.", "No, leave it.");
        assert_eq!(of(&line("l-1", one)), 0);
        assert_eq!(
            of(&two((one, Some("f1"), None), (two_, Some("f1"), None))),
            0
        );
        assert_eq!(
            of(&two((one, Some("f1"), Some(5)), (two_, None, Some(5)))),
            0
        );
        assert_eq!(of(&two((one, None, None), (two_, Some("f2"), None))), 0);
        // Ana was seen saying the first, and nobody can tell whose the second is.
        assert_eq!(of(&two((one, Some("f1"), None), (two_, None, None))), 2);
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
            at_us: 1,
            asked_for: String::new(),
            care: false,
        };
        let several = Several::of(&now, &[open(Some(false))], Some(&world), 0);
        let call = Call {
            id: "c-1".into(),
            name: "remember".into(),
            args: json!({ASKED_IN: "Remember that I hate olives."}),
        };
        let (by, _) = several.asked(&call).unwrap().unwrap();
        assert_eq!(by.person.as_deref(), Some(ANA));
        assert!(
            Several::of(&now, &[open(Some(true))], Some(&world), 0)
                .lines
                .is_empty()
        );
    }
}
