//! pai-attention: one focus, who the lamp attends to (Brain v3,
//! `docs/brain-v3.md`, `docs/attention-focus.md`).
//!
//! It reads the eyes' faces (`humans/faces/tracked`), the lamp's name
//! rising (`name/rising`: its first sign, while it is still being said), the
//! heard line (`hearing/line`: called by its name) and whether a conversation
//! is open (`world/state`), and
//! says one focus on `attention/focus`, kept: the face the lamp attends to
//! and why. In order:
//!
//! 1. **called**: the one who called the lamp by its name. On the first
//!    `hearing/line` of a line called by the name, as it is read,
//!    the face in view whose mouth is speaking, else the one looking at the
//!    lamp, else the largest. Kept while a conversation is open, or for
//!    [`CALLED_US`] after the call, while that face is in view. The name's
//!    first sign picks the caller the same way, earlier, and holds them for
//!    [`RISING_US`] alone: a glance, which the line's call then keeps.
//! 2. **speaking**: a face whose mouth the eyes judge speaking.
//! 3. **facing**: a face looking at the lamp (`looking`, else `facing`).
//! 4. **arrived**: the newest face to come into view.
//!
//! **It holds.** The focus moves to another face only for a reason higher in
//! that order than the focused face has now, or when the focused face has
//! been out of view for [`GONE_US`]. So it does not flip with every look.
//! While the lamp speaks, only a call moves it from a face still in view: the
//! head stays with the one it talks to, and its motor's sound does not cut
//! the answer.
//!
//! It also aims the head (`body/gaze_command`, `pai-body` its reader): after
//! each look of the eyes, the focused face as a sight when it is in that look
//! and near enough ([`NEAR`]). A look with no face at all, while the eyes see
//! a person near (`humans/bodies/tracked`), aims at where that person's head
//! must be ([`head_of`]): someone close at the desk, their face above the
//! picture, is looked up at until the face is in it, and the face then takes
//! over. Else no face. A face is the eyes' passing id: the focus never carries
//! a name.
//!
//! Turning to someone is asked of the shared action layer (`act/request`,
//! `pai-act` its reader, rank 3): once each time the focus moves to a person
//! who called, came, or speaks ([`Attention::ask`]): a `look` with that reason
//! (`args.why`) and the turn's length (`args.lasts_ms`, [`TURN_MS`]), the shape
//! `pai-act` takes (#12651). `pai-act` then holds the head for the turn against the
//! stream's and the reflexes' moves, and cuts one under way.
use pai_bus::{Declaration, Kind};
use pai_msgs::{
    ActFrom, ActRequest, ActionKind, Bodies, Body, Face, Faces, SpeakingState, StepAction,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;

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
/// A rising name (`name/rising`: the first sign of the lamp's name, while
/// it is still being said) holds its caller this long. A first sign can be a
/// near miss, so it is a glance's worth and no more; the line heard called by
/// the name ([`Attention::line_called`]) holds the caller for [`CALLED_US`].
pub const RISING_US: u64 = 2_000_000;
/// A rising name that began longer ago than this is no call to turn to now,
/// as the body takes `name/heard` (`pai_body::name_in`).
pub const RISING_FRESH_MS: u32 = 1_500;
/// A call is matched to the faces seen this close to it.
pub const CALL_LOOK_US: u64 = 500_000;
/// How many heard lines' calls are remembered, so a line said again takes
/// nothing more ([`Attention::line_called`]).
pub const LINES_CALLED_KEPT: usize = 16;
/// A face out of view this long is forgotten.
const FORGET_US: u64 = 10 * GONE_US;
/// A face smaller than this share of the picture's height is somebody across
/// the room: the head is not turned to them. The eyes' own aim drew the line
/// here (`pai_eyes::sight::LEAST_SIZE`).
pub const NEAR: f32 = 0.15;
/// Someone who calls the lamp or speaks to it is turned to closer to the
/// edge of the room: down to this share, half [`NEAR`], about 2 m. In the
/// product owner's desk session (23 Dec 17:31), sitting back, his face was
/// 0.09 to 0.13 of the picture while he talked, so the head never turned to
/// him. A pet looks at whoever talks to it.
pub const TALKING_NEAR: f32 = NEAR / 2.0;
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
/// The track a turn to a person with no face seen is asked under
/// ([`Attention::ask`]): empty, which no face's track is ([`Attention::faces`]
/// passes over a face with no id).
const BODY_TRACK: &str = "";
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
/// left or top to 1 right or bottom; its height as a share of the picture's;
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
    area: f32,
    /// The box's height, as a share of the picture's.
    height: f32,
    speaking: bool,
    facing: bool,
    first_us: u64,
    last_us: u64,
}

