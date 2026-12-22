//! The light's first answer to a person (the Dec 22 design: "the first
//! second belongs to the body"; #11876, piece 11). Someone comes into view,
//! or turns to the lamp and looks at it, and the ring lifts a little at once,
//! before the head turns and long before anything is said. It is the light a
//! person sees answer them, so it is quick (in over [`FADE_MS`], the design's
//! 0.15 s mark) and small (one level up, or one step warmer at the top), and
//! it goes back by itself when its claim runs out.
//!
//! What it never does: show over a light the person put out, show while the
//! gate holds the lamp's own light, or answer the same look over and over. A
//! look is answered once in [`LOOK_REST_US`]; a face that stays is no new
//! arrival until it has been gone [`AWAY_US`].
//!
//! Like the glow it is a pure function of the clock and its inputs, stepped
//! in the planner's tick, and asks on `light/request` at [`Priority::Idle`]:
//! a turn, a skill or a person's own light wins over it.
use pai_msgs::{Claim, Faces, Light, LightRequest, Priority};

/// The asker's name in its claim.
pub const SOURCE: &str = "expression";
/// The ring comes up over this long: inside the design's 0.15 s.
pub const FADE_MS: u32 = 120;
/// An arrival's lift holds this long, then the person's light comes back.
pub const ARRIVAL_US: u64 = 1_500_000;
/// A look's lift holds this long.
pub const LOOK_US: u64 = 1_000_000;
/// Nobody in view for this long, and the next face is an arrival. The
/// world's own arrival is 10 s (`pai-world`, `ARRIVED_US`): this is shorter,
/// so a person who leans out of the picture and back is not met again, and
/// one who walks off and comes back is.
pub const AWAY_US: u64 = 8_000_000;
/// A face turned to the lamp this long is a look, not a face passing by.
pub const LOOKED_US: u64 = 600_000;
/// A look is answered once in this long.
pub const LOOK_REST_US: u64 = 60_000_000;
/// Faces older than this say nothing about now: the eyes report every 250
/// to 600 ms (`docs/eyes.md`).
pub const FACES_STALE_US: u64 = 1_500_000;

/// What the ring is asked, if anything, over the person's light.
pub fn lifted(person: &Light) -> Option<Light> {
    if !person.on {
        return None;
    }
    if person.level < Light::BRIGHTEST {
        return Some(Light {
            level: person.level + 1,
            ..person.clone()
        });
    }
    // At its brightest: white goes one step warmer, as the glow's does; a
    // colour the person chose has no lift.
    (person.colour == "white").then(|| Light {
        colour: "warm".to_owned(),
        ..person.clone()
    })
}

/// Whether a face looks at the lamp: its eyes, where they were read, or else
/// its head turned to it. Unknown is no look.
fn looks(face: &pai_msgs::Face) -> bool {
    face.looking.or(face.facing).unwrap_or(false)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Arrival,
    Look,
}

#[derive(Clone, Debug, Default)]
pub struct Notice {
    /// When a face was last in view.
    seen_at: Option<u64>,
    /// Since when a face has looked at the lamp without a break.
    looking_since: Option<u64>,
    /// When a look was last answered.
    looked_at: Option<u64>,
    /// The lift asked now, until its end: asked once, never renewed.
    lit_until: Option<u64>,
}

