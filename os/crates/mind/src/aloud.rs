//! Every line said to the lamp is answered from here (`docs/brain-v3-contract.md`, 0.153): the mind
//! starts on `call/verdict`'s settled word itself, with the words it kept from `hearing/line`, and
//! its answer goes out as a talk, in pieces through `pai-act` (0.160), as the model writes it. Nobody hands a line
//! over and nobody asks for the words. A line only the model could tell was for the lamp
//! (`for_me`) comes after its words, when the voice has let its turn go: the voice opens one
//! for its talk, and nothing else differs.

use crate::moment::LineEnd;
use crate::{
    BEGINS_WITHIN, Decision, Heard, Line, Mind, SPOKEN_CHARS, WordMarks, clock, new_id, quiet,
};
use crate::{CutHeard, EarlierLine, LineWas};
use pai_bus::service::Server;
use pai_msgs::{
    AnswerEnd, AnswerOver, CallKind, CallVerdict, CalledWhy, HeardBy, HearingLine, MindHearRequest,
    OwnLine, ReadAgain, TalkPiece, Went, WorkStatus, trouble,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// How often a wait for a part's end looks whether a newer line came.
pub(crate) const LOOK_EVERY: Duration = Duration::from_millis(100);

/// The line `verdict` says the lamp is to answer: settled as said to it. A stop or a pause asks for
/// no answer.
pub fn ours(verdict: &CallVerdict) -> Option<&str> {
    (verdict.settled && verdict.called.open && !asks_for_quiet(verdict))
        .then_some(verdict.line.as_str())
}

/// Whether `verdict` is of a stop or a pause, which nothing is said to.
fn asks_for_quiet(verdict: &CallVerdict) -> bool {
    matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause))
}

/// Whether the settled `verdict`, a stop, may ask more than that by its words. One said over the lamp's own words is about those:
/// it ends them, and nothing is said to it.
fn may_ask_more(verdict: &CallVerdict) -> bool {
    let stop = verdict.settled && verdict.kind == Some(CallKind::Stop) && verdict.again.is_none();
    stop && !verdict.line.is_empty() && !verdict.over.contains(&pai_msgs::OverWhat::Words)
}

/// `verdict`, a stop that stood, as the talk takes it where its words, `heard`, point at a thing ("Hey Lamp, stop that."): a line said
/// to the lamp, which may mean the work in hand (contract 0.185, #13440). None for any other, nor with no work there.
fn asks_more(
    mind: &Mind,
    verdict: &CallVerdict,
    heard: Option<&HearingLine>,
) -> Option<CallVerdict> {
    let words = heard.and_then(|heard| heard.words.as_deref())?;
    let may = may_ask_more(verdict) && crate::call::points_at_a_thing(words);
    (may && mind.has_work_in_hand()).then(|| CallVerdict {
        called: pai_msgs::Called {
            open: true,
            why: Some(CalledWhy::ForMe),
        },
        ..verdict.clone()
    })
}

/// A heard line, with what its settled `verdict` says of it. One with no words is the lamp's to
/// answer when the person called it (their name for it, a tap): none for one only the stream took as
/// for the lamp, which had words to judge by or nothing.
pub fn line_of(heard: HearingLine, verdict: &CallVerdict) -> Option<Line> {
    let why = verdict.called.why;
    let line = line_with(heard, why, Some(verdict.into()));
    (line.worded() || why != Some(CalledWhy::ForMe)).then_some(line)
}

/// `heard`, whose words say a person might harm themselves: they are told when it has no
/// answer, as whoever calls the lamp is.
fn line_of_harm(heard: HearingLine) -> Option<Line> {
    let why = heard.called.why.unwrap_or(CalledWhy::Window);
    let heard = HearingLine {
        care: true,
        harm: true,
        ..heard
    };
    Some(line_with(heard, Some(why), None)).filter(Line::worded)
}

fn line_with(heard: HearingLine, why: Option<CalledWhy>, was: Option<LineWas>) -> Line {
    let words = heard.words.unwrap_or_default();
    Line {
        line: heard.line,
        words,
        why,
        note: false,
        who: heard.who,
        start_us: heard.start_us,
        early: heard.sound.is_some_and(|sound| sound.early),
        voice: heard.sound.and_then(|sound| sound.voice),
        sure: heard.sound.and_then(|sound| sound.sure),
        face: heard.face,
        cut: None,
        earlier: Vec::new(),
        care: heard.care,
        was,
    }
}

/// `heard` with the mind's own word on whether it belongs to a care turn, beside its writer's
/// ([`Mind::care_of`]).
fn cared(mind: &Mind, heard: HearingLine) -> HearingLine {
    let marked = pai_care::Heard {
        harm: heard.harm,
        turn: heard.care,
    };
    let care = mind.care_of(heard.words.as_deref().unwrap_or_default(), marked);
    HearingLine {
        care: care.turn,
        harm: care.harm,
        ..heard
    }
}

/// Whether `line`, by the words that are here of it, belongs to a care turn: what its settled verdict tells the voice, for which
/// nothing that rings goes before that answer. By the words alone, so it is known without a model, and before the answer is asked for.
pub(crate) fn is_care(mind: &Mind, line: &str) -> bool {
    (mind.line_heard(line)).is_some_and(|heard| cared(mind, heard).care)
}

/// The same of what a second reading made of a line.
pub(crate) fn says_care(mind: &Mind, read: &MindHearRequest) -> bool {
    let marked = pai_care::Heard {
        harm: false,
        turn: read.care,
    };
    mind.care_of(&read.words, marked).turn
}

/// The judge's verdicts on their way to the answers, in order. They stay inside the program: `call/verdict` is for the others.
#[derive(Default)]
pub(crate) struct Verdicts {
    waiting: Mutex<VecDeque<CallVerdict>>,
    came: Condvar,
}

impl Verdicts {
    /// The next one, waited for no longer than `wait`.
    fn next(&self, wait: Duration) -> Option<CallVerdict> {
        let waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut waiting, _) = (self.came)
            .wait_timeout_while(waiting, wait, |waiting| waiting.is_empty())
            .unwrap_or_else(PoisonError::into_inner);
        waiting.pop_front()
    }
}

impl Mind {
    /// The judge has said `verdict`: a pause, a stop and whom the line was said to are known here from now on, and
    /// [`serve`] answers it.
    pub(crate) fn has_judged(&self, verdict: &CallVerdict) {
        self.senses.judges(verdict);
        let waiting = self.verdicts.waiting.lock();
        waiting
            .unwrap_or_else(PoisonError::into_inner)
            .push_back(verdict.clone());
        self.verdicts.came.notify_one();
    }
}

/// Takes the judge's verdicts until `stop`, and has `mind` answer each line said to the lamp.
pub fn serve(mind: Arc<Mind>, runtime: tokio::runtime::Handle, stop: &AtomicBool) {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut settled: VecDeque<String> = VecDeque::new();
    let began_us = clock::now_us();
    while !stop.load(Ordering::SeqCst) {
        let Some(verdict) = mind.verdicts.next(READ_EVERY) else {
            continue;
        };
        // Said again for the line's second reading (contract 0.265): it is taken by the first read here,
        // which may be that one, if this began since.
        if verdict.settled {
            if settled.contains(&verdict.line) {
                continue;
            }
            settled.push_back(verdict.line.clone());
            while settled.len() > crate::LINES_KEPT {
                settled.pop_front();
            }
        }
        // A stop that may ask more is known by its words ([`take`]).
        if verdict.settled && ours(&verdict).is_none() && !may_ask_more(&verdict) {
            mind.answers_nothing(&verdict);
        }
        take(Arc::clone(&mind), &runtime, &verdict, began_us, false);
    }
}

/// Has `mind` answer the line `verdict` is of, with the words that were heard of it. Where the verdict came first it
/// waits for them ([`crate::Senses::when_heard`]), and is taken here once more with `words_came`.
fn take(
    mind: Arc<Mind>,
    runtime: &tokio::runtime::Handle,
    verdict: &CallVerdict,
    began_us: u64,
    words_came: bool,
) {
    // Kept as it was heard, before anyone had judged it. None after a restart, or a forget.
    let sound = mind.senses.heard_sound(&verdict.line);
    let heard = sound.or_else(|| mind.senses.heard_line(&verdict.line));
    if heard.is_none() && verdict.settled && !words_came {
        let (waiting, handle, of) = (Arc::clone(&mind), runtime.clone(), verdict.clone());
        let then = move || {
            let runtime = handle.clone();
            handle.spawn_blocking(move || take(waiting, &runtime, &of, began_us, true));
        };
        if mind.senses.when_heard(verdict, Box::new(then)) {
            return;
        }
    }
    // Answered already, at once ([`serve_harm`]); or now, if that reader never had it.
    let heard = heard.map(|heard| cared(&mind, heard));
    if let Some(harm) = heard.as_ref().filter(|heard| heard.harm) {
        let id = &harm.line;
        if !mind.has_begun(id)
            && !mind.waits(id)
            && let Some(line) = line_of_harm(harm.clone())
        {
            answer_on(runtime, mind, line);
        } else {
            mind.drop_begun(id, "answered");
        }
        return;
    }
    let asks_more = asks_more(&mind, verdict, heard.as_ref());
    if asks_more.is_none() && may_ask_more(verdict) {
        mind.answers_nothing(verdict);
    }
    let verdict = asks_more.as_ref().unwrap_or(verdict);
    let to_it = asks_more.as_ref().map(|stop| stop.line.as_str());
    let Some(id) = to_it.or_else(|| ours(verdict)) else {
        return;
    };
    let read_again = heard.as_ref().is_some_and(is_read_again);
    let Some(line) = heard.and_then(|heard| line_of(heard, verdict)) else {
        eprintln!("pai-mind: line {id}: said to the lamp, and its words aren't here");
        mind.drop_begun(id, "no_words");
        // One judged before this mind began is `pai-act`'s: it told them while no mind was there, or
        // `pai-voice` did.
        let why = match verdict.at_us < began_us {
            true => Some(CalledWhy::ForMe),
            false => verdict.called.why,
        };
        let id = id.to_owned();
        runtime.spawn(async move { mind.has_no_answer(&id, why).await });
        return;
    };
    let line = match read_again {
        true => mind.unless_its_reading_is_to_come(line),
        false => Some(line),
    };
    if let Some(line) = line {
        answer_on(runtime, mind, line);
    }
}

/// The line whose answer is under way and stays as `heard`, all of its words here, comes ([`crate::behind`]). Blocking.
pub(crate) fn leaves(mind: &Mind, heard: HearingLine) -> Option<String> {
    let world = mind.senses.world();
    let line = line_with(cared(mind, heard), None, None);
    mind.a_voice(line.voice, world.as_ref());
    mind.leaves(&line, world.as_ref())
}

/// Has `asked` say whether `heard`, as it stands at a pause or at its end, is the rest of the line answered now
/// ([`Mind::ask_if_it_is_the_rest`]). Blocking.
pub(crate) fn ask_if_it_is_the_rest(
    mind: &Arc<Mind>,
    heard: HearingLine,
    asked: (Arc<dyn crate::model::Model>, &tokio::runtime::Handle),
) {
    let world = mind.senses.world();
    let line = line_with(cared(mind, heard), None, None);
    mind.ask_if_it_is_the_rest(&line, world.as_ref(), asked);
}

/// The lines [`serve_harm`] reads, from here on. Begun before the mind shows itself (`mind/decision`):
/// `pai-act` takes a line that comes after that for this mind's, and nobody else answers it.
pub fn harm_lines(bus: &pai_bus::Bus) -> std::io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(HearingLine::TOPIC, "mind_harm", HearingLine::TYPE)
}

