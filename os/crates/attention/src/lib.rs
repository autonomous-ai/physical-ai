//! pai-attention: one focus, who the lamp attends to (Brain v3,
//! `docs/brain-v3.md`, `docs/attention-focus.md`).
//!
//! It reads the eyes' faces (`humans/faces/tracked`), the lamp's name
//! rising (`name/heard`: its first sign, while it is still being said), a line
//! as it begins (`hearing/turn`), the verdict on a line (`call/verdict`: called
//! by its name, or not for the lamp) and whether a conversation is open
//! (`world/state`), and
//! says one focus on `attention/focus`, kept: the face the lamp attends to
//! and why. In order:
//!
//! 1. **called**: the one who called the lamp by its name. On the first
//!    `call/verdict` of a line called by the name, as it is read,
//!    the face in view whose mouth is speaking, else the one looking at the
//!    lamp, else the largest. Kept while a conversation is open, or for
//!    [`CALLED_US`] after the call, while that face is in view. The name's
//!    first sign picks the caller the same way, earlier, and holds them for
//!    [`RISING_US`] alone: a glance, which the line's call then keeps.
//! 2. **heard**: the one who says the line the lamp hears now ([`Attention::line_heard`]),
//!    from its first sound, before any word of it is known, until it is settled that
//!    the line was not for the lamp, or one that was is over ([`Attention::line_settled`]).
//! 3. **speaking**: a face whose mouth the eyes judge speaking.
//! 4. **facing**: a face looking at the lamp (`looking`, else `facing`).
//! 5. **arrived**: the newest face to come into view, of those the world says are near
//!    (`world/state`'s `people`). Passers-by far off take no focus by being new.
//!
//! **It holds.** The focus moves to another face only for a reason higher in
//! that order than the focused face has now, or when the focused face has
//! been out of view for [`GONE_US`]. So it does not flip with every look.
//! While the lamp speaks, only a call moves it from a face still in view: the
//! head stays with the one it talks to, and its motor's sound does not cut
//! the answer.
//!
//! **Among people who talk with each other** (`world/state`'s `room: busy`, with no conversation open) it leaves them
//! alone: only who calls, who is turned to the lamp and who has come to it is attended to.
//!
//! It also aims the head (`body/gaze_command`, `pai-body` its reader): after
//! each look of the eyes, the focused face as a sight when it is in that look
//! and near enough ([`NEAR`]). A look with no face at all, while the eyes see
//! a person near (`humans/bodies/tracked`), aims at where that person's head
//! must be ([`head_of`]): someone close at the desk, their face above the
//! picture, is looked up at until the face is in it, and the face then takes
//! over. Else no face; and no face once when the looks stop while it aims at
//! someone ([`Attention::looks_stopped`]). A face is the eyes' passing id: the focus never carries
//! a name.
//!
//! **The stream may attend to something else** (`world/state`'s `signals.mind`, contract
//! 0.152): a thing, or nothing, lost in thought. Once it turns to that after
//! someone became the focus, the head no longer follows them, until they call
//! the lamp, speak, or a conversation opens, or the stream comes back to a
//! person ([`Attention::attends`]). They stay the focus, and their face is still
//! said with the aim: it only says that the head is to let go of them
//! ([`Gaze::let_go`]). Someone new is looked at first, since the stream didn't know of
//! them.
//!
//! Turning to someone is asked of the shared action layer (`act/request`,
//! `pai-act` its reader, rank 3): once each time the focus moves to a person
//! who called, came, or speaks, and once a line heard ([`Attention::ask`]): a `look` with that reason
//! (`args.why`) and the turn's length (`args.lasts_ms`, [`TURN_MS`]), the shape
//! `pai-act` takes (#12651). `pai-act` then holds the head for the turn against the
//! stream's and the reflexes' moves, and cuts one under way.
use pai_bus::{Declaration, Kind};
use pai_msgs::{
    ActFrom, ActRequest, ActionKind, AttendsTo, Body, Face, Faces, FacesAged, Place, SpeakingState,
    StepAction, ThoughtAttends, WorldPerson,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::time::Duration;

mod world_in;
pub use world_in::WorldIn;

/// The bus name pai-attention publishes under.
pub const PUBLISHER: &str = "attention";
/// The bus name it reads under.
pub const SUBSCRIBER: &str = "attention";
/// Every name pai-attention publishes under.
pub const PUBLISHERS: [&str; 1] = [PUBLISHER];
/// Every name it subscribes under.
pub const SUBSCRIBERS: [&str; 1] = [SUBSCRIBER];

/// A face not seen for this long is out of view.
pub const GONE_US: u64 = 1_000_000;
/// Who called stays the focus this long after the call, with no
/// conversation open: as a call carries for 15 s in the voice
/// (`CALL_CARRIES_FOR`).
pub const CALLED_US: u64 = 15_000_000;
/// A rising name (`name/heard`: the first sign of the lamp's name, while
/// it is still being said) holds its caller this long. A first sign can be a
/// near miss, so it is a glance's worth and no more; the line heard called by
/// the name ([`Attention::line_called`]) holds the caller for [`CALLED_US`].
pub const RISING_US: u64 = 2_000_000;
/// A rising name that began longer ago than this is no call to turn to now,
/// as the body takes `name/heard` (`pai_body::name_in`).
pub const RISING_FRESH_MS: u32 = 1_500;
/// A call is matched to the faces seen this close to it.
pub const CALL_LOOK_US: u64 = 500_000;
/// With no look of the eyes for this long they have stopped: the camera is
/// closed or failed. Longer than any wait between two looks while a face is
/// in view.
pub const LOOKS_STOPPED_US: u64 = 2_000_000;
/// How many heard lines' calls are remembered, so a line said again takes
/// nothing more ([`Attention::line_called`]).
pub const LINES_CALLED_KEPT: usize = 16;
/// A face out of view this long is forgotten.
const FORGET_US: u64 = 10 * GONE_US;
/// A face smaller than this share of the picture's height is somebody across
/// the room: the head is not turned to them, unless they call it. The eyes' own aim drew the line
/// here (`pai_eyes::sight::LEAST_SIZE`).
pub const NEAR: f32 = 0.15;
/// Every turn's cause: one, so that to `pai-act` a turn to a second person
/// is the same plan as the first's and follows it, where another cause at the
/// same rank would be passed over as `busy` (Reviewer 4's note 2 on #12671).
/// The reason is in `args.why`.
pub const TURN_CAUSE: &str = "attention";
/// How long a turn to someone holds the head, as `pai-act` takes it
/// (`args.lasts_ms`): the gaze's own turn, 2 s (Quiet 2's 14:48 on #12464).
pub const TURN_MS: u64 = 2_000;
/// A person's body read longer ago than this is not aimed at: a look's
/// body comes with it, a few tens of ms apart.
pub const PERSON_FRESH_US: u64 = 500_000;
/// A body point the model is less sure of than this is not used.
pub const POINT_SURE: f32 = 0.3;
/// The camera's picture is 4:3 (1280 by 960): a length across, as a share of
/// the width, is this many times that share of the height.
const WIDTH_TO_HEIGHT: f32 = 4.0 / 3.0;
/// The middle of a head sits about this many shoulder widths above the line
/// between the shoulders (about 25 cm over 40 cm on an adult).
const HEAD_OVER_SHOULDERS: f32 = 0.6;
/// A face is about this share of the shoulders' width, as tall.
const FACE_OF_SHOULDERS: f32 = 0.5;
/// Said again this often when nothing changes.
pub const HEARTBEAT_US: u64 = 1_000_000;
/// A change is said at most this often.
pub const LEAST_GAP_US: u64 = 100_000;

/// Why the lamp attends to a face, in the order that wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Why {
    Called,
    /// They say the line the lamp hears now (contract 0.142).
    Heard,
    Speaking,
    Facing,
    Arrived,
}

