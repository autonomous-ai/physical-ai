//! The judge as `pai-mind` runs it, on a thread of its own: reads the lines a person begins
//! (`hearing/turn`), the lamp's name heard (`name/heard`), taps of its head and presses of its main
//! button (`controls/touch`), whether it speaks (`voice/state`; a line that never shows there begins
//! on `voice/line` and ends on `act/progress`), and says once for each line, on `call/verdict`,
//! whether it was called and why (`docs/call.md`). A line no name and no hand called it asks a model
//! about ([`for_me`]), and goes on judging the others meanwhile; with no model it calls none of
//! those, and still hears a stop.
use super::beside_others::BesideOthers;
use super::{Answer, AtAPause, Call, PUBLISHER, Question, SUBSCRIBER, opens_with, saying::Saying};
use crate::bus_door::as_seen;
use crate::clock::now_us as clock_now;
use crate::for_me::{self, AtPause, Heard, NoAnswer, Room, Sounds};
use crate::model::Model;
use crate::{Line, Mind, aloud};
use pai_bus::{Bus, Message, Publisher, Subscriber};
use pai_msgs::{
    ActNow, ActProgress, ActRequest, ActSort, ActStatus, Acting, AgainHad, BodyLease, BodyNow,
    BodyPosture, CallKind, CallOpen, CallPause, CallVerdict, Called, Diagnostic, Finished,
    GateHold, GateSenses, GateStop, HearingHeard, HearingLine, HearingTurn, HearingWord, Level,
    LineSource, MindHearRequest, NameHeard, Online, ReadAgain, SaidLine, SkillEvent, StopHeard,
    StopSettled, StopWord, TouchEvent, TouchGesture, TouchSource, TurnState, VoiceState,
    WorldState, WorldView,
};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;

/// The part's name in its `diagnostics` reports.
const HEALTH_NAME: &str = "call";
/// Nothing waiting on any topic: rest this long before looking again. A
/// verdict is due at most this late after what decides it is read.
const REST: Duration = Duration::from_millis(10);
/// The most messages taken from one topic before looking at the others.
pub(super) const MOST_AT_ONCE: usize = 64;
/// How often the judge says how it is on `diagnostics`.
const DIAGNOSTIC_US: u64 = 1_000_000;

/// What was read and said since it started.
#[derive(Debug, Default)]
struct Counts {
    received: u64,
    unreadable: u64,
    failing: u64,
    called: u64,
    not_called: u64,
}

/// Takes what is waiting on `subscriber`, without waiting, and gives each
/// message to `feed`. True if anything was read.
fn take(
    subscriber: &mut Subscriber,
    counts: &mut Counts,
    mut feed: impl FnMut(&Message) -> bool,
) -> bool {
    let mut any = false;
    for _ in 0..MOST_AT_ONCE {
        match subscriber.recv(Duration::ZERO) {
            Ok(Some(message)) => {
                any = true;
                if feed(&message) {
                    counts.received += 1;
                } else {
                    counts.unreadable += 1;
                }
            }
            Ok(None) => break,
            Err(_) => {
                counts.failing += 1;
                break;
            }
        }
    }
    any
}

/// Whether nobody writes `topic` any more under the name `of`. Nobody can say so while the bus can't be read.
fn writer_gone(bus: &Bus, topic: &str, of: &str) -> bool {
    (bus.publishers(topic)).is_ok_and(|writers| !writers.iter().any(|one| one.boot == of))
}

/// A tap: of the head, or a press of the main button let go under its
/// hold, as the voice takes one. A hold is never a call.
fn a_tap(touch: &TouchEvent) -> bool {
    touch.gesture == TouchGesture::Tap
        && matches!(touch.source, TouchSource::Head | TouchSource::Primary)
}

/// The stop words heard in the sound, taken from `pai-stop` alone, as the kernel names it (Linux,
/// every lamp): one makes the lamp go still at once.
#[cfg(all(target_os = "linux", not(test)))]
fn stop_words(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        StopHeard::TOPIC,
        SUBSCRIBER,
        StopHeard::TYPE,
        StopHeard::WRITERS,
    )
}

/// Off Linux no kernel names a sender, and no test is `pai-stop`'s unit: read by its type alone.
#[cfg(any(not(target_os = "linux"), test))]
fn stop_words(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(StopHeard::TOPIC, SUBSCRIBER, StopHeard::TYPE)
}

/// What stands in the sound a stop word was heard in, from `pai-hear` alone, as the kernel names it (Linux, every lamp).
#[cfg(all(target_os = "linux", not(test)))]
fn word_reads(bus: &Bus) -> std::io::Result<Subscriber> {
    let (topic, of) = (HearingWord::TOPIC, HearingWord::TYPE);
    bus.subscribe_from(topic, SUBSCRIBER, of, HearingWord::WRITERS)
}

/// Off Linux no kernel names a sender, and no test is `pai-hear`'s unit: read by its type alone.
#[cfg(any(not(target_os = "linux"), test))]
fn word_reads(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(HearingWord::TOPIC, SUBSCRIBER, HearingWord::TYPE)
}

/// The stops the gate asks, taken from `pai-gate` alone, as the kernel names it (Linux, every lamp): a hand
/// that stopped the lamp calls nothing.
#[cfg(all(target_os = "linux", not(test)))]
fn stops_asked(bus: &Bus) -> std::io::Result<Subscriber> {
    let (topic, of) = (ActRequest::TOPIC, ActRequest::TYPE);
    bus.subscribe_from(topic, SUBSCRIBER, of, GateStop::WRITERS)
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(any(not(target_os = "linux"), test))]
fn stops_asked(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(ActRequest::TOPIC, SUBSCRIBER, ActRequest::TYPE)
}

/// What the gate holds the lamp for, taken from `pai-gate` alone, as the kernel names it (Linux, every
/// lamp): a word in it that this judge never read is a stop.
#[cfg(all(target_os = "linux", not(test)))]
fn held(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(
        GateHold::TOPIC,
        SUBSCRIBER,
        GateHold::TYPE,
        GateStop::WRITERS,
    )
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(any(not(target_os = "linux"), test))]
fn held(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(GateHold::TOPIC, SUBSCRIBER, GateHold::TYPE)
}

/// What the body says of itself, taken from `pai-body` alone, as the kernel names it (Linux, every
/// lamp): it decides whether a stop has something to stop.
#[cfg(target_os = "linux")]
fn of_the_body(bus: &Bus, topic: &str, type_name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(topic, SUBSCRIBER, type_name, BodyNow::WRITERS)
}

/// Off Linux no kernel names a sender: read by its type alone.
#[cfg(not(target_os = "linux"))]
fn of_the_body(bus: &Bus, topic: &str, type_name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(topic, SUBSCRIBER, type_name)
}

/// Who answers the lines, and the runtime that is done on.
pub type Answering = (Arc<Mind>, tokio::runtime::Handle);

/// The last word on each line the judge remembers, for the second reading of those that have one
/// (contract 0.265).
#[derive(Default)]
struct Settled {
    /// With each, whether how its second reading went was handed on.
    verdicts: Vec<(CallVerdict, bool)>,
    /// To be said now: the mind has how the reading went.
    had: Vec<CallVerdict>,
    /// The lines whose second reading is still to come, and which run of their writer said so.
    coming: Vec<(HearingLine, String)>,
    /// How it went, where the line isn't settled yet: handed on with its verdict.
    early: Vec<MindHearRequest>,
    /// Better words that the model is asked about: handed on with what it says.
    asked: Vec<MindHearRequest>,
}

impl Settled {
    /// The last word on `line`.
    fn of(&self, line: &str) -> Option<CallVerdict> {
        let of = self
            .verdicts
            .iter()
            .find(|(verdict, _)| verdict.line == line);
        of.map(|(verdict, _)| verdict.clone())
    }

    /// Whether `line`'s second reading is still to come, as its writer `of` says now.
    fn comes(&mut self, line: &HearingLine, of: &str) {
        self.coming.retain(|(waits, _)| waits.line != line.line);
        if line.again == Some(ReadAgain::Coming) {
            self.coming.push((line.clone(), of.to_owned()));
        }
    }

    /// The writer of a line stopped before its second reading was over: it won't come any more, and what the
    /// first one made of the line is all there is.
    fn writers_gone(&mut self, bus: &Bus, call: &mut Call, answering: Option<&Answering>) {
        // Nobody can say who writes while the bus can't be read.
        if self.coming.is_empty() {
            return;
        }
        let Ok(writers) = bus.publishers(HearingLine::TOPIC) else {
            return;
        };
        for (line, of) in &self.coming {
            if !writers.iter().any(|one| one.boot == *of) {
                call.no_better_words(&line.line);
            }
        }
        // One that isn't settled yet waits for that too: the talk begins on its settled verdict.
        let settled = |line: &str| {
            self.verdicts
                .iter()
                .any(|(verdict, _)| verdict.line == line)
        };
        let gone = |(line, of): &mut (HearingLine, String)| {
            settled(&line.line) && !writers.iter().any(|one| one.boot == *of)
        };
        for (mut line, _) in self.coming.extract_if(.., gone).collect::<Vec<_>>() {
            line.again = Some(ReadAgain::NotRead);
            if let Some(read) = aloud::how_it_went(&line) {
                self.read_again(read, answering);
            }
        }
    }

