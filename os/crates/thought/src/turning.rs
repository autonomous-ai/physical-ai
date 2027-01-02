//! Whether its head is still on the way to where it wished to look, so that the thought behind a look has seen what is there. The next one
//! began in the very moment the last had wished: behind a look it had seen the place in 20 of 147, behind an act in 49 of 366 (29 Dec, #13165).
//!
//! It asks "do I stand?" and not "am I there?": a head that is held, or has nowhere to turn, stands too. That the body says, by how fast the
//! camera's aim turns: two pictures in a row within a slow turn look alike, and by them the wait was over on the way in 20 to 51 of 100.
use crate::describe::{SAME_PLACE, same_place};
use crate::stream::{Frame, View};
use pai_bus::{Bus, Subscriber, Writer};
use pai_msgs::body_command::{GAZE_TOPIC, GAZE_TYPE};
use pai_msgs::head_settle::{Pose, SETTLE_AT_MOST_US};
use pai_msgs::{Moving, Place};

/// Who sends the head to what the stream attends to. The bridge writes the same topic, for a computer's aims.
pub const SENDERS: &[Writer] = &[Writer::new("pai-attention.service", "pai")];

/// Where the head is sent, from `pai-attention` alone. Each word of it is good for 250 ms and comes once after each look of the eyes, so whoever
/// asks for the newest finds none every second time (Bus on #13165).
#[cfg(target_os = "linux")]
pub fn sent(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(GAZE_TOPIC, name, GAZE_TYPE, SENDERS)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn sent(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    let _ = SENDERS;
    bus.subscribe_typed(GAZE_TOPIC, name, GAZE_TYPE)
}

/// The moves of its body that somebody in the room sees, one after the other, by the world's word of its arm (`signals.now.arm`). It doesn't matter who moved it,
/// nor whether an act was behind it. How it breathes is none.
#[derive(Default)]
pub struct ArmMoves {
    /// The world that said it, for one begun anew counts "since when" anew.
    world: String,
    last: Option<Moving>,
}

/// What the newest word says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moved {
    Begins,
    GoesOn,
    Stands,
}

impl ArmMoves {
    /// `arm` as the world `boot` had it at `made_us`: what is new of it, and when that was.
    pub fn told(&mut self, boot: &str, made_us: u64, arm: Option<Moving>) -> Vec<(u64, Moved)> {
        let same_world = self.world == boot;
        if !same_world {
            boot.clone_into(&mut self.world);
        }
        let was = std::mem::replace(&mut self.last, arm).filter(|_| same_world);
        let Some(arm) = arm else {
            return Vec::new();
        };
        let another = was.is_some_and(|was| was.since_us != arm.since_us);
        match (was.map(|was| was.moves), arm.moves) {
            // As far as anybody saw it was under way already.
            (None, true) => vec![(made_us, Moved::GoesOn)],
            (Some(was), true) if !was || another => {
                vec![(arm.since_us, Moved::Begins), (made_us, Moved::GoesOn)]
            }
            (_, true) => vec![(made_us, Moved::GoesOn)],
            // It ended as it came to stand.
            (Some(true), false) => vec![(arm.since_us, Moved::GoesOn)],
            // Standing with another "since when" is no move that was missed: the world has it move for a second at least (Reviewer 5 on #13392).
            (_, false) => vec![(made_us, Moved::Stands)],
        }
    }
}

/// How a thought of the clock's that waited for the head came to begin after all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// A picture showed where it looks.
    Picture,
    /// No picture ever showed that the arm left its old place, and it was given up: with whatever picture there was.
    GivenUp,
    /// The head was sent to no thing: a face or a call has it.
    Elsewhere,
    /// No body was heard, so nobody could say when it stands.
    NoBody,
    /// Something happened, somebody needed it, or no picture was to be had.
    Else,
}

/// What a thought waited for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Behind {
    /// An act of its own, or the answer to where a thing is that then wasn't found.
    Act,
    /// A thing it named, once it was found.
    Thing,
}

