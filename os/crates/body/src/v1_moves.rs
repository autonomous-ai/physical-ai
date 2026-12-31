//! v1's recorded moves by their v1 names (piece Q, the PM's 12:28 and 12:32 on
//! #12464, contract 0.65): the brain asks `body/move` for `happy_wiggle` or
//! `sad` as v1 named its recordings (`hal/recordings/NAME.csv` on `v1`), and
//! the body plays its own clip cut from that recording ([`crate::clips`],
//! generated from the same files), at the level the asker chose. With no
//! level it is level 5: the whole recording at about v1's own swing and pace
//! (`crate::energy::livelier`, #8153: "level 5 is almost V1"), so an excited
//! move is quick and big and a sleepy one slow, as recorded. The body holds
//! it to the servo's speed, its reach and V1's anti-tip rule as it plays, as
//! it does every clip.
//!
//! `goodbye` and `playful` are cut from their recordings as the others are but
//! kept out of the mood socket's gestures (`clips::V1_ONLY`); `nod` and
//! `headshake`, the conversation's own, play as recorded by these names too
//! (the product owner, 26 Dec).
//!
//! `idle` is asked by name too (contract 0.86, the calm feeling's move). The
//! body also shifts by it by itself at rest (`crate::idle`): the asked one is
//! told apart by which clip it is ([`is_asked_idle`]), never by its name.
//!
//! The eight music dances play by v1's file names, `music_chill` to
//! `music_waltz`. Five are the mood socket's `dance_…` clips; `classical`,
//! `hiphop` and `rock` are cut for these names alone (`clips::V1_ONLY`).
//!
//! Not here: `thinking_deep`, whose recording holds every joint still for
//! 15 s.

use crate::clips::Clip;
use std::sync::OnceLock;

/// Each v1 name, and the body's clip cut from that recording.
pub const NAMES: [(&str, &str); 28] = [
    ("acknowledge", "acknowledge"),
    ("confused", "confused"),
    ("curious", "curious"),
    ("excited", "excited"),
    ("fear", "scared"),
    ("greeting", "greeting"),
    ("happy_wiggle", "happy"),
    ("laugh", "laugh"),
    ("listening", "listening"),
    ("sad", "caring"),
    ("scanning", "scanning"),
    ("shock", "surprised"),
    ("shy", "shy"),
    ("sleepy", "sleepy"),
    ("stretching", "stretching"),
    // Played only by these names (`clips::V1_ONLY`), never a mood-socket gesture (the PM's 14:05 backlog).
    ("goodbye", "goodbye"),
    ("playful", "playful"),
    // Already contract names (0.39's eight).
    ("nod", "nod"),
    ("headshake", "headshake"),
    // The calm feeling's move (contract 0.86). The body's own shift at rest is cut from the same
    // recording under the same name; asked for, it is a move like the others ([`is_asked_idle`]).
    ("idle", "idle"),
    // v1's eight dances, by its files' names. The five cut for the mood socket are `dance_…` there.
    ("music_chill", "dance_chill"),
    ("music_classical", "dance_classical"),
    ("music_groove", "dance_groove"),
    ("music_hiphop", "dance_hiphop"),
    ("music_hype", "dance_hype"),
    ("music_jazz", "dance_jazz"),
    ("music_rock", "dance_rock"),
    ("music_waltz", "dance_waltz"),
];

/// The level a v1 move plays at when its asker names none: as recorded.
pub const AS_RECORDED: u8 = 5;

/// Each move at each level, made once and kept.
static MADE: [[OnceLock<Clip>; 5]; NAMES.len()] =
    [const { [const { OnceLock::new() }; 5] }; NAMES.len()];

/// Whether `clip` is v1's `idle` as somebody asked for it ([`played`]), and not the body's own shift at
/// rest of the same name, which is told to nobody and gives way to anything.
pub fn is_asked_idle(clip: &Clip) -> bool {
    clip.name == "idle"
        && MADE
            .iter()
            .flatten()
            .filter_map(OnceLock::get)
            .any(|made| std::ptr::eq(made, clip))
}

