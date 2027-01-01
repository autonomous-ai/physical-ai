//! `world/state`'s `signals.now` (contract 0.590): what parts of the lamp say of how things stand now that the world had not, each as its part said it, and
//! which parts have fallen silent. For programs alone: no model is told it and no skill is given it, as nothing of `signals` is.
use crate::{ActHolds, ActNow, BodyLease, BodyNow, GateMaySay, HearingWord, Invalid, Online};
use crate::{
    AirState, Light, SaidAt, SetupMeeting, SpeakerVolume, TaskStatus, VoiceCare, VoiceSaying,
    invalid,
};
use serde::{Deserialize, Serialize};

/// Each is absent until it was said, and once nobody says it any more: then its topic is in `silent`, and that it is absent is no "no".
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WorldNow {
    /// The topics the world listens to that nobody says any more, by the bus's own word, in the order of the alphabet: no program there that writes it,
    /// or nothing for twice as long as was promised. Also of one that nobody has said yet. What the world has from such a topic is as old as it is.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub silent: Vec<String>,
    /// Whether the lamp reaches the internet (`robot/online`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub online: Option<SaidAt<Online>>,
    /// Which start of the eyes the passing ids of faces are of: another one counts from one again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub eyes_run: Option<String>,
    /// Whether it is paused (`robot/pause`): so until it is resumed, whoever is silent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<bool>,
    /// What has the head, the voice and the skills, and what waits for them (`act/now`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acts: Option<SaidAt<ActNow>>,
    /// The asks that the lamp's work has (`act/holds/tasks`): kept while that part is gone, as the bus keeps it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tasks_hold: Option<ActHolds>,
    /// How the lamp's agents were last found, whole (`tasks/status`): which of the work runs, which has settled, and what nobody could read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agents: Option<TaskStatus>,
    /// The skills that are off, rest, wait for the camera or have run, by name (`skills/brief`): one that isn't named is on and hasn't run. Absent while
    /// nobody can say it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skills: Option<std::collections::BTreeMap<String, crate::SkillNow>>,
    /// How loud the lamp is set (`speaker/volume`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<SpeakerVolume>,
    /// Who has the body (`body/lease`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease: Option<SaidAt<BodyLease>>,
    /// What its head and arm play, and whether it stands up or folds (`body/now`, contract 0.604).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<SaidAt<BodyNow>>,
    /// What the lamp may say (`gate/may_say`). Absent is nothing at all, and never everything. Whoever speaks takes it from the gate itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub may_say: Option<GateMaySay>,
    /// The voice's care line and its hold (`voice/care`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub care: Option<VoiceCare>,
    /// The newest pieces of what the voice says (`voice/saying`), the oldest first, [`Self::PIECES_KEPT`] at most. One of a private read has no words here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saying: Vec<VoiceSaying>,
    /// The newest readings of a sound that may have been a stop (`hearing/word`), the oldest first, as many at most.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<SaidAt<HearingWord>>,
    /// Where the head was last sent, and when, by whoever turns it to what the lamp attends to (`body/gaze_command`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head_sent: Option<HeadSent>,
    /// The light a person set last, as the ring keeps it (`light/state`), also while a feeling, a skill or the lamp itself has the ring: `self.light` is
    /// what has it now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_kept: Option<SaidAt<Light>>,
    /// What the ring itself shows, by its own write (`light/drawn`), also where a computer or a sign lies over the light.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light_drawn: Option<SaidAt<Light>>,
    /// When somebody last asked for the most light, on the wall clock (`light/show`'s `more_at_ms`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub most_light_asked_ms: Option<u64>,
    /// What the lamp has met of its first start, also once that is all of it (`setup/meeting`); `self.meeting` has it only until then. Absent on a lamp
    /// from before there was such a thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting: Option<SetupMeeting>,
    /// The newest reading of the air, whole (`air/state`): `air` is what is told of it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub air: Option<SaidAt<AirState>>,
    /// Whether the lamp sleeps, by who moves its face (`expression/state`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub asleep: Option<bool>,
    /// The newest picture the eyes have looked at, by where to get it and never the picture itself. Who may have it says who gives it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PictureAt>,
    /// Which part of the room ([`crate::RoomKnown`]) it looked at last, and when: with a look that found nothing the room itself stays as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<crate::LookedLast>,
    /// Whether the camera's aim turns, and since when it is so (`body/joint_states`, [`crate::head_settle`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<Moving>,
    /// Whether the arm moves so that somebody in the room sees it: a joint stands elsewhere than within the last second, by as much as makes a move of the
    /// head. How it breathes is under that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arm: Option<Moving>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureAt {
    /// When it was taken.
    pub at_us: u64,
    /// The call that gives the newest one ([`crate::camera_glimpse`]), to the programs that it names itself.
    pub call: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeadSent {
    pub at_us: u64,
    /// The number of the thinking's look it was sent for, where it was for a thing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Moving {
    pub moves: bool,
    /// Since when it moves, or stands.
    pub since_us: u64,
}

impl WorldNow {
    /// Many more than come between two words of the world: whoever follows `world/state` misses none.
    pub const PIECES_KEPT: usize = 16;

    /// The same without when each was said last: that a part says the same again, as most do each second, is no change of the world. The world is said
    /// each second too, so none of these is ever older than that.
    pub fn without_when_said(&self) -> Self {
        let mut now = self.clone();
        let said = [
            now.online.as_mut().map(|one| &mut one.at_us),
            now.acts.as_mut().map(|one| &mut one.at_us),
            now.lease.as_mut().map(|one| &mut one.at_us),
            now.body.as_mut().map(|one| &mut one.at_us),
            now.care.as_mut().map(|one| &mut one.at_us),
            now.air.as_mut().map(|one| &mut one.at_us),
            now.light_kept.as_mut().map(|one| &mut one.at_us),
            now.light_drawn.as_mut().map(|one| &mut one.at_us),
            // The head is sent anew with each look of the eyes, mostly to the same.
            now.head_sent.as_mut().map(|one| &mut one.at_us),
            now.room.as_mut().map(|one| &mut one.looked_us),
            // The eyes' clock alone is no news.
            now.picture.as_mut().map(|one| &mut one.at_us),
        ];
        for at_us in said.into_iter().flatten() {
            *at_us = 0;
        }
        now
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.silent.windows(2).any(|two| two[0] >= two[1]) {
            return invalid("now.silent names each topic once, in order".into());
        }
        if self.saying.len() > Self::PIECES_KEPT || self.words.len() > Self::PIECES_KEPT {
            return invalid(format!("now: at most {} pieces", Self::PIECES_KEPT));
        }
        if (self.saying.iter()).any(|piece| piece.private_read && !piece.words.is_empty()) {
            return invalid("now.saying has no word of a private read".into());
        }
        (self.online.as_ref()).map_or(Ok(()), |one| one.it.check())?;
        (self.acts.as_ref()).map_or(Ok(()), |one| one.it.check())?;
        (self.lease.as_ref()).map_or(Ok(()), |one| one.it.check())?;
        (self.body.as_ref()).map_or(Ok(()), |one| one.it.check())?;
        (self.may_say.as_ref()).map_or(Ok(()), GateMaySay::check)?;
        (self.care.as_ref()).map_or(Ok(()), VoiceCare::check)?;
        (self.words.iter()).try_for_each(|word| word.it.check())
    }
}
