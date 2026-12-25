//! A spoken line's round 1, kept past a cut (#9697, lamp-dbda on 11 Dec: in
//! an office of people talking, 55 of 165 answers written were never played,
//! 37 of them cut by a newer line with no words).
//!
//! A newer line's sound takes the turn before anyone knows it has words, and
//! the older line's words are carried to it (`cut_short`). When it has none
//! (room sound), it answers the carried words in its place; before, with a
//! chat round of its own, which the next sound in a busy room cut again. Now
//! a spoken line's round 1 runs in a task of its own, every event kept
//! ([`start`]), and the line's own answer reads it back. A cut doesn't stop
//! it: the held line answering the words in its place takes it as its
//! [`Prepared`] round ([`take_for`]), which `answer` keeps only where it fits
//! ([`Prepared::misfit`]: the same words, conversation and notes), and asks
//! again otherwise, as before.
//!
//! One is kept at a time: a newer one stops the older. Never taken once it
//! asked a function (the cut turn may have run it), nor past [`KEPT_FOR`].
//! Let go with the words it answers: a Stop, a forget, the words let go.

use super::{ChatEvent, Message, Prepared, Shared, net};
use futures_util::{StreamExt, stream::BoxStream};
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{
    sync::{mpsc, watch},
    task::{AbortHandle, JoinHandle},
};

/// The longest a kept round may stand for a line that answers its words in
/// their place: the window a line begun after the lamp's words is let out in
/// ([`crate::follows_on::WITHIN_US`], 20 s).
pub(super) const KEPT_FOR: Duration = Duration::from_secs(20);

/// What round 1 is asked with, known before it is asked: the words and the
/// notes beside them, as a [`Prepared`] round keeps them, and the memory
/// scope it is asked in.
pub(super) struct Begun {
    pub(super) words: String,
    pub(super) notes: Vec<String>,
    pub(super) scope: Scope,
}

/// Whose memory scope a round is asked in: the person its lease is for (none:
/// the room's) and whether it is read as carried. A kept round stands only
/// for a line answering its words in the same scope (#9697, the PM's
/// c7627661409 point 3: a known face at the desk, the main case), so no
/// person's memory ever reaches another person's or the room's line. Only
/// the person and the carried read are compared here: a held, sticky or
/// eyes-held scope differs in its context, and [`Prepared::misfit`]'s
/// "conversation changed" (the same base messages) is the second guard for
/// those (Reviewer-lead's P3 on #10315).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Scope {
    person: Option<String>,
    carried: bool,
}

impl Scope {
    pub(super) fn of(lease: Option<&crate::memory_scope::ScopeLease>) -> Self {
        Self {
            person: lease
                .and_then(crate::memory_scope::ScopeLease::scope)
                .and_then(|snapshot| snapshot.person().map(str::to_owned)),
            carried: lease.is_some_and(crate::memory_scope::ScopeLease::reads_carried),
        }
    }
}

/// A round's events as they came, and how many with whether it has ended.
struct RoundLog {
    events: Mutex<Vec<net::Result<ChatEvent>>>,
    state: watch::Sender<(usize, bool)>,
}

impl RoundLog {
    fn new() -> Self {
        Self {
            events: Mutex::new(Vec::new()),
            state: watch::Sender::new((0, false)),
        }
    }

    fn event(&self, at: usize) -> Option<net::Result<ChatEvent>> {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(at)
            .cloned()
    }

    /// Whether the round is over with no more words than its first `heard`
    /// characters, spaces left out.
    fn ends_by(&self, heard: usize) -> bool {
        let written: usize = self
            .events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|event| match event {
                Ok(ChatEvent::Text(text)) => text.chars().filter(|c| !c.is_whitespace()).count(),
                _ => 0,
            })
            .sum();
        self.state.borrow().1 && written <= heard
    }

    /// Whether any words of it were written.
    fn worded(&self) -> bool {
        self.events
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|event| matches!(event, Ok(ChatEvent::Text(text)) if !text.trim().is_empty()))
    }

    /// Whether it is over with no words: nobody could have heard any.
    fn wordless(&self) -> bool {
        self.state.borrow().1 && !self.worded()
    }

    fn end(&self) {
        let count = self.events.lock().unwrap_or_else(|e| e.into_inner()).len();
        self.state.send_replace((count, true));
    }
}

/// Round 1 of `request`, kept ([`Shared::kept_round`]).
pub(super) struct KeptRound {
    request: u64,
    words: String,
    notes: Vec<String>,
    scope: Scope,
    messages: Vec<Message>,
    at: Instant,
    log: Arc<RoundLog>,
    task: Option<JoinHandle<()>>,
    /// Set when its line is cut ([`cut`]): from then its line's own reader
    /// dropping no longer stops it.
    cut: Arc<AtomicBool>,
    /// Whether it was asked with the cold-start hand-over
    /// (`second_provider::cold_start_example`).
    example: bool,
}

impl Drop for KeptRound {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        // A reader still waiting ends with what came, as a round whose
        // stream ended.
        self.log.end();
    }
}

