//! The sitting kept through a short closing (#6543): when the gate closes
//! for a while that is not one of the closings that wipe at once, the
//! posture window and the doing timers are kept, in memory only and
//! unsaid, for at most [`KEEP_US`], and go on if the gate opens again
//! within it.
//!
//! On a live person the gate closed four times in eight minutes on brief
//! misreads and a face lost for a moment (lamp-06c1, run 3), and each
//! closing forgot the posture window, so with three samples wanted it was
//! almost never said. There is no stranger check any more (the owner's
//! word on #6543), so a misread, a second face or a guest closes nothing.
//!
//! - **Wiped at once** ([`Hard`]): `room/stood_up`, a forget
//!   (`memory/forgot`), the opt-in off, the privacy closed (the slide, or
//!   the voice muting capture), and the lamp asleep. The doing timers keep
//!   their own rule for the privacy, sleep and the opt-in: a sitting does
//!   not end on them (it never did).
//! - **Kept, for at most [`KEEP_US`]**: any other closing, so nobody in
//!   view, the face lost, and a reading gone stale (presence, the privacy
//!   lease, sleep not known).
//! - **Nothing is sent or said while kept.** The gate stays as it is: no
//!   frame is asked of the camera, a request under way is stopped and its
//!   answer dropped, and no `humans/posture`, `humans/doing` or
//!   `humans/doing_seen` is said from what is kept.
//! - **Goes on** only when the gate opens again, and only on the face it
//!   was kept for: the passing
//!   id and box of the one face in view the last step it was open are kept
//!   with it ([`Away`]). The same id goes on ([`Step::Resumed`]). A new id
//!   goes on too ([`Step::Carried`]) only when all of these hold: exactly
//!   one face is in view, the gate was closed at most [`CARRY_GAP_US`]
//!   (4 s, the eyes' `KNOWN_HOLD`), and the two boxes' centres are apart
//!   at most the new box's width (the eyes' own follow rule). The eyes
//!   keep a passing id only 1.5 s and the gate reads nobody only after a
//!   2 s stale list, so the same face always comes back under a new id
//!   (lamp-06c1, 23 Nov: a slump wiped posture's window 2 s after "gate
//!   nobody"). Any other id wipes it ([`Why::OtherFace`]), so a second
//!   remembered person within the 120 s never takes on the first one's
//!   window or timers (the Reviewer-lead's P2 on #7251); only someone in
//!   the same place within 4 s, alone in view, is carried, which the first
//!   builder took for a timer on #6543. Past [`KEEP_US`] closed, both are
//!   wiped as before.
//!   The posture window's samples older than its `KEPT_US` (2 min) still age out.
//! - **Whose it is, by the world's number for them** (28 Dec, #13038), where
//!   the world says one: then it goes on for them under any passing id, after
//!   any closing within [`KEEP_US`], and with somebody beside them; and not
//!   for another number, in the same place either. A face the world has no
//!   number for yet is waited for, unsaid. If the world takes the number
//!   back from the face it went on for, it was somebody else all along, and
//!   it is wiped then. Somebody else the world has out of the lamp's reach
//!   is passed over while a sitting is under way, as if not in view
//!   ([`crate::watch::Readings::sitting_of`]). The rule by the passing id above
//!   is what is left while the world says nothing.
//! - **Timers only.** The keep holds posture's window and the sitting's
//!   timers (break, drink, eating, desk time and the counts), never a
//!   name, an identity, a memory or a record about a person. Only an
//!   [`Away::timer`] carries onto a new id; an [`Away::default`] (the rule
//!   for anything kept about a person) goes on only on the same id (the
//!   first builder's condition on #6543).
//! - **The journal** says when each is kept, goes on, or is wiped, and why
//!   (the gate's word). On a carry it adds the old and new passing ids, the
//!   gap in ms and the centres' distance against the width; on a wipe for
//!   another face, what failed (the gap, the place, or the faces in view).
//!   Passing ids are the eyes', gone with the face, never a name.
//! - **The next sitting** ([`Seat`]) counts from the arrival the world has,
//!   as ever, but never from before the last time the chair emptied: 120 s
//!   closed ([`Why::Expired`]), or a held sitting ended on another face
//!   ([`crate::hold::End::OtherFace`]). `room/activity`'s `sitting_s` is
//!   the room's, forgives a gap under two minutes and knows no face, so on
//!   lamp-06c1's run 8 the next person's `break_s_ago` counted the first
//!   one's time (the first builder's rule on #6543). A stand-up, a forget,
//!   and the gate opening on a new id without the hold (most often the
//!   same person looking back up) begin from the arrival as before.
//!   After an empty picture two numbers alone do not prove a change.
//!   When the eyes distinguish the two, count from the new face's first look.
use crate::gate::{Closed, Inputs};
use crate::hold;
use crate::sitting::Sitting;
use crate::watch::{Again, OnTrack, Track};

