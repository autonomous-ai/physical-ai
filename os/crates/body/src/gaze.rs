//! Looking at the person the eyes see: from where a face is in the camera's
//! picture to an offset of the head. Pure arithmetic; limits, speed and
//! whether anything moves at all belong to the engine that asks.
//!
//! The camera is in the head, so turning toward a face also moves the
//! picture. The gaze therefore works in small corrections with stillness
//! between them: it waits until the head has been still, takes a few sights,
//! corrects most of what they show, and waits again. It never searches: with
//! no face in the picture it does nothing, and after a while lets go.
use crate::gesture::Mood;
use serde::{Deserialize, Serialize};

/// Where a face is in the picture, as `pai-attention` sends it: its centre from
/// the middle (-1 left or top, 1 right or bottom), its height as a share of
/// the picture's, and how far its nose is from between its eyes.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sight {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub turned: f32,
}

/// One aim (`body/gaze_command`, or a datagram on the gaze socket): the face
/// to look at, or that there is none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Seen {
    pub face: Option<Sight>,
}

/// A single turn to the face the eyes selected, measured from the
/// direction at capture. Both the lease and the claimed move use it.
pub(crate) fn face_target(head: [f32; 2], turn: [f32; 2], x: f32, y: f32) -> [f32; 2] {
    [
        head[0] + turn[0] * x.clamp(-1., 1.),
        head[1] + turn[1] * y.clamp(-1., 1.),
    ]
}

#[derive(Default)]
pub(crate) struct FaceTarget {
    last: Option<(std::time::Duration, [f32; 2])>,
    previous: Option<[f32; 2]>,
}

impl FaceTarget {
    pub fn observe(
        &mut self,
        now: std::time::Duration,
        seen: Option<Seen>,
        looking: Option<Looking>,
        head: [f32; 2],
    ) {
        let still = self
            .previous
            .replace(head)
            .is_none_or(|old| (0..2).all(|i| (head[i] - old[i]).abs() < 1.));
        let Some(seen) = seen else { return };
        let Some(lens) = looking else {
            self.last = None;
            return;
        };
        match seen.face {
            Some(face) if still && face.x.is_finite() && face.y.is_finite() => {
                self.last = Some((now, face_target(head, lens.turn, face.x, face.y)));
            }
            // A sight taken while the head moves is blurred by the move and
            // is no new aim, but the face is still there: the aim taken still
            // stands (it is where the face is, not where the head was), until
            // its sight limit. So a look asked during the arrival's turn or a
            // gesture turns to the face, not "no face in view".
            //
            // An empty sight is no new aim either, and doesn't wipe the one
            // taken: `pai-attention` says it after any look that misses its
            // focused face, so a face seen a quarter of a second before was
            // "no face in view" for the brain's `look_at_face` (17 of 25 on
            // the main test lamp at 11:30 on 23 Dec, Pipeline's read on
            // #12464). The aim lapses at its sight limit instead, as the
            // lease's look at a face reads its own.
            _ => {}
        }
    }

    pub fn turn(
        &self,
        now: std::time::Duration,
        lens: Looking,
        head: [f32; 2],
    ) -> Option<[f32; 2]> {
        let (at, target) = self.last?;
        (now.saturating_sub(at) <= crate::lease::FACE_IN_VIEW).then(|| {
            std::array::from_fn(|i| {
                let reach = lens.reach[i];
                target[i].clamp(-reach, reach) - head[i]
            })
        })
    }
}

/// How this lamp's joints move its camera's picture, and how far the gaze
/// may take them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Looking {
    /// Counts of base yaw, and of head pitch, that bring a face from the
    /// right edge of the picture, and from its bottom edge, to the middle.
    /// The sign is which way that joint moves the picture.
    pub turn: [f32; 2],
    /// The farthest the gaze takes yaw and pitch from the pose's own.
    pub reach: [f32; 2],
}

impl Looking {
    /// The most a whole half-picture may be worth, and the farthest reach:
    /// about 80 degrees of turn, and 44 and 18 degrees of reach. lamp-4ace's
    /// camera is a wide one: 727 counts of yaw and 553 of pitch. The yaw
    /// reach was 35 degrees until people stood further round than the lamp
    /// could turn to them; the old runtime's own recorded moves turn the
    /// base 42 degrees either way.
    pub const TURN_CAP: i16 = 900;
    pub const REACH_CAP: [u16; 2] = [500, 200];

    pub fn new(turn: [i16; 2], reach: [u16; 2]) -> Result<Self, &'static str> {
        if turn.iter().any(|counts| counts.abs() > Self::TURN_CAP)
            || reach
                .iter()
                .zip(Self::REACH_CAP)
                .any(|(counts, cap)| *counts > cap)
        {
            return Err("a gaze outside what this body may be given");
        }
        Ok(Self {
            turn: turn.map(f32::from),
            reach: reach.map(f32::from),
        })
    }
}

/// The product camera's turn (`--usb 01da:5875`), between the three lamps
/// measured with a face: lamp-4ace 727,553, lamp-fc4b 755,555, lamp-52e6 and
/// lamp-06c1 782,557, within about 4% of each other. A gain a few percent
/// off still settles: each correction takes [`SHARE`] of what it sees, so
/// any gain under about 2.8 times the true one converges, and it never
/// searches.
/// The eyes follow a face over the head's turns by the same two numbers.
pub const PRODUCT_TURN: [i16; 2] = pai_msgs::head_settle::CAMERA_TURN;

/// A picture whose age isn't known counts only if the head has been still this
/// long: one taken while it moved, or just after, shows where the face was. One
/// whose age is known is placed from the pose it was taken in (`crate::placed`)
/// and waits for nothing.
const STILL_US: u64 = 400_000;
/// Sights in a row, all with a face, before anything is corrected. Their
/// middle value is what counts: on lamp-4ace one look in sixty put a face
/// at the far corner of the picture, and the mean of three moved the head.
const SIGHTS: u8 = 3;
/// Sights taken before the lamp began to listen are still where the person
/// is while the newest is no older than this: the eyes look every 250 to
/// 600 ms.
const FRESH_US: u64 = 1_500_000;
/// The share of what they show that one correction takes out. Under one, so
/// that a gain set too high still settles.
const SHARE: f32 = 0.7;
/// A face this near the middle is being looked at already: across, down.
const NEAR: [f32; 2] = [0.15, 0.20];
/// While the lamp speaks its head should be still, for its microphone. Only
/// a face well off the middle is worth a move then.
const NEAR_SPEAKING: [f32; 2] = [0.35, 0.40];
/// No face for this long and the gaze lets go.
const LOST_US: u64 = 6_000_000;
/// A face nearer the middle of the picture than this, across, is on
/// neither side: a turn toward a place is never refused for it.
const FACE_SIDE: f32 = 0.1;
/// It goes back to the pose's own direction at this many counts a second.
const RETURN: f32 = 60.0;
/// Resting this long after the last listening, thinking or speaking, the
/// gaze lets go even with the face still in view: a person who sits there
/// quietly is not stared at. Thinking is not the end of a talk: the lamp
/// looks at them while it thinks and answers.
const LET_GO_US: u64 = 2_500_000;
/// For this long after an arrival ([`Gaze::arrive`]: `room/presence`'s
/// `someone` from a fresh false to true, the Dec 22 design's first second,
/// the same rule as Expression's light) the gaze turns to them as it does for
/// someone talking, once its usual sights agree: with the eyes looking
/// every 250 ms at a face, the third sight comes about 0.5 s in, after the
/// light has lifted. Then it lets go as after talk ([`LET_GO_US`]): one
/// turn toward the person, never a search, and no stare.
const ARRIVAL_US: u64 = 1_500_000;
/// An arrival that finds the lamp folded or folding is owed its turn: the
/// lamp rises when it does (after six sights of a face, about 1.5 s, then a
/// rise of up to 6 s, `energy::stand_seconds`), and once it stands still the
/// arrival's moment ([`ARRIVAL_US`]) begins again from there, if that comes
/// within this long of the arrival. Later, and the turn is not owed. So is
/// one that finds the lamp awake and moving (a rise a tap or a voice began,
/// or a face taken up again after presence lost it mid-rise): its moment
/// begins again once the lamp stands still.
const OWED_US: u64 = 10_000_000;
/// A folded lamp that rises within this long of someone's arrival turns its
/// base toward them as it rises, from the sights it took folded and still,
/// rather than only once it stands (the PM's 09:40 on #12464, item H:
/// "turning while rising, the folded lamp's 1.5 s"). It rises after six
/// sights of a face, about 1.5 s in. Only the yaw: the rise itself changes
/// the head's pitch, so a sight's height taken folded says nothing of where
/// the face will be. Once it stands still, the owed moment makes the rest of
/// the turn as before, now a small one.
const RISE_TURN_US: u64 = 3_000_000;

