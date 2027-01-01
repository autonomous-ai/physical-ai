//! `world/state`'s `signals.steps`: each step of what the hearing and the voice said, for whoever goes by all of them.
//! `signals.line` and `signals.turn` hold the newest alone, and two can come before the world is said again.
use pai_msgs::{HearingHeard, HearingLine, HearingTurn, Step, VoiceState, WorldSteps};
use std::collections::VecDeque;

/// Of how many lines that are over it is known since when: many more than are being read a second time at once.
const OVER_KEPT: usize = 32;

/// The steps kept, and the number the next one gets.
#[derive(Debug, Default)]
pub struct Steps {
    n: u64,
    /// Memory last forgot then: what was said of a line by then is told no more, read late or not.
    forgot_us: u64,
    /// The newest lines that are over, and when each was first told so.
    over: VecDeque<(String, u64)>,
    lines: VecDeque<Step<HearingLine>>,
    /// The steps of lines that were said while this program was gone, by number, and when it was told of them: from then on they are held.
    late: VecDeque<(u64, u64)>,
    turns: VecDeque<Step<HearingTurn>>,
    heard: Option<Step<HearingHeard>>,
    voice: VecDeque<Step<VoiceState>>,
}

/// `it` as the newest of `kept`, which holds [`WorldSteps::MOST`].
fn keep<T>(kept: &mut VecDeque<Step<T>>, step: Step<T>) {
    if kept.len() >= WorldSteps::MOST {
        kept.pop_front();
    }
    kept.push_back(step);
}

/// Whether the newest of `kept` says the same as `it`: then it is so still at `at_us`.
fn still<T: PartialEq>(kept: &mut VecDeque<Step<T>>, it: &T, at_us: u64, boot: &str) -> bool {
    let newest = kept.back_mut();
    let same = newest.filter(|step| step.it == *it && step.boot == boot);
    same.map(|step| step.at_us = at_us).is_some()
}

impl Steps {
    /// The numbers go on from `n`: past any an earlier start gave.
    pub fn after(&mut self, n: u64) {
        self.n = self.n.max(n);
    }

    fn step<T>(&mut self, it: T, at_us: u64, boot: &str) -> Step<T> {
        self.n += 1;
        Step {
            n: self.n,
            at_us,
            boot: boot.to_owned(),
            it,
        }
    }

    /// `hearing/line`, as the hearing said it. It says some again until they are had: the same once more is no step.
    pub fn line(&mut self, line: &HearingLine, at_us: u64, boot: &str) {
        // Asked first: that a line was over by the forget is to be known also where that is read behind it.
        if self.is_forgotten(line, at_us) || at_us <= self.forgot_us {
            return;
        }
        if still(&mut self.lines, line, at_us, boot) {
            return;
        }
        let step = self.step(line.clone(), at_us, boot);
        keep(&mut self.lines, step);
    }

    /// The same of one said at `at_us`, that it was told of only at `now_us`.
    pub fn line_missed(&mut self, line: &HearingLine, at_us: u64, boot: &str, now_us: u64) {
        let before = self.n;
        self.line(line, at_us, boot);
        if self.n > before {
            if self.late.len() >= WorldSteps::MOST {
                self.late.pop_front();
            }
            self.late.push_back((self.n, now_us));
        }
    }

