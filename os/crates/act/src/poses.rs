//! The pose the lamp holds for whoever asked it (`kind: body`, `what: "pose"`, contract 0.194). It
//! takes no turn: moves are made over it. The body holds it only while it is said again, so it is
//! said here each second, until it is taken back, a stop, its time, or another pose.
use pai_msgs::{ActRequest, Went};
use serde_json::{Value, json};

/// How often it is said. The body lets one go 1.5 s after it last heard it (`MOOD_STALE`).
const EVERY_US: u64 = 1_000_000;

struct Held {
    request: ActRequest,
    rank: u8,
    /// When a person asked for it, when that is known.
    asked_us: Option<u64>,
    began_us: u64,
    until_us: u64,
    say_us: u64,
}

/// A pose that is over: its ask, when it began, how it went and why.
#[derive(Debug, PartialEq)]
pub struct Over {
    pub request: ActRequest,
    pub began_us: u64,
    pub went: Went,
    pub why: &'static str,
}

/// The one pose held, and those that ended since last asked.
#[derive(Default)]
pub struct Poses {
    held: Option<Held>,
    over: Vec<Over>,
}

impl std::fmt::Debug for Poses {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let held = self.held.as_ref().map(|held| &held.request.id);
        out.debug_tuple("Poses").field(&held).finish()
    }
}

impl Poses {
    /// `request`'s pose held from now to `until_us`, in the place of the last. False when that one's
    /// asker goes before this one.
    pub fn hold(
        &mut self,
        request: &ActRequest,
        rank: u8,
        asked_us: Option<u64>,
        now_us: u64,
        until_us: u64,
    ) -> bool {
        if (self.held.as_ref()).is_some_and(|held| held.until_us > now_us && held.rank < rank) {
            return false;
        }
        self.end(|_| true, Went::Cut, "replaced");
        self.held = Some(Held {
            request: request.clone(),
            rank,
            asked_us,
            began_us: now_us,
            until_us,
            say_us: now_us,
        });
        true
    }

    /// The same ask again: held on, and toward where it says now. False when it isn't held.
    pub fn renew(&mut self, request: &ActRequest, until_us: u64) -> bool {
        let Some(held) = (self.held.as_mut()).filter(|held| held.request.id == request.id) else {
            return false;
        };
        held.request = request.clone();
        held.until_us = until_us;
        true
    }

    fn end(&mut self, ends: impl Fn(&Held) -> bool, went: Went, why: &'static str) {
        let over = self.held.take_if(|held| ends(held));
        self.over.extend(over.map(|held| Over {
            request: held.request,
            began_us: held.began_us,
            went,
            why,
        }));
    }

    /// Whether `id` is held.
    pub fn has(&self, id: &str) -> bool {
        (self.held.as_ref()).is_some_and(|held| held.request.id == id)
    }

    /// Its asker takes it back. False when it isn't held, or is another's.
    pub fn withdraw(&mut self, id: &str, from: pai_msgs::ActFrom) -> bool {
        let its = |held: &Held| held.request.id == id && held.request.from == from;
        let held = self.held.as_ref().is_some_and(its);
        self.end(its, Went::Cut, "withdrawn");
        held
    }

    /// A person's stop, asked at `said_us`: the id of the pose it ends, if any.
    pub fn stop(&mut self, said_us: u64) -> Option<String> {
        let ends = |held: &Held| held.asked_us.is_none_or(|us| us < said_us);
        let id = (self.held.as_ref().filter(|held| ends(held))).map(|held| held.request.id.clone());
        self.end(ends, Went::Cut, "stopped");
        id
    }

    /// What the body is to be told now, if anything.
    pub fn due(&mut self, now_us: u64) -> Option<Value> {
        self.end(|held| held.until_us <= now_us, Went::Did, "");
        let held = self.held.as_mut().filter(|held| held.say_us <= now_us)?;
        held.say_us = now_us.saturating_add(EVERY_US);
        let pose = held.request.pose()?;
        let mut say = json!({"mood": pose.name, "level": 0});
        if let Some(toward) = pose.toward {
            say["toward"] = json!(toward);
        }
        Some(say)
    }

    /// The body didn't hear it.
    pub fn unheard(&mut self) {
        self.end(|_| true, Went::Failed, "not_sent");
    }

    /// The poses that ended since last asked.
    pub fn over(&mut self) -> Vec<Over> {
        std::mem::take(&mut self.over)
    }
}
