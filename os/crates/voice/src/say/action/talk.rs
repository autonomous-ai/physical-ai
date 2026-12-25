//! A talk said in pieces (`docs/brain-v3-contract.md`, 0.153): `voice/say`
//! goals with `talk` and `n`. Each piece's words are handed at once to the
//! second route, which makes them sound as they come
//! ([`crate::second_provider::Hand`]). The first piece's goal is the talk's:
//! it ends as the words do, by what the speaker played
//! ([`crate::phrases::Phrases::talk`]), with how much of them was heard. A
//! later piece's goal ends as soon as its words are taken.
//!
//! Every talk is said in a turn of its own, opened for it as an exact line's
//! is: the turn a line was heard in is over once its words are out, and holds
//! no answer. Only a note of the lamp's own still has its turn open for the
//! answer, which is then said there.
use super::{
    Answer, Cancel, Lines, POLL, Pending, STOPPED_BY_ASKER, Slot, TOO_LATE,
    ask::{self, ACT, Ask, End, MIND, Teller},
    gate::{self, Gate},
    priority_of, too_late,
};
use crate::{
    phrases::{Phrases, Talk},
    say::{Asked, Outcome, Request},
    second_provider::{Hand, Handed},
};
use pai_bus::{
    Bus,
    action::{Goal, Outcome as ResultKind, Server},
};
use pai_msgs::{AnswerEnd, PhrasesEnd, Priority, TalkPiece};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicU32, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// The refusal of a first piece that names no line, or of one whose line
/// has a talk open already.
const NO_LINE: &str = "invalid_line";

/// The refusal of more of a talk whose goal has ended.
const OVER: &str = "cut";

/// How long a stop waits to be taken by the voice's other process, which has
/// nothing else to do on that ask's thread.
const STOP_WITHIN: Duration = Duration::from_secs(1);

/// A talk with a goal open.
struct Open {
    talk: String,
    /// Some of its words came.
    worded: bool,
    /// It answers nobody.
    remark: bool,
    /// It ended with no word, which no speaker will tell of.
    quiet: Arc<Mutex<Option<Quiet>>>,
    /// Its goal has not ended.
    watched: mpsc::Receiver<()>,
}

/// How a talk with no word ended, and whether its turn is still to say so: a
/// line's answer that failed.
type Quiet = (Outcome, bool);

pub(super) struct Talks {
    hand: Option<Arc<Mutex<Hand>>>,
    phrases: Arc<Phrases>,
    open: Vec<Open>,
}

/// Whether `body` is a piece of a talk.
pub(super) fn is_piece(body: &Value) -> bool {
    body.get("talk").is_some_and(|talk| !talk.is_null())
}

/// An id no other of these has, for a call inside the voice.
fn own_id() -> String {
    static MADE: AtomicU64 = AtomicU64::new(0);
    let made = MADE.fetch_add(1, Ordering::Relaxed);
    format!(
        "talk-{}-{:x}-{made}",
        std::process::id(),
        pai_ipc::monotonic_us()
    )
}

fn give(hand: &Mutex<Hand>, what: &Handed, within: Duration) -> Result<(), String> {
    let mut hand = hand.lock().unwrap_or_else(PoisonError::into_inner);
    hand.give(&own_id(), what, within)
}

impl Talks {
    pub fn on(bus: &Bus, phrases: Arc<Phrases>) -> Self {
        let hand = Hand::on(bus)
            .inspect_err(|error| eprintln!("pai-voice: talks in pieces unavailable: {error}"))
            .ok()
            .map(|hand| Arc::new(Mutex::new(hand)));
        Self {
            hand,
            phrases,
            open: Vec::new(),
        }
    }