/// The middle of the face's box, each 0 to 1 of the picture, (0, 0) the
/// top left, as the eyes give the box.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aim {
    pub x: f32,
    pub y: f32,
}

/// The focus (`attention/focus`). Kept here until the contract's types are
/// in `pai_msgs`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Focus {
    /// The eyes' passing face id, or none when nobody is in view.
    pub track: Option<String>,
    /// Why this face; none with no face.
    pub why: Option<Why>,
    /// Since when this face is the focus (or nobody is).
    pub since_us: u64,
    /// Where that face is in the picture.
    pub aim: Option<Aim>,
    /// The line they say, as `hearing/turn` names it, while the lamp hears it
    /// and whatever the why: one who called is still heard at each line of the
    /// talk (contract 0.142). Absent when they say none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// When it was said, on the host's monotonic clock (on the scene's with
    /// `--clock-file`).
    pub at_us: u64,
}

impl Focus {
    pub const TYPE: &str = "pai_msgs/AttentionFocus";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "attention/focus";

    /// The newest replaces the last; said on change and each second.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Duration::from_secs(1))
    }

    /// A face with a reason, or neither; an aim inside the picture.
    pub fn check(&self) -> Result<(), String> {
        if self.track.is_some() != self.why.is_some() {
            return Err("a track needs its why, and a why its track".to_owned());
        }
        if self.line.is_some() && self.track.is_none() {
            return Err("a line needs the track of who says it".to_owned());
        }
        if let Some(aim) = self.aim
            && !((0.0..=1.0).contains(&aim.x) && (0.0..=1.0).contains(&aim.y))
        {
            return Err(format!("aim ({}, {}) is outside the picture", aim.x, aim.y));
        }
        Ok(())
    }
}

/// Where the face to look at is, in the shape `pai-body` takes a sight
/// (`pai_body::gaze::Sight`): its centre from the middle of the picture, -1
/// left or top to 1 right or bottom, and past them across for a face whose middle
/// is outside the picture; its height as a share of the picture's;
/// and `turned`, which the faces don't carry and the body doesn't read, so 0.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub turned: f32,
}

/// The head's aim (`body/gaze_command`): the face to look at, or none. A look
/// with none is no move: the body holds its aim, and after a while lets go.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gaze {
    pub face: Option<Sight>,
    /// How old the look's picture was when this was said, in milliseconds, so
    /// the body can aim from where the head pointed then (contract 0.125).
    /// Absent when not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age_ms: Option<u32>,
    /// The face is there, but the head isn't to follow it now: the stream
    /// attends to something else (contract 0.143). Absent when it is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub let_go: bool,
    /// The thing the stream attends to instead, where its picture has it
    /// (contract 0.134): the head goes there and stays while this is said.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thing: Option<Thing>,
}

/// A thing in the picture, as a face is ([`Sight`]): from the middle, -1 to 1
/// across and down.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Thing {
    pub x: f32,
    pub y: f32,
    /// How old its picture was when this was said, in milliseconds.
    pub age_ms: u32,
    /// Which look it is: the same number is the same look said again.
    pub look: u32,
    /// How long ago the stream turned to it, in milliseconds, however often it was named since.
    /// Absent when not known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named_ms: Option<u32>,
}

impl Gaze {
    pub const TYPE: &str = pai_msgs::body_command::GAZE_TYPE;
    pub const TOPIC: &str = pai_msgs::body_command::GAZE_TOPIC;

    /// The body's own: the newest replaces the last, and each lasts 250 ms.
    pub fn declaration() -> Declaration {
        pai_msgs::body_command::gaze()
    }
}

/// A face as last seen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    aim: Aim,
    /// Where the whole face's middle is across the picture, 0 to 1, and past them for one the
    /// picture's side cuts ([`Face::middle_across`]): what the head turns by.
    across: f32,
    area: f32,
    /// The box's height, as a share of the picture's.
    height: f32,
    speaking: bool,
    /// Turned to the lamp, as two looks in a row had it ([`Self::turns_from`]).
    facing: bool,
    /// As the newest look had it.
    faced: bool,
    first_us: u64,
    last_us: u64,
}

impl Seen {
    /// Whether they were in view at `at_us`.
    fn near(&self, at_us: u64) -> bool {
        self.last_us.abs_diff(at_us) <= CALL_LOOK_US
            || (self.last_us <= at_us && at_us - self.last_us <= GONE_US)
    }

    fn of(face: &Face, first_us: u64, at_us: u64) -> Self {
        let clamp = |v: f32| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        };
        let (xmin, xmax) = (clamp(face.xmin), clamp(face.xmax));
        let (ymin, ymax) = (clamp(face.ymin), clamp(face.ymax));
        Self {
            aim: Aim {
                x: (xmin + xmax) / 2.0,
                y: (ymin + ymax) / 2.0,
            },
            across: Some(face.middle_across())
                .filter(|across| across.is_finite())
                .unwrap_or(0.5),
            area: (xmax - xmin).max(0.0) * (ymax - ymin).max(0.0),
            height: (ymax - ymin).max(0.0),
            speaking: face
                .speaking
                .as_ref()
                .is_some_and(|speaking| speaking.state == SpeakingState::Yes),
            facing: face.turned_to_lamp().unwrap_or(false),
            faced: face.turned_to_lamp().unwrap_or(false),
            first_us,
            last_us: at_us,
        }
    }

    /// Turned to it, or just turning: who calls it looks up as they do, and two looks are half a second.
    fn looks_up(&self) -> bool {
        self.facing || self.faced
    }

    /// One look alone is no turn: of somebody who looks at the lamp 7 in 100 said that they don't, with both beside it saying that they do
    /// (28 Dec). So whoever `was` turned to it still is until a second look says otherwise, and the same the other way round. Looks
    /// that can't tell are of one who doesn't: of somebody turned right away the marks can't be read.
    fn turns_from(&mut self, was: &Self) {
        if self.faced != was.faced {
            self.facing = was.facing;
        }
    }
}

/// The focus as it is worked out: the face, why, since when.
#[derive(Clone, Debug, PartialEq)]
struct Held {
    track: String,
    why: Why,
    since_us: u64,
}

/// Who says the line the lamp hears now.
#[derive(Clone, Debug, PartialEq)]
struct Speaker {
    track: String,
    line: String,
    /// Seen speaking, not only looking at the lamp.
    by_mouth: bool,
}