/// Reads [`harm_lines`] until `stop`, and has `mind` answer at once each line whose words say a
/// person might harm themselves: whoever it was said to, so `call/verdict` is not waited for.
pub fn serve_harm(
    bus: &pai_bus::Bus,
    mut lines: pai_bus::Subscriber,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    // A line read again comes more than once (contract 0.265), and is answered at its first words of harm.
    let mut answered = VecDeque::new();
    while !stop.load(Ordering::SeqCst) {
        let heard = match lines.recv(READ_EVERY) {
            Ok(Some(message)) => message.parse::<HearingLine>().ok(),
            Ok(None) => None,
            Err(error) => {
                eprintln!("pai-mind: hearing/line: {error}");
                std::thread::sleep(READ_EVERY);
                None
            }
        };
        let heard = heard.filter(|heard| heard.r#final && heard.check().is_ok());
        if heard.is_some() {
            // A verdict may wait for it.
            mind.senses.take_in();
        }
        let heard = heard.map(|heard| cared(&mind, heard));
        let Some(heard) = heard.filter(|heard| heard.harm) else {
            continue;
        };
        let line = line_of_harm(crate::bus_door::as_seen(bus, heard));
        let Some(line) = line.filter(|line| !answered.contains(&line.line)) else {
            continue;
        };
        answered.push_back(line.line.clone());
        while answered.len() > crate::LINES_KEPT {
            answered.pop_front();
        }
        answer_on(&runtime, Arc::clone(&mind), line);
    }
    Ok(())
}

/// Has `mind` answer `line` on `runtime`.
fn answer_on(runtime: &tokio::runtime::Handle, mind: Arc<Mind>, line: Line) {
    runtime.spawn(async move {
        let id = line.line.clone();
        mind.hear_aloud(line).await;
        // Ended before it was asked about, by a stop, a forget or an answer it went along with.
        mind.drop_begun(&id, "ended");
    });
}

/// Takes the lamp's own notes (`mind/hear`, private, the app's unit) until `stop`: nobody said
/// them, so they are on no `hearing/line`. Each is answered as a line is, by a talk under its id.
/// The end of a line's second reading comes here too, and starts the line that waits for it.
pub fn serve_notes(
    bus: &pai_bus::Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    use crate::bus_door::{CLOUD, SOURCE};
    // Off Linux (the simulator on a developer's machine) no kernel names a caller.
    #[cfg(target_os = "linux")]
    let callers = [CLOUD];
    #[cfg(not(target_os = "linux"))]
    let callers = [CLOUD, pai_bus::service::Writer::same_user()];
    let (name, stem) = (MindHearRequest::SERVICE, MindHearRequest::STEM);
    let server = Server::bind_private(bus, name, stem, SOURCE, &callers)?;
    take_notes(server, mind, runtime, stop)
}

pub(crate) fn take_notes(
    mut server: Server,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    while !stop.load(Ordering::SeqCst) {
        let Some(request) = server.recv(READ_EVERY)? else {
            continue;
        };
        let note = MindHearRequest::deserialize(&request.body)
            .ok()
            .filter(|note| note.check().is_ok());
        let reply = match &note {
            Some(_) => Ok(serde_json::json!({ "accepted": true })),
            None => Err("invalid_request".to_owned()),
        };
        if let Err(error) = server.reply(request, reply) {
            eprintln!("pai-mind: mind/hear not answered: {error}");
        }
        let Some(note) = note else { continue };
        if note.again {
            goes_on(&mind, &runtime, None, note);
            continue;
        }
        let line = Line {
            line: note.line,
            words: note.words,
            why: Some(CalledWhy::Computer),
            note: true,
            who: None,
            face: None,
            start_us: clock::now_us(),
            cut: None,
            earlier: Vec::new(),
            care: note.care,
            was: None,
            early: false,
            voice: None,
            sure: None,
        };
        let mind = Arc::clone(&mind);
        runtime.spawn(async move { mind.hear_aloud(line).await });
    }
    Ok(())
}

/// How the second reading of a line went, as `heard` says it on `hearing/line` (contract 0.265); None
/// while it is still to come, for a line that isn't read again, and for one that is still open: what it has at a pause
/// (0.361) isn't all of it.
pub(crate) fn how_it_went(heard: &HearingLine) -> Option<MindHearRequest> {
    if !heard.r#final {
        return None;
    }
    let (words, none_heard) = match heard.again? {
        ReadAgain::Coming => return None,
        ReadAgain::Better => (heard.words.clone().unwrap_or_default(), false),
        ReadAgain::None => (String::new(), true),
        ReadAgain::NotRead => (String::new(), false),
    };
    Some(MindHearRequest {
        line: heard.line.clone(),
        words,
        care: heard.care,
        again: true,
        none_heard,
    })
}

/// The second reading `read` of a line is over: the line that waited for it goes on. Whether it is let go by that. The talk has a
/// line from its `verdict`, so a reading that was there first waits for it: what the talk will make of the two is said now all the same.
pub(crate) fn goes_on(
    mind: &Arc<Mind>,
    runtime: &tokio::runtime::Handle,
    verdict: Option<&CallVerdict>,
    read: MindHearRequest,
) -> bool {
    let first = verdict.zip(read.none_heard.then(|| read.clone()));
    let read = mind.read_again(read);
    let let_go = match (&read, first) {
        (Some(read), _) => matches!(read, Reread::NoLine(..)),
        (None, Some((verdict, read))) => leaves_no_line(mind, verdict, read),
        (None, None) => false,
    };
    let mind = Arc::clone(mind);
    runtime.spawn(async move {
        match read {
            Some(Reread::Answered(line)) => drop(mind.hear_aloud(line).await),
            Some(Reread::Forgotten(line)) => mind.has_no_answer(&line.line, line.why).await,
            Some(Reread::NoLine(line, why)) => {
                mind.is_no_line(&line, why);
                mind.nothing_to_say(&line).await;
            }
            None => {}
        }
    });
    let_go
}

/// Whether the talk will let the line of `verdict` go by `read`, which is here before that line ([`read_better`]).
fn leaves_no_line(mind: &Mind, verdict: &CallVerdict, read: MindHearRequest) -> bool {
    let senses = &mind.senses;
    let heard = (senses.heard_sound(&read.line)).or_else(|| senses.heard_line(&read.line));
    let Some(heard) = heard.map(|heard| cared(mind, heard)) else {
        return false;
    };
    // Words of harm were answered at once, by what was heard first.
    !heard.harm && read_better(mind, line_with(heard, verdict.called.why, None), read).is_none()
}

/// Whether the voice reads `heard` a second time before it is answered (the speech split): any line
/// of the first reader's, one the stream took as for the lamp too, and one of the other's with no
/// words. Not one that speech to text failed on, both readers: `pai-hear` has given it up and tells nothing more of it. Where the quick
/// one alone did, as a sleeping lamp gives its lines to no other, the better one has it now.
fn is_read_again(heard: &HearingLine) -> bool {
    if heard.words_unknown {
        let by = heard.sound.as_ref().and_then(|sound| sound.heard_by);
        return by == Some(HeardBy::Parakeet);
    }
    // The line says so itself, where its writer does: how it went is handed on once, also when that is
    // known already.
    if heard.again.is_some() {
        return true;
    }
    let words = heard.words.as_deref().unwrap_or_default();
    match heard.sound.as_ref().and_then(|sound| sound.heard_by) {
        Some(HeardBy::Parakeet) => true,
        Some(HeardBy::Nova) => words.trim().is_empty(),
        None => false,
    }
}

/// A sleep a person asked for. It stands until the lamp sleeps or somebody wants it awake after all: how much was heard of
/// its good night changes nothing in it, and nor does a "Thanks." into that.
pub(crate) struct ToSleep {
    /// The line it was asked in.
    line: String,
    /// The model's id of the call, and the ask's.
    call: String,
    ask: String,
    asked_us: u64,
    /// What was said to the lamp since it was asked: each line with its words, and when it began.
    since: Vec<(String, String, u64)>,
    /// The question whether that leaves the wish as it was.
    still: Option<StillSleep>,
    /// The line that was open as the last of what the sleep waits for was over: it may still be a "No, wait.". One begun
    /// later comes to a lamp that has said good night. Beside a TV there is always one.
    open_line: Option<String>,
    /// They want it awake, by all that was said since.
    awake: bool,
    /// Somebody waits for the moment to do it ([`Mind::sleep_soon`]).
    watched: bool,
    /// Whether they want it at all, while the question is still out ([`crate::unheard`]), with the mind's own call for a yes.
    wanted: Option<(crate::unheard::Asking, crate::model::Call, u64)>,
    /// The mind's own call ([`crate::unheard`]), or one it makes with a yes.
    own: bool,
    /// What the answer to its line came to: told once more as the lamp sleeps ([`crate::Decision::sleeps`]).
    decision: Option<crate::Decision>,
    /// The same of lines said after it, each with its own question, while nobody has asked for it yet.
    behind: Vec<ToSleep>,
}

impl ToSleep {
    pub(crate) fn asked(line: &str, call: &str, ask: String) -> Self {
        Self {
            line: line.to_owned(),
            call: call.to_owned(),
            ask,
            asked_us: clock::now_us(),
            since: Vec::new(),
            still: None,
            open_line: None,
            awake: false,
            watched: false,
            wanted: None,
            own: call == crate::unheard::call_of(line),
            decision: None,
            behind: Vec::new(),
        }
    }

    /// One nobody has asked for yet: `call`, under `ask`, is made with a yes to `asking`.
    pub(crate) fn if_wanted(
        line: &Line,
        call: crate::model::Call,
        ask: String,
        asking: crate::unheard::Asking,
    ) -> Self {
        let sleep = Self::asked(&line.line, &call.id, ask);
        Self {
            wanted: Some((asking, call, line.said_us())),
            ..sleep
        }
    }

    /// Whether nobody wants it, as the answer to that question is no.
    pub(crate) fn unwanted(&self) -> bool {
        (self.wanted.as_ref()).is_some_and(|(asking, ..)| asking.over() == Some(false))
    }

    /// The mind's own for `line`, among this one and those behind it; the newest reading of it first.
    fn own_of<'a>(&'a self, line: &'a str) -> impl Iterator<Item = &'a Self> {
        let all = self.behind.iter().rev().chain(std::iter::once(self));
        all.filter(move |sleep| sleep.own && sleep.line == line)
    }

    /// `line` was said since it was asked, and since each behind it but its own. A line read a second time takes its own place,
    /// and what was said before a forget is asked about no more.
    fn said_since(&mut self, line: &Line, forgot_us: u64) {
        for sleep in std::iter::once(&mut self.since).chain(
            (self.behind.iter_mut())
                .filter(|sleep| sleep.line != line.line)
                .map(|sleep| &mut sleep.since),
        ) {
            sleep.retain(|(id, _, at_us)| *id != line.line && *at_us > forgot_us);
            sleep.push((line.line.clone(), line.words.clone(), line.start_us));
        }
    }

    fn words_since(&self) -> String {
        let words: Vec<_> = (self.since.iter())
            .map(|(_, words, _)| words.as_str())
            .collect();
        words.join("\n")
    }
}

/// The question whether they still want it asleep, asked beside the answer to what they said since. Let go of, it is closed
/// at the model too.
pub(crate) struct StillSleep {
    asking: tokio::task::JoinHandle<()>,
    /// Whether they want it awake. Nothing here once it is over: nobody can tell.
    awake: Arc<std::sync::OnceLock<bool>>,
}

impl StillSleep {
    /// Whether they want it awake, once the question is over: no answer is no.
    fn over(&self) -> Option<bool> {
        let over = self.asking.is_finished();
        over.then(|| self.awake.get().copied().unwrap_or(false))
    }
}

impl Drop for StillSleep {
    fn drop(&mut self) {
        self.asking.abort();
    }
}

const STILL_SLEEP: &str = include_str!("still_sleep.md");

/// "sleep" or "awake", by the answer's first word. Any other says nothing.
fn still_sleep(answer: &str) -> Option<bool> {
    let word = answer
        .split(|c: char| !c.is_ascii_alphabetic())
        .find(|word| !word.is_empty())?;
    match word.to_ascii_lowercase().as_str() {
        "sleep" => Some(true),
        "awake" => Some(false),
        _ => None,
    }
}

