//! What is asked of the voice, one ask at a time: which sounds, which waits, and how each ends.
//!
//! It weighs nothing. `pai-act` gives the voice's turn, the gate says what is held, and a person's
//! stop comes from the gate too. Each ask that is taken ends exactly once, and its end names who
//! ended it. No clock of its own: whoever holds it says what time it is.
use crate::talk::{How, Refused, Talk};
use pai_msgs::{ActFor, GateHold, GateStop, Output, SpeakerPlayed, StopBy, TalkPiece, Went};

/// Who asks, and what for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    /// The ask's own name: its outcome is told under it.
    pub id: String,
    pub cause: Option<String>,
    /// Who asks, as its claim names it.
    pub source: Option<String>,
    /// Whose it is: a hold holds the lamp's own alone.
    pub whose: ActFor,
    pub asked_us: u64,
    /// Heard by then or not at all.
    pub by_us: u64,
    /// While another sounds it waits, for as long as `by_us` leaves it. Without, it is refused.
    pub waits: bool,
    /// Its asker says that it is a sound beside something else, an act's own: any words end it.
    pub gives_way: bool,
}

/// How an ask ended, in `robot/outcome`'s words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub ask: Ask,
    pub outcome: Went,
    pub why: Option<&'static str>,
    pub by: Option<String>,
    pub heard: u32,
}

/// What there is to tell.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Tell {
    /// The first of it was heard.
    Begun { ask: Box<Ask>, at_us: u64 },
    /// A marked phrase of it begins to sound.
    Phrase {
        ask: String,
        mark: String,
        at_us: u64,
    },
    /// It is over; so are its phrases, if it had any.
    Over(Box<Outcome>),
}

#[derive(Debug)]
struct Saying {
    ask: Ask,
    /// The name its later pieces come under.
    talk: String,
    words: Talk,
    begun: bool,
    /// Who ended it, once somebody has.
    ended_by: Option<(&'static str, Option<String>)>,
}

#[derive(Debug, Default)]
pub struct Desk {
    /// The first sounds, or begins to; the others wait.
    asks: Vec<Saying>,
    hold: Option<GateHold>,
    tell: Vec<Tell>,
}

/// The gate as an outcome names it.
const GATE: &str = "pai-gate";
/// A person, as an outcome names them.
const PERSON: &str = "person";

impl Desk {
    /// The first of an ask's words. Refused, nothing is told of it: its asker has the answer.
    pub fn ask(&mut self, ask: Ask, piece: TalkPiece) -> Result<(), &'static str> {
        if self.has(&ask) {
            return Ok(());
        }
        let (talk, mut words) = (piece.talk.clone(), Talk::new(&ask.id));
        // Silence as an answer makes no sound: there is nothing to hold, and nothing in its way.
        if !piece.has_nothing() {
            self.may(&ask)?;
        }
        words.take(piece).map_err(Refused::code)?;
        self.takes(ask, talk, words);
        Ok(())
    }