/// What a replay holds: the round itself, when no one else does, or, for
/// its line's own answer, what stops it when that answer lets it go before
/// its line was cut: as a round
/// asked in the answer's own task stopped.
enum Guard {
    /// Held only to be dropped with the stream.
    Round { _round: KeptRound },
    /// The same, for a kept answer of the agent's.
    Answer { _answer: KeptAnswer },
    Own {
        abort: AbortHandle,
        cut: Arc<AtomicBool>,
    },
    /// [`Guard::Own`], for a kept answer of the agent's: its line stopped
    /// reading it before any cut (the turn held it back after a camera
    /// revoke, or its speech failed), so it is marked `stopped`, never to be
    /// said in a later line's place, and its log ends, so no reader of it
    /// waits on a stopped task (Scholes's P2-b on #12151).
    OwnAnswer {
        abort: AbortHandle,
        cut: Arc<AtomicBool>,
        stopped: Arc<AtomicBool>,
        log: Arc<RoundLog>,
    },
}

impl Drop for Guard {
    fn drop(&mut self) {
        match self {
            Guard::Own { abort, cut } if !cut.load(Ordering::Acquire) => abort.abort(),
            Guard::OwnAnswer {
                abort,
                cut,
                stopped,
                log,
            } if !cut.load(Ordering::Acquire) => {
                stopped.store(true, Ordering::Release);
                abort.abort();
                log.end();
            }
            _ => {}
        }
    }
}

/// Round 1 of spoken `request`, asked with `messages` (`begun`'s words and
/// notes beside the turn's system message and history) as `chat`: kept in
/// [`Shared::kept_round`], in place of any kept before, and read back for
/// the line's own answer. The stage clocks (`wire`) are taken as it is read
/// in its own task, as the answer's own reading would take them. `example`:
/// whether `chat` was asked with the cold-start hand-over
/// (`second_provider::cold_start_example`), kept for a line that takes the
/// round in its place ([`take_for`]).
pub(super) fn start(
    shared: &Shared,
    request: u64,
    begun: Begun,
    messages: Vec<Message>,
    wire: Option<&super::stage_clocks::Wire>,
    chat: BoxStream<'static, net::Result<ChatEvent>>,
    example: bool,
) -> BoxStream<'static, net::Result<ChatEvent>> {
    let chat = super::stage_clocks::Wire::observing(wire, chat);
    let log = Arc::new(RoundLog::new());
    let writer = Arc::clone(&log);
    let task = tokio::spawn(drain(chat, writer));
    let abort = task.abort_handle();
    let cut = Arc::new(AtomicBool::new(false));
    let kept = KeptRound {
        request,
        words: begun.words,
        notes: begun.notes,
        scope: begun.scope,
        messages,
        at: Instant::now(),
        log: Arc::clone(&log),
        task: Some(task),
        cut: Arc::clone(&cut),
        example,
    };
    match shared.kept_round.lock() {
        Ok(mut slot) => {
            // The older one, dropped here, stops.
            *slot = Some(kept);
            replay(log, Some(Guard::Own { abort, cut }))
        }
        // Not kept: the line's own answer holds it, as before a cut could.
        Err(_) => replay(log, Some(Guard::Round { _round: kept })),
    }
}

/// The round's events into its log, as they come, until its Done or an error:
/// the round is over there, as the answer reading it stops there. Read on, the
/// stream (and its connection) would be held until the next round replaced it,
/// and a worker's stop waited on it (#9697, the host repro on 12 Dec: "second
/// worker did not stop within 300 ms").
async fn drain(mut chat: BoxStream<'static, net::Result<ChatEvent>>, writer: Arc<RoundLog>) {
    while let Some(event) = chat.next().await {
        let last = matches!(event, Ok(ChatEvent::Done) | Err(_));
        let count = {
            let mut events = writer.events.lock().unwrap_or_else(|e| e.into_inner());
            events.push(event);
            events.len()
        };
        writer.state.send_replace((count, false));
        if last {
            break;
        }
    }
    writer.end();
}

/// `request`'s line was cut: its kept round goes on past its own answer.
pub(super) fn cut(shared: &Shared, request: u64) {
    if let Ok(slot) = shared.kept_round.lock()
        && let Some(kept) = slot.as_ref().filter(|kept| kept.request == request)
    {
        kept.cut.store(true, Ordering::Release);
    }
}

/// The kept round's events from the first, as they come; `guard` goes with
/// the stream, so dropping it stops the round when it is the stream's own.
fn replay(log: Arc<RoundLog>, guard: Option<Guard>) -> BoxStream<'static, net::Result<ChatEvent>> {
    let state = log.state.subscribe();
    futures_util::stream::unfold(
        (log, state, 0usize, guard),
        |(log, mut state, at, guard)| async move {
            loop {
                if let Some(event) = log.event(at) {
                    return Some((event, (log, state, at + 1, guard)));
                }
                let (count, ended) = *state.borrow_and_update();
                if at < count {
                    continue;
                }
                if ended || state.changed().await.is_err() {
                    // The last events may have come in between.
                    return log
                        .event(at)
                        .map(|event| (event, (log, state, at + 1, guard)));
                }
            }
        },
    )
    .boxed()
}