/// What becomes of a line that waited, once its second reading is over.
enum Reread {
    Answered(Line),
    /// A forget came since.
    Forgotten(Line),
    /// There were no words in it, or none for the lamp: by its code ([`no_line`]).
    NoLine(String, &'static str),
}

/// Lines whose second reading is still to come, and the newest readings that came before their line.
#[derive(Default)]
pub(crate) struct Readings {
    lines: Vec<Waiting>,
    early: VecDeque<MindHearRequest>,
}

/// `line` with the words its second reading brought. With none brought it keeps its first ones, but
/// for a line only the stream took as for the lamp, by its words, when that reading found that there
/// were none in its sound, or none for the lamp: it is no line, as by a first reading ([`line_of`]). Whoever the ears heard in it
/// spoke, but that it was to the lamp was known by those words alone. One of a care turn is
/// answered all the same. Its better words are judged as the first ones were ([`Mind::care_of`]), so
/// the lamp's own line heard back is nobody's call for help. The same words in
/// another spelling change nothing, so the talk begun for the line is its answer still.
pub(crate) fn read_better(mind: &Mind, mut line: Line, read: MindHearRequest) -> Option<Line> {
    let marked = pai_care::Heard {
        harm: false,
        turn: read.care,
    };
    let care = mind.care_of(&read.words, marked).turn;
    // Its better words were for somebody else, or there were none. Words in need are answered whoever they were said to.
    let in_need = line.care || care && !read.words.trim().is_empty();
    // Words with `none_heard` are such as were asked about and are somebody else's, whatever called the lamp before.
    let to_others = !read.words.trim().is_empty();
    if read.none_heard && (line.why == Some(CalledWhy::ForMe) || to_others) && !in_need {
        return None;
    }
    line.care |= care;
    if !read.words.trim().is_empty() {
        // A whole reading can confirm the first words exactly. Only a line
        // still relying on the partial reading keeps its warning.
        line.early = false;
        if !same_words(&line.words, &read.words) {
            line.words = read.words;
        }
    }
    Some(line)
}

/// Why the second reading `read` leaves no line for the lamp, where it does ([`read_better`]).
fn no_line(read: &MindHearRequest) -> &'static str {
    match read.words.trim().is_empty() {
        true => quiet::NO_WORDS,
        false => quiet::TO_OTHERS,
    }
}

/// Whether `one` and `other` differ in case and marks alone. A mark parts two words ("1.5" is not
/// "15"), but for an apostrophe, and any that says something is told: a question's, a "%".
pub fn same_words(one: &str, other: &str) -> bool {
    let words = |text: &str| {
        let mut plain = String::new();
        for char in text.chars() {
            match char {
                '\'' | '’' => {}
                '?' | '？' | '؟' => plain.push_str(" ? "),
                '.' | ',' | '!' | '…' | '"' | '“' | '”' | '。' | '，' | '、' | '！' | '،' => {
                    plain.push(' ')
                }
                _ => plain.extend(char.to_lowercase()),
            }
        }
        plain
    };
    words(one)
        .split_whitespace()
        .eq(words(other).split_whitespace())
}

/// Words the voice took whole: the ask, when, and how long they are.
#[derive(Clone)]
pub(crate) struct Asked {
    pub ask: String,
    pub at: Instant,
    pub chars: usize,
    /// What sounds before them may take this long.
    pub rings_s: u64,
}

impl Asked {
    /// When they are over at the latest, if their end is never told.
    fn over_by(&self) -> Instant {
        self.at
            + Duration::from_secs(self.rings_s + self.chars as u64 / SPOKEN_CHARS)
            + BEGINS_WITHIN
    }
}

/// Counts one in `count` for as long as it is held.
pub(crate) struct Counted<'a>(&'a AtomicU64);

impl<'a> Counted<'a> {
    pub(crate) fn begin(count: &'a AtomicU64) -> Self {
        count.fetch_add(1, Ordering::SeqCst);
        Self(count)
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A line that nobody has answered yet, and when it came here.
#[derive(Clone)]
pub(crate) struct Waiting {
    line: Line,
    at_us: u64,
    /// It was told that nobody heard an answer to it: a decision of it is out.
    decided: bool,
}

#[cfg(test)]
impl Waiting {
    /// `line`, whose answer nobody heard.
    pub(crate) fn unheard(line: Line) -> Self {
        Self {
            line,
            at_us: clock::now_us(),
            decided: false,
        }
    }
}

/// The answer the voice has, until that is over.
pub(crate) struct OnItsWay {
    /// The line it answers.
    line: String,
    /// The lines that wait no more, as the voice took its first words.
    taken: Vec<Waiting>,
}

/// What the end of the answer before would tell the next line, were it to come now: the voice stands still in it, as
/// somebody speaks. Only looked at: they may be speaking to somebody else, and then it goes on.
pub(crate) struct Stands {
    cut: CutHeard,
    /// Its lines, which wait again when nobody heard any of it.
    waiting: Vec<Waiting>,
    /// What was heard of it, among the lamp's last lines.
    pub(crate) said: Option<crate::Own>,
    /// The decision whose words the person cuts, if any of them were heard.
    pub(crate) decision: Option<String>,
}

/// How the model's words for a talk ended: `None` inside when the usage limit gave no time.
pub(crate) struct Written {
    pub end: AnswerEnd,
    /// It failed on the model's usage limit, which ends then, if that is known.
    pub limit: Option<Option<i64>>,
}

/// What an answer said by the mind's own asks tells who says it, and is told.
pub(crate) struct Told {
    /// Its last words were written.
    pub written: oneshot::Sender<Written>,
    /// The voice's receipt, including how much it played if interrupted.
    pub over: oneshot::Receiver<Said>,
}

/// What was said in an answer's stead, or at its end, as the model failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trouble {
    /// One of the lamp's own lines ([`trouble`]), by its English words.
    Line(&'static str),
    /// The line with a place to turn.
    Said,
}

/// Which of the lamp's own sentences `line` is, one of [`trouble`]'s by its English words.
fn own_line(line: &str) -> OwnLine {
    match line {
        trouble::OFFLINE => OwnLine::Offline,
        trouble::SLOW => OwnLine::ServiceDown,
        pai_msgs::TURN_LOST => OwnLine::TurnLost,
        _ => OwnLine::Other,
    }
}

/// How a talk went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Said {
    /// It had no words.
    Nothing,
    /// The voice refused its words, or never began them.
    Unheard,
    Whole,
    /// Ended by the person, or not known to its end: the characters heard, where the voice said.
    Cut(Option<u32>),
}

impl Said {
    pub(crate) fn over(self) -> Option<AnswerOver> {
        match self {
            Self::Whole => Some(AnswerOver::Whole),
            Self::Cut(_) => Some(AnswerOver::Cut),
            Self::Nothing | Self::Unheard => None,
        }
    }

    /// Until the voice publishes its line, only these words are evidence.
    pub(crate) fn heard(self, words: &str) -> Option<&str> {
        let heard = match self {
            Self::Whole => words.trim(),
            Self::Cut(Some(n)) => crate::held::split(words, n).0,
            Self::Nothing | Self::Unheard | Self::Cut(None) => return None,
        };
        (!heard.is_empty()).then_some(heard)
    }
}

impl Mind {
    /// Whether an answer is being said by [`Self::hear_aloud`]: a remark of the lamp's own waits.
    pub(crate) fn speaking_aloud(&self) -> bool {
        self.aloud.load(Ordering::SeqCst) > 0
    }

    /// Whether that answer isn't said at all yet, as the voice had no moment for it: for as long as somebody else talks, it
    /// keeps nothing the lamp wishes to say from being asked for (a danger, Brain Loop on #12992).
    pub(crate) fn waits_for_its_moment(&self) -> bool {
        self.no_moment.load(Ordering::SeqCst)
    }

    /// Answers `line` as [`Self::hear`] does, its words said as they are written. One more of whoever
    /// is answered now ends that answer, and is told of what then still has none; one of somebody else
    /// is answered behind it ([`crate::behind`]). An older one waits until the newer has been answered,
    /// and never cuts it. None when the line has its answer
    /// already, went beside a newer one, or was ended by a stop.
    pub async fn hear_aloud(&self, line: Line) -> Option<Heard> {
        if self.has_begun(&line.line) {
            eprintln!("pai-mind: line {}: answered already", line.line);
            // The lamp still thinks of its answer, unless that one is on its way.
            if !self.waits(&line.line) {
                self.nothing_to_say(&line.line).await;
            }
            return None;
        }
        let (id, start_us, note) = (line.line.clone(), line.start_us, line.is_note());
        let takes_back = crate::repair::takes_back(&line.words);
        if line.care {
            self.care_turn(&line);
        }
        self.said_before_sleep(&line);
        self.line_is(&id, LineEnd::Answering);
        self.wait_for_an_answer([Waiting {
            line: line.clone(),
            at_us: clock::now_us(),
            decided: false,
        }]);
        // A program's note is nobody's word: it waits for the end of what is being said.
        if !note && start_us > self.newest_start_us() {
            let world = match self.answers_somebody() {
                true => self.world().await,
                false => None,
            };
            let mut stays = self.leaves(&line, world.as_ref()).is_some();
            if stays && self.may_be_a_rest(&id) {
                // Judged as for the lamp's before that was known. Meanwhile it only waits behind that answer, as it would anyway.
                while self.may_be_a_rest(&id) && self.answers_somebody() {
                    tokio::time::sleep(LOOK_EVERY).await;
                }
                stays = self.leaves(&line, world.as_ref()).is_some();
            }
            if !stays {
                self.supersede(start_us, takes_back);
            }
        }
        loop {
            let turn = self.aloud_turn.lock().await;
            self.let_go_of_the_waiting(&[]).await;
            if !self.waits(&id) {
                return None;
            }
            // The voice's turn for a note is over as a newer line begins: who asked for it is told
            // so, and asks again or not. It is never a person's words, to be answered later.
            if note && start_us < self.newest_start_us() {
                self.answered(std::slice::from_ref(&id));
                self.decides_nothing(&id, quiet::SUPERSEDED);
                return None;
            }
            if start_us < self.newest_start_us() && self.still_answering().await {
                drop(turn);
                tokio::time::sleep(LOOK_EVERY).await;
                continue;
            }
            let (heard, whole) = self.answer_aloud(self.waiting_with(&id, note)).await?;
            // Ended by a newer line with none of it heard: still to be answered, with that one if it
            // took it along, or after it. Or by a stop said before this line, for an older one.
            if whole || !self.waits(&id) {
                return Some(heard);
            }
            if note {
                self.answered(std::slice::from_ref(&id));
                return Some(heard);
            }
        }
    }

    /// Where the voice stands still in the answer before, while somebody speaks. None while it sounds, once it is
    /// over, or where the voice doesn't say; nor of an answer to `line` itself, the one they are saying.
    pub(crate) fn stands(&self, line: &str) -> Option<Stands> {
        let theirs = line;
        let (line, at) = self.senses.silent()?;
        let on_its_way = self.on_its_way.lock().ok()?;
        let mut way = on_its_way.iter();
        let way = way.find(|way| way.line == line && line != theirs)?;
        let said = at.zip(self.held.words_of(&line)).map(|(at, (_, words))| {
            let (heard, rest) = crate::held::split(&words, at);
            let secret = self.untold([&line]);
            crate::Own {
                ago: Duration::ZERO,
                theirs: false,
                by: crate::Sayer::default(),
                text: secret.map_or(heard, |secret| secret.told()).to_owned(),
                cut: !rest.is_empty(),
                as_is: false,
                of: vec![line.clone()],
                unheard: if secret.is_some() { "" } else { rest }.to_owned(),
            }
        });
        Some(Stands {
            waiting: at.map_or_else(|| way.taken.clone(), |_| Vec::new()),
            cut: CutHeard {
                line,
                heard: at.unwrap_or(0),
                unheard: at.is_none(),
            },
            said: said.filter(|own| !own.text.is_empty() || !own.unheard.is_empty()),
            decision: at.and_then(|_| self.held.decision()),
        })
    }