/// The longest a closing keeps the sitting's windows.
pub const KEEP_US: u64 = 120_000_000;

/// The longest closing a kept timer carries onto a new passing id in the
/// same place ([`Away::timer`]): the eyes' `KNOWN_HOLD`
/// (`crates/eyes/src/who.rs`, 4 s), the longest they hold a known person
/// through checks that find nobody. pai-eyes is not a dependency of
/// pai-seen, so it is named here. lamp-06c1's gaps were 2 s and 1 s.
pub const CARRY_GAP_US: u64 = 4_000_000;

/// A closing that wipes at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hard {
    StoodUp,
    Forgot,
    OptInOff,
    PrivacyClosed,
    Asleep,
}

impl Hard {
    pub fn as_str(self) -> &'static str {
        match self {
            Hard::StoodUp => "stood_up",
            Hard::Forgot => "forgot",
            Hard::OptInOff => "no_opt_in",
            Hard::PrivacyClosed => "privacy_closed",
            Hard::Asleep => "asleep",
        }
    }

    /// Whether it ends the sitting's doing timers too: the privacy, sleep
    /// and the opt-in never ended a sitting on their own.
    fn ends_sitting(self) -> bool {
        matches!(self, Hard::StoodUp | Hard::Forgot)
    }
}

/// What one step of `serve` knows.
#[derive(Clone, Copy, Debug)]
pub struct Now<'a> {
    pub now_us: u64,
    /// The gate's inputs this step.
    pub inputs: &'a Inputs,
    /// The one face in view ([`crate::watch::Readings::on_track`]).
    pub seen: &'a OnTrack,
    pub stood_up: bool,
    pub forgot: bool,
    /// Posture's gate ([`crate::pose::gate`]).
    pub posture_gate: Result<(), Closed>,
    /// The desk's line (`serve`'s `desk`: presence only).
    pub desk: Result<(), Closed>,
    /// Posture's window is being watched ([`crate::pose::Pose::watching`]).
    pub watching: bool,
}

/// Whether this step's closing wipes at once, and why.
pub fn hard(now: &Now<'_>) -> Option<Hard> {
    let inputs = now.inputs;
    if now.stood_up {
        Some(Hard::StoodUp)
    } else if now.forgot {
        Some(Hard::Forgot)
    } else if !inputs.opted_in {
        Some(Hard::OptInOff)
    } else if inputs.privacy_open == Some(false) {
        Some(Hard::PrivacyClosed)
    } else if inputs.asleep == Some(true) {
        Some(Hard::Asleep)
    } else {
        None
    }
}

/// Why something kept was wiped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Hard(Hard),
    /// Closed for [`KEEP_US`].
    Expired,
    /// The gate opened again on another face than the one it was kept for
    /// (another passing id not carried, or none known when it was kept).
    OtherFace,
    /// It was open all the while, and by the world somebody else is there alone now.
    HandedOn,
}

/// What to do with one thing kept this step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// Open, or nothing to keep: as without this module.
    Open,
    /// The gate closed this step: kept, from now.
    Began,
    /// Still closed, still kept.
    Kept,
    /// Open again within [`KEEP_US`] on the same passing id: goes on.
    Resumed,
    /// Open again within [`CARRY_GAP_US`] on a new passing id, the one face
    /// in view, in the same place: a timer goes on ([`Away::timer`]).
    Carried,
    /// Wipe it now.
    Wiped(Why),
}

