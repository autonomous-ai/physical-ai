//! What the bus says, kept for the gate (#6543): the newest of each topic
//! the gate reads, with when it came, so a reading is used only while it
//! lasts. The bus already passes over a message that has outlived its
//! declared lifespan; here each is also held only for that long after it
//! came (`humans/faces/tracked` declares none: [`FACES_LAST_US`]), and
//! `world/state`, read from its kept value, after it was said.
//!
//! | Gate rule | Topic | Field |
//! |---|---|---|
//! | privacy open | `gate/senses` (`GateSenses`) | `open` |
//! | someone at the desk | `room/presence` (`RoomPresence`) | `someone` |
//! | a face in view | `humans/faces/tracked` (`FacesAged`) | `faces.len()`, `unlike` |
//! | awake | `expression/state` (`ExpressionState`) | `says_asleep()` |
//! | the opt-in off after a forget | `memory/forgot` (`MemoryForgot`) | any |
//! | whose a face is, for the keep and the hold | `world/state` (`WorldState`) | `people[].track`, `ids` |
//!
//! `humans/familiar` is not read: there is no stranger check (the owner's
//! word on #6543), so whose face is in view never closes the gate. The one
//! face in view's passing id is still kept ([`OnTrack`]), for the keep's
//! rule that a sitting kept through a short closing goes on only for the
//! same face ([`crate::keep`]). A face that was lost for a moment has another
//! passing id, and so has somebody who looked down for eight seconds. So whose
//! it is goes by the world's number for them where it has one: by the passing
//! id alone the sitting began anew at 445 of 582 openings in a day among
//! people, by the number at 175 of 463 (28 Dec, #13038). Of the world's people
//! only the number and the passing ids are read, never who they are.
//!
//! Nothing here asks the eyes who is known: the public bus topics only.
use crate::gate::Inputs;
use pai_msgs::{ExpressionState, Faces, GateSenses, RoomPresence, WorldState};
use std::collections::{BTreeMap, HashMap, HashSet};

/// How long the gate's word is good after it came: its declared lifespan.
pub const PRIVACY_LAST_US: u64 = GateSenses::LASTS.as_micros() as u64;
/// `room/presence`'s declared lifespan.
pub const PRESENCE_LAST_US: u64 = 3_000_000;
/// `humans/faces/tracked` declares no lifespan; the eyes say it with each
/// look, at least about twice a second while they look.
pub const FACES_LAST_US: u64 = 2_000_000;
/// `expression/state`'s declared lifespan.
pub const EXPRESSION_LAST_US: u64 = ExpressionState::LASTS_US;
/// `world/state`'s declared lifespan.
pub const WORLD_LAST_US: u64 = WorldState::LASTS.as_micros() as u64;

/// Of `world/state` only whose each face is, and whether they are within reach: nothing else of a person is even read into this program.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Numbers {
    #[serde(default)]
    people: Vec<Numbered>,
    #[serde(default)]
    signals: Desk,
}

/// And of the desk since when somebody has sat there, and when somebody stood up and left: the world has both from the eyes' `room/activity` and `room/stood_up`.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
struct Desk {
    #[serde(default)]
    desk: Option<Sits>,
    #[serde(default)]
    stood_up: Option<Stood>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
struct Sits {
    #[serde(default)]
    sitting_since_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
struct Stood {
    at_us: u64,
}

impl Numbers {
    /// Since when they have sat at the desk, a short look away forgiven; absent while nobody sits.
    pub fn sitting_since_us(&self) -> Option<u64> {
        self.signals.desk?.sitting_since_us
    }

    /// When somebody stood up and left, for as long as the world tells it.
    pub fn stood_up_us(&self) -> Option<u64> {
        Some(self.signals.stood_up?.at_us)
    }
}

/// The desk by the world beside the desk by the eyes' own topics, for one build: the topics still count, and what the world says otherwise is told once each time it
/// begins to, by the topic's name and never for how long anybody sat, so that it is mended before they go (the PM on #13331, 31 December: "the new way runs beside the old one before the old one goes").
#[derive(Debug, Default)]
pub struct Beside {
    /// How many steps in a row the two have been apart.
    apart: u32,
    /// The standing up that the world hasn't told of, once that is told.
    missed_us: Option<u64>,
}

impl Beside {
    /// The eyes count a sitting in whole seconds and say it once a second, and the world is told of all of it a moment later.
    const SAME_US: u64 = 2_000_000;