/// What pai-attention knows, and the focus it holds.
#[derive(Debug, Default)]
pub struct Attention {
    seen: BTreeMap<String, Seen>,
    /// Who called, and when.
    called: Option<(String, u64)>,
    /// When the newest call was heard, if nobody was seen to have made it yet.
    called_unseen: Option<u64>,
    /// Who was in view as the newest call was heard.
    there: HashSet<String>,
    /// Of those, who didn't make it: the eyes saw nobody in view say its line ([`Self::line_said`]).
    not_them: HashSet<String>,
    /// Who the name's first sign picked, and when: for [`RISING_US`] they
    /// alone are `called`, and then the line's caller above counts again.
    rising: Option<(String, u64)>,
    /// The newest heard lines a call was taken from, and when it was ([`Self::line_called`]).
    lines_called: std::collections::VecDeque<(String, Option<u64>)>,
    /// Who says the line heard now ([`Self::line_heard`]).
    speaker: Option<Speaker>,
    /// The newest line it was settled what it was: no look for it any more.
    line_settled: Option<String>,
    /// The line the last look for one heard was asked for ([`Self::ask`]).
    line_asked: Option<String>,
    conversation_open: bool,
    /// The room is busy with talk that isn't for the lamp ([`Self::room_busy`]).
    room_busy: bool,
    /// Whether the lamp speaks now ([`Self::lamp_speaks`]).
    lamp_speaks: bool,
    held: Option<Held>,
    /// Since when nobody is the focus.
    nobody_since: Option<u64>,
    /// The last focus said, and when.
    said: Option<(Focus, u64)>,
    /// When the eyes last looked (any faces, or none).
    looked_us: Option<u64>,
    /// How old that look's picture already was, if the eyes said.
    looked_age_ms: Option<u32>,
    /// Whether the last aim made was at someone ([`Self::aim`]).
    aimed_at_someone: bool,
    /// The face the last turn was asked for, and why ([`Self::ask`]).
    asked: Option<(String, Why)>,
    /// When the call was heard that the last turn was for ([`Self::called`]), if it was for one.
    call_turned_to: Option<u64>,
    /// The last turn was the name's first sign's, and the line that calls hasn't come yet: that
    /// call's turn is made then.
    sign_turned: bool,
    /// Whether someone is at the lamp, as `world/state`'s `here` says it.
    here: Option<bool>,
    /// Someone came to an empty desk, and no turn has been asked since.
    came: bool,
    /// Who has been near since somebody came, by their track: one of them
    /// back in view hasn't come again ([`Self::ask`]).
    stay: HashSet<String>,
    /// Those of them who came near beside somebody else, and have not been
    /// turned to for it.
    arrivals: HashSet<String>,
    /// Whose each face in the newest look is, by the eyes' id for it: their
    /// track in `world/state`'s `people`, and since when they have been here.
    whose: HashMap<String, (String, u64)>,
    /// Those of them the world says are near enough to sit at the desk.
    near: HashSet<String>,
    /// The newest lines heard to begin, and who was taken to say each: whom one was for is often told once the next has begun.
    saying: std::collections::VecDeque<(String, String)>,
    /// Who talks with somebody else: the last line of theirs that was judged was for another person, and since then they
    /// said none to the lamp and didn't call it ([`Self::line_was_for`]).
    with_others: HashSet<String>,
    /// How many turns have been asked since it started, for each ask's id.
    asks: u64,
    /// Where the newest person's head must be ([`head_of`]), and when it
    /// was read: none when the newest run found nobody near.
    person: Option<(Sight, u64)>,
    /// What the stream attends to ([`Self::attends`]).
    attends: Option<Attends>,
    /// How many looks at a thing there have been.
    things: u32,
}

/// What the stream attends to, on this part's own clock: its own stamps may
/// be on another one.
#[derive(Clone, Debug)]
struct Attends {
    to: AttendsTo,
    /// The step that named it, as said: another one is a new turn.
    step: String,
    /// When the newest step that chose it began: who came after is news to it.
    chosen_us: u64,
    /// When the step that named it first began, where that is known.
    named_us: Option<u64>,
    /// When it was last read.
    last_us: u64,
    /// Where the thing is, when the picture that shows it was taken, and which
    /// look at a thing it is.
    at: Option<(Place, u64, u32)>,
    /// That picture's time as the stream says it, on its clock: another one is
    /// another look.
    picture: Option<u64>,
}

impl Attention {
    pub fn new() -> Self {
        Self::default()
    }

    /// As [`Self::faces`], with how old the look's picture was at `at_us`.
    pub fn faces_aged(&mut self, look: &FacesAged, at_us: u64) {
        self.faces(&look.faces, at_us);
        self.looked_age_ms = look.age_ms;
    }

    /// Whose the faces of the next look are (`world/state`'s `people`), read at
    /// `now_us`. The world keeps one track for somebody whose face the eyes lose
    /// and find under another id, also beside somebody else. Once the eyes know who somebody is who
    /// came back, it gives them the track they had before: what is held of them goes on under it.
    pub fn people(&mut self, people: &[WorldPerson], now_us: u64) {
        for person in people {
            for id in &person.ids {
                let was = self.track_of(id);
                if !people.iter().any(|other| other.track == was) {
                    self.renamed(&was, &person.track);
                }
            }
        }
        self.whose = people
            .iter()
            .flat_map(|person| {
                let since_us = now_us.saturating_sub(u64::from(person.here_s) * 1_000_000);
                let whose = (person.track.clone(), since_us);
                person.ids.iter().map(move |id| (id.clone(), whose.clone()))
            })
            .collect();
        // Whom one look missed is where they were, for as long as they count as in view.
        let missed = |track: &String| {
            let seen = self.seen.get(track);
            seen.is_some_and(|seen| now_us.saturating_sub(seen.last_us) < GONE_US)
                && !people.iter().any(|person| person.track == *track)
        };
        let still: Vec<String> =
            (self.near.iter().filter(|track| missed(track)).cloned()).collect();
        self.near = (people.iter().filter(|person| person.near))
            .map(|person| person.track.clone())
            .chain(still)
            .collect();
        // Somebody new at the desk beside somebody who sits there. A face far off is nobody who came:
        // an office has hundreds of them in half an hour, each with an id of its own.
        let beside = !self.near.is_disjoint(&self.stay);
        for track in &self.near {
            if self.stay.insert(track.clone()) && beside {
                self.arrivals.insert(track.clone());
            }
        }
    }

    /// The track `id` is known by: the world's, or the id where it says none.
    fn track_of(&self, id: &str) -> String {
        self.whose
            .get(id)
            .map_or_else(|| id.to_owned(), |(track, _)| track.clone())
    }

    /// Who was `old` is `new` from now on: seen since the earlier of the two, and still the focus,
    /// the caller, the one speaking and the one turned to, whichever they were.
    fn renamed(&mut self, old: &str, new: &str) {
        if let Some(mut was) = self.seen.remove(old) {
            if let Some(seen) = self.seen.get(new) {
                was.first_us = was.first_us.min(seen.first_us);
            }
            self.seen.insert(new.to_owned(), was);
        }
        let held = self.held.iter_mut().map(|held| &mut held.track);
        let asked = self.asked.iter_mut().map(|(asked, _)| asked);
        let called = self.called.iter_mut().chain(self.rising.iter_mut());
        let speaker = self.speaker.iter_mut().map(|speaker| &mut speaker.track);
        let saying = self.saying.iter_mut().map(|(_, track)| track);
        for track in (held.chain(asked))
            .chain(called.map(|(caller, _)| caller))
            .chain(speaker.chain(saying))
        {
            if track == old {
                new.clone_into(track);
            }
        }
        for kept in [
            &mut self.stay,
            &mut self.arrivals,
            &mut self.there,
            &mut self.not_them,
            &mut self.with_others,
        ] {
            if kept.remove(old) {
                kept.insert(new.to_owned());
            }
        }
    }