impl Step {
    /// Held this step: nothing taken, sent or said from it.
    pub fn holds(self) -> bool {
        matches!(self, Step::Began | Step::Kept)
    }

    pub fn wipes(self) -> bool {
        matches!(self, Step::Wiped(_))
    }

    /// The journal's line for `what`, without the `pai-seen: ` prefix,
    /// on a change only; `closed` is the gate's word.
    pub fn line(self, what: &str, closed: &str) -> Option<String> {
        self.line_with(what, closed, None)
    }

    /// [`Step::line`], with the keep's `detail` of this step
    /// ([`Plan::posture_detail`]) after it in brackets.
    pub fn line_with(self, what: &str, closed: &str, detail: Option<&str>) -> Option<String> {
        let line = self.bare_line(what, closed)?;
        Some(match detail {
            Some(detail) => format!("{line} ({detail})"),
            None => line,
        })
    }

    fn bare_line(self, what: &str, closed: &str) -> Option<String> {
        let keep_s = KEEP_US / 1_000_000;
        match self {
            Step::Open | Step::Kept => None,
            Step::Began => Some(format!(
                "{what} kept unsaid for up to {keep_s} s: the gate closed ({closed})"
            )),
            Step::Resumed => Some(format!(
                "{what} goes on: the gate opened again within {keep_s} s"
            )),
            Step::Carried => Some(format!(
                "{what} goes on: the gate opened again within {} s on a new passing id in the same place",
                CARRY_GAP_US / 1_000_000
            )),
            Step::Wiped(Why::Expired) => Some(format!(
                "{what} wiped: the gate stayed closed {keep_s} s ({closed})"
            )),
            Step::Wiped(Why::OtherFace) => Some(format!(
                "{what} wiped: the gate opened again on another face than the one it was kept for"
            )),
            Step::Wiped(Why::HandedOn) => Some(format!("{what} wiped: somebody else is there now")),
            Step::Wiped(Why::Hard(hard)) => {
                Some(format!("{what} wiped at once ({})", hard.as_str()))
            }
        }
    }
}

/// One thing kept through a closing: since when it is closed, and whose
/// it is: the passing id and box of the one face in view the last step it
/// was open (in memory only, never said).
///
/// [`Away::default`] goes on only on the same passing id: the rule for
/// anything kept about a person. [`Away::timer`] also carries onto a new
/// id in the same place after a short closing ([`Step::Carried`]): for
/// timers only (the first builder's condition on #6543).
#[derive(Clone, Debug, Default)]
pub struct Away {
    since_us: Option<u64>,
    face: Option<Track>,
    /// The world's number for whoever that was, if it had one.
    whose: Option<String>,
    /// A timer: carried onto a new id in the same place.
    carries: bool,
    /// This step's journal detail: a carry, or why another face wiped it.
    detail: Option<String>,
    /// Kept since a new face took the place without the picture ever being empty, until the world says whose it is.
    in_place: bool,
    /// The world was asked whose a new face is and hasn't said: its falling silent since is no answer.
    asked: bool,
}

impl Away {
    /// A timer's keep: carried onto a new passing id after a short closing
    /// in the same place, with one face in view.
    pub fn timer() -> Self {
        Self {
            carries: true,
            ..Self::default()
        }
    }

    /// This step's journal detail, if any: the old and new passing ids,
    /// the gap and the centres' distance on a carry, or why another face
    /// was not carried.
    pub fn detail(&self) -> Option<&str> {
        self.detail.as_deref()
    }

