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
//! `headshake`, the conversation's own, take a level by these names too and
//! without one play as they always have.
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
    // Already contract names (0.39's eight): their v1 names take a `level` too, and without one play as
    // the conversation's nod and headshake always have (`AS_THEY_WERE`).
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

/// The moves that, with no `level`, play as they did before v1's names came: the conversation's small
/// nod and headshake (level 1), not their whole recording.
const AS_THEY_WERE: [&str; 2] = ["nod", "headshake"];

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

/// v1's move `name` at `level` (none: [`AS_RECORDED`]), under v1's name, so
/// its `robot/outcome` names the move as it was asked (`move.fear`, not the
/// clip's `move.scared`). None for any other name. Each made once and kept.
pub fn played(name: &str, level: Option<u8>) -> Option<&'static Clip> {
    let index = NAMES.iter().position(|(v1, _)| *v1 == name)?;
    let (v1, own) = NAMES[index];
    let clip = crate::clips::named(own).or_else(|| crate::clips::v1_only(own))?;
    let unset = if AS_THEY_WERE.contains(&v1) {
        1
    } else {
        AS_RECORDED
    };
    let level = crate::energy::taken(level.unwrap_or(unset));
    Some(MADE[index][usize::from(level) - 1].get_or_init(|| Clip {
        name: v1,
        ..*crate::energy::livelier(clip, level)
    }))
}