/// Whether `event` asks a function, or names one about to be asked.
fn calls(event: &net::Result<ChatEvent>) -> bool {
    matches!(event, Ok(ChatEvent::ToolCalls(_) | ChatEvent::Calling(_)))
}

/// The kept round of `request`, taken as a [`Prepared`] round for the line
/// that answers its words in their place, in `scope`: `Err` with why when
/// there is none for it, it was asked in another scope, it asked a function,
/// or it was begun past [`KEPT_FOR`] ago.
pub(super) fn take_for(
    shared: &Shared,
    request: u64,
    scope: &Scope,
) -> Result<Prepared, &'static str> {
    let kept = shared
        .kept_round
        .lock()
        .ok()
        .and_then(|mut slot| slot.take_if(|kept| kept.request == request))
        .ok_or("none was kept for them")?;
    if kept.scope != *scope {
        return Err("it was asked in another memory scope");
    }
    if kept.at.elapsed() > KEPT_FOR {
        return Err("it was begun too long ago");
    }
    if kept
        .log
        .events
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(calls)
    {
        return Err("it asked a function");
    }
    let (words, notes, messages, at, example) = (
        kept.words.clone(),
        kept.notes.clone(),
        kept.messages.clone(),
        kept.at,
        kept.example,
    );
    let (sent, events) = mpsc::unbounded_channel();
    let log = Arc::clone(&kept.log);
    // The forwarder holds the round: dropping the Prepared stops both.
    let task = tokio::spawn(async move {
        let mut round = replay(log, Some(Guard::Round { _round: kept }));
        while let Some(event) = round.next().await {
            if sent.send(event).is_err() {
                break;
            }
        }
    });
    Ok(Prepared {
        words,
        exact_user_text: false,
        notes,
        remembered: None,
        messages,
        events,
        wire: None,
        at,
        task: Some(task),
        in_place: true,
        example,
    })
}

/// Lets the kept round go, with the words it answers, and the agent's
/// answer kept past a cut ([`KeptAnswer`]): a stop, a forget, or the words
/// let go.
pub(super) fn let_go(shared: &Shared) {
    if let Ok(mut slot) = shared.kept_round.lock() {
        slot.take();
    }
    if let Ok(mut slot) = shared.kept_answer.lock() {
        slot.take();
    }
    if let Ok(mut said) = shared.kept_said.lock() {
        said.take();
    }
}

/// The agent's answer to a spoken line, read on past a newer line's start
/// (the main test lamp, 21 Dec 09:50 to 10:40: of 74 calls, 11 answers
/// were dropped before a sound for a next line of room sound with no
/// words, and 4 more before the mind had them). A newer line's sound takes
/// the turn before anyone knows it has words, and dropping the turn hung up
/// on the agent, which wrote its answer into a closed line. Now the answer
/// is read in a task of its own ([`start_answer`]), every event kept, and
/// the line's own playback reads it back. A newer line's start marks it cut
/// ([`answer_cut`]): from then the turn's end no longer stops it. When that
/// line ends with no words and no sound of the answer was heard, it says the
/// answer in its place ([`take_answer`]). A line with words lets it go, as
/// barge-in is built: its own answer replaces it.
///
/// One is kept at a time: a newer one stops the older, and so the agent
/// hears the older one cut. Never taken past [`KEPT_FOR`], by any line but
/// the very next one (or the line that next one went on into), or once any
/// of it was heard. The agent already did
/// what the answer says it did, so its words are said, never asked again.
/// [`take_answer`]'s why when no answer was kept for an older line: the
/// common case, not worth a journal line.
pub(super) const NONE_KEPT: &str = "none was kept";

pub(super) struct KeptAnswer {
    request: u64,
    /// The line that may say it in its place: the one just after its own,
    /// or one that went on from that line's sound or words
    /// ([`answer_goes_on`]).
    sayer: u64,
    at: Instant,
    log: Arc<RoundLog>,
    task: Option<JoinHandle<()>>,
    /// Set when a newer line began ([`answer_cut`]).
    cut: Arc<AtomicBool>,
    /// The turn saying it: its own line's, or the line's it was said in the
    /// place of ([`SaidInPlace`]).
    playing: u64,
    /// Set once any of its sound was handed on. Handed on is not heard: cut,
    /// it waits for the count of what was played ([`answer_counted`]).
    sounded: Arc<AtomicBool>,
    /// Set when its own line stopped reading it before any cut
    /// ([`Guard::OwnAnswer`]): the turn stopped short of it on purpose, or,
    /// written whole ([`Shared::words_whole`]), was done with it.
    stopped: Arc<AtomicBool>,
    /// How many of its characters, spaces left out, were heard in whole
    /// sentences when a line cut it in its middle ([`answer_counted`]): what
    /// comes after it is the agent's to say or not ([`cut_in_part`]).
    from: Option<usize>,
    /// The line that may say it hands it on, still unheard, to a newer one:
    /// it was asked while that line was open ([`ask_ahead`]), that line was
    /// ended for it ([`answer_ready`]), or it is for a line before its own too
    /// ([`start_answer`]).
    goes_on: bool,
    /// It is what comes after an answer `sayer` cut in its middle, asked while
    /// `sayer` had no words: over once `sayer` has some.
    rest: bool,
}