#[derive(Clone, Debug)]
pub struct Gaze {
    looking: Looking,
    /// Yaw and pitch, in counts, added to what the mood wants.
    offset: [f32; 2],
    /// The last sights, across and down, of which the middle one is used:
    /// one stray face at the edge of a picture then moves nothing.
    recent: [[f32; 2]; SIGHTS as usize],
    sights: u8,
    face_at: Option<u64>,
    /// Where across the picture the last face was, with `face_at`.
    face_x: Option<f32>,
    last_us: Option<u64>,
    /// When the mood last was listening, thinking or speaking.
    attended_at: Option<u64>,
    /// The stream asked to look at the face in view (`look_at_face`, piece
    /// Q): the gaze follows it as it follows someone talking, in its small
    /// corrections, until no face has been seen for `FRESH_US` (one empty
    /// sight, as attention says after any look that missed, is not gone) or
    /// a look is asked elsewhere ([`Gaze::look_asked`], [`Gaze::look_away`]).
    asked: bool,
    /// The face is there, but isn't to be followed for that look now: the
    /// stream attends to something else ([`Gaze::let_go`]).
    let_go: bool,
    /// The head is at a thing the stream attends to ([`Gaze::look_at_thing`]):
    /// when that was last said.
    thing_at: Option<u64>,
    /// When someone last arrived ([`Gaze::arrive`]).
    arrived_at: Option<u64>,
    /// An arrival that found the lamp folded or folding: when it was said
    /// ([`OWED_US`]), and whether the lamp has been seen moving since it
    /// woke (its rise).
    owed: Option<(u64, bool)>,
    /// The arrival whose owing has been judged ([`Gaze::step`]), and how
    /// many steps it has been looked at: each one on its first two steps
    /// (the still count is a step late), so the turn a restarted moment
    /// makes owes no other.
    judged: Option<(u64, u8)>,
    /// Whether the last step changed the offset: the gaze's own move, which
    /// the next step's still count shows.
    turned: bool,
    /// Whether the last step was awake: the first awake step still reads
    /// the fold's stillness.
    was_awake: bool,
    /// The last sights across the picture taken folded and still, and when
    /// the newest was: what the base turns by as the lamp rises
    /// ([`RISE_TURN_US`]).
    folded: [f32; SIGHTS as usize],
    /// How many folded sights are kept (at most [`SIGHTS`]), and the slot
    /// the next one goes in, which wraps: the ring always holds the newest.
    folded_sights: u8,
    folded_next: u8,
    folded_at: Option<u64>,
    /// The arrival whose base was turned as the lamp rose: until it stands
    /// still that turn is held, not let go.
    rise_turned: Option<u64>,
    /// The newest look was placed ([`Gaze::step_placed`]).
    placed: bool,
}

impl Gaze {
    pub fn new(looking: Looking) -> Self {
        Self {
            looking,
            offset: [0.0; 2],
            recent: [[0.0; 2]; SIGHTS as usize],
            sights: 0,
            face_at: None,
            face_x: None,
            last_us: None,
            attended_at: None,
            asked: false,
            let_go: false,
            thing_at: None,
            arrived_at: None,
            owed: None,
            judged: None,
            turned: false,
            was_awake: false,
            folded: [0.0; SIGHTS as usize],
            folded_sights: 0,
            folded_next: 0,
            folded_at: None,
            rise_turned: None,
            placed: false,
        }
    }

    /// One step. `seen` is what arrived from the eyes since the last step,
    /// if anything did; `awake` is false for a lamp that is folded or
    /// folding, which looks at nobody; `still_us` is how long no joint has
    /// been asked to move. Returns the yaw and pitch offset in counts.
    pub fn step(
        &mut self,
        seen: Option<Seen>,
        mood: Mood,
        awake: bool,
        still_us: u64,
        now_us: u64,
    ) -> [f32; 2] {
        self.step_placed(seen, mood, awake, still_us, now_us, false, false)
    }