    /// When this sitting began by each of the two; now, where nobody sits. What there is to tell, if anything: only what is still so at the
    /// next step, as the world says it some milliseconds after the eyes, and a step may fall in between (Hearing on #13331).
    pub fn sitting(&mut self, topic_us: u64, world_us: u64) -> Option<String> {
        let apart_us = topic_us.abs_diff(world_us);
        self.apart = if apart_us > Self::SAME_US {
            self.apart.saturating_add(1)
        } else {
            0
        };
        (self.apart == 2).then(|| "room/activity and the world differ in the sitting".to_owned())
    }

    /// When somebody last stood up, by each of the two: both have the eyes' own time for it.
    pub fn stood_up(
        &mut self,
        topic_us: Option<u64>,
        world_us: Option<u64>,
        now_us: u64,
    ) -> Option<String> {
        let at_us = topic_us?;
        let told = Self::SAME_US..pai_msgs::StoodUp::LASTS.as_micros() as u64;
        let missed = world_us != topic_us && told.contains(&now_us.saturating_sub(at_us));
        (missed && self.missed_us.replace(at_us) != Some(at_us))
            .then(|| "room/stood_up came, and the world didn't say so".to_owned())
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Numbered {
    track: String,
    #[serde(default)]
    ids: Vec<String>,
    /// Within reach of the lamp. A world that doesn't say has nobody passed over.
    #[serde(default)]
    near: Option<bool>,
}

/// The one face in view: its passing id (`f3`, the eyes', gone with the
/// face) and its box (xmin, ymin, xmax, ymax, fractions of the picture).
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: String,
    pub edges: [f32; 4],
}

/// The one face in view, as the keep reads it ([`Readings::on_track`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OnTrack {
    /// The one face in view; `None` for no face, two, or not known.
    pub track: Option<Track>,
    /// Earlier passing ids the eyes say this face cannot be.
    pub unlike: Vec<String>,
    /// All the faces in view that have a passing id, or an empty one for each that has none.
    pub in_view: Vec<Track>,
    /// Whose each passing id is, by the world's number for them; `None` while the world says nothing.
    pub whose: Option<HashMap<String, String>>,
}

/// Whether somebody is in view again ([`OnTrack::again`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Again {
    /// They are, alone or beside others.
    Yes,
    /// All in view are others.
    No,
    /// The world has no number yet for one of the faces: it says each second.
    NotYet,
    /// The world says nothing, or had no number for them: the passing id is all there is.
    ByIdAlone,
}

impl OnTrack {
    /// The world's number for the face `id`.
    pub fn number(&self, id: &str) -> Option<&str> {
        self.whose.as_ref()?.get(id).map(String::as_str)
    }

    /// The face in view of whoever has the `number`.
    pub fn theirs(&self, number: &str) -> Option<&Track> {
        (self.in_view.iter()).find(|face| self.number(&face.id) == Some(number))
    }

    /// Whether the world has taken the `number` back from the face `id`. Whoever comes just after somebody left has that one's
    /// number by the time alone, until their print says otherwise: then they have another, their face's own passing id or the one
    /// they had earlier that day. Whoever had their own until then, and is known again, goes on.
    pub fn taken_back(&self, id: Option<&str>, number: Option<&str>) -> bool {
        let (Some(id), Some(number)) = (id, number) else {
            return false;
        };
        number != id && self.number(id).is_some_and(|now| now != number)
    }