/// A kept answer to say in a line's place ([`take_answer`]).
pub(super) struct Kept {
    /// The line it answers.
    pub(super) of: u64,
    /// Its events from the first, as they come.
    pub(super) events: BoxStream<'static, net::Result<ChatEvent>>,
}

/// A kept answer being said in a later line's place ([`take_answer`]), and
/// that line. Kept here, not in the reader, so a newer line that cuts that
/// saying before a word of it was heard hands the answer on
/// ([`answer_cut`]); let go once the saying ends ([`said_done`]).
pub(super) struct SaidInPlace {
    by: u64,
    answer: KeptAnswer,
}

impl KeptAnswer {
    /// The line it answers.
    pub(super) fn request(&self) -> u64 {
        self.request
    }
}

impl Drop for KeptAnswer {
    fn drop(&mut self) {
        if let Some(task) = self.task.take() {
            task.abort();
        }
        self.log.end();
    }
}

/// The agent's answer to `request` (`chat`), kept in
/// [`Shared::kept_answer`] in place of any kept before, and read back for the
/// line's own playback, which sets `sounded` once any of its sound is handed
/// on. Not kept (a poisoned slot): the playback holds it, as before, and its
/// end stops it. `for_two`: it is told of a line before it whose answer nobody
/// heard, so, unheard itself, it is handed on and told of as that one was.
pub(super) fn start_answer(
    shared: &Shared,
    (request, for_two): (u64, bool),
    chat: BoxStream<'static, net::Result<ChatEvent>>,
    sounded: Arc<AtomicBool>,
) -> BoxStream<'static, net::Result<ChatEvent>> {
    let log = Arc::new(RoundLog::new());
    let task = tokio::spawn(drain(chat, Arc::clone(&log)));
    let abort = task.abort_handle();
    let cut = Arc::new(AtomicBool::new(false));
    let stopped = Arc::new(AtomicBool::new(false));
    let kept = KeptAnswer {
        request,
        sayer: request + 1,
        playing: request,
        at: Instant::now(),
        log: Arc::clone(&log),
        task: Some(task),
        cut: Arc::clone(&cut),
        sounded,
        stopped: Arc::clone(&stopped),
        from: None,
        goes_on: for_two,
        rest: false,
    };
    match shared.kept_answer.lock() {
        Ok(mut slot) => {
            // The older one, dropped here, stops. One never heard is told
            // in the journal: a newer line answered with its own words took
            // its place (barge-in, as built; the main test lamp, 22 Dec
            // 01:45: request 593's answer went so, and nothing said why).
            if let Some(older) = slot
                .as_ref()
                .filter(|older| older.request < request && !older.sounded.load(Ordering::Acquire))
            {
                eprintln!(
                    "pai-voice second: request {request}: request {}'s kept answer from the agent, none of it heard, is let go: this line is answered with its own",
                    older.request
                );
            }
            *slot = Some(kept);
            let guard = Guard::OwnAnswer {
                abort,
                cut,
                stopped,
                log: Arc::clone(&log),
            };
            replay(log, Some(guard))
        }
        Err(_) => replay(log, Some(Guard::Answer { _answer: kept })),
    }
}

/// The agent's answer to `of` (`chat`), asked while the newer line `sayer` is
/// still open: kept for that line to say, as one its start cut would be. `rest`
/// is one that goes on with what `sayer` cut.
pub(super) fn ask_ahead(
    shared: &Shared,
    (of, sayer): (u64, u64),
    rest: bool,
    chat: BoxStream<'static, net::Result<ChatEvent>>,
) {
    let log = Arc::new(RoundLog::new());
    let task = tokio::spawn(drain(chat, Arc::clone(&log)));
    if let Ok(mut slot) = shared.kept_answer.lock() {
        *slot = Some(KeptAnswer {
            request: of,
            sayer,
            at: Instant::now(),
            log,
            task: Some(task),
            cut: Arc::new(AtomicBool::new(true)),
            playing: of,
            sounded: Arc::default(),
            stopped: Arc::default(),
            from: None,
            goes_on: true,
            rest,
        });
    } else {
        task.abort();
    }
}

/// Whether `kept` may be said in `request`'s place, none of it heard.
fn may_be_said(shared: &Shared, kept: &KeptAnswer, request: u64) -> bool {
    kept.sayer == request
        && kept.cut.load(Ordering::Acquire)
        && !kept.sounded.load(Ordering::Acquire)
        && kept.from.is_none()
        && !stopped_short(shared, kept)
        && kept.at.elapsed() <= KEPT_FOR
}