    /// One step at `now_us`: whether its gate is `closed`, a closing that
    /// wipes at once, whether there is anything to keep, who is in view, and
    /// how many faces are (the gate's `faces`).
    pub fn step(
        &mut self,
        now_us: u64,
        closed: bool,
        hard: Option<Hard>,
        holding: bool,
        seen: &OnTrack,
        faces: Option<usize>,
    ) -> Step {
        let face = seen.track.as_ref();
        self.detail = None;
        if !holding {
            self.since_us = None;
            self.belongs_to(None, seen);
            return Step::Open;
        }
        if let Some(hard) = hard {
            self.since_us = None;
            self.belongs_to(None, seen);
            return Step::Wiped(Why::Hard(hard));
        }
        if !closed {
            // What is kept about a person goes on for the very same passing id alone, whatever the world says.
            let whose = self.whose.as_deref().filter(|_| self.carries);
            let again = seen.again(whose);
            let its_own = (face.zip(self.face.as_ref())).is_some_and(|(new, old)| new.id == old.id);
            let unknown = again == Again::NotYet
                || self.asked && again == Again::ByIdAlone && whose.is_some() && !its_own;
            if let Some(since) = self.since_us
                && unknown
                && now_us.saturating_sub(since) < KEEP_US
            {
                self.asked = true;
                return Step::Kept;
            }
            let in_place = std::mem::take(&mut self.in_place);
            self.asked = false;
            // The camera id may still be the same when the world withdraws
            // a guess. Check before resuming it or dropping the old number.
            if seen.taken_back(self.face.as_ref().map(|f| f.id.as_str()), whose) {
                self.since_us = None;
                self.belongs_to(face, seen);
                self.detail = Some("the world took their number back".to_owned());
                return Step::Wiped(Why::OtherFace);
            }
            if let Some(since) = self.since_us.take() {
                if again == Again::Yes {
                    let theirs = self.whose.as_deref().and_then(|whose| seen.theirs(whose));
                    self.belongs_to(theirs, seen);
                    return Step::Resumed;
                }
                self.whose = None;
                let kept = self.face.take();
                // Goes on for the face it was kept for.
                if let (Some(new), Some(old)) = (face, kept.as_ref())
                    && new.id == old.id
                {
                    self.belongs_to(face, seen);
                    return Step::Resumed;
                }
                if again != Again::ByIdAlone {
                    self.belongs_to(face, seen);
                    self.detail = Some("by the world it is somebody else".to_owned());
                    return Step::Wiped(match in_place {
                        true => Why::HandedOn,
                        false => Why::OtherFace,
                    });
                }
                if !self.carries {
                    return Step::Wiped(Why::OtherFace);
                }
                let gap_us = now_us.saturating_sub(since);
                return match carry(kept.as_ref(), face, faces, gap_us) {
                    Ok(detail) => {
                        self.belongs_to(face, seen);
                        self.detail = Some(detail);
                        Step::Carried
                    }
                    Err(why) => {
                        self.detail = Some(why);
                        Step::Wiped(Why::OtherFace)
                    }
                };
            }
            let id = self.face.as_ref().map(|face| face.id.as_str());
            let number = face.and_then(|face| seen.number(&face.id));
            let another = face.is_some_and(|face| id.is_some_and(|id| id != face.id));
            // The picture is a moment ahead of the world: whose the new face is, it says with its next word (Rooms 16 on #13080, 29 Dec).
            if another && again == Again::NotYet {
                (self.since_us, self.in_place, self.asked) = (Some(now_us), true, true);
                return Step::Began;
            }
            let handed_on = self.carries
                && another
                && (number.zip(self.whose.as_deref())).is_some_and(|(new, old)| new != old);
            if face.is_some() {
                self.belongs_to(face, seen);
            }
            if handed_on {
                return Step::Wiped(Why::HandedOn);
            }
            return Step::Open;
        }
        match self.since_us {
            None => {
                self.since_us = Some(now_us);
                Step::Began
            }
            Some(since) if now_us.saturating_sub(since) >= KEEP_US => {
                self.since_us = None;
                Step::Wiped(Why::Expired)
            }
            Some(_) => Step::Kept,
        }
    }
}

/// The centre of a box (xmin, ymin, xmax, ymax).
fn centre(edges: &[f32; 4]) -> (f32, f32) {
    ((edges[0] + edges[2]) / 2.0, (edges[1] + edges[3]) / 2.0)
}