/// The dance `name` danced twice at `level` (contract 0.194), as one clip: the second laid over the
/// end of the first where the mood socket's repeat is ([`crate::blend::REPEAT_TAILS`]). None for a move
/// that has no such point. Each made once and kept.
pub fn twice(name: &str, level: Option<u8>) -> Option<&'static Clip> {
    static TWICE: [[OnceLock<Option<Clip>>; 5]; NAMES.len()] =
        [const { [const { OnceLock::new() }; 5] }; NAMES.len()];
    let index = NAMES.iter().position(|(v1, _)| *v1 == name)?;
    let once = played(name, level)?;
    let level = crate::energy::taken(level.unwrap_or(AS_RECORDED));
    TWICE[index][usize::from(level) - 1]
        .get_or_init(|| crate::blend::twice(once, NAMES[index].1, level))
        .as_ref()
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

    fn recording(name: &str) -> Option<Recording> {
        let text = std::fs::read_to_string(recordings().join(format!("{name}.json"))).ok()?;
        Some(serde_json::from_str(&text).unwrap_or_else(|error| panic!("{name}: {error}")))
    }

    /// Writes each recording's file from what the lamp plays by its name:
    /// `cargo test -p pai-body --lib write_the_recordings -- --ignored`.
    #[test]
    #[ignore = "writes os/acts/recordings"]
    fn write_the_recordings() {
        std::fs::create_dir_all(recordings()).unwrap();
        for (name, _) in NAMES {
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

    /// Each of the 28 is a file that holds, frame by frame, what the lamp plays by its name, and there
    /// is no other. Each has an act that plays it and says in one line of its own what it shows, but
    /// those of `WAITING`, which have none: their acts stay off the lamps until the body holds its own
    /// bound on every side.
    #[test]
    fn each_recording_is_a_file_of_what_the_lamp_plays_by_its_name() {
        const WAITING: [&str; 5] = [
            "excited",
            "greeting",
            "music_groove",
            "music_hiphop",
            "scanning",
        ];
        let mut lines = std::collections::BTreeSet::new();
        for (name, _) in NAMES {
            let file = recording(name).unwrap_or_else(|| panic!("{name}: no file"));
            let clip = played(name, None).unwrap();
            assert_eq!((file.name.as_str(), file.step_ms), (name, clip.step_ms));
            assert_eq!(file.frames, clip.frames, "{name}");
            let path = recordings().join(format!("../acts/{name}.py"));
            if WAITING.contains(&name) {
                assert!(!path.exists(), "{name}: its act waits");
                continue;
            }
            let act = std::fs::read_to_string(path)
                .unwrap_or_else(|error| panic!("{name}: no act: {error}"));
            assert!(
                act.starts_with(&format!("async def {name}(robot")),
                "{name}"
            );
            assert!(act.contains(&format!("robot.play({name:?}")), "{name}");
            let line = act.split("\"\"\"").nth(1).unwrap().trim().to_owned();
            assert!((10..=120).contains(&line.len()), "{name}: {line:?}");
            assert!(lines.insert(line.clone()), "{name}: {line:?} is another's");
        }
        assert_eq!(
            std::fs::read_dir(recordings()).unwrap().count(),
            NAMES.len()
        );
    }

    /// What the lamp plays by a name today it also takes as positions, from the recording's file, and
    /// the mood socket's stricter check takes three of them.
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
        for (name, _) in NAMES {
            let clip = sent.keep_positions(as_sent(name), straight).unwrap();
            assert_eq!(clip.path(), straight, "{name}");
            assert_eq!(clip.frames, played(name, None).unwrap().frames, "{name}");
            strict += usize::from(crate::moves::check(&as_sent(name)).is_ok());
        }
        assert_eq!(strict, 3);
        // Too far is still refused, and so is one the servos could not play in 20 s.
        let mut far = as_sent("nod");
        far.frames[10][3] = 361;
        let why = sent.keep_positions(far, straight).unwrap_err();
        assert!(why.contains("farther than 360"), "{why}");
        let mut long = as_sent("nod");
        long.frames = (0..=600)
            .map(|at| [0, 0, 0, if at % 2 == 1 { 300 } else { 0 }, 0])
            .collect();
        long.step_ms = 20;
        let why = sent.keep_positions(long, straight).unwrap_err();
        assert!(why.contains("would last 180000 ms"), "{why}");
    }

    /// A long dance is one clip: the first up to its point, then the second whole once the first has
    /// faded out under it, and back at nothing at its end.
    #[test]
    fn a_dance_asked_twice_is_one_clip_with_no_seam() {
        let named: Vec<_> = NAMES
            .iter()
            .filter(|(v1, _)| twice(v1, None).is_some())
            .map(|(v1, _)| *v1)
            .collect();
        assert_eq!(named, pai_msgs::BodyMoveRequest::TWICE);
        for name in named {
            for level in 1..=5 {
                let once = played(name, Some(level)).unwrap();
                let both = twice(name, Some(level)).unwrap();
                let second = both.frames.len() - once.frames.len();
                // The one that would hold the body for longer than an ask can.
                assert_eq!(second == 0, (name, level) == ("music_hype", 5));
                eprintln!(
                    "{name} {level}: {:.1} s once, {:.1} s twice",
                    once.duration_us() as f32 / 1e6,
                    both.duration_us() as f32 / 1e6
                );
                assert_eq!((both.name, both.step_ms), (name, once.step_ms));
                assert_eq!(
                    both.frames[..=second],
                    once.frames[..=second],
                    "{name} {level}"
                );
                let settled = 2_400 / usize::from(once.step_ms) + 1;
                assert_eq!(
                    both.frames[second + settled..],
                    once.frames[settled..],
                    "{name} {level}"
                );
            }
        }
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
            let unset = if AS_THEY_WERE.contains(&v1) { 1 } else { 5 };
            assert!(
                std::ptr::eq(played(v1, None).unwrap(), played(v1, Some(unset)).unwrap()),
                "{v1}"
            );
            assert_eq!(recorded.frames.first(), Some(&[0; 5]), "{v1}");
            assert_eq!(recorded.frames.last(), Some(&[0; 5]), "{v1}");
        }
        assert!(played("happy", None).is_none() && played("dance_rock", None).is_none());
    }

    /// The names are v1's own files' (core-loop-m2's opening lists them so).
    #[test]
    fn the_names_are_v1s_and_the_contracts() {
        for (v1, _) in NAMES {
            assert!(pai_msgs::BodyMoveRequest::NAMED.contains(&v1), "{v1}");
        }
    }

    /// v1's eight dances are all here, and from the stand no frame of any, at any level, is a pose
    /// where the CAD sweep has the head meet the lamp or the desk.
    #[test]
    fn the_eight_dances_stay_clear_of_the_lamp_and_the_desk() {
        const SLOT: [usize; 5] = [2, 3, 4, 1, 0];
        // The base, shoulder, elbow, head roll and head pitch a lamp stands at.
        const STAND: [f32; 5] = [2_048.0, 2_650.0, 2_600.0, 2_044.0, 1_772.0];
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
