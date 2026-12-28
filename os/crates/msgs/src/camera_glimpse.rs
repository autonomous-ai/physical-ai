//! `camera/glimpse` (the PM's 15:15 and 15:17 on #12464, the product owner's
//! "stream images directly to Qwen 4 every few seconds"): the camera's newest
//! picture, small, for the stream to show its model, and for an agent at its
//! work that asks what the lamp sees (`see`, `crate::robot_tools`). A private
//! call (`docs/bus.md`, "Private calls"): `pai-eyes` serves it, `pai-thought`,
//! the agents' door, `pai-control`, and the talk, `pai-mind`, alone may ask ([`CALLERS`]), and each
//! takes the answer only from the eyes ([`SERVER`]), as the kernel names each
//! sender. The eyes judge every ask by the camera's permission, and by the yes to being watched unless
//! the talk asks because a person just did ([`GlimpseAsk::they_asked`]). The picture goes as the
//! reply's attachment, a sealed memory file to that one caller: never on a
//! topic, so no other part of the lamp, no recording and nothing that carries
//! the bus off the lamp ever has it.
//!
//! The ask is `{}` or `{"longest": N}`, the picture's longest side in pixels,
//! [`LEAST_SIDE`] to [`MOST_SIDE`] ([`LONGEST`] when not given), for the same picture in a second size
//! `larger`, and for the talk `they_asked`. The answer is
//! [`Glimpse`], with the JPEG attached, and the larger one behind it. With no picture to give (the camera
//! shut, or its newest frame older than [`FRESH`]) the call is refused
//! [`NONE`]: the stream shows nothing then, and says nothing of a picture;
//! the agent is told `no_picture`.
use crate::head_settle::Pose;
use pai_bus::Writer;
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The service's name on the bus.
pub const SERVICE: &str = "camera/glimpse";
/// Its message type.
pub const TYPE: &str = "pai_msgs/CameraGlimpse";
/// `pai-thought`, run as root: the stream.
pub const STREAM: Writer = Writer::new("pai-thought.service", "root");
/// `pai-mind`, run as `pai`: the talk's own `see`.
pub const TALK: Writer = Writer::new("pai-mind.service", "pai");
/// Who may ask: the stream; `pai-control`, for an agent; and `pai-mind`, for the talk's own `see`.
pub const CALLERS: &[Writer] = &[STREAM, Writer::new("pai-control.service", "pai"), TALK];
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

/// How long the frame of the thinking's last picture is kept for its larger one ([`GlimpseAsk::of_us`]):
/// as long as the thinking shows a picture at all, which counts by this too. Past it, nobody would show it.
pub const KEPT: Duration = Duration::from_secs(3);
/// The refusal when there is no picture to give.
pub const NONE: &str = "no picture";

/// The refusal of [`GlimpseAsk::of_us`] when the camera is fine and that frame isn't kept any more: used, or a newer
/// picture was given since. Whoever asked still has the picture it was given.
pub const GONE: &str = "not that frame any more";

/// What an ask names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlimpseAsk {
    /// The picture's longest side.
    pub longest: u32,
    /// The same picture once more in this one answer, with this longest side: more than `longest`.
    pub larger: Option<u32>,
    /// The picture of the frame the thinking was last given one of, taken at this `at_us`, not of the newest
    /// (contract 0.535): made when it is sent. [`STREAM`]'s alone, and only for [`KEPT`].
    pub of_us: Option<u64>,
    /// A person asks with their own words now for what only a picture tells: their yes to this one
    /// picture, also while they don't want to be watched (contract 0.402). [`TALK`]'s alone.
    pub they_asked: bool,
}

/// The ask in `body`: `{}` for [`LONGEST`], or `{"longest": N}` within [`LEAST_SIDE`] to
/// [`MOST_SIDE`], either with `"larger": N`, longer than that and within [`MOST_SIDE`], or with
/// `"of_us": N`, and with `"they_asked": true` or `false`; anything else is refused (`None`).
pub fn asked(body: &serde_json::Value) -> Option<GlimpseAsk> {
    let mut asked = GlimpseAsk {
        longest: LONGEST,
        larger: None,
        of_us: None,
        they_asked: false,
    };
    let side = |value: &serde_json::Value| {
        (value.as_u64())
            .and_then(|side| u32::try_from(side).ok())
            .filter(|side| (LEAST_SIDE..=MOST_SIDE).contains(side))
    };
    for (key, value) in body.as_object()? {
        match key.as_str() {
            "longest" => asked.longest = side(value)?,
            "larger" => asked.larger = Some(side(value)?),
            "of_us" => asked.of_us = Some(value.as_u64().filter(|at_us| *at_us > 0)?),
            "they_asked" => asked.they_asked = value.as_bool()?,
            _ => return None,
        }
    }
    let one_way = asked.larger.is_none() || asked.of_us.is_none();
    (one_way && asked.larger.is_none_or(|larger| larger > asked.longest)).then_some(asked)
}