/// Whether a timer kept for `kept` carries onto `new` after `gap_us`
/// closed: one face in view (`faces`), the gap at most [`CARRY_GAP_US`],
/// and the centres apart at most the new box's width (the eyes' follow
/// rule, `crates/eyes/src/bus_out.rs`, #4885). `Ok` is the journal's
/// detail of the carry; `Err` says what failed.
fn carry(
    kept: Option<&Track>,
    new: Option<&Track>,
    faces: Option<usize>,
    gap_us: u64,
) -> Result<String, String> {
    let Some(old) = kept else {
        return Err("no face known when it was kept".to_owned());
    };
    let new = match (faces, new) {
        (Some(1), Some(new)) => new,
        (Some(1), None) => return Err("the face in view has no passing id".to_owned()),
        (Some(count), _) => return Err(format!("{count} faces in view")),
        (None, _) => return Err("the faces in view not known".to_owned()),
    };
    let (old_id, new_id) = (&old.id, &new.id);
    let gap_ms = gap_us / 1_000;
    if gap_us > CARRY_GAP_US {
        return Err(format!(
            "{old_id} to {new_id} after {gap_ms} ms, over {} ms",
            CARRY_GAP_US / 1_000
        ));
    }
    let (old_x, old_y) = centre(&old.edges);
    let (new_x, new_y) = centre(&new.edges);
    let apart = (new_x - old_x).hypot(new_y - old_y);
    let width = new.edges[2] - new.edges[0];
    if apart > width {
        return Err(format!(
            "{old_id} to {new_id} after {gap_ms} ms: centres {apart:.3} apart, over the new box's width {width:.3}"
        ));
    }
    Ok(format!(
        "{old_id} to {new_id} after {gap_ms} ms: centres {apart:.3} apart, within the new box's width {width:.3}"
    ))
}

impl Away {
    /// It is kept for `face` from here on, whoever the world says that is.
    fn belongs_to(&mut self, face: Option<&Track>, seen: &OnTrack) {
        let number = face.and_then(|face| seen.number(&face.id));
        let same = face.is_some_and(|face| self.face.as_ref().is_some_and(|was| was.id == face.id));
        // The world may fall silent for a moment, and the same face is still theirs.
        if number.is_some() || !same {
            self.whose = number.map(str::to_owned);
        }
        self.face = face.cloned();
    }

    /// A held sitting ended on another face ([`Keep::step`]): wiped
    /// as [`Why::OtherFace`], and kept from now for `face`, the one in
    /// view.
    fn other_face(&mut self, seen: &OnTrack) -> Step {
        self.since_us = None;
        self.belongs_to(seen.track.as_ref(), seen);
        self.detail = None;
        Step::Wiped(Why::OtherFace)
    }
}

/// What one step does with the posture window and the doing timers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plan {
    pub hard: Option<Hard>,
    pub posture: Step,
    pub sitting: Step,
    /// A late comparison or a restored sitting supersedes the timers already sent.
    corrected: bool,
    /// The journal's detail of `posture`'s step ([`Away::detail`]).
    pub posture_detail: Option<String>,
    /// The journal's detail of `sitting`'s step ([`Away::detail`]).
    pub sitting_detail: Option<String>,
}

impl Plan {
    /// The last publication no longer describes this sitting.
    pub fn timers_changed(&self) -> bool {
        self.sitting.wipes() || self.corrected
    }

    /// Posture's journal line ([`Step::line_with`]).
    pub fn posture_line(&self, closed: &str) -> Option<String> {
        self.posture
            .line_with("posture's window", closed, self.posture_detail.as_deref())
    }

    /// The sitting's journal line ([`Step::line_with`]).
    pub fn sitting_line(&self, closed: &str) -> Option<String> {
        self.sitting.line_with(
            "the sitting's timers",
            closed,
            self.sitting_detail.as_deref(),
        )
    }
}

/// The posture window's keep and the doing timers', as `serve` steps them:
/// both timers ([`Away::timer`]).
#[derive(Clone, Debug)]
pub struct Keep {
    posture: Away,
    sitting: Away,
}

impl Default for Keep {
    fn default() -> Self {
        Self {
            posture: Away::timer(),
            sitting: Away::timer(),
        }
    }
}