    /// Whether `line` was over by the forget: its second reading comes later, and is said again until it is had. One that was
    /// still being said goes on.
    fn is_forgotten(&mut self, line: &HearingLine, at_us: u64) -> bool {
        if let Some((_, over_us)) = self.over.iter().find(|(id, _)| *id == line.line) {
            return *over_us <= self.forgot_us;
        }
        if line.r#final {
            if self.over.len() >= OVER_KEPT {
                self.over.pop_front();
            }
            self.over.push_back((line.line.clone(), at_us));
        }
        false
    }

    /// `hearing/turn`. The hearing says a line's turn again every 100 ms: the same once more is no step, and says only that
    /// it is so still.
    pub fn turn(&mut self, turn: &HearingTurn, at_us: u64, boot: &str) {
        if !still(&mut self.turns, turn, at_us, boot) {
            let step = self.step(turn.clone(), at_us, boot);
            keep(&mut self.turns, step);
        }
    }

    /// `hearing/heard`.
    pub fn heard(&mut self, heard: &HearingHeard, at_us: u64, boot: &str) {
        self.heard = Some(self.step(heard.clone(), at_us, boot));
    }

    /// Nobody says up to where the hearing has listened any more.
    pub fn hearing_gone(&mut self) {
        self.heard = None;
    }

    /// `voice/state`, in the same way: what it was at for a moment between two others is a step too.
    pub fn voice(&mut self, state: &VoiceState, at_us: u64, boot: &str) {
        if !still(&mut self.voice, state, at_us, boot) {
            let step = self.step(*state, at_us, boot);
            keep(&mut self.voice, step);
        }
    }

    pub fn voice_gone(&mut self) {
        self.voice.clear();
    }

    /// Memory forgot at `at_us`: what was told of a line by then goes.
    pub fn forget(&mut self, at_us: u64) {
        self.forgot_us = self.forgot_us.max(at_us);
        self.lines.retain(|step| step.at_us > at_us);
    }

    /// Those that hold at `now_us`.
    pub fn at(&self, now_us: u64) -> WorldSteps {
        fn held<T: Clone>(steps: &VecDeque<Step<T>>, now_us: u64) -> Vec<Step<T>> {
            let since_us = now_us.saturating_sub(crate::signals::us(WorldSteps::HELD));
            let held = steps.iter().filter(|step| step.at_us >= since_us);
            held.cloned().collect()
        }
        let since_us = now_us.saturating_sub(crate::signals::us(WorldSteps::HELD));
        let told_us = |step: &Step<HearingLine>| {
            let late = self.late.iter().find(|(n, _)| *n == step.n);
            late.map_or(step.at_us, |(_, told_us)| step.at_us.max(*told_us))
        };
        let lines = self.lines.iter().filter(|step| told_us(step) >= since_us);
        let heard_since_us = now_us.saturating_sub(crate::signals::us(HearingHeard::LASTS));
        WorldSteps {
            lines: lines.cloned().collect(),
            turns: held(&self.turns, now_us),
            heard: (self.heard.clone()).filter(|step| step.at_us >= heard_since_us),
            voice: held(&self.voice, now_us),
        }
    }
}

