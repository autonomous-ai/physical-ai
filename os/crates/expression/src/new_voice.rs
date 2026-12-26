//! What the head and the face know of a talk without the old voice (`pai-voice`): its turns, made of what `pai-speak`,
//! `pai-sound` and `pai-hear` say.
//!
//! | The turn is | while |
//! |---|---|
//! | speaking | `pai-speak` says so (`voice/state`), or its sound is heard (`speaker/played`) |
//! | listening | somebody is saying a line (`hearing/turn`, by the world's picture), and the lamp is silent |
//! | thinking | the world waits for an answer (`waiting`, kind `answer`) |
//! | resting | none of these |
//!
//! `pai-speak` says that it speaks also while it is silent because somebody talks over it: then the lamp listens.
//!
//! The old voice says its own turns (`voice/progress`), and `voice/state` under its own name: while it is there nothing
//! is made here.
use crate::Input;
use pai_msgs::{
    ClockStamp, HearingTurn, PlayedEnd, SpeakerPlayed, TurnState, Voice, VoiceEvent, VoicePlayout,
    VoiceProgress, VoiceSound, VoiceState, VoiceTiming, WorldState, WorldView,
};
use std::time::Duration;

/// Who says `voice/state` without the old voice: `pai-speak`.
pub const SPEAKS: &str = "speak";
/// What the world waits for while the lamp thinks of an answer.
pub const ANSWER: &str = "answer";

#[derive(Clone, Debug)]
pub struct NewVoice {
    clock: String,
    session: String,
    /// Until when what `pai-speak` said last holds, and whether that was that it speaks.
    said: Option<(bool, u64)>,
    /// The line somebody is saying, and until when that holds.
    line: Option<(String, u64)>,
    /// Until when the world waits for an answer.
    answer_us: u64,
    /// The end of the last sound it knows of, heard or coming.
    sound_us: u64,
    now: Voice,
    turn: u64,
    /// The line of this turn, once somebody said one in it.
    of: Option<String>,
    /// The lamp thought or spoke in this turn, and has stopped: its next words are a turn of their own.
    over: bool,
    began_us: u64,
    told_us: Option<u64>,
    sequence: u64,
}

fn after(now_us: u64, lasts: Duration) -> u64 {
    now_us + lasts.as_micros() as u64
}

/// Whether the lamp thinks of an answer, as the world says.
pub fn answer_awaited(view: &WorldView) -> bool {
    let lamp = view.lamp.as_ref();
    lamp.is_some_and(|lamp| lamp.waiting.iter().any(|one| one.kind == ANSWER))
}

impl NewVoice {
    /// `session` names this start of the program.
    pub fn new(clock: &str, session: &str) -> Self {
        Self {
            clock: clock.to_owned(),
            session: format!("{session}-new"),
            said: None,
            line: None,
            answer_us: 0,
            sound_us: 0,
            now: Voice::Resting,
            turn: 1,
            of: None,
            over: false,
            began_us: 0,
            told_us: None,
            sequence: 0,
        }
    }

    /// `voice/state`, by the name it was said under.
    pub fn state(&mut self, now_us: u64, by: &str, said: &VoiceState) {
        self.said = (by == SPEAKS).then(|| {
            let speaks = said.state == Voice::Speaking;
            (speaks, after(now_us, VoiceState::LASTS))
        });
    }

    /// `input` for the engine, with the turn it belongs to: a line's end is of the turn that heard it, all else of
    /// the turn it begins.
    pub fn with(&mut self, now_us: u64, input: Input) -> Vec<Input> {
        self.sees(now_us, &input);
        let mut turns = self.turns(now_us);
        let ends = matches!(&input, Input::Turn { value, .. } if value.state == TurnState::Ended);
        turns.insert(if ends { 0 } else { turns.len() }, input);
        turns
    }

    fn sees(&mut self, now_us: u64, input: &Input) {
        match input {
            Input::Turn { value, .. } => {
                self.line = (value.state != TurnState::Ended)
                    .then(|| (value.line.clone(), after(now_us, HearingTurn::LASTS)));
            }
            Input::World { value, .. } => {
                self.answer_us = if answer_awaited(value) {
                    after(now_us, WorldState::LASTS)
                } else {
                    0
                };
            }
            _ => {}
        }
    }