    /// `line` with the older ones that still wait, as [`Self::answer_aloud`] would answer it now, were the answer
    /// before to end where it `stands`.
    pub(crate) fn with_the_waiting(&self, line: Line, stands: Option<&Stands>) -> Line {
        let mut lines = self.all_waiting();
        for again in stands.iter().flat_map(|stands| &stands.waiting) {
            if !lines.iter().any(|one| one.line == again.line.line) {
                lines.push(again.line.clone());
            }
        }
        lines.sort_by_key(|line| line.start_us);
        lines.retain(|one| one.line != line.line && one.start_us < line.start_us);
        lines.push(line.clone());
        let mut line = together(&lines).unwrap_or(line);
        if let Some(stands) = stands {
            line.cut = Some(stands.cut.clone());
        } else if let Ok(Some(cut)) = self.last_cut.lock().as_deref() {
            line.cut = Some(cut.clone());
            self.held.told_unheard(line.cut.as_ref());
        }
        line.care |= self.open_in_care(&line);
        line
    }

    /// Whether `line` is answered together with words in need whose answer nobody heard: a care turn then, as with
    /// those that wait beside it ([`together`]).
    pub(crate) fn open_in_care(&self, line: &Line) -> bool {
        let Some(cut) = line.cut.as_ref().filter(|_| !line.is_note()) else {
            return false;
        };
        let (world, judged) = (self.senses.world(), self.senses.judged());
        let speaks = crate::held::Speaks::of(line, world.as_ref(), self.senses.private_room());
        let open = (self.held).unheard(cut, judged.as_ref(), &speaks, &line.earlier);
        open.iter().any(|open| open.care)
    }

    /// Every line that waits, the oldest first.
    fn all_waiting(&self) -> Vec<Line> {
        let waiting = self.waiting.lock();
        let mut lines: Vec<Line> = waiting.map_or_else(
            |_| Vec::new(),
            |waiting| waiting.iter().map(|one| one.line.clone()).collect(),
        );
        lines.sort_by_key(|line| line.start_us);
        lines
    }

    /// What is answered with the line `id`: every line people said that waits, or a note alone.
    fn waiting_with(&self, id: &str, note: bool) -> Vec<Line> {
        let mut lines = self.all_waiting();
        lines.retain(|line| match note {
            true => line.line == id,
            false => !line.is_note(),
        });
        lines
    }

    /// `line`, to be answered now, if its second reading is over and it is a line still; else it is
    /// kept until that is told ([`Self::read_again`]).
    fn unless_its_reading_is_to_come(&self, line: Line) -> Option<Line> {
        let mut readings = self.readings.lock().ok()?;
        let early = readings
            .early
            .iter()
            .position(|read| read.line == line.line);
        if let Some(read) = early.and_then(|at| readings.early.remove(at)) {
            drop(readings);
            let (id, why) = (line.line.clone(), no_line(&read));
            let better = read_better(self, line, read);
            if better.is_none() {
                self.is_no_line(&id, why);
            }
            return better;
        }
        readings.lines.push(Waiting {
            line,
            at_us: clock::now_us(),
            decided: false,
        });
        None
    }

    /// `line`, which only the stream took as for the lamp, is none of its by its second reading, as `why` says: the
    /// talk begun for it is not said.
    fn is_no_line(&self, line: &str, why: &'static str) {
        eprintln!("pai-mind: line {line}: {why} when read again: not answered");
        self.drop_begun(line, why);
        self.decides_nothing(line, why);
    }

    /// How many lines wait for their second reading, and how many readings for their line.
    #[cfg(test)]
    pub(crate) fn readings_waiting(&self) -> (usize, usize) {
        let readings = self.readings.lock().unwrap();
        (readings.lines.len(), readings.early.len())
    }

    /// The second reading of a line is over: what becomes of the line. None when it isn't here, as
    /// one nobody answers.
    fn read_again(&self, read: MindHearRequest) -> Option<Reread> {
        let mut readings = self.readings.lock().ok()?;
        let of = readings
            .lines
            .iter()
            .position(|one| one.line.line == read.line);
        let Some(of) = of else {
            readings.early.push_back(read);
            while readings.early.len() > crate::LINES_KEPT {
                readings.early.pop_front();
            }
            return None;
        };
        let one = readings.lines.remove(of);
        drop(readings);
        Some(match one.at_us > self.senses.forgot_us() {
            true => {
                let (id, why) = (read.line.clone(), no_line(&read));
                read_better(self, one.line, read).map_or(Reread::NoLine(id, why), Reread::Answered)
            }
            false => Reread::Forgotten(one.line),
        })
    }

    fn wait_for_an_answer(&self, lines: impl IntoIterator<Item = Waiting>) {
        if let Ok(mut waiting) = self.waiting.lock() {
            for line in lines {
                if !waiting.iter().any(|one| one.line.line == line.line.line) {
                    waiting.push(line);
                }
            }
        }
    }

    /// Whether `line` still has no answer.
    pub(crate) fn waits(&self, line: &str) -> bool {
        let waiting = self.waiting.lock();
        waiting.is_ok_and(|waiting| waiting.iter().any(|one| one.line.line == line))
    }

    /// `lines` wait no more: those of them that did.
    fn answered(&self, lines: &[String]) -> Vec<Waiting> {
        let waiting = self.waiting.lock();
        waiting.map_or_else(
            |_| Vec::new(),
            |mut waiting| {
                let these = waiting.extract_if(.., |one| lines.contains(&one.line.line));
                these.collect()
            },
        )
    }

    /// Lets go of what need not be answered any more: what was said before the person's own stop
    /// or "wait", or before a forget, what they asked for that was already asked of an actor, and
    /// what an app took. The voice is told of each: the lamp thinks of its answer until then. So is
    /// everybody who follows a line, but of `answering`: those lines' own answer tells it. One owed its row in
    /// memory, and not answered by `answering`, is kept there now ([`Mind::kept_as_let_go`]), but for one said before a
    /// forget or a person's quiet.
    async fn let_go_of_the_waiting(&self, answering: &[String]) {
        let forgot_us = self.senses.forgot_us();
        let over = |one: &Waiting| match () {
            () if one.at_us <= forgot_us => Some(quiet::FORGOTTEN),
            () if self.senses.shut_us() > one.line.start_us => Some(quiet::SHUT),
            () if self.ended_since(&one.line) => Some(quiet::STOPPED),
            () if self.held.has_acted(&one.line.line) => Some(quiet::ACTED),
            () => None,
        };
        let mut gone = Vec::new();
        if let Ok(mut waiting) = self.waiting.lock() {
            waiting.retain(|one| match over(one) {
                Some(why) => {
                    gone.push((one.line.clone(), why, one.decided));
                    false
                }
                None => true,
            });
        }
        for (one, why, decided) in gone {
            self.kept_as_let_go(&one, why, answering.contains(&one.line));
            let line = one.line;
            self.nothing_to_say(&line).await;
            if !decided && !answering.contains(&line) {
                self.decides_nothing(&line, why);
            }
        }
    }

    /// A decision of `lines` is out: those that still wait, for a line to be answered with, are let go
    /// of without another.
    pub(crate) fn have_a_decision(&self, lines: &[String]) {
        if let Ok(mut waiting) = self.waiting.lock() {
            for one in waiting.iter_mut() {
                one.decided |= lines.contains(&one.line.line);
            }
        }
    }

    /// Whether work somebody asked for is there to stop: begun, or asked for and not answered yet. So it is too while nobody can tell.
    fn has_work_in_hand(&self) -> bool {
        let Some(tasks) = &self.tasks else {
            return false;
        };
        let world = self.senses.world();
        let work = (world.as_ref())
            .and_then(|world| self.current_work(world).or_else(|| crate::work::of(world)));
        let goes = |one: &pai_msgs::TaskWork| {
            matches!(one.status, WorkStatus::Started | WorkStatus::Unsure) && !one.awaiting_stop()
        };
        !tasks.unanswered().is_empty() || work.is_none_or(|work| work.iter().any(goes))
    }

    /// The settled `verdict` is of a line that has no answer: one begun for it is dropped. Whoever follows a line by its id hears
    /// what became of a stop or a pause too (contract 0.349). Told again for the line's second reading, it was told.
    fn answers_nothing(&self, verdict: &CallVerdict) {
        self.drop_begun(&verdict.line, "not_called");
        let theirs = verdict.to_the_lamp() == Some(true) && !verdict.line.is_empty();
        if theirs && verdict.again.is_none() {
            let pause = verdict.kind == Some(CallKind::Pause);
            self.decides_nothing(
                &verdict.line,
                if pause { quiet::PAUSE } else { quiet::STOP },
            );
        }
    }

    /// Tells what became of `line`, to which nothing is said or done, and why (`mind/decision`): whoever
    /// follows a line by its id hears of each one that is the lamp's, without waiting for another line.
    fn decides_nothing(&self, line: &str, why: &str) {
        self.publish_soon(Decision {
            id: new_id("d"),
            cause: "line".to_owned(),
            cause_id: line.to_owned(),
            also: Vec::new(),
            acts: Vec::new(),
            models: Vec::new(),
            said: false,
            says: Vec::new(),
            quiet: Some(why.to_owned()),
            withheld: None,
            over: None,
            about: None,
            tells: Vec::new(),
            sleeps: None,
        });
    }

    /// Whether the person said stop or "wait" (`call/verdict`), or pressed stop (`act/request`), after
    /// a line asked at `said_us`. The stop's own line, which may ask more, is no older than the stop.
    /// The voice ends by it only what it is saying.
    /// So does a mute, of every line that began before it: the line it cut may be told as over
    /// a little after it.
    fn ended_since(&self, line: &Line) -> bool {
        self.senses.stopped_us() > line.said_us() || self.senses.shut_us() > line.start_us
    }

    /// Returns once what `line` asked is over, by a stop, a "wait" or a mute.
    pub(crate) async fn until_ended(&self, line: &Line) {
        self.ended(&|| !self.ended_since(line)).await;
    }

    /// The line with a place to turn, where `talk` is to end with it. What somebody said in need is theirs to
    /// tell: an answer to somebody else hasn't it, nor has anything but the answer to such words while another
    /// is known to be there. It stays owed until then.
    async fn place_for(&self, talk: &Talk<'_>) -> Option<String> {
        let owed = self.place_owed()?;
        let world = self.world().await;
        let anothers = self.held.is_anothers(talk.answers, world.as_ref())
            || !talk.to_them && self.held.another_is_there(world.as_ref());
        // One answer to both their lines has it, whoever spoke last.
        (self.held.answers_the_need(talk.lines) || !anothers).then_some(owed)
    }

    /// Whether a line is being answered, or its answer is still being said. Asked by a line that waits its turn. The voice keeps its place for
    /// an answer it is owed as well, and the world tells of that line as the one being answered: where it still waits here, nobody answers it,
    /// and whoever waited for that to be over waited for itself (29 Dec: three minutes, until somebody called anew).
    async fn still_answering(&self) -> bool {
        if self.answering.load(Ordering::SeqCst) > 0 {
            return true;
        }
        let senses = self.senses.clone();
        let world = tokio::task::spawn_blocking(move || senses.world()).await;
        let world = world.ok().flatten();
        let being = world.as_ref().and_then(crate::talk_in);
        being.is_some_and(|talk| !self.waits(&talk.line))
    }

    /// One answer to `lines`, the oldest first, made and said: and whether neither a newer line nor
    /// a stop ended it. None for no line.
    async fn answer_aloud(&self, lines: Vec<Line>) -> Option<(Heard, bool)> {
        let mut line = together(&lines)?;
        // What became of the answer before it: heard in part, or not at all.
        line.cut = self.last_cut.lock().ok().and_then(|mut cut| cut.take());
        self.held.told_unheard(line.cut.as_ref());
        line.care |= self.open_in_care(&line);
        let ids: Vec<String> = lines.iter().map(|one| one.line.clone()).collect();
        Some(self.answer_as(line, &ids, lines.first()?).await)
    }

    /// [`Self::answer_as`], for a test with two lines in one.
    #[cfg(test)]
    pub(crate) async fn answer_together(&self, line: Line, lines: &[String], oldest: &Line) {
        self.answer_as(line, lines, oldest).await;
    }