    /// What the model said of `line`'s better words, if it was asked: for somebody else, `said_to`, they are no words for
    /// the lamp, and the line is let go.
    fn judged_anew(
        &mut self,
        line: &str,
        (answer, said_to): (Answer, Option<pai_msgs::SaidTo>),
        answering: Option<&Answering>,
    ) {
        let Some(at) = self.asked.iter().position(|read| read.line == line) else {
            return;
        };
        let mut read = self.asked.remove(at);
        let mut others = None;
        // Asked about though its name's sound had called it: nobody could read it then, so no model has taken it for the lamp's yet, and
        // without a yes it isn't.
        let by_its_sound =
            (self.of(line)).is_some_and(|said| said.called.why == Some(pai_msgs::CalledWhy::Name));
        if answer == Answer::NotForIt || answer == Answer::NobodyKnows && by_its_sound {
            eprintln!("pai-call: line {line}: its better words are for somebody else: {answer:?}");
            read.none_heard = true;
            others = Some(said_to.unwrap_or(pai_msgs::SaidTo::NotKnown));
        }
        self.goes_on(read, others, answering);
    }

    /// How a line's second reading went, said until it is had. One that isn't settled yet is said again, and
    /// had then: the talk begins on its settled verdict.
    fn read_again(&mut self, read: MindHearRequest, answering: Option<&Answering>) {
        self.goes_on(read, None, answering);
    }

    /// [`Self::read_again`] of a line whose better words were said to `others`, if they were. Let go by that, or as it has no words, its
    /// verdict says so with the word that the reading was had: everybody else had it as the lamp's (seven lines of 74, 28 Dec).
    fn goes_on(
        &mut self,
        read: MindHearRequest,
        others: Option<pai_msgs::SaidTo>,
        answering: Option<&Answering>,
    ) {
        let of = (self.verdicts.iter_mut()).find(|(verdict, _)| verdict.line == read.line);
        let Some((verdict, handed)) = of else {
            self.early.retain(|one| one.line != read.line);
            self.early.push(read);
            return;
        };
        // Its better words may say it for the first time.
        verdict.care |= answering.is_some_and(|(mind, _)| aloud::says_care(mind, &read));
        // Handed on first: once it is said to be had, nobody says it again. The words of a line that is nobody's call go nowhere.
        if verdict.called.open
            && !std::mem::replace(handed, true)
            && let Some((mind, runtime)) = answering
        {
            let let_go = aloud::goes_on(mind, runtime, Some(verdict), read);
            // Words in need are answered whoever they were said to, and stay the lamp's. Where it has no words at all, nobody knows
            // whom it was for.
            if let_go {
                let to = others.unwrap_or(pai_msgs::SaidTo::NotKnown);
                verdict.called = Called {
                    open: false,
                    why: None,
                };
                (verdict.said_to, verdict.kind) = (Some(to), None);
                (verdict.name_confirmed, verdict.at_us) = (false, clock_now());
            }
        }
        self.had.push(CallVerdict {
            again: Some(AgainHad::Had),
            ..verdict.clone()
        });
    }
}

/// `act/now`, from `pai-act` alone.
#[cfg(target_os = "linux")]
fn from_pai_act(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_from(ActNow::TOPIC, SUBSCRIBER, ActNow::TYPE, ActNow::WRITERS)
}

#[cfg(not(target_os = "linux"))]
fn from_pai_act(bus: &Bus) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(ActNow::TOPIC, SUBSCRIBER, ActNow::TYPE)
}

/// What the model said.
enum Told {
    /// Whom a line was said to, or, with `until_us`, its words at that pause.
    ToWhom {
        line: String,
        until_us: Option<u64>,
        answer: Answer,
        to: Option<for_me::To>,
        /// It was asked by the line's better words.
        better: bool,
    },
    /// Whether a line's words so far were for the lamp, as somebody still says it.
    SoFar {
        line: String,
        number: u32,
        for_it: Option<bool>,
    },
    /// Which words of a line are the caller's, or that they may still be speaking.
    Theirs {
        line: String,
        until_us: u64,
        said: Result<for_me::Theirs, NoAnswer>,
    },
    /// What a stop word was.
    Word {
        word_us: u64,
        answer: Answer,
        /// By the first reading of its sound.
        first: bool,
    },
    /// Whether they had finished at a pause.
    Finished {
        line: String,
        until_us: u64,
        quiet: Duration,
        finished: Finished,
        /// By its words, somebody else has spoken on after whoever called.
        others_follow: bool,
        /// The line as it was asked about, where the model said that they are done with it.
        done: Option<Box<HearingLine>>,
        /// Whether the model answered at all.
        in_reach: bool,
    },
    /// The model's service has one of the two questions about a pause.
    Taken { line: String, question: Question },
}

/// A question the model is being asked. Dropped, its call of the model ends.
struct Open {
    line: String,
    question: Question,
    /// The model's service has it.
    taken: bool,
    began: Instant,
    task: JoinHandle<()>,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The questions the model is being asked, and where their answers go. What a stop word was, by its own sound, and which
/// words are the caller's aren't among them: each is about a sound that is over, and ends by itself.
struct Questions {
    told: mpsc::Sender<Told>,
    open: RefCell<Vec<Open>>,
}

impl Questions {
    fn begins(&self, line: String, question: Question, task: JoinHandle<()>) {
        self.open.borrow_mut().push(Open {
            line,
            question,
            taken: false,
            began: Instant::now(),
            task,
        });
    }

    fn taken(&self, line: &str, asked: Question) {
        for one in self.open.borrow_mut().iter_mut() {
            one.taken |= one.line == line && one.question == asked;
        }
    }

    /// Closes those whose answer would say nothing any more. A model has as much to do with a question nobody waits for as
    /// with any other. One whether they have finished ends by itself where its service hasn't taken it, or gave no answer
    /// the last time: only that tells whether the service is there, and so whether the next pause waits for it.
    fn close(&self, call: &mut Call, in_reach: bool, now_us: u64) {
        self.open.borrow_mut().retain(|one| {
            if one.task.is_finished() {
                return false;
            }
            let tells_reach =
                matches!(one.question, Question::Finished(_)) && !(one.taken && in_reach);
            if tells_reach || call.still_asks(&one.line, one.question) {
                return true;
            }
            eprintln!(
                "pai-call: line {}: {:?} is asked no longer ({} ms)",
                one.line,
                one.question,
                one.began.elapsed().as_millis()
            );
            if one.question == Question::SoFar(call.so_far_number(&one.line)) {
                call.answered_so_far(&one.line, None, now_us);
            }
            false
        });
    }
}

/// `line` and the room as it was said, by `now_us`. None with no words, or no world view.
fn heard_in_the_room(bus: &Bus, line: &HearingLine, now_us: u64) -> Option<Heard> {
    Heard::of(line, now_us, &room_now(bus)?)
}

fn room_now(bus: &Bus) -> Option<WorldView> {
    bus.latest(WorldState::TOPIC)
        .ok()
        .flatten()
        .filter(|message| !message.expired)
        .and_then(|message| message.parse::<WorldView>().ok())
}

/// The words in the sound a stop word was heard in, for the question whom a line was said to: said by nobody who is known,
/// as it is no line.
fn as_said(word: &HearingWord) -> HearingLine {
    HearingLine {
        line: format!("word-{}", word.word_us),
        r#final: true,
        called: Called {
            open: false,
            why: None,
        },
        who: None,
        face: None,
        seen_by: None,
        not_by: Vec::new(),
        faced: false,
        start_us: word.from_us,
        words: word.words.clone(),
        until_us: None,
        name_in_line: None,
        words_before_name: false,
        since_name: false,
        another_voice: false,
        voices: Vec::new(),
        person_sure: None,
        sound: None,
        opened: None,
        care: false,
        harm: false,
        cut_answer: false,
        words_unknown: false,
        again: None,
        language: None,
        other_reading: None,
        first_words: None,
    }
}

/// The line `id`, begun at `start_us`, whose last message was lost: over, and nobody can say with which words. As one that
/// speech to text couldn't read.
fn never_read(id: String, start_us: u64) -> HearingLine {
    let nothing = HearingWord {
        word_us: start_us,
        from_us: start_us,
        until_us: start_us,
        words: None,
        words_unknown: true,
        first: false,
    };
    HearingLine {
        line: id,
        words_unknown: true,
        ..as_said(&nothing)
    }
}

/// When `line` was said, as far as it is told by `now_us`: from its start to its last speech.
pub(super) fn said_from(line: &HearingLine, now_us: u64) -> (u64, u64) {
    let until_us = (line.until_us)
        .or_else(|| Some(line.start_us + u64::from(line.sound.as_ref()?.for_ms) * 1_000))
        .unwrap_or(now_us);
    (line.start_us, until_us)
}

/// `line`, over, as the judge is told it, whether it is asked about it or not.
fn as_judged(bus: &Bus, line: &HearingLine, own: &Saying, now_us: u64) -> Option<String> {
    let (line, world) = (as_seen(bus, line.clone()), room_now(bus)?);
    let (from_us, until_us) = said_from(&line, now_us);
    let heard = Heard {
        saying: own.between(from_us, until_us),
        so_far: own.so_far(world.happened.as_ref(), now_us, line.start_us),
        ..Heard::of(&line, now_us, &world)?
    };
    Some(for_me::told(&heard))
}

/// How a line nothing called is asked about: the model, and the runtime its answers come on.
pub struct Asking {
    pub model: Arc<dyn Model>,
    /// The talk's model, when that one is asked whom a line was said to, in the words counted for it
    /// ([`for_me::YOURS_FIRST`]), whether they have finished at a pause ([`for_me::AT_A_PAUSE_YOURS`]), and whose words they
    /// are where others speak on ([`for_me::CALLER_WORDS`]).
    /// `model` is asked all else, and whom too where the sound was like a stop, as the question has more words there,
    /// counted on that one. When the talk's gives no answer `model` is asked at once, in its own words for it.
    pub talks: Option<Arc<dyn Model>>,
    pub runtime: tokio::runtime::Handle,
    /// Who answers the line if it was for the lamp: begins beside the question ([`Mind::begin`]).
    pub talk: Option<Arc<Mind>>,
}

/// What there is to tell of a line beside its words and the room.
struct Beside<'a> {
    sounds: Sounds,
    /// What the lamp itself was saying meanwhile.
    saying: Option<String>,
    /// Whether that was a question.
    asking: bool,
    /// All it has said of late, for what the room's list doesn't have yet.
    own: &'a Saying,
    /// [`Call::read_and_ended_us`] of the line.
    read_and_ended_us: (Option<u64>, Option<u64>),
    /// Its words are its better reading's.
    better: bool,
}

