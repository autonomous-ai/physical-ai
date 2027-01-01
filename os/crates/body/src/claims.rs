//! One-shot body asks. Only the service thread touches RPC, JSON or the
//! outcome publisher. The servo thread takes at most one new ask per step.
use crate::{
    body::Glimpse,
    bus_out::ToldNews,
    clips::{self, Clip},
    moves::{self, Instead, MoveTag, Priority, Sent, Source},
};
use pai_bus::{Bus, Writer, monotonic_us, service::Server};
use pai_msgs::{
    ActProgress, Actor, ArmJoint, ArmSeat, BodyMoveEnd, BodyMoveReply, BodyMoveRequest, BodyNow,
    Claim, DrawnMove, GestureState, RobotOutcome, SeatReason, StandMotion, Went,
};
use serde_json::json;
use std::{
    collections::{HashMap, VecDeque},
    io,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::Duration,
};

const SERVICE: &str = BodyMoveRequest::SERVICE;
const TYPE: &str = BodyMoveRequest::STEM;
pub(crate) const CALLERS: &[Writer] = &[
    // Every move, whoever asks it: ranked by pai-act and sent by it alone (contract 0.194).
    Writer::new("pai-act.service", "pai"),
];

fn tag(source: Option<Source>) -> Option<MoveTag> {
    source?.claim
}

/// What `pai-act` says of who asked a move (contract 0.194), as the mood socket and `body/request` tell
/// it by who sends there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Asker {
    /// A program's outside the lamp, or an agent's ([`crate::body::Asked::program`]).
    pub program: bool,
    /// The lamp's height waits for its end ([`crate::body::Asked::app`]): any computer's, as
    /// `pai-act` tells a paired one's and a developer's program by one word.
    pub app: bool,
    /// A paired computer's, by its name: it plays while that computer holds the body, and not while
    /// someone talks with the lamp and none does ([`crate::body::Asked::replace`]).
    pub replace: bool,
}

/// Who asked the move of `source`.
pub fn asker(source: Option<Source>) -> Asker {
    use pai_msgs::ActFrom::{Agent, Computer};
    let paired = source.is_some_and(|source| moves::from_control(source.as_str()));
    tag(source).map_or_else(Asker::default, |tag| Asker {
        replace: paired && tag.from == Some(Computer),
        program: matches!(tag.from, Some(Computer | Agent)),
        app: tag.from == Some(Computer),
    })
}

/// Whether the stream asked the move of `source`, by a step's own act.
pub(crate) fn by_the_stream(source: Option<Source>) -> bool {
    tag(source).is_some_and(|tag| tag.from == Some(pai_msgs::ActFrom::Thought))
}

/// Whether an ask says what it takes the place of ([`Instead`]).
pub(crate) fn in_turn(source: Option<Source>) -> bool {
    tag(source).is_some_and(|tag| tag.instead != Instead::Unsaid)
}
// Ownership, not the array index, decides who can close or renew a slot.
// A stale servo result cannot release the next tenant after a timeout.
#[derive(Default)]
struct Slot {
    owner: AtomicU64,
    until: AtomicU64,
    playing: AtomicU64,
}
impl Slot {
    fn finish(&self, ticket: u64) -> bool {
        self.owner
            .compare_exchange(ticket, 0, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
    }

    fn snapshot(&self) -> (u64, u64) {
        let key = self.owner.load(Ordering::Acquire);
        let until = self.until.load(Ordering::Acquire);
        if self.owner.load(Ordering::Acquire) == key {
            (key, until)
        } else {
            (0, 0)
        }
    }
}

/// What plays, as the motor loop last saw it, for `body/now`: a ticket, [`Playing::CALLED`] for the
/// look on a call, [`Playing::OTHER`], or 0 for none of them.
struct Playing {
    key: AtomicU64,
    since: AtomicU64,
    /// Since when it sits at rest the way it sits, or 0 while it doesn't.
    sits: AtomicU64,
    /// The motor loop has begun to take moves.
    begun: AtomicBool,
    stand_motion: AtomicU8,
    /// Joint and reason in one atomic read. The motor loop never waits for the bus.
    arm_seat: AtomicU8,
}
impl Playing {
    const SEATS: [(&str, &str, bool, ArmJoint, SeatReason); 6] = [
        (
            "base_pitch",
            "hot",
            true,
            ArmJoint::Shoulder,
            SeatReason::HotUntilCool,
        ),
        (
            "base_pitch",
            "hot",
            false,
            ArmJoint::Shoulder,
            SeatReason::HotUntilHold,
        ),
        (
            "base_pitch",
            "strained",
            false,
            ArmJoint::Shoulder,
            SeatReason::StrainedUntilHold,
        ),
        (
            "elbow_pitch",
            "hot",
            true,
            ArmJoint::Elbow,
            SeatReason::HotUntilCool,
        ),
        (
            "elbow_pitch",
            "hot",
            false,
            ArmJoint::Elbow,
            SeatReason::HotUntilHold,
        ),
        (
            "elbow_pitch",
            "strained",
            false,
            ArmJoint::Elbow,
            SeatReason::StrainedUntilHold,
        ),
    ];

    /// No ticket: one is a small count.
    const CALLED: u64 = u64::MAX;
    /// A move that came another way than `body/move`.
    const OTHER: u64 = u64::MAX - 1;

    fn new() -> Self {
        Self {
            key: AtomicU64::new(0),
            since: AtomicU64::new(monotonic_us()),
            sits: AtomicU64::new(0),
            begun: AtomicBool::new(false),
            stand_motion: AtomicU8::new(u8::MAX),
            arm_seat: AtomicU8::new(u8::MAX),
        }
    }

    /// From the motor loop alone.
    fn see(&self, glimpse: &Glimpse) {
        self.stand_motion.store(
            glimpse.stand_motion.map_or(u8::MAX, |m| m as u8),
            Ordering::Release,
        );
        let seat = glimpse.seated.and_then(|(joint, why)| {
            Self::SEATS.iter().position(|&(name, kind, rests, ..)| {
                (joint, why, glimpse.seat_rests) == (name, kind, rests)
            })
        });
        self.arm_seat
            .store(seat.map_or(u8::MAX, |i| i as u8), Ordering::Release);
        let sits = glimpse.sits && !glimpse.limp;
        if sits != (self.sits.load(Ordering::Acquire) != 0) {
            let since = if sits { monotonic_us() } else { 0 };
            self.sits.store(since, Ordering::Release);
        }
        let key = if glimpse.gesture == Some(clips::CALLED.name) {
            Self::CALLED
        } else {
            match (glimpse.gesture, tag(glimpse.gesture_source)) {
                (Some(_), Some(tag)) => tag.ticket,
                (Some(_), None) if glimpse.gesture_asked => Self::OTHER,
                _ => 0,
            }
        };
        if self.key.load(Ordering::Acquire) != key {
            self.since.store(monotonic_us(), Ordering::Release);
            self.key.store(key, Ordering::Release);
        }
    }

    fn read(&self) -> (u64, u64) {
        let key = self.key.load(Ordering::Acquire);
        (key, self.since.load(Ordering::Acquire))
    }

    fn stand_motion(&self) -> Option<StandMotion> {
        let code = self.stand_motion.load(Ordering::Acquire);
        [
            StandMotion::Still,
            StandMotion::Rising,
            StandMotion::Folding,
        ]
        .into_iter()
        .find(|&motion| motion as u8 == code)
    }

    fn arm_seat(&self, previous: Option<ArmSeat>, at: u64) -> Option<ArmSeat> {
        let &(_, _, _, joint, reason) =
            Self::SEATS.get(usize::from(self.arm_seat.load(Ordering::Acquire)))?;
        let since_us = previous
            .filter(|s| s.joint == joint && s.reason == reason)
            .map_or(at, |s| s.since_us);
        Some(ArmSeat {
            head_hold_us: crate::unseat_in::HOLD_US,
            joint,
            reason,
            since_us,
        })
    }