    /// A look of the eyes at `at_us`: every face in it is seen now, and kept by
    /// its track ([`Self::people`]). Where the world says none, a face that
    /// follows an earlier one (`follows`) keeps that one's first sight, and the
    /// focus and the caller move to it.
    pub fn faces(&mut self, faces: &Faces, at_us: u64) {
        self.looked_us = Some(at_us);
        self.looked_age_ms = None;
        for face in &faces.faces {
            if face.id.is_empty() {
                continue;
            }
            let track = self.track_of(&face.id);
            let mut first = self
                .seen
                .get(&track)
                .map(|seen| seen.first_us)
                .or_else(|| self.whose.get(&face.id).map(|(_, since_us)| *since_us));
            let was = face.follows.as_deref().map(|old| self.track_of(old));
            if let Some(old) = was.as_ref().filter(|old| **old != track) {
                self.renamed(old, &track);
                first = self.seen.get(&track).map(|seen| seen.first_us).or(first);
            }
            let mut seen = Seen::of(face, first.unwrap_or(at_us), at_us);
            if let Some(was) =
                (self.seen.get(&track)).filter(|was| at_us.saturating_sub(was.last_us) < GONE_US)
            {
                seen.turns_from(was);
            }
            self.seen.insert(track, seen);
        }
    }

    /// The surest body the eyes see, and when they said so: where that person's
    /// head must be, if they are near. None once nobody's is in view.
    pub fn body(&mut self, surest: Option<(&Body, u64)>) {
        self.person = surest.and_then(|(body, at_us)| Some((head_of(body)?, at_us)));
    }

    /// The lamp's name heard at `at_us`: who called is the face seen then
    /// whose mouth is speaking, else the one looking at the lamp, else the
    /// largest. Nobody in view, or somebody who may be passing by: the call waits for its caller too
    /// ([`Self::caller_seen`]).
    pub fn name_heard(&mut self, at_us: u64) {
        self.not_them.clear();
        self.there = (self.seen.iter())
            .filter(|(_, seen)| seen.near(at_us))
            .map(|(track, _)| track.clone())
            .collect();
        let caller = self.caller(at_us);
        let sure = caller
            .as_ref()
            .is_some_and(|caller| !self.passes_by(caller));
        self.called_unseen = (!sure).then_some(at_us);
        if let Some(caller) = caller {
            self.called = Some((caller, at_us));
            // The line's call takes over from the glance.
            self.rising = None;
        }
    }

    /// By its sound and the lips in view it is known who said `line` (`world/state`'s `happened`, also when that comes
    /// later than its end): the face `by`, or nobody in view. Did it call, whoever was turned to at the name was a
    /// guess. Said by nobody in view, they are let go of, and the call waits for its caller, who is none of those who
    /// were there, unless their mouth is seen to speak. Said by somebody else, or by them after all, it is theirs.
    pub fn line_said(&mut self, line: &str, by: Option<&str>) {
        let mut lines = self.lines_called.iter();
        let called = lines.find(|(called, _)| called == line);
        let Some(at) = called.and_then(|(_, at)| *at) else {
            return;
        };
        if let Some(face) = by {
            let track = self.track_of(face);
            let holds = self.called.as_ref().is_some_and(|(_, then)| *then == at);
            if (holds || self.called_unseen == Some(at)) && self.seen.contains_key(&track) {
                self.not_them.remove(&track);
                self.called = Some((track, at));
                self.called_unseen = None;
            }
            return;
        }
        let there = &self.there;
        let guess = (self.called).take_if(|(who, then)| *then == at && there.contains(who));
        if guess.is_some() {
            self.called_unseen = Some(at);
            self.not_them = std::mem::take(&mut self.there);
        }
    }

    /// A call nobody was seen to make is whose face comes into view while it lasts: it lasts as
    /// any call does, from when it was heard. So is one that went to somebody who may be passing by.
    fn caller_seen(&mut self, now_us: u64) {
        let Some(at) = self.called_unseen else {
            return;
        };
        if !self.conversation_open && now_us.saturating_sub(at) > CALLED_US {
            self.called_unseen = None;
            return;
        }
        let Some(caller) = self.caller(now_us) else {
            return;
        };
        if !self.passes_by(&caller) {
            self.called = Some((caller, at));
            self.called_unseen = None;
        }
    }

    /// Whether this may be somebody passing by: far off, and neither speaking nor looking at the lamp.
    fn passes_by(&self, track: &str) -> bool {
        let seen = &self.seen[track];
        let near = self.whose.is_empty() || self.near.contains(track);
        !(seen.speaking || seen.facing || near)
    }

    /// The lamp's name rising at `now_us` (`name/heard`, read on this part's
    /// own clock as it comes, `ago_ms` after the name began): who calls is
    /// picked as [`Self::name_heard`] picks, and is the focus for
    /// [`RISING_US`], so the head glances to them while the name is still
    /// being said. The line's caller, if another face, is kept apart and is
    /// `called` again once the glance is over. A stale one (over
    /// [`RISING_FRESH_MS`]) is no call, and a call the line already made of
    /// the same face is not cut short.
    pub fn name_rising(&mut self, ago_ms: u32, now_us: u64) {
        // While the lamp speaks a first sign makes no glance: a near miss
        // would swing the head over its own words. A real call still moves
        // it, by the line's call.
        if ago_ms > RISING_FRESH_MS || self.lamp_speaks {
            return;
        }
        let Some(caller) = self.caller(now_us) else {
            return;
        };
        // The one the line's call holds already: nothing to glance at.
        let held = self.called.as_ref().is_some_and(|(track, at)| {
            *track == caller && (self.conversation_open || now_us.saturating_sub(*at) <= CALLED_US)
        });
        // The line's caller picked again ends a glance at another face at
        // once: the head goes back to them.
        self.rising = (!held).then_some((caller, now_us));
    }

    /// Who calls at `at_us`: the face seen then whose mouth is speaking, else
    /// the one looking at the lamp, else the largest.
    fn caller(&self, at_us: u64) -> Option<String> {
        let silent = |track: &String, seen: &Seen| self.not_them.contains(track) && !seen.speaking;
        self.seen
            .iter()
            .filter(|(track, seen)| seen.near(at_us) && !silent(track, seen))
            .max_by(|(a_id, a), (b_id, b)| {
                (a.speaking, a.looks_up())
                    .cmp(&(b.speaking, b.looks_up()))
                    .then(same_area(a.area).cmp(&same_area(b.area)))
                    .then(b_id.cmp(a_id))
            })
            .map(|(id, _)| id.clone())
    }