    /// Whether whoever has the `number` is in view.
    pub fn again(&self, number: Option<&str>) -> Again {
        let (Some(number), Some(_)) = (number, &self.whose) else {
            return Again::ByIdAlone;
        };
        if self.theirs(number).is_some() {
            Again::Yes
        } else if (self.in_view.iter()).all(|face| self.number(&face.id).is_some()) {
            Again::No
        } else {
            Again::NotYet
        }
    }
}

/// The newest reading of each topic, and when it came (this process's
/// monotonic microseconds).
#[derive(Clone, Debug, Default)]
pub struct Readings {
    privacy: Option<(Option<bool>, u64)>,
    presence: Option<(Option<bool>, u64)>,
    faces: Option<(Option<usize>, u64)>,
    /// All the faces of the newest list.
    in_view: Vec<Track>,
    unlike: BTreeMap<String, Vec<String>>,
    whose: Option<(HashMap<String, String>, u64)>,
    /// The passing ids of those the world has out of the lamp's reach, as of `whose`.
    out_of_reach: HashSet<String>,
    /// Whose the sitting under way is, by the world's number ([`Readings::sitting_of`]).
    sits: Option<String>,
    /// The passing id of the face it was last on.
    sits_face: Option<String>,
    asleep: Option<(Option<bool>, u64)>,
    /// `room/presence` held 20 s, as the gate read it before the eyes could
    /// see the room empty (`pai_msgs::HeldPresence`).
    presence_held: pai_msgs::HeldPresence,
}

fn fresh<T: Copy>(kept: Option<(T, u64)>, last_us: u64, now_us: u64) -> Option<T> {
    kept.filter(|(_, at)| now_us >= *at && now_us - at <= last_us)
        .map(|(value, _)| value)
}

impl Readings {
    /// The gate's word for every sense; an invalid one is not known.
    pub fn privacy(&mut self, senses: &GateSenses, now_us: u64) {
        let open = senses.check().is_ok().then_some(senses.may_see());
        self.privacy = Some((open, now_us));
    }

    /// `room/presence`, said at `said_us` (its header's `at_us`, the clock
    /// [`pai_msgs::HeldPresence`] measures its gaps on), read at `now_us`.
    pub fn presence(&mut self, presence: &RoomPresence, said_us: u64, now_us: u64) {
        let someone = presence
            .check()
            .is_ok()
            .then(|| self.presence_held.read(*presence, said_us).someone);
        self.presence = Some((someone, now_us));
    }

    /// The eyes' comparisons belong to this picture only.
    pub fn tracked(&mut self, faces: &pai_msgs::FacesAged, now_us: u64) {
        self.faces(&faces.faces, now_us);
        self.unlike.clone_from(&faces.unlike);
    }

    pub fn faces(&mut self, faces: &Faces, now_us: u64) {
        self.unlike.clear();
        let count = faces.check().is_ok().then_some(faces.faces.len());
        self.faces = Some((count, now_us));
        let track = |face: &pai_msgs::Face| Track {
            id: face.id.clone(),
            edges: [face.xmin, face.ymin, face.xmax, face.ymax],
        };
        self.in_view = faces.faces.iter().map(track).collect();
    }

    /// Whose each face is, by the world as it said at `said_us`.
    pub fn numbers(&mut self, world: Numbers, said_us: u64) {
        self.out_of_reach = (world.people.iter())
            .filter(|one| one.near == Some(false))
            .flat_map(|one| one.ids.iter().cloned())
            .collect();
        let ids = |one: Numbered| {
            let track = one.track;
            one.ids.into_iter().map(move |id| (id, track.clone()))
        };
        self.whose = Some((world.people.into_iter().flat_map(ids).collect(), said_us));
    }

    /// Whose the sitting under way is ([`crate::keep::Seat::whose`]). Whoever else is out of the lamp's reach is passed over from here on, as if
    /// not in view: somebody at the back of the room takes nobody's place, and what they do is not the sitter's.
    /// Never the very `face` that sits there: the eyes may know them only a moment later, and the world gives them another number then.
    pub fn sitting_of(&mut self, whose: Option<&str>, face: Option<&str>) {
        self.sits = whose.map(str::to_owned);
        self.sits_face = face.map(str::to_owned);
    }

    fn numbered(&self, now_us: u64) -> Option<&HashMap<String, String>> {
        (self.whose.as_ref())
            .filter(|(_, at)| now_us >= *at && now_us - at <= WORLD_LAST_US)
            .map(|(whose, _)| whose)
    }