/// The waits since they were last told, for the journal: that there are any at all no share of right thoughts would show (Quiet, Bus and Reviewer 5 on
/// #13165). Counts and times alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Waits {
    /// By [`Behind`], and each by its [`End`].
    pub(crate) ended: [[u32; 5]; 2],
    /// The longest of each, in ms.
    pub(crate) longest_ms: [u64; 2],
    /// One that hasn't ended, and for how long it lasts, in ms.
    pub(crate) lasts: Option<(Behind, u64)>,
}

impl Behind {
    fn told(self) -> &'static str {
        match self {
            Self::Act => "an act of its own",
            Self::Thing => "a thing it named",
        }
    }
}

impl Waits {
    pub(crate) fn ends(&mut self, behind: Behind, end: End, waited_us: u64) {
        let of = behind as usize;
        self.ended[of][end as usize] += 1;
        self.longest_ms[of] = self.longest_ms[of].max(waited_us / 1_000);
    }

    /// One line, or none where nothing waited or waits.
    pub fn told(&self) -> Option<String> {
        let mut told = Vec::new();
        for behind in [Behind::Act, Behind::Thing] {
            let ended = self.ended[behind as usize];
            let [picture, given_up, elsewhere, no_body, other] = ended;
            let all: u32 = ended.iter().sum();
            if all > 0 {
                let (what, longest_ms) = (behind.told(), self.longest_ms[behind as usize]);
                told.push(format!(
                    "behind {what} {all} (a picture ended {picture}, given up as the arm never left {given_up}, the head sent elsewhere {elsewhere}, \
                     no body heard {no_body}, else {other}; the longest {longest_ms} ms)"
                ));
            }
        }
        if let Some((behind, ms)) = self.lasts {
            told.push(format!(
                "one waits still, behind {}, for {ms} ms",
                behind.told()
            ));
        }
        (!told.is_empty()).then(|| told.join("; "))
    }
}

/// The way to a thing it has just named and found.
struct Way {
    /// When it was found, and then when the head was sent.
    since_us: u64,
    /// How the lamp stood then, if it has to turn for the thing: the arm begins a little after it is sent, and a picture may still show the
    /// old place. None where the thing lies in the middle already, and once a picture shows that it has left.
    leaves: Option<Pose>,
    sent: bool,
    /// Since when the head is free to go there: an act of its own has it first.
    free_us: u64,
    /// How often in a row it was told since that the head is sent to no thing. The first may have been said before `pai-attention` knew.
    to_none: u8,
}

#[derive(Default)]
pub(crate) struct Turning {
    /// Its own acts that have the head or wait for it, and when it asked for each.
    acts: Vec<(String, u64)>,
    /// When the newest of them ended.
    ended_us: Option<u64>,
    way: Option<Way>,
    /// How the act and the way of this wait ended, each by itself.
    act_end: Option<End>,
    way_end: Option<End>,
    /// The look at a thing the head was last sent on. It counts pictures: a newer one of the same thing has another number.
    look: Option<u32>,
    /// Whether anybody ever said where the head is sent.
    hears: bool,
    /// The newest picture: when it was taken, and how the lamp stood.
    seen: Option<(u64, Option<Pose>)>,
}

impl Turning {
    /// Whether anybody sends the head. Else there is nothing to wait for behind a thing it names.
    pub fn is_sent_by_somebody(&self) -> bool {
        self.hears
    }

    /// It asks for an act of its own that takes the head.
    pub fn asks(&mut self, ask: &str, at_us: u64) {
        if !self.acts.iter().any(|(id, _)| id == ask) {
            self.acts.push((ask.to_owned(), at_us));
        }
    }

    /// An act came to its end, whichever that was.
    pub fn ends(&mut self, ask: &str, at_us: u64) {
        if let Some(n) = self.acts.iter().position(|(id, _)| id == ask) {
            self.acts.swap_remove(n);
            self.ended_us = self.ended_us.max(Some(at_us));
        }
    }

    /// It knows where the thing is that it had just named: `at` in its picture. The head is about to be sent there, or it isn't.
    pub fn found(&mut self, at: Place, now_us: u64) {
        let off = (at.x - 0.5).abs().max((at.y - 0.5).abs());
        let stands = self.seen.and_then(|(_, pose)| pose);
        self.way = Some(Way {
            since_us: now_us,
            free_us: now_us,
            leaves: stands.filter(|_| off > SAME_PLACE),
            sent: false,
            to_none: 0,
        });
    }