    /// A line called by the lamp's name (`call/verdict`), read at
    /// `now_us` on this part's own clock: who called is the face seen as it
    /// is read, as [`Self::name_heard`] takes it. Once per line: the same
    /// line said again (at the name, and as it ends) takes nothing more, so
    /// the final say can't pick the caller again seconds later. The line's
    /// own `start_us` is not used: it is the voice's clock, and faces are
    /// only kept as last seen, so a name heard over half a second into the
    /// line would find no face near its start.
    pub fn line_called(&mut self, line: &str, now_us: u64) {
        if self.lines_called.iter().any(|(called, _)| called == line) {
            return;
        }
        self.lines_called.push_back((line.to_owned(), Some(now_us)));
        while self.lines_called.len() > LINES_CALLED_KEPT {
            self.lines_called.pop_front();
        }
        self.name_heard(now_us);
        // Whose mouth was seen to say it is known, and by now it's shut: the one who called isn't guessed anew.
        let said_it = (self.speaker.as_ref()).filter(|who| who.line == line && who.by_mouth);
        if let Some(track) = said_it.map(|who| who.track.clone()) {
            self.called = Some((track, now_us));
            self.called_unseen = None;
        }
    }

    /// A line called before this part began: not answered now, nor when it is
    /// told again.
    fn line_called_before(&mut self, line: &str) {
        self.lines_called.push_back((line.to_owned(), None));
    }

    /// Whether someone is at the lamp (`world/state`'s `here`, which keeps them
    /// a minute past the last sight or sound of them). From nobody to someone,
    /// they have come; what is not known is no coming.
    pub fn here(&mut self, someone: Option<bool>) {
        if someone == Some(false) {
            self.nobody_here();
        }
        if someone != Some(true) {
            self.came = false;
        } else if self.here == Some(false) {
            self.came = true;
        }
        self.here = someone;
    }

    /// Nobody is here any more: whoever comes next has come.
    fn nobody_here(&mut self) {
        self.stay.clear();
        self.arrivals.clear();
        self.with_others.clear();
    }

    /// What the stream attends to (its word in `world/state`), read at `now_us`. Said
    /// again each second, it is the same turn of its attention for as long as
    /// the step that named it is the same.
    pub fn attends(&mut self, said: &ThoughtAttends, now_us: u64) {
        self.attends_aged(said, None, None, None, now_us);
    }

    /// As [`Self::attends`], with how old its picture was as it was said: a
    /// place in a picture is of use only with the moment it was taken. Said
    /// again it is the same look, until the stream gives a place in a newer
    /// picture.
    /// `chosen_age_us` is how long ago the newest step that said it began: that
    /// step knew who was there by then, and nobody who came later.
    /// `named_age_us` is how long ago the first one did.
    pub fn attends_aged(
        &mut self,
        said: &ThoughtAttends,
        age_us: Option<u64>,
        chosen_age_us: Option<u64>,
        named_age_us: Option<u64>,
        now_us: u64,
    ) {
        let was = self
            .attends
            .as_ref()
            .filter(|was| was.step == said.step && was.to == said.to && was.held(now_us));
        // A thing it hasn't found yet is no thing let go of: until its place is known the head stays where the last one was. Each thought may
        // name one thing in other words, and between two names the head went home and out again (29 Dec, #13080).
        let last = (self.attends.as_ref())
            .filter(|last| last.to == AttendsTo::Thing && last.held(now_us))
            .and_then(|last| last.at)
            .filter(|_| said.to == AttendsTo::Thing);
        self.attends = Some(Attends {
            to: said.to,
            step: said.step.clone(),
            chosen_us: match (chosen_age_us, was) {
                (Some(age), _) => now_us.saturating_sub(age),
                (None, Some(was)) => was.chosen_us,
                (None, None) => now_us,
            },
            named_us: named_age_us.map(|age| now_us.saturating_sub(age)),
            last_us: now_us,
            at: match said.at.zip(age_us) {
                Some((at, age)) => was
                    .filter(|was| was.picture == said.seen_at_us)
                    .and_then(|was| was.at)
                    .or_else(|| {
                        self.things = self.things.wrapping_add(1);
                        Some((at, now_us.saturating_sub(age), self.things))
                    }),
                None => last,
            },
            picture: said.seen_at_us,
        });
    }

    /// The stream attends to nothing it has named, or can't think.
    pub fn attends_to_nothing(&mut self) {
        self.attends = None;
    }

    /// The thing the head is to look at, while the stream attends to it and
    /// nothing calls the head back ([`Self::elsewhere`]).
    fn thing(&self, now_us: u64) -> Option<Thing> {
        let attends = self.attends.as_ref()?;
        let (at, taken_us, look) = attends.at?;
        let ms_ago = |at: u64| u32::try_from(now_us.saturating_sub(at) / 1_000).unwrap_or(u32::MAX);
        self.elsewhere(now_us).then(|| Thing {
            x: at.x * 2.0 - 1.0,
            y: at.y * 2.0 - 1.0,
            age_ms: ms_ago(taken_us),
            look,
            named_ms: attends.named_us.map(ms_ago),
        })
    }

    /// Whether the stream's attention is on a thing or on nothing, and nothing
    /// calls the head back: it chose that after the focus became who it is,
    /// they neither call nor speak, and no conversation is open.
    fn elsewhere(&self, now_us: u64) -> bool {
        let focus_since = match &self.held {
            Some(held) if matches!(held.why, Why::Called | Why::Heard | Why::Speaking) => {
                return false;
            }
            Some(held) => Some(held.since_us),
            // Whoever left calls nothing back.
            None => None,
        };
        !self.conversation_open
            && !self.lamp_speaks
            && self.attends.as_ref().is_some_and(|attends| {
                attends.to != AttendsTo::Person
                    && attends.held(now_us)
                    && focus_since.is_none_or(|since| attends.chosen_us > since)
            })
    }

    /// A line open now (`hearing/turn`, each 100 ms), read at `now_us` on this
    /// part's own clock: who says it is the face whose mouth is speaking, else
    /// the one looking at the lamp, of two the larger. Someone only in view is
    /// nobody's speaker: the voice may be another's, out of the picture. A
    /// mouth seen later in the line corrects one picked for looking. While the
    /// lamp speaks nobody is taken: its motor's sound cut its own words, and
    /// the lamp's name still turns it.
    ///
    /// Someone picked for looking is a guess: the line may be a sound of the
    /// room, or another's. So it takes nobody while the stream attends to
    /// something else ([`Self::elsewhere`]), or each sound would send the head
    /// to whoever is there and home again.
    pub fn line_heard(&mut self, line: &str, now_us: u64) {
        if self.lamp_speaks || self.line_settled.as_deref() == Some(line) {
            return;
        }
        let known = self.speaker.as_ref().filter(|who| who.line == line);
        if known.is_some_and(|who| who.by_mouth) {
            return;
        }
        let elsewhere = self.elsewhere(now_us);
        // Nobody's mouth is seen to move, and whom it is with looks at it: a sound is no reason to turn from them to a larger face.
        // A call by its name is: whoever is with it needn't call.
        let with = self.held.as_ref().map(|held| &held.track).filter(|track| {
            let seen = self.seen.get(*track);
            seen.is_some_and(|seen| seen.facing && seen.near(now_us))
        });
        let caller = self.caller(now_us);
        let by_mouth = |track: &String| self.seen.get(track).is_some_and(|seen| seen.speaking);
        let picked = match with {
            Some(with) if !caller.as_ref().is_some_and(by_mouth) => Some(with.clone()),
            _ => caller,
        };
        let picked = picked.and_then(|track| {
            let seen = self.seen.get(&track)?;
            (seen.speaking || (seen.facing && !elsewhere)).then_some(Speaker {
                by_mouth: seen.speaking,
                line: line.to_owned(),
                track,
            })
        });
        if let Some(who) = &picked {
            self.saying.retain(|(said, _)| said != line);
            self.saying.push_back((line.to_owned(), who.track.clone()));
            while self.saying.len() > LINES_CALLED_KEPT {
                self.saying.pop_front();
            }
        }
        // They go on talking with somebody else: the look they got at the first of it is enough.
        let picked = picked.filter(|who| !self.talks_on(&who.track));
        // Whoever was picked for looking stays, unless a mouth says otherwise.
        if known.is_none() || picked.as_ref().is_some_and(|who| who.by_mouth) {
            self.speaker = picked;
        }
    }