    /// [`Self::answer_aloud`] of `line`, the last of `lines`, of which `oldest` is the first.
    async fn answer_as(&self, line: Line, lines: &[String], oldest: &Line) -> (Heard, bool) {
        let _speaking = Counted::begin(&self.aloud);
        let _answers = self.answers_to(&line);
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let id = new_id("d");
        let answers = line.line.clone();
        let said_us = line.said_us();
        let called = line.why != Some(CalledWhy::ForMe);
        let care = line.care && !line.is_note();
        let spoken = !line.is_note() && !self.at_its_time(&answers);
        let start_us = line.start_us;
        let (out, words) = mpsc::channel(16);
        let (over_tx, over) = oneshot::channel();
        let (written_tx, written) = oneshot::channel();
        let marks = Some(WordMarks::default());
        let newest = || self.newest.load(Ordering::SeqCst) == turn;
        let ended = || self.ended_since(oldest);
        let told = Told {
            written: written_tx,
            over,
        };
        let talk = Talk {
            id: &id,
            answers: &answers,
            called,
            // A scheduled job runs as a line too, but nobody just asked it.
            asked: called && spoken,
            care: line.care,
            to_them: care,
            lines,
            marks: marks.clone(),
        };
        let (heard, ()) = tokio::join!(
            self.hear_as(turn, id.clone(), line, out, marks, Some(told)),
            async {
                let on = || newest() && !ended();
                let mut taken = Vec::new();
                let mut place = None;
                let said = self
                    .say_talk(&talk, on, words, written, (&mut taken, &mut place))
                    .await;
                if let Some(place) = place {
                    self.place_ended(&place, said == Said::Whole);
                }
                if said == Said::Unheard || ended() {
                    // The lines still wait, and the next one is told so. So does one begun after the
                    // stop that ended the answer.
                    self.wait_for_an_answer(taken);
                } else if newest() {
                    self.answered(talk.lines);
                }
                self.owed_answered(&answers, self.heard_of(&answers, said));
                self.looked_answered(&answers);
                // What it was waiting for is over: not only at the next look for it.
                self.find_soon();
                self.let_go_of_the_waiting(talk.lines).await;
                // Over before its first word, with something done for it: the line waits no more, and
                // only this tells the newer one of it.
                let lost =
                    said == Said::Nothing && !newest() && !ended() && self.held.has_acted(&answers);
                self.keep_cut(&answers, if lost { Said::Unheard } else { said });
                if let Ok(mut way) = self.on_its_way.lock() {
                    way.take_if(|way| way.line == answers);
                }
                self.held.said(&answers, said == Said::Whole);
                self.keep_said(&answers, said_us, said);
                let _ = over_tx.send(said);
                self.sleep_soon();
            }
        );
        if care {
            self.still_here(&answers, start_us);
        }
        (heard, newest() && !ended())
    }