impl Keep {
    /// One step: `sitting`, a sitting is under way; `other_face`, a held
    /// sitting ended this step on another face
    /// ([`crate::hold::End::OtherFace`]), which wipes both as
    /// [`Why::OtherFace`].
    pub fn step(&mut self, now: &Now<'_>, sitting: bool, other_face: bool) -> Plan {
        let hard = hard(now);
        let (seen, faces) = (now.seen, now.inputs.faces);
        let posture_closed = now.posture_gate.is_err();
        let posture = if other_face && now.watching {
            self.posture.other_face(seen)
        } else {
            self.posture
                .step(now.now_us, posture_closed, hard, now.watching, seen, faces)
        };
        // The sitting ends, as before, only on the desk's own line (nobody).
        let sitting_closed = matches!(now.desk, Err(Closed::Nobody));
        let sitting_hard = hard.filter(|hard| hard.ends_sitting());
        let sitting = if other_face && sitting {
            self.sitting.other_face(seen)
        } else {
            self.sitting.step(
                now.now_us,
                sitting_closed,
                sitting_hard,
                sitting,
                seen,
                faces,
            )
        };
        Plan {
            hard,
            posture,
            sitting,
            corrected: false,
            posture_detail: self.posture.detail().map(str::to_owned),
            sitting_detail: self.sitting.detail().map(str::to_owned),
        }
    }
}

/// Whether this step shows the chair emptied, so the next sitting never
/// counts from before it: the sitting's timers wiped after 120 s closed
/// ([`Why::Expired`]), or a held sitting ended on another face
/// (`held_other_face`). [`Why::HandedOn`] is [`Seat::step`]'s own, as nobody
/// left the chair empty then. The keep's own [`Why::OtherFace`] (the gate open
/// on a new id, most often the same person looking back up), a stand-up
/// and a forget are not.
pub fn chair_emptied(sitting: Step, held_other_face: bool) -> bool {
    held_other_face || sitting == Step::Wiped(Why::Expired)
}

/// How a sitting begun this step is made: `serve`'s switches and
/// readings.
#[derive(Clone, Copy, Debug)]
pub struct Begin {
    /// The arrival the world has from the eyes (a gap under two minutes forgiven), or now.
    pub arrived_us: u64,
    /// `PAI_SEEN_MORE_DOINGS` on.
    pub more: bool,
    /// `PAI_SEEN_BREAK_IS_STANDING` on.
    pub break_is_standing: bool,
    /// When the world last told of a standing up (the eyes' `room/stood_up`).
    pub stood_up_us: Option<u64>,
}

/// The first look at a new face, kept across missed looks and provisional
/// world numbers. An empty look has no arrival time of its own.
#[derive(Clone, Debug)]
struct Arrival {
    face: String,
    before: String,
    at_us: u64,
    unlike: bool,
    new_number: bool,
}

/// The sitting as `serve` steps it each step: the keep's plan, its wipe,
/// and the next sitting's beginning ([`crate::sitting::begins_us`]).
#[derive(Clone, Debug, Default)]
pub struct Seat {
    keep: Keep,
    sitting: Option<Sitting>,
    /// When the chair last emptied ([`chair_emptied`]), or went to somebody else ([`Why::HandedOn`]).
    emptied_us: Option<u64>,
    /// When the sitting under way was last open.
    open_us: u64,
    arrival: Option<Arrival>,
    /// The sittings of those whose place somebody else took, by the world's number, and when each was last open: theirs again if they are back
    /// within [`KEEP_US`]. In memory only, and never said while set aside.
    aside: Vec<(String, u64, Sitting)>,
}

impl Seat {
    /// The sitting under way, if one is.
    pub fn sitting(&self) -> Option<&Sitting> {
        self.sitting.as_ref()
    }

    /// Whose it is, by the world's number for them, if it had one ([`crate::watch::Readings::sitting_of`]).
    pub fn whose(&self) -> Option<&str> {
        self.sitting.as_ref()?;
        self.keep.sitting.whose.as_deref()
    }

    /// The passing id of the face it was last on.
    pub fn face(&self) -> Option<&str> {
        self.sitting.as_ref()?;
        Some(self.keep.sitting.face.as_ref()?.id.as_str())
    }

    pub fn sitting_mut(&mut self) -> Option<&mut Sitting> {
        self.sitting.as_mut()
    }