    /// `pai-speak` is there: the turns are made here.
    fn there(&self, now_us: u64) -> bool {
        self.said.is_some_and(|(_, until_us)| now_us < until_us)
    }

    /// What was heard of its voice, and how loud the next moments are.
    pub fn played(&mut self, now_us: u64, played: &SpeakerPlayed) -> Vec<Input> {
        let mut inputs = Vec::new();
        if !self.there(now_us) {
            return inputs;
        }
        if played.ended == Some(PlayedEnd::Dropped) {
            self.sound_us = now_us;
        }
        let known_us = self.sound_us.max(self.began_us);
        let mut coming = Vec::new();
        let mut from_us = played.start_us;
        let step = SpeakerPlayed::STRETCH.as_micros() as u64;
        let stretches = std::iter::once((played.end_us, played.level)).chain(
            (1..)
                .zip(&played.coming)
                .map(|(n, level)| (played.end_us + n * step, *level)),
        );
        for (end_us, level) in stretches {
            let start_us = from_us.max(known_us);
            from_us = end_us;
            // The engine takes what still sounds or is to come.
            if end_us > start_us.max(now_us) {
                coming.push((start_us, end_us, level));
            }
        }
        if let Some((_, end_us, _)) = coming.last() {
            self.sound_us = *end_us;
        }
        inputs.extend(self.turns(now_us));
        for (start_us, end_us, level) in coming {
            let start_us = start_us.max(self.began_us);
            if start_us >= end_us {
                continue;
            }
            inputs.push(Input::Sound(VoiceSound {
                playout: VoicePlayout {
                    stamp: self.stamp(now_us),
                    session_id: self.session.clone(),
                    turn: self.turn,
                    request: self.turn,
                    start_us,
                    end_us,
                    level,
                },
                audio_generation: 1,
            }));
        }
        inputs
    }

    fn is(&self, now_us: u64) -> Voice {
        let sounds = now_us < self.sound_us;
        let said = self.line.as_ref();
        if sounds {
            Voice::Speaking
        } else if said.is_some_and(|(_, until_us)| now_us < *until_us) {
            Voice::Listening
        } else if self.said.is_some_and(|(speaks, _)| speaks) {
            Voice::Speaking
        } else if now_us < self.answer_us {
            Voice::Thinking
        } else {
            Voice::Resting
        }
    }

    /// Where the talk is now: at each change, and as often as the old voice said it.
    pub fn turns(&mut self, now_us: u64) -> Vec<Input> {
        let mut inputs = Vec::new();
        if !self.there(now_us) {
            return inputs;
        }
        let (was, is) = (self.now, self.is(now_us));
        let line = self.line.as_ref().filter(|_| is == Voice::Listening);
        let line = line.map(|(line, _)| line.clone());
        let another = line.is_some() && self.of != line;
        let busy = |voice| matches!(voice, Voice::Thinking | Voice::Speaking);
        self.now = is;
        if was == Voice::Speaking && is == Voice::Listening {
            inputs.push(self.progress(now_us, VoiceEvent::Interrupted));
        }
        self.over |= busy(was) && !busy(is);
        if another || (self.over && busy(is)) {
            self.turn += 1;
            self.over = false;
            self.began_us = now_us;
            self.of = line;
        }
        let every = VoiceProgress::declaration().period_ms.unwrap_or_default() * 1_000;
        let due = (self.told_us).is_none_or(|told_us| now_us.saturating_sub(told_us) >= every);
        if was != is || another || due {
            inputs.push(self.progress(now_us, VoiceEvent::State));
            self.told_us = Some(now_us);
        }
        inputs
    }

    fn stamp(&mut self, now_us: u64) -> ClockStamp {
        self.sequence += 1;
        ClockStamp {
            clock_id: self.clock.clone(),
            at_us: now_us,
            sequence: self.sequence,
        }
    }

    fn progress(&mut self, now_us: u64, event: VoiceEvent) -> Input {
        Input::Progress(VoiceProgress {
            timing: VoiceTiming {
                stamp: self.stamp(now_us),
                session_id: self.session.clone(),
                turn: self.turn,
                request: self.turn,
                state: self.now,
                accepting_input: self.now == Voice::Listening,
                event,
                first_audio_us: None,
            },
            audio_generation: 1,
            held: false,
            ring: Default::default(),
        })
    }
}