    /// The answer to words of self-harm, or its line with a place to turn, wasn't heard to its end:
    /// when nothing is said after it, the lamp says once that it is still here, and the line follows
    /// ([`pai_care::STILL_HERE`]). The voice does that for itself, while it runs. Never into words
    /// they are saying: a line under way is heard out first, and one for the lamp has its own
    /// answer. Somebody else's is none to them: the lamp says it after that. A mute since their `line`
    /// began, also the one that cut the answer, lets it go.
    fn still_here(&self, line: &str, start_us: u64) {
        let Some(mind) = self.me.upgrade().filter(|_| self.place_owed().is_some()) else {
            return;
        };
        let line = line.to_owned();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_micros(pai_care::STILL_HERE_AFTER_US)).await;
            let another = loop {
                let world = mind.world().await;
                let under_way = mind.line_to_come(|_| true)
                    || mind.answering.load(Ordering::SeqCst) > 0
                    || mind.speaking_aloud();
                let nothing_since = mind.held.only_others_since(&line, world.as_ref())
                    && mind.senses.shut_us() <= start_us
                    && mind.place_owed().is_some();
                if !nothing_since {
                    return;
                }
                if !under_way {
                    break mind.held.another_is_there(world.as_ref());
                }
                tokio::time::sleep(crate::NEWER_LINE_LOOK_EVERY).await;
            };
            eprintln!(
                "pai-mind: an answer to a care line was cut and nothing followed: still here"
            );
            let note = Line {
                line: new_id("n"),
                words: match another {
                    true => pai_care::STILL_HERE_BESIDE_ANOTHER.to_owned(),
                    false => pai_care::STILL_HERE.to_owned(),
                },
                why: Some(CalledWhy::Computer),
                note: true,
                who: None,
                face: None,
                start_us: clock::now_us(),
                cut: None,
                earlier: Vec::new(),
                care: true,
                was: None,
                early: false,
                voice: None,
                sure: None,
            };
            mind.hear_aloud(note).await;
        });
    }

    /// `line` came before the lamp was asleep that somebody had sent to sleep: it is answered first, and the lamp sleeps after
    /// that, unless they want it awake by what they say. Words in need keep it awake. A program's note is no line of theirs.
    fn said_before_sleep(&self, line: &Line) {
        const WAITS: &str = "they asked for it, and what they say now came first. You sleep once this answer is over, unless \
             they want you awake after all.";
        const IN_NEED: &str = "somebody spoke to you in need, so you are still awake and stay so.";
        let Ok(mut to_sleep) = self.to_sleep.lock() else {
            return;
        };
        self.is_decided(&mut to_sleep);
        if let Some(sleep) = to_sleep.as_mut() {
            self.is_wanted(sleep);
        }
        let Some(sleep) =
            (to_sleep.as_mut()).filter(|sleep| sleep.line != line.line && !line.is_note())
        else {
            return;
        };
        if line.care {
            (self.held).not_done(&sleep.line, &sleep.call, "in_need", Some(IN_NEED));
            *to_sleep = None;
            return;
        }
        (self.held).not_done(&sleep.line, &sleep.call, "waits", Some(WAITS));
        sleep.said_since(line, self.senses.forgot_us());
        sleep.still = self.ask_still_sleep(&sleep.words_since());
        sleep.awake = false;
    }

    /// Keeps `sleep`, which nobody has asked for yet, while its question is out. Each line's own counts: the wish behind
    /// "What's the time?" was let go while the question of that one was open ("And stop listening for a bit."). Where a sleep
    /// is asked for already, what the line says of it is asked as it comes ([`Self::said_before_sleep`]).
    pub(crate) fn may_sleep(&self, sleep: ToSleep) {
        let Ok(mut to_sleep) = self.to_sleep.lock() else {
            return;
        };
        self.is_decided(&mut to_sleep);
        match to_sleep.as_mut() {
            None => *to_sleep = Some(sleep),
            Some(first) if first.wanted.is_some() => first.behind.push(sleep),
            Some(_) => {}
        }
    }

    /// Lets go of those nobody wants, as far as it is known. While none is asked for, the newest with a yes is the one that
    /// counts: an older question still out has nothing to add to it, and only what was said after it can take it back.
    fn is_decided(&self, to_sleep: &mut Option<ToSleep>) {
        let Some(mut first) = to_sleep.take_if(|sleep| sleep.wanted.is_some()) else {
            return;
        };
        let (watched, open_line) = (first.watched, first.open_line.clone());
        let behind = std::mem::take(&mut first.behind);
        let mut all = vec![first];
        all.extend(behind);
        all.retain(|sleep| !sleep.unwanted());
        let yes = |sleep: &ToSleep| {
            (sleep.wanted.as_ref()).is_some_and(|(asking, ..)| asking.over() == Some(true))
        };
        if let Some(at) = all.iter().rposition(yes) {
            all.drain(..at);
        }
        let mut all = all.into_iter();
        *to_sleep = all.next().map(|mut sleep| {
            sleep.behind = all.collect();
            // One in an older one's place has whoever waits for the moment to do it.
            (sleep.watched, sleep.open_line) = (watched, open_line);
            if sleep.still.is_none() && !sleep.since.is_empty() {
                sleep.still = self.ask_still_sleep(&sleep.words_since());
            }
            sleep
        });
    }

    /// Keeps `decision` for the sleep its line may bring.
    pub(crate) fn decided_before_sleep(&self, decision: &Decision) {
        let Ok(mut to_sleep) = self.to_sleep.lock() else {
            return;
        };
        let Some(first) = to_sleep.as_mut() else {
            return;
        };
        let its = |sleep: &ToSleep| {
            sleep.line == decision.cause_id || decision.also.contains(&sleep.line)
        };
        if its(first) {
            first.decision = Some(decision.clone());
        }
        for sleep in first.behind.iter_mut().filter(|sleep| its(sleep)) {
            sleep.decision = Some(decision.clone());
        }
    }

    /// Whether the mind itself puts the lamp to sleep for `line`, by what is known now. There is nothing to look back at then:
    /// the look turned the voice off after "Mute your microphone now", twice of 34, for when it is awake again (28 Dec).
    pub(crate) fn sleeps_by_itself(&self, line: &str) -> bool {
        self.to_sleep.lock().is_ok_and(|sleep| {
            let its = sleep.as_ref().and_then(|sleep| sleep.own_of(line).next());
            its.is_some_and(|sleep| {
                let wanted = sleep.wanted.as_ref();
                wanted.is_none_or(|(asking, ..)| asking.over() == Some(true))
            })
        })
    }

    /// The same once the question is over, where it is still out: for what is done after the words, when nobody waits.
    pub(crate) async fn will_sleep_by_itself(&self, line: &str) -> bool {
        let told = self.to_sleep.lock().ok().and_then(|sleep| {
            let its = sleep.as_ref()?.own_of(line).next()?;
            Some((its.wanted.as_ref()?).0.told())
        });
        if let Some(mut told) = told {
            let _ = told.wait_for(Option::is_some).await;
        }
        self.sleeps_by_itself(line)
    }

    /// With a yes to whether they want it ([`ToSleep::wanted`]) it is a call like any other: what the next lines are told of
    /// it goes by that.
    fn is_wanted(&self, sleep: &mut ToSleep) {
        let yes = sleep
            .wanted
            .take_if(|(asking, ..)| asking.over() == Some(true));
        if let Some((_, call, said_us)) = yes {
            let act = format!("{} {}", call.name, call.args);
            (self.held).acted(&sleep.line, (call.id.as_str(), sleep.ask.clone()), act);
            let result =
                serde_json::json!({"ok": true, "state": "you sleep once that answer is over"});
            (self.held).did(
                &sleep.line,
                said_us,
                vec![(sleep.ask.clone(), call, result)],
            );
        }
    }

    /// Asks whether they still want it asleep after `since`; none where no model thinks first.
    fn ask_still_sleep(&self, since: &str) -> Option<StillSleep> {
        let model = Arc::clone(self.thinks_first.get()?);
        let words = serde_json::json!(since).to_string();
        let ask = STILL_SLEEP.replacen("{words}", &words, 1);
        let ask = crate::model::Ask {
            messages: vec![serde_json::json!({"role": "user", "content": ask})],
            ..crate::model::Ask::default()
        }
        .of("whether it is still to sleep", 50);
        let awake = Arc::new(std::sync::OnceLock::new());
        let says = Arc::clone(&awake);
        let asking = tokio::spawn(async move {
            let answer = crate::let_off::answered(model.as_ref(), ask);
            let answer = tokio::time::timeout(crate::let_off::WITHIN, answer).await;
            if let Some(sleeps) = answer
                .ok()
                .flatten()
                .and_then(|answer| still_sleep(&answer))
            {
                let _ = says.set(!sleeps);
            }
        });
        Some(StillSleep { asking, awake })
    }

    /// Sees to the sleep somebody asked for, if any, beside whatever is said meanwhile.
    fn sleep_soon(&self) {
        let open_line = self.open_line();
        let watched = |sleep: &mut ToSleep| {
            sleep.open_line = open_line;
            std::mem::replace(&mut sleep.watched, true)
        };
        let to_see_to = (self.to_sleep.lock())
            .is_ok_and(|mut sleep| sleep.as_mut().is_some_and(|sleep| !watched(sleep)));
        if let Some(mind) = self.me.upgrade().filter(|_| to_see_to) {
            tokio::spawn(async move { mind.sleeps().await });
        }
    }

    /// Returns once the sleep somebody asked for is seen to.
    #[cfg(test)]
    pub(crate) async fn sleep_seen_to(&self) {
        let by = Instant::now() + Duration::from_secs(20);
        while self.to_sleep.lock().unwrap().is_some() {
            assert!(Instant::now() < by, "the sleep is never seen to");
            tokio::time::sleep(LOOK_EVERY).await;
        }
        // It is taken off before the gate is asked.
        tokio::time::sleep(Duration::from_millis(100)).await;
    }

    /// Whether the lamp listens for a line without its name, as after a hand on its head: they may be about to say something.
    async fn ear_is_open(&self) -> bool {
        let world = self.world().await;
        world.is_some_and(|world| !world["signals"]["open"].is_null())
    }

    /// The line somebody is saying, or whose words or judgement are still to come.
    fn open_line(&self) -> Option<String> {
        let (turn, _) = self
            .senses
            .voice_line()
            .filter(|_| self.line_to_come(|_| true))?;
        Some(turn.line)
    }

    /// Whether something of theirs is still open beside a line they say: an answer, an ear they have just opened, or what they
    /// asked for that waits for the voice beside the line `but`, as a timer that is due. A mute would end each.
    async fn has_something_open(&self, but: &str) -> bool {
        self.answering.load(Ordering::SeqCst) > 0
            || self.speaking_aloud()
            || self.aloud_turn.try_lock().is_err()
            || self.asked_beside(but).await
            || self.ear_is_open().await
    }

    /// Puts the lamp to sleep, as somebody asked, once nothing of theirs is open. That was all they asked: whether its good
    /// night was heard to the end is another thing. It stays awake where what they said since means so, and where somebody
    /// muted it since. Where nobody can tell what they meant, what they asked for stands. The next line is told why it is
    /// still awake.
    async fn sleeps(&self) {
        let sleep = loop {
            let line = (self.to_sleep.lock().ok()).and_then(|mut sleep| {
                // Nobody asked for it after all, or a line behind it did.
                self.is_decided(&mut sleep);
                let sleep = sleep.as_mut()?;
                self.is_wanted(sleep);
                let asking = sleep.wanted.is_some()
                    || (sleep.still.as_ref()).is_some_and(|still| still.over().is_none());
                Some((sleep.line.clone(), asking))
            });
            let Some((line, asking)) = line else {
                return;
            };
            let busy = asking || self.has_something_open(&line).await;
            let open_line = self.open_line();
            let to_do = (self.to_sleep.lock().ok()).and_then(|mut sleep| {
                let waits = sleep.as_mut()?;
                // What they began to say before the last of it was over may still be a "No, wait.".
                if busy {
                    waits.open_line = open_line;
                    return None;
                }
                let theirs = open_line.is_some() && waits.open_line == open_line;
                if theirs {
                    return None;
                }
                if let Some(asked) = &waits.still {
                    waits.awake = asked.over()?;
                }
                sleep.take()
            });
            if let Some(sleep) = to_do {
                break sleep;
            }
            tokio::time::sleep(LOOK_EVERY).await;
        };
        let slept = if sleep.awake {
            Err("taken_back".to_owned())
        } else if self.senses.shut_us() > sleep.asked_us {
            // Somebody has put it to sleep by hand meanwhile: that is what they asked.
            match self.senses.may_say().may {
                pai_msgs::MaySay::Set => Ok(()),
                _ => Err("muted".to_owned()),
            }
        } else {
            let (actors, ask) = (self.actors.clone(), sleep.ask);
            tokio::task::spawn_blocking(move || crate::acts::sleep(actors.as_ref(), &ask))
                .await
                .unwrap_or_else(|_| Err("failed".to_owned()))
        };
        let Err(why) = slept else {
            self.held.done(&sleep.line, &sleep.call);
            self.held.slept(&sleep.line);
            // The gate's file and the journal alone had it: a lamp that slept on "give me fifteen seconds" was found in no list.
            // Of words that were said, it is told only with how they ended: without, a reader takes them for begun anew.
            if let Some(decision) =
                (sleep.decision).filter(|told| told.over.is_some() || !told.said)
            {
                let why = match sleep.own {
                    true => pai_msgs::Sleeps::Unheard,
                    false => pai_msgs::Sleeps::Asked,
                };
                self.publish_soon(Decision {
                    sleeps: Some(why),
                    ..decision
                });
            }
            return;
        };
        eprintln!(
            "pai-mind: line {}: asked to sleep, and still awake: {why}",
            sleep.line
        );
        let awake = match why.as_str() {
            "taken_back" => "they wanted you awake after all, so you are still awake.",
            "muted" => "somebody muted you before that, so you didn't go to sleep.",
            _ => {
                "you said you would sleep and did not: you are still awake, and hear and see as before."
            }
        };
        (self.held).not_done(&sleep.line, &sleep.call, &why, Some(awake));
    }

    /// The answer to `line`, for whoever is asked before the voice has told its line. One cut is
    /// told by how much was heard of it ([`Self::keep_cut`]).
    fn keep_said(&self, line: &str, said_us: u64, said: Said) {
        let whole = said == Said::Whole;
        let words = self
            .held
            .words_of(line)
            .filter(|(_, words)| !words.is_empty() && (whole || said == Said::Cut(None)));
        if let Ok(mut just_said) = self.just_said.lock() {
            let untold = self.untold([&line.to_owned()]);
            let words = words.map(|(began_us, text)| {
                let told = untold.map(|secret| secret.told().to_owned());
                (began_us, told.unwrap_or(text))
            });
            *just_said = words.map(|(began_us, text)| crate::JustSaid {
                line: line.to_owned(),
                said_us,
                began_us,
                over_us: crate::clock::now_us(),
                text,
                whole,
            });
        }
    }

    /// What the next line is told of the answer to `line`, by how it went.
    fn keep_cut(&self, line: &str, said: Said) {
        let cut = match said {
            Said::Nothing => return,
            Said::Whole => None,
            Said::Unheard => Some((0, true)),
            Said::Cut(heard) => heard.map(|heard| (heard, false)),
        };
        if let Ok(mut last) = self.last_cut.lock() {
            *last = cut.map(|(heard, unheard)| CutHeard {
                line: line.to_owned(),
                heard,
                unheard,
            });
        }
    }

    /// The words they heard of the answer to `line`, when those began, and whether it was cut.
    fn heard_of(&self, line: &str, said: Said) -> Option<(u64, String, bool)> {
        let (began_us, words) = self.held.words_of(line)?;
        let heard = match said {
            Said::Whole => words,
            Said::Cut(heard) => crate::held::split(&words, heard?).0.to_owned(),
            Said::Nothing | Said::Unheard => return None,
        };
        (!heard.is_empty()).then_some((began_us, heard, said != Said::Whole))
    }

    /// Says an answer's words as they are written, a piece for all there is at a time. Whoever ends
    /// it, the person at the voice or `on` here by a newer line or a stop, ends the model's writing
    /// too: `words` closes. `taken`: the lines that wait no more, as the voice took its first words.
    /// `place`: the line with a place to turn that it ends with, after the model's own words or in
    /// their place where it failed.
    ///
    /// The speaker alone makes room for another line between sentences. The answer keeps
    /// its words, marks and one outcome throughout (contract 0.401).
    async fn say_talk(
        &self,
        talk: &Talk<'_>,
        on: impl Fn() -> bool,
        words: mpsc::Receiver<String>,
        written: oneshot::Receiver<Written>,
        (taken, place): (&mut Vec<Waiting>, &mut Option<String>),
    ) -> Said {
        let mut left = Left {
            made: None,
            words,
            open: true,
            text: String::new(),
            marks: Vec::new(),
            written: Some(written),
            end: None,
            went_out: String::new(),
            trouble: None,
            whole: None,
        };
        self.no_moment.store(false, Ordering::SeqCst);
        let mut part = 1;
        let said = loop {
            let kept = (&mut *taken, &mut *place);
            match self.say_part(talk, part, &on, &mut left, kept).await {
                Part::GaveWay => part += 1,
                Part::Over(Said::Nothing) if part > 1 => break Said::Unheard,
                Part::Over(said) => break said,
            }
        };
        self.no_moment.store(false, Ordering::SeqCst);
        said
    }

    /// Say the answer. Only one that never started can be tried again.
    async fn say_part(
        &self,
        talk: &Talk<'_>,
        part: u32,
        on: &impl Fn() -> bool,
        left: &mut Left,
        (taken, place): (&mut Vec<Waiting>, &mut Option<String>),
    ) -> Part {
        let id = match part {
            1 => talk.id.to_owned(),
            _ => format!("{}-p{part}", talk.id),
        };
        let first = crate::moment::say_id(&id, 1);
        // It waits out what the lamp says of its own, or its time to begin could pass behind a long
        // remark; and what the part before it gave way to.
        {
            let clear = async {
                while part > 1 && self.asked_beside(talk.answers).await {
                    tokio::time::sleep(LOOK_EVERY).await;
                }
                let before = self.last_say.lock().ok().and_then(|last| last.clone());
                if let Some(before) = before {
                    let by = Mutex::new(Some(before.over_by()));
                    self.over(&before.ask, None, &by).await;
                }
            };
            tokio::pin!(clear);
            loop {
                tokio::select! {
                    biased;
                    () = &mut clear => break,
                    () = self.ended(on) => return Part::Over(Said::Nothing),
                    // What is written meanwhile is read, or the model would wait for the voice.
                    () = left.more(), if left.open => {}
                }
            }
        }
        // What goes with its phrases was let go as the part before it ended: asked again.
        for (mark, request) in &mut left.marks {
            if let Some(request) = request {
                request.id = format!("{id}-{}", mark.id);
                request.at_us = clock::now_us().max(1);
                self.actors.request(request);
            }
        }
        // Until when it may still begin, once its last words are written.
        let by = Mutex::new(None);
        let over = self.over(&first, Some(talk.answers), &by);
        tokio::pin!(over);
        let (mut begun, mut n) = (false, 0);
        let mut begins_by = Instant::now();
        // What the voice was given of it.
        let (mut given, mut marks) = (String::new(), Vec::new());
        // The lamp's own sentence that is all there is of it.
        let mut instead = None;
        let went = loop {
            while let Ok(more) = left.words.try_recv() {
                left.took(&more);
            }
            if left.text.is_empty() && left.open && left.whole.is_none() {
                tokio::select! {
                    went = &mut over, if begun => break Ends::Went(went),
                    () = self.ended(on) => break Ends::Off,
                    () = left.more() => {}
                }
                continue;
            }
            // Its end goes with its last words, so it waits to be known.
            if !left.open
                && let Some(written) = left.written.take()
            {
                left.end = written.await.ok();
                left.made = Some(self.made().await);
                if (left.end.as_ref()).is_some_and(|end| end.end == AnswerEnd::Cut) {
                    break Ends::Off;
                }
                *place = self.place_for(talk).await;
                if let Some(line) = place.as_deref()
                    && !(left.went_out.clone() + &left.text).contains(line)
                {
                    left.text.push(' ');
                    left.text.push_str(line);
                }
                if let Some(line) = place.as_deref() {
                    self.place_begins(line);
                }
                let failed = (left.end.as_ref()).is_none_or(|end| end.end == AnswerEnd::Failed);
                if failed && place.is_some() {
                    left.trouble = Some(Trouble::Said);
                } else if failed && talk.asked && self.senses.care().is_none() {
                    let limit = left.end.as_ref().and_then(|end| end.limit);
                    let begun = !(left.went_out.clone() + &left.text).trim().is_empty();
                    let (line, words) = self.trouble_of_the_model(begun, limit);
                    if begun {
                        left.text.push_str("... ");
                    } else {
                        instead = Some(line);
                        self.publish_soon(talk.begins());
                    }
                    left.text.push_str(&words);
                    left.trouble = Some(Trouble::Line(line));
                }
            }
            if !on() {
                break Ends::Off;
            }
            let (text, whole_so_far) = left.next_words();
            let last = !left.open && left.text.is_empty();
            n += 1;
            given.push_str(&text);
            left.went_out.push_str(&text);
            let ended = match left.end.as_ref().map_or(AnswerEnd::Failed, |end| end.end) {
                _ if given.is_empty() && !talk.called => AnswerEnd::Whole,
                _ if left.trouble.is_some() => AnswerEnd::Whole,
                ended => ended,
            };
            // The part before it had the last words there were.
            if part > 1 && last && given.trim().is_empty() && ended == AnswerEnd::Whole {
                return Part::Over(Said::Whole);
            }
            // `pai-voice` words it, while it runs.
            let limit = left
                .end
                .as_ref()
                .and_then(|end| end.limit)
                .filter(|_| last && ended == AnswerEnd::Failed);
            let new = left.take_marks(talk);
            let piece = TalkPiece {
                whole_so_far,
                unbroken: talk.care || self.place_told().follows,
                talk: id.clone(),
                n,
                text,
                marks: new.iter().map(|(mark, _)| mark.clone()).collect(),
                ended: last.then_some(ended),
                why: limit.map(|_| TalkPiece::USAGE_LIMIT.to_owned()),
                back_at: limit.flatten(),
                // Known before any of those words are written ([`Self::private_answer`]).
                withheld: (self.untold([&talk.answers.to_owned()]))
                    .map(crate::sign_in::Secret::withheld),
                // Said in place of an answer that never began.
                own: instead.map(own_line),
            };
            marks.extend(new);
            match self.say_piece(talk, piece).await {
                Ok(()) if n == 1 => {
                    begun = true;
                    // As its ask tells the voice: past it the voice says it never will.
                    begins_by =
                        Instant::now() + Duration::from_micros(crate::acts::ANSWER_START_WITHIN_US);
                    if part == 1 {
                        *taken = self.answered(talk.lines);
                        if let Ok(mut way) = self.on_its_way.lock() {
                            *way = Some(OnItsWay {
                                line: talk.answers.to_owned(),
                                taken: taken.clone(),
                            });
                        }
                    }
                }
                Ok(()) => {}
                // Refused at its first piece, nobody heard any of it.
                Err(_) if n == 1 => return Part::Over(Said::Unheard),
                Err(_) => {
                    if let Ok(mut by) = by.lock() {
                        *by = Some(Instant::now());
                    }
                    break Ends::Went((&mut over).await);
                }
            }
            if last {
                if let Ok(mut by) = by.lock() {
                    *by = Some(begins_by);
                }
                break tokio::select! {
                    went = &mut over => Ends::Went(went),
                    () = self.ended(on) => Ends::Off,
                    () = self.is_crossed(talk.answers) => Ends::Crossed,
                };
            }
        };
        if !begun {
            return Part::Over(Said::Nothing);
        }
        let went = match went {
            Ends::Went(Some(went)) => Some(went),
            // Nobody cut it, and nothing of it is owed: it has done what it was said for.
            Ends::Crossed => {
                left.words.close();
                self.take_back(&first).await;
                return Part::Over(Said::Whole);
            }
            Ends::Went(None) | Ends::Off => {
                // No more of it is written here, and the voice may still have words to say.
                left.words.close();
                self.take_back(&first).await;
                self.how_it_went(&first, Instant::now() + crate::acts::ASK_LIMIT)
                    .await
            }
        };
        // The voice found no moment for it: somebody else's line was open all the time. Nothing has made it wrong,
        // so it is said once they are done. Lost without a word, it was 12 of 171 answers (26 Dec, #12992).
        if matches!(went, Some((Went::Dropped, _))) && self.ran_out(&first).await {
            let ends = if on() {
                self.ends_it(left.made.as_ref()).await
            } else {
                Some("a newer line, a stop or a mute")
            };
            let Some(why) = ends else {
                self.no_moment.store(true, Ordering::SeqCst);
                left.text.insert_str(0, &given);
                left.whole = left.whole.map(|at| at + given.len());
                left.went_out
                    .truncate(left.went_out.len().saturating_sub(given.len()));
                left.marks = marks;
                return Part::GaveWay;
            };
            eprintln!(
                "pai-mind: {first}: the voice had no moment for it, and it is said no more: {why}"
            );
        }
        left.words.close();
        if let Some((Went::Failed, heard)) = went
            && (talk.asked || place.is_some())
            && on()
        {
            let said = self
                .say_what_is_kept(talk, left.trouble, heard, place.as_deref())
                .await;
            if said && place.is_some() {
                return Part::Over(Said::Whole);
            }
        }
        Part::Over(match went {
            Some((Went::Dropped, _)) => Said::Unheard,
            _ if given.is_empty() => Said::Nothing,
            Some((Went::Did, _)) => Said::Whole,
            Some((_, heard)) => Said::Cut(heard),
            None => Said::Cut(None),
        })
    }

    /// Whether the voice had the words asked as `ask` and no moment to begin them.
    async fn ran_out(&self, ask: &str) -> bool {
        let end = self.actors.outcome(ask, Instant::now());
        end.is_some_and(|end| end.why.as_deref() == Some(EXPIRED))
    }

    /// What an answer is made knowing, as its last words are written.
    async fn made(&self) -> Made {
        let world = self.world().await.unwrap_or_default();
        Made {
            forgot_us: self.senses.forgot_us(),
            before_whom: crate::looked::in_view(&world),
        }
    }

    /// What ends an answer `made` a while ago that nobody has heard, if anything. A forget since, as its words may be of
    /// what was forgotten; one that answers "forget that" is made after its own. Nobody there, or somebody who wasn't:
    /// they didn't hear the question. In a private room everybody may hear everything.
    async fn ends_it(&self, made: Option<&Made>) -> Option<&'static str> {
        let world = self.world().await.unwrap_or_default();
        let known = |who: &String| made.is_none_or(|made| made.before_whom.contains(who));
        if made.is_some_and(|made| made.forgot_us != self.senses.forgot_us()) {
            Some("a forget")
        } else if world["here"]["someone"] == false {
            Some("nobody is there")
        } else if !self.senses.private_room() && !crate::looked::in_view(&world).iter().all(known) {
            Some("somebody is in view who wasn't")
        } else {
            None
        }
    }

    /// Whether something a person asked for, and not in `line`, has the voice's turn or waits for it.
    async fn asked_beside(&self, line: &str) -> bool {
        let (senses, line) = (self.senses.clone(), line.to_owned());
        tokio::task::spawn_blocking(move || senses.asked_beside(&line))
            .await
            .unwrap_or(false)
    }

    /// What whoever called the lamp is told of a model that failed, its answer `begun` or not: which of
    /// the lamp's lines, and its words in the owner's language. `limit`: its service has given all it
    /// gives for now, until then.
    fn trouble_of_the_model(
        &self,
        begun: bool,
        limit: Option<Option<i64>>,
    ) -> (&'static str, String) {
        let language = self.senses.place().1;
        let line = match limit {
            Some(_) => trouble::LIMIT,
            None if begun => pai_msgs::TURN_LOST,
            None => self.trouble_now(),
        };
        let until = limit.flatten().and_then(|until| {
            let now_ms = clock::wall_ms()?;
            let zone = pai_local_time::LocalTime::zone("system").ok()?;
            let offset = zone.offset_minutes_at(now_ms) * 60;
            trouble::limit_until(&language, until, (now_ms / 1_000) as i64, offset)
        });
        let plain = || trouble::in_language(line, &language).to_owned();
        (line, until.unwrap_or_else(plain))
    }

    /// Why nothing answers now: the internet can't be reached, the lamp's account is signed out
    /// (`self.signed_out_since_us`, contract 0.343), or only what the lamp asks there.
    fn trouble_now(&self) -> &'static str {
        let signed_out = |world: Value| world["self"]["signed_out_since_us"].is_u64();
        match self.senses.online() {
            Some(false) => trouble::OFFLINE,
            _ if self.senses.world().is_some_and(signed_out) => trouble::SIGNED_OUT,
            _ => trouble::SLOW,
        }
    }

    /// The words of `talk` couldn't be made into sound, but for the `heard` characters: one line follows
    /// whose sound the voice keeps, so that nobody who called sits before a silent lamp. The line with a
    /// `place` to turn before any other. Whether it was heard whole. `pai-voice`, while it runs, does
    /// this itself.
    async fn say_what_is_kept(
        &self,
        talk: &Talk<'_>,
        trouble: Option<Trouble>,
        heard: Option<u32>,
        place: Option<&str>,
    ) -> bool {
        if self.senses.care().is_some() {
            return false;
        }
        let line = match trouble {
            Some(Trouble::Line(line)) => line,
            _ if heard.is_some_and(|heard| heard > 0) => pai_msgs::TURN_LOST,
            _ => self.trouble_now(),
        };
        let words = place
            .map(str::to_owned)
            .unwrap_or_else(|| trouble::in_language(line, &self.senses.place().1).to_owned());
        eprintln!(
            "pai-mind: {}: it couldn't be said: a line that is kept is",
            talk.id
        );
        let own = place.is_none().then(|| own_line(line));
        self.say_line(talk.answers, talk.lines, (own, words)).await
    }

    /// Says `words`, the sentence of the lamp's own that `own` names, as all there is of a talk that answers
    /// `line`, and tells whether they were heard whole.
    async fn say_line(
        &self,
        line: &str,
        lines: &[String],
        (own, words): (Option<OwnLine>, String),
    ) -> bool {
        let id = new_id("d");
        let talk = Talk {
            id: &id,
            answers: line,
            called: true,
            asked: true,
            care: false,
            to_them: false,
            lines,
            marks: None,
        };
        let piece = TalkPiece {
            whole_so_far: false,
            unbroken: talk.care || self.place_told().follows,
            talk: id.clone(),
            n: 1,
            text: words,
            marks: Vec::new(),
            ended: Some(AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
            own,
        };
        if self.say_piece(&talk, piece).await.is_err() {
            return false;
        }
        let within = Duration::from_micros(crate::acts::ANSWER_START_WITHIN_US);
        let by = Mutex::new(Some(Instant::now() + within));
        let first = crate::moment::say_id(&id, 1);
        matches!(
            self.over(&first, Some(line), &by).await,
            Some((Went::Did, _))
        )
    }

    /// Tells the voice that `line` gets no words, by a talk of one empty piece: the lamp thinks of
    /// its answer no longer.
    async fn nothing_to_say(&self, line: &str) {
        self.ends_with(line, AnswerEnd::Whole).await;
    }

    /// `line` was said to the lamp and its words aren't here, after a forget: whoever called the lamp by
    /// it is told that there is no answer, and for one only the stream took as for the lamp nothing is
    /// said.
    async fn has_no_answer(&self, line: &str, why: Option<CalledWhy>) {
        let mut said = false;
        if why == Some(CalledWhy::ForMe) {
            self.nothing_to_say(line).await;
        } else if self.senses.care().is_some() {
            self.ends_with(line, AnswerEnd::Failed).await;
        } else {
            let words = trouble::in_language(pai_msgs::TURN_LOST, &self.senses.place().1);
            said = self
                .say_line(
                    line,
                    &[line.to_owned()],
                    (Some(OwnLine::TurnLost), words.to_owned()),
                )
                .await;
        }
        // That talk may be refused before the voice has it. This says of the line what is said of every other.
        self.publish(Decision {
            id: new_id("d"),
            cause: "line".to_owned(),
            cause_id: line.to_owned(),
            also: Vec::new(),
            acts: Vec::new(),
            models: Vec::new(),
            said,
            says: Vec::new(),
            quiet: (!said).then(|| quiet::NO_WORDS.to_owned()),
            withheld: None,
            over: said.then_some(AnswerOver::Whole),
            about: None,
            tells: Vec::new(),
            sleeps: None,
        })
        .await;
    }

    /// Ends `line`'s answer, so, by a talk of one empty piece.
    async fn ends_with(&self, line: &str, ended: AnswerEnd) {
        let id = new_id("d");
        let talk = Talk {
            id: &id,
            answers: line,
            called: false,
            asked: false,
            care: false,
            to_them: false,
            lines: &[],
            marks: None,
        };
        let piece = TalkPiece {
            whole_so_far: false,
            unbroken: talk.care || self.place_told().follows,
            talk: id.clone(),
            n: 1,
            text: String::new(),
            marks: Vec::new(),
            ended: Some(ended),
            why: None,
            back_at: None,
            withheld: None,
            own: None,
        };
        let _ = self.say_piece(&talk, piece).await;
    }

    /// One piece given to the action layer: nothing, or the refusal's code.
    async fn say_piece(&self, talk: &Talk<'_>, piece: TalkPiece) -> Result<(), String> {
        let actors = self.actors.clone();
        let (cause, answers) = (talk.id.to_owned(), talk.answers.to_owned());
        let call_id = crate::moment::say_id(&piece.talk, piece.n);
        let mut may_tell = self.told_in(&answers);
        let first = (piece.n == 1).then(|| call_id.clone());
        let senses = first.as_ref().map(|_| self.senses.clone());
        let (taken, world) = tokio::task::spawn_blocking(move || {
            let world = senses.and_then(|senses| senses.world());
            may_tell.extend((world.iter()).flat_map(pai_msgs::WorldVisit::without_a_word));
            let taken = actors.say_piece(&call_id, &cause, &piece, &answers, &may_tell);
            (taken, world)
        })
        .await
        .unwrap_or_else(|_| (Err("failed".to_owned()), None));
        // An answer greets as well, and it is by its first piece that its line is looked up.
        if let Some(first) = first {
            self.said_to_whom(&first, Some(talk.answers), world.as_ref());
        }
        if let Err(why) = &taken {
            eprintln!("pai-mind: {}: no more of it is taken: {why}", talk.id);
        }
        taken
    }

    /// The talk whose first piece was asked as `first` ends here: no more of it is written. Or a mark that waits for its phrase.
    pub(crate) async fn take_back(&self, first: &str) {
        let (actors, first) = (self.actors.clone(), first.to_owned());
        let _ = tokio::task::spawn_blocking(move || actors.take_back(&first)).await;
    }

    /// How the words asked as `ask` went, once it is told. None when that was lost: `by`, once it is
    /// known, has passed, and the voice has no answer to `line` (`voice/now`). Words that wait
    /// behind a long remark, or are said slowly, are never taken for over.
    async fn over(
        &self,
        ask: &str,
        line: Option<&str>,
        by: &Mutex<Option<Instant>>,
    ) -> Option<(Went, Option<u32>)> {
        let mut since: Option<Instant> = None;
        loop {
            let went = self.how_it_went(ask, Instant::now() + LOOK_EVERY).await;
            if went.is_some() {
                return went;
            }
            let by = by.lock().ok().and_then(|by| *by);
            if by.is_none_or(|by| Instant::now() < by) || self.answers_still(line).await {
                since = None;
                continue;
            }
            // Its end is told on another topic, so it may come a little after.
            if since.get_or_insert_with(Instant::now).elapsed() >= crate::acts::ASK_LIMIT {
                return None;
            }
        }
    }

    /// Lets go of `said` once its end is told, or could no longer come. The ends are kept for the
    /// newest asks alone, so an answer long after would look for this one in vain, and wait.
    pub(crate) fn until_said(&self, said: Asked) {
        let (actors, last_say) = (self.actors.clone(), self.last_say.clone());
        tokio::spawn(async move {
            let by = said.over_by() + crate::acts::ASK_LIMIT;
            while Instant::now() < by {
                let look = Instant::now() + LOOK_EVERY;
                let (actors, ask) = (actors.clone(), said.ask.clone());
                let end = tokio::task::spawn_blocking(move || actors.outcome(&ask, look)).await;
                if !matches!(end, Ok(None)) {
                    break;
                }
                tokio::time::sleep_until(look.into()).await;
            }
            if let Ok(mut last) = last_say.lock()
                && last.as_ref().is_some_and(|last| last.ask == said.ask)
            {
                *last = None;
            }
        });
    }

    /// Whether the voice says it has the answer to `line` now.
    async fn answers_still(&self, line: Option<&str>) -> bool {
        let Some(line) = line.map(str::to_owned) else {
            return false;
        };
        let senses = self.senses.clone();
        tokio::task::spawn_blocking(move || senses.voice_has(&line))
            .await
            .unwrap_or(false)
    }

    /// Returns once `on` is over: at once for a newer line, at the next look for a stop.
    async fn ended(&self, on: &impl Fn() -> bool) {
        while on() {
            let _ = tokio::time::timeout(LOOK_EVERY, self.turned.notified()).await;
        }
    }

    /// How the words asked as `ask` went, and how many of its characters were heard, if it is told
    /// by `by`: by the voice (`act/progress`), an event that may be lost, or else by the lamp's last
    /// acts in the world view, which are kept.
    async fn how_it_went(&self, ask: &str, by: Instant) -> Option<(Went, Option<u32>)> {
        let (actors, senses, ask) = (self.actors.clone(), self.senses.clone(), ask.to_owned());
        tokio::task::spawn_blocking(move || match actors.outcome(&ask, by) {
            Some(told) => Some((told.outcome, told.heard)),
            None => kept_outcome(&senses.world()?, &ask).map(|went| (went, None)),
        })
        .await
        .ok()
        .flatten()
    }
}