impl Asking {
    /// Asks whom `line`, over by `now_us` or as it stood at a pause (`until_us`), was said to; the
    /// answer goes to `questions`. Returns the evidence used, or None without words or a world view.
    /// The journal has the answer's code, never a word of the line. `talk`: the line as it is
    /// answered, whose stop or mute ends the question and the talk begun beside it.
    fn ask(
        &self,
        bus: &Bus,
        line: &HearingLine,
        now_us: u64,
        questions: &Questions,
        talk: Option<Line>,
        beside: Beside<'_>,
    ) -> Option<Room> {
        let world = room_now(bus)?;
        let heard = Heard::of(line, now_us, &world)?;
        let better = beside.better;
        let so_far = (beside.own).so_far(world.happened.as_ref(), now_us, line.start_us);
        let (from_us, spoke_us) = said_from(line, now_us);
        let (read_us, ended_us) = beside.read_and_ended_us;
        let heard = Heard {
            sounds: beside.sounds,
            until_its_end: (beside.own).until_its_end(
                from_us,
                spoke_us,
                read_us,
                ended_us.unwrap_or(now_us),
            ),
            saying: beside.saying,
            asking: beside.asking,
            waits: for_me::waits(line, now_us, &world, so_far.as_deref()),
            so_far,
            ..heard
        };
        let room = heard.room(&world);
        let until_us = line.until_us;
        let (model, told) = (Arc::clone(&self.model), questions.told.clone());
        let line = line.line.clone();
        let asked = match until_us {
            Some(at) => Question::WhomAtAPause(at),
            None => Question::Whom {
                better: beside.better,
            },
        };
        let of = line.clone();
        let (judge, question) = match &self.talks {
            Some(talks) if !heard.sounds.stop => (Arc::clone(talks), for_me::YOURS_FIRST),
            _ => (Arc::clone(&model), for_me::QUESTION),
        };
        let by_talks = self.talks.is_some() && !heard.sounds.stop;
        // Asked about by its better words, its sound has called already and is what is in doubt.
        let by_sound = !better
            && (talk.as_ref()).is_some_and(|line| line.why == Some(pai_msgs::CalledWhy::Name));
        let for_talk = self.talk.is_some();
        let talk = self.talk.clone().zip(talk);
        let (to, paused) = (told.clone(), line.clone());
        let taken: crate::model::Taken = Arc::new(move |_: &str| {
            if let Some(until_us) = until_us {
                let line = paused.clone();
                let question = Question::WhomAtAPause(until_us);
                let _ = to.send(Told::Taken { line, question });
            }
        });
        let task = self.runtime.spawn(async move {
            let began = Instant::now();
            let over = async {
                match &talk {
                    Some((mind, talk)) => {
                        mind.until_ended(talk).await;
                        mind.drop_begun(&talk.line, "ended");
                    }
                    None => std::future::pending().await,
                }
            };
            // The judge's word by itself, for the journal: beside it stands what the second question made of it.
            let judged = std::sync::OnceLock::new();
            let answer = tokio::select! {
                answer = async {
                    let to = async {
                        if by_sound {
                            let _ = judged.set(Some(for_me::To::Lamp));
                            return Ok::<_, for_me::NoAnswer>(for_me::To::Lamp);
                        }
                        let whom = async {
                            let said = match for_me::ask_in(question, &*judge, &heard, taken).await {
                                Err(why) if by_talks && !why.in_reach() => {
                                    eprintln!("pai-call: line {line}: {}: the judge's own model is asked", why.0);
                                    for_me::ask(&*model, &heard).await
                                }
                                said => said,
                            };
                            let _ = judged.set(said.as_ref().ok().copied());
                            said
                        };
                        // Beside it, whether they answer what the lamp asked, if it waits for that.
                        let whom = for_me::whom_or_answers(whom, for_me::answers_it(&*model, &heard));
                        // And whether it heard its own voice. A stop's question has that in it already.
                        let own = async { !heard.sounds.stop && for_me::own_words(&*judge, &heard).await };
                        Ok(match for_me::whom_and(whom, own).await? {
                            (_, true) => for_me::To::Own,
                            (to, false) => to,
                        })
                    };
                    // And beside both, whether the word behind the greeting is its name: asked after them, a clear call that was
                    // known for the lamp's in 1.2 s waited 1.5 s more for it (the test lamp, 28 Dec 14:01).
                    let named = async { for_talk && for_me::confirm_name(&*model, &heard).await };
                    for_me::whom_and(to, named).await
                } => answer,
                () = over => {
                    eprintln!("pai-call: line {line}: a stop or a mute ended the question");
                    let _ = told.send(Told::ToWhom {
                        line,
                        until_us,
                        answer: Answer::NobodyKnows,
                        to: None,
                        better,
                    });
                    return;
                }
            };
            let after = began.elapsed().as_millis();
            let to = answer.as_ref().ok().map(|(to, _)| *to);
            let answer = match answer {
                Ok((to, named)) => {
                    let asked = for_me::may_answer(&heard).is_some();
                    let how = for_me::how_settled(judged.get().copied().flatten(), to, asked);
                    eprintln!("pai-call: line {line} was said to: {to:?} (asked, {after} ms){how}");
                    match to.asks() {
                        Some(kind) => Answer::Asks(kind),
                        None if named => Answer::ByName,
                        None if to.for_lamp() => Answer::ForTheLamp,
                        None => Answer::NotForIt,
                    }
                }
                Err(why) => {
                    eprintln!(
                        "pai-call: line {line}: no answer ({}) after {after} ms",
                        why.0
                    );
                    Answer::NobodyKnows
                }
            };
            // Nobody listens only once the judge has stopped.
            let _ = told.send(Told::ToWhom {
                line,
                until_us,
                answer,
                to,
                better,
            });
        });
        questions.begins(of, asked, task);
        Some(room)
    }

    /// Asks whom `line` is said to by its words so far, while they speak on. The talk's own model is asked, not the judge:
    /// of 28 lines between people the judge took 20 for the lamp's before they were whole, and this one none or one
    /// (#12992, 26 Dec). The judge has the last word. False when there is nothing to ask with.
    fn ask_so_far(
        &self,
        bus: &Bus,
        (line, number): (&HearingLine, u32),
        now_us: u64,
        questions: &Questions,
        (sounds, saying): (Sounds, Option<String>),
    ) -> bool {
        let (Some(mind), Some(heard)) = (&self.talk, heard_in_the_room(bus, line, now_us)) else {
            return false;
        };
        let heard = Heard {
            sounds,
            saying,
            ..heard
        };
        let (model, told) = (Arc::clone(&mind.model), questions.told.clone());
        let (line, of) = (line.line.clone(), line.line.clone());
        let task = self.runtime.spawn(async move {
            let began = Instant::now();
            let to = for_me::ask(&*model, &heard).await;
            // Half a sentence said to the lamp is often taken for nobody's: only that it was for somebody is a no.
            let known = |to: &for_me::To| to.for_lamp() || to.for_others();
            let for_it = (to.as_ref().ok().filter(|to| known(to))).map(|to| to.for_lamp());
            // How many words, never which.
            eprintln!(
                "pai-call: line {line}, {} words so far, seems for the lamp: {} (asked, {} ms){}",
                heard.words.split_whitespace().count(),
                match &to {
                    Ok(to) => to.for_lamp().to_string(),
                    Err(why) => format!("no answer ({})", why.0),
                },
                began.elapsed().as_millis(),
                to.map_or(String::new(), |to| format!(", said to: {to:?}"))
            );
            let _ = told.send(Told::SoFar {
                line,
                number,
                for_it,
            });
        });
        questions.begins(of, Question::SoFar(number), task);
        true
    }