    /// `line` holds nobody any more: it was not for the lamp (`call/verdict`'s
    /// `settled`), it was and is over, or it had no words. After one for the
    /// lamp its call and the talk hold them; one that was not lets them go.
    pub fn line_settled(&mut self, line: &str) {
        if self.speaker.as_ref().is_some_and(|who| who.line == line) {
            self.speaker = None;
        }
        self.line_settled = Some(line.to_owned());
    }

    /// Whom `line` was for, once that is judged (`call/verdict`): the lamp, somebody else, or neither (`None`: nobody spoke, or
    /// nobody could tell). A friend looks up at a voice, and not again at each sentence somebody says to the one beside them (the PM
    /// on #13196, 30 December: a hundred turns an hour for a line that began, among people busy with each other).
    pub fn line_was_for(&mut self, line: &str, the_lamp: Option<bool>) {
        let Some((_, track)) = self.saying.iter().find(|(said, _)| said == line) else {
            return;
        };
        match the_lamp {
            Some(true) => {
                self.with_others.remove(track);
            }
            Some(false) => {
                self.with_others.insert(track.clone());
            }
            None => {}
        }
    }

    /// Whether what `track` says now goes on with a talk of theirs with somebody else. Never while the lamp is in a talk itself.
    fn talks_on(&self, track: &str) -> bool {
        !self.conversation_open && self.with_others.contains(track)
    }

    /// Whether the room is busy (`world/state`'s `room`): several lines lately, and none of them for the lamp.
    pub fn room_busy(&mut self, busy: bool) {
        self.room_busy = busy;
    }

    /// Whether a conversation is open (`world/state`'s `conversation_open`).
    pub fn conversation(&mut self, open: bool) {
        self.conversation_open = open;
    }

    /// Whether the lamp speaks now (`world/state`'s `self.doing`).
    pub fn lamp_speaks(&mut self, speaks: bool) {
        self.lamp_speaks = speaks;
    }

    fn in_view(&self, now_us: u64) -> impl Iterator<Item = (&String, &Seen)> {
        self.seen
            .iter()
            .filter(move |(_, seen)| now_us.saturating_sub(seen.last_us) < GONE_US)
    }

    /// Whether people here are busy with each other, and none of them with the lamp.
    fn among_themselves(&self) -> bool {
        self.room_busy && !self.conversation_open
    }

    /// The best reason `track` has now, if any. While people are busy with each other, each sentence and each mouth that
    /// moves is theirs, and a new face is somebody walking past: only who calls, who is turned to the lamp, and who has
    /// come to it where nobody was, is a reason. Turned to every one of them, the head went to and fro 219 times in two
    /// hours of an office (28 Dec).
    fn reason(&self, track: &str, seen: &Seen, now_us: u64) -> Option<Why> {
        let why = self.any_reason(track, seen, now_us)?;
        let with_it = why == Why::Called || seen.facing || self.came;
        (with_it || !self.among_themselves()).then_some(why)
    }

    fn any_reason(&self, track: &str, seen: &Seen, now_us: u64) -> Option<Why> {
        // A rising name's caller, for its glance, else the line's.
        let rising = self
            .rising
            .as_ref()
            .filter(|(_, at)| now_us.saturating_sub(*at) <= RISING_US);
        let called = match rising {
            Some((caller, _)) => caller == track,
            None => self.called.as_ref().is_some_and(|(caller, at)| {
                caller == track
                    && (self.conversation_open || now_us.saturating_sub(*at) <= CALLED_US)
            }),
        };
        let newest = self
            .in_view(now_us)
            .filter(|(id, _)| self.whose.is_empty() || self.near.contains(*id))
            .max_by(|(a_id, a), (b_id, b)| a.first_us.cmp(&b.first_us).then(b_id.cmp(a_id)))
            .is_some_and(|(id, _)| id == track);
        if called {
            Some(Why::Called)
        } else if self.speaker.as_ref().is_some_and(|who| who.track == track) {
            Some(Why::Heard)
        } else if seen.speaking && !self.talks_on(track) {
            Some(Why::Speaking)
        } else if seen.facing {
            Some(Why::Facing)
        } else if newest {
            Some(Why::Arrived)
        } else {
            None
        }
    }

    /// The face with the best reason now: of equals, the largest.
    fn best(&self, now_us: u64) -> Option<(String, Why)> {
        self.best_by(now_us, |id, seen| self.reason(id, seen, now_us))
    }

    fn best_by(
        &self,
        now_us: u64,
        reason: impl Fn(&str, &Seen) -> Option<Why>,
    ) -> Option<(String, Why)> {
        self.in_view(now_us)
            .filter_map(|(id, seen)| reason(id, seen).map(|why| (id, seen, why)))
            .min_by(|(a_id, a, a_why), (b_id, b, b_why)| {
                a_why
                    .cmp(b_why)
                    .then(same_area(b.area).cmp(&same_area(a.area)))
                    .then(a_id.cmp(b_id))
            })
            .map(|(id, _, why)| (id.clone(), why))
    }

    /// Works the focus out at `now_us`, and forgets faces long gone.
    fn settle(&mut self, now_us: u64) {
        self.caller_seen(now_us);
        // Whoever sat down beside them meanwhile is no news once it gets quiet.
        if self.among_themselves() && !self.came {
            self.arrivals.clear();
        }
        // Over is over: a talk that opens later, by the lamp's own words, isn't that call's.
        let over = |at: u64| !self.conversation_open && now_us.saturating_sub(at) > CALLED_US;
        self.called = self.called.take().filter(|(_, at)| !over(*at));
        let best = self.best(now_us);
        let current = self.held.as_ref().and_then(|held| {
            let seen = self.seen.get(&held.track)?;
            (now_us.saturating_sub(seen.last_us) < GONE_US)
                .then(|| (held.clone(), self.reason(&held.track, seen, now_us)))
        });
        self.held = match (current, best) {
            // The focused face is still in view: it keeps the focus unless
            // another face has a better reason than it has now, or it has none
            // itself (somebody far off who neither looks nor speaks), and while
            // the lamp speaks, unless that reason is a call.
            (Some((held, now_why)), best) => {
                let kept_why = now_why.unwrap_or(held.why);
                // A face held only by a call that has lapsed (a glance over)
                // is not the one the lamp talks to: the speaking rule doesn't
                // keep it.
                let lapsed_call = held.why == Why::Called && now_why != Some(Why::Called);
                match best {
                    Some((track, why))
                        if track != held.track
                            && now_why.is_none_or(|own| why < own)
                            && (!self.lamp_speaks || why == Why::Called || lapsed_call) =>
                    {
                        Some(Held {
                            track,
                            why,
                            since_us: now_us,
                        })
                    }
                    _ if now_why.is_none() && (!self.lamp_speaks || lapsed_call) => None,
                    _ => Some(Held {
                        why: kept_why,
                        ..held
                    }),
                }
            }
            (None, Some((track, why))) => Some(Held {
                track,
                why,
                since_us: now_us,
            }),
            (None, None) => None,
        };
        if self.held.is_none() {
            self.nobody_since.get_or_insert(now_us);
        } else {
            self.nobody_since = None;
        }
        self.seen
            .retain(|_, seen| now_us.saturating_sub(seen.last_us) < FORGET_US);
        // Gone, and back later, they may well mean the lamp.
        let seen = &self.seen;
        self.with_others.retain(|track| seen.contains_key(track));
        if let Some((caller, _)) = &self.called {
            self.with_others.remove(caller);
        }
        let caller_gone = self
            .called
            .as_ref()
            .is_some_and(|(caller, _)| !self.seen.contains_key(caller));
        if caller_gone {
            self.called = None;
        }
        if let Some(who) = &self.speaker
            && !self.seen.contains_key(&who.track)
        {
            self.speaker = None;
        }
        let rising_over = self.rising.as_ref().is_some_and(|(caller, at)| {
            !self.seen.contains_key(caller) || now_us.saturating_sub(*at) > RISING_US
        });
        if rising_over {
            self.rising = None;
        }
    }