impl Notice {
    /// The request to publish at `now_us`, if one is due. `faces` is the
    /// newest, with when it was read; `confident` is the least a detection
    /// must be to count; `may` is false while the lamp's own light is held
    /// or nothing may be asked.
    pub fn step(
        &mut self,
        now_us: u64,
        clock_id: &str,
        faces: Option<(u64, &Faces)>,
        confident: f32,
        may: bool,
        person: Option<&Light>,
    ) -> Option<(Why, LightRequest)> {
        let fresh = faces.filter(|(at, _)| now_us.saturating_sub(*at) <= FACES_STALE_US);
        let present: Vec<&pai_msgs::Face> = fresh
            .map(|(_, faces)| {
                faces
                    .faces
                    .iter()
                    .filter(|face| face.confidence >= confident)
                    .collect()
            })
            .unwrap_or_default();
        let arrived = !present.is_empty()
            && self
                .seen_at
                .is_none_or(|at| now_us.saturating_sub(at) >= AWAY_US);
        if !present.is_empty() {
            self.seen_at = Some(now_us);
        }
        if present.iter().any(|face| looks(face)) {
            self.looking_since.get_or_insert(now_us);
        } else if fresh.is_some() {
            self.looking_since = None;
        }
        if self.lit_until.is_some_and(|until| now_us < until) {
            return None;
        }
        self.lit_until = None;
        let looked = !arrived
            && self
                .looking_since
                .is_some_and(|since| now_us.saturating_sub(since) >= LOOKED_US)
            && self
                .looked_at
                .is_none_or(|at| now_us.saturating_sub(at) >= LOOK_REST_US);
        let (why, lasts) = match (arrived, looked) {
            (true, _) => (Why::Arrival, ARRIVAL_US),
            (false, true) => (Why::Look, LOOK_US),
            _ => return None,
        };
        // A look seen now is spent whether or not it could be shown: it is
        // never shown late.
        if why == Why::Look {
            self.looked_at = Some(now_us);
        }
        if !may {
            return None;
        }
        let light = lifted(person?)?;
        // An arrival also counts as the look it is: the person is not met
        // twice in a breath.
        self.looked_at = Some(now_us);
        self.lit_until = Some(now_us + lasts);
        Some((
            why,
            LightRequest {
                claim: Claim {
                    source: SOURCE.to_owned(),
                    priority: Priority::Idle,
                    clock_id: clock_id.to_owned(),
                    until_us: now_us + lasts,
                },
                light,
                pattern: None,
                fade_ms: Some(FADE_MS),
                pixels: None,
                id: None,
                cause: None,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::Face;

    const MS: u64 = 1_000;
    const S: u64 = 1_000_000;

    fn face(looking: Option<bool>, facing: Option<bool>) -> Face {
        let mut face: Face = serde_json::from_str(
            r#"{"id":"f1","xmin":0.4,"ymin":0.3,"xmax":0.6,"ymax":0.6,"confidence":0.9}"#,
        )
        .unwrap();
        face.looking = looking;
        face.facing = facing;
        face
    }

    fn seen(faces: Vec<Face>) -> Faces {
        Faces { faces }
    }

    fn white(level: u8) -> Light {
        Light::new(true, "white", level).unwrap()
    }

    /// Steps of 20 ms over `[from, to)`, the eyes reporting `faces` every
    /// 250 ms: each ask, with when it was made.
    fn run(
        notice: &mut Notice,
        from: u64,
        to: u64,
        faces: &Faces,
        may: bool,
        person: &Light,
    ) -> Vec<(u64, Why, LightRequest)> {
        let mut read_at = from;
        (from..to)
            .step_by(20_000)
            .filter_map(|now| {
                if now >= read_at + 250 * MS {
                    read_at = now;
                }
                notice
                    .step(now, "boot", Some((read_at, faces)), 0.5, may, Some(person))
                    .map(|(why, ask)| (now, why, ask))
            })
            .collect()
    }

    /// Someone comes into view: the ring lifts one level at once, in under
    /// the design's 0.15 s, for a moment, and only once while they stay.
    #[test]
    fn an_arrival_lifts_the_light_at_once_and_once() {
        let mut notice = Notice::default();
        let person = white(3);
        let nobody = seen(vec![]);
        assert!(run(&mut notice, 0, 5 * S, &nobody, true, &person).is_empty());
        let one = seen(vec![face(None, None)]);
        let asks = run(&mut notice, 5 * S, 60 * S, &one, true, &person);
        assert_eq!(asks.len(), 1, "{asks:?}");
        let (at, why, ask) = &asks[0];
        assert_eq!((*at, *why), (5 * S, Why::Arrival));
        ask.check().unwrap();
        assert_eq!(ask.light, white(4));
        assert!(ask.fade_ms.unwrap() <= 150);
        assert_eq!(ask.claim.until_us, 5 * S + ARRIVAL_US);
        assert_eq!(ask.claim.priority, Priority::Idle);
    }

    /// One who leans out of the picture for a moment is not met again; one
    /// who was gone a while is.
    #[test]
    fn a_short_absence_is_no_new_arrival_and_a_long_one_is() {
        let mut notice = Notice::default();
        let person = white(2);
        let one = seen(vec![face(None, None)]);
        let nobody = seen(vec![]);
        assert_eq!(run(&mut notice, 0, S, &one, true, &person).len(), 1);
        assert!(run(&mut notice, S, 4 * S, &nobody, true, &person).is_empty());
        assert!(run(&mut notice, 4 * S, 5 * S, &one, true, &person).is_empty());
        assert!(run(&mut notice, 5 * S, 15 * S, &nobody, true, &person).is_empty());
        let back = run(&mut notice, 15 * S, 16 * S, &one, true, &person);
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].1, Why::Arrival);
    }

    /// A face already there that turns to look at the lamp gets the light
    /// after a moment's look, then not again for a minute.
    #[test]
    fn a_look_gets_the_light_once_in_a_while() {
        let mut notice = Notice::default();
        let person = white(3);
        let away = seen(vec![face(Some(false), Some(false))]);
        let looking = seen(vec![face(Some(true), Some(false))]);
        // Arrived, looking elsewhere: the arrival's lift, nothing more.
        assert_eq!(run(&mut notice, 0, 70 * S, &away, true, &person).len(), 1);
        let asks = run(&mut notice, 70 * S, 125 * S, &looking, true, &person);
        assert_eq!(asks.len(), 1, "{asks:?}");
        let (at, why, ask) = &asks[0];
        assert_eq!(*why, Why::Look);
        assert!(*at >= 70 * S + LOOKED_US && *at <= 70 * S + LOOKED_US + 300 * MS);
        assert_eq!(ask.claim.until_us, at + LOOK_US);
        // Looking on past the rest: once more.
        let more = run(&mut notice, 125 * S, 140 * S, &looking, true, &person);
        assert_eq!(more.len(), 1);
        // A head turned to the lamp counts where the eyes weren't read.
        let mut notice = Notice::default();
        let facing = seen(vec![face(None, Some(true))]);
        let asks = run(&mut notice, 0, 70 * S, &facing, true, &person);
        assert_eq!(
            asks.iter().map(|a| a.1).collect::<Vec<_>>(),
            [Why::Arrival, Why::Look]
        );
    }

    /// A glance that doesn't stay is no look.
    #[test]
    fn a_passing_glance_is_no_look() {
        let mut notice = Notice::default();
        let person = white(3);
        let away = seen(vec![face(Some(false), None)]);
        let looking = seen(vec![face(Some(true), None)]);
        run(&mut notice, 0, 70 * S, &away, true, &person);
        for start in [70, 72, 74] {
            let at = start * S;
            assert!(run(&mut notice, at, at + 400 * MS, &looking, true, &person).is_empty());
            assert!(run(&mut notice, at + 400 * MS, at + 2 * S, &away, true, &person).is_empty());
        }
    }

    /// Never over a light they put out, never while held, never late.
    #[test]
    fn it_keeps_the_persons_light_and_the_gate() {
        let one = seen(vec![face(Some(true), None)]);
        let off = Light {
            on: false,
            ..white(3)
        };
        let mut notice = Notice::default();
        assert!(run(&mut notice, 0, 70 * S, &one, true, &off).is_empty());
        let mut notice = Notice::default();
        assert!(run(&mut notice, 0, 30 * S, &one, false, &white(3)).is_empty());
        // Let go of the hold with them still there: nothing shown late.
        assert!(run(&mut notice, 30 * S, 59 * S, &one, true, &white(3)).is_empty());
        // Stale faces say nothing.
        let mut notice = Notice::default();
        assert!(
            notice
                .step(10 * S, "boot", Some((0, &one)), 0.5, true, Some(&white(3)))
                .is_none()
        );
        // A detection under the bar is nobody.
        let mut weak = face(None, None);
        weak.confidence = 0.2;
        let mut notice = Notice::default();
        assert!(run(&mut notice, 0, S, &seen(vec![weak]), true, &white(3)).is_empty());
    }

    /// One level up; at the top white goes warm, a chosen colour stays.
    #[test]
    fn the_lift_is_one_step() {
        for level in 1..Light::BRIGHTEST {
            assert_eq!(lifted(&white(level)), Some(white(level + 1)));
        }
        let top = white(Light::BRIGHTEST);
        assert_eq!(lifted(&top).unwrap().colour, "warm");
        assert_eq!(lifted(&top).unwrap().level, Light::BRIGHTEST);
        let blue = Light::new(true, "blue", Light::BRIGHTEST).unwrap();
        assert_eq!(lifted(&blue), None);
    }
}