    /// Asks which words of `line` whoever called the lamp in it said, as others speak on beside them. The talk's model, as the
    /// ear waits: theirs are cut out only while the line is open, and `model` stands in one queue with the thinking (the test
    /// lamp, 30 Dec: eight words found after 10 s, the line long over).
    fn ask_whose_words(&self, line: &HearingLine, questions: &Questions) -> bool {
        let (Some(until_us), Some(words), Some(name)) =
            (line.until_us, line.words.clone(), line.name_in_line)
        else {
            return false;
        };
        let (model, talks) = (Arc::clone(&self.model), self.talks.clone());
        let told = questions.told.clone();
        let line = line.line.clone();
        self.runtime.spawn(async move {
            let began = Instant::now();
            let words: Vec<&str> = words.split_whitespace().collect();
            let first = talks.as_ref().unwrap_or(&model);
            let said = match for_me::caller_words(&**first, &words, name).await {
                Err(why) if talks.is_some() && !why.in_reach() => {
                    eprintln!(
                        "pai-call: line {line}, whose words: {}: the judge's own model is asked",
                        why.0
                    );
                    for_me::caller_words(&*model, &words, name).await
                }
                said => said,
            };
            // How many words, never which.
            eprintln!(
                "pai-call: line {line}, {} words in the line beside others: {} (asked, {} ms)",
                words.len(),
                match &said {
                    Ok(for_me::Theirs {
                        whole: Some((from, to)),
                        ..
                    }) => format!("{} are theirs", to - from),
                    Ok(said) if said.called.is_some() => "they called, and no more yet".to_owned(),
                    Ok(_) => "they may go on".to_owned(),
                    Err(why) => format!("no answer ({})", why.0),
                },
                began.elapsed().as_millis()
            );
            let _ = told.send(Told::Theirs {
                line,
                until_us,
                said,
            });
        });
        true
    }

    /// Asks what a stop word was, by the words in the sound it was heard in. Over the lamp's own voice, with what it was `saying`
    /// there and whether the ears had `noticed` somebody: what they wanted, and whether it was its own voice. Over a move alone it
    /// is the question as of a line whose sound was like "stop" (hear-m2's count on #12964, 26 Dec). False when there is nothing
    /// to ask with.
    fn ask_word(
        &self,
        bus: &Bus,
        word: &HearingWord,
        (saying, noticed): (Option<String>, bool),
        now_us: u64,
        questions: &Questions,
    ) -> bool {
        let Some(heard) = heard_in_the_room(bus, &as_said(word), now_us) else {
            return false;
        };
        let sounds = Sounds {
            stop: true,
            ..Sounds::default()
        };
        let heard = Heard { sounds, ..heard };
        let (model, told) = (Arc::clone(&self.model), questions.told.clone());
        let (word_us, first) = (word.word_us, word.first);
        self.runtime.spawn(async move {
            let began = Instant::now();
            let said = match &saying {
                Some(saying) => for_me::told_to_stop(&*model, &heard.words, saying, noticed).await,
                None => for_me::ask(&*model, &heard).await.map(for_me::To::asks),
            };
            let took = began.elapsed().as_millis();
            let answer = match said {
                Ok(asks) => asks.map_or(Answer::NotForIt, Answer::Asks),
                Err(why) => {
                    eprintln!("pai-call: a stop word: no answer ({})", why.0);
                    Answer::NobodyKnows
                }
            };
            eprintln!("pai-call: a stop word was {answer:?} (asked, {took} ms)");
            let _ = told.send(Told::Word {
                word_us,
                answer,
                first,
            });
        });
        true
    }

    /// Asks whether whoever stands at `pause` has finished; the answer goes to `questions`. False when
    /// there is nothing to ask with. It isn't told what the lamp was saying: whose voice it was says nothing of that, and
    /// told so, it let go of 11 of 12 that were cut in the middle (hear-m2's count on #12964, 26 Dec).
    fn ask_if_finished(
        &self,
        bus: &Bus,
        pause: &AtAPause,
        now_us: u64,
        questions: &Questions,
    ) -> bool {
        let Some(heard) = heard_in_the_room(bus, &pause.line, now_us) else {
            return false;
        };
        let done_before = pause.said_done.is_some();
        // With the room's earlier lines before it, `model` took whole questions for the middle of a sentence, and then went
        // on saying so, up to 20 times in a row (the PM on #12992, 27 Dec).
        let talks = self.talks.clone();
        let model = Arc::clone(&self.model);
        let told = questions.told.clone();
        let asked = pause.line.clone();
        let (line, until_us) = (pause.line.line.clone(), pause.until_us);
        let since = |at_us: u64| Duration::from_micros(now_us.saturating_sub(at_us));
        let quiet = since(until_us);
        let silence = for_me::Quiet {
            word: since(pause.since_us),
            sound: (until_us > pause.since_us).then_some(quiet),
        };
        let waited = pause.waited.clone();
        let task = self.runtime.spawn(async move {
            let began = Instant::now();
            let (to, of) = (told.clone(), line.clone());
            let taken: crate::model::Taken = Arc::new(move |_: &str| {
                let line = of.clone();
                let question = Question::Finished(until_us);
                let _ = to.send(Told::Taken { line, question });
            });
            let ask = |model: Arc<dyn Model>, first| {
                let (heard, waited, taken) = (&heard, &waited, Arc::clone(&taken));
                async move { for_me::finished(&*model, first, heard, waited, silence, taken).await }
            };
            // The talk's model is asked the first question afresh as well: only for it was that counted.
            let of_the_talk = |talks: Arc<dyn Model>| {
                let (heard, waited, taken) = (&heard, &waited, Arc::clone(&taken));
                let first = for_me::AT_A_PAUSE_YOURS;
                async move {
                    for_me::finished_by_now(&*talks, first, heard, waited, silence, taken).await
                }
            };
            let said = match talks {
                Some(talks) => match of_the_talk(talks).await {
                    Err(why) if !why.in_reach() => {
                        eprintln!(
                            "pai-call: line {line} at a pause: {}: the judge's own model is asked",
                            why.0
                        );
                        ask(model, for_me::AT_A_PAUSE).await
                    }
                    said => said,
                },
                None => ask(model, for_me::AT_A_PAUSE).await,
            };
            let took = began.elapsed().as_millis();
            let in_reach = said.as_ref().err().is_none_or(for_me::NoAnswer::in_reach);
            let done = matches!(said, Ok(AtPause::Finished)).then(|| Box::new(asked));
            let others_follow = matches!(said, Ok(AtPause::OthersFollow));
            let finished = match said {
                Ok(AtPause::Finished | AtPause::SaySomething) => Finished::Yes,
                Ok(AtPause::Middle | AtPause::OthersFollow) => Finished::No,
                Err(why) => {
                    eprintln!("pai-call: line {line} at a pause: no answer ({})", why.0);
                    Finished::NotKnown
                }
            };
            let sounded = heard.sounded_finished.map_or(String::new(), |sure| {
                format!(", by the sound {sure} of 100")
            });
            eprintln!(
                "pai-call: line {line}, quiet for {} ms, finished: {finished:?} (asked, {took} ms){sounded}{}{}",
                silence.word.as_millis(),
                if others_follow { ", the last words are another's" } else { "" },
                if done_before { ", done at a pause before" } else { "" }
            );
            let _ = told.send(Told::Finished {
                line,
                until_us,
                quiet,
                finished,
                others_follow,
                done,
                in_reach,
            });
        });
        questions.begins(pause.line.line.clone(), Question::Finished(until_us), task);
        true
    }
}

/// Says `said` on `call/pause`. Whom the words are for, the talk goes by as well.
fn tell_pause(pauses: &mut Publisher, asking: Option<&Asking>, said: &CallPause, now_us: u64) {
    let talk = asking.and_then(|asking| asking.talk.as_ref());
    if let Some((others, mind)) = said.to_others.zip(talk) {
        mind.words_are_for_others(&said.line, others);
    }
    let _ = pauses.publish_json(now_us, said);
}

/// Asks whether `line` is the rest of the one that is being answered ([`crate::behind`]).
fn ask_if_it_is_the_rest(
    asking: Option<&Asking>,
    answering: Option<&Answering>,
    line: &HearingLine,
) {
    if let Some((asking, (mind, _))) = asking.zip(answering) {
        // Counted on the judge's own model, not on the talk's.
        let asked = (Arc::clone(&asking.model), &asking.runtime);
        aloud::ask_if_it_is_the_rest(mind, line.clone(), asked);
    }
}

/// Tells the voice whose answer `line`, which is over, leaves alone, if one is under way ([`crate::behind`]).
fn tell_what_it_leaves(
    pauses: &mut Publisher,
    answering: Option<&Answering>,
    line: &HearingLine,
    now_us: u64,
) {
    let Some((mind, _)) = answering else { return };
    let Some(leaves) = aloud::leaves(mind, line.clone()) else {
        return;
    };
    let nobody = Err(NoAnswer("not asked".into()));
    let said = CallPause {
        leaves: Some(leaves),
        ..whose(line.line.clone(), line.start_us.max(1), nobody, now_us)
    };
    let _ = pauses.publish_json(now_us, &said);
}

/// What the voice is told of a line with others in it.
fn whose(
    line: String,
    until_us: u64,
    said: Result<Option<(u16, u16)>, NoAnswer>,
    now_us: u64,
) -> CallPause {
    CallPause {
        line,
        until_us,
        finished: match said {
            Ok(Some(_)) => Finished::Yes,
            Ok(None) => Finished::No,
            Err(_) => Finished::NotKnown,
        },
        theirs: said.unwrap_or_default(),
        to_others: None,
        others_follow: false,
        leaves: None,
        at_us: now_us,
    }
}

