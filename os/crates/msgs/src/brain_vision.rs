//! The vision split's names (`docs/brain-v3-contract.md`, contract 0.12;
//! the design is `docs/vision-split.md`): the decoded frame's announce
//! (`camera/decoded`), the private call that hands a reader the frame ring
//! (`camera/ring`), and the faces' marks, mouths and gazes as their own
//! topics (`humans/faces/marks`, `humans/faces/speaking`,
//! `humans/faces/gaze`), so each vision detector can run as its own
//! program. Nothing publishes, serves or calls them yet: each lands with
//! the vision team's step that sends it.
use crate::brain_v3::{check_id, check_unit};
use crate::{Invalid, Speaking, invalid};
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// The most faces one look's marks, mouths or gazes carry.
pub const VISION_FACES_MOST: usize = 16;

/// The decoded look the ring holds now (`camera/decoded`), from
/// `pai-eyes-capture` to the vision programs (faces, speaking, gaze, who,
/// hands, bodies, seems and activity). The look's pixels are in the frame
/// ring, never here: a reader maps the ring once, by `camera/ring`, and
/// copies its crop from the look's slot (`look` mod [`Self::LOOK_SLOTS`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraDecoded {
    /// The ring's generation: a new one each time the camera opens, so a
    /// reader whose map is of another generation asks `camera/ring` again.
    pub r#gen: u64,
    /// The camera frame the look was decoded from, as `camera/image`'s
    /// `frame` names its JPEG slot.
    pub frame: u64,
    /// The look's number: its slot is `look` mod 3.
    pub look: u64,
    /// When the frame was captured, on the host's monotonic clock.
    pub at_us: u64,
    /// The same moment in Unix milliseconds.
    pub at_unix_ms: u64,
    /// The full frame's size in pixels.
    pub width: u32,
    pub height: u32,
    /// How many of the ring's look slots hold a look, 0 to 3.
    pub filled: u8,
    /// The camera closed or its permit lapsed: the ring was zeroed and
    /// dropped, and every reader drops its map and its copies.
    pub closed: bool,
}

impl CameraDecoded {
    pub const TYPE: &str = "pai_msgs/CameraDecoded";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "camera/decoded";
    /// Said with each look, and at least once a second.
    pub const EVERY: Duration = Duration::from_secs(1);
    /// Not renewed within a second, it means nothing.
    pub const LASTS: Duration = Duration::from_secs(1);
    /// The ring's look slots: half a second of looks at 4 a second, and the
    /// one being written.
    pub const LOOK_SLOTS: u8 = 3;

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
            .every(Self::EVERY)
            .lasting(Self::LASTS)
    }

    /// The look's slot in the ring.
    pub fn slot(&self) -> u8 {
        (self.look % u64::from(Self::LOOK_SLOTS)) as u8
    }

    pub fn check(&self) -> Result<(), Invalid> {
        if self.r#gen == 0 {
            return invalid("gen is 0: the first ring is 1".into());
        }
        if self.filled > Self::LOOK_SLOTS {
            return invalid(format!(
                "{} look slots filled: at most {}",
                self.filled,
                Self::LOOK_SLOTS
            ));
        }
        if !self.closed && (self.width == 0 || self.height == 0 || self.at_us == 0) {
            return invalid("an open ring's look has a size and a time".into());
        }
        Ok(())
    }
}

/// The ask for the frame ring (`camera/ring`): a private service
/// (`Server::bind_private`, `Client::new_private`) served by
/// `pai-eyes-capture`, called once by each vision program in
/// [`Self::CALLERS`]. It carries nothing: who asks is the bus's to know.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraRingRequest {}

impl CameraRingRequest {
    pub const TYPE: &str = "pai_msgs/CameraRingRequest";
    pub const VERSION: u32 = 1;
    pub const SERVICE: &str = "camera/ring";
    pub const STEM: &str = "pai_msgs/CameraRing";
    pub const TOPIC: &str = "camera/ring/request";
    /// Only the vision programs may map the ring: it holds the camera's
    /// pictures.
    pub const PRIVATE: bool = true;
    /// The programs that may call it, as `docs/vision-split.md` names them.
    pub const CALLERS: [&str; 8] = [
        "pai-eyes",
        "pai-eyes-speaking",
        "pai-eyes-gaze",
        "pai-eyes-who",
        "pai-eyes-hands",
        "pai-eyes-bodies",
        "pai-eyes-seems",
        "pai-eyes-activity",
    ];

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, 1, Kind::Event)
    }
}

/// A size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
}

/// How the ring is laid out, so a reader finds each slot in its map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RingLayout {
    /// The whole memfd's size.
    pub bytes: u64,
    /// Each slot's head (`seq`, odd while written; `frame`; `at_us`;
    /// `bytes`), before its data.
    pub head_bytes: u32,
    /// The JPEG slots, each holding one camera frame as it came.
    pub jpeg_slots: u32,
    pub jpeg_slot_bytes: u32,
    /// The look slots, each the faces model's planar picture and the full
    /// frame for crops.
    pub look_slots: u32,
    /// The faces model's picture: BGR planes, one byte a value.
    pub planes: Pixels,
    /// The full frame: RGB, one byte a value.
    pub frame: Pixels,
}

/// The answer to `camera/ring`: the ring's generation and layout, with the
/// ring itself as the reply's attachment (a memfd sealed so a reader can
/// only map it to read), or no with a short code (`closed`: the camera is
/// not open).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraRingReply {
    pub accepted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#gen: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<RingLayout>,
}