/// The events of the kept answer `request` may say in its place, from the
/// first and as they come; it stays kept ([`take_answer`] says it).
pub(super) fn coming_answer(
    shared: &Shared,
    request: u64,
) -> Option<BoxStream<'static, net::Result<ChatEvent>>> {
    let slot = shared.kept_answer.lock().ok()?;
    let kept = slot
        .as_ref()
        .filter(|kept| may_be_said(shared, kept, request))?;
    Some(replay(Arc::clone(&kept.log), None))
}

/// The line just before `request` whose answer nobody heard, asked while
/// `request` was open or in its own turn: `request` had words, and is asked
/// itself. The agent is told so. An answer that was over with no words is
/// none, unless it was asked for `request`'s sake too; nor is the rest of an
/// answer: they heard that answer begin.
pub(super) fn unheard_ahead(shared: &Shared, request: u64) -> Option<u64> {
    let slot = shared.kept_answer.lock().ok()?;
    slot.as_ref()
        .filter(|kept| !kept.rest && may_be_said(shared, kept, request))
        .filter(|kept| kept.goes_on || !kept.log.wordless())
        .map(KeptAnswer::request)
}

/// The line whose answer is gone on with ([`ask_ahead`]'s `rest`), some of it
/// written and none heard: the agent's last words for it are these, so what was
/// heard of the ones before them is not counted in these.
pub(super) fn rest_unheard(shared: &Shared, request: u64) -> Option<u64> {
    let slot = shared.kept_answer.lock().ok()?;
    slot.as_ref()
        .filter(|kept| kept.rest && may_be_said(shared, kept, request) && kept.log.worded())
        .map(KeptAnswer::request)
}

/// `request`, a sound with no words so far, is ended for the answer it says in
/// its place. A newer sound before that answer is heard takes both over
/// ([`answer_cut`]).
pub(super) fn answer_ready(shared: &Shared, request: u64) {
    if let Ok(mut slot) = shared.kept_answer.lock()
        && let Some(kept) = slot.as_mut().filter(|kept| kept.sayer == request)
    {
        kept.goes_on = true;
    }
}

/// The longest a cut answer whose sound was handed on waits for the newer
/// line's Start, which says how much of it was played: the authority's change
/// can come before it, by one message.
const COUNT_WITHIN: Duration = Duration::from_secs(1);

/// The turns up to `through` are over: the kept answer of one of them goes on
/// past its own playback's end. One with sound handed on waits, at most
/// [`COUNT_WITHIN`], for the newer line's Start to say whether any of it was
/// heard ([`answer_counted`]); with none coming (a turn that ended with no
/// line after it), it is let go, and the agent hears its answer cut.
pub(super) fn answer_cut(shared: &Arc<Shared>, through: u64) {
    // A kept answer said in a line's place, cut by a newer line, is kept
    // again for that newer line under the same rule (the main test lamp,
    // 22 Dec 08:29: request 1005's answer, said in request 1006's place, was
    // cut before a sound by request 1007, of no words, and nothing more was
    // said).
    if let Some(said) = shared
        .kept_said
        .lock()
        .ok()
        .and_then(|mut said| said.take_if(|said| said.by <= through))
    {
        let sent = shared.said.lock().is_ok_and(|record| {
            record.0 == said.by && record.1.iter().any(|piece| piece.samples > 0)
        });
        let SaidInPlace { by, mut answer } = said;
        if let Ok(mut slot) = shared.kept_answer.lock()
            && slot.is_none()
        {
            answer.sayer = through + 1;
            answer.playing = by;
            answer.sounded = Arc::new(AtomicBool::new(sent));
            answer.from = None;
            *slot = Some(answer);
        }
    }
    let Ok(mut slot) = shared.kept_answer.lock() else {
        return;
    };
    let Some(kept) = slot.as_mut().filter(|kept| kept.playing <= through) else {
        return;
    };
    if kept.goes_on && kept.sayer <= through {
        kept.sayer = through + 1;
    }
    kept.cut.store(true, Ordering::Release);
    if !kept.sounded.load(Ordering::Acquire) {
        return;
    }
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        slot.take();
        return;
    };
    let (shared, playing) = (Arc::clone(shared), kept.playing);
    runtime.spawn(async move {
        tokio::time::sleep(COUNT_WITHIN).await;
        if let Ok(mut slot) = shared.kept_answer.lock() {
            slot.take_if(|kept| {
                kept.playing == playing
                    && kept.sounded.load(Ordering::Acquire)
                    && kept.from.is_none()
            });
        }
    });
}

