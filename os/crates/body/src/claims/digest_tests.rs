//! `BodyMoveRequest::DIGESTS` is what lamps compare before they do a move together: it must be
//! what this body takes for the name.

use super::built_in;
use pai_msgs::BodyMoveRequest;
use sha2::{Digest, Sha256};

/// Names with no frames of their own: the move is made from the pose the lamp is in.
const NO_CLIP: [&str; 9] = [
    BodyMoveRequest::STAND,
    BodyMoveRequest::FOLD,
    BodyMoveRequest::SHIFT,
    "look_at_face",
    "aim_desk",
    "aim_user",
    "aim_wall",
    "aim_left",
    "aim_right",
];

#[test]
fn the_digests_are_of_the_clips_this_body_plays() {
    let played: Vec<(&str, String)> = BodyMoveRequest::NAMED
        .into_iter()
        .filter(|name| !NO_CLIP.contains(name))
        .map(|name| {
            // `peek` and `tilt` take each side in turn: one side stands for both.
            let clip = crate::curious::one_side(name)
                .or_else(|| built_in(name, None))
                .unwrap_or_else(|| panic!("{name}: no clip"));
            let mut hash = Sha256::new();
            hash.update(clip.step_ms.to_le_bytes());
            for count in clip.frames.iter().flatten() {
                hash.update(count.to_le_bytes());
            }
            let short: String = hash.finalize()[..4]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            (name, short)
        })
        .collect();
    let table: Vec<(&str, String)> = BodyMoveRequest::DIGESTS
        .iter()
        .map(|(name, digest)| (*name, (*digest).to_owned()))
        .collect();
    let now: String = played
        .iter()
        .map(|(name, digest)| format!("        (\"{name}\", \"{digest}\"),\n"))
        .collect();
    assert!(
        played == table,
        "{} moves; put this in BodyMoveRequest::DIGESTS:\n{now}",
        played.len()
    );
}