    /// The faces of the newest list, without those passed over ([`Readings::sitting_of`]).
    fn at_the_lamp(&self, now_us: u64) -> Vec<Track> {
        let whose = self.numbered(now_us);
        let passed_over = |face: &&Track| {
            let number = whose.and_then(|whose| whose.get(&face.id));
            self.sits.is_some()
                && self.sits_face.as_ref() != Some(&face.id)
                && number.is_some_and(|number| Some(number) != self.sits.as_ref())
                && self.out_of_reach.contains(&face.id)
        };
        (self.in_view.iter())
            .filter(|face| !passed_over(face))
            .cloned()
            .collect()
    }

    /// How many they are, while the newest list is fresh and valid.
    fn count(&self, now_us: u64) -> Option<usize> {
        fresh(self.faces, FACES_LAST_US, now_us)
            .flatten()
            .map(|_| self.at_the_lamp(now_us).len())
    }

    /// Expression's state: asleep or not, when valid and enabled; an
    /// invalid or disabled state is not known.
    pub fn expression(&mut self, state: &ExpressionState, now_us: u64) {
        let asleep = (state.check().is_ok() && state.enabled).then(|| state.says_asleep());
        self.asleep = Some((asleep, now_us));
    }

    /// The one face in view, for the keep ([`crate::keep`]): its passing id
    /// and box while the newest list is fresh and has exactly one face.
    pub fn on_track(&self, now_us: u64) -> OnTrack {
        let in_view = self.at_the_lamp(now_us);
        // An empty id is no one face's: it would match another.
        let track = (in_view.first())
            .filter(|face| self.count(now_us) == Some(1) && !face.id.is_empty())
            .cloned();
        OnTrack {
            unlike: track
                .as_ref()
                .and_then(|face| self.unlike.get(&face.id))
                .cloned()
                .unwrap_or_default(),
            track,
            in_view,
            whose: self.numbered(now_us).cloned(),
        }
    }