impl Seen {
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
            area: (xmax - xmin).max(0.0) * (ymax - ymin).max(0.0),
            height: (ymax - ymin).max(0.0),
            speaking: face
                .speaking
                .as_ref()
                .is_some_and(|speaking| speaking.state == SpeakingState::Yes),
            facing: face.looking.or(face.facing).unwrap_or(false),
            first_us,
            last_us: at_us,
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

/// What pai-attention knows, and the focus it holds.
#[derive(Debug, Default)]
pub struct Attention {
    seen: BTreeMap<String, Seen>,
    /// Who called, and when.
    called: Option<(String, u64)>,
    /// Who the name's first sign picked, and when: for [`RISING_US`] they
    /// alone are `called`, and then the line's caller above counts again.
    rising: Option<(String, u64)>,
    /// The newest heard lines a call was taken from ([`Self::line_called`]).
    lines_called: std::collections::VecDeque<String>,
    conversation_open: bool,
    /// Whether the lamp speaks now ([`Self::lamp_speaks`]).
    lamp_speaks: bool,
    held: Option<Held>,
    /// Since when nobody is the focus.
    nobody_since: Option<u64>,
    /// The last focus said, and when.
    said: Option<(Option<String>, Option<Why>, u64)>,
    /// When the eyes last looked (any faces, or none).
    looked_us: Option<u64>,
    /// The face the last turn was asked for, and why ([`Self::ask`]).
    asked: Option<(String, Why)>,
    /// How many turns have been asked since it started, for each ask's id.
    asks: u64,
    /// Where the newest person's head must be ([`head_of`]), and when it
    /// was read: none when the newest run found nobody near.
    person: Option<(Sight, u64)>,
    /// When the eyes' body model last saw a person near: a person is in view
    /// for [`GONE_US`] after, as a face is.
    near_us: Option<u64>,
}

impl Attention {
    pub fn new() -> Self {
        Self::default()
    }

    /// A look of the eyes at `at_us`: every face in it is seen now. A face
    /// that follows an earlier track (`follows`) keeps that track's first
    /// sight, and the focus and the caller move to it.
    pub fn faces(&mut self, faces: &Faces, at_us: u64) {
        self.looked_us = Some(at_us);
        let inherits = self.kept_by_body(faces, at_us);
        for face in &faces.faces {
            if face.id.is_empty() {
                continue;
            }
            let mut first = self.seen.get(&face.id).map(|seen| seen.first_us);
            let follows = face.follows.as_deref().or(inherits.as_deref());
            if let Some(old) = follows.filter(|old| *old != face.id) {
                if let Some(was) = self.seen.remove(old) {
                    first = Some(first.map_or(was.first_us, |f| f.min(was.first_us)));
                }
                if let Some(held) = self.held.as_mut()
                    && held.track == old
                {
                    held.track = face.id.clone();
                }
                for (caller, _) in self.called.iter_mut().chain(self.rising.iter_mut()) {
                    if caller == old {
                        *caller = face.id.clone();
                    }
                }
                // The same person: a turn already asked for them stands.
                if let Some((asked, _)) = self.asked.as_mut()
                    && asked == old
                {
                    *asked = face.id.clone();
                }
            }
            let seen = Seen::of(face, first.unwrap_or(at_us), at_us);
            self.seen.insert(face.id.clone(), seen);
        }
    }

    /// The held face a look's one new face is taken for (`follows`, as the
    /// eyes say it of a track they lost): when the held face is out of the
    /// look but the person stayed near ([`Self::near`]), the only face in
    /// the look, new to the lamp, is the same person turned back, not someone
    /// who came. Two faces in the look, or the eyes' own `follows`: no guess.
    fn kept_by_body(&self, faces: &Faces, at_us: u64) -> Option<String> {
        let held = self.held.as_ref()?;
        let [face] = faces.faces.as_slice() else {
            return None;
        };
        (self.near(at_us)
            && !face.id.is_empty()
            && face.id != held.track
            && face.follows.is_none()
            && !self.seen.contains_key(&face.id)
            && self.seen.contains_key(&held.track))
        .then(|| held.track.clone())
    }