/// `line` began, and `cut` says how much was played of the answer it cut. A
/// kept answer with sound handed on is let go now if a word of it was heard
/// (a person speaking over the lamp's answer), or if this line did not cut
/// it. With no word of it played, it was never heard: it stays, for this
/// line to say if it is not answered (the main test lamp, 23 Dec 11:32: a
/// story cut three times in 10 s by lines of no words, "0 of its answer's 4
/// words were played" each time, and never said). Heard in part and cut by a
/// line over the lamp's voice, not a stop's (`over_the_voice`), it stays too,
/// with how far it was heard: when that line ends with no words, the agent is
/// asked what is said now ([`cut_in_part`]; the main test lamp, 23 Dec 23:31
/// and 24 Dec 00:03: two stories cut so were never said on).
pub(super) fn answer_counted(
    shared: &Shared,
    line: u64,
    cut: Option<crate::said_as_heard::HeardOfCut>,
    over_the_voice: bool,
) {
    let Ok(mut slot) = shared.kept_answer.lock() else {
        return;
    };
    let Some(kept) = slot
        .as_mut()
        .filter(|kept| kept.request < line && kept.sounded.load(Ordering::Acquire))
    else {
        return;
    };
    // Counted already, at the start of the line that cut it, and handed on to
    // this one ([`rest_goes_on`]).
    if kept.from.is_some() && kept.sayer == line {
        return;
    }
    let unheard = cut.is_some_and(|cut| {
        cut.request == kept.playing
            && (cut.samples == 0
                || shared.said.lock().is_ok_and(|said| {
                    said.0 == cut.request
                        && crate::said_as_heard::heard(&said.1, cut.samples).is_empty()
                }))
    });
    if unheard {
        eprintln!(
            "pai-voice second: request {line}: request {}'s answer from the agent was cut before a word of it was heard: kept for this line",
            kept.request
        );
        kept.sounded = Arc::new(AtomicBool::new(false));
        return;
    }
    let heard = cut
        .filter(|cut| over_the_voice && cut.request == kept.playing)
        .and_then(|cut| {
            let said = shared.said.lock().ok()?;
            (said.0 == cut.request)
                .then(|| crate::said_as_heard::heard_to_the_cut(&said.1, cut.samples))
        });
    match heard {
        Some(heard) => {
            kept.from = Some(heard);
        }
        None => {
            slot.take();
        }
    }
}

/// Whose answer request `cut` was saying: the agent knows its answer by the
/// line it answered, not by a line it was said in the place of
/// ([`Shared::kept_in_place`]).
pub(super) fn answer_of(shared: &Shared, cut: u64) -> u64 {
    let in_place = shared.kept_in_place.lock().ok().and_then(|at| *at);
    in_place
        .filter(|(by, _)| *by == cut)
        .map_or(cut, |(_, of)| of)
}

/// A newer line, `to`, began going on from the line `from` (with its sound,
/// its name or its words): a kept answer that `from` may say in its place
/// is said by `to` instead (the main test lamp, 21 Dec 22:46: request 491's
/// answer was cut by 492, 309 ms of sound with no words, which went on into
/// 493 with the name heard in it, and 493 dropped the answer as not the line
/// just before). `from` is never judged on its own then, so the answer
/// passes along the pieces of one cut line, never to a line of its own.
pub(super) fn answer_goes_on(shared: &Shared, from: u64, to: u64) {
    if let Ok(mut slot) = shared.kept_answer.lock()
        && let Some(kept) = slot.as_mut().filter(|kept| kept.sayer == from && from < to)
    {
        kept.sayer = to;
    }
}

/// Whether `kept`'s own line stopped short of it on purpose. Written whole,
/// its line was done with it, and stopped short of nothing.
fn stopped_short(shared: &Shared, kept: &KeptAnswer) -> bool {
    kept.stopped.load(Ordering::Acquire)
        && shared.words_whole.load(Ordering::Relaxed) != kept.request
}

/// `line`, which cut the agent's answer in its middle, is over before anyone
/// knows whether it had words, as a newer one has begun: what comes next is
/// that newer line's to ask ([`cut_in_part`]), as it would have been this
/// one's.
pub(super) fn rest_goes_on(shared: &Shared, line: u64) {
    if let Ok(mut slot) = shared.kept_answer.lock()
        && let Some(kept) = slot
            .as_mut()
            .filter(|kept| kept.sayer == line && kept.from.is_some())
    {
        kept.sayer = line + 1;
    }
}

/// Whether what `line` would say goes on with an answer it cut in its middle.
pub(super) fn is_the_rest(shared: &Shared, line: u64) -> bool {
    shared.kept_answer.lock().is_ok_and(|slot| {
        slot.as_ref()
            .is_some_and(|kept| kept.sayer == line && kept.rest)
    })
}

/// `line` had words after all: an answer it cut in its middle is over, as it
/// is for a line whose words come in time.
pub(super) fn rest_is_over(shared: &Shared, line: u64) {
    if let Ok(mut slot) = shared.kept_answer.lock() {
        slot.take_if(|kept| {
            kept.request < line && kept.sayer > line && (kept.from.is_some() || kept.rest)
        });
    }
}