/// One answer on its way to the voice.
struct Talk<'a> {
    /// The decision's id, and the talk's.
    id: &'a str,
    /// The line it answers; none for a remark.
    answers: &'a str,
    /// Somebody called the lamp by that line, so they are told when it has no answer.
    called: bool,
    /// Somebody said it, so they wait for an answer: not a note of the lamp's own or a program's.
    asked: bool,
    /// The line may mean harm to themselves: its answer is said in one.
    care: bool,
    /// It answers somebody's words of need, and is no note.
    to_them: bool,
    /// Every line it answers.
    lines: &'a [String],
    marks: Option<WordMarks>,
}

impl Talk<'_> {
    /// Told as the lamp's own sentence goes in place of an answer that never began, as any answer's first words tell it
    /// (`Answer::begun`): so the voice names this line, and `pai-act` keeps its turn for it. With nothing told, a newer
    /// line was named, whose answer waited for this one: "Sorry, my thoughts are slow" was held for 10 s and then let go (31 Dec).
    fn begins(&self) -> Decision {
        let also = self.lines.iter().filter(|line| *line != self.answers);
        Decision {
            id: self.id.to_owned(),
            cause: "line".to_owned(),
            cause_id: self.answers.to_owned(),
            also: also.cloned().collect(),
            acts: Vec::new(),
            models: Vec::new(),
            said: true,
            says: Vec::new(),
            quiet: None,
            withheld: None,
            over: None,
            about: None,
            tells: Vec::new(),
            sleeps: None,
        }
    }
}

