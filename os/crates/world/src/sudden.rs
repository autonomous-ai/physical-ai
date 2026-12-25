//! The room's sudden sounds as one list. Each is told by three programs: that there was one
//! (`ears/sudden`), what it sounded like (`ears/classes`, the window it began in), and how fast
//! the lamp's own joints turned meanwhile (`body/joint_states`).
use crate::view::SUDDEN_APART_US;
use pai_msgs::{
    JointState, OwnVoiceEvidence, SOUND_KINDS_MOST, SoundClasses, SoundKind, SuddenSound,
    WorldGuess, WorldHeard, WorldSudden,
};
use std::collections::VecDeque;

/// A window of the room's sound: from when to when, and what the ears made of it.
type Window = (u64, u64, Vec<SoundKind>);

#[derive(Debug)]
struct Heard {
    began: u64,
    /// Surest first.
    guesses: Vec<SoundKind>,
    joints: Option<f64>,
}

#[derive(Debug, Default)]
pub(crate) struct Sudden {
    /// The fastest joint's speed in each reading of the last seconds, in degrees a second.
    speeds: VecDeque<(u64, f64)>,
    /// The windows of the last seconds: one may come before the sound in it is told.
    windows: VecDeque<Window>,
    /// The newest first.
    told: VecDeque<Heard>,
}

impl Heard {
    /// Adds what the ears made of `window`, if the sound began in it.
    fn add(&mut self, (start, end, kinds): &Window) {
        if !(*start..=*end).contains(&self.began) {
            return;
        }
        for kind in kinds {
            match self.guesses.iter_mut().find(|had| had.name == kind.name) {
                Some(had) => had.score = had.score.max(kind.score),
                None => self.guesses.push(kind.clone()),
            }
        }
        (self.guesses).sort_by(|a, b| b.score.total_cmp(&a.score));
        self.guesses.truncate(SOUND_KINDS_MOST);
    }
}

impl Sudden {
    /// Where the joints are, and how fast they turn. A reading with no speeds says nothing.
    pub fn joints(&mut self, joints: &JointState, at_us: u64) {
        let turning = joints.velocity.iter().map(|speed| speed.abs());
        let Some(fastest) = turning.max_by(f64::total_cmp) else {
            return;
        };
        self.speeds.push_back((at_us, fastest.to_degrees()));
        while (self.speeds.front()).is_some_and(|(at, _)| at + SUDDEN_APART_US < at_us) {
            self.speeds.pop_front();
        }
    }

    /// What the ears made of a window. One the lamp spoke into is its own voice.
    pub fn sound(&mut self, sound: &SoundClasses) {
        let SoundClasses::Scored {
            window,
            own_voice,
            kinds,
            ..
        } = sound
        else {
            return;
        };
        if *own_voice == OwnVoiceEvidence::Present {
            return;
        }
        let window = (window.start_us, window.end_us, kinds.clone());
        for heard in &mut self.told {
            heard.add(&window);
        }
        self.windows.push_back(window);
        let end = self.windows.back().map_or(0, |(_, end, _)| *end);
        while (self.windows.front()).is_some_and(|(_, at, _)| at + SUDDEN_APART_US < end) {
            self.windows.pop_front();
        }
    }

    /// The fastest a joint turned from `since` on, with the reading before it: each speed is
    /// worked out over the time since the last.
    fn fastest(&self, since: u64) -> Option<f64> {
        let first = self.speeds.partition_point(|(at, _)| *at < since);
        let readings = self.speeds.iter().skip(first.saturating_sub(1));
        readings.map(|(_, speed)| *speed).max_by(f64::total_cmp)
    }

    /// `sound`, told at `at_us`.
    pub fn heard(&mut self, sound: &SuddenSound, at_us: u64) {
        let began = at_us.saturating_sub(u64::from(sound.ago_ms) * 1_000);
        let mut heard = Heard {
            began,
            guesses: Vec::new(),
            joints: self.fastest(began),
        };
        for window in &self.windows {
            heard.add(window);
        }
        self.told.push_front(heard);
        self.told.truncate(WorldHeard::SUDDEN_MOST);
    }

    pub fn list(&self, now_us: u64) -> Vec<WorldSudden> {
        let ago = |heard: &Heard| now_us.saturating_sub(heard.began) / 1_000;
        let guesses = |heard: &Heard| {
            let told = heard.guesses.iter().map(|guess| WorldGuess {
                name: guess.name.clone(),
                sure_percent: (guess.score * 100.0).round() as u8,
            });
            told.filter(|guess| guess.sure_percent > 0).collect()
        };
        let kept = (self.told.iter()).filter(|heard| ago(heard) <= WorldHeard::SUDDEN_KEPT_MS);
        kept.map(|heard| WorldSudden {
            ms_ago: ago(heard),
            sounded_like: guesses(heard),
            my_joints_deg_s: heard.joints.map(|speed| speed.round() as u16),
        })
        .collect()
    }
}