/// The line whose answer from the agent `request`, a line of no words, cut in
/// its middle, with more of it to come: the agent is asked what is said now,
/// told how much was heard ([`Shared::cut_heard`]). It stays kept until that
/// ask takes its place ([`start_answer`]), as for a line with words.
pub(super) fn cut_in_part(shared: &Shared, request: u64) -> Option<u64> {
    let slot = shared.kept_answer.lock().ok()?;
    let kept = slot.as_ref().filter(|kept| kept.sayer == request)?;
    let heard = kept.from?;
    (!stopped_short(shared, kept) && !kept.log.ends_by(heard)).then_some(kept.request)
}

/// The kept answer for `request`, a line not answered (no words, or held
/// back): the answer of the line just before it, or of the line before the
/// pieces this one goes on from ([`answer_goes_on`]), cut before any of its
/// sound was heard, begun no more than [`KEPT_FOR`] ago.
/// `Err` with why when there is none for it. Taken or not, a kept answer of
/// an older line is let go here.
pub(super) fn take_answer(shared: &Shared, request: u64) -> Result<Kept, &'static str> {
    let kept = shared
        .kept_answer
        .lock()
        .ok()
        .and_then(|mut slot| slot.take_if(|kept| kept.request < request))
        .ok_or(NONE_KEPT)?;
    if kept.sayer != request {
        return Err("it was not the line just before, nor one going on from it");
    }
    if !kept.cut.load(Ordering::Acquire) {
        return Err("this line did not cut it");
    }
    if kept.sounded.load(Ordering::Acquire) {
        return Err("some of it was heard");
    }
    if stopped_short(shared, &kept) {
        return Err("its own line stopped short of it");
    }
    if kept.at.elapsed() > KEPT_FOR {
        return Err("it was begun too long ago");
    }
    let of = kept.request;
    if let Ok(mut in_place) = shared.kept_in_place.lock() {
        *in_place = Some((request, of));
    }
    let log = Arc::clone(&kept.log);
    let saying = |events| Kept { of, events };
    match shared.kept_said.lock() {
        Ok(mut said) => {
            *said = Some(SaidInPlace {
                by: request,
                answer: kept,
            });
            Ok(saying(replay(log, None)))
        }
        Err(_) => Ok(saying(replay(log, Some(Guard::Answer { _answer: kept })))),
    }
}