    /// Whether the eyes' body model saw a person near at most [`GONE_US`]
    /// before `now_us`: someone is in view for as long as a face is kept.
    fn near(&self, now_us: u64) -> bool {
        self.near_us
            .is_some_and(|at| now_us.saturating_sub(at) < GONE_US)
    }

    /// A run of the eyes' body model read at `at_us` (`humans/bodies/tracked`):
    /// where the surest person's head must be, if they are near.
    pub fn bodies(&mut self, bodies: &Bodies, at_us: u64) {
        self.person = bodies
            .bodies
            .iter()
            .max_by(|a, b| a.score.total_cmp(&b.score))
            .and_then(head_of)
            .map(|sight| (sight, at_us));
        if self.person.is_some() {
            self.near_us = Some(at_us);
        }
    }

    /// The lamp's name heard at `at_us`: who called is the face seen then
    /// whose mouth is speaking, else the one looking at the lamp, else the
    /// largest. Nobody in view: no caller.
    pub fn name_heard(&mut self, at_us: u64) {
        if let Some(caller) = self.caller(at_us) {
            self.called = Some((caller, at_us));
            // The line's call takes over from the glance.
            self.rising = None;
        }
    }

    /// The lamp's name rising at `now_us` (`name/rising`, read on this part's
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
        let near = |seen: &Seen| {
            seen.last_us.abs_diff(at_us) <= CALL_LOOK_US
                || (seen.last_us <= at_us && at_us - seen.last_us <= GONE_US)
        };
        self.seen
            .iter()
            .filter(|(_, seen)| near(seen))
            .max_by(|(a_id, a), (b_id, b)| {
                (a.speaking, a.facing)
                    .cmp(&(b.speaking, b.facing))
                    .then(same_area(a.area).cmp(&same_area(b.area)))
                    .then(b_id.cmp(a_id))
            })
            .map(|(id, _)| id.clone())
    }