/// What is left to say of a talk: written and not given to the voice, or still being written.
struct Left {
    /// What it was made knowing, once its last words are written.
    made: Option<Made>,
    words: mpsc::Receiver<String>,
    /// More may be written.
    open: bool,
    text: String,
    /// The marks in `text` of a part that gave way.
    marks: Vec<crate::Marked>,
    /// How the writing ended, once it is known.
    written: Option<oneshot::Receiver<Written>>,
    end: Option<Written>,
    /// The words the voice was given, those of the parts before this one with them: each once.
    went_out: String,
    /// What it says of the model that failed, once it has, whichever part it stands in: these words are
    /// whole.
    trouble: Option<Trouble>,
    /// Up to where `text` is whole: the piece that ends there says so ([`TalkPiece::whole_so_far`]).
    whole: Option<usize>,
}

impl Left {
    /// The next of the words, as they are written.
    async fn more(&mut self) {
        match self.words.recv().await {
            Some(more) => self.took(&more),
            None => self.open = false,
        }
    }

    /// Words written, or that those before are whole for now ([`crate::WHOLE_SO_FAR`]).
    fn took(&mut self, more: &str) {
        if more == crate::WHOLE_SO_FAR {
            self.whole = Some(self.text.len());
        }
        self.text.push_str(more);
    }

    /// What the next piece takes of the words, and whether they are whole with it. What was written behind whole ones
    /// goes with the piece after: it may end in the middle of a word, and the voice would say that half by itself.
    fn next_words(&mut self) -> (String, bool) {
        let behind = self.whole.map(|at| self.text.split_off(at));
        let words = TalkPiece::next_words(&mut self.text);
        let whole = behind.is_some() && self.text.is_empty();
        self.whole = (behind.is_some() && !whole).then_some(self.text.len());
        self.text.push_str(&behind.unwrap_or_default());
        (words, whole)
    }

    /// The marks put since the piece before, each before the words it stands in, counted over this
    /// part's own words.
    fn take_marks(&mut self, talk: &Talk<'_>) -> Vec<crate::Marked> {
        let new = talk.marks.as_ref().and_then(|marks| marks.lock().ok());
        let new = new.map_or_else(Vec::new, |mut marks| std::mem::take(&mut *marks));
        let mut marks = std::mem::take(&mut self.marks);
        marks.extend(new);
        marks
    }
}

/// What was so as an answer was made ([`Mind::ends_it`]).
struct Made {
    forgot_us: u64,
    /// Everybody in view ([`crate::looked::in_view`]).
    before_whom: Vec<String>,
}

/// Why the voice ends words it had no moment to begin.
const EXPIRED: &str = "expired";

/// How a part of a talk ended.
enum Part {
    Over(Said),
    /// Nobody heard it. Wait for a moment to say the same words.
    GaveWay,
}

/// What ends a part of a talk.
enum Ends {
    /// The voice, or none when its word was lost.
    Went(Option<(Went, Option<u32>)>),
    /// A newer line, or a stop.
    Off,
    /// What it only bridged is being told ([`Mind::is_crossed`]).
    Crossed,
}

/// How the ask `ask` went, by the world view's `self`: its last acts, or those that never began.
fn kept_outcome(world: &Value, ask: &str) -> Option<Went> {
    let acts = ["last", "passed"]
        .into_iter()
        .filter_map(|key| world["self"][key].as_array());
    let act = acts.flatten().find(|act| act["ask"] == ask)?;
    serde_json::from_value(act["outcome"].clone()).ok()
}

/// The last of `lines`, with the others beside it, as one to answer. None for no line.
fn together(lines: &[Line]) -> Option<Line> {
    let (newest, older) = lines.split_last()?;
    let mut line = newest.clone();
    line.care |= older.iter().any(|one| one.care);
    line.earlier = older.iter().map(EarlierLine::of).collect();
    Some(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_words_in_another_spelling_and_no_others() {
        for (one, other, same) in [
            ("yeah", "Yeah.", true),
            ("lets go", "Let\u{2019}s go!", true),
            ("15 minutes", "1.5 minutes", false),
            ("5", "5%", false),
            ("you are here", "You are here?", false),
            ("\u{4f60}\u{597d}", "\u{4f60}\u{597d}\u{ff1f}", false),
        ] {
            assert_eq!(super::same_words(one, other), same, "{one} / {other}");
        }
    }

    #[test]
    fn a_line_settled_as_said_to_the_lamp_is_started_on() {
        let verdict = |why: &str, settled: bool, kind: Option<&str>| -> CallVerdict {
            serde_json::from_value(serde_json::json!({"line": "h-1.2-3",
                "called": {"open": true, "why": why}, "waited_ms": 9, "at_us": 9,
                "settled": settled, "kind": kind}))
            .unwrap()
        };
        assert_eq!(ours(&verdict("for_me", true, None)), Some("h-1.2-3"));
        assert_eq!(ours(&verdict("for_me", false, None)), None);
        assert_eq!(ours(&verdict("for_me", true, Some("stop"))), None);
        for why in ["name", "window", "touch", "typed", "computer"] {
            assert_eq!(ours(&verdict(why, true, None)), Some("h-1.2-3"), "{why}");
        }
    }
}
