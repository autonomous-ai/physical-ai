//! `camera/glimpse` (the PM's 15:15 and 15:17 on #12464, the product owner's
//! "stream images directly to Qwen 4 every few seconds"): the camera's newest
//! picture, small, for the stream to show its model, and for an agent at its
//! work that asks what the lamp sees (`see`, `crate::robot_tools`). A private
//! call (`docs/bus.md`, "Private calls"): `pai-eyes` serves it, `pai-thought`,
//! the agents' door, `pai-control`, and the talk, `pai-mind`, alone may ask ([`CALLERS`]), and each
//! takes the answer only from the eyes ([`SERVER`]), as the kernel names each
//! sender. The eyes judge every ask alike, whoever's it is. The picture goes as the
//! reply's attachment, a sealed memory file to that one caller: never on a
//! topic, so no other part of the lamp, no recording and nothing that carries
//! the bus off the lamp ever has it.
//!
//! The ask is `{}` or `{"longest": N}`, the picture's longest side in pixels,
//! [`LEAST_SIDE`] to [`MOST_SIDE`] ([`LONGEST`] when not given). The answer is
//! [`Glimpse`], with the JPEG attached. With no picture to give (the camera
//! shut, or its newest frame older than [`FRESH`]) the call is refused
//! [`NONE`]: the stream shows nothing then, and says nothing of a picture;
//! the agent is told `no_picture`.
use pai_bus::Writer;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The service's name on the bus.
pub const SERVICE: &str = "camera/glimpse";
/// Its message type.
pub const TYPE: &str = "pai_msgs/CameraGlimpse";
/// `pai-thought`, run as root: the stream.
pub const STREAM: Writer = Writer::new("pai-thought.service", "root");
/// Who may ask: the stream; `pai-control`, for an agent; and `pai-mind`, for the talk's own `see`.
pub const CALLERS: &[Writer] = &[
    STREAM,
    Writer::new("pai-control.service", "pai"),
    Writer::new("pai-mind.service", "pai"),
];
/// `pai-eyes`, run as `pai`: the only server whose answers the stream takes.
pub const SERVER: &[Writer] = &[Writer::new("pai-eyes.service", "pai")];
/// The longest side when the ask names none: small, as the PM asked, and
/// still enough to tell a mug from a phone across a desk.
pub const LONGEST: u32 = 640;
/// The least and most an ask may name.
pub const LEAST_SIDE: u32 = 160;
pub const MOST_SIDE: u32 = 1280;
/// The most bytes an attached picture may have: a JPEG at [`MOST_SIDE`] is
/// under it whatever it shows. Of a desk it had up to 415 KB; of a dark room
/// with a sensor's noise it would be 700, of nothing but noise 1,200.
pub const MOST_BYTES: usize = 2 << 20;
/// A frame older than this is no picture of now.
pub const FRESH: Duration = Duration::from_secs(2);
/// The refusal when there is no picture to give.
pub const NONE: &str = "no picture";

/// The longest side an ask names: [`LONGEST`] for `{}`, the number for
/// `{"longest": N}` within [`LEAST_SIDE`] to [`MOST_SIDE`]; anything else is
/// refused (`None`).
pub fn longest_asked(body: &serde_json::Value) -> Option<u32> {
    let object = body.as_object()?;
    match object.get("longest") {
        None if object.is_empty() => Some(LONGEST),
        Some(value) if object.len() == 1 => value
            .as_u64()
            .and_then(|side| u32::try_from(side).ok())
            .filter(|side| (LEAST_SIDE..=MOST_SIDE).contains(side)),
        _ => None,
    }
}

/// What the answer says of its attached picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Glimpse {
    /// The picture's size in pixels.
    pub width: u32,
    pub height: u32,
    /// When the frame was captured, on the host's monotonic clock.
    pub at_us: u64,
    /// The same moment in Unix milliseconds.
    pub at_unix_ms: u64,
    /// For the stream: how much of the picture changed since the one given it just before, in
    /// percent of its area; left out when there was none within [`FRESH`]. The lamp's own turning head changes
    /// it too. The number is what the eyes measured; what counts as something moving is the
    /// asker's to say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub changed_pct: Option<u8>,
}

impl Glimpse {
    /// Whether the answer is one a caller may show: a size within the most
    /// an ask may name.
    pub fn check(&self) -> bool {
        (1..=MOST_SIDE).contains(&self.width)
            && (1..=MOST_SIDE).contains(&self.height)
            && self.changed_pct.is_none_or(|pct| pct <= 100)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_ask_names_a_size_within_its_bounds_or_none() {
        assert_eq!(longest_asked(&json!({})), Some(LONGEST));
        assert_eq!(longest_asked(&json!({"longest": 320})), Some(320));
        assert_eq!(
            longest_asked(&json!({"longest": LEAST_SIDE})),
            Some(LEAST_SIDE)
        );
        assert_eq!(
            longest_asked(&json!({"longest": MOST_SIDE})),
            Some(MOST_SIDE)
        );
        for refused in [
            json!({"longest": LEAST_SIDE - 1}),
            json!({"longest": MOST_SIDE + 1}),
            json!({"longest": "640"}),
            json!({"longest": 640, "more": 1}),
            json!({"other": 1}),
            json!([]),
            json!(null),
        ] {
            assert_eq!(longest_asked(&refused), None, "{refused}");
        }
    }

    #[test]
    fn the_answer_says_its_size_and_times() {
        let glimpse = Glimpse {
            width: 640,
            height: 360,
            at_us: 7,
            at_unix_ms: 1_766_000_000_000,
            changed_pct: None,
        };
        assert_eq!(
            serde_json::to_value(&glimpse).unwrap(),
            json!({"width": 640, "height": 360, "at_us": 7, "at_unix_ms": 1_766_000_000_000u64})
        );
        assert!(glimpse.check());
        assert!(
            !Glimpse {
                width: 0,
                ..glimpse.clone()
            }
            .check()
        );
        assert!(
            !Glimpse {
                height: MOST_SIDE + 1,
                ..glimpse
            }
            .check()
        );
    }
}