    /// It attends to something else now, or to nothing.
    pub fn lets_go(&mut self) {
        self.way = None;
    }

    /// What `pai-act` says now, where the head was sent since, and the pictures that came.
    pub fn sees(
        &mut self,
        view: &View,
        sent: &[(u64, Option<u32>)],
        frames: &[Frame],
        now_us: u64,
    ) {
        // Had, and no longer named: it is over, though nobody told its end. With no `pai-act` there is nothing to wait for.
        match &view.head {
            Some((said_us, held)) => {
                let had = self.acts.len();
                (self.acts).retain(|(id, asked_us)| said_us <= asked_us || held.contains(id));
                if self.acts.len() < had {
                    self.ended_us = Some(now_us);
                }
            }
            None => self.acts.clear(),
        }
        for (said_us, look) in sent {
            self.hears = true;
            let another = look.is_some() && *look != self.look;
            self.look = look.or(self.look);
            let Some(way) = &mut self.way else { continue };
            match look {
                Some(_) if another && !way.sent => {
                    (way.since_us, way.free_us, way.sent) = (now_us, now_us, true);
                }
                // Somebody's face or a call has the head now, or had it all along.
                None if way.sent || way.to_none > 0 && *said_us > way.since_us => {
                    (self.way, self.way_end) = (None, Some(End::Elsewhere));
                }
                // Said before the thing was found, it tells nothing (Bus on #13165).
                None if *said_us <= way.since_us => {}
                None => way.to_none += 1,
                Some(_) => way.to_none = 0,
            }
        }
        if view.stands.is_none() && self.way.is_some() {
            // With no body heard nobody can tell when it stands.
            (self.way, self.way_end) = (None, Some(End::NoBody));
        }
        if let Some(way) = self.way.as_mut().filter(|_| !self.acts.is_empty()) {
            way.free_us = now_us;
        }
        for frame in frames {
            // One that doesn't say how the lamp stood: as it did when that was last said. Else it would read as "it has left", or, just as a thing is
            // found, as "no turn is to come" (Bus and Light on #13165).
            let pose = frame.pose.or(self.seen.and_then(|(_, pose)| pose));
            self.seen = Some((frame.at_us, pose));
            if let Some(way) = &mut self.way {
                way.leaves = (way.leaves).filter(|stood| same_place(Some(*stood), pose));
            }
        }
        self.shows(view.stands.flatten(), now_us);
    }

    /// Ends what the newest picture shows.
    fn shows(&mut self, still_us: Option<u64>, now_us: u64) {
        let newest = self.seen;
        if let (Some(way), Some(still_us), Some((taken_us, _))) = (&self.way, still_us, newest) {
            // A head that is held never leaves: no longer than the body is given to settle.
            let left =
                way.leaves.is_none() || now_us.saturating_sub(way.free_us) >= SETTLE_AT_MOST_US;
            if left && taken_us > way.since_us && taken_us >= still_us {
                let end = match way.leaves {
                    None => End::Picture,
                    Some(_) => End::GivenUp,
                };
                (self.way, self.way_end) = (None, Some(end));
            }
        }
        if self.ended_us.is_some() && newest.is_some_and(|(at_us, _)| Some(at_us) >= self.ended_us)
        {
            (self.ended_us, self.act_end) = (None, Some(End::Picture));
        }
    }

    /// A thought begins to wait: what ended before says nothing of this one.
    pub fn is_waited_for(&mut self) {
        (self.act_end, self.way_end) = (None, None);
    }

    /// What a thought that waits is behind now.
    pub fn behind(&self) -> Behind {
        match self.way.is_some() || self.way_end.is_some() {
            true => Behind::Thing,
            false => Behind::Act,
        }
    }

    /// How the wait that is over ended. One that isn't was cut short by something else.
    pub fn ended(&self) -> End {
        let end = match self.behind() {
            Behind::Thing => self.way_end,
            Behind::Act => self.act_end,
        };
        end.filter(|_| !self.is_away()).unwrap_or(End::Else)
    }

    /// Whether no picture shows yet where it looks.
    pub fn is_away(&self) -> bool {
        !self.acts.is_empty() || self.ended_us.is_some() || self.way.is_some()
    }
}
