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
//! Not here: `idle`, which is the body's own shift at rest (`crate::idle`),
//! played by itself between things, never asked; `goodbye`, `playful` and
//! `thinking_deep`, which the generator never took (`thinking` is drawn); and
//! the eight music dances, which are `skills/music-sway`'s.

use crate::clips::Clip;
use std::sync::OnceLock;

/// Each v1 name, and the body's clip cut from that recording.
pub const NAMES: [(&str, &str); 15] = [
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
];

/// The level a v1 move plays at when its asker names none: as recorded.
pub const AS_RECORDED: u8 = 5;

/// v1's move `name` at `level` (none: [`AS_RECORDED`]), under v1's name, so
/// its `robot/outcome` names the move as it was asked (`move.fear`, not the
/// clip's `move.scared`). None for any other name. Each made once and kept.
pub fn played(name: &str, level: Option<u8>) -> Option<&'static Clip> {
    static MADE: [[OnceLock<Clip>; 5]; NAMES.len()] =
        [const { [const { OnceLock::new() }; 5] }; NAMES.len()];
    let index = NAMES.iter().position(|(v1, _)| *v1 == name)?;
    let (v1, own) = NAMES[index];
    let clip = crate::clips::named(own)?;
    let level = crate::energy::taken(level.unwrap_or(AS_RECORDED));
    Some(MADE[index][usize::from(level) - 1].get_or_init(|| Clip {
        name: v1,
        ..*crate::energy::livelier(clip, level)
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_v1_name_is_a_clip_cut_from_its_own_recording() {
        for (v1, own) in NAMES {
            let clip = crate::clips::named(own).unwrap_or_else(|| panic!("{v1}: no clip {own}"));
            assert_eq!(clip.name, own);
            // Level 1 is the clip as cut; no level is v1's own pace and size;
            // each under v1's name.
            let cut = played(v1, Some(1)).unwrap();
            assert_eq!(
                (cut.name, cut.step_ms, cut.frames),
                (v1, clip.step_ms, clip.frames)
            );
            let recorded = played(v1, None).unwrap();
            let five = crate::energy::livelier(clip, 5);
            assert_eq!(
                (recorded.name, recorded.step_ms, recorded.frames),
                (v1, five.step_ms, five.frames)
            );
            assert!(std::ptr::eq(recorded, played(v1, Some(5)).unwrap()), "{v1}");
            assert_eq!(recorded.frames.first(), Some(&[0; 5]), "{v1}");
            assert_eq!(recorded.frames.last(), Some(&[0; 5]), "{v1}");
        }
        assert!(played("happy", None).is_none() && played("music_rock", None).is_none());
    }

    /// The names are v1's own files' (core-loop-m2's opening lists them so).
    #[test]
    fn the_names_are_v1s_and_the_contracts() {
        for (v1, _) in NAMES {
            assert!(pai_msgs::BodyMoveRequest::NAMED.contains(&v1), "{v1}");
        }
    }
}