    /// As [`Gaze::step`]. `placed`: `seen` is where the face stands for a head
    /// that is where it is asked to be (`crate::placed`), so it counts however
    /// the lamp moves. `upright`: the lamp has risen to where it stands, so a turn owed to someone
    /// who came while it was folded needn't wait for it to stand still.
    #[allow(clippy::too_many_arguments)]
    pub fn step_placed(
        &mut self,
        seen: Option<Seen>,
        mood: Mood,
        awake: bool,
        still_us: u64,
        now_us: u64,
        placed: bool,
        upright: bool,
    ) -> [f32; 2] {
        let before = self.offset;
        let step = self.last_us.map_or(0.0, |last| {
            now_us.saturating_sub(last).min(100_000) as f32 / 1e6
        });
        self.last_us = Some(now_us);
        let still = still_us >= STILL_US;
        if seen.is_some() {
            self.placed = placed;
        }
        // Whether a sight counts now, and whether a turn can be made on one.
        let sees = still || self.placed;
        let turns = still || (self.placed && upright);
        match seen {
            Some(Seen { face: Some(sight) }) => {
                self.face_at = Some(now_us);
                self.face_x = sight.x.is_finite().then_some(sight.x);
                if !awake && still && sight.x.is_finite() {
                    self.folded[usize::from(self.folded_next)] = sight.x.clamp(-1.0, 1.0);
                    self.folded_next = (self.folded_next + 1) % SIGHTS;
                    self.folded_sights = (self.folded_sights + 1).min(SIGHTS);
                    self.folded_at = Some(now_us);
                }
                if sees && sight.x.is_finite() && sight.y.is_finite() {
                    self.recent[usize::from(self.sights) % usize::from(SIGHTS)] =
                        [sight.x.clamp(-1.0, 1.0), sight.y.clamp(-1.0, 1.0)];
                    self.sights += 1;
                    // The count is also the slot of the next sight, and sights go on
                    // for as long as the lamp rests: it wraps, and stays enough to
                    // turn on.
                    if self.sights == 2 * SIGHTS {
                        self.sights = SIGHTS;
                    }
                }
            }
            Some(Seen { face: None }) => {
                self.forget();
                self.folded_sights = 0;
            }
            None => {}
        }
        // Someone arriving at a folded lamp is owed the turn: a folded lamp
        // looks at nobody, and by the time it has risen the arrival's moment
        // is over. Once it stands still, the moment begins again.
        // The still count is the body's last step's, so the first awake
        // step can still read the fold's stillness: the turn waits for the
        // rise to have moved the lamp, and then for it to stand still.
        // A newer arrival while it is owed is the one owed (Reviewer 1):
        // `rose` is only set awake, so nothing is lost before the rise.
        if !awake && self.arriving(now_us) {
            self.owed = self.arrived_at.map(|at| (at, false));
        }
        // An arrival at a lamp already awake and moving (ten on #12434): its
        // moment would end before the lamp stands still, so it is owed the
        // same, and the lamp has moved already. One said on the first awake
        // step is owed as at a folded lamp, since that step still reads the
        // fold's stillness. The still count is a step late while awake
        // too, so an arrival is looked at again on its next step: a move
        // begun on the arrival's own step shows then (Reviewer 1 on #12452),
        // unless it is the gaze's own turn to the person, which owes nothing.
        if let Some(at) = self.arrived_at {
            let looks = match self.judged {
                Some((judged, looks)) if judged == at => looks,
                _ => 0,
            };
            if looks < 2 {
                self.judged = Some((at, looks + 1));
                if looks == 0 && awake && !self.was_awake {
                    self.owed = Some((at, false));
                } else if awake && !turns && (looks == 0 || !self.turned) {
                    self.owed = Some((at, true));
                }
            }
        }
        self.was_awake = awake;
        if let Some((at, rose)) = self.owed {
            if now_us.saturating_sub(at) > OWED_US {
                self.owed = None;
            } else if awake && !still && !(rose && turns) {
                self.owed = Some((at, true));
            } else if awake && turns && rose {
                self.arrived_at = Some(now_us);
                self.judged = Some((now_us, 2));
                self.owed = None;
            }
        }
        // A folded lamp rising for someone who just arrived turns its base
        // toward them as it rises ([`RISE_TURN_US`]), once, from the sights
        // it took folded; and holds that turn until it stands still, when
        // the owed moment makes the rest.
        if let Some((at, _)) = self.owed
            && awake
            && self.rise_turned != Some(at)
            && now_us.saturating_sub(at) <= RISE_TURN_US
            && self.folded_sights >= SIGHTS
            && self
                .folded_at
                .is_some_and(|folded| now_us.saturating_sub(folded) <= FRESH_US)
        {
            let mut across = self.folded;
            across.sort_by(f32::total_cmp);
            let off = across[across.len() / 2];
            if off.abs() > NEAR[0] {
                self.offset[0] = (self.offset[0] + self.looking.turn[0] * off * SHARE)
                    .clamp(-self.looking.reach[0], self.looking.reach[0]);
            }
            self.rise_turned = Some(at);
            self.folded_sights = 0;
        }
        let holding_rise_turn = awake
            && self
                .owed
                .is_some_and(|(at, _)| self.rise_turned == Some(at));
        // Someone arriving at a lamp at rest is turned to as someone
        // talking is, for a moment.
        let stale = self
            .face_at
            .is_none_or(|at| now_us.saturating_sub(at) > FRESH_US);
        if stale {
            self.asked = false;
        }
        // The stream's look (`look_asked`) is followed as someone talking is.
        let attending = matches!(mood, Mood::Listening | Mood::Speaking)
            || (mood == Mood::Resting && self.arriving(now_us))
            || holding_rise_turn
            || (self.asked && !self.let_go);
        if attending || mood == Mood::Thinking {
            self.attended_at = Some(now_us);
        }
        let done = mood == Mood::Resting
            && self
                .attended_at
                .is_some_and(|at| now_us.saturating_sub(at) > LET_GO_US);
        // Sights are kept while the head is still, listened to or not, so
        // the turn to somebody who begins to talk is made at once and not
        // after the listening pose and three new looks. Nothing moves until
        // the lamp listens or speaks.
        if !sees || !awake || stale {
            self.forget();
        }
        if awake && attending && self.sights >= SIGHTS {
            let near = if mood == Mood::Speaking {
                NEAR_SPEAKING
            } else {
                NEAR
            };
            for (axis, offset) in self.offset.iter_mut().enumerate() {
                let mut seen = self.recent.map(|sight| sight[axis]);
                seen.sort_by(f32::total_cmp);
                let off = seen[seen.len() / 2];
                if off.abs() > near[axis] {
                    *offset = (*offset + self.looking.turn[axis] * off * SHARE)
                        .clamp(-self.looking.reach[axis], self.looking.reach[axis]);
                }
            }
            self.forget();
        }
        let lost = self
            .face_at
            .is_none_or(|at| now_us.saturating_sub(at) > LOST_US);
        // It stays at the thing it was sent to for as long as that is said.
        if !awake
            || self
                .thing_at
                .is_some_and(|at| now_us.saturating_sub(at) > FRESH_US)
        {
            self.thing_at = None;
        }
        if (lost || !awake || done) && self.thing_at.is_none() {
            for offset in &mut self.offset {
                *offset -= offset.clamp(-RETURN * step, RETURN * step);
            }
        }
        self.turned = self.offset != before;
        self.offset
    }

    fn forget(&mut self) {
        self.sights = 0;
    }

    /// The stream asked to look at the face in view: follow it from now on,
    /// whatever the mood, until it is gone or a look goes elsewhere.
    pub fn look_asked(&mut self) {
        self.asked = true;
    }

    /// The look asked for begins: the head goes to the face at once, `turn`
    /// (yaw and pitch, counts) from where the gaze has it, and stays. The
    /// sights taken before are of the old aim, and count no more.
    pub fn look_to(&mut self, turn: [f32; 2]) {
        for (axis, offset) in self.offset.iter_mut().enumerate() {
            let reach = self.looking.reach[axis];
            *offset = (*offset + turn[axis]).clamp(-reach, reach);
        }
        self.forget();
        // With the face let go of, this is a glance at them, and goes back as
        // after talk.
        self.attended_at = self.last_us;
    }

    /// The newest look said whether the head is to let go of the face in it
    /// (`body/gaze_command`'s `let_go`): the stream's look is then not followed,
    /// and the head goes back as after talk. Followed again once it isn't, with
    /// no new look asked, while the face is still in view.
    pub fn let_go(&mut self, let_go: bool) {
        self.let_go = let_go;
    }

    /// The stream attends to a thing `turn` (yaw and pitch, counts) from where
    /// the gaze has the head: it goes there and stays while that is said
    /// ([`Gaze::still_at_thing`]).
    pub fn look_at_thing(&mut self, turn: [f32; 2], now_us: u64) {
        self.look_to(turn);
        self.thing_at = Some(now_us);
    }

    /// The thing the head was sent to is said again, or no more: then the head
    /// goes back as after talk, or takes up the face it was let go of.
    pub fn still_at_thing(&mut self, said: bool, now_us: u64) {
        if self.thing_at.is_some() {
            self.attended_at = Some(now_us);
            self.thing_at = said.then_some(now_us);
        }
    }