    /// An ask to play a recording.
    pub fn play(&mut self, ask: Ask) -> Result<(), &'static str> {
        if self.has(&ask) {
            return Ok(());
        }
        self.may(&ask)?;
        let (talk, words) = (ask.id.clone(), Talk::recording(&ask.id));
        self.takes(ask, talk, words);
        Ok(())
    }

    /// Asked twice, as its asker didn't hear the answer: it is one ask.
    fn has(&self, ask: &Ask) -> bool {
        self.asks.iter().any(|one| one.ask.id == ask.id)
    }

    fn may(&self, ask: &Ask) -> Result<(), &'static str> {
        if self.holds(ask.whose) {
            return Err("held");
        }
        let mut before = self.asks.iter();
        if before.any(|one| !one.ask.gives_way || ask.gives_way) && !ask.waits {
            return Err("busy");
        }
        Ok(())
    }

    fn takes(&mut self, ask: Ask, talk: String, words: Talk) {
        for saying in self.asks.iter_mut().filter(|one| one.ask.gives_way) {
            saying.end("outranked", ask.source.clone());
        }
        self.asks.push(Saying {
            ask,
            talk,
            words,
            begun: false,
            ended_by: None,
        });
    }

    /// More of a talk's words.
    pub fn more(&mut self, piece: TalkPiece) -> Result<(), &'static str> {
        let saying = self.asks.iter_mut().find(|one| one.talk == piece.talk);
        let saying = saying.ok_or(Refused::Over.code())?;
        saying.words.take(piece).map_err(Refused::code)
    }

    /// Its asker takes it back: whether there was anything to take back.
    pub fn cancel(&mut self, id: &str) -> bool {
        let saying = self.asks.iter_mut().find(|one| one.ask.id == id);
        saying.is_some_and(|saying| {
            let source = saying.ask.source.clone();
            saying.end("cancelled", source);
            true
        })
    }

    /// A person's stop: all that was asked before they said it ends.
    pub fn stop(&mut self, stop: &GateStop) {
        let why = match stop.by {
            StopBy::Said => "stopped",
            StopBy::Touch => "touched",
        };
        for saying in &mut self.asks {
            if saying.ask.asked_us <= stop.said() {
                saying.end(why, Some(PERSON.to_owned()));
            }
        }
    }

    /// Somebody talks over it.
    pub fn talked_over(&mut self) {
        if let Some(saying) = self.asks.first_mut().filter(|saying| saying.begun) {
            saying.end("user_interrupted", Some(PERSON.to_owned()));
        }
    }

    /// What the gate holds now; none if it holds nothing, or isn't there.
    pub fn hold(&mut self, hold: Option<GateHold>) {
        self.hold = hold;
        for at in 0..self.asks.len() {
            if self.holds(self.asks[at].ask.whose) {
                self.asks[at].end("held", Some(GATE.to_owned()));
            }
        }
    }

    fn holds(&self, whose: ActFor) -> bool {
        self.hold
            .as_ref()
            .is_some_and(|hold| hold.holds(whose, Output::Speak))
    }

    /// The talk that sounds, for the service and the speaker.
    pub fn sounding(&mut self) -> Option<&mut Talk> {
        self.asks.first_mut().map(|saying| &mut saying.words)
    }

    /// The ask that sounds.
    pub fn sounds(&self) -> Option<&str> {
        self.asks.first().map(|saying| saying.ask.id.as_str())
    }

    /// The words of the ask `id`, for the sound that comes for it.
    pub fn words(&mut self, id: &str) -> Option<&mut Talk> {
        let saying = self.asks.iter_mut().find(|one| one.ask.id == id)?;
        Some(&mut saying.words)
    }

    /// `speaker/played` came.
    pub fn played(&mut self, played: &SpeakerPlayed) {
        let Some(saying) = self.asks.first_mut() else {
            return;
        };
        let phrases = saying.words.played(played);
        let ask = &saying.ask.id;
        if !saying.begun && saying.words.way.heard() > 0 {
            saying.begun = true;
            self.tell.push(Tell::Begun {
                ask: Box::new(saying.ask.clone()),
                at_us: played.start_us,
            });
        }
        for (mark, at_us) in phrases {
            self.tell.push(Tell::Phrase {
                ask: ask.clone(),
                mark,
                at_us,
            });
        }
    }

    /// What there is to tell at `now_us`, in its order. An ask nobody has heard by its time is over.
    pub fn tell(&mut self, now_us: u64) -> Vec<Tell> {
        for saying in &mut self.asks {
            if !saying.begun && now_us > saying.ask.by_us {
                saying.end("expired", None);
            }
        }
        while let Some(at) = self.asks.iter().position(|one| one.words.ended().is_some()) {
            let over = self.asks.remove(at).over(now_us);
            self.tell.extend(over);
        }
        std::mem::take(&mut self.tell)
    }
}

impl Saying {
    /// Nothing more of it is said. The first to end it is who ended it.
    fn end(&mut self, why: &'static str, by: Option<String>) {
        if self.words.ended().is_none() && self.ended_by.is_none() {
            self.ended_by = Some((why, by));
            self.words.stop();
        }
    }

    fn over(mut self, now_us: u64) -> Vec<Tell> {
        let Some(end) = self.words.ended() else {
            return Vec::new();
        };
        let (outcome, why, by) = match (end.how, self.ended_by.take()) {
            (How::Whole, _) => (Went::Did, None, None),
            (How::Cut, Some((why, by))) if self.begun => (Went::Cut, Some(why), by),
            (_, Some((why, by))) => (Went::Dropped, Some(why), by),
            _ => (Went::Failed, Some("unavailable"), None),
        };
        let mut tell: Vec<Tell> = self
            .words
            .left()
            .0
            .into_iter()
            .map(|mark| Tell::Phrase {
                ask: self.ask.id.clone(),
                mark,
                at_us: now_us,
            })
            .collect();
        tell.push(Tell::Over(Box::new(Outcome {
            ask: self.ask,
            outcome,
            why,
            by,
            heard: end.heard,
        })));
        tell
    }
}

#[cfg(test)]
mod tests;
