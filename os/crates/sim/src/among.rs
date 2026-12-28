//! Somebody calls the lamp, and somebody else talks on: one line, which grows quiet for nobody (`guest N talks on …` in a scene). The
//! real ear tells the mind its words as they come, with whose voice the newest is once that can be told, and cuts the caller's out by the
//! mind's answer (`pai-hear`, `ear/called_beside.rs`). Here the scene says the words and from when the ear could tell ([`TalksOn`]), on a
//! topic of the simulator's own, and the stand-in voice makes of them what the ear would ([`Beside`]).
//!
//! **It is kinder than the real ear:** it asks whose the words are with the first of them behind the call. On 28 December the real one asked
//! after 5 to 67 s, or never. What the ear doesn't ask in time, this can't show: `crates/hear`, `ear/tests/in_a_room.rs`, does. Nor does
//! it have what was said before the call as a line of its own, or a second call in the talk that goes on: a scene has neither.
use crate::brain::{heard_line, own_id, sounded};
use pai_msgs::{CallPause, Called, Finished, HearingLine, HearingTurn, NameInLine, TurnState};
use serde::{Deserialize, Serialize};
use std::time::Duration;

pub const TOPIC: &str = "sim/among";
pub const TYPE: &str = "pai_sim/Among";

/// The open line's words so far: the caller's first `caller` of them, and the others' behind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Among {
    pub words: String,
    pub caller: u16,
    /// Whether the newest voice is another than the caller's, once the ear can tell.
    pub another: Option<bool>,
    /// The others are quiet too.
    pub over: bool,
}

/// The scene's half: what others say behind a call, a word at a time.
pub struct TalksOn {
    pub from: Duration,
    pub until: Duration,
    /// From when the ear can tell the voice for another's; never, if none.
    pub known: Option<Duration>,
    pub words: String,
    /// The caller's words, once they are said, and until when.
    pub call: Option<(String, Duration)>,
    pub told: Option<(usize, bool)>,
}

impl TalksOn {
    /// What the ear has of the line `at` this scene time. None for nothing new, and before the call is said.
    pub fn now(&mut self, at: Duration) -> Option<Among> {
        let (call, called) = self.call.as_ref()?;
        let words: Vec<&str> = self.words.split_whitespace().collect();
        let share = |at: Duration| {
            let long = self.until.saturating_sub(*called).as_secs_f64();
            (at.saturating_sub(*called).as_secs_f64() / long.max(0.001)).min(1.0)
        };
        let over = at >= self.until;
        let said = match over {
            true => words.len(),
            false => (share(at) * words.len() as f64) as usize,
        };
        let known = said > 0 && self.known.is_some_and(|known| at >= known);
        if !over && self.told == Some((said, known)) {
            return None;
        }
        self.told = Some((said, known));
        let caller = call.split_whitespace().count();
        let all: Vec<&str> = call
            .split_whitespace()
            .chain(words[..said].iter().copied())
            .collect();
        Some(Among {
            words: all.join(" "),
            caller: u16::try_from(caller).unwrap_or(u16::MAX),
            another: known.then_some(true),
            over,
        })
    }
}

/// What the stand-in voice says of the line.
#[derive(Clone, Debug, PartialEq)]
pub enum Says {
    Line(Box<HearingLine>),
    Turn(HearingTurn),
}

/// The stand-in's half: the open line, whose words are whose, and once the caller's were cut out, the rest of it.
pub struct Beside {
    pub turn: HearingTurn,
    faced: bool,
    words: Vec<String>,
    /// Up to when the words went that the mind is being asked about.
    asked_us: Option<u64>,
    /// How many of the words were cut off with the caller's.
    cut: usize,
}

impl Beside {
    pub fn new(turn: HearingTurn, faced: bool) -> Self {
        Self {
            turn,
            faced,
            words: Vec::new(),
            asked_us: None,
            cut: 0,
        }
    }

    fn line(&self, words: &[String]) -> HearingLine {
        let unjudged = Called {
            open: false,
            why: None,
        };
        let (id, start_us) = (self.turn.line.clone(), self.turn.since_us);
        heard_line(id, &words.join(" "), unjudged, self.faced, start_us)
    }