/// Whether `clip` is a recording. One that was sent says so itself, whatever it is called
/// (`drawn.path`, contract 0.197): that is how an act plays V1's. One the body came with is known by its
/// name, as each size and pace it plays it at is a clip of its own.
pub fn is_recording(clip: &Clip) -> bool {
    if let Some(path) = crate::moves::path_of(clip) {
        return path == crate::clips::Path::Straight;
    }
    let v1s = NAMES.iter().map(|(v1, _)| *v1);
    let own = crate::clips::ALL.iter().chain(&crate::clips::V1_ONLY);
    v1s.chain(own.map(|own| own.name))
        .any(|name| name == clip.name)
}

/// v1's move `name` at `level` (none: [`AS_RECORDED`]), under v1's name, so
/// its `act/progress` names the move as it was asked (`move.fear`, not the
/// clip's `move.scared`). None for any other name. Each made once and kept.
pub fn played(name: &str, level: Option<u8>) -> Option<&'static Clip> {
    let index = NAMES.iter().position(|(v1, _)| *v1 == name)?;
    let (v1, own) = NAMES[index];
    let clip = crate::clips::named(own).or_else(|| crate::clips::v1_only(own))?;
    let level = crate::energy::taken(level.unwrap_or(AS_RECORDED));
    Some(MADE[index][usize::from(level) - 1].get_or_init(|| Clip {
        name: v1,
        ..*crate::energy::livelier(clip, level)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A recording as a file of the acts' library (`os/acts/recordings`), as a skill's own
    /// move file is. What it shows is said in its act (`os/acts/acts`).
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Recording {
        name: String,
        step_ms: u16,
        frames: Vec<[i16; 5]>,
    }

    fn recordings() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/recordings")
    }

    /// The names whose files `tools/as_drawn.py` makes from the designer's recordings, frame by frame, at
    /// the size and pace they have there (the product owner, 26 Dec): not what `body/move` plays by the name.
    const AS_DRAWN: [&str; 4] = ["nod", "headshake", "confused", "laugh"];

    /// Recordings no act plays: the acts of their names are drawn by hand, and so is `sway`, which played `idle`.
    /// `body/move` still has them by name.
    const NO_ACT: [&str; 17] = [
        "acknowledge",
        "curious",
        "greeting",
        "happy_wiggle",
        "headshake",
        "idle",
        "laugh",
        "listening",
        "music_groove",
        "music_hiphop",
        "music_hype",
        "music_jazz",
        "music_rock",
        "music_waltz",
        "sad",
        "shock",
        "shy",
    ];

    /// Drawn harder on the shoulder's motor than it may give for long, each in a jerk of a step or two (28 Dec, #13006):
    /// whether they are drawn anew is the product owner's to say.
    const HARD: [&str; 8] = [
        "music_hiphop",
        "music_groove",
        "music_hype",
        "excited",
        "laugh",
        "greeting",
        "sad",
        "scanning",
    ];

    /// The stand, by servo: base, shoulder, elbow, roll, pitch.
    const STAND: [f32; 5] = [2_048.0, 2_650.0, 2_600.0, 2_044.0, 1_772.0];

    /// The names an act plays as recorded.
    fn kept() -> Vec<&'static str> {
        let names = NAMES.iter().map(|(name, _)| *name);
        names.filter(|name| recording(name).is_some()).collect()
    }

    fn recording(name: &str) -> Option<Recording> {
        let text = std::fs::read_to_string(recordings().join(format!("{name}.json"))).ok()?;
        Some(serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}")))
    }

    /// Writes again each recording's file there is, from what the lamp plays by its name:
    /// `cargo test -p pai-body --lib write_the_recordings -- --ignored`.
    #[test]
    #[ignore = "writes os/acts/recordings"]
    fn write_the_recordings() {
        for name in kept().into_iter().filter(|name| !AS_DRAWN.contains(name)) {
            let clip = played(name, None).unwrap();
            let rows: Vec<_> = clip
                .frames
                .iter()
                .map(|frame| serde_json::to_string(frame).unwrap())
                .collect();
            let text = format!(
                "{{\"name\": {name:?},\n\"step_ms\": {},\n\"frames\": [\n{}\n]}}\n",
                clip.step_ms,
                rows.join(",\n")
            );
            std::fs::write(recordings().join(format!("{name}.json")), text).unwrap();
        }
    }

    /// Each file holds, frame by frame, what the lamp plays by its name (but [`AS_DRAWN`]), and none is of
    /// another name.
    /// Each has an act that plays it (but [`NO_ACT`]) and says in one line of its own what it shows.
    #[test]
    fn each_recording_is_a_file_of_what_the_lamp_plays_by_its_name() {
        let mut lines = std::collections::BTreeSet::new();
        for name in kept() {
            let file = recording(name).unwrap();
            let clip = played(name, None).unwrap();
            assert_eq!(file.name, name);
            let as_played = file.step_ms == clip.step_ms && file.frames == clip.frames;
            assert_ne!(as_played, AS_DRAWN.contains(&name), "{name}");
            // The act has the name of what it shows, which need not be its recording's.
            let plays = format!("robot.play({name:?}");
            let found = std::fs::read_dir(recordings().join("../acts"))
                .unwrap()
                .map(|file| file.unwrap().path())
                .filter(|path| path.extension().is_some_and(|end| end == "py"))
                .map(|path| {
                    let called = path.file_stem().unwrap().to_str().unwrap().to_owned();
                    (called, std::fs::read_to_string(path).unwrap())
                })
                .find(|(_, act)| act.contains(&plays));
            assert_eq!(found.is_none(), NO_ACT.contains(&name), "{name}");
            let Some((called, act)) = found else { continue };
            // Its sound, if it has one, stands above it (`VOICE`, contract 0.221).
            let begins = format!("async def {called}(robot");
            assert!(act.lines().any(|line| line.starts_with(&begins)), "{name}");
            let line = act.split("\"\"\"").nth(1).unwrap().trim().to_owned();
            assert!((10..=120).contains(&line.len()), "{name}: {line:?}");
            assert!(lines.insert(line.clone()), "{name}: {line:?} is another's");
        }
        assert_eq!(
            std::fs::read_dir(recordings()).unwrap().count(),
            kept().len()
        );
    }

    /// What a recording asks of the shoulder's motor as it is played from the stand is no more than it may give for long,
    /// 0.98 N m, but for the [`HARD`] ones; and one of those that is mended leaves the list. Worked out from the CAD's
    /// masses, not weighed. `shy` is the nearest under it, at 0.9799: another stand or another mass puts it over.
    #[test]
    fn no_recording_but_the_hard_ones_works_the_shoulder_past_its_rating() {
        const RATED_NM: f64 = 0.98;
        const SHOULDER: usize = 1;
        let pose = [STAND[4], STAND[3], STAND[0], STAND[1], STAND[2]].map(|count| count as u16);
        for name in kept() {
            let file = recording(name).unwrap();
            // A step too quick for a servo, 1,000 counts a second, takes longer, as the body plays it.
            let step = |frame: usize| {
                let (from, to) = (file.frames[frame], file.frames[frame + 1]);
                let furthest = from
                    .iter()
                    .zip(to)
                    .map(|(from, to)| from.abs_diff(to))
                    .max();
                (u64::from(file.step_ms) * 1_000).max(u64::from(furthest.unwrap_or(0)) * 1_000)
            };
            let moving = crate::cog::worst_moving(pose, &file.frames, step).unwrap();
            let load = moving.load_nm[SHOULDER];
            assert_eq!(
                load > RATED_NM,
                HARD.contains(&name),
                "{name}: {load:.3} N m"
            );
        }
    }

    /// What the lamp plays by a name today it also takes as positions, from the recording's file, and
    /// the mood socket's stricter check takes five of them.
    #[test]
    fn the_body_takes_every_recording_sent_to_it_as_positions() {
        let as_sent = |name: &str| {
            let file = recording(name).unwrap();
            crate::moves::Move {
                // Never by a name of the body's own: `nod` is one.
                name: format!("act-{}", name.replace('_', "-")),
                step_ms: file.step_ms,
                frames: file.frames,
                hand_over_at_ms: None,
            }
        };
        let straight = pai_msgs::DrawnPath::Straight;
        let mut sent = crate::moves::Sent::within(250);
        let mut strict = 0;
        for name in kept() {
            let clip = sent.keep_positions(as_sent(name), straight, false).unwrap();
            assert_eq!(clip.path(), straight, "{name}");
            assert_eq!(clip.frames, recording(name).unwrap().frames, "{name}");
            strict += usize::from(crate::moves::check(&as_sent(name)).is_ok());
        }
        assert_eq!(strict, 5);
        // Too far is still refused, and so is one the servos could not play in 20 s.
        let mut far = as_sent("nod");
        far.frames[10][3] = 361;
        let why = sent.keep_positions(far, straight, false).unwrap_err();
        assert!(why.contains("farther than 360"), "{why}");
        let mut long = as_sent("nod");
        long.frames = (0..=600)
            .map(|at| [0, 0, 0, if at % 2 == 1 { 300 } else { 0 }, 0])
            .collect();
        long.step_ms = 20;
        let why = sent.keep_positions(long, straight, false).unwrap_err();
        assert!(why.contains("would last 180000 ms"), "{why}");
    }

    #[test]
    fn every_v1_name_is_a_clip_cut_from_its_own_recording() {
        for (v1, own) in NAMES {
            let clip = crate::clips::named(own)
                .or_else(|| crate::clips::v1_only(own))
                .unwrap_or_else(|| panic!("{v1}: no clip {own}"));
            assert_eq!(clip.name, own);
            // Level 1 is the clip as cut; no level is v1's own pace and size;
            // each under v1's name.
            let cut = played(v1, Some(1)).unwrap();
            assert_eq!(
                (cut.name, cut.step_ms, cut.frames),
                (v1, clip.step_ms, clip.frames)
            );
            let recorded = played(v1, Some(5)).unwrap();
            let five = crate::energy::livelier(clip, 5);
            assert_eq!(
                (recorded.name, recorded.step_ms, recorded.frames),
                (v1, five.step_ms, five.frames)
            );
            assert!(std::ptr::eq(played(v1, None).unwrap(), recorded), "{v1}");
            assert_eq!(recorded.frames.first(), Some(&[0; 5]), "{v1}");
            assert_eq!(recorded.frames.last(), Some(&[0; 5]), "{v1}");
        }
        assert!(played("happy", None).is_none() && played("dance_rock", None).is_none());
    }

    /// A skill's gesture and a feeling are asked as these acts, so each has its file but the body's own shift.
    #[test]
    fn each_name_has_its_act() {
        let acts = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../acts/acts");
        for (v1, _) in NAMES {
            let there = acts.join(format!("{v1}.py")).is_file();
            assert_eq!(there, v1 != "idle", "{v1}");
        }
    }

    /// v1's eight dances are all here, and from the stand no frame of any, at any level, is a pose
    /// where the CAD sweep has the head meet the lamp or the desk.
    #[test]
    fn the_eight_dances_stay_clear_of_the_lamp_and_the_desk() {
        const SLOT: [usize; 5] = [2, 3, 4, 1, 0];
        // The base, shoulder, elbow, head roll and head pitch a lamp stands at.
        let dances: Vec<&str> = NAMES
            .iter()
            .map(|(v1, _)| *v1)
            .filter(|v1| v1.starts_with("music_"))
            .collect();
        assert_eq!(dances.len(), 8, "{dances:?}");
        let mut met = Vec::new();
        for name in dances {
            for level in 1..=5 {
                let clip = played(name, Some(level)).unwrap();
                for (index, frame) in clip.frames.iter().enumerate() {
                    let at =
                        std::array::from_fn(|joint| STAND[joint] + f32::from(frame[SLOT[joint]]));
                    let judged = crate::collide::judge(at);
                    if judged != crate::collide::Sweep::Clear {
                        met.push((name, level, index, judged));
                    }
                }
            }
        }
        assert!(
            met.is_empty(),
            "{} frames: {:?}",
            met.len(),
            &met[..met.len().min(6)]
        );
    }
}