    /// Only an actual sighting can start or replace the wait. A missed
    /// picture while the world is catching up leaves it alone.
    fn first_look(&mut self, now: &Now<'_>) {
        let Some(face) = &now.seen.track else { return };
        if self.arrival.as_ref().is_some_and(|a| a.face == face.id) {
            return;
        }
        self.arrival = self
            .face()
            .filter(|before| *before != face.id)
            .map(|before| Arrival {
                face: face.id.clone(),
                before: before.to_owned(),
                at_us: now.now_us,
                unlike: false,
                new_number: false,
            });
    }

    /// After a gap a new world number alone can be the same sitter. The
    /// comparison and the number can come in either order.
    fn change_of_sitter(&mut self, now: &Now<'_>, plan: &mut Plan) {
        let Some(a) = self.arrival.as_mut().filter(|a| {
            now.seen
                .track
                .as_ref()
                .is_some_and(|face| a.face == face.id)
        }) else {
            if plan.sitting == Step::Wiped(Why::HandedOn) {
                self.emptied_us = Some(now.now_us);
            }
            return;
        };
        a.unlike |= now.seen.unlike.contains(&a.before);
        a.new_number |= plan.sitting == Step::Wiped(Why::OtherFace);
        if plan.sitting == Step::Wiped(Why::HandedOn) || a.new_number && a.unlike {
            self.emptied_us = Some(a.at_us);
            if !plan.sitting.wipes()
                && let Some(sitting) = self.sitting.as_mut()
            {
                sitting.arrived_after(a.at_us);
                plan.corrected = true;
            }
            self.arrival = None;
        }
    }

    /// One step after the hold's (`hold_notes`, this step's): the keep's
    /// plan, the sitting wiped when it says so, and one begun when someone
    /// is at the desk (`now.desk`) and none is under way.
    pub fn step(&mut self, now: &Now<'_>, hold_notes: &[hold::Note], begin: &Begin) -> Plan {
        let held_other_face = hold::ended_on_other_face(hold_notes);
        let whose = self.whose().map(str::to_owned);
        self.first_look(now);
        let mut plan = self.keep.step(now, self.sitting.is_some(), held_other_face);
        if chair_emptied(plan.sitting, held_other_face) {
            self.emptied_us = Some(now.now_us);
            self.arrival = None;
        } else {
            self.change_of_sitter(now, &mut plan);
        }
        if plan.hard.is_some_and(Hard::ends_sitting) {
            self.aside.clear();
            self.arrival = None;
        }
        (self.aside).retain(|(_, left_us, _)| now.now_us.saturating_sub(*left_us) < KEEP_US);
        if plan.sitting.wipes() {
            let theirs = self.sitting.take().zip(whose);
            let taken = matches!(
                plan.sitting,
                Step::Wiped(Why::HandedOn) | Step::Wiped(Why::OtherFace)
            );
            if let Some((sitting, whose)) = theirs
                && taken
                && !held_other_face
            {
                self.aside.push((whose, self.open_us, sitting));
            }
        }
        // The world can recognise a return at once or after a provisional sitting began.
        let there = if self.sitting.is_none() && now.desk.is_ok() {
            now.seen
                .track
                .as_ref()
                .and_then(|face| now.seen.number(&face.id))
        } else {
            self.whose()
        };
        if let Some(there) = there
            && let Some(at) = self.aside.iter().position(|(whose, ..)| whose == there)
        {
            self.sitting = Some(self.aside.swap_remove(at).2);
            self.arrival = None;
            plan.corrected = true;
        }
        if now.desk.is_ok() && !plan.sitting.holds() {
            self.open_us = now.now_us;
        }
        if now.desk.is_ok() && self.sitting.is_none() {
            let begins = crate::sitting::begins_us(begin.arrived_us, self.emptied_us);
            let begun = Sitting::with_more(begins, begin.more);
            self.sitting = Some(if begin.break_is_standing {
                begun.break_is_standing(now.now_us, begin.stood_up_us)
            } else {
                begun
            });
        }
        // Tiredness, desk work and celebrating only while the opt-in is on: otherwise what was
        // seen is forgotten, of a sitting set aside too.
        if !now.inputs.opted_in {
            let aside = self.aside.iter_mut().map(|(.., sitting)| sitting);
            (self.sitting.iter_mut().chain(aside)).for_each(Sitting::forget_more);
        }
        plan
    }
}

#[cfg(test)]
mod tests;