    fn whole(&self, words: &[String], now_us: u64) -> Vec<Says> {
        let ended = HearingTurn {
            state: TurnState::Ended,
            since_us: now_us.max(1),
            words: Some(!words.is_empty()),
            ..self.turn.clone()
        };
        let mut said = vec![Says::Turn(ended)];
        if !words.is_empty() {
            said.push(Says::Line(Box::new(HearingLine {
                sound: Some(sounded(self.turn.since_us, now_us)),
                ..self.line(words)
            })));
        }
        said
    }

    /// The line has these words now. While the mind is being asked it is asked nothing else.
    pub fn heard(&mut self, among: &Among, now_us: u64) -> Vec<Says> {
        self.words = among.words.split_whitespace().map(str::to_owned).collect();
        if among.over {
            return self.over(now_us);
        }
        let lamp = |word: &String| word.to_lowercase().starts_with("lamp");
        let name = self.words.iter().position(lamp);
        let (Some(name), 0, None) = (name, self.cut, self.asked_us) else {
            return Vec::new();
        };
        let short = |n: usize| u16::try_from(n).unwrap_or(u16::MAX);
        let asks = HearingLine {
            r#final: false,
            faced: false,
            until_us: Some(now_us),
            since_name: true,
            another_voice: among.another == Some(true),
            name_in_line: Some(NameInLine {
                word: short(name),
                before_other: None,
                after_other: among.another,
                after_words: (among.another).map(|_| (among.caller, short(self.words.len()))),
            }),
            ..self.line(&self.words)
        };
        self.asked_us = Some(now_us);
        vec![Says::Line(Box::new(asks))]
    }

    /// The mind's answer: the caller's words are a line of their own once others follow, and who goes on is nobody's caller.
    pub fn answered(&mut self, answer: &CallPause, now_us: u64) -> Vec<Says> {
        if answer.line != self.turn.line
            || self.asked_us != Some(answer.until_us)
            || answer.finished == Finished::Asked
        {
            return Vec::new();
        }
        self.asked_us = None;
        let Some((from, to)) = answer.theirs else {
            return Vec::new();
        };
        let (from, to) = (usize::from(from), usize::from(to));
        if from >= to || to >= self.words.len() {
            return Vec::new();
        }
        let theirs = self.whole(&self.words[from..to], now_us);
        self.cut = to;
        self.turn = HearingTurn {
            line: own_id(),
            state: TurnState::GoesOn,
            since_us: now_us.max(1),
            words: Some(true),
            ..self.turn.clone()
        };
        theirs
    }