/// Judges every line until `stop`, and then says that it stops on purpose. `bus` is the program's,
/// on the scene's clock when it runs on one. `answering` is handed how a line's second reading went.
pub fn serve(
    bus: &Bus,
    asking: Option<&Asking>,
    answering: Option<&Answering>,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, SUBSCRIBER, HearingTurn::TYPE)?;
    let mut names = bus.subscribe_typed(NameHeard::TOPIC, SUBSCRIBER, NameHeard::TYPE)?;
    // Who told of the name last.
    let mut names_of = String::new();
    let mut touches = bus.subscribe_typed(TouchEvent::TOPIC, SUBSCRIBER, TouchEvent::TYPE)?;
    let mut senses = bus.subscribe_typed(GateSenses::TOPIC, SUBSCRIBER, GateSenses::TYPE)?;
    let mut online = bus.subscribe_typed(Online::TOPIC, SUBSCRIBER, Online::TYPE)?;
    // Put to sleep since when, by the gate, and its name surely heard last: since when, and told when. By their own time: read late, a
    // name from before the sleep would be one that ended it.
    let (mut slept_us, mut ended_us, mut named_us) = (None, None, None);
    let mut heard_asleep = false;
    let mut voice = bus.subscribe_typed(VoiceState::TOPIC, SUBSCRIBER, VoiceState::TYPE)?;
    let mut said_lines = bus.subscribe_typed(SaidLine::TOPIC, SUBSCRIBER, SaidLine::TYPE)?;
    let mut ends = pai_ipc::act_ends::subscribe(bus, SUBSCRIBER)?;
    let mut posture = bus.subscribe_typed(BodyPosture::TOPIC, SUBSCRIBER, BodyPosture::TYPE)?;
    let mut body = of_the_body(bus, BodyNow::TOPIC, BodyNow::TYPE)?;
    let mut lease = of_the_body(bus, BodyLease::TOPIC, BodyLease::TYPE)?;
    let mut acts = from_pai_act(bus)?;
    let mut skills = bus.subscribe_typed(SkillEvent::TOPIC, SUBSCRIBER, SkillEvent::TYPE)?;
    let mut acting = Acting::new();
    let mut stops = stop_words(bus)?;
    let mut asked_stops = stops_asked(bus)?;
    let mut heard = bus.subscribe_typed(HearingHeard::TOPIC, SUBSCRIBER, HearingHeard::TYPE)?;
    let mut read_words = word_reads(bus)?;
    // The quick reading that nobody was asked about, for as long as the better one hasn't come.
    let mut passed_over: Option<HearingWord> = None;
    let mut own = Saying::on(bus)?;
    let mut holds = held(bus)?;
    // The word the gate last said it holds the lamp for.
    let mut held_for = None;
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, SUBSCRIBER, HearingLine::TYPE)?;
    // The lines just over, until the look they came in has asked about them.
    let mut over: Vec<HearingLine> = Vec::new();
    let mut settled = Settled::default();
    let (told, answers) = mpsc::channel::<Told>();
    let questions = Questions {
        told,
        open: RefCell::default(),
    };
    let mut out =
        bus.publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), PUBLISHER)?;
    let mut pauses =
        bus.publisher_declared(CallPause::TOPIC, &CallPause::declaration(), PUBLISHER)?;
    let mut known =
        bus.publisher_declared(StopSettled::TOPIC, &StopSettled::declaration(), PUBLISHER)?;
    let mut known_said: Option<(StopSettled, u64)> = None;
    let mut opens = bus.publisher_declared(CallOpen::TOPIC, &CallOpen::declaration(), PUBLISHER)?;
    let mut open_said: Option<(CallOpen, u64)> = None;
    let mut diagnostics =
        bus.publisher_declared(Diagnostic::TOPIC, &Diagnostic::declaration(), PUBLISHER)?;
    if crate::clock::other() {
        // The header says whose time it is, so the scene's checks see one clock.
        out.stamp_monotonic_clock();
        pauses.stamp_monotonic_clock();
        known.stamp_monotonic_clock();
        opens.stamp_monotonic_clock();
        diagnostics.stamp_monotonic_clock();
    }
    let mut call = Call::new();
    let mut beside_others = BesideOthers::default();
    // When the newest question of a pause that is answered was asked, and whether the model answered it.
    let mut reach = (0, true);
    let mut counts = Counts::default();
    let mut said_at: Option<u64> = None;
    let mut voice_seq = 0;
    // Until when what the voice said last holds.
    let mut voice_until: Option<Instant> = None;
    // `pai-hear` was there at the last look.
    let mut listens = false;
    // When the oldest line began that it hasn't told whole, and up to when it has listened, as it said last.
    let mut heard_to: Option<(Option<u64>, u64)> = None;
    let mut trouble_said = 0;
    eprintln!("pai-call: started, call/verdict said once for each line");
    while !stop.load(Ordering::Relaxed) {
        // A line's start, a tap's times and the words' end are the
        // publishers' own, on the host's monotonic clock as the contract has
        // them. A hearing is timed by when it is read, less how long before
        // the name began. Whether the lamp speaks or acts is read first, so a
        // line or a tap read with it is judged by it.
        let mut any = take(&mut voice, &mut counts, |message| {
            match message.parse::<VoiceState>() {
                Ok(state) => {
                    // Its count begins again with the program.
                    if message.header.seq < voice_seq {
                        call.new_voice(message.header.at_us);
                    }
                    voice_seq = message.header.seq;
                    call.voice(state.with_what_it_holds(), message.header.at_us);
                    voice_until = Some(Instant::now() + VoiceState::LASTS);
                    true
                }
                Err(_) => false,
            }
        });
        if voice_until.take_if(|by| *by <= Instant::now()).is_some() {
            call.voice_gone();
        }
        // Which ask a line is said for, never its words. Read before the ends: it is told first.
        any |= take(&mut said_lines, &mut counts, |message| {
            match message.parse::<SaidLine>() {
                Ok(line) => {
                    if line.source != LineSource::Reply {
                        call.unshown(line.ask.as_deref(), message.header.at_us);
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut ends, &mut counts, |message| {
            match message.parse::<ActProgress>() {
                Ok(act) => {
                    let goes_on = matches!(act.status, ActStatus::Waits | ActStatus::Started);
                    if act.kind == ActSort::Speech && !goes_on {
                        call.said(&act.id, act.at_us);
                    }
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut posture, &mut counts, |message| {
            match message.parse::<BodyPosture>() {
                Ok(body) if body.check().is_ok() => {
                    acting.posture(&body, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut body, &mut counts, |message| {
            match message.parse::<BodyNow>() {
                Ok(now) if now.check().is_ok() => {
                    acting.body(&now, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut lease, &mut counts, |message| {
            match message.parse::<BodyLease>() {
                Ok(held) if held.check().is_ok() => {
                    acting.lease(&held, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut acts, &mut counts, |message| {
            match message.parse::<ActNow>() {
                Ok(now) if now.check().is_ok() => {
                    acting.act(&now, clock_now());
                    true
                }
                _ => false,
            }
        });
        any |= take(&mut skills, &mut counts, |message| {
            match message.parse::<SkillEvent>() {
                Ok(event) if event.check().is_ok() => {
                    acting.skill(&event, clock_now());
                    true
                }
                _ => false,
            }
        });
        // Before the turns: a line begun offline is judged by its sound alone.
        any |= take(&mut online, &mut counts, |message| {
            match message.parse::<Online>() {
                Ok(said) if said.check().is_ok() => {
                    call.online(said.online);
                    true
                }
                _ => false,
            }
        });
        let now_us = clock_now();
        if acting.set_going(now_us) {
            call.acting(now_us);
        }
        any |= take(&mut turns, &mut counts, |message| {
            match message.parse::<HearingTurn>() {
                Ok(turn) if turn.check().is_ok() => {
                    call.turn(&turn.line, turn.state, turn.since_us);
                    if turn.state != TurnState::Ended {
                        call.still_open(&turn.line, message.header.at_us);
                    }
                    if turn.state == TurnState::Ended && turn.words == Some(false) {
                        call.no_word(&turn.line);
                    }
                    true
                }
                _ => false,
            }
        });
        // The gate before the names: one that woke it has come by the time the gate says so.
        let mut woke = false;
        // Also where it was awake again by the time this is read: the line that is open then was said while it slept.
        let mut asleep_since = heard_asleep;
        any |= take(&mut senses, &mut counts, |message| {
            let says = message.parse::<GateSenses>().ok();
            let says = says.filter(|says| says.check().is_ok());
            if let Some(says) = &says {
                // Its ears open by its name, it sleeps on until that line was for the lamp (contract 0.543).
                heard_asleep = says.why.as_deref() == Some(GateSenses::LIKE_ITS_NAME);
                asleep_since |= heard_asleep;
                if says.name || heard_asleep {
                    slept_us.get_or_insert(message.header.at_us);
                } else {
                    woke = says.open;
                    // It says so twice a second: read twice in one go, the sleep ended all the same.
                    ended_us = slept_us.take().or(ended_us);
                }
            }
            says.is_some()
        });
        if asleep_since {
            call.heard_asleep();
        }
        any |= take(&mut names, &mut counts, |message| {
            match message.parse::<NameHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    call.heard(
                        heard.score,
                        heard.began_us(message.header.at_us),
                        heard.hearing,
                    );
                    call.rises(heard.rising, heard.score);
                    call.greeted(heard.greeted);
                    names_of.clone_from(&message.header.boot);
                    if heard.score >= NameHeard::ITS_NAME {
                        let at_us = message.header.at_us;
                        named_us = Some((heard.first_us(at_us), at_us));
                    }
                    true
                }
                _ => false,
            }
        });
        // From a listener that is gone no last word of a hearing comes.
        if call.is_rising() && writer_gone(bus, NameHeard::TOPIC, &names_of) {
            call.rises_no_more();
        }
        // The gate says only that it is awake. A hand that woke it asks to listen by itself.
        if let (true, Some(slept), Some(named)) = (woke, ended_us.take(), named_us)
            && named.0 >= slept
        {
            call.woken_by_its_name(named.1);
        }
        any |= take(&mut stops, &mut counts, |message| {
            match message.parse::<StopHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    // With no word it may be either, until the line's words tell.
                    let word = heard.word.map(|word| match word {
                        StopWord::Stop => CallKind::Stop,
                        StopWord::Pause => CallKind::Pause,
                    });
                    // Said, or a stop word that led to nothing can't be told from one
                    // never read (3 of 18 on a lamp, hear-m2, #12464, 24 Dec).
                    if !call.stop_heard(word, heard.over, heard.word_us, clock_now()) {
                        eprintln!(
                            "pai-call: a stop word heard ({:.3}) asks nothing: the lamp neither speaks, moves nor runs a skill, or is paused already",
                            heard.score
                        );
                    }
                    true
                }
                _ => false,
            }
        });
        own.read();
        let mut keep_begun = Vec::new();
        any |= take(&mut lines, &mut counts, |message| {
            match message.parse::<HearingLine>() {
                Ok(line) if line.check().is_ok() => {
                    settled.comes(&line, &message.header.boot);
                    if let Some(read) = aloud::how_it_went(&line)
                        && call.knows(&line.line)
                    {
                        // Said again until it is had: they are being asked about.
                        if settled.asked.iter().any(|one| one.line == line.line) {
                            return true;
                        }
                        if line.again == Some(ReadAgain::Better)
                            && call.has_others(&line)
                            && let Some(asking) = asking
                            && let Some(yes) = settled.of(&line.line)
                        {
                            let (now_us, line) = (clock_now(), as_seen(bus, line.clone()));
                            let (from_us, until_us) = said_from(&line, now_us);
                            let beside = Beside {
                                sounds: call.sounds(&line.line),
                                saying: own.between(from_us, until_us),
                                asking: own.asks_between(from_us, until_us),
                                own: &own,
                                read_and_ended_us: call.read_and_ended_us(&line.line),
                                better: true,
                            };
                            let talk = aloud::line_of(line.clone(), &yes);
                            let asked =
                                asking.ask(bus, &line, now_us, &questions, talk.clone(), beside);
                            if asked.is_some() {
                                if let Some((mind, talk)) = asking.talk.as_ref().zip(talk) {
                                    mind.begin(talk, &asking.runtime);
                                }
                                settled.asked.push(read);
                                return true;
                            }
                        }
                        settled.read_again(read, answering);
                        // Better words of a line that isn't settled are what it is judged by.
                        if line.again != Some(ReadAgain::Better) {
                            call.no_better_words(&line.line);
                            return true;
                        }
                        if !call.is_unsettled(&line.line) {
                            return true;
                        }
                    }
                    // The answer was begun on these at its last pause.
                    if line.r#final && call.knew_better(&line.line) {
                        keep_begun.push(line.line.clone());
                    }
                    let before = call.stop_stands(&line.line).filter(|_| line.r#final);
                    let now_us = clock_now();
                    if line.r#final
                        && call
                            .lines
                            .iter()
                            .find(|known| known.id == line.line && !known.heard)
                            .and_then(|known| known.pause.as_ref())
                            .is_some_and(|pause| pause.answered_words(&line))
                    {
                        keep_begun.push(line.line.clone());
                    }
                    call.words_in(&line, now_us, |sounds| {
                        let seen = as_seen(bus, line.clone());
                        let world = room_now(bus)?;
                        let mut heard = Heard::of(&seen, now_us, &world)?;
                        let (from, to) = said_from(&seen, now_us);
                        heard.saying = own.between(from, to);
                        heard.sounds = sounds;
                        // As it was asked at the pause, or what was said there counts for nothing.
                        let so_far = own.so_far(world.happened.as_ref(), now_us, seen.start_us);
                        heard.waits = for_me::waits(&seen, now_us, &world, so_far.as_deref());
                        Some(heard.room(&world))
                    });
                    if let Some(why) = call.no_stop_at_a_pause() {
                        eprintln!("pai-call: {why}");
                    }
                    // The other reading's words change nothing in it.
                    let better = line.again == Some(ReadAgain::Better);
                    if line.r#final && better != call.goes_by_better(&line.line) {
                        return true;
                    }
                    if line.r#final && better {
                        over.retain(|one: &HearingLine| !(one.r#final && one.line == line.line));
                    }
                    if line.r#final
                        && let Some((mind, _)) = answering
                        && let Some(told) = as_judged(bus, &line, &own, now_us)
                    {
                        mind.heard_so(&line.line, told);
                    }
                    // Why a near hearing called or didn't: how its words open, by
                    // kind, never which words (hear-m2, #12464, 24 Dec: 0.899 and
                    // 0.843 didn't, and nothing told why).
                    if line.r#final
                        && let Some(score) = call.nearly_named(&line.line)
                    {
                        eprintln!(
                            "pai-call: line {} nearly had its name ({score:.3}), and opens with {}",
                            line.line,
                            opens_with(line.words.as_deref().unwrap_or_default())
                        );
                    }
                    // Whether the words came, and lifted the pause: on the test lamp
                    // they didn't in 7 of 7 lines with the name (hear-m2, #12464,
                    // 24 Dec). How many words, never which.
                    if let Some(stood) = before {
                        let stands = call.stop_stands(&line.line) == Some(true);
                        let words = line.words.as_deref().unwrap_or_default();
                        eprintln!(
                            "pai-call: line {} is over with {} words, a stop heard in it: {}",
                            line.line,
                            words.split_whitespace().count(),
                            match (stood, stands) {
                                (_, true) => "it stands",
                                (true, false) => "the words took it back",
                                (false, false) => "taken back before them",
                            }
                        );
                    }
                    over.push(line);
                    true
                }
                _ => false,
            }
        });
        // The hands first and the gate's stops after them: it asks its stop as a hand arrives, so the one
        // for a hand let go by now is there to read.
        let mut taps = Vec::new();
        any |= take(&mut touches, &mut counts, |message| {
            match message.parse::<TouchEvent>() {
                Ok(touch) => {
                    taps.extend(Some(touch).filter(a_tap));
                    true
                }
                Err(_) => false,
            }
        });
        any |= take(&mut asked_stops, &mut counts, |message| {
            if let Some(stop) = GateStop::read(message) {
                call.gate_stopped(stop.said());
            }
            true
        });
        for tap in taps {
            let (began_us, now_us) = (tap.began_us, clock_now());
            let released_us = tap.released_us.unwrap_or(tap.observed_us);
            let calls = match tap.source {
                TouchSource::Primary => call.pressed(began_us, released_us, now_us),
                _ => call.tapped(began_us, released_us, now_us),
            };
            if !calls {
                eprintln!(
                    "pai-call: a tap that stopped the lamp's speech, or read too late, is no call"
                );
            }
        }
        for answer in answers.try_iter() {
            any = true;
            match answer {
                Told::ToWhom {
                    line,
                    until_us,
                    answer,
                    to,
                    better,
                } => {
                    // Said of words that have given way to better ones.
                    if until_us.is_none() && !call.still_asks(&line, Question::Whom { better }) {
                        continue;
                    }
                    let mind = asking.and_then(|asking| asking.talk.as_ref());
                    let others = to.is_some_and(for_me::To::for_others);
                    let said_to = to.and_then(for_me::To::said_to);
                    if let Some(until_us) = until_us {
                        // The late verdict of a discarded pause must not replace
                        // the final verdict in the guest's history either.
                        if !call.judged_pause(&line, until_us, answer, said_to) {
                            continue;
                        }
                        // For somebody else nothing more is asked, so this alone tells that the service is there.
                        if to.is_some_and(|to| !to.for_lamp()) && until_us >= reach.0 {
                            reach = (until_us, true);
                        }
                        let now_us = clock_now();
                        let held = call.is_nobodys(&line, until_us, now_us);
                        let news = call.to_others(&line, until_us, others, now_us);
                        if let Some(said) = news.or(held) {
                            tell_pause(&mut pauses, asking, &said, now_us);
                        }
                        if answer == Answer::NotForIt
                            && let Some(mind) = mind
                        {
                            mind.drop_begun(&line, "not_called");
                        }
                    } else {
                        call.judged_line(&line, answer, said_to);
                        settled.judged_anew(&line, (answer, said_to), answering);
                    }
                    if let Some((asking, mind)) = asking.zip(mind)
                        && !mind.has_a_talk_begun(&line)
                        && let Some(over) = call.over_with_a_yes(&line)
                        && let Some(yes) = call.if_for_me(&line, clock_now())
                        && let Some(talk) = aloud::line_of(as_seen(bus, over.clone()), &yes)
                    {
                        mind.begin(talk, &asking.runtime);
                    }
                    if let Some((mind, to)) = mind.zip(to) {
                        mind.was_said_to(&line, to);
                    }
                }
                Told::Taken { line, question } => {
                    questions.taken(&line, question);
                    call.taken(&line, question);
                }
                Told::SoFar {
                    line,
                    number,
                    for_it,
                } => {
                    if call.still_asks(&line, Question::SoFar(number)) {
                        call.answered_so_far(&line, for_it, clock_now());
                    }
                }
                Told::Theirs {
                    line,
                    until_us,
                    said,
                } => {
                    // It says nothing of the next pause, somebody else's perhaps.
                    let now_us = clock_now();
                    let said = beside_others.answered(&line, until_us, said);
                    let said = whose(line, until_us, said, now_us);
                    let _ = pauses.publish_json(now_us, &said);
                }
                Told::Word {
                    word_us,
                    answer,
                    first: true,
                } => call.first_judged(word_us, answer, clock_now()),
                Told::Word {
                    word_us, answer, ..
                } => call.word_judged(word_us, answer, clock_now()),
                Told::Finished {
                    line,
                    until_us,
                    quiet,
                    finished,
                    others_follow,
                    done,
                    in_reach,
                } => {
                    // What a later question has shown isn't undone by an earlier one's.
                    let asked_us = until_us + quiet.as_micros() as u64;
                    if asked_us >= reach.0 {
                        reach = (asked_us, in_reach);
                    }
                    let now_us = clock_now();
                    // Said of a pause they have spoken on after: it stays true of the words until then.
                    if others_follow && let Some(news) = call.were_others(&line, until_us, now_us) {
                        if let Some(said) = news {
                            let _ = pauses.publish_json(now_us, &said);
                        }
                        continue;
                    }
                    if let Some(asked) = done {
                        call.done_with(&asked, until_us);
                    }
                    let said = call.finished(&line, until_us, quiet, finished, now_us);
                    if let Some(mut said) = said {
                        said.others_follow = others_follow
                            && said.finished == Finished::No
                            && call.others_follow(&line, until_us);
                        let _ = pauses.publish_json(now_us, &said);
                    }
                }
            }
        }
        let now_us = clock_now();
        any |= take(&mut read_words, &mut counts, |message| {
            match message.parse::<HearingWord>() {
                Ok(mut word) if word.check().is_ok() => {
                    let quick = passed_over.take_if(|quick| quick.word_us == word.word_us);
                    // The better reader couldn't read it, so the quick one's words stand for its own; not for the name's, which it
                    // often writes as "Wait".
                    let stands_in = word.words_unknown && !call.is_the_name(word.word_us);
                    if let Some(quick) = quick.filter(|_| stands_in) {
                        word = HearingWord {
                            first: false,
                            ..quick
                        };
                    }
                    let asks = if word.first {
                        call.first_read(&word)
                    } else {
                        call.word_read(&word, now_us)
                    };
                    let saying = own.between(word.from_us, word.until_us);
                    let noticed = call.noticed(word.from_us, word.until_us);
                    // Over its own voice the quick reader writes "Is it waiting?" for words of the lamp's. Where the ears
                    // noticed nobody, that alone ends no talk: the better reading, which follows, tells.
                    if word.first && !noticed && saying.is_some() {
                        passed_over = asks.then_some(word);
                    } else if asks {
                        let asked = asking.is_some_and(|asking| {
                            asking.ask_word(bus, &word, (saying, noticed), now_us, &questions)
                        });
                        if !asked && !word.first {
                            call.word_judged(word.word_us, Answer::NobodyKnows, now_us);
                        }
                    }
                    true
                }
                _ => false,
            }
        });
        // Read after the stop words, what stands around them and the lines, whose own word on them goes first.
        any |= take(&mut heard, &mut counts, |message| {
            match message.parse::<HearingHeard>() {
                Ok(heard) if heard.check().is_ok() => {
                    // The lines it had open are lost with the program that began again.
                    if message.publisher_restarted {
                        let open = heard.line.as_ref().map(|line| line.id.as_str());
                        call.nobody_listens(open, now_us);
                        call.lines_lost(open, now_us);
                    }
                    if let Some(line) = &heard.line {
                        call.turn(&line.id, TurnState::Speaking, line.start_us);
                    }
                    call.listened(heard.until_us);
                    heard_to = Some((heard.line.map(|line| line.start_us), heard.until_us));
                    listens = true;
                    true
                }
                _ => false,
            }
        });
        for (id, start_us) in heard_to.map_or_else(Vec::new, |(line, at)| call.never_told(line, at))
        {
            eprintln!(
                "pai-call: line {id} was told whole and its end didn't come: taken as one nobody could read"
            );
            let line = never_read(id, start_us);
            call.words_in(&line, now_us, |_| None);
            over.push(line);
        }
        if heard.source_gone() {
            heard_to = None;
            call.nobody_listens(None, now_us);
            if std::mem::take(&mut listens) {
                call.lines_lost(None, now_us);
            }
        }
        any |= take(&mut holds, &mut counts, |message| {
            match message.parse::<GateHold>() {
                Ok(hold) if hold.check().is_ok() => {
                    held_for = hold.word_us;
                    true
                }
                _ => false,
            }
        });
        call.held_for(held_for, now_us);
        let verdicts = call.take_for_talk(now_us, |id| {
            asking.is_some_and(|ask| ask.talk.is_some())
                && over.iter().any(|line| {
                    line.r#final
                        && line.line == id
                        && line.words.as_deref().and_then(super::address).is_some()
                })
        });
        questions.close(&mut call, reach.1, now_us);
        for line in call.whose_words_to_ask() {
            if let Some(said) = beside_others.known(&line) {
                let until_us = line.until_us.unwrap_or(now_us);
                let _ = pauses.publish_json(now_us, &whose(line.line, until_us, Ok(said), now_us));
                continue;
            }
            if !asking.is_some_and(|asking| asking.ask_whose_words(&line, &questions)) {
                let nobody = Err(NoAnswer("nobody to ask".into()));
                let until_us = line.until_us.unwrap_or(now_us);
                let _ = pauses.publish_json(now_us, &whose(line.line, until_us, nobody, now_us));
            }
        }
        for line in call.so_far_to_ask() {
            let line = as_seen(bus, line);
            let (from_us, until_us) = said_from(&line, now_us);
            let told_with = (call.sounds(&line.line), own.between(from_us, until_us));
            let of = (&line, call.so_far_number(&line.line));
            let asked = asking
                .is_some_and(|asking| asking.ask_so_far(bus, of, now_us, &questions, told_with));
            if !asked {
                call.answered_so_far(&line.line, None, now_us);
            }
        }
        if call.is_to_ask() {
            let room = room_now(bus);
            let none = (room.as_ref()).is_some_and(|world| !world.state.conversation_open);
            call.no_talk_is_open(none);
            // Without the line itself: a line of the talk keeps it open for as long as it is said, and here the talk would keep the line. Two
            // who talked on behind an answer had held both for 49 s in place of 15 (#13165, 29 Dec).
            let turn = room.and_then(|world| world.turn);
            call.a_talk_is_open(turn.is_some_and(|turn| turn.talk_without_it));
        }
        for pause in call.pauses_to_ask() {
            let (line, until_us) = (&as_seen(bus, pause.line.clone()), pause.until_us);
            // By its end it is known then, and nobody waits for it.
            ask_if_it_is_the_rest(asking, answering, line);
            let sounds = call.sounds(&line.line);
            let (from_us, to_us) = said_from(line, now_us);
            let saying = own.between(from_us, to_us);
            let asks = |with: &dyn Fn(&Asking) -> bool| asking.is_some_and(with);
            // The answer is begun beside the questions, once for each pause; of a line that is hardly the lamp's, once it is.
            let talk = (call.if_for_me(&line.line, now_us))
                .filter(|_| pause.first || pause.begins)
                .and_then(|yes| aloud::line_of(line.clone(), &yes));
            let asked_whom = !pause.to_whom
                || asking.is_some_and(|asking| {
                    let beside = Beside {
                        sounds,
                        saying,
                        asking: own.asks_between(from_us, to_us),
                        own: &own,
                        read_and_ended_us: call.read_and_ended_us(&line.line),
                        better: false,
                    };
                    let Some(room) =
                        asking.ask(bus, line, now_us, &questions, talk.clone(), beside)
                    else {
                        return false;
                    };
                    if let Some(known) = call.lines.iter_mut().find(|known| known.id == line.line)
                        && let Some(then) = known.pause.as_mut()
                    {
                        then.room = Some(room);
                    }
                    true
                });
            if !asked_whom {
                call.answered_at_a_pause(&line.line, until_us, Answer::NobodyKnows);
            } else if let Some((asking, talk)) = asking.zip(talk).filter(|_| pause.begins)
                && let Some(mind) = &asking.talk
            {
                mind.begin(talk, &asking.runtime);
            }
            if pause.waits {
                // The line is held for the answer all the same, by a service that is there.
                if asked_whom
                    && !reach.1
                    && let Some(said) = call.no_answer_yet(&line.line, until_us, now_us)
                {
                    let _ = pauses.publish_json(now_us, &said);
                }
                continue;
            }
            if pause.finished {
                let quiet = Duration::from_micros(now_us.saturating_sub(until_us));
                let said = call.finished(&line.line, until_us, quiet, Finished::Yes, now_us);
                if let Some(said) = said {
                    eprintln!(
                        "pai-call: line {}: no new word, finished as before",
                        line.line
                    );
                    let _ = pauses.publish_json(now_us, &said);
                }
                continue;
            }
            let asked = asks(&|asking| asking.ask_if_finished(bus, &pause, now_us, &questions));
            // The voice waits for what is said of a pause. A model that gave no answer the last time
            // is asked all the same, and what it says still counts.
            let said = if !asked {
                let (quiet, nobody) = (Duration::ZERO, Finished::NotKnown);
                call.finished(&line.line, until_us, quiet, nobody, now_us)
            } else if !reach.1 || pause.unanswered {
                call.no_answer_yet(&line.line, until_us, now_us)
            } else {
                None
            };
            if let Some(said) = said {
                eprintln!("pai-call: line {}: no answer at a pause", line.line);
                let _ = pauses.publish_json(now_us, &said);
            }
        }
        // That the line is the lamp's can be known only after that others follow in it.
        for said in call.follow_now(now_us) {
            let _ = pauses.publish_json(now_us, &said);
        }
        // A model that takes a moment cuts nobody off (contract 0.377), and one that isn't there holds nobody.
        for asked in call.being_asked(now_us) {
            let _ = pauses.publish_json(now_us, &asked);
        }
        // An answer begun at that pause gives way to one for the better words.
        for line in call.read_better() {
            let talk = (call.if_for_me(&line.line, now_us))
                .filter(|_| call.may_be_meant(&line.line))
                .and_then(|yes| aloud::line_of(line.clone(), &yes));
            if let Some((asking, talk)) = asking.zip(talk)
                && let Some(mind) = &asking.talk
            {
                mind.begin(talk, &asking.runtime);
            }
        }
        for id in call.to_ask() {
            // One asked about at its pause that got no answer was over in an earlier look.
            let line = (over.iter().find(|line| line.r#final && line.line == id))
                .or_else(|| call.as_it_was_over(&id))
                .map(|line| as_seen(bus, line.clone()));
            let line = line.as_ref();
            let talk = line
                .zip(call.if_for_me(&id, now_us))
                .and_then(|(line, yes)| aloud::line_of(line.clone(), &yes));
            let (sounds, better) = (call.sounds(&id), call.goes_by_better(&id));
            let read_and_ended_us = call.read_and_ended_us(&id);
            let asked = asking.zip(line).filter(|(asking, line)| {
                let (from_us, until_us) = said_from(line, now_us);
                let beside = Beside {
                    sounds,
                    saying: own.between(from_us, until_us),
                    asking: own.asks_between(from_us, until_us),
                    own: &own,
                    read_and_ended_us,
                    better,
                };
                asking
                    .ask(bus, line, now_us, &questions, talk.clone(), beside)
                    .is_some()
            });
            if let Some((asking, _)) = asked {
                // A fresh judgment needn't cost the reply too. A settled no
                // drops it, and first_of checks who spoke and what changed
                // before a settled yes can use it.
                // Begun at its pause, as the lamp's by then, it is begun anew where they said more.
                if let Some((mind, talk)) = asking.talk.as_ref().zip(talk)
                    && let begun = mind.has_a_talk_begun(&id)
                    && (begun || call.may_be_meant(&id))
                    && !(begun && keep_begun.contains(&id))
                {
                    mind.begin(talk, &asking.runtime);
                }
            } else {
                eprintln!("pai-call: line {id}: nobody could be asked whom it was said to");
                call.answered(&id, Answer::NobodyKnows);
            }
        }
        // Before anybody has judged whom it was for: an answer owed to somebody else waits for that no longer.
        for line in over.iter().filter(|line| line.r#final) {
            ask_if_it_is_the_rest(asking, answering, line);
            tell_what_it_leaves(&mut pauses, answering, line, now_us);
        }
        settled.coming.retain(|(line, _)| call.knows(&line.line));
        settled.early.retain(|read| call.knows(&read.line));
        settled.writers_gone(bus, &mut call, answering);
        over.clear();
        for had in settled.had.drain(..) {
            let _ = out.publish_json(now_us, &had);
        }
        let mut read_early = Vec::new();
        for mut verdict in verdicts {
            if verdict.check().is_err() {
                continue;
            }
            verdict.care = verdict.settled
                && answering.is_some_and(|(mind, _)| aloud::is_care(mind, &verdict.line));
            // Before the verdict itself, so whoever speaks beside the line is silent as it hears of the call.
            if verdict.called.open
                && let Some(said) = call.called_after_all(&verdict.line, now_us)
            {
                tell_pause(&mut pauses, asking, &said, now_us);
            }
            if verdict.settled {
                settled.verdicts.retain(|(of, _)| call.knows(&of.line));
                settled.verdicts.push((verdict.clone(), false));
                let of = |read: &mut MindHearRequest| read.line == verdict.line;
                read_early.extend(settled.early.extract_if(.., of));
            }
            // Each line once, by its settled verdict.
            if verdict.settled && verdict.called.open {
                counts.called += 1;
            } else if verdict.settled {
                counts.not_called += 1;
            }
            let judged = match (verdict.kind, verdict.called.why) {
                (Some(kind @ (CallKind::Stop | CallKind::Pause)), _) => format!("asked: {kind:?}"),
                (_, Some(why)) => format!("called by {why:?}"),
                (_, None) => "not called".to_owned(),
            };
            let best = verdict
                .score
                .map_or_else(|| "none".to_owned(), |score| format!("{score:.3}"));
            eprintln!(
                "pai-call: line {} {}{judged} after {} ms (best hearing {best})",
                if verdict.line.is_empty() {
                    "not begun yet:"
                } else {
                    &verdict.line
                },
                if verdict.settled { "settled: " } else { "" },
                verdict.waited_ms
            );
            // Only a word the model was asked about can be rewritten.
            // A clear greeting needs no correction, even when its name
            // was confirmed on the wire.
            if verdict.settled
                && matches!(
                    verdict.called.why,
                    Some(pai_msgs::CalledWhy::ForMe | pai_msgs::CalledWhy::Name)
                )
                && let Some(mind) = asking.and_then(|asking| asking.talk.as_ref())
                && call
                    .lines
                    .iter()
                    .any(|line| line.id == verdict.line && line.answer == Some(Answer::ByName))
            {
                mind.called_by_name(&verdict.line);
            }
            // Once more, as another answer may be under way by now: read before the verdict, which would end that one.
            if verdict.settled
                && verdict.called.open
                && let Some((mind, _)) = answering
                && let Some(line) = mind.line_heard(&verdict.line)
            {
                tell_what_it_leaves(&mut pauses, answering, &line, now_us);
            }
            let _ = out.publish_json(now_us, &verdict);
        }
        for read in read_early {
            settled.read_again(read, answering);
        }
        // After the verdicts, so whoever reads that a word is known has read that it was a stop.
        let settled_now = StopSettled {
            until_us: call.settled_us(),
        };
        let every_us = StopSettled::EVERY.as_micros() as u64;
        if (known_said.as_ref())
            .is_none_or(|(was, at)| *was != settled_now || now_us.saturating_sub(*at) >= every_us)
        {
            let _ = known.publish_json(now_us, &settled_now);
            known_said = Some((settled_now, now_us));
        }
        let open_now = CallOpen {
            open: call.open(now_us),
        };
        let every_us = CallOpen::EVERY.as_micros() as u64;
        if (open_said.as_ref())
            .is_none_or(|(was, at)| *was != open_now || now_us.saturating_sub(*at) >= every_us)
        {
            let _ = opens.publish_json(now_us, &open_now);
            open_said = Some((open_now, now_us));
        }
        if said_at.is_none_or(|at| now_us.saturating_sub(at) >= DIAGNOSTIC_US) {
            let trouble = counts.unreadable + counts.failing;
            let diagnostic = if trouble > trouble_said {
                Diagnostic::new(Level::Warn, HEALTH_NAME, "a message could not be read")
            } else {
                Diagnostic::ok(HEALTH_NAME)
            }
            .with("received", counts.received)
            .with("unreadable", counts.unreadable)
            .with("failing", counts.failing)
            .with("called", counts.called)
            .with("not_called", counts.not_called)
            .with("waiting", call.waiting() as u64);
            trouble_said = trouble;
            let _ = diagnostics.publish_json(now_us, &diagnostic);
            said_at = Some(now_us);
        }
        if !any {
            thread::sleep(REST);
        }
    }
    // Stopped on purpose: pai-health forgets the part rather than count its
    // silence as a part that stopped working.
    let _ = diagnostics.publish_json(clock_now(), &Diagnostic::stopping(HEALTH_NAME));
    eprintln!("pai-call: stopped on purpose");
    Ok(())
}

#[cfg(test)]
mod tests;