/// Whether `new` tells no step that `old` doesn't. That one was held long enough and is left out is no news, nor is that the
/// hearing has listened on, but for the word at `word_us`: up to there somebody waits for it.
pub fn same(old: &WorldSteps, new: &WorldSteps, word_us: Option<u64>) -> bool {
    let newest = |steps: &WorldSteps| {
        let lines = steps.lines.last().map_or(0, |step| step.n);
        lines.max(steps.turns.last().map_or(0, |step| step.n))
    };
    let heard = match (&old.heard, &new.heard) {
        (Some(old), Some(new)) => {
            let reached = (old.it.until_us + 1)..=new.it.until_us;
            old.boot == new.boot
                && old.it.line == new.it.line
                && !word_us.is_some_and(|word| reached.contains(&word))
        }
        (old, new) => old.is_none() == new.is_none(),
    };
    let voice = |steps: &WorldSteps| steps.voice.last().map(|step| step.n);
    newest(new) <= newest(old) && heard && voice(old) == voice(new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::{OpenLine, TurnState, Voice};
    use serde_json::json;

    const S: u64 = 1_000_000;
    const MS: u64 = 1_000;

    fn line(words: &str, until_us: Option<u64>) -> HearingLine {
        serde_json::from_value(
            json!({"line": "l-1", "final": false, "called": {"open": false},
            "start_us": S, "words": words, "until_us": until_us}),
        )
        .unwrap()
    }

    fn turn(state: TurnState, since_us: u64) -> HearingTurn {
        HearingTurn {
            line: "l-1".into(),
            state,
            since_us,
            request: None,
            words: None,
            began_after: false,
            faint: false,
        }
    }

    fn heard(until_us: u64, line: Option<OpenLine>) -> HearingHeard {
        HearingHeard { until_us, line }
    }

    /// Two or more come between two `world/state` one time in ten (a played night, 30 Dec), and the pause among them is what
    /// the judge asks at.
    #[test]
    fn every_step_of_a_line_is_there_once_in_order_and_as_it_was_said() {
        let mut steps = Steps::default();
        steps.after(500);
        let said = [
            line("What", None),
            line("What time is it", Some(2 * S)),
            line("What time is it in", None),
        ];
        for (at, one) in said.iter().enumerate() {
            steps.line(one, 2 * S + at as u64 * MS, "ear-1");
        }
        steps.turn(&turn(TurnState::Pausing, 2 * S), 2 * S, "ear-1");
        steps.turn(&turn(TurnState::Pausing, 2 * S), 2 * S + 100 * MS, "ear-1");
        steps.turn(
            &turn(TurnState::Resumed, 2 * S + 150 * MS),
            2 * S + 150 * MS,
            "ear-1",
        );
        let now = steps.at(2 * S + 200 * MS);
        // As a reader has it, over the bus.
        let now: WorldSteps = serde_json::from_slice(&serde_json::to_vec(&now).unwrap()).unwrap();
        assert!(now.lines.iter().map(|step| &step.it).eq(said.iter()));
        assert_eq!(
            now.lines
                .iter()
                .map(|step| (step.n, step.at_us))
                .collect::<Vec<_>>(),
            [(501, 2 * S), (502, 2 * S + MS), (503, 2 * S + 2 * MS)]
        );
        assert!(now.lines.iter().all(|step| step.boot == "ear-1"));
        // Said again it is the same step, and is so still.
        assert_eq!(
            (now.turns.iter())
                .map(|step| (step.n, step.at_us, step.it.state))
                .collect::<Vec<_>>(),
            [
                (504, 2 * S + 100 * MS, TurnState::Pausing),
                (505, 2 * S + 150 * MS, TurnState::Resumed)
            ]
        );
    }

    #[test]
    fn a_new_step_is_news_and_one_let_go_of_is_none() {
        let mut steps = Steps::default();
        let quiet = steps.at(S);
        steps.line(&line("What", None), 2 * S, "ear-1");
        let first = steps.at(2 * S);
        assert!(!same(&quiet, &first, None));
        assert!(same(&first, &steps.at(2 * S + MS), None));
        let later = steps.at(6 * S);
        assert!(later.lines.is_empty());
        assert!(same(&first, &later, None));
        for word in 0..20 {
            steps.line(&line(&format!("What {word}"), None), 7 * S, "ear-1");
        }
        let many = steps.at(7 * S);
        assert_eq!(many.lines.len(), WorldSteps::MOST);
        assert!(!same(&first, &many, None));
        // A line said by the time memory forgot goes, and one said after it stays.
        steps.line(&line("What", None), 7 * S + 2, "ear-1");
        steps.forget(7 * S + 1);
        assert_eq!(steps.at(7 * S + 2).lines.len(), 1);
        steps.line(&line("What was it", None), 7 * S, "ear-1");
        assert_eq!(steps.at(7 * S + 2).lines.len(), 1, "read late");
        // Said again until it is had, it is one step.
        let was = steps.at(7 * S + 2);
        steps.line(&line("What", None), 7 * S + 3, "ear-1");
        assert!(same(&was, &steps.at(7 * S + 3), None));
        assert_eq!(steps.at(7 * S + 3).lines[0].at_us, 7 * S + 3);
    }

    /// The hearing says ten times a second how far it has listened: as news each time, `world/state` would go out for that alone.
    #[test]
    fn how_far_it_has_listened_is_news_where_somebody_waits_for_it() {
        let at = |until_us: u64, line: Option<OpenLine>, boot: &str| {
            let mut steps = Steps::default();
            steps.heard(&heard(until_us, line), until_us, boot);
            steps.at(until_us)
        };
        let open = |id: &str| {
            Some(OpenLine {
                id: id.into(),
                start_us: S,
            })
        };
        let was = at(2 * S, None, "ear-1");
        let on = at(2 * S + 100 * MS, None, "ear-1");
        assert!(same(&was, &on, None));
        assert!(
            !same(&was, &on, Some(2 * S + 50 * MS)),
            "a stop word lies there"
        );
        assert!(same(&was, &on, Some(2 * S)), "it was known before");
        assert!(same(&was, &on, Some(3 * S)), "it hasn't got there yet");
        assert!(!same(
            &was,
            &at(2 * S + 100 * MS, open("l-1"), "ear-1"),
            None
        ));
        assert!(!same(&was, &at(2 * S + 100 * MS, None, "ear-2"), None));
        assert!(!same(&was, &WorldSteps::default(), None), "nobody listens");
    }

    #[test]
    fn the_voice_is_there_as_it_said_itself_until_it_is_gone() {
        let mut steps = Steps::default();
        let speaks = VoiceState::of(Voice::Speaking);
        steps.voice(&speaks, S, "voice-1");
        let was = steps.at(S);
        steps.voice(&speaks, 2 * S, "voice-1");
        let again = steps.at(2 * S);
        assert!(same(&was, &again, None));
        let told = |steps: &WorldSteps| {
            let told = steps.voice.iter().map(|step| (step.n, step.at_us));
            told.collect::<Vec<_>>()
        };
        assert_eq!(told(&again), [(1, 2 * S)]);
        let again = steps.at(2 * S);
        // What it was at for a moment is told too.
        steps.voice(&VoiceState::of(Voice::Listening), 2 * S + 1, "voice-1");
        steps.voice(&speaks, 2 * S + 2, "voice-1");
        assert_eq!(told(&steps.at(2 * S + 3)).len(), 3);
        assert!(!same(&again, &steps.at(2 * S + 3), None));
        let again = steps.at(2 * S + 3);
        steps.voice(&speaks, 2 * S + MS, "voice-2");
        assert!(
            !same(&again, &steps.at(2 * S + MS), None),
            "another voice, which began anew"
        );
        steps.voice_gone();
        assert!(!same(&again, &steps.at(2 * S + 2 * MS), None));
    }

    /// What was said before a forget comes back by no later message: not by the line's better reading, nor by that said again. One
    /// still being said goes on.
    #[test]
    fn a_forgotten_lines_second_reading_is_no_step() {
        let mut steps = Steps::default();
        let of = |id: &str, is_over: bool, words: &str| HearingLine {
            line: id.into(),
            r#final: is_over,
            ..line(words, None)
        };
        steps.line(&of("l-1", true, "I met Ann"), 2 * S, "ear-1");
        // Long pushed out by newer steps.
        for word in 0..2 * WorldSteps::MOST {
            steps.line(&of("l-2", false, &format!("And {word}")), 3 * S, "ear-1");
        }
        steps.forget(3 * S);
        for at_us in [4 * S, 5 * S] {
            steps.line(&of("l-1", true, "I met Anne"), at_us, "ear-1");
        }
        // Told before the forget and read behind it.
        steps.line(&of("l-0", true, "Ann"), 2 * S, "ear-1");
        steps.line(&of("l-0", true, "And Ann"), 5 * S, "ear-1");
        assert!(steps.at(5 * S).lines.is_empty());
        steps.line(&of("l-2", true, "And now?"), 5 * S, "ear-1");
        steps.line(&of("l-2", true, "And how?"), 6 * S, "ear-1");
        let told = steps.at(6 * S).lines;
        let words: Vec<_> = told.iter().map(|step| step.it.words.as_deref()).collect();
        assert_eq!(words, [Some("And now?"), Some("And how?")]);
    }

    /// A question that ended while this program was gone for longer than a step is held is there once it is told of, as of then, and for as long as any other.
    #[test]
    fn a_line_told_of_late_is_held_from_then_on() {
        let mut steps = Steps::default();
        let mut whole = line("What time is it", None);
        (whole.r#final, whole.line) = (true, "l-1".into());
        let held = crate::signals::us(WorldSteps::HELD);
        let told_us = 2 * S + 3 * held;
        steps.line_missed(&whole, 2 * S, "ear-1", told_us);
        let there = steps.at(told_us + held).lines;
        assert_eq!(there.len(), 1);
        assert_eq!(
            (there[0].at_us, &*there[0].boot, &there[0].it),
            (2 * S, "ear-1", &whole)
        );
        assert!(steps.at(told_us + held + 1).lines.is_empty());
        // From before a forget: not at all.
        let mut steps = Steps::default();
        steps.forget(2 * S);
        steps.line_missed(&whole, 2 * S, "ear-1", told_us);
        assert!(steps.at(told_us).lines.is_empty());
    }
}