    /// Takes a piece's goal, or refuses it: a talk to watch for its first.
    pub fn accept(
        &mut self,
        lines: &Lines,
        server: &mut Server,
        goal: Goal,
        held: &[Pending],
        teller: &Teller,
        gate: &Gate,
    ) -> Option<Pending> {
        let over = |open: &Open| open.watched.try_recv() == Err(mpsc::TryRecvError::Disconnected);
        self.open.retain(|open| !over(open));
        if too_late(goal.deadline, Instant::now()) {
            let _ = server.refuse(goal, TOO_LATE);
            return None;
        }
        let unit = goal.caller.unit.as_deref();
        let Some(unit) = unit.filter(|unit| [MIND, ACT].contains(unit)) else {
            let _ = server.refuse(goal, "not allowed");
            return None;
        };
        let piece = TalkPiece::deserialize(&goal.body)
            .ok()
            .filter(|piece| piece.check().is_ok());
        let (Some(piece), Some(hand)) = (piece, self.hand.clone()) else {
            let _ = server.refuse(goal, "invalid_piece");
            return None;
        };
        if let Some(open) = self.open.iter_mut().find(|open| open.talk == piece.talk) {
            let taken = open.take(&hand, piece, None, None, goal.deadline);
            match taken {
                Ok(()) => {
                    if let Ok(id) = server.accept(goal) {
                        let done = json!({"outcome": "taken"});
                        let _ = server.finish(&id, ResultKind::Succeeded, &done);
                    }
                }
                Err(why) => {
                    let _ = server.refuse(goal, &why);
                }
            }
            return None;
        }
        // More of a talk that is over: the route says how it ended.
        if piece.n != 1 {
            let within = goal.deadline.saturating_duration_since(Instant::now());
            let piece = Handed::Piece {
                piece,
                line: None,
                begins_before_us: None,
            };
            let why = give(&hand, &piece, within).err();
            let _ = server.refuse(goal, why.as_deref().unwrap_or(OVER));
            return None;
        }
        // Without it nothing would end a talk no turn of the voice takes.
        let Some(by) = goal.body.get("start_before_us").and_then(Value::as_u64) else {
            let _ = server.refuse(goal, "invalid_piece");
            return None;
        };
        let asked_us = pai_ipc::monotonic_us();
        let remark = goal.body.get("answers_line").is_none_or(Value::is_null);
        let line = if remark {
            Some(piece.talk.as_str())
        } else {
            goal.body.get("answers_line").and_then(Value::as_str)
        };
        let line = line.filter(|line| pai_msgs::is_id(line)).map(str::to_owned);
        let admitted = ask::split(&goal.body)
            .and_then(|(_, cause, claim)| Ask::admit(&goal.call_id, cause, claim, unit, asked_us));
        let ask = match admitted {
            Ok(ask) => ask,
            Err(why) => {
                let _ = server.refuse(goal, why);
                return None;
            }
        };
        let claim = ask.as_ref().and_then(|ask| ask.claim.as_ref());
        // One with no words makes no sound for a hold or a claim to keep back: it tells that its
        // line gets no answer, which is so just after a stop most of all.
        let refused = if piece.has_nothing() {
            None
        } else if gate.keeps(unit, claim.map(|claim| claim.priority)) {
            Some((gate::HELD, End::held()))
        } else {
            let above = held.iter().filter_map(|pending| pending.ask.as_ref());
            ask.as_ref()
                .and_then(|ask| ask.outranked_by(above, asked_us))
                .map(|holder| ("outranked", End::outranked(holder)))
        };
        if let Some((why, end)) = refused {
            let _ = server.refuse(goal, why);
            if let Some(ask) = &ask {
                teller.tell(ask.ended(end, asked_us, pai_ipc::monotonic_us()));
            }
            return None;
        }
        // Its first word begins by the asker's own deadline, and while its
        // claim holds.
        let by_us = Some(claim.map_or(by, |claim| by.min(claim.until_us)));
        let Some(line) = line.filter(|line| self.phrases.talk(line).is_none()) else {
            let _ = server.refuse(goal, NO_LINE);
            return None;
        };
        let Some(slot) = Slot::take(&lines.open) else {
            let _ = server.refuse(goal, "busy");
            return None;
        };
        let (watching, watched) = mpsc::channel();
        let mut open = Open {
            talk: piece.talk.clone(),
            worded: false,
            remark,
            quiet: Arc::default(),
            watched,
        };
        // Before its words go on, so that no end of them is missed.
        let by_ask = ask.as_ref().map(|ask| ask.id.as_str());
        self.phrases.talk_opened(&line, remark, by_ask);
        let taken = open.take(&hand, piece, Some(line.clone()), by_us, goal.deadline);
        if let Err(why) = taken {
            self.phrases.talk_closed(&line);
            let _ = server.refuse(goal, &why);
            return None;
        }
        let cancel = Cancel::default();
        let own = Own::default();
        let (answer, turn) = mpsc::channel();
        let mut request = Request::for_talk(line.clone(), !remark, by_us);
        request.line.for_person = priority_of(ask.as_ref()) == Some(Priority::Person);
        let _ = lines.ask.send(Asked {
            expires_at_us: request.expires_at_us(asked_us),
            read_at_us: asked_us,
            request,
            answer,
            cancel: own.0.clone(),
            gone: None,
            guard: None,
        });
        let heard = Arc::new(AtomicU32::new(0));
        let (send, receive) = mpsc::channel();
        let watch = Watch {
            hand,
            phrases: self.phrases.clone(),
            talk: open.talk.clone(),
            line,
            by_us,
            turn,
            own,
            quiet: open.quiet.clone(),
            cancel: cancel.clone(),
            heard: heard.clone(),
            send,
            _watching: watching,
        };
        let id = match server.accept(goal) {
            Ok(id) => id,
            Err(_) => {
                watch.stop();
                watch.phrases.talk_closed(&watch.line);
                return None;
            }
        };
        self.open.push(open);
        let _ = thread::Builder::new()
            .name("voice-say-talk".into())
            .spawn(move || watch.run());
        Some(Pending {
            id,
            cancel,
            receive,
            _slot: slot,
            ask,
            asked_us,
            begun: false,
            heard: Some(heard),
        })
    }
}