/// `request` said none of a kept answer in its place: the answer is let go,
/// unless a newer line handed it on already ([`answer_cut`]). One it did say
/// stays: its sound still plays, and a newer line may cut it.
pub(super) fn said_done(shared: &Shared, request: u64) {
    if let Ok(mut said) = shared.kept_said.lock() {
        said.take_if(|said| said.by == request);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(words: &str) -> net::Result<ChatEvent> {
        Ok(ChatEvent::Text(words.to_owned()))
    }

    /// A reader sees every event, those before it began reading and those
    /// after, and ends when the round does.
    #[tokio::test]
    async fn a_replay_reads_every_event_from_the_first_and_ends_with_the_round() {
        let log = Arc::new(RoundLog::new());
        log.events.lock().unwrap().push(text("Sure,"));
        log.state.send_replace((1, false));
        let mut round = replay(Arc::clone(&log), None);
        assert_eq!(round.next().await, Some(text("Sure,")));
        let writer = Arc::clone(&log);
        tokio::spawn(async move {
            tokio::task::yield_now().await;
            writer.events.lock().unwrap().push(text(" it's ten."));
            writer.state.send_replace((2, false));
            writer.events.lock().unwrap().push(Ok(ChatEvent::Done));
            writer.end();
        });
        assert_eq!(round.next().await, Some(text(" it's ten.")));
        assert_eq!(round.next().await, Some(Ok(ChatEvent::Done)));
        assert_eq!(round.next().await, None);
    }

    type Replay = BoxStream<'static, net::Result<ChatEvent>>;

    /// An agent's answer held by [`Guard::OwnAnswer`] whose line stopped
    /// reading it before any cut (a camera revoke, a speech failure), and one
    /// whose line was cut first: the agent's task left running, and the
    /// answer's two flags.
    fn own_answer(cut: bool) -> (Arc<RoundLog>, Replay, Arc<AtomicBool>, JoinHandle<()>) {
        let log = Arc::new(RoundLog::new());
        log.events.lock().unwrap().push(text("I took a look,"));
        log.state.send_replace((1, false));
        let task = tokio::spawn(std::future::pending::<()>());
        let stopped = Arc::new(AtomicBool::new(false));
        let guard = Guard::OwnAnswer {
            abort: task.abort_handle(),
            cut: Arc::new(AtomicBool::new(cut)),
            stopped: Arc::clone(&stopped),
            log: Arc::clone(&log),
        };
        (Arc::clone(&log), replay(log, Some(guard)), stopped, task)
    }

    /// Scholes's P2-b on #12151: a line that stopped reading its agent's
    /// answer before any cut marks it stopped, so no later line says it in
    /// its place ([`take_answer`]), stops the agent's task, and ends its
    /// log, so a reader of it ends instead of waiting forever.
    #[tokio::test]
    async fn an_answer_its_own_line_stopped_reading_is_never_said_and_never_waited_on() {
        let (log, mut own, stopped, task) = own_answer(false);
        assert_eq!(own.next().await, Some(text("I took a look,")));
        drop(own);
        assert!(stopped.load(Ordering::Acquire));
        assert!(task.await.unwrap_err().is_cancelled());
        let mut later = replay(log, None);
        assert_eq!(later.next().await, Some(text("I took a look,")));
        let end = tokio::time::timeout(Duration::from_secs(1), later.next()).await;
        assert_eq!(end.expect("a stopped answer's log ends"), None);
    }

    /// Cut first, by a newer line's start: its line's end leaves it running,
    /// to be said in a later line's place.
    #[tokio::test]
    async fn an_answer_cut_before_its_line_stopped_reading_goes_on() {
        let (log, own, stopped, task) = own_answer(true);
        drop(own);
        assert!(!stopped.load(Ordering::Acquire));
        assert!(!task.is_finished());
        let mut later = replay(log, None);
        assert_eq!(later.next().await, Some(text("I took a look,")));
        let waits = tokio::time::timeout(Duration::from_millis(200), later.next()).await;
        assert!(waits.is_err(), "still being read: {waits:?}");
        task.abort();
    }

    /// Two readers, the line's own and the one in its place, each read it
    /// whole.
    #[tokio::test]
    async fn two_readers_each_read_the_whole_round() {
        let log = Arc::new(RoundLog::new());
        let mut first = replay(Arc::clone(&log), None);
        let mut second = replay(Arc::clone(&log), None);
        for words in ["One.", "Two."] {
            log.events.lock().unwrap().push(text(words));
            let count = log.events.lock().unwrap().len();
            log.state.send_replace((count, false));
        }
        log.end();
        let read = |round: BoxStream<'static, net::Result<ChatEvent>>| round.collect::<Vec<_>>();
        assert_eq!(first.next().await, Some(text("One.")));
        assert_eq!(read(first).await, vec![text("Two.")]);
        assert_eq!(second.next().await, Some(text("One.")));
        assert_eq!(read(second).await, vec![text("Two.")]);
    }

    /// A kept round in a held line's place fits with the held line's notes
    /// among the cut line's, fewer or the same; one it wasn't asked with
    /// asks again. The words and the conversation are judged as before.
    #[test]
    fn in_a_held_lines_place_a_kept_round_fits_with_no_note_it_wasnt_asked_with() {
        let base = vec![Message::system("You are a lamp.")];
        let notes = vec![
            "(the cut line was a call)".to_owned(),
            "(said to you)".to_owned(),
        ];
        let mut messages = base.clone();
        messages.extend(notes.iter().cloned().map(Message::system));
        messages.push(Message::user("What time is it?"));
        let kept = Prepared {
            words: "What time is it?".to_owned(),
            exact_user_text: false,
            notes: notes.clone(),
            remembered: None,
            messages,
            events: mpsc::unbounded_channel().1,
            wire: None,
            at: Instant::now(),
            task: None,
            in_place: true,
            example: false,
        };
        assert_eq!(kept.misfit(&base, &[], "What time is it?"), None);
        assert_eq!(kept.misfit(&base, &notes[..1], "what time is it"), None);
        assert_eq!(
            kept.misfit(
                &base,
                &["(another person said first)".to_owned()],
                "What time is it?"
            ),
            Some("a note goes beside the words it wasn't asked with")
        );
        assert_eq!(
            kept.misfit(&base, &[], "What day is it?"),
            Some("the final words are not the early ones")
        );
        assert_eq!(
            kept.misfit(
                &[Message::system("Another conversation.")],
                &[],
                "What time is it?"
            ),
            Some("the conversation changed")
        );
    }

    /// A round is over at its Done, as the answer reading it stops there:
    /// its task ends and lets the stream go even when the stream itself would
    /// never end (a connection held open), so a reader ends too.
    #[tokio::test]
    async fn a_round_ends_at_its_done_though_its_stream_goes_on() {
        let chat = futures_util::stream::iter([text("Ten."), Ok(ChatEvent::Done)])
            .chain(futures_util::stream::pending())
            .boxed();
        let log = Arc::new(RoundLog::new());
        let task = tokio::spawn(drain(chat, Arc::clone(&log)));
        let round = replay(Arc::clone(&log), None).collect::<Vec<_>>();
        let read = tokio::time::timeout(Duration::from_secs(2), round)
            .await
            .expect("the round ends at its Done");
        assert_eq!(read, vec![text("Ten."), Ok(ChatEvent::Done)]);
        tokio::time::timeout(Duration::from_secs(2), task)
            .await
            .expect("its task ends")
            .unwrap();
    }

    #[test]
    fn a_call_or_a_called_name_is_a_function_asked() {
        assert!(calls(&Ok(ChatEvent::Calling("volume_step".to_owned()))));
        assert!(calls(&Ok(ChatEvent::ToolCalls(Vec::new()))));
        assert!(!calls(&text("Sure.")));
        assert!(!calls(&Ok(ChatEvent::Done)));
    }
}
