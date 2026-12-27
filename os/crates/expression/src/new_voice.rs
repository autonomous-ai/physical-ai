//! What the head and the face know of a talk without the old voice (`pai-voice`): its turns, made of what `pai-speak`
//! and `pai-sound` say.
//!
//! The lamp speaks while its sound is heard (`speaker/played`). Else it listens, thinks, speaks or rests as `pai-speak`
//! says (`voice/state`). A line said to the lamp begins a turn, with all that is thought and said of it.
//!
//! An answer that stands still while somebody speaks is still an answer, and `voice/state` goes on saying so. That
//! nothing of it sounds stands in `voice/now` (`silent`): the lamp listens then, and goes on in the same turn if the
//! answer does. Only that is an interruption. Before, any step from speaking to listening was taken for one: 2 of 35
//! cut answers were seen by it (nine lists of 27 Dec), and the face spoke on without a sound 37 times.
//!
//! The old voice says its own turns (`voice/progress`), and `voice/state` under its own name: while it is there nothing
//! is made here.
use crate::Input;
use pai_msgs::{
    ClockStamp, PlayedEnd, SpeakerPlayed, Voice, VoiceEvent, VoiceNow, VoicePlayout, VoiceProgress,
    VoiceSound, VoiceState, VoiceTiming,
};

/// Who says `voice/state` without the old voice: `pai-speak`.
pub const SPEAKS: &str = "speak";

#[derive(Clone, Debug)]
pub struct NewVoice {
    clock: String,
    session: String,
    /// What `pai-speak` said last, and until when that holds.
    said: Option<(Voice, u64)>,
    /// Until when it holds that the answer stands still, as somebody speaks; 0 while it sounds.
    silent_until_us: u64,
    /// The end of the last sound it knows of, heard or coming.
    sound_us: u64,
    now: Voice,
    turn: u64,
    /// The lamp thought or spoke in this turn, and has stopped: its next words are a turn of their own.
    over: bool,
    began_us: u64,
    told_us: Option<u64>,
    sequence: u64,
    /// Goes up as a line is dropped: what was foretold of it is no longer to come, and the engine lets it go.
    generation: u64,
    /// A line was dropped, which is not told yet.
    dropped: bool,
}

impl NewVoice {
    /// `session` names this start of the program.
    pub fn new(clock: &str, session: &str) -> Self {
        Self {
            clock: clock.to_owned(),
            session: format!("{session}-new"),
            said: None,
            silent_until_us: 0,
            sound_us: 0,
            now: Voice::Resting,
            turn: 1,
            over: false,
            began_us: 0,
            told_us: None,
            sequence: 0,
            generation: 1,
            dropped: false,
        }
    }

    /// `voice/state`, by the name it was said under.
    pub fn state(&mut self, now_us: u64, by: &str, said: &VoiceState) {
        let until_us = now_us + VoiceState::LASTS.as_micros() as u64;
        self.said = (by == SPEAKS).then_some((said.with_somebody(), until_us));
    }

    /// `voice/now`: whether the answer it gives stands still.
    pub fn answers(&mut self, now_us: u64, now: &VoiceNow) {
        let until_us = now_us + VoiceNow::GOOD_FOR.as_micros() as u64;
        self.silent_until_us = if now.silent { until_us } else { 0 };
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
        if played.ended == Some(PlayedEnd::Dropped) && now_us < self.sound_us {
            self.sound_us = now_us;
            self.generation += 1;
            self.dropped = true;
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
                audio_generation: self.generation,
            }));
        }
        inputs
    }

    fn is(&self, now_us: u64) -> Voice {
        if now_us < self.sound_us {
            return Voice::Speaking;
        }
        match self.said {
            Some((Voice::Speaking, _)) if self.silent(now_us) => Voice::Listening,
            Some((said, _)) => said,
            None => Voice::Resting,
        }
    }

    fn silent(&self, now_us: u64) -> bool {
        now_us < self.silent_until_us
    }

    /// Where the talk is now: at each change, and as often as the old voice said it.
    pub fn turns(&mut self, now_us: u64) -> Vec<Input> {
        let mut inputs = Vec::new();
        if !self.there(now_us) {
            return inputs;
        }
        let (was, is) = (self.now, self.is(now_us));
        let heard = was != Voice::Listening && is == Voice::Listening;
        let busy = |voice| matches!(voice, Voice::Thinking | Voice::Speaking);
        self.now = is;
        if was == Voice::Speaking && heard && self.silent(now_us) {
            inputs.push(self.progress(now_us, VoiceEvent::Interrupted));
        }
        self.over |= busy(was) && !busy(is);
        if self.told_us.is_none() {
            // It is told of nothing that sounded before this program began.
            self.began_us = now_us;
        }
        if heard || (self.over && busy(is)) {
            self.turn += 1;
            self.over = false;
            self.began_us = now_us;
        }
        let every = VoiceProgress::declaration().period_ms.unwrap_or_default() * 1_000;
        let due = (self.told_us).is_none_or(|told_us| now_us.saturating_sub(told_us) >= every);
        if was != is || due || self.dropped {
            inputs.push(self.progress(now_us, VoiceEvent::State));
            self.told_us = Some(now_us);
            self.dropped = false;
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
            audio_generation: self.generation,
            held: false,
            ring: Default::default(),
        })
    }
}