    /// The focus as of `now_us`, whatever was said before.
    pub fn focus(&mut self, now_us: u64) -> Focus {
        self.settle(now_us);
        match &self.held {
            Some(held) => Focus {
                track: Some(held.track.clone()),
                why: Some(held.why),
                since_us: held.since_us,
                aim: self.seen.get(&held.track).map(|seen| seen.aim),
                line: self.line_of(&held.track),
                at_us: now_us,
            },
            None => Focus {
                track: None,
                why: None,
                since_us: self.nobody_since.unwrap_or(now_us),
                aim: None,
                line: None,
                at_us: now_us,
            },
        }
    }

    /// The line `track` says now, if the lamp hears one of theirs.
    fn line_of(&self, track: &str) -> Option<String> {
        self.speaker
            .as_ref()
            .filter(|who| who.track == track)
            .map(|who| who.line.clone())
    }

    /// The head's aim at `now_us`, said after each look (`body/gaze_command`):
    /// the focused face, when the eyes' last look has it and it is
    /// [`NEAR`], or called the lamp from wherever they are. A focused face missing from the look is held as the focus
    /// for [`GONE_US`], but no aim is made from where it was. A look with no
    /// face in it at all, while a person near was read in the last
    /// [`PERSON_FRESH_US`]: where that person's head must be. Else no face. While
    /// the stream attends to something else ([`Self::elsewhere`]) the head is to
    /// let go of whoever it is.
    pub fn aim(&mut self, now_us: u64) -> Gaze {
        self.settle(now_us);
        // People who are busy with each other aren't followed, and they are there all the same: for a look the lamp is asked for,
        // as it speaks to one of them. Told as nobody, "Stand up" was said to a face it didn't look at (28 Dec, #13080).
        let left_alone = self.among_themselves() && !self.came && self.called.is_none();
        let held = self
            .held
            .as_ref()
            .map(|held| (held.track.clone(), held.why));
        let in_look = |seen: &Seen| Some(seen.last_us) == self.looked_us;
        let there = || {
            self.best_by(now_us, |id, seen| {
                self.any_reason(id, seen, now_us).filter(|_| in_look(seen))
            })
        };
        let followed = held.is_some();
        let face = held
            .or_else(|| left_alone.then(there).flatten())
            .and_then(|(track, why)| Some((why, self.seen.get(&track)?)))
            .filter(|(why, seen)| {
                Some(seen.last_us) == self.looked_us && (*why == Why::Called || seen.height >= NEAR)
            })
            .map(|(_, seen)| Sight {
                x: seen.across * 2.0 - 1.0,
                y: seen.aim.y * 2.0 - 1.0,
                size: seen.height.min(1.0),
                turned: 0.0,
            });
        let no_face_in_look = !self
            .seen
            .values()
            .any(|seen| Some(seen.last_us) == self.looked_us);
        let person = self
            .person
            .filter(|(_, at)| no_face_in_look && now_us.saturating_sub(*at) <= PERSON_FRESH_US)
            .map(|(sight, _)| sight);
        // The picture's age is the look's. A person's place is from a run of
        // the body model, on another picture, whose age isn't said.
        let age_ms = self
            .looked_age_ms
            .filter(|_| face.is_some() || person.is_none())
            .zip(self.looked_us)
            .map(|(age, at)| {
                let since = u32::try_from(now_us.saturating_sub(at) / 1_000);
                age.saturating_add(since.unwrap_or(u32::MAX))
            });
        // A back that stands for a face that is held isn't followed either.
        let of_the_held = followed && face.is_some();
        let face = face.or(person);
        self.aimed_at_someone = face.is_some();
        Gaze {
            face,
            age_ms,
            let_go: face.is_some() && (self.elsewhere(now_us) || left_alone && !of_the_held),
            thing: self.thing(now_us),
        }
    }

    /// Whether the eyes stopped looking ([`LOOKS_STOPPED_US`]) with the last
    /// aim still at someone: no face is then to be said, and this is true
    /// once. Without it the body would count them as there until the next
    /// look, and stay up for someone who left while the camera was closed.
    pub fn looks_stopped(&mut self, now_us: u64) -> bool {
        let stopped = self.aimed_at_someone
            && self
                .looked_us
                .is_some_and(|at| now_us.saturating_sub(at) >= LOOKS_STOPPED_US);
        if stopped {
            self.aimed_at_someone = false;
        }
        stopped
    }