    /// A heard line called by the lamp's name (`hearing/line`), read at
    /// `now_us` on this part's own clock: who called is the face seen as it
    /// is read, as [`Self::name_heard`] takes it. Once per line: the same
    /// line said again (at the name, and as it ends) takes nothing more, so
    /// the final say can't pick the caller again seconds later. The line's
    /// own `start_us` is not used: it is the voice's clock, and faces are
    /// only kept as last seen, so a name heard over half a second into the
    /// line would find no face near its start.
    pub fn line_called(&mut self, line: &str, now_us: u64) {
        if self.lines_called.iter().any(|called| called == line) {
            return;
        }
        self.lines_called.push_back(line.to_owned());
        while self.lines_called.len() > LINES_CALLED_KEPT {
            self.lines_called.pop_front();
        }
        self.name_heard(now_us);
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

    /// The best reason `track` has now, if any.
    fn reason(&self, track: &str, seen: &Seen, now_us: u64) -> Option<Why> {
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
            .max_by(|(a_id, a), (b_id, b)| a.first_us.cmp(&b.first_us).then(b_id.cmp(a_id)))
            .is_some_and(|(id, _)| id == track);
        if called {
            Some(Why::Called)
        } else if seen.speaking {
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
        self.in_view(now_us)
            .filter_map(|(id, seen)| self.reason(id, seen, now_us).map(|why| (id, seen, why)))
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
        let best = self.best(now_us);
        // The held face out of view stays held while the person stays near
        // (they looked away, or down at the desk): losing a face for a moment
        // isn't leaving (the PM's plan, 23 Dec 17:34, B1).
        let near = self.near(now_us);
        let current = self.held.as_ref().and_then(|held| {
            let seen = self.seen.get(&held.track)?;
            (now_us.saturating_sub(seen.last_us) < GONE_US || near)
                .then(|| (held.clone(), self.reason(&held.track, seen, now_us)))
        });
        self.held = match (current, best) {
            // The focused face is still in view: it keeps the focus unless
            // another face has a better reason than it has now, and while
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
        let held = self.held.as_ref().map(|held| held.track.clone());
        self.seen.retain(|track, seen| {
            now_us.saturating_sub(seen.last_us) < FORGET_US || held.as_ref() == Some(track)
        });
        let caller_gone = self
            .called
            .as_ref()
            .is_some_and(|(caller, _)| !self.seen.contains_key(caller));
        if caller_gone {
            self.called = None;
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
                at_us: now_us,
            },
            None => Focus {
                track: None,
                why: None,
                since_us: self.nobody_since.unwrap_or(now_us),
                aim: None,
                at_us: now_us,
            },
        }
    }

    /// The head's aim at `now_us`, said after each look (`body/gaze_command`):
    /// the focused face, when the eyes' last look has it and it is
    /// [`NEAR`]. A focused face missing from the look is held as the focus
    /// for [`GONE_US`], but no aim is made from where it was. A look with no
    /// face in it at all, while a person near was read in the last
    /// [`PERSON_FRESH_US`]: where that person's head must be. Else no face.
    pub fn aim(&mut self, now_us: u64) -> Gaze {
        self.settle(now_us);
        let face = self
            .held
            .as_ref()
            .and_then(|held| Some((self.seen.get(&held.track)?, held.why)))
            .filter(|(seen, why)| {
                let near = match why {
                    Why::Called | Why::Speaking => TALKING_NEAR,
                    Why::Facing | Why::Arrived => NEAR,
                };
                Some(seen.last_us) == self.looked_us && seen.height >= near
            })
            .map(|(seen, _)| seen)
            .map(|seen| Sight {
                x: seen.aim.x * 2.0 - 1.0,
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
        Gaze {
            face: face.or(person),
        }
    }

    /// Turning to someone, if it is to be asked at `now_us` (`act/request`):
    /// when the focus moves to another person who called, came or speaks, or
    /// the person it holds calls the lamp. Never for one who only faces it
    /// (sitting there is no turn), and once: the same person kept for the same
    /// reason asks nothing more, so a nod while they talk still plays. Nobody
    /// in view forgets the last ask, so someone who comes back is turned to
    /// again. `boot` makes the id unique across restarts (the kernel's boot
    /// id, or the scene's).
    pub fn ask(&mut self, now_us: u64, boot: &str) -> Option<ActRequest> {
        self.settle(now_us);
        let near = self.near(now_us);
        let Some(held) = &self.held else {
            // No face held, but a person near: someone who came close with
            // their face out of the picture is turned to once, for arriving,
            // and one who looked away is not turned to again. Nobody: the
            // last turn is forgotten.
            if !near {
                self.asked = None;
                return None;
            }
            if self.asked.is_some() {
                return None;
            }
            return Some(self.turn(BODY_TRACK.to_owned(), Why::Arrived, now_us, boot));
        };
        // The face of the person last turned to without one: the same turn,
        // unless they call or speak.
        if self
            .asked
            .as_ref()
            .is_some_and(|(track, _)| track == BODY_TRACK)
            && matches!(held.why, Why::Arrived | Why::Facing)
        {
            self.asked = Some((held.track.clone(), held.why));
            return None;
        }
        if held.why == Why::Facing {
            return None;
        }
        let new_person = self
            .asked
            .as_ref()
            .is_none_or(|(track, _)| *track != held.track);
        let called_now = held.why == Why::Called
            && self
                .asked
                .as_ref()
                .is_some_and(|(_, why)| *why != Why::Called);
        if !new_person && !called_now {
            return None;
        }
        let (track, why) = (held.track.clone(), held.why);
        Some(self.turn(track, why, now_us, boot))
    }

    /// The turn to `track` for `why`, kept as the last one asked.
    fn turn(&mut self, track: String, why: Why, now_us: u64, boot: &str) -> ActRequest {
        self.asked = Some((track, why));
        self.asks += 1;
        let boot: String = boot
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .take(8)
            .collect();
        ActRequest {
            id: format!("attention-{boot}-{}", self.asks),
            at_us: now_us,
            cause: Some(TURN_CAUSE.to_owned()),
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
                .collect(),
            },
        }
    }

    /// The focus, if it is to be said at `now_us`: at once when the face or
    /// the reason changes (at most each [`LEAST_GAP_US`]), and each
    /// [`HEARTBEAT_US`] when nothing does.
    pub fn take(&mut self, now_us: u64) -> Option<Focus> {
        let focus = self.focus(now_us);
        let due = match &self.said {
            None => true,
            Some((track, why, at)) => {
                let since = now_us.saturating_sub(*at);
                since >= HEARTBEAT_US
                    || (since >= LEAST_GAP_US && (*track != focus.track || *why != focus.why))
            }
        };
        if !due {
            return None;
        }
        self.said = Some((focus.track.clone(), focus.why, now_us));
        Some(focus)
    }
}

impl Why {
    /// As `attention/focus` says it, and as a turn's cause.
    pub fn code(self) -> &'static str {
        match self {
            Why::Called => "called",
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
