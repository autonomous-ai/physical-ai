//! The startle (#2822): one glance at a sudden sound (`ears/sudden`). Its
//! move is the startle skill's own (`skills/startle/skill.toml`,
//! `[startle]`), read once when Expression starts; Expression still plays
//! it as a reflex, within its own tick, because a startle answers within
//! 200 ms or not at all. A catalogue's own sudden clip is never played
//! ([`crate::Catalogue::from_json_naming`] drops it): there is no other
//! startle than the skill's.
use crate::{Behaviour, Error, Keyframe, Trigger};
use pai_msgs::{ActFrom, ActRequest, ActionKind, Drawn, DrawnMove, DrawnPath, StepAction, Voice};
use serde::Deserialize;
use std::{fs::File, io::Read, path::Path};

/// The clip's name, as the engine reports it.
pub const NAME: &str = "glance at a sound";
/// Where the product installs the skill's file (`lamp-update`'s settings).
pub const INSTALLED: &str = "/var/lib/pai/skills/startle/skill.toml";
/// The most a skill's file may be.
pub const MOST_FILE_BYTES: u64 = 64 * 1024;

/// The skill's `[startle]`: the clip, but for what a startle always is (a
/// `sudden` trigger, never repeated, held or carried into another state).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Startle {
    pub weight: f64,
    pub delay_us: u64,
    pub cooldown_us: u64,
    pub stroke_us: u64,
    pub quiet_only: bool,
    pub stop_when_concentrating: bool,
    pub states: Vec<Voice>,
    pub keyframes: Vec<Keyframe>,
}

/// Its name in what the lamp did (`robot/outcome`).
pub const ASKED_AS: &str = "glance_at_sound";
/// Between two frames of the move as it is asked.
const STEP_MS: u16 = 50;

/// The glance, asked of `pai-act` as a move with its path: its script would begin too late.
pub fn ask(clip: &Behaviour, heard_us: u64, now_us: u64) -> ActRequest {
    let counts = |radians: f64| {
        (radians * clip.weight * pai_body::expression_in::COUNTS_A_RADIAN).round() as i16
    };
    let step_us = u64::from(STEP_MS) * 1_000;
    let lasts_us = clip.keyframes.last().map_or(0, |last| last.at_us);
    let frames = (0..=lasts_us.div_ceil(step_us))
        .map(|step| {
            let sample = clip.sample((step * step_us).min(lasts_us));
            let pose = sample.map(|(pose, _)| pose).unwrap_or_default();
            [
                pose.head_pitch,
                pose.head_roll,
                pose.base_yaw,
                pose.shoulder,
                pose.elbow,
            ]
            .map(counts)
        })
        .collect();
    ActRequest {
        id: format!("glance-{heard_us}"),
        at_us: now_us,
        cause: None,
        asked_by: None,
        from: ActFrom::Expression,
        action: StepAction {
            kind: ActionKind::Body,
            what: ASKED_AS.to_owned(),
            args: Default::default(),
            answers: None,
        },
        when: None,
        withheld: None,
        forgot_us: None,
        drawn: Some(Drawn::Move(DrawnMove {
            step_ms: STEP_MS,
            frames,
            hand_over_at_ms: None,
            path: DrawnPath::Straight,
            // A knock never stands a folded lamp up.
            as_it_is: true,
        })),
        said_us: None,
        task: None,
        work: None,
        piece: None,
        caller: None,
    }
}

impl Startle {
    /// The clip Expression plays, held to the bounds every sudden clip is.
    pub fn checked(&self) -> Result<Behaviour, Error> {
        let clip = Behaviour {
            name: NAME.into(),
            trigger: Trigger::Sudden,
            weight: self.weight,
            delay_us: self.delay_us,
            cooldown_us: self.cooldown_us,
            stroke_us: self.stroke_us,
            repeat: false,
            hold: false,
            quiet_only: self.quiet_only,
            stop_when_concentrating: self.stop_when_concentrating,
            states: self.states.clone(),
            continue_in: Vec::new(),
            keyframes: self.keyframes.clone(),
        };
        clip.check()?;
        Ok(clip)
    }
}

/// The skill file's other tables are pai-skills'; only `[startle]` is read.
#[derive(Deserialize)]
struct SkillFile {
    startle: Option<Startle>,
}

/// The startle clip from a skill file's text.
pub fn parse(text: &str) -> Result<Behaviour, Error> {
    let file: SkillFile =
        toml::from_str(text).map_err(|error| Error(format!("startle skill: {error}")))?;
    file.startle
        .ok_or_else(|| Error("startle skill: no [startle]".into()))?
        .checked()
}

/// The startle clip from the skill file at `path`, read within a bound.
pub fn read(path: &Path) -> Result<Behaviour, Error> {
    let mut text = String::new();
    File::open(path)
        .and_then(|file| file.take(MOST_FILE_BYTES + 1).read_to_string(&mut text))
        .map_err(|error| Error(format!("{}: {error}", path.display())))?;
    if text.len() as u64 > MOST_FILE_BYTES {
        return Err(Error(format!("{}: over 64 KiB", path.display())));
    }
    parse(&text)
}