    fn sits(&self) -> Option<u64> {
        Some(self.sits.load(Ordering::Acquire)).filter(|since| *since != 0)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Deadlines([(u64, u64); LIMIT], u64);
impl Deadlines {
    pub const EMPTY: Self = Self([(0, 0); LIMIT], 0);
    fn read(slots: &[Slot; LIMIT]) -> Self {
        let at = monotonic_us();
        Self(std::array::from_fn(|i| slots[i].snapshot()), at)
    }
    pub(crate) fn until(&self, source: Source) -> Option<u64> {
        source.claim.map(|t| {
            let (key, until) = self.0[slot(t.ticket)];
            // The slot's own: later once renewed, and now once its asker ends it.
            if key == t.ticket { until } else { t.until_us }
        })
    }
    /// Whether `source`'s ask still waits for its outcome. A lean's is told once it is in, and it plays
    /// its way back after that.
    fn open(&self, source: Source) -> bool {
        source
            .claim
            .is_some_and(|tag| self.0[slot(tag.ticket)].0 == tag.ticket)
    }

    /// Whether an ask that says what it takes the place of ([`Instead`]) may take that of `there`, what
    /// plays or waits to. None when it doesn't say, and the claims are ranked.
    pub(crate) fn may_take(&self, new: Option<Source>, there: Option<Source>) -> Option<bool> {
        let named = tag(new)?.instead;
        // A move that came another way has no ticket, whether it says who sent it or not, and no ask
        // can name it: `body/now` tells of it, so that `pai-act` waits for its end.
        if tag(there).is_none() {
            return (named != Instead::Unsaid).then_some(false);
        }
        let holds = there.filter(|&there| self.open(there));
        match named {
            Instead::Unsaid => None,
            Instead::Nothing => Some(holds.is_none()),
            Instead::Ticket(ticket) => {
                Some(holds.is_none_or(|there| tag(Some(there)).is_some_and(|t| t.ticket == ticket)))
            }
        }
    }

    /// Whether `owner`'s move has the head by a turn `pai-act` gave, and isn't over.
    pub(crate) fn holds_turn(&self, owner: Option<Source>) -> bool {
        in_turn(owner) && owner.is_some_and(|owner| self.open(owner))
    }

    pub fn expired(&self, source: Option<Source>) -> bool {
        source
            .and_then(|s| self.until(s))
            .is_some_and(|until| until <= if self.1 == 0 { monotonic_us() } else { self.1 })
    }
}
fn slot(ticket: u64) -> usize {
    ticket as usize % LIMIT
}

struct Active {
    ask: BodyMoveRequest,
    start: u64,
    name: &'static str,
    unit: Option<String>,
    /// Its asker ended it ([`BodyMoveEnd`]): its claim lapsed as it did, and its outcome says so.
    withdrawn: bool,
}
impl Active {
    /// Ends it now, by the way a lapsed claim goes: it eases out if it plays, and is let go if it waits.
    fn end(&mut self, now: u64, deadline: &AtomicU64) {
        self.withdrawn = true;
        self.ask.claim.until_us = now;
        deadline.store(now, Ordering::Release);
    }

    /// What its outcome gives as why.
    fn why(&self, why: Option<&'static str>) -> Option<&'static str> {
        if self.withdrawn && why == Some(EXPIRED) {
            Some(BodyMoveEnd::WHY)
        } else {
            why
        }
    }

    fn renew(&mut self, next: &BodyMoveRequest, unit: Option<&str>, deadline: &AtomicU64) -> bool {
        let old = &self.ask;
        let until = next.claim.until_us;
        if self.unit.as_deref() != unit
            || old.cause != next.cause
            || old.r#move != next.r#move
            || old.claim.priority != next.claim.priority
            || old.claim.source != next.claim.source
            || old.claim.clock_id != next.claim.clock_id
            || until <= old.claim.until_us
            || monotonic_us() >= old.claim.until_us
        {
            return false;
        }
        // A result sent while the worker waited for a call closes the slot.
        if deadline
            .compare_exchange(
                old.claim.until_us,
                until,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_err()
        {
            return false;
        }
        self.ask.claim.until_us = until;
        true
    }
}

/// Whether `source`'s move was on its way as the person's `stop` came, so it isn't played after it.
/// By when the person asked for it, if it says so (contract 0.122); else by when its ask was made
/// (`body/move`'s `asked_at_us`), against when the gate took the stop: a move of the lamp's own, made
/// between the words and the stop found in them, goes too. One that says neither is as it was.
pub fn asked_before(source: Source, stop: Option<crate::stop_in::When>) -> bool {
    let Some(stop) = stop else { return false };
    match (source.said_us, source.claim.and_then(|tag| tag.asked_at_us)) {
        (Some(said), _) => said < stop.said_us,
        (None, Some(asked)) => asked < stop.at_us,
        (None, None) => false,
    }
}

/// Whether a person's stop asked at `stopped_us` ends a move of this priority and source: any but
/// safety's, and one a person asked for no earlier than it (contract 0.122). One that doesn't say
/// when a person asked for it ends.
pub fn ended_by_stop(priority: Priority, source: Option<Source>, stopped_us: u64) -> bool {
    let said = source.and_then(|source| source.said_us);
    priority != Priority::Safety && said.is_none_or(|said| said < stopped_us)
}

type Owner = (Priority, Option<Source>);
/// Socket priorities are self-reported. They carry no authority to
/// claim a conversation, safety or person over a service request.
pub fn socket_rank(priority: Priority) -> Priority {
    priority.min(Priority::Skill)
}

/// Keep the existing arbitration untouched between two legacy asks. Between two claimed asks the
/// higher rank wins, and at the person's rank a newer ask from the same asker takes over its own
/// older one (`by_the_person_again`).
pub(crate) fn wins(new: Owner, old: Owner, external: bool) -> Option<bool> {
    match (tag(new.1), tag(old.1)) {
        (None, None) => None,
        (None, Some(_)) => Some(socket_rank(new.0) > old.0),
        (Some(_), None) if external => Some(new.0 > socket_rank(old.0)),
        (Some(_), _) => Some(new.0 > old.0 || by_the_person_again(new, old)),
    }
}

/// A move the person asked for while another they asked for still plays (piece Q, the PM's 14:59
/// on #12464: "do a curious move" said again was dropped "busy, person" three times in five): both
/// at the person's rank, from the same asker (`pai-act`, which asks at that rank
/// only under the line it is for). The person's newer ask is the one that plays; the older ends
/// as cut. Any other asker's, and the brain's own moves at a lower rank, still give way.
fn by_the_person_again(new: Owner, old: Owner) -> bool {
    new.0 == Priority::Person
        && old.0 == Priority::Person
        && new
            .1
            .zip(old.1)
            .is_some_and(|(new, old)| new.as_str() == old.as_str())
}

pub type Move = (&'static Clip, Priority, Source);

/// Why a move whose claim lapsed ended.
const EXPIRED: &str = "expired";
/// Why an ask is refused, as its reply says it.
const REFUSED: &str = "refused";
/// The motor loop hasn't begun: the lamp still folds as it starts, say, and no move would be looked at.
const NOT_READY: &str = "not_ready";
/// A drawn move this body can't play; the journal says what is wrong with it.
const UNPLAYABLE: &str = "unplayable";

fn admitted(
    ask: &BodyMoveRequest,
    sent: &mut Sent,
    ticket: u64,
    now: u64,
    unit: Option<&str>,
) -> Result<Move, &'static str> {
    let c = &ask.claim;
    let permitted = match unit {
        // What a person asked for, from the talker or the stream, comes with
        // the line they said as its cause.
        Some("pai-act.service") => {
            c.priority <= Priority::Conversation
                || (c.priority == Priority::Person && ask.cause.is_some())
        }
        _ => false,
    };
    if !permitted
        || (moves::from_control(&c.source) && ask.from != Some(pai_msgs::ActFrom::Computer))
        || ask.check().is_err()
        || !pai_msgs::is_code(&c.source)
        || !pai_bus::kernel_boot_id().is_some_and(|boot| c.holds_at(boot, now))
        || c.until_us - now > Claim::MOST_US
    {
        return Err(REFUSED);
    }
    let mut source = Source::new(&c.source).ok_or(REFUSED)?;
    let clip = match &ask.drawn {
        // A skill's own move, from the skill or passed on by `pai-act`.
        Some(drawn) => played(&ask.r#move, drawn, sent).map_err(|why| {
            eprintln!("pai-body: {}: {why}", moves::REFUSED);
            UNPLAYABLE
        })?,
        None => clips::posture(&ask.r#move)
            .or_else(|| clips::look(&ask.r#move, ask.level))
            .or_else(|| (ask.r#move == "look_at_face").then_some(&clips::FACE_LOOK))
            .or_else(|| (ask.r#move == clips::SHIFT.name).then_some(&clips::SHIFT))
            .or_else(|| crate::aim_run::marker(&ask.r#move))
            .ok_or(REFUSED)?,
    };
    if crate::idle::is_move(clip) || clip.name == clips::CALLED.name {
        return Err(REFUSED);
    }
    source.said_us = ask.said_us;
    source.claim = Some(MoveTag {
        ticket,
        until_us: c.until_us,
        asked_at_us: ask.asked_at_us,
        // The door knows which asks are open, and says which one this names.
        instead: Instead::Unsaid,
        from: ask.from,
    });
    Ok((clip, c.priority, source))
}

/// The clip of positions sent whole, held to what the body holds its own to
/// ([`moves::check_positions`]), whoever sent them, and never under a name `body/move` already plays.
fn played(name: &str, drawn: &DrawnMove, sent: &mut Sent) -> Result<&'static Clip, String> {
    if BodyMoveRequest::NAMED.contains(&name) {
        return Err(format!("{name:?} is one of the body's own moves"));
    }
    let file = moves::Move {
        name: name.to_owned(),
        step_ms: drawn.step_ms,
        frames: drawn.frames.clone(),
        hand_over_at_ms: drawn.hand_over_at_ms,
    };
    sent.keep_positions(file, drawn.path, drawn.as_it_is)
}

/// The open ask `by`'s move was asked with: what an outcome's `by_ask` says.
fn ask_of(open: &HashMap<u64, Active>, by: Option<Source>) -> Option<String> {
    let active = open.get(&tag(by)?.ticket)?;
    Some(active.ask.id.clone())
}

#[derive(Clone, Copy)]
struct Motion {
    name: &'static str,
    ticket: Option<u64>,
    since: u64,
    /// The body's own, asked by nobody.
    own: bool,
}
#[derive(Clone, Copy)]
struct End {
    motion: Motion,
    outcome: Went,
    why: Option<&'static str>,
    by: Option<Source>,
    at: u64,
    /// It is there and said done, and still plays (a look's hold, a lean's way back).
    plays_on: bool,
}

fn reason(why: &str) -> &'static str {
    if why == crate::body::STOPPED || why == crate::body::STOP_DROPPED {
        "stop"
    } else if why == crate::body::ACT_GONE || why == crate::body::ACT_GONE_DROPPED {
        "act_gone"
    } else if why == "dropped: no face in view" {
        "no_face"
    } else if why == "dropped: waiting for a hand" {
        "waiting"
    } else if why.contains("would tip") {
        "anti_tip"
    } else if why == crate::aim_run::NOT_CLEAR {
        "collides"
    } else if [moves::REPLACED, moves::HANDED_ON, moves::TURN_OVER].contains(&why) {
        "replaced"
    } else if [moves::CANT_STAND, moves::FOLDED, moves::MOVED_UNDER].contains(&why) {
        "not_standing"
    } else if why == moves::RAISED {
        "interrupted"
    } else if why == moves::TURN_TAKEN {
        BodyMoveRequest::PLAYING
    } else if why.contains("servo reads in a row were missed")
        || why.contains("goals in a row could not be sent")
    {
        "blind"
    } else if why.contains(EXPIRED) {
        EXPIRED
    } else if why.contains("hand") && !why.contains("handed") {
        "hand"
    } else if why.contains("paused") {
        "paused"
    } else if why.contains("asleep") {
        "asleep"
    } else if why.contains("joint could not keep up") {
        "servo"
    } else if why.contains("reach") {
        "reach"
    } else if why.contains("busy") || why.starts_with("ended: by") {
        "outranked"
    } else {
        "held"
    }
}

// Only fixed actor labels cross the bus, never the free-form socket source.
fn holder(why: &str, by: Option<Source>) -> Option<&'static str> {
    if why.contains("person") || reason(why) == "hand" || by.is_some_and(|s| s.as_str() == "person")
    {
        Some("person")
    } else if why.contains("conversation") {
        Some("voice")
    } else if why.contains("skill") || by.is_some_and(|s| s.as_str().starts_with("skill:")) {
        Some("skills")
    } else if why.contains("safety") {
        Some("safety")
    } else if by.is_some() || why.contains("idle") {
        Some("body")
    } else {
        None
    }
}

/// Why a clip ended and by whom, as `act/progress` tells it, from what `body/gesture` says of it:
/// for the part whose clip it was, so its own outcome gives the same codes.
pub fn told_end(why: Option<&str>, by: Option<&str>) -> (&'static str, Option<&'static str>) {
    let why = why.unwrap_or("dropped");
    (reason(why), holder(why, by.and_then(Source::new)))
}

#[derive(Default)]
struct Ledger {
    playing: Option<Motion>,
    hand: bool,
    /// The body step the playing motion began at, and whether it was
    /// already said done (`clips::LEAN_IN_STEPS`, `Glimpse::gesture_there`).
    began: u64,
    said: bool,
}
impl Ledger {
    fn step(&mut self, glimpse: &Glimpse, news: &[ToldNews], at: u64, mut emit: impl FnMut(End)) {
        let current = glimpse.gesture.map(|name| Motion {
            name,
            ticket: tag(glimpse.gesture_source).map(|t| t.ticket),
            since: at,
            own: !glimpse.gesture_asked,
        });
        let mut old = self.playing.take();
        // Use raw fates. The legacy gesture topic turns a stalled joint into
        // an ordinary Over, and omits a quiet hold altogether.
        let intake = news.iter().filter_map(|&((name, state, why), told)| {
            (state == GestureState::Dropped).then_some(((name, why.unwrap_or("dropped")), told))
        });
        for ((name, why), told) in intake.chain(glimpse.gesture_fates.iter_told()) {
            if why.starts_with("taken") {
                continue;
            }
            let ticket = tag(told.source).map(|t| t.ticket);
            let interrupted = old.is_some_and(|m| {
                m.name == name
                    && m.ticket == ticket
                    && (why.starts_with("ended")
                        || why == crate::body::QUIET_HELD
                        || reason(why) == "servo"
                        || ticket.is_some())
            });
            let motion = if interrupted {
                old.take().unwrap()
            } else {
                Motion {
                    name,
                    ticket,
                    since: at,
                    own: crate::idle::is_move_name(name) || name == clips::CALLED.name,
                }
            };
            // A `stand` or `fold` that what keeps the lamp as it is doesn't let happen has failed.
            let kept = clips::posture(name).is_some()
                && ["hand", "paused", "asleep"].contains(&reason(why));
            let outcome = if reason(why) == "servo" || why == moves::CANT_STAND || kept {
                Went::Failed
            } else if interrupted {
                Went::Cut
            } else {
                Went::Dropped
            };
            emit(End {
                motion,
                outcome,
                why: Some(reason(why)),
                by: told
                    .by
                    .filter(|s| s.claim.is_some())
                    .or_else(|| holder(why, told.by).and_then(Source::new)),
                at,
                plays_on: false,
            });
        }
        let same = old
            .zip(current)
            .is_some_and(|(a, b)| a.name == b.name && a.ticket == b.ticket);
        if !same && let Some(motion) = old {
            // The arm got there, whatever the head does or a hand holds by then.
            let there = glimpse.gesture_finished && clips::posture(motion.name).is_some();
            let cut = !there && (!glimpse.gesture_finished || glimpse.hand || current.is_some());
            let (outcome, why) = if cut {
                (Went::Cut, Some("interrupted"))
            } else if glimpse.gesture_short {
                // Held by the body's own bounds, it's the reach; a goal
                // written and not followed is the servo's.
                (
                    Went::Failed,
                    Some(if glimpse.gesture_held {
                        "reach"
                    } else {
                        "servo"
                    }),
                )
            } else {
                (Went::Did, None)
            };
            emit(End {
                motion,
                outcome,
                why,
                by: if glimpse.hand {
                    Source::new("person")
                } else {
                    glimpse
                        .gesture_source
                        .filter(|s| s.claim.is_some())
                        .or_else(|| current.and_then(|_| Source::new("body")))
                },
                at,
                plays_on: false,
            });
        }
        self.playing = if same { old } else { current };
        if !same {
            self.began = glimpse.step;
            self.said = false;
        }
        // A whole-arm look is done once it is there, and said then: the first
        // picture after that is the one it was asked for. Its own end is not
        // said again: the ask's slot takes one end (`Slot::finish`).
        if let Some(motion) = self.playing
            && motion.ticket.is_some()
            && !self.said
            && glimpse.gesture_there
        {
            self.said = true;
            emit(End {
                motion,
                outcome: Went::Did,
                why: None,
                by: None,
                at,
                plays_on: true,
            });
        }
        if glimpse.answered_name {
            emit(End {
                motion: Motion {
                    name: "called",
                    ticket: None,
                    since: at,
                    own: true,
                },
                outcome: Went::Did,
                why: None,
                by: None,
                at,
                plays_on: false,
            });
        }
        if glimpse.hand && !self.hand {
            emit(End {
                motion: Motion {
                    name: "yield",
                    ticket: None,
                    since: at,
                    own: true,
                },
                outcome: Went::Did,
                why: Some("hand"),
                by: None,
                at,
                plays_on: false,
            });
        }
        self.hand = glimpse.hand;
    }
}

// The server reserves a terminal slot for each accepted ask until it has
// collected that result. Legacy traffic cannot consume those slots.
const LIMIT: usize = 8;
pub struct Door {
    slots: Arc<[Slot; LIMIT]>,
    playing: Arc<Playing>,
    asks: mpsc::Receiver<Move>,
    results: mpsc::SyncSender<End>,
    legacy: mpsc::SyncSender<End>,
    ledger: Ledger,
    worker: Option<thread::JoinHandle<()>>,
    stop: mpsc::Sender<()>,
}
/// The Linux kit uses a symlink to a PTY. A real servo line never opts in.
pub fn simulated_port(unit: &str, device: &std::path::Path) -> bool {
    unit == "pai-sim"
        && cfg!(target_os = "linux")
        && pai_env::var_os("LAMPOS_CONTAINER").is_some_and(|v| v == "1")
        && device.canonicalize().is_ok_and(|p| {
            p.parent() == Some(std::path::Path::new("/dev/pts"))
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.parse::<u32>().is_ok())
        })
}

/// A scene's clock is the virtual lamp's: `pai-sim`'s unit, with a device that
/// is a PTY (`/dev/pts/N` on Linux, `/dev/ttysNNN` on a Mac), in a container
/// or not. No product unit is `pai-sim`, and a real servo line is no PTY
/// (`/dev/ttyUSB0`, `/dev/ttyACM0`, `/dev/ttyS0`, a by-id link to one). Only
/// `--clock-file` asks this: who may call the door stays `simulated_port`'s.
pub fn scene_port(unit: &str, device: &std::path::Path) -> bool {
    unit == "pai-sim" && device.canonicalize().is_ok_and(|p| is_pty(&p))
}

/// A PTY's own name: `/dev/pts/N` (Linux) or `/dev/ttysNNN` (a Mac).
fn is_pty(path: &std::path::Path) -> bool {
    let digits = |n: &str| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit());
    let name = path.file_name().and_then(|n| n.to_str());
    match path.parent().and_then(|p| p.to_str()) {
        Some("/dev/pts") => name.is_some_and(digits),
        Some("/dev") => name
            .and_then(|n| n.strip_prefix("ttys"))
            .is_some_and(digits),
        _ => false,
    }
}

// The container has no service manager. The bus checks credentials, and
// on the worker we compare the kernel's executable to the installed peer.
// Neither the claimed source nor the process name grants authority.
fn peer(exe: &std::path::Path, body: &std::path::Path) -> Option<&'static str> {
    use std::os::unix::fs::MetadataExt;
    let actual = exe.metadata().ok()?;
    [
        ("pai-mind", "pai-mind.service"),
        ("pai-act", "pai-act.service"),
    ]
    .into_iter()
    .find_map(|(name, unit)| {
        let expected = body.with_file_name(name).metadata().ok()?;
        (actual.is_file() && actual.dev() == expected.dev() && actual.ino() == expected.ino())
            .then_some(unit)
    })
}

/// The virtual lamp's scene clock (`pai-sim scene-clock`): a file the scene
/// player moves, `MONOTONIC_US WALL_MS`, read at each use, and its boot id.
/// On a scene only the body's `act/progress` follows it (the contract's
/// "On a scene's clock": topics only), so the scene's checks see one clock.
/// Its door and its claims stay the host's, and so do its pose and joints:
/// `pai-posture` takes a scene's joints from the scene, not from the real
/// body (#11936).
pub struct SceneClock {
    reading: Arc<SceneReading>,
    boot: String,
}

/// The scene clock's file, its last good reading kept: a file gone or half
/// written mid-run holds the time where it was (as `pai-posture`).
struct SceneReading {
    path: std::path::PathBuf,
    last: std::sync::Mutex<(u64, u64)>,
}

impl SceneReading {
    fn read(path: &std::path::Path) -> Option<(u64, u64)> {
        let text = std::fs::read_to_string(path).ok()?;
        let mut words = text.split_whitespace();
        Some((words.next()?.parse().ok()?, words.next()?.parse().ok()?))
    }

    /// `(monotonic_us, wall_ms)` now, or the last good reading.
    fn now(&self) -> (u64, u64) {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(read) = Self::read(&self.path) {
            *last = read;
        }
        *last
    }
}

impl SceneClock {
    /// The clock in `path`, under the boot id `boot`; refused unless the file
    /// holds a clock now.
    pub fn new(path: &std::path::Path, boot: &str) -> io::Result<Self> {
        let first = SceneReading::read(path).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "{} is not a clock: two numbers, MONOTONIC_US WALL_MS",
                    path.display()
                ),
            )
        })?;
        Ok(Self {
            reading: Arc::new(SceneReading {
                path: path.to_owned(),
                last: std::sync::Mutex::new(first),
            }),
            boot: boot.to_owned(),
        })
    }

    /// The scene's monotonic time now.
    pub fn now_us(&self) -> u64 {
        self.reading.now().0
    }

    /// `bus` on this clock and boot id: what the body publishes on a scene
    /// (`act/progress`), and the clock its topic readers also judge by.
    pub fn bus(&self, bus: Bus) -> Bus {
        let (wall, monotonic) = (Arc::clone(&self.reading), Arc::clone(&self.reading));
        bus.clocks(move || wall.now().1, move || monotonic.now().0)
            .boot_id(Some(&self.boot))
    }
}

/// Where the body's outcomes go: `act/progress`, stamped on the host's
/// clock, or on a scene's ([`SceneClock`]).
pub struct Outcomes {
    ends: pai_ipc::act_ends::ActEnds,
    /// `body/now`, and what it last said and when: on the host's clock, or the scene's.
    now: pai_bus::Publisher,
    said: Option<(BodyNow, u64)>,
    scene: Option<Arc<SceneReading>>,
}

/// A move as an act is named by it.
fn named(name: &str) -> String {
    let what = format!("{}.{name}", RobotOutcome::MOVE);
    if pai_msgs::is_name(&what) {
        what
    } else {
        "move.custom".into()
    }
}

impl Outcomes {
    /// On `bus`'s own clock.
    pub fn on(bus: &Bus) -> io::Result<Self> {
        Ok(Self {
            ends: pai_ipc::act_ends::ActEnds::on(bus, "body")?,
            now: bus.publisher_declared(BodyNow::TOPIC, &BodyNow::declaration(), "body")?,
            said: None,
            scene: None,
        })
    }

    /// On `scene`'s clock: its time, stamped as its boot's, on `bus`'s root.
    pub fn on_scene(bus: Bus, scene: &SceneClock) -> io::Result<Self> {
        let bus = scene.bus(bus);
        let mut outcomes = Self::on(&bus)?;
        outcomes.ends.stamp_monotonic_clock();
        outcomes.now.stamp_monotonic_clock();
        outcomes.scene = Some(Arc::clone(&scene.reading));
        Ok(outcomes)
    }

    /// `value`, of an end at `at` on the host's clock, said then, or at the
    /// scene's now.
    fn publish(&mut self, value: &mut RobotOutcome, at: u64) -> io::Result<()> {
        value.at_us = self.scene.as_ref().map_or(at, |scene| scene.now().0);
        self.ends.tell(value.at_us, value)
    }

    /// `ask` is the body's from here on, until its end is told: before it plays and before the yes.
    /// Whether its asker still waits for one.
    fn takes(
        &self,
        ask: &BodyMoveRequest,
        name: &str,
        now: u64,
        deadline: std::time::Instant,
    ) -> bool {
        let held = pai_msgs::ActHeldAsk {
            id: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Body,
            what: named(name),
            at_us: self.scene.as_ref().map_or(now, |scene| scene.now().0),
        };
        self.ends.holds().takes(held, deadline)
    }

    /// The move of `active`, which began to play at `since`: told once for each ask.
    fn started(&mut self, active: &Active, since: u64) {
        let ask = (active.ask.id.as_str(), active.ask.cause.as_deref());
        let at = self.scene.as_ref().map_or(since, |scene| scene.now().0);
        let took_ms = since.saturating_sub(active.start) / 1000;
        let what = named(active.name);
        let act = ActProgress::started(ask, pai_msgs::ActSort::Move, what, at, took_ms);
        if act.check().is_err() || self.ends.goes_on(&act).is_err() {
            eprintln!("pai-body: a move's start can't be said");
        }
    }

    /// `body/now` at `now` on the host's clock: said on a change, and again each [`BodyNow::EVERY`].
    /// A change keeps the time it was seen at. On a scene, played faster than the host's clock, both
    /// are the scene's: who reads it counts there how long it is good for.
    fn say_now(&mut self, ask: Option<&str>, key: u64, since: u64, plays: &Playing, now: u64) {
        let reflex = (key == Playing::CALLED).then_some(BodyNow::CALLED);
        let other = key == Playing::OTHER;
        let at = self.scene.as_ref().map_or(now, |scene| scene.now().0);
        let sits = plays.sits();
        let stand_motion = plays.stand_motion();
        let arm_seat = plays.arm_seat(self.said.as_ref().and_then(|(said, _)| said.arm_seat), at);
        let sat = self.said.as_ref().and_then(|(said, _)| said.sits_since_us);
        let sits_since_us = match &self.scene {
            Some(_) => sits.map(|_| sat.unwrap_or(at)),
            None => sits,
        };
        let value = match &self.said {
            Some((said, told))
                if said.ask.as_deref() == ask
                    && said.reflex.as_deref() == reflex
                    && said.other == other =>
            {
                if sits_since_us == sat
                    && arm_seat == said.arm_seat
                    && stand_motion == said.stand_motion
                    && at.saturating_sub(*told) < BodyNow::EVERY.as_micros() as u64
                {
                    return;
                }
                BodyNow {
                    sits_since_us,
                    stand_motion,
                    arm_seat,
                    ..said.clone()
                }
            }
            _ => BodyNow {
                ask: ask.map(str::to_owned),
                reflex: reflex.map(str::to_owned),
                other,
                since_us: self.scene.as_ref().map_or(since, |_| at),
                sits_since_us,
                stand_motion,
                arm_seat,
            },
        };
        if self.now.publish_json(at, &value).is_err() {
            eprintln!("pai-body: body/now can't be said");
        }
        self.said = Some((value, at));
    }
}

impl Door {
    /// `sent` keeps the moves sent whole here, with this lamp's reach: its
    /// own, beside the mood socket's.
    pub fn open(sent: Sent, simulated: bool, scene: Option<&SceneClock>) -> io::Result<Self> {
        let bus = Bus::from_environment()?;
        let outcomes = match scene {
            Some(scene) => Outcomes::on_scene(Bus::from_environment()?, scene)?,
            None => Outcomes::on(&bus)?,
        };
        let callers = [Writer::same_user()];
        let server = Server::bind(
            &bus,
            SERVICE,
            TYPE,
            "body",
            if simulated { &callers } else { CALLERS },
        )?;
        Self::start_with(server, sent, simulated, outcomes)
    }

    /// As the lamp starts, before its motor loop has begun.
    #[cfg(test)]
    pub(crate) fn starting(bus: &Bus, server: Server) -> io::Result<Self> {
        Self::start_with(server, Sent::within(250), false, Outcomes::on(bus)?)
    }

    /// With the product's reach of the base (`--reach 150,15,1,250`).
    #[cfg(test)]
    pub(crate) fn start(bus: &Bus, server: Server, simulated: bool) -> io::Result<Self> {
        let sent = Sent::within(250);
        let door = Self::start_with(server, sent, simulated, Outcomes::on(bus)?)?;
        door.playing.begun.store(true, Ordering::Release);
        Ok(door)
    }

    pub(crate) fn start_with(
        mut server: Server,
        mut sent: Sent,
        simulated: bool,
        outcomes: Outcomes,
    ) -> io::Result<Self> {
        // The whole-arm looks' grid, made off the motor loop (`aim_run::warm`).
        crate::aim_run::warm();
        let (send, asks) = mpsc::sync_channel(LIMIT);
        let (results, ends) = mpsc::sync_channel::<End>(LIMIT);
        let (legacy, events) = mpsc::sync_channel::<End>(256);
        let (stop, done) = mpsc::channel();
        let slots = Arc::new(std::array::from_fn(|_| Slot::default()));
        let deadlines = slots.clone();
        let playing = Arc::new(Playing::new());
        let plays = playing.clone();
        let worker = thread::Builder::new()
            .name("body-move".into())
            .spawn(move || {
                let boot = monotonic_us();
                let outcomes = std::cell::RefCell::new(outcomes);
                let mut serial = 0u64;
                let mut accepted = HashMap::<u64, Active>::new();
                let mut recent = VecDeque::new();
                let mut publish =
                    |end: End, ask: Option<(BodyMoveRequest, u64)>, by_ask: Option<String>| {
                        serial += 1;
                        let from = ask.is_none().then_some(if end.motion.own {
                            pai_msgs::OutcomeFrom::Reflex
                        } else {
                            pai_msgs::OutcomeFrom::Other
                        });
                        let (id, cause, since) = ask.map_or_else(
                            || (format!("body-{boot}-{serial}"), None, end.motion.since),
                            |(a, start)| (a.id, a.cause, start),
                        );
                        let mut value = RobotOutcome {
                            ask: id,
                            cause,
                            who: Actor::Body,
                            what: named(end.motion.name),
                            outcome: end.outcome,
                            effect: None,
                            changes: Vec::new(),
                            why: end.why.map(str::to_owned),
                            by: end.by.map(|s| s.as_str().to_owned()),
                            by_ask,
                            from,
                            at_us: end.at,
                            took_ms: end.at.saturating_sub(since) / 1000,
                            undone: Vec::new(),
                            heard: None,
                        };
                        debug_assert!(value.check().is_ok());
                        if outcomes.borrow_mut().publish(&mut value, end.at).is_err() {
                            eprintln!("pai-body: outcome publish failed");
                        }
                    };
                // An ask refused here never reaches the motor loop, and its own reply is read by
                // whoever sent it alone: its end is told as any other's, once.
                let refused = |ask: &BodyMoveRequest, why: &str, now: u64| {
                    let mut value = RobotOutcome {
                        ask: ask.id.clone(),
                        cause: ask.cause.clone(),
                        who: Actor::Body,
                        what: named(&ask.r#move),
                        outcome: Went::Dropped,
                        effect: None,
                        changes: Vec::new(),
                        why: Some(why.to_owned()),
                        by: None,
                        by_ask: None,
                        from: None,
                        at_us: now,
                        took_ms: 0,
                        undone: Vec::new(),
                        heard: None,
                    };
                    if value.check().is_ok()
                        && outcomes.borrow_mut().publish(&mut value, now).is_err()
                    {
                        eprintln!("pai-body: outcome publish failed");
                    }
                };
                let mut ticket = 0;
                // The ask last said done while its move plays on, by its ticket.
                let mut plays_on: Option<(u64, String)> = None;
                // The ask last told to have started, by its ticket.
                let mut began = 0;
                loop {
                    let stopping = done.try_recv().is_ok();
                    // Before the ends: the motor loop sends a move's end and only then lets go of it
                    // here, so an end that isn't in yet is of a move still said to play.
                    let (key, since) = plays.read();
                    // Taken before the socket moves' ends and told after them: one that lost to an
                    // ask ending in this same pass still finds that ask open, for `by_ask`.
                    let ended: Vec<End> = ends.try_iter().collect();
                    for end in events.try_iter().take(256) {
                        publish(end, None, ask_of(&accepted, end.by));
                    }
                    for mut end in ended {
                        let ticket = end.motion.ticket.unwrap();
                        if let Some(active) = accepted.remove(&ticket) {
                            if end.plays_on {
                                plays_on = Some((ticket, active.ask.id.clone()));
                            }
                            end.why = active.why(end.why);
                            let by_ask = ask_of(&accepted, end.by);
                            publish(end, Some((active.ask, active.start)), by_ask);
                        }
                    }
                    // Allow the servo loop a full missed-wire window to
                    // report a more specific result before reclaiming a leak.
                    let now = monotonic_us();
                    accepted.retain(|&key, active| {
                        if now < active.ask.claim.until_us.saturating_add(500_000) {
                            return true;
                        }
                        let cell = &deadlines[slot(key)];
                        if !cell.finish(key) {
                            return true;
                        }
                        let playing = cell.playing.load(Ordering::Acquire) == key;
                        publish(
                            End {
                                motion: Motion {
                                    name: active.name,
                                    ticket: Some(key),
                                    since: active.start,
                                    own: false,
                                },
                                outcome: if playing { Went::Cut } else { Went::Dropped },
                                why: active.why(Some(EXPIRED)),
                                by: None,
                                at: now,
                                plays_on: false,
                            },
                            Some((active.ask.clone(), active.start)),
                            None,
                        );
                        false
                    });
                    if stopping {
                        break;
                    }
                    // After the ends, so a move's outcome is out before the body is said to
                    // play nothing or the next.
                    // One said done as it was there is still what plays, until it doesn't.
                    if key != began
                        && let Some(active) = accepted.get(&key)
                    {
                        began = key;
                        outcomes.borrow_mut().started(active, since);
                    }
                    let on = plays_on.as_ref().filter(|(ticket, _)| *ticket == key);
                    let ask = accepted
                        .get(&key)
                        .map(|active| active.ask.id.as_str())
                        .or(on.map(|(_, id)| id.as_str()));
                    let now = monotonic_us();
                    // Its end came in before the motor loop's next look: it's over as of now.
                    let over = key != 0 && ask.is_none() && key < Playing::OTHER;
                    let since = if over { now } else { since };
                    outcomes.borrow_mut().say_now(ask, key, since, &plays, now);
                    let request = match server.recv(Duration::from_millis(4)) {
                        Ok(Some(r)) => r,
                        Ok(None) => continue,
                        Err(_) => {
                            thread::park_timeout(Duration::from_millis(4));
                            continue;
                        }
                    };
                    let now = monotonic_us();
                    ticket += 1;
                    let unit = if simulated {
                        std::env::current_exe().ok().and_then(|body| {
                            peer(
                                &std::path::PathBuf::from(format!(
                                    "/proc/{}/exe",
                                    request.caller.pid
                                )),
                                &body,
                            )
                        })
                    } else {
                        request.caller.unit.as_deref()
                    };
                    if request.body.get("move").is_none()
                        && let Ok(end) = serde_json::from_value::<BodyMoveEnd>(request.body.clone())
                    {
                        let open = accepted.iter_mut().find(|(_, active)| {
                            active.ask.id == end.end && active.unit.as_deref() == unit
                        });
                        let why = if end.check().is_err() || request.call_id != end.id {
                            Some(REFUSED)
                        } else if let Some((&key, active)) = open.filter(|&(&key, _)| {
                            deadlines[slot(key)].owner.load(Ordering::Acquire) == key
                        }) {
                            active.end(now, &deadlines[slot(key)].until);
                            None
                        } else {
                            Some(BodyMoveEnd::OVER)
                        };
                        let _ = server.reply(
                            request,
                            Ok(json!(BodyMoveReply {
                                accepted: why.is_none(),
                                why: why.map(Into::into)
                            })),
                        );
                        continue;
                    }
                    let (mut fresh, mut renewal) = (None, None);
                    let taken = serde_json::from_value::<BodyMoveRequest>(request.body.clone())
                        .map_err(|_| REFUSED)
                        .and_then(|ask| {
                            if request.call_id != ask.id
                                || recent.contains(&ask.id)
                                || accepted.values().any(|a| a.ask.id == ask.id)
                            {
                                return Err(REFUSED);
                            }
                            if !plays.begun.load(Ordering::Acquire) {
                                return Err(NOT_READY);
                            }
                            // Known from here on: the same id again is no new ask. A renewal is part
                            // of its first ask, and has no end of its own.
                            if ask.renews.is_none() {
                                fresh = Some(ask.clone());
                            } else {
                                renewal = Some(ask.id.clone());
                            }
                            if std::time::Instant::now() >= request.deadline {
                                return Err(REFUSED);
                            }
                            // Before a drawn move is kept, so that an ask refused
                            // for these keeps nothing.
                            let open = match &ask.renews {
                                Some(first) => accepted.values().any(|a| {
                                    a.ask.id == *first
                                        && a.ask.r#move == ask.r#move
                                        && a.ask.drawn == ask.drawn
                                }),
                                None => accepted.len() < LIMIT,
                            };
                            if !open {
                                return Err(REFUSED);
                            }
                            let mut motion = admitted(&ask, &mut sent, ticket, now, unit)?;
                            if let Some(first) = &ask.renews {
                                let Some((&key, act)) =
                                    accepted.iter_mut().find(|(_, a)| a.ask.id == *first)
                                else {
                                    return Err(REFUSED);
                                };
                                let cell = &deadlines[slot(key)];
                                if cell.owner.load(Ordering::Acquire) != key
                                    || !act.renew(&ask, unit, &cell.until)
                                    || cell.owner.load(Ordering::Acquire) != key
                                {
                                    return Err(REFUSED);
                                }
                            } else {
                                let Some(index) =
                                    (0..LIMIT).find(|&i| !accepted.keys().any(|&k| slot(k) == i))
                                else {
                                    return Err(REFUSED);
                                };
                                let key = ticket * LIMIT as u64 + index as u64;
                                let instead = match &ask.instead {
                                    None => Instead::Unsaid,
                                    Some(None) => Instead::Nothing,
                                    Some(Some(id)) => accepted
                                        .iter()
                                        .find(|(_, active)| active.ask.id == *id)
                                        .map_or(Instead::Nothing, |(&key, _)| Instead::Ticket(key)),
                                };
                                let tag = motion.2.claim.as_mut().unwrap();
                                (tag.ticket, tag.instead) = (key, instead);
                                deadlines[index]
                                    .until
                                    .store(ask.claim.until_us, Ordering::Release);
                                deadlines[index].owner.store(key, Ordering::Release);
                                let in_time = outcomes.borrow().takes(
                                    &ask,
                                    motion.0.name,
                                    now,
                                    request.deadline,
                                );
                                if !in_time || send.try_send(motion).is_err() {
                                    deadlines[index].finish(key);
                                    return Err(REFUSED);
                                }
                                accepted.insert(
                                    key,
                                    Active {
                                        ask,
                                        start: now,
                                        name: motion.0.name,
                                        unit: unit.map(str::to_owned),
                                        withdrawn: false,
                                    },
                                );
                            }
                            Ok(())
                        });
                    if let Some(id) = fresh
                        .as_ref()
                        .map(|ask| &ask.id)
                        .or(renewal.as_ref().filter(|_| taken.is_ok()))
                    {
                        recent.push_back(id.clone());
                        if recent.len() > 128 {
                            recent.pop_front();
                        }
                    }
                    let _ = server.reply(
                        request,
                        Ok(json!(BodyMoveReply {
                            accepted: taken.is_ok(),
                            why: taken.err().map(Into::into)
                        })),
                    );
                    if let (Some(ask), Err(why)) = (&fresh, taken) {
                        refused(ask, why, now);
                    }
                }
                for (
                    _,
                    Active {
                        ask, start, name, ..
                    },
                ) in accepted
                {
                    publish(
                        End {
                            motion: Motion {
                                name,
                                ticket: None,
                                since: start,
                                own: false,
                            },
                            outcome: Went::Dropped,
                            why: Some("stopped"),
                            by: None,
                            at: monotonic_us(),
                            plays_on: false,
                        },
                        Some((ask, start)),
                        None,
                    );
                }
            })?;
        Ok(Self {
            slots,
            playing,
            asks,
            results,
            legacy,
            ledger: Ledger::default(),
            worker: Some(worker),
            stop,
        })
    }

    pub fn deadlines(&self) -> Deadlines {
        Deadlines::read(&self.slots)
    }
    /// The next move, for the motor loop, which asks in each of its steps: from the first on the door is open.
    pub fn take(&self) -> Option<Move> {
        self.playing.begun.store(true, Ordering::Release);
        for motion in self.asks.try_iter().take(LIMIT) {
            let key = motion.2.claim?.ticket;
            if self.slots[slot(key)].owner.load(Ordering::Acquire) == key {
                return Some(motion);
            }
        }
        None
    }
    pub fn step(&mut self, glimpse: &Glimpse, news: &[ToldNews]) {
        if let Some(tag) = tag(glimpse.gesture_source) {
            self.slots[slot(tag.ticket)]
                .playing
                .store(tag.ticket, Ordering::Release);
        }
        self.ledger.step(glimpse, news, monotonic_us(), |end| {
            let tx = if let Some(key) = end.motion.ticket {
                if !self.slots[slot(key)].finish(key) {
                    return;
                }
                &self.results
            } else {
                &self.legacy
            };
            let _ = tx.try_send(end);
        });
        // After its end is sent, so a move's outcome is said before `body/now` leaves it.
        self.playing.see(glimpse);
    }
}
impl Drop for Door {
    fn drop(&mut self) {
        if let Some(motion) = self.ledger.playing.take() {
            let end = End {
                motion,
                outcome: Went::Failed,
                why: Some("stopped"),
                by: None,
                at: monotonic_us(),
                plays_on: false,
            };
            let _ = if motion.ticket.is_some() {
                &self.results
            } else {
                &self.legacy
            }
            .try_send(end);
        }
        let _ = self.stop.send(());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

#[cfg(test)]
mod simulated_tests {
    use super::*;
    /// On a scene the body's outcome is the scene's: its time, and stamped as
    /// its boot's, so the scene's checks see one clock (`one-clock`). An end
    /// the body timed on the host's clock is said at the scene's now.
    #[test]
    fn on_a_scene_an_outcome_is_said_at_the_scene_s_time_and_stamped_as_its() {
        let root = std::env::temp_dir().join(format!("bs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("b")).unwrap();
        let file = root.join("scene-clock");
        std::fs::write(&file, "5000000 1000").unwrap();
        let scene = SceneClock::new(&file, "pai-sim-scene").unwrap();
        let mut outcomes = Outcomes::on_scene(Bus::new(root.join("b")).unwrap(), &scene).unwrap();
        let reader = scene.bus(Bus::new(root.join("b")).unwrap());
        let mut told = pai_ipc::act_ends::ends(&reader, "t").unwrap();
        let mut value = RobotOutcome {
            ask: "body-1-1".into(),
            cause: None,
            who: Actor::Body,
            what: "move.lean_in".into(),
            outcome: pai_msgs::Went::Did,
            effect: None,
            changes: Vec::new(),
            why: None,
            by: None,
            by_ask: None,
            from: None,
            at_us: 0,
            took_ms: 600,
            undone: Vec::new(),
            heard: None,
        };
        outcomes.publish(&mut value, 123).unwrap();
        let message = told.recv(Duration::from_secs(3)).unwrap().unwrap();
        assert_eq!(
            (message.header.clock.as_deref(), message.header.at_us),
            (Some("pai-sim-scene"), 5_000_000)
        );
        assert_eq!(message.parse::<RobotOutcome>().unwrap().at_us, 5_000_000);
        // Not a clock: refused at start.
        std::fs::write(&file, "soon").unwrap();
        assert!(SceneClock::new(&file, "pai-sim-scene").is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A scene plays faster than the host's clock, and who reads `body/now` counts on the scene's how
    /// long it is good for: so it is said again each second of the scene.
    #[test]
    fn on_a_scene_what_plays_is_said_each_second_of_the_scene() {
        let root = std::env::temp_dir().join(format!("bn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("b")).unwrap();
        let file = root.join("scene-clock");
        let at = |us: u64| std::fs::write(&file, format!("{us} 1000")).unwrap();
        at(5_000_000);
        let scene = SceneClock::new(&file, "pai-sim-scene").unwrap();
        let bus = || Bus::new(root.join("b")).unwrap();
        let mut outcomes = Outcomes::on_scene(bus(), &scene).unwrap();
        let mut heard = scene
            .bus(bus())
            .subscribe_typed(BodyNow::TOPIC, "t", BodyNow::TYPE)
            .unwrap();
        // The host's clock goes on a tenth of a second between two looks.
        let plays = Playing::new();
        let mut said = |now: u64| {
            outcomes.say_now(Some("a"), 1, 1, &plays, now);
            let message = heard.recv(Duration::from_millis(100)).unwrap();
            message.map(|message| message.header.at_us)
        };
        assert_eq!(said(100_000), Some(5_000_000));
        assert_eq!(said(200_000), None, "the scene stands still");
        at(6_000_000);
        assert_eq!(said(300_000), Some(6_000_000));
        // A rise reported before the next heartbeat leaves the act's age alone.
        at(6_100_000);
        plays.see(&Glimpse {
            stand_motion: Some(StandMotion::Rising),
            ..Glimpse::default()
        });
        outcomes.say_now(Some("a"), 1, 1, &plays, 400_000);
        let message = heard.recv(Duration::from_secs(3)).unwrap().unwrap();
        let now = message.parse::<BodyNow>().unwrap();
        assert_eq!(now.ask.as_deref(), Some("a"));
        assert_eq!(now.since_us, 5_000_000);
        assert_eq!(now.stand_motion, Some(StandMotion::Rising));

        // A seat goes out at once, keeps its start across a heartbeat and
        // a different movement, and disappears as soon as the guard lifts.
        for (time, key, seated) in [
            (6_200_000, 1, true),
            (7_200_000, 1, true),
            (7_300_000, 0, true),
            (7_400_000, 0, false),
        ] {
            at(time);
            plays.see(&Glimpse {
                seated: seated.then_some(("base_pitch", "hot")),
                seat_rests: seated,
                ..Glimpse::default()
            });
            outcomes.say_now((key == 1).then_some("a"), key, 1, &plays, time);
            let message = heard.recv(Duration::from_secs(3)).unwrap().unwrap();
            let body = message.parse::<BodyNow>().unwrap();
            assert_eq!(
                body.arm_seat,
                seated.then_some(ArmSeat {
                    since_us: 6_200_000,
                    head_hold_us: crate::unseat_in::HOLD_US,
                    joint: ArmJoint::Shoulder,
                    reason: SeatReason::HotUntilCool
                })
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_stand_can_change_while_the_same_thing_plays() {
        let plays = Playing::new();
        assert_eq!(plays.stand_motion(), None);
        for stand_motion in [
            Some(StandMotion::Rising),
            Some(StandMotion::Still),
            Some(StandMotion::Folding),
            None,
        ] {
            plays.see(&Glimpse {
                stand_motion,
                ..Glimpse::default()
            });
            assert_eq!(plays.stand_motion(), stand_motion);
        }
    }

    /// A scene's clock goes with pai-sim's PTY, on Linux (`/dev/pts/N`) and on
    /// a Mac (`/dev/ttysNNN`), in a container or not; never with a serial line.
    #[test]
    fn a_scene_port_is_pai_sim_s_pty_on_linux_and_on_a_mac() {
        assert!(is_pty(std::path::Path::new("/dev/pts/3")));
        assert!(is_pty(std::path::Path::new("/dev/ttys003")));
        for real in [
            "/dev/ttyS0",
            "/dev/ttyUSB0",
            "/dev/ttyACM0",
            "/dev/pts/ptmx",
            "/dev/ttys",
            "/dev/tty.usbserial-10",
            "/dev/cu.usbmodem1101",
            "/tmp/pts/3",
        ] {
            assert!(!is_pty(std::path::Path::new(real)), "{real}");
        }
    }

    #[test]
    fn pai_sim_s_own_pty_takes_a_scene_s_clock_and_a_product_unit_does_not() {
        use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap();
        let device = std::path::PathBuf::from(name.to_str().unwrap());
        // the link pai-sim gives the body, as a lamp's by-id link would be
        let root = std::env::temp_dir().join(format!("body-pty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir(&root).unwrap();
        let link = root.join("servo");
        std::os::unix::fs::symlink(&device, &link).unwrap();
        assert!(scene_port("pai-sim", &device), "{}", device.display());
        assert!(scene_port("pai-sim", &link));
        assert!(!scene_port("pai-body", &device));
        assert!(!scene_port("pai-sim", &root));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_an_installed_peer_can_speak_for_a_simulated_unit() {
        let root = std::env::temp_dir().join(format!("body-peer-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let body = root.join("pai-body");
        let mind = root.join("pai-mind");
        let skills = root.join("pai-skills");
        let act = root.join("pai-act");
        for file in [&body, &mind, &skills, &act] {
            std::fs::write(file, b"fixture").unwrap();
        }
        assert_eq!(peer(&mind, &body), Some("pai-mind.service"));
        assert_eq!(peer(&skills, &body), None, "a skill asks pai-act");
        assert_eq!(peer(&act, &body), Some("pai-act.service"));
        assert_eq!(peer(&body, &body), None);
        assert!(!simulated_port("pai-sim", &body));
        std::fs::remove_dir_all(root).unwrap();
    }
}

#[cfg(test)]
mod person_tests {
    use super::*;
    use crate::moves::MoveTag;

    fn claimed(name: &str, ticket: u64) -> Option<Source> {
        let mut source = Source::new(name)?;
        source.claim = Some(MoveTag {
            ticket,
            until_us: 1,
            asked_at_us: None,
            instead: crate::moves::Instead::Unsaid,
            from: None,
        });
        Some(source)
    }

    /// The PM's 14:59: a move the person asked for while another they asked for still plays is
    /// the one that plays; anyone else's at the person's rank, and every lower rank, still waits.
    #[test]
    fn the_persons_newer_ask_takes_over_their_own_and_nothing_else() {
        let person = Priority::Person;
        let mind = |ticket| (person, claimed("mind", ticket));
        assert_eq!(wins(mind(2), mind(1), true), Some(true));
        // Another asker at the person's rank: as before, the one playing keeps it.
        assert_eq!(
            wins(mind(2), (person, claimed("other", 1)), true),
            Some(false)
        );
        // The brain's own, at the conversation's rank, still gives way to the person's.
        assert_eq!(
            wins((Priority::Conversation, claimed("mind", 2)), mind(1), true),
            Some(false)
        );
        // And the conversation's own newer ask over its older one is as before.
        let talk = |ticket| (Priority::Conversation, claimed("mind", ticket));
        assert_eq!(wins(talk(2), talk(1), true), Some(false));
        // A legacy socket ask is untouched.
        assert_eq!(
            wins((person, Source::new("mind")), mind(1), true),
            Some(false)
        );
    }

    /// `pai-act` carries a person's ask: at the person's rank, with the
    /// line it answers. Without one it is refused, and a skill never claims a person's rank. The
    /// lamp's own, at the brain's rank, is taken as before.
    #[test]
    fn a_persons_ask_comes_by_the_action_layer_too() {
        let Some(boot) = pai_bus::kernel_boot_id() else {
            return;
        };
        let ask = |priority: Priority, cause: Option<&str>| BodyMoveRequest {
            id: "d1".into(),
            cause: cause.map(str::to_owned),
            claim: Claim {
                source: "pai-act".into(),
                priority,
                clock_id: boot.to_owned(),
                until_us: 2_000_000,
            },
            renews: None,
            r#move: "look_up".into(),
            drawn: None,
            asked_at_us: None,
            said_us: None,
            instead: None,
            level: None,
            from: None,
        };
        let taken = |unit: &str, ask: &BodyMoveRequest| {
            let mut sent = Sent::default();
            admitted(ask, &mut sent, 1, 1_000_000, Some(unit))
                .map(|(clip, priority, _)| (clip.name, priority))
        };
        let person = ask(Priority::Person, Some("line-7"));
        let unit = "pai-act.service";
        assert_eq!(taken(unit, &person), Ok(("look_up", Priority::Person)));
        assert_eq!(taken(unit, &ask(Priority::Person, None)), Err(REFUSED));
        assert_eq!(
            taken(unit, &ask(Priority::Skill, Some("s1"))),
            Ok(("look_up", Priority::Skill))
        );
        assert_eq!(taken("pai-mind.service", &person), Err(REFUSED));
        for own in [&person, &ask(Priority::Skill, Some("s1"))] {
            assert_eq!(taken("pai-skills.service", own), Err(REFUSED));
        }
    }

    /// A look refused as it would meet the lamp or the desk says so, not `held`.
    #[test]
    fn a_look_with_no_clear_way_is_told_as_collides() {
        assert_eq!(super::reason(crate::aim_run::NOT_CLEAR), "collides");
    }
}
