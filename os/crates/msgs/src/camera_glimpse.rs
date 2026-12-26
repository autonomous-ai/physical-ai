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
//! [`LEAST_SIDE`] to [`MOST_SIDE`] ([`LONGEST`] when not given). With
//! `"part": NAME` it is of one part of the picture alone, half as wide and half
//! as high, cut from the camera's own frame ([`Part`]). The answer is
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
/// well under it.
pub const MOST_BYTES: usize = 512 * 1024;
/// A frame older than this is no picture of now.
pub const FRESH: Duration = Duration::from_secs(2);
/// The refusal when there is no picture to give.
pub const NONE: &str = "no picture";

/// One part of the picture, half its width and half its height: what somebody leans in to see.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    pub name: &'static str,
    /// Where it begins, in quarters of the picture's width and height: 0, 1 or 2.
    pub quarters: [usize; 2],
}

impl Part {
    /// The nine, as somebody looking at the picture names them. Neighbours share half of what they
    /// show, so that a thing on the line between two is whole in one.
    pub const ALL: [Self; 9] = [
        Self::at("top left", [0, 0]),
        Self::at("top", [1, 0]),
        Self::at("top right", [2, 0]),
        Self::at("left", [0, 1]),
        Self::at("middle", [1, 1]),
        Self::at("right", [2, 1]),
        Self::at("bottom left", [0, 2]),
        Self::at("bottom", [1, 2]),
        Self::at("bottom right", [2, 2]),
    ];

    const fn at(name: &'static str, quarters: [usize; 2]) -> Self {
        Self { name, quarters }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.name == name)
    }

    /// Where it lies in a picture of this size: left, top, width and height.
    pub fn of(self, width: usize, height: usize) -> [usize; 4] {
        let [x, y] = self.quarters;
        [
            width * x / 4,
            height * y / 4,
            (width / 2).max(1),
            (height / 2).max(1),
        ]
    }
}

/// The longest side an ask names and the part it asks for, if one: [`LONGEST`] for `{}`, the number
/// for `{"longest": N}` within [`LEAST_SIDE`] to [`MOST_SIDE`]; anything else is refused (`None`).
pub fn asked(body: &serde_json::Value) -> Option<(u32, Option<Part>)> {
    let object = body.as_object()?;
    if object.keys().any(|key| key != "longest" && key != "part") {
        return None;
    }
    let longest = match object.get("longest") {
        None => LONGEST,
        Some(value) => (value.as_u64())
            .and_then(|side| u32::try_from(side).ok())
            .filter(|side| (LEAST_SIDE..=MOST_SIDE).contains(side))?,
    };
    let part = match object.get("part") {
        None => None,
        Some(name) => Some(Part::named(name.as_str()?)?),
    };
    Some((longest, part))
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
    fn an_ask_names_a_size_within_its_bounds_or_none_and_a_part_there_is_or_none() {
        for (ask, longest, part) in [
            (json!({}), LONGEST, None),
            (json!({"longest": 320}), 320, None),
            (json!({"longest": LEAST_SIDE}), LEAST_SIDE, None),
            (json!({"longest": MOST_SIDE}), MOST_SIDE, None),
            (json!({"part": "right"}), LONGEST, Part::named("right")),
            (
                json!({"longest": 320, "part": "top left"}),
                320,
                Some(Part::ALL[0]),
            ),
        ] {
            assert_eq!(asked(&ask), Some((longest, part)), "{ask}");
        }
        for refused in [
            json!({"longest": LEAST_SIDE - 1}),
            json!({"longest": MOST_SIDE + 1}),
            json!({"longest": "640"}),
            json!({"longest": 640, "more": 1}),
            json!({"other": 1}),
            json!({"part": "behind you"}),
            json!({"part": null}),
            json!([]),
            json!(null),
        ] {
            assert_eq!(asked(&refused), None, "{refused}");
        }
    }

    /// The nine cover the whole picture, and none goes past its sides, whatever its size.
    #[test]
    fn the_parts_cover_the_picture_and_stay_inside_it() {
        for (width, height) in [(1280, 960), (640, 480), (321, 239)] {
            let mut seen = vec![false; width * height];
            for part in Part::ALL {
                let [left, top, wide, high] = part.of(width, height);
                assert_eq!((wide, high), (width / 2, height / 2), "{}", part.name);
                assert!(left + wide <= width && top + high <= height, "{part:?}");
                for y in top..top + high {
                    seen[y * width + left..][..wide].fill(true);
                }
            }
            // Of an odd side one last row or column may be missing.
            let whole = |x: usize, y: usize| x < width / 2 * 2 - 1 && y < height / 2 * 2 - 1;
            let missed = (0..width * height)
                .filter(|at| whole(at % width, at / width) && !seen[*at])
                .count();
            assert_eq!(missed, 0, "{width} by {height}");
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