    /// A look was asked elsewhere (a direction, a peek): the face is no
    /// longer followed for the stream's look.
    pub fn look_away(&mut self) {
        self.asked = false;
    }

    /// Whether the gaze follows a face for the stream's look.
    pub fn following_asked(&self) -> bool {
        self.asked
    }

    /// Someone arrived at `now_us`: for [`ARRIVAL_US`] a lamp at rest turns
    /// to the face its sights agree on. The body says it only when
    /// `room/presence`'s `someone` goes from a fresh false to true, and not
    /// while the lamp is kept quiet or still.
    pub fn arrive(&mut self, now_us: u64) {
        self.arrived_at = Some(now_us);
    }

    /// The arrival's turn is not to be made: kept quiet or still for
    /// someone. What it turned already goes back as after talk.
    pub fn end_arrival(&mut self) {
        self.arrived_at = None;
        self.owed = None;
    }

    /// Whether someone arrived within [`ARRIVAL_US`] of `now_us`.
    pub fn arriving(&self, now_us: u64) -> bool {
        self.arrived_within(now_us, ARRIVAL_US)
    }

    /// Whether the turn to someone arriving waits for the lamp to be still:
    /// the newest look came with no picture's age.
    pub fn needs_stillness(&self) -> bool {
        !self.placed
    }

    /// Whether a turn to someone arriving is being made or still owed.
    pub fn arrival_due(&self, now_us: u64) -> bool {
        self.owed.is_some() || self.arriving(now_us)
    }

    /// Whether someone arrived within `within_us` of `now_us`.
    pub fn arrived_within(&self, now_us: u64, within_us: u64) -> bool {
        self.arrived_at
            .is_some_and(|at| now_us.saturating_sub(at) <= within_us)
    }

    /// The base's turn toward a place `toward` across the picture (-1 its
    /// left edge, 1 its right), in counts of yaw: what a face there would be
    /// turned by, the same share of it and inside the same reach (#1679: a
    /// reading lamp turned toward the book it was asked to light).
    pub fn toward(&self, toward: f32) -> f32 {
        if !toward.is_finite() {
            return 0.0;
        }
        (self.looking.turn[0] * toward.clamp(-1.0, 1.0) * SHARE)
            .clamp(-self.looking.reach[0], self.looking.reach[0])
    }

