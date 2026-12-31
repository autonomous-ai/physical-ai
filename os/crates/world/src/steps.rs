//! `world/state`'s `signals.steps`: each step of what the hearing and the voice said, for whoever goes by all of them.
//! `signals.line` and `signals.turn` hold the newest alone, and two can come before the world is said again.
use pai_msgs::{HearingHeard, HearingLine, HearingTurn, Step, VoiceState, WorldSteps};
use std::collections::VecDeque;

/// The steps kept, and the number the next one gets.
#[derive(Debug, Default)]
pub struct Steps {
    n: u64,
    lines: VecDeque<Step<HearingLine>>,
    turns: VecDeque<Step<HearingTurn>>,
    heard: Option<Step<HearingHeard>>,
    voice: Option<Step<VoiceState>>,
}

/// `it` as the newest of `kept`, which holds [`WorldSteps::MOST`].
fn keep<T>(kept: &mut VecDeque<Step<T>>, step: Step<T>) {
    if kept.len() >= WorldSteps::MOST {
        kept.pop_front();
    }
    kept.push_back(step);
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

    /// `hearing/line`, as the hearing said it.
    pub fn line(&mut self, line: &HearingLine, at_us: u64, boot: &str) {
        let step = self.step(line.clone(), at_us, boot);
        keep(&mut self.lines, step);
    }

    /// `hearing/turn`. The hearing says a line's turn again every 100 ms: the same once more is no step, and says only that
    /// it is so still.
    pub fn turn(&mut self, turn: &HearingTurn, at_us: u64, boot: &str) {
        let newest = self.turns.back_mut();
        if let Some(same) = newest.filter(|step| step.it == *turn && step.boot == boot) {
            same.at_us = at_us;
            return;
        }
        let step = self.step(turn.clone(), at_us, boot);
        keep(&mut self.turns, step);
    }

    /// `hearing/heard`.
    pub fn heard(&mut self, heard: &HearingHeard, at_us: u64, boot: &str) {
        self.heard = Some(self.step(heard.clone(), at_us, boot));
    }

    /// Nobody says up to where the hearing has listened any more.
    pub fn hearing_gone(&mut self) {
        self.heard = None;
    }

    /// `voice/state`. The same said again is no step.
    pub fn voice(&mut self, state: &VoiceState, at_us: u64, boot: &str) {
        let newest = self.voice.as_mut();
        if let Some(same) = newest.filter(|step| step.it == *state && step.boot == boot) {
            same.at_us = at_us;
            return;
        }
        self.voice = Some(self.step(*state, at_us, boot));
    }

    pub fn voice_gone(&mut self) {
        self.voice = None;
    }

    /// Memory forgot at `at_us`: what was told of a line by then goes.
    pub fn forget(&mut self, at_us: u64) {
        self.lines.retain(|step| step.at_us > at_us);
    }

    /// Those that hold at `now_us`.
    pub fn at(&self, now_us: u64) -> WorldSteps {
        let holds = |at: u64, within: std::time::Duration| {
            now_us.saturating_sub(at) <= crate::signals::us(within)
        };
        WorldSteps {
            lines: (self.lines.iter())
                .filter(|step| holds(step.at_us, WorldSteps::HELD))
                .cloned()
                .collect(),
            turns: (self.turns.iter())
                .filter(|step| holds(step.at_us, WorldSteps::HELD))
                .cloned()
                .collect(),
            heard: (self.heard.clone()).filter(|step| holds(step.at_us, HearingHeard::LASTS)),
            voice: (self.voice.clone()).filter(|step| holds(step.at_us, VoiceState::LASTS)),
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
    let voice = |steps: &WorldSteps| steps.voice.as_ref().map(|step| step.n);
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
        for _ in 0..20 {
            steps.line(&line("What", None), 7 * S, "ear-1");
        }
        let many = steps.at(7 * S);
        assert_eq!(many.lines.len(), WorldSteps::MOST);
        assert!(!same(&first, &many, None));
        // A line said by the time memory forgot goes, and one said after it stays.
        steps.line(&line("What", None), 7 * S + 2, "ear-1");
        steps.forget(7 * S + 1);
        assert_eq!(steps.at(7 * S + 2).lines.len(), 1);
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
        assert_eq!(
            again.voice.map(|step| (step.n, step.at_us)),
            Some((1, 2 * S))
        );
        let again = steps.at(2 * S);
        steps.voice(&speaks, 2 * S + MS, "voice-2");
        assert!(
            !same(&again, &steps.at(2 * S + MS), None),
            "another voice, which began anew"
        );
        steps.voice_gone();
        assert!(!same(&again, &steps.at(2 * S + 2 * MS), None));
    }
}