impl Open {
    fn take(
        &mut self,
        hand: &Mutex<Hand>,
        piece: TalkPiece,
        line: Option<String>,
        begins_before_us: Option<u64>,
        deadline: Instant,
    ) -> Result<(), String> {
        let (worded, ended) = (!piece.text.trim().is_empty(), piece.ended);
        let within = deadline.saturating_duration_since(Instant::now());
        let piece = Handed::Piece {
            piece,
            line,
            begins_before_us,
        };
        give(hand, &piece, within)?;
        self.worded |= worded;
        if !self.worded
            && let Some(ended) = ended
        {
            let quiet = match ended {
                AnswerEnd::Whole => (Outcome::Spoken, false),
                AnswerEnd::Cut => (Outcome::Dropped("no_answer".into()), false),
                AnswerEnd::Failed => (Outcome::Dropped("no_answer".into()), !self.remark),
            };
            *self.quiet.lock().unwrap_or_else(PoisonError::into_inner) = Some(quiet);
        }
        Ok(())
    }
}

/// Takes back the turn asked for a talk: one that waits is never opened, and
/// one that says it is cut.
#[derive(Default)]
struct Own(Cancel);

/// One talk's goal, from its first piece until its words are over.
struct Watch {
    hand: Arc<Mutex<Hand>>,
    phrases: Arc<Phrases>,
    talk: String,
    line: String,
    by_us: Option<u64>,
    /// How the turn asked for it goes.
    turn: mpsc::Receiver<Answer>,
    own: Own,
    quiet: Arc<Mutex<Option<Quiet>>>,
    cancel: Cancel,
    heard: Arc<AtomicU32>,
    send: mpsc::Sender<Answer>,
    /// Closed as this ends, which lets go of the talk.
    _watching: mpsc::Sender<()>,
}

impl Watch {
    fn stop(&self) {
        let talk = self.talk.clone();
        let _ = give(&self.hand, &Handed::Stop { talk }, STOP_WITHIN);
    }

    fn run(self) {
        let (mut begun, mut stopped) = (false, false);
        // Its turn has begun, and how it ended, once it has.
        let (mut opened, mut turn) = (false, None);
        // It is still to say that a line has no answer.
        let mut says_so = false;
        let outcome = loop {
            if !stopped && self.cancel.load(Ordering::Acquire) {
                stopped = true;
                self.own.0.store(true, Ordering::Release);
                // The route has nothing left to stop of one written whole: the turn saying it is cut.
                self.phrases.take_back(&self.line);
                self.stop();
            }
            let Some(talk) = self.phrases.talk(&self.line) else {
                break None;
            };
            // Read after the talk: its own turn says that it begins before it
            // takes the talk.
            for told in self.turn.try_iter() {
                match told {
                    Answer::Done(outcome) => turn = Some(outcome),
                    _ => opened = true,
                }
            }
            if let (Some(at_us), false) = (talk.begun_us, begun) {
                begun = true;
                let _ = self.send.send(Answer::Begun(at_us));
                // A talk is said to begin as its sound plays.
                let _ = self.send.send(Answer::Sounded(at_us));
            }
            // Said in the note's own turn: the one asked for it stays shut.
            if talk.taken && !opened {
                self.own.0.store(true, Ordering::Release);
            }
            if let Some(outcome) = self.over(&talk, stopped, turn.take(), &mut says_so) {
                break Some(outcome);
            }
            thread::sleep(POLL);
        };
        self.phrases.talk_closed(&self.line);
        if !opened && !says_so {
            self.own.0.store(true, Ordering::Release);
        }
        if let Some(outcome) = outcome {
            let _ = self.send.send(Answer::Done(outcome));
        }
    }

    /// How it went, once it is over; `turn` is how its own turn ended, if that
    /// is told now.
    fn over(
        &self,
        talk: &Talk,
        stopped: bool,
        turn: Option<Outcome>,
        says_so: &mut bool,
    ) -> Option<Outcome> {
        if let Some(end) = talk.ended {
            self.heard.store(end.heard, Ordering::Release);
            return Some(match end.how {
                PhrasesEnd::Done => Outcome::Spoken,
                PhrasesEnd::Cut if stopped => Outcome::Dropped(STOPPED_BY_ASKER.into()),
                PhrasesEnd::Cut => Outcome::Dropped("interrupted".into()),
            });
        }
        let mut quiet = self.quiet.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((quiet, says)) = quiet.take() {
            *says_so = says && !stopped;
            return Some(quiet);
        }
        if talk.taken {
            return None;
        }
        // Its own turn was never begun, or ended before a word of it.
        if let Some(outcome) = turn {
            self.stop();
            return Some(outcome);
        }
        if stopped {
            return Some(Outcome::Dropped(STOPPED_BY_ASKER.into()));
        }
        // Its turn was not opened in time.
        self.by_us
            .is_some_and(|by_us| by_us <= pai_ipc::monotonic_us())
            .then(|| {
                self.stop();
                Outcome::Expired
            })
    }
}