    /// Whether a turn toward `toward` goes to the side a face was last seen
    /// on, while it is not lost (`LOST_US`, as the gaze lets go): a search
    /// never looks toward a person (#1738). A face near the middle, or one
    /// on the other side, refuses nothing.
    pub fn face_toward(&self, toward: f32, now_us: u64) -> bool {
        let fresh = self
            .face_at
            .is_some_and(|at| now_us.saturating_sub(at) <= LOST_US);
        fresh
            && self
                .face_x
                .is_some_and(|x| x.abs() > FACE_SIDE && x * toward > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A camera 30 degrees wide either side, on a base that turns the
    /// picture the opposite way: 342 counts for the half-picture.
    const LOOKING: Looking = Looking {
        turn: [342.0, 200.0],
        reach: [300.0, 150.0],
    };

    /// A face at this bearing, in counts of yaw and pitch from the pose's
    /// own direction, as a camera turned by `offset` shows it.
    fn shown(bearing: [f32; 2], offset: [f32; 2]) -> Option<Seen> {
        let x = (bearing[0] - offset[0]) / LOOKING.turn[0];
        let y = (bearing[1] - offset[1]) / LOOKING.turn[1];
        Some(Seen {
            face: (x.abs() <= 1.0 && y.abs() <= 1.0).then_some(Sight {
                x,
                y,
                size: 0.2,
                turned: 0.0,
            }),
        })
    }

    /// Run for `seconds`, the eyes looking every 150 ms and the head taking
    /// half a second over each move. Returns the offset and how many moves.
    fn watch(
        gaze: &mut Gaze,
        bearing: Option<[f32; 2]>,
        mood: Mood,
        now: &mut u64,
        seconds: f32,
    ) -> ([f32; 2], u32) {
        let mut offset = gaze.step(None, mood, true, 10_000_000, *now);
        let (mut moved_at, mut moves) = (0u64, 0);
        for step in 0..(seconds * 50.0) as u64 {
            *now += 20_000;
            let moving = *now < moved_at + 500_000;
            let still_us = if moving {
                0
            } else {
                *now - (moved_at + 500_000).min(*now)
            };
            let seen = (step % 7 == 0).then(|| match bearing {
                // While it moves the picture is of somewhere on the way.
                Some(bearing) if !moving => shown(bearing, offset).unwrap(),
                Some(_) => Seen { face: None },
                None => Seen { face: None },
            });
            let next = gaze.step(seen, mood, true, still_us, *now);
            if next != offset && bearing.is_some() {
                moved_at = *now;
                moves += 1;
            }
            offset = next;
        }
        (offset, moves)
    }

    /// A lamp at rest for `seconds`, the eyes looking every 240 ms (every
    /// 600 ms with nobody there, as `docs/eyes.md` says, is slower and
    /// never turns sooner) and the head half a second over each move.
    /// `face(t)` is the bearing of a face in view at `t` seconds, if any.
    /// Returns when the offset first changed, and the offset at the end.
    /// `arrives` is when the body says someone arrived, if it does.
    fn at_rest(
        gaze: &mut Gaze,
        face: impl Fn(f32) -> Option<[f32; 2]>,
        arrives: Option<f32>,
        from: f32,
        seconds: f32,
    ) -> (Option<f32>, [f32; 2], u32) {
        at_rest_eyes(gaze, face, arrives, from, seconds, false)
    }

    /// As [`at_rest`]; `in_motion`: a look still has the face while the head
    /// moves, as the lamp's own eyes give it.
    fn at_rest_eyes(
        gaze: &mut Gaze,
        face: impl Fn(f32) -> Option<[f32; 2]>,
        arrives: Option<f32>,
        from: f32,
        seconds: f32,
        in_motion: bool,
    ) -> (Option<f32>, [f32; 2], u32) {
        let mut offset = gaze.step(None, Mood::Resting, true, 10_000_000, (from * 1e6) as u64);
        let (mut moved_at, mut first, mut moves) = (None::<u64>, None, 0);
        for step in 1..=(seconds * 50.0) as u64 {
            let now = (from * 1e6) as u64 + step * 20_000;
            let t = now as f32 / 1e6;
            if arrives.is_some_and(|at| t >= at && t - 0.02 < at) {
                gaze.arrive(now);
            }
            let moving = moved_at.is_some_and(|at| now < at + 500_000);
            let still_us = moved_at.map_or(10_000_000, |at| now.saturating_sub(at + 500_000));
            let seen = (step % 12 == 0).then(|| match face(t) {
                Some(bearing) if in_motion || !moving => shown(bearing, offset).unwrap(),
                _ => Seen { face: None },
            });
            let next = gaze.step(seen, Mood::Resting, true, still_us, now);
            if next != offset {
                if moved_at.is_none_or(|at| now > at + 500_000) {
                    moves += 1;
                }
                moved_at = Some(now);
                first.get_or_insert(t);
            }
            offset = next;
        }
        (first, offset, moves)
    }

    /// A look asked while the head moves (the arrival's turn, a gesture)
    /// still finds the face: a sight in motion keeps the aim taken still, and
    /// so does an empty sight; the aim lapses after its sight limit.
    #[test]
    fn a_face_seen_while_the_head_moves_keeps_the_aim_taken_still() {
        use std::time::Duration;
        let lens = Looking::new([600, 450], [400, 150]).unwrap();
        let face = |x| Seen {
            face: Some(Sight {
                x,
                y: 0.0,
                size: 0.2,
                turned: 0.0,
            }),
        };
        let mut target = FaceTarget::default();
        let ms = Duration::from_millis;
        // Still: two sights at the same head, an aim taken.
        target.observe(ms(0), Some(face(0.5)), Some(lens), [0.0, 0.0]);
        target.observe(ms(100), Some(face(0.5)), Some(lens), [0.0, 0.0]);
        let aim = target.turn(ms(100), lens, [0.0, 0.0]).unwrap();
        assert_eq!(aim, [300.0, 0.0]);
        // The head turns toward it: sights in motion keep the aim, which is
        // where the face is, so less is left to turn.
        target.observe(ms(200), Some(face(0.3)), Some(lens), [60.0, 0.0]);
        target.observe(ms(300), Some(face(0.1)), Some(lens), [150.0, 0.0]);
        assert_eq!(target.turn(ms(300), lens, [150.0, 0.0]), Some([150.0, 0.0]));
        // An empty sight leaves it, moving or not: the face was there a
        // moment ago.
        target.observe(ms(400), Some(Seen { face: None }), Some(lens), [200.0, 0.0]);
        assert_eq!(target.turn(ms(400), lens, [200.0, 0.0]), Some([100.0, 0.0]));
        target.observe(ms(500), Some(Seen { face: None }), Some(lens), [200.0, 0.0]);
        assert_eq!(target.turn(ms(500), lens, [200.0, 0.0]), Some([100.0, 0.0]));
        // Only empty sights after it: gone at the sight limit.
        let mut at = ms(500);
        while at <= ms(100) + crate::lease::FACE_IN_VIEW {
            at += ms(100);
            target.observe(at, Some(Seen { face: None }), Some(lens), [200.0, 0.0]);
        }
        assert_eq!(target.turn(at, lens, [200.0, 0.0]), None);
        // A lamp with no lens keeps none.
        let mut target = FaceTarget::default();
        target.observe(ms(0), Some(face(0.5)), Some(lens), [0.0, 0.0]);
        target.observe(ms(100), Some(face(0.5)), None, [0.0, 0.0]);
        assert_eq!(target.turn(ms(100), lens, [0.0, 0.0]), None);
        // Kept only through motion, never past the sight limit.
        let mut target = FaceTarget::default();
        target.observe(ms(0), Some(face(0.5)), Some(lens), [0.0, 0.0]);
        target.observe(ms(100), Some(face(0.5)), Some(lens), [0.0, 0.0]);
        let mut head = 0.0;
        let mut at = ms(100);
        while at < crate::lease::FACE_IN_VIEW + ms(500) {
            at += ms(100);
            head += 5.0;
            target.observe(at, Some(face(0.4)), Some(lens), [head, 0.0]);
        }
        assert_eq!(target.turn(at, lens, [head, 0.0]), None);
    }

    /// Piece Q (the PM's 12:25): at rest the gaze follows nobody of itself;
    /// once the stream asks to look at the face (`look_asked`), it follows it
    /// in its small corrections as it follows someone talking, and lets go
    /// once the face has been gone for `FRESH_US`, or a look goes elsewhere.
    #[test]
    fn at_rest_the_streams_look_is_followed_until_the_face_is_gone() {
        let mut gaze = Gaze::new(LOOKING);
        let (_, offset, moves) = at_rest(&mut gaze, |_| Some([200.0, -80.0]), None, 0.0, 4.0);
        assert_eq!((offset, moves), ([0.0; 2], 0), "followed nobody asked");
        gaze.look_asked();
        let (first, offset, _) = at_rest(&mut gaze, |_| Some([200.0, -80.0]), None, 4.0, 4.0);
        assert!(first.is_some() && offset[0] > 100.0, "{offset:?}");
        assert!(gaze.following_asked());
        // Gone: no face for longer than FRESH_US ends it, and the head lets go.
        let (_, offset, _) = at_rest(&mut gaze, |_| None, None, 8.0, 10.0);
        assert!(!gaze.following_asked());
        assert!(offset[0].abs() < 1.0, "{offset:?}");
        // A look elsewhere ends it too.
        gaze.look_asked();
        gaze.look_away();
        assert!(!gaze.following_asked());
    }

    /// #12872, piece 4: the person stays in view while the stream looks at the
    /// mug. The head lets go of them, and takes them up again with no new look.
    #[test]
    fn a_face_let_go_of_is_not_followed_until_it_is_taken_up_again() {
        let mut gaze = Gaze::new(LOOKING);
        let there = |_| Some([200.0, -80.0]);
        // In view before the look is asked, as on the lamp.
        gaze.step(
            shown([200.0, -80.0], [0.0; 2]),
            Mood::Resting,
            true,
            10_000_000,
            0,
        );
        gaze.look_asked();
        let (_, offset, _) = at_rest_eyes(&mut gaze, there, None, 0.0, 4.0, true);
        assert!(offset[0] > 100.0, "{offset:?}");
        gaze.let_go(true);
        let (_, offset, _) = at_rest_eyes(&mut gaze, there, None, 4.0, 10.0, true);
        assert_eq!(offset, [0.0; 2], "still on them");
        // A look asked meanwhile is a glance: there, a moment, and back.
        gaze.look_to([200.0, 0.0]);
        let (_, offset, _) = at_rest_eyes(&mut gaze, there, None, 14.0, 1.0, true);
        assert_eq!(offset[0], 200.0, "it left at once");
        let (_, offset, _) = at_rest_eyes(&mut gaze, there, None, 15.0, 10.0, true);
        assert_eq!(offset, [0.0; 2], "it stayed");
        gaze.let_go(false);
        let (_, offset, _) = at_rest_eyes(&mut gaze, there, None, 25.0, 4.0, true);
        assert!(offset[0] > 100.0, "{offset:?}");
    }

    #[test]
    fn someone_arriving_at_a_lamp_at_rest_is_turned_to_within_a_second() {
        let mut gaze = Gaze::new(LOOKING);
        // Nobody for 12 s, then someone comes in to the side at 12.1 s. The
        // eyes see them at 12.24 s and say `room/presence` at once; the body
        // reads it within 0.1 s and says the arrival.
        let (came, arrives) = (12.1, 12.3);
        let (first, offset, moves) = at_rest(
            &mut gaze,
            |t| (t >= came).then_some([200.0, -80.0]),
            Some(arrives),
            0.0,
            13.6,
        );
        let started = first.expect("the head never turned") - came;
        eprintln!("the turn began {started:.2} s after they came into view, {moves} move(s)");
        // After the light (Expression lifts it on the same arrival), within
        // the design's 0.3 to 0.8 s.
        assert!((0.3..=0.8).contains(&started), "{started}");
        assert!(offset[0] > 100.0, "{offset:?}");
        assert!(moves <= 2, "{moves}");
        // Then it lets go, as after talk, the person still there: no stare.
        let (_, offset, _) = at_rest(&mut gaze, |_| Some([200.0, -80.0]), None, 13.6, 8.0);
        assert!(offset[0].abs() < 1.0, "{offset:?}");
    }

    /// An arrival said on the step a move begins (a gesture), which the
    /// body's still count shows a step late, is owed its turn: made once
    /// the move has ended, with the face seen from the arrival on.
    #[test]
    fn an_arrival_as_a_move_begins_is_owed_its_turn() {
        let (arrives, gesture) = (2.0, (2.0, 4.5));
        let mut gaze = Gaze::new(LOOKING);
        let mut offset = [0.0; 2];
        let (mut moved_at, mut first) = (None::<u64>, None::<f32>);
        for step in 1..=(10.0 * 50.0) as u64 {
            let now = step * 20_000;
            let t = now as f32 / 1e6;
            if t >= arrives && t - 0.02 < arrives {
                gaze.arrive(now);
            }
            let last = t - 0.02;
            let since = if last >= gesture.1 {
                (gesture.1 * 1e6) as u64
            } else {
                0
            };
            let since = moved_at.map_or(since, |at| since.max(at + 500_000));
            let still_us = if last >= gesture.0 && last < gesture.1 {
                0
            } else {
                now.saturating_sub(since)
            };
            let seen =
                (t >= arrives && step % 12 == 0).then(|| shown([200.0, -80.0], offset).unwrap());
            let next = gaze.step(seen, Mood::Resting, true, still_us, now);
            if next != offset {
                moved_at = Some(now);
                first.get_or_insert(t);
            }
            offset = next;
        }
        let after = first.map(|at| at - gesture.1);
        assert!(
            after.is_some_and(|after| (0.3..=1.5).contains(&after)),
            "{after:?}"
        );
    }

    /// The arrival's own turn, made on the step it is said, is a move the
    /// next step's still count shows: it owes no second moment.
    #[test]
    fn the_arrivals_own_turn_owes_nothing() {
        let mut gaze = Gaze::new(LOOKING);
        let mut offset = [0.0; 2];
        let mut moved_at = None::<u64>;
        for step in 1..=(3.0 * 50.0) as u64 {
            let now = step * 20_000;
            let t = now as f32 / 1e6;
            if t >= 2.0 && t - 0.02 < 2.0 {
                gaze.arrive(now);
            }
            let still_us = moved_at.map_or(now, |at| now.saturating_sub(at + 500_000));
            let seen = (step % 12 == 0).then(|| shown([200.0, -80.0], offset).unwrap());
            let next = gaze.step(seen, Mood::Resting, true, still_us, now);
            if next != offset {
                moved_at = Some(now);
            }
            offset = next;
            if t > 2.1 {
                assert!(moved_at.is_some(), "the arrival turned at once");
                assert_eq!(gaze.owed, None, "at {t}");
            }
        }
    }

    /// Someone arriving at a folded lamp: it rises when it does (here 1.5 s
    /// after the arrival, over 6 s), and once it stands still it turns to
    /// them as a lamp at rest does, within a second. One that rises too long
    /// after the arrival ([`OWED_US`]) owes nothing, and an arrival ended
    /// (kept quiet or still) is not owed. A second arrival while the first's
    /// turn is owed is owed from its own time: here the lamp stands 15 s
    /// after the first, 7 s after the second, and turns. An arrival while
    /// the lamp rises (woken by something else), or on its first awake step,
    /// is owed too.
    #[test]
    fn a_folded_lamp_turns_to_whoever_arrived_once_it_has_risen() {
        // (arrivals, rise, ended, turns once standing, turns its base as it
        // rises): the base turns as it rises only for an arrival within
        // `RISE_TURN_US` of the rise, with fresh sights taken folded.
        for (arrivals, rise, ended, turns, rise_turns) in [
            (&[2.0][..], 3.5, false, true, true),
            (&[2.0], 10.0, false, false, false),
            (&[2.0], 3.5, true, false, false),
            (&[2.0, 10.0], 11.0, false, true, true),
            (&[3.0], 1.0, false, true, false),
            (&[3.5], 3.5, false, true, true),
        ] {
            let stood = rise + 6.0;
            let mut gaze = Gaze::new(LOOKING);
            let mut offset = [0.0; 2];
            let (mut moved_at, mut first) = (None::<u64>, None::<f32>);
            let (mut rising, mut held) = (Vec::new(), None::<[f32; 2]>);
            for step in 1..=(20.0 * 50.0) as u64 {
                let now = step * 20_000;
                let t = now as f32 / 1e6;
                if arrivals.iter().any(|&at| t >= at && t - 0.02 < at) {
                    gaze.arrive(now);
                    if ended {
                        gaze.end_arrival();
                    }
                }
                let awake = t >= rise;
                let since = (stood * 1e6) as u64;
                let since = moved_at.map_or(since, |at| since.max(at + 500_000));
                // The body's still count is a step late: the first awake step
                // still reads the fold's stillness.
                let still_us = if awake && t - 0.02 < rise {
                    10_000_000
                } else if awake {
                    now.saturating_sub(since)
                } else {
                    10_000_000
                };
                let seen = (step % 12 == 0).then(|| shown([200.0, -80.0], offset).unwrap());
                let next = gaze.step(seen, Mood::Resting, awake, still_us, now);
                if next != offset {
                    moved_at = Some(now);
                    if t < stood {
                        rising.push((t, next));
                    } else {
                        first.get_or_insert(t);
                    }
                }
                if t < stood {
                    held = Some(next);
                }
                offset = next;
            }
            let case = format!("arrivals {arrivals:?}, rise {rise}, ended {ended}");
            if rise_turns {
                // One turn of the base as it begins to rise, toward the face
                // (`SHARE` of it), its pitch left to the rise; held until it
                // stands.
                let [(at, turned)] = rising[..] else {
                    panic!("{case}: turned as it rose {rising:?}");
                };
                assert!((rise..=rise + 0.1).contains(&at), "{case}: at {at}");
                assert!((130.0..=150.0).contains(&turned[0]), "{case}: {turned:?}");
                assert_eq!(turned[1], 0.0, "{case}: the pitch is the rise's");
                assert_eq!(held, Some(turned), "{case}: let go before it stood");
            } else {
                assert!(rising.is_empty(), "{case}: turned as it rose {rising:?}");
            }
            match first {
                Some(at) if turns => {
                    let after = at - stood;
                    assert!((0.3..=1.2).contains(&after), "{case}: {after}");
                }
                None if !turns => {}
                _ => panic!("{case}: turned at {first:?}"),
            }
        }
    }

    /// The base turns toward where the face is as the lamp rises, not where
    /// it was: a face that moves across the picture over many folded sights
    /// before the rise is turned to by its last three (Reviewer 4's HOLD on
    /// #12553: past six sights the ring kept two stale ones).
    #[test]
    fn the_turn_as_it_rises_follows_the_newest_folded_sights() {
        for sights in [3, 7, 10, 20] {
            let mut gaze = Gaze::new(LOOKING);
            let mut now = 0;
            // Folded and still: the face walks from the left edge to 200
            // counts right of the middle, the last three sights there.
            for n in 0..sights {
                now += 250_000;
                let bearing = if n + 3 >= sights {
                    200.0
                } else {
                    -300.0 + 20.0 * n as f32
                };
                gaze.step(
                    shown([bearing, 0.0], [0.0; 2]),
                    Mood::Resting,
                    false,
                    10_000_000,
                    now,
                );
            }
            gaze.arrive(now);
            now += 20_000;
            // The first awake step still reads the fold's stillness.
            let turned = gaze.step(None, Mood::Resting, true, 10_000_000, now);
            let want = LOOKING.turn[0] * (200.0 / LOOKING.turn[0]) * SHARE;
            assert!(
                (turned[0] - want).abs() < 1.0,
                "{sights} sights: {turned:?}, want {want}"
            );
        }
    }

    #[test]
    fn at_rest_nobody_arriving_moves_nothing() {
        // Nobody at all.
        let mut gaze = Gaze::new(LOOKING);
        let (first, offset, _) = at_rest(&mut gaze, |_| None, None, 0.0, 12.0);
        assert_eq!((first, offset), (None, [0.0; 2]));
        // A face with no arrival said (someone at the desk all along, whose
        // face drops for 11 s while they read and comes back): no turn.
        let mut gaze = Gaze::new(LOOKING);
        let (first, offset, _) = at_rest(
            &mut gaze,
            |t| (!(2.0..13.0).contains(&t)).then_some([200.0, -80.0]),
            None,
            0.0,
            16.0,
        );
        assert_eq!((first, offset), (None, [0.0; 2]));
        // An arrival ended before its turn (kept quiet or still): no turn.
        let mut gaze = Gaze::new(LOOKING);
        gaze.arrive(1_000_000);
        gaze.end_arrival();
        let (first, offset, _) = at_rest(&mut gaze, |_| Some([200.0, -80.0]), None, 1.0, 3.0);
        assert_eq!((first, offset), (None, [0.0; 2]));
    }

    #[test]
    fn it_turns_to_a_face_in_a_few_corrections_and_then_keeps_still() {
        let mut gaze = Gaze::new(LOOKING);
        let mut now = 1_000_000;
        let (offset, moves) = watch(
            &mut gaze,
            Some([200.0, -80.0]),
            Mood::Listening,
            &mut now,
            8.0,
        );
        // Within the near band of the face, and it got there without hunting.
        assert!((offset[0] - 200.0).abs() < 342.0 * 0.15, "{offset:?}");
        assert!((offset[1] + 80.0).abs() < 200.0 * 0.20, "{offset:?}");
        assert!((2..=6).contains(&moves), "{moves}");
        // Nothing more happens while the face stays where it is.
        let (after, more) = watch(
            &mut gaze,
            Some([200.0, -80.0]),
            Mood::Listening,
            &mut now,
            5.0,
        );
        assert_eq!((after, more), (offset, 0));
    }

    #[test]
    fn a_gain_set_too_high_still_settles_and_the_reach_is_never_passed() {
        // The picture is in truth worth 342 counts; told 500, each
        // correction overshoots a little and the next is smaller.
        let mut gaze = Gaze::new(Looking {
            turn: [500.0, 200.0],
            reach: [300.0, 150.0],
        });
        let mut now = 1_000_000;
        let (offset, _) = watch(
            &mut gaze,
            Some([150.0, 0.0]),
            Mood::Listening,
            &mut now,
            12.0,
        );
        assert!((offset[0] - 150.0).abs() < 342.0 * 0.15 + 1.0, "{offset:?}");
        // A face further round than the gaze may go: it stops at its reach.
        let mut gaze = Gaze::new(LOOKING);
        let mut now = 1_000_000;
        let mut offset = [0.0; 2];
        for _ in 0..40 {
            now += 200_000;
            let seen = Some(Seen {
                face: Some(Sight {
                    x: 0.9,
                    y: 0.9,
                    size: 0.2,
                    turned: 0.0,
                }),
            });
            offset = gaze.step(seen, Mood::Listening, true, 1_000_000, now);
        }
        assert_eq!(offset, [300.0, 150.0]);
    }

    #[test]
    fn it_does_not_correct_from_a_moving_picture_or_while_it_thinks_or_rests() {
        let face = |x: f32| {
            Some(Seen {
                face: Some(Sight {
                    x,
                    y: 0.0,
                    size: 0.2,
                    turned: 0.0,
                }),
            })
        };
        for (mood, still_us) in [
            (Mood::Listening, 100_000),
            (Mood::Thinking, 5_000_000),
            (Mood::Resting, 5_000_000),
        ] {
            let mut gaze = Gaze::new(LOOKING);
            let mut now = 1_000_000;
            for _ in 0..30 {
                now += 150_000;
                assert_eq!(gaze.step(face(0.8), mood, true, still_us, now), [0.0; 2]);
            }
        }
        // Speaking, a face a little off the middle is left alone; one well
        // off it is turned to.
        let mut gaze = Gaze::new(LOOKING);
        let mut now = 1_000_000;
        for _ in 0..9 {
            now += 150_000;
            assert_eq!(
                gaze.step(face(0.3), Mood::Speaking, true, 5_000_000, now),
                [0.0; 2]
            );
        }
        let mut offset = [0.0; 2];
        for _ in 0..3 {
            now += 150_000;
            offset = gaze.step(face(0.6), Mood::Speaking, true, 5_000_000, now);
        }
        assert!((offset[0] - 342.0 * 0.6 * SHARE).abs() < 0.01, "{offset:?}");
    }

    #[test]
    fn with_nobody_there_it_does_nothing_and_after_a_while_lets_go() {
        let mut gaze = Gaze::new(LOOKING);
        let mut now = 1_000_000;
        // Never a face: never a move. It does not search.
        let (offset, _) = watch(&mut gaze, None, Mood::Listening, &mut now, 10.0);
        assert_eq!(offset, [0.0; 2]);
        // It found someone, and they left.
        let (found, _) = watch(
            &mut gaze,
            Some([200.0, 0.0]),
            Mood::Listening,
            &mut now,
            6.0,
        );
        assert!(found[0] > 100.0);
        let (held, _) = watch(&mut gaze, None, Mood::Listening, &mut now, 5.0);
        assert_eq!(held, found, "a few seconds without a face is not goodbye");
        let (gone, _) = watch(&mut gaze, None, Mood::Resting, &mut now, 8.0);
        assert_eq!(gone, [0.0; 2]);
        // A lamp that folds down looks at nobody, face or no face.
        let (again, _) = watch(
            &mut gaze,
            Some([200.0, 0.0]),
            Mood::Listening,
            &mut now,
            6.0,
        );
        assert!(again[0] > 100.0);
        let mut offset = again;
        for _ in 0..300 {
            now += 20_000;
            offset = gaze.step(
                shown([200.0, 0.0], offset),
                Mood::Resting,
                false,
                5_000_000,
                now,
            );
        }
        assert_eq!(offset, [0.0; 2]);
    }

    #[test]
    fn the_datagram_is_the_one_the_eyes_send_and_a_gaze_is_taken_only_inside_its_caps() {
        let text = r#"{"face":{"x":0.25,"y":-0.5,"size":0.2,"turned":0.0}}"#;
        let seen: Seen = serde_json::from_str(text).unwrap();
        assert_eq!(seen.face.unwrap().x, 0.25);
        assert_eq!(serde_json::to_string(&seen).unwrap(), text);
        assert_eq!(
            serde_json::from_str::<Seen>(r#"{"face":null}"#)
                .unwrap()
                .face,
            None
        );
        assert!(serde_json::from_str::<Seen>(r#"{"face":null,"goal":2100}"#).is_err());
        assert!(Looking::new([-342, 200], [300, 150]).is_ok());
        assert!(Looking::new([901, 200], [300, 150]).is_err());
        assert!(Looking::new([727, 553], [250, 120]).is_ok());
        assert!(Looking::new([342, 200], [500, 150]).is_ok());
        assert!(Looking::new([342, 200], [501, 150]).is_err());
        assert!(Looking::new([342, 200], [300, 201]).is_err());
    }

    #[test]
    fn a_person_seen_before_they_talk_is_turned_to_as_the_lamp_begins_to_listen() {
        let face = Some(Seen {
            face: Some(Sight {
                x: 0.6,
                y: 0.0,
                size: 0.2,
                turned: 0.0,
            }),
        });
        let rest = |gaze: &mut Gaze, now: &mut u64| {
            for _ in 0..5 {
                *now += 250_000;
                assert_eq!(
                    gaze.step(face, Mood::Resting, true, 5_000_000, *now),
                    [0.0; 2],
                    "a resting lamp does not turn"
                );
            }
        };
        // The first tick of listening, with no new look yet.
        let (mut gaze, mut now) = (Gaze::new(LOOKING), 1_000_000);
        rest(&mut gaze, &mut now);
        now += 20_000;
        let offset = gaze.step(None, Mood::Listening, true, 5_000_000, now);
        assert!((offset[0] - 342.0 * 0.6 * SHARE).abs() < 0.01, "{offset:?}");
        // The eyes said nothing since: where they were is not known.
        let (mut gaze, mut now) = (Gaze::new(LOOKING), 1_000_000);
        rest(&mut gaze, &mut now);
        now += FRESH_US + 1;
        assert_eq!(
            gaze.step(None, Mood::Listening, true, 5_000_000, now),
            [0.0; 2]
        );
        // The head moved since: the looks showed another place.
        let (mut gaze, mut now) = (Gaze::new(LOOKING), 1_000_000);
        rest(&mut gaze, &mut now);
        now += 20_000;
        gaze.step(None, Mood::Resting, true, 0, now);
        now += 20_000;
        assert_eq!(
            gaze.step(None, Mood::Listening, true, 20_000, now),
            [0.0; 2]
        );
    }

    #[test]
    fn after_a_long_rest_the_newest_looks_still_decide_the_turn() {
        let face = |x| {
            Some(Seen {
                face: Some(Sight {
                    x,
                    y: 0.0,
                    size: 0.2,
                    turned: 0.0,
                }),
            })
        };
        // More looks than a u8 holds: a person at their desk for minutes,
        // who then moves to the other side and begins to talk.
        for rested in [10, 254, 255, 256, 300, 1000] {
            let (mut gaze, mut now) = (Gaze::new(LOOKING), 1_000_000);
            for x in std::iter::repeat_n(0.6, rested).chain([-0.6; 3]) {
                now += 250_000;
                gaze.step(face(x), Mood::Resting, true, 5_000_000, now);
            }
            now += 20_000;
            let offset = gaze.step(None, Mood::Listening, true, 5_000_000, now);
            assert!(
                (offset[0] + 342.0 * 0.6 * SHARE).abs() < 0.01,
                "after {rested} looks at rest: {offset:?}"
            );
        }
    }

    #[test]
    fn it_lets_go_a_moment_after_the_talk_even_with_the_person_still_there() {
        let face = Some(Seen {
            face: Some(Sight {
                x: 0.6,
                y: 0.0,
                size: 0.2,
                turned: 0.0,
            }),
        });
        let (mut gaze, mut now) = (Gaze::new(LOOKING), 1_000_000);
        let mut offset = [0.0; 2];
        for _ in 0..3 {
            now += 150_000;
            offset = gaze.step(face, Mood::Listening, true, 5_000_000, now);
        }
        assert!(offset[0] > 100.0, "{offset:?}");
        // Thinking, as long as it takes, is still looking at them.
        for _ in 0..60 {
            now += 150_000;
            offset = gaze.step(face, Mood::Thinking, true, 5_000_000, now);
        }
        assert!(offset[0] > 100.0, "{offset:?}");
        // At rest the head stays a moment, then goes back, face or not.
        let turned = offset[0];
        for _ in 0..10 {
            now += 150_000;
            offset = gaze.step(face, Mood::Resting, true, 5_000_000, now);
        }
        assert_eq!(offset[0], turned, "not at once");
        for _ in 0..40 {
            now += 150_000;
            offset = gaze.step(face, Mood::Resting, true, 5_000_000, now);
        }
        assert_eq!(offset, [0.0; 2]);
    }
}

#[cfg(test)]
mod stray {
    use super::*;

    #[test]
    fn one_stray_sight_among_three_moves_nothing() {
        let sight = |x: f32, y: f32| {
            Some(Seen {
                face: Some(Sight {
                    x,
                    y,
                    size: 0.13,
                    turned: 0.0,
                }),
            })
        };
        let looking = Looking::new([727, 553], [250, 120]).unwrap();
        // As on lamp-4ace: a face near the middle, and once a "face" in the
        // far corner of the picture.
        let mut gaze = Gaze::new(looking);
        let mut now = 1_000_000;
        let mut offset = [0.0; 2];
        for seen in [sight(-0.06, 0.0), sight(0.83, -0.65), sight(-0.05, 0.05)] {
            now += 150_000;
            offset = gaze.step(seen, Mood::Listening, true, 5_000_000, now);
        }
        assert_eq!(offset, [0.0; 2]);
        // Two of three off to one side is a face off to one side.
        let mut gaze = Gaze::new(looking);
        for seen in [sight(-0.27, 0.0), sight(0.83, -0.65), sight(-0.27, 0.05)] {
            now += 150_000;
            offset = gaze.step(seen, Mood::Listening, true, 5_000_000, now);
        }
        assert!(
            (offset[0] + 727.0 * 0.27 * SHARE).abs() < 0.01,
            "{offset:?}"
        );
        assert_eq!(offset[1], 0.0);
    }

    /// #1679 (the review on #1730): a turn toward a place across the picture
    /// is the turn the gaze makes to a face seen there, the same way and as
    /// far, so "left" in the picture never turns the lamp right.
    #[test]
    fn a_turn_toward_a_place_is_the_turn_to_a_face_seen_there() {
        let face = |x: f32| {
            Some(Seen {
                face: Some(Sight {
                    x,
                    y: 0.0,
                    size: 0.2,
                    turned: 0.0,
                }),
            })
        };
        for x in [-0.6f32, 0.6] {
            let mut gaze = Gaze::new(Looking {
                turn: [342.0, 200.0],
                reach: [300.0, 150.0],
            });
            let mut now = 1_000_000;
            let mut offset = [0.0; 2];
            for _ in 0..3 {
                now += 150_000;
                offset = gaze.step(face(x), Mood::Speaking, true, 5_000_000, now);
            }
            assert!(offset[0] != 0.0, "the gaze turned to the face at {x}");
            assert!(
                (gaze.toward(x) - offset[0]).abs() < 0.01,
                "toward({x}) = {} against the face's {}",
                gaze.toward(x),
                offset[0]
            );
        }
    }
}