/// The same picture larger, in the same attachment.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Larger {
    /// Its size in pixels.
    pub width: u32,
    pub height: u32,
    /// The byte of the attachment its JPEG begins at: the smaller one is before it.
    pub from: usize,
}

/// What the answer says of its attached picture: one frame of the camera, whatever sizes of it are attached.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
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
    /// How the lamp stood as the frame was taken: where the camera was and where it pointed. Left out
    /// when the body said nothing near that time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pose: Option<Pose>,
    /// The same frame larger, when the ask named [`GlimpseAsk::larger`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub larger: Option<Larger>,
}

impl Glimpse {
    /// Whether the answer is one a caller may show: a size within the most
    /// an ask may name.
    pub fn check(&self) -> bool {
        let sides =
            |width, height| (1..=MOST_SIDE).contains(&width) && (1..=MOST_SIDE).contains(&height);
        sides(self.width, self.height)
            && self.changed_pct.is_none_or(|pct| pct <= 100)
            && (self.pose).is_none_or(|pose| pose.check())
            && (self.larger).is_none_or(|larger| sides(larger.width, larger.height))
    }

    /// The attached JPEGs, the one of [`Self::width`] and the larger one, each at most [`MOST_BYTES`];
    /// `None` when the attachment isn't what the answer says.
    pub fn pictures(&self, mut attached: Vec<u8>) -> Option<(Vec<u8>, Option<Vec<u8>>)> {
        let larger = match self.larger {
            Some(larger) if larger.from <= attached.len() => Some(attached.split_off(larger.from)),
            Some(_) => return None,
            None => None,
        };
        let whole = |jpeg: &Vec<u8>| !jpeg.is_empty() && jpeg.len() <= MOST_BYTES;
        (whole(&attached) && larger.as_ref().is_none_or(whole)).then_some((attached, larger))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_ask_names_a_size_within_its_bounds_or_none() {
        for (body, longest, they_asked) in [
            (json!({}), LONGEST, false),
            (json!({"longest": 320}), 320, false),
            (json!({"longest": LEAST_SIDE}), LEAST_SIDE, false),
            (
                json!({"longest": MOST_SIDE, "they_asked": true}),
                MOST_SIDE,
                true,
            ),
            (json!({"they_asked": false}), LONGEST, false),
        ] {
            let ask = GlimpseAsk {
                longest,
                larger: None,
                of_us: None,
                they_asked,
            };
            assert_eq!(asked(&body), Some(ask), "{body}");
        }
        for refused in [
            json!({"longest": LEAST_SIDE - 1}),
            json!({"longest": MOST_SIDE + 1}),
            json!({"longest": "640"}),
            json!({"longest": 640, "more": 1}),
            json!({"other": 1}),
            json!({"they_asked": "yes"}),
            json!({"larger": LONGEST}),
            json!({"larger": MOST_SIDE + 1}),
            json!({"longest": 800, "larger": 320}),
            json!({"of_us": 0}),
            json!({"of_us": "7"}),
            json!({"longest": 320, "larger": 800, "of_us": 7}),
            json!([]),
            json!(null),
        ] {
            assert_eq!(asked(&refused), None, "{refused}");
        }
        let both = asked(&json!({"larger": 800, "longest": 320})).unwrap();
        assert_eq!((both.longest, both.larger), (320, Some(800)));
        let later = asked(&json!({"longest": 800, "of_us": 7})).unwrap();
        assert_eq!((later.longest, later.of_us), (800, Some(7)));
    }

    #[test]
    fn one_answer_holds_both_sizes_of_its_picture() {
        let pose = Pose {
            base_yaw: 0.5,
            shoulder: 0.0,
            elbow: 0.0,
            head_roll: 0.0,
            head_pitch: -0.25,
        };
        let one = Glimpse {
            width: 320,
            height: 240,
            at_us: 7,
            at_unix_ms: 8,
            changed_pct: None,
            pose: Some(pose),
            larger: None,
        };
        let both = Glimpse {
            larger: Some(Larger {
                width: 800,
                height: 600,
                from: 5,
            }),
            ..one.clone()
        };
        assert!(one.check() && both.check());
        let attached = b"smalllarge".to_vec();
        assert_eq!(
            one.pictures(attached.clone()),
            Some((attached.clone(), None))
        );
        assert_eq!(
            both.pictures(attached.clone()),
            Some((b"small".to_vec(), Some(b"large".to_vec())))
        );
        // Cut short, it is neither.
        assert_eq!(both.pictures(b"small".to_vec()), None);
        assert_eq!(both.pictures(b"sma".to_vec()), None);
        assert!(
            !Glimpse {
                pose: Some(Pose {
                    elbow: f64::NAN,
                    ..pose
                }),
                ..one
            }
            .check()
        );
    }

    #[test]
    fn the_answer_says_its_size_and_times() {
        let glimpse = Glimpse {
            width: 640,
            height: 360,
            at_us: 7,
            at_unix_ms: 1_766_000_000_000,
            changed_pct: None,
            pose: None,
            larger: None,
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