    /// The gate's inputs at `now_us`, with the opt-in as given.
    pub fn inputs(&self, opted_in: bool, now_us: u64) -> Inputs {
        Inputs {
            opted_in,
            privacy_open: fresh(self.privacy, PRIVACY_LAST_US, now_us).flatten(),
            someone: fresh(self.presence, PRESENCE_LAST_US, now_us).flatten(),
            faces: self.count(now_us),
            asleep: fresh(self.asleep, EXPRESSION_LAST_US, now_us).flatten(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gate::{Closed, may_request};
    use pai_msgs::{ClockStamp, Face, SeenBy};

    const S: u64 = 1_000_000;

    /// The world's own words for the desk, as `pai-world` writes them, are what this program reads there.
    #[test]
    fn the_desk_stands_in_the_world_too() {
        let desk = pai_msgs::AtDesk {
            sitting_since_us: Some(7 * S),
            ..serde_json::from_value(serde_json::json!({"state": "at_desk", "since_us": 7 * S}))
                .unwrap()
        };
        let stood = pai_msgs::StoodUp {
            sitting_s: 90,
            side: None,
        };
        let stood = pai_msgs::SaidAt {
            at_us: 9 * S,
            it: stood,
        };
        let world = serde_json::json!({"signals": {"desk": desk, "stood_up": stood}});
        let says: Numbers = serde_json::from_value(world).unwrap();
        assert_eq!(
            (says.sitting_since_us(), says.stood_up_us()),
            (Some(7 * S), Some(9 * S))
        );
        let none: Numbers = serde_json::from_value(serde_json::json!({"signals": {}})).unwrap();
        assert_eq!((none.sitting_since_us(), none.stood_up_us()), (None, None));
    }

    /// Where the two say the same nothing is told, and where they don't it is told once.
    #[test]
    fn what_the_two_say_otherwise_is_told_once() {
        let mut beside = Beside::default();
        assert_eq!(beside.sitting(10 * S, 11 * S), None);
        // One step between the two words of the same moment is no difference.
        assert_eq!(beside.sitting(10 * S, 3_000 * S), None);
        assert_eq!(beside.sitting(3_000 * S, 3_000 * S), None);
        assert_eq!(beside.sitting(10 * S, 40 * S), None);
        // By the topic's name alone: not for how long, nor that anybody was there.
        assert_eq!(
            beside.sitting(10 * S, 40 * S).as_deref(),
            Some("room/activity and the world differ in the sitting")
        );
        assert_eq!(beside.sitting(11 * S, 41 * S), None);
        assert_eq!(beside.sitting(50 * S, 50 * S), None);
        assert_eq!(beside.sitting(50 * S, 90 * S), None);
        assert!(beside.sitting(50 * S, 90 * S).is_some());

        let stood = Some(100 * S);
        // Not yet, then never; told once.
        assert_eq!(beside.stood_up(stood, None, 101 * S), None);
        assert!(beside.stood_up(stood, None, 103 * S).is_some());
        assert_eq!(beside.stood_up(stood, None, 104 * S), None);
        assert_eq!(beside.stood_up(stood, stood, 103 * S), None);
        // The world lets it go after a while, as it should.
        assert_eq!(beside.stood_up(Some(200 * S), None, 210 * S), None);
    }

    fn senses(open: bool) -> GateSenses {
        GateSenses {
            open,
            why: (!open).then(|| "slide".into()),
            name: false,
        }
    }

    fn face(id: &str) -> Face {
        Face {
            pitch: None,
            looking: None,
            id: id.into(),
            xmin: 0.3,
            ymin: 0.3,
            xmax: 0.5,
            ymax: 0.6,
            confidence: 0.9,
            yaw: None,
            facing: None,
            speaking: None,
            follows: None,
        }
    }

    fn state(asleep: Option<bool>) -> ExpressionState {
        ExpressionState {
            stamp: ClockStamp {
                clock_id: "test-boot".into(),
                at_us: 1_000,
                sequence: 1,
            },
            enabled: true,
            turn: None,
            request: None,
            behaviours: if asleep == Some(true) {
                vec!["asleep".into()]
            } else {
                vec!["breath".into()]
            },
            missing: Vec::new(),
            warnings: Vec::new(),
            body: false,
            light: false,
            asleep,
            mood: None,
        }
    }

    /// Everything the gate wants, said at `at`.
    fn all_clear(at: u64) -> Readings {
        let mut readings = Readings::default();
        readings.privacy(&senses(true), at);
        readings.presence(
            &RoomPresence {
                someone: true,
                someone_now: None,
                nobody_s: 0,
                seen_empty: false,
                by: Some(SeenBy::Face),
            },
            at,
            at,
        );
        readings.faces(
            &Faces {
                faces: vec![face("f1")],
            },
            at,
        );
        readings.expression(&state(Some(false)), at);
        readings
    }

    #[test]
    fn a_face_with_an_empty_id_is_on_no_track() {
        // Twelve's P3 on #7635: an empty passing id would match another
        // empty one, so it is no one face's id; the count still opens the
        // gate as before.
        let mut readings = Readings::default();
        readings.faces(
            &Faces {
                faces: vec![face("")],
            },
            S,
        );
        assert_eq!(readings.on_track(S).track, None);
        assert_eq!(readings.inputs(true, S).faces, Some(1));
        readings.faces(
            &Faces {
                faces: vec![face("f1")],
            },
            2 * S,
        );
        assert_eq!(
            readings.on_track(2 * S).track.map(|track| track.id),
            Some("f1".to_owned())
        );
    }

    #[test]
    fn nothing_heard_is_nothing_known() {
        assert_eq!(
            Readings::default().inputs(true, 5 * S),
            Inputs {
                opted_in: true,
                ..Inputs::default()
            }
        );
    }

    #[test]
    fn fresh_readings_open_the_gate() {
        assert_eq!(may_request(&all_clear(S).inputs(true, S + 10_000)), Ok(()));
    }

    #[test]
    fn each_reading_lapses_after_its_lifespan() {
        let readings = all_clear(S);
        // The gate's word first: then not known.
        assert_eq!(
            may_request(&readings.inputs(true, S + PRIVACY_LAST_US + 1)),
            Err(Closed::PrivacyUnknown)
        );
        let inputs = readings.inputs(true, S + 10 * S);
        assert_eq!(inputs.someone, None);
        assert_eq!(inputs.faces, None);
        assert_eq!(inputs.asleep, None);
        // A reading from the future (another clock) is not taken.
        assert_eq!(readings.inputs(true, S - 1).privacy_open, None);
    }

    #[test]
    fn the_slide_closed_is_read_from_the_gate() {
        let mut readings = all_clear(S);
        readings.privacy(&senses(false), S);
        assert_eq!(
            may_request(&readings.inputs(true, S)),
            Err(Closed::PrivacyClosed)
        );
        // An invalid word is not known, never open.
        let bad = GateSenses {
            open: false,
            why: None,
            name: false,
        };
        readings.privacy(&bad, S);
        assert_eq!(
            may_request(&readings.inputs(true, S)),
            Err(Closed::PrivacyUnknown)
        );
    }

    #[test]
    fn nobody_is_read_from_presence_and_faces() {
        let mut readings = all_clear(S);
        readings.presence(
            &RoomPresence {
                someone: false,
                someone_now: None,
                nobody_s: 30,
                seen_empty: false,
                by: None,
            },
            S,
            S,
        );
        assert_eq!(may_request(&readings.inputs(true, S)), Err(Closed::Nobody));

        let mut readings = all_clear(S);
        readings.faces(&Faces { faces: Vec::new() }, S);
        assert_eq!(may_request(&readings.inputs(true, S)), Err(Closed::Nobody));

        // Two faces, or a face nobody remembers: no stranger check, open.
        let mut readings = all_clear(S);
        readings.faces(
            &Faces {
                faces: vec![face("f1"), face("f2")],
            },
            S,
        );
        assert_eq!(may_request(&readings.inputs(true, S)), Ok(()));
        assert_eq!(readings.on_track(S).track, None);
    }

    /// A turn away of a few seconds is no leaving: the gate reads someone
    /// through it (`pai_msgs::HeldPresence`), though the eyes say nobody 3.5
    /// or 5 s after the last evidence once they see the room empty; 20 s of nobody
    /// is nobody, as before (#11135's review).
    #[test]
    fn a_turn_away_is_still_someone_and_twenty_seconds_of_nobody_is_nobody() {
        let presence = |someone: bool, nobody_s: u32| RoomPresence {
            someone,
            someone_now: Some(someone),
            nobody_s,
            seen_empty: false,
            by: someone.then_some(SeenBy::Face),
        };
        let mut readings = all_clear(S);
        readings.presence(&presence(true, 0), 2 * S, 2 * S);
        readings.presence(&presence(false, 6), 3 * S, 3 * S);
        assert_eq!(readings.inputs(true, 3 * S).someone, Some(true));
        readings.presence(&presence(false, 19), 4 * S, 4 * S);
        assert_eq!(readings.inputs(true, 4 * S).someone, Some(true));
        readings.presence(&presence(false, 20), 5 * S, 5 * S);
        assert_eq!(readings.inputs(true, 5 * S).someone, Some(false));
    }

    #[test]
    fn a_guest_who_sits_down_is_seen_as_the_owner_was() {
        // The owner (f1) at 1 s; they leave, and a guest (f2) sits down.
        let mut readings = all_clear(S);
        readings.faces(&Faces { faces: Vec::new() }, S + 10);
        readings.faces(
            &Faces {
                faces: vec![face("f2")],
            },
            S + 20,
        );
        assert_eq!(may_request(&readings.inputs(true, S + 30)), Ok(()));
        assert_eq!(
            readings.on_track(S + 30).track.map(|track| track.id),
            Some("f2".to_owned())
        );
    }

    #[test]
    fn asleep_is_read_from_expression() {
        let mut readings = all_clear(S);
        readings.expression(&state(Some(true)), S);
        assert_eq!(may_request(&readings.inputs(true, S)), Err(Closed::Asleep));
        // Expression planning no idle layer this step says nothing of sleep:
        // awake by its word.
        readings.expression(&state(None), S);
        assert_eq!(may_request(&readings.inputs(true, S)), Ok(()));
        // A disabled Expression says nothing of sleep: not known.
        let mut off = state(Some(false));
        off.enabled = false;
        readings.expression(&off, S);
        assert_eq!(
            may_request(&readings.inputs(true, S)),
            Err(Closed::SleepUnknown)
        );
    }
}