impl CameraRingReply {
    pub const TYPE: &str = "pai_msgs/CameraRingReply";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "camera/ring/reply";
    pub const CLOSED: &str = "closed";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, 1, Kind::Event)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        match (&self.why, self.accepted) {
            (Some(_), true) => return invalid("an accepted ask says no why".into()),
            (Some(why), false) => crate::brain_v3::check_code("why", why)?,
            (None, false) => return invalid("a refusal says why".into()),
            (None, true) => {}
        }
        if self.accepted != (self.r#gen.is_some() && self.layout.is_some()) {
            return invalid("a ring, and only a ring, has its gen and layout".into());
        }
        if self.r#gen == Some(0) {
            return invalid("gen is 0: the first ring is 1".into());
        }
        if let Some(layout) = &self.layout {
            let counts = [
                layout.head_bytes,
                layout.jpeg_slots,
                layout.jpeg_slot_bytes,
                layout.look_slots,
                layout.planes.width,
                layout.planes.height,
                layout.frame.width,
                layout.frame.height,
            ];
            if layout.bytes == 0 || counts.contains(&0) {
                return invalid("a ring's layout has no empty part".into());
            }
        }
        Ok(())
    }
}

/// One face's five marks: each `[x, y]` a fraction of the picture from 0
/// to 1, (0, 0) the top left, in the faces model's order: the eye on the
/// left of the picture, the eye on the right, the nose, the mouth's left
/// corner and its right.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceMarks {
    /// The face's passing id, as `humans/faces/tracked` has it.
    pub id: String,
    pub marks: [[f32; 2]; 5],
}

/// The faces' marks of one look (`humans/faces/marks`), from `pai-eyes` to
/// speaking, gaze, who, hands, seems and activity, so none runs the faces
/// model again. Stays on the lamp (`STAYS_ON_THE_LAMP`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacesMarks {
    /// The camera frame of the look, as `camera/decoded` names it.
    pub frame: u64,
    pub at_us: u64,
    pub faces: Vec<FaceMarks>,
}

impl FacesMarks {
    pub const TYPE: &str = "pai_msgs/FacesMarks";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "humans/faces/marks";

    /// With each look: no period is promised.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_look(self.at_us, self.faces.iter().map(|face| face.id.as_str()))?;
        for face in &self.faces {
            for [x, y] in face.marks {
                check_unit("a mark's x", x)?;
                check_unit("a mark's y", y)?;
            }
        }
        Ok(())
    }
}

/// One face's mouth, as `humans/faces/tracked`'s `speaking` holds it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceSpeaking {
    pub id: String,
    pub speaking: Speaking,
}

/// Whether each face is speaking, for one look (`humans/faces/speaking`),
/// from `pai-eyes-speaking` to `pai-eyes`, which folds it into
/// `humans/faces/tracked`'s `speaking` for today's readers. Stays on the
/// lamp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacesSpeaking {
    pub frame: u64,
    pub at_us: u64,
    pub faces: Vec<FaceSpeaking>,
}

impl FacesSpeaking {
    pub const TYPE: &str = "pai_msgs/FacesSpeaking";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "humans/faces/speaking";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_look(self.at_us, self.faces.iter().map(|face| face.id.as_str()))?;
        for face in &self.faces {
            if !face.speaking.score.is_finite() || face.speaking.score < 0.0 {
                return invalid(format!("face {:?}'s score is not a number from 0", face.id));
            }
        }
        Ok(())
    }
}

/// One face's gaze: the angle between where its eyes look and the camera.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FaceGaze {
    pub id: String,
    /// 0 to 180 degrees; the eyes count a face as looking at the lamp at
    /// 16 degrees or less, over the last second.
    pub angle_deg: f32,
}

/// Where each face looks, for one look (`humans/faces/gaze`), from
/// `pai-eyes-gaze` to `pai-eyes`, which votes it into
/// `humans/faces/tracked`'s `looking`. Stays on the lamp.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FacesGaze {
    pub frame: u64,
    pub at_us: u64,
    pub faces: Vec<FaceGaze>,
}

impl FacesGaze {
    pub const TYPE: &str = "pai_msgs/FacesGaze";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "humans/faces/gaze";

    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest)
    }

    pub fn check(&self) -> Result<(), Invalid> {
        check_look(self.at_us, self.faces.iter().map(|face| face.id.as_str()))?;
        for face in &self.faces {
            if !(0.0..=180.0).contains(&face.angle_deg) {
                return invalid(format!(
                    "face {:?}'s gaze is {} degrees: 0 to 180",
                    face.id, face.angle_deg
                ));
            }
        }
        Ok(())
    }
}

/// A look's time is set, its faces are at most [`VISION_FACES_MOST`], and
/// each face's id is an id, once.
fn check_look<'a>(at_us: u64, ids: impl Iterator<Item = &'a str>) -> Result<(), Invalid> {
    if at_us == 0 {
        return invalid("at_us is 0".into());
    }
    let ids: Vec<&str> = ids.collect();
    if ids.len() > VISION_FACES_MOST {
        return invalid(format!("{} faces: at most {VISION_FACES_MOST}", ids.len()));
    }
    for (at, id) in ids.iter().enumerate() {
        check_id("a face's id", id)?;
        if ids[..at].contains(id) {
            return invalid(format!("face {id} twice"));
        }
    }
    Ok(())
}

/// The vision split's topics, and the ring's request and reply.
pub fn brain_vision_topics() -> Vec<(&'static str, Declaration)> {
    vec![
        (CameraDecoded::TOPIC, CameraDecoded::declaration()),
        (CameraRingRequest::TOPIC, CameraRingRequest::declaration()),
        (CameraRingReply::TOPIC, CameraRingReply::declaration()),
        (FacesMarks::TOPIC, FacesMarks::declaration()),
        (FacesSpeaking::TOPIC, FacesSpeaking::declaration()),
        (FacesGaze::TOPIC, FacesGaze::declaration()),
    ]
}