    /// Everybody is quiet, or somebody begins a line of their own.
    pub fn over(&mut self, now_us: u64) -> Vec<Says> {
        self.whole(&self.words[self.cut.min(self.words.len())..], now_us)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn talks_on(known: Option<u64>) -> TalksOn {
        TalksOn {
            from: Duration::from_secs(1),
            until: Duration::from_secs(14),
            known: known.map(Duration::from_secs),
            words: "and then she took the last bus home".into(),
            call: Some(("Hey Lamp, what time is it?".into(), Duration::from_secs(4))),
            told: None,
        }
    }

    fn beside() -> Beside {
        let turn = HearingTurn {
            line: "l-1".into(),
            state: TurnState::Speaking,
            since_us: 1_000_000,
            request: Some(1),
            words: None,
            began_after: false,
        };
        Beside::new(turn, true)
    }

    fn line(said: &Says) -> &HearingLine {
        match said {
            Says::Line(line) => line,
            Says::Turn(turn) => panic!("a turn: {turn:?}"),
        }
    }

    /// The words come one after another behind the call, and the ear says whose they are only from when it can.
    #[test]
    fn others_words_come_behind_the_call_and_are_known_for_theirs_later() {
        let mut on = talks_on(Some(9));
        let mut told = Vec::new();
        for ms in (4_000..=14_000).step_by(200) {
            told.extend(on.now(Duration::from_millis(ms)));
        }
        assert_eq!(told[0].words, "Hey Lamp, what time is it?");
        let (first, last) = (&told[1], told.last().unwrap());
        assert_eq!(
            (first.words.as_str(), first.another),
            ("Hey Lamp, what time is it? and", None)
        );
        assert_eq!(
            (last.over, last.another, last.caller),
            (true, Some(true), 6)
        );
        assert!(last.words.ends_with("the last bus home"));
        assert!(
            told.windows(2).all(|two| two[0] != two[1]),
            "nothing is told twice"
        );
        let mut never = talks_on(None);
        assert_eq!(never.now(Duration::from_secs(13)).unwrap().another, None);
        never.call = None;
        assert_eq!(never.now(Duration::from_secs(14)), None, "nobody called");
    }

    /// As the ear does: asked whose they are, one question at a time; cut by the answer, once others follow; and the rest goes on.
    #[test]
    fn the_callers_words_are_cut_out_by_the_minds_answer_and_the_rest_goes_on() {
        let among = |words: &str, another, over| Among {
            words: words.into(),
            caller: 6,
            another,
            over,
        };
        let mut line_open = beside();
        let asked = line_open.heard(
            &among("Hey Lamp, what time is it? and", None, false),
            5_000_000,
        );
        let first = line(&asked[0]);
        first.check().unwrap();
        assert!(first.since_name && !first.r#final && !first.another_voice);
        assert_eq!(first.name_in_line.unwrap().word, 1);
        let more = among("Hey Lamp, what time is it? and then she", Some(true), false);
        assert!(
            line_open.heard(&more, 6_000_000).is_empty(),
            "it is being asked"
        );
        let answer = |until_us, finished, theirs| CallPause {
            line: "l-1".into(),
            until_us,
            finished,
            theirs,
            to_others: None,
            others_follow: false,
            leaves: None,
            at_us: 1,
        };
        assert!(
            line_open
                .answered(&answer(5_000_000, Finished::Asked, None), 6_000_000)
                .is_empty()
        );
        assert!(
            line_open
                .answered(&answer(5_000_000, Finished::No, None), 6_100_000)
                .is_empty()
        );
        let again = line_open.heard(&more, 6_200_000);
        let again = line(&again[0]);
        again.check().unwrap();
        assert!(again.another_voice);
        assert_eq!(again.name_in_line.unwrap().after_words, Some((6, 9)));
        let cut = line_open.answered(&answer(6_200_000, Finished::Yes, Some((0, 6))), 7_000_000);
        assert!(
            matches!(&cut[0], Says::Turn(turn) if turn.line == "l-1" && turn.state == TurnState::Ended)
        );
        let theirs = line(&cut[1]);
        theirs.check().unwrap();
        assert!(theirs.r#final);
        assert_eq!(theirs.words.as_deref(), Some("Hey Lamp, what time is it?"));
        assert_eq!(line_open.turn.state, TurnState::GoesOn);
        assert!(
            line_open
                .heard(
                    &among(
                        "Hey Lamp, what time is it? and then she took",
                        Some(true),
                        false
                    ),
                    8_000_000
                )
                .is_empty()
        );
        let rest = line_open.heard(
            &among(
                "Hey Lamp, what time is it? and then she took it",
                Some(true),
                true,
            ),
            9_000_000,
        );
        assert_eq!(
            line(&rest[1]).words.as_deref(),
            Some("and then she took it")
        );
        assert_ne!(line(&rest[1]).line, "l-1");
    }

    /// Never answered, it is one long line with everybody's words, as on the lamp.
    #[test]
    fn unanswered_it_is_one_line_with_everybodys_words() {
        let mut line_open = beside();
        let mut among = talks_on(None).now(Duration::from_secs(14)).unwrap();
        among.over = false;
        line_open.heard(&among, 5_000_000);
        among.over = true;
        let said = line_open.heard(&among, 15_000_000);
        assert_eq!(line(&said[1]).words.as_deref(), Some(among.words.as_str()));
    }
}