    /// Turning to someone, if it is to be asked at `now_us` (`act/request`): when
    /// the focus moves to another person who called, came or speaks, or the
    /// person it holds calls the lamp, also while they still talk, and once for each line they are
    /// heard to begin: that is how the lamp shows it heard them, before it knows
    /// a word. Someone who has come to an empty desk ([`Self::here`]) is turned
    /// to once, also when they look at the lamp as they do. Somebody who was here
    /// already is not, when their face comes back after they read or looked away,
    /// alone or beside somebody else, nor is one who only faces the lamp (sitting
    /// there is no turn). And once: the same person kept for the same reason asks
    /// nothing more, so a nod while they talk still plays. Nobody in view forgets
    /// the last ask. The id is never made twice: `boot` (the kernel's boot id, or
    /// the scene's) tells one boot from another, and `now_us` one start of this
    /// program from the next, whose count begins again. `pai-act` passes over an
    /// id it has seen.
    pub fn ask(&mut self, now_us: u64, boot: &str) -> Option<ActRequest> {
        self.settle(now_us);
        let Some(held) = &self.held else {
            if self.in_view(now_us).next().is_none() {
                self.asked = None;
            } else if let Some((_, why)) = &mut self.asked
                && *why == Why::Called
            {
                // Their call is over, and they are still there: the next one asks again.
                *why = Why::Arrived;
            }
            if self.here != Some(true) {
                self.nobody_here();
            }
            return None;
        };
        let call = (self.called.as_ref())
            .filter(|(caller, _)| held.why == Why::Called && *caller == held.track)
            .map(|(_, at)| *at);
        // Lost from view since and found again, they were turned to for this call all the same.
        if self.asked.is_none() && call.is_some() && call == self.call_turned_to {
            self.asked = Some((held.track.clone(), Why::Called));
        }
        // Turned to already: their coming asks no turn of its own.
        if self.asked.is_some() {
            self.came = false;
        }
        if held.why != Why::Called {
            self.sign_turned = false;
        }
        // A call that is over is forgotten, whoever is held now, so that
        // person's next call asks again. Forgetting it asks nothing itself.
        if held.why != Why::Called
            && let Some((_, why)) = &mut self.asked
            && *why == Why::Called
        {
            *why = held.why;
        }
        let nothing_new = match held.why {
            Why::Facing => true,
            Why::Arrived => !self.arrivals.contains(&held.track),
            _ => false,
        };
        if nothing_new && !self.came {
            return None;
        }
        let new_person = self
            .asked
            .as_ref()
            .is_none_or(|(track, _)| *track != held.track);
        // Another call than the one last turned to, also while they talk, unless the name's first
        // sign asked its turn.
        let another =
            call.is_some() && call != self.call_turned_to && !std::mem::take(&mut self.sign_turned);
        let called_now = another
            || held.why == Why::Called
                && (self.asked.as_ref()).is_some_and(|(_, why)| *why != Why::Called);
        let line = self.line_of(&held.track);
        let line_new = line.is_some() && line != self.line_asked;
        if line_new {
            self.line_asked.clone_from(&line);
        }
        // The name's first sign turned the head to them already, for this line.
        let heard_now = line_new && self.rising.is_none();
        // The name's first sign asked it, or an older call of theirs: this call's turn is made.
        if call.is_some() || new_person {
            self.call_turned_to = call;
        }
        if !new_person && !called_now && !heard_now {
            return None;
        }
        let why = if held.why == Why::Facing {
            // Only as they come: they face the lamp already.
            Why::Arrived
        } else if new_person || called_now {
            held.why
        } else {
            Why::Heard
        };
        // A turn for a call names the line that called: `pai-act` knows by it what they were answered
        // with already. The name's first sign has no line yet.
        let called = (self.lines_called.iter())
            .find(|(_, at)| at.is_some() && *at == call)
            .filter(|_| why == Why::Called && self.rising.is_none())
            .map(|(called, _)| called.clone());
        let line = called.or(line);
        self.asked = Some((held.track.clone(), held.why));
        self.sign_turned = self.rising.is_some();
        self.arrivals.remove(&held.track);
        self.came = false;
        self.asks += 1;
        let boot: String = boot
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(8)
            .collect();
        Some(ActRequest {
            id: format!("attention-{boot}-{now_us}-{}", self.asks),
            at_us: now_us,
            cause: Some(TURN_CAUSE.to_owned()),
            asked_by: None,
            from: ActFrom::Attention,
            action: StepAction {
                kind: ActionKind::Body,
                what: "look".to_owned(),
                answers: None,
                args: [
                    ("why".to_owned(), why.code().into()),
                    ("lasts_ms".to_owned(), TURN_MS.into()),
                ]
                .into_iter()
                .chain(line.map(|line| ("line".to_owned(), line.into())))
                .collect(),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
            task: None,
        })
    }

    /// The focus, if it is to be said at `now_us`: at once when the face,
    /// the reason or their line changes (at most each [`LEAST_GAP_US`]), and each
    /// [`HEARTBEAT_US`] when nothing does.
    pub fn take(&mut self, now_us: u64) -> Option<Focus> {
        let focus = self.focus(now_us);
        let due = match &self.said {
            None => true,
            Some((said, at)) => {
                let since = now_us.saturating_sub(*at);
                since >= HEARTBEAT_US
                    || (since >= LEAST_GAP_US
                        && (&said.track, said.why, &said.line)
                            != (&focus.track, focus.why, &focus.line))
            }
        };
        if !due {
            return None;
        }
        self.said = Some((focus.clone(), now_us));
        Some(focus)
    }
}

impl Attends {
    /// Still said: `pai-world` says when the mind lets go, and a `pai-world` that is gone says nothing.
    fn held(&self, now_us: u64) -> bool {
        u128::from(now_us.saturating_sub(self.last_us)) < pai_msgs::WorldState::LASTS.as_micros()
    }
}

impl Why {
    /// As `attention/focus` says it, and as a turn's cause.
    pub fn code(self) -> &'static str {
        match self {
            Why::Called => "called",
            Why::Heard => "heard",
            Why::Speaking => "speaking",
            Why::Facing => "facing",
            Why::Arrived => "arrived",
        }
    }
}

/// Where a person's head must be, from their body's points, as a sight
/// (`pai_body::gaze::Sight`), or none when they are too far to turn to
/// ([`NEAR`]) or the points say nothing of where the head is. The head's own
/// points (nose, eyes, ears) when the model is sure of any; else above the
/// shoulders, by their width; a head above the picture is aimed at its top
/// edge, so the head tilts up until the face is in view. Its size is the
/// face's height that the shoulders' width gives, as the faces carry it;
/// with one shoulder seen, just [`NEAR`].
pub fn head_of(body: &Body) -> Option<Sight> {
    let sure = |range: std::ops::Range<usize>| -> Vec<[f32; 2]> {
        body.keypoints
            .get(range)
            .unwrap_or_default()
            .iter()
            .filter(|point| point.score >= POINT_SURE)
            .map(|point| [point.x, point.y])
            .collect()
    };
    let mean = |points: &[[f32; 2]]| -> [f32; 2] {
        let n = points.len() as f32;
        let [x, y] = points
            .iter()
            .fold([0.0, 0.0], |[x, y], [px, py]| [x + px, y + py]);
        [x / n, y / n]
    };
    let (head, shoulders) = (sure(0..5), sure(5..7));
    // The shoulders' width as a share of the picture's height.
    let width = (shoulders.len() == 2).then(|| {
        let [[ax, ay], [bx, by]] = [shoulders[0], shoulders[1]];
        ((ax - bx) * WIDTH_TO_HEIGHT).hypot(ay - by)
    });
    let [x, y] = if !head.is_empty() {
        mean(&head)
    } else if !shoulders.is_empty() {
        let [x, y] = mean(&shoulders);
        [
            x,
            y - HEAD_OVER_SHOULDERS * width.unwrap_or(NEAR / FACE_OF_SHOULDERS),
        ]
    } else {
        return None;
    };
    let size = width.map_or(NEAR, |width| width * FACE_OF_SHOULDERS);
    (size >= NEAR && x.is_finite() && y.is_finite()).then(|| Sight {
        x: (x * 2.0 - 1.0).clamp(-1.0, 1.0),
        y: (y * 2.0 - 1.0).clamp(-1.0, 1.0),
        size: size.min(1.0),
        turned: 0.0,
    })
}

/// A face's area as a whole number of ten-thousandths of the picture, so two
/// faces of one size compare equal whatever the box's float rounding (0.9 -
/// 0.7 is not 0.3 - 0.1 in `f32`), and the tie goes to the next rule.
fn same_area(area: f32) -> u32 {
    (area * 10_000.0).round() as u32
}

#[cfg(test)]
mod tests;
