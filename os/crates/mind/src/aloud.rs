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
    AnswerEnd, AnswerOver, CallKind, CallVerdict, Called, CalledWhy, HeardBy, HearingLine,
    MindHearRequest, ReadAgain, TalkPiece, Went, trouble,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, oneshot};

/// How often `robot/online` is said again.
const ONLINE_EVERY: Duration = Duration::from_secs(1);
/// How often a wait for a part's end looks whether a newer line came.
const LOOK_EVERY: Duration = Duration::from_millis(100);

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

/// Reads `call/verdict` until `stop`, and has `mind` answer each line said to the lamp.
pub fn serve(
    bus: &pai_bus::Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut verdicts = crate::bus_door::subscribe_calls(bus, "mind_answers")?;
    let mut settled: VecDeque<String> = VecDeque::new();
    let began_us = clock::now_us();
    while !stop.load(Ordering::SeqCst) {
        let verdict = match verdicts.recv(READ_EVERY) {
            Ok(Some(message)) => message.parse::<CallVerdict>().ok(),
            Ok(None) => None,
            Err(error) => {
                eprintln!("pai-mind: call/verdict: {error}");
                std::thread::sleep(READ_EVERY);
                None
            }
        };
        let Some(verdict) = verdict.filter(|verdict| verdict.check().is_ok()) else {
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
        if verdict.settled && ours(&verdict).is_none() {
            mind.drop_begun(&verdict.line, "not_called");
            // Whoever follows a line by its id hears what became of this one too (contract 0.349).
            // Told again for the line's second reading, it was told.
            let theirs = verdict.to_the_lamp() == Some(true) && !verdict.line.is_empty();
            if theirs && verdict.again.is_none() {
                let pause = verdict.kind == Some(CallKind::Pause);
                mind.decides_nothing(
                    &verdict.line,
                    if pause { quiet::PAUSE } else { quiet::STOP },
                );
            }
        }
        let mind = Arc::clone(&mind);
        // Kept as it was heard, before anyone had judged it. None after a restart, or a forget.
        let sound = mind.senses.heard_sound(&verdict.line);
        let heard = sound.or_else(|| mind.senses.heard_line(&verdict.line));
        // Answered already, at once ([`serve_harm`]); or now, if that reader never had it.
        let heard = heard.map(|heard| cared(&mind, heard));
        if let Some(harm) = heard.as_ref().filter(|heard| heard.harm) {
            let id = &harm.line;
            if !mind.has_begun(id)
                && !mind.waits(id)
                && let Some(line) = line_of_harm(harm.clone())
            {
                answer_on(&runtime, mind, line);
            } else {
                mind.drop_begun(id, "answered");
            }
            continue;
        }
        if let Some(sound) = heard
            .as_ref()
            .filter(|heard| cut_an_answer(heard, &verdict))
        {
            let (line, start_us) = (sound.line.clone(), sound.start_us);
            let was = LineWas::from(&verdict);
            runtime.spawn(async move { mind.hear_no_words(line, start_us, was).await });
            continue;
        }
        let Some(id) = ours(&verdict) else { continue };
        let read_again = heard.as_ref().is_some_and(is_read_again);
        let Some(line) = heard.and_then(|heard| line_of(heard, &verdict)) else {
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
            continue;
        };
        let line = match read_again {
            true => mind.unless_its_reading_is_to_come(line),
            false => Some(line),
        };
        if let Some(line) = line {
            answer_on(&runtime, mind, line);
        }
    }
    Ok(())
}

/// Reads `hearing/line` until `stop`, and has `mind` answer at once each line whose words say a
/// person might harm themselves: whoever it was said to, so `call/verdict` is not waited for.
pub fn serve_harm(
    bus: &pai_bus::Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    const READ_EVERY: Duration = Duration::from_millis(500);
    let mut lines = bus.subscribe_typed(HearingLine::TOPIC, "mind_harm", HearingLine::TYPE)?;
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

/// Takes the lamp's own notes (`mind/hear`, private, the voice's and the app's units) until `stop`: nobody said
/// them, so they are on no `hearing/line`. Each is answered as a line is, by a talk under its id.
/// The end of a line's second reading comes here too, and starts the line that waits for it.
pub fn serve_notes(
    bus: &pai_bus::Bus,
    mind: Arc<Mind>,
    runtime: tokio::runtime::Handle,
    stop: &AtomicBool,
) -> std::io::Result<()> {
    use crate::bus_door::{CLOUD, SOURCE, VOICE};
    // Off Linux (the simulator on a developer's machine) no kernel names a caller.
    #[cfg(target_os = "linux")]
    let callers = [VOICE, CLOUD];
    #[cfg(not(target_os = "linux"))]
    let callers = [VOICE, CLOUD, pai_bus::service::Writer::same_user()];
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
            goes_on(&mind, &runtime, note);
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

/// The second reading `read` of a line is over: the line that waited for it goes on.
pub(crate) fn goes_on(mind: &Arc<Mind>, runtime: &tokio::runtime::Handle, read: MindHearRequest) {
    let read = mind.read_again(read);
    let mind = Arc::clone(mind);
    runtime.spawn(async move {
        match read {
            Some(Reread::Answered(line)) => drop(mind.hear_aloud(line).await),
            Some(Reread::Forgotten(line)) => mind.has_no_answer(&line.line, line.why).await,
            Some(Reread::NoLine(line)) => {
                mind.had_no_words(&line);
                mind.nothing_to_say(&line).await;
            }
            None => {}
        }
    });
}

/// Whether `heard` was a sound with no words that ended an answer, as the voice says, and by
/// `verdict` no stop or pause.
fn cut_an_answer(heard: &HearingLine, verdict: &CallVerdict) -> bool {
    heard.cut_answer && verdict.settled && !asks_for_quiet(verdict)
}

/// Whether the voice reads `heard` a second time before it is answered (the speech split): any line
/// of the first reader's, one the stream took as for the lamp too, and one of the other's with no
/// words.
fn is_read_again(heard: &HearingLine) -> bool {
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

/// A sleep a person asked for, until the answer that says so is over.
pub(crate) struct ToSleep {
    /// The line it was asked in.
    pub(crate) line: String,
    /// The model's id of the call, and the ask's.
    pub(crate) call: String,
    pub(crate) ask: String,
}

/// What becomes of a line that waited, once its second reading is over.
enum Reread {
    Answered(Line),
    /// A forget came since.
    Forgotten(Line),
    /// There were no words in it.
    NoLine(String),
}

/// Lines whose second reading is still to come, and the newest readings that came before their line.
#[derive(Default)]
pub(crate) struct Readings {
    lines: Vec<Waiting>,
    early: VecDeque<MindHearRequest>,
}

/// `line` with the words its second reading brought. With none brought it keeps its first ones, but
/// for a line only the stream took as for the lamp, by its words, when that reading found that there
/// were none in its sound: it is no line, as by a first reading ([`line_of`]); one of a care turn is
/// answered all the same. Its better words are judged as the first ones were ([`Mind::care_of`]), so
/// the lamp's own line heard back is nobody's call for help. The same words in
/// another spelling change nothing, so the talk begun for the line is its answer still.
pub(crate) fn read_better(mind: &Mind, mut line: Line, read: MindHearRequest) -> Option<Line> {
    if read.none_heard && line.why == Some(CalledWhy::ForMe) && !line.care {
        return None;
    }
    let marked = pai_care::Heard {
        harm: false,
        turn: read.care,
    };
    line.care |= mind.care_of(&read.words, marked).turn;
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
}

impl Asked {
    /// When they are over at the latest, if their end is never told.
    fn over_by(&self) -> Instant {
        self.at + Duration::from_secs(self.chars as u64 / SPOKEN_CHARS) + BEGINS_WITHIN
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

/// The answer the voice has, until that is over.
pub(crate) struct OnItsWay {
    /// The line it answers.
    line: String,
    /// The lines that wait no more, as the voice took its first words.
    taken: Vec<Waiting>,
    /// How many of its characters were heard in its parts before the one under way.
    heard: u32,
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
    /// How it went, once its last part is over: none when nobody heard any of it.
    pub over: oneshot::Receiver<Option<AnswerOver>>,
}

/// What was said in an answer's stead, or at its end, as the model failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Trouble {
    /// One of the lamp's own lines ([`trouble`]), by its English words.
    Line(&'static str),
    /// The line with a place to turn.
    Said,
}

/// How a talk went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Said {
    /// It had no words.
    Nothing,
    /// The voice refused its words, or never began them.
    Unheard,
    Whole,
    /// Ended by the person, or not known to its end: the characters heard, where the voice said.
    Cut(Option<u32>),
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

    /// Answers `line` as [`Self::hear`] does, its words said as they are written. One begun after
    /// the line answered now ends that answer, and is told of what then still has none; an older one
    /// waits until the newer has been answered, and never cuts it. None when the line has its answer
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
        if line.care {
            self.care_turn(&line);
        }
        self.line_is(&id, LineEnd::Answering);
        self.wait_for_an_answer([Waiting {
            line,
            at_us: clock::now_us(),
            decided: false,
        }]);
        // A program's note is nobody's word: it waits for the end of what is being said.
        if !note && start_us > self.newest_start_us() {
            self.newest.fetch_add(1, Ordering::SeqCst);
            self.turned.notify_waiters();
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
        let begun = at.is_some();
        let at = at.unwrap_or(0);
        let on_its_way = self.on_its_way.lock().ok()?;
        let mut way = on_its_way.iter();
        let way = way.find(|way| way.line == line && line != theirs)?;
        let unheard = !begun && way.heard == 0;
        let words = begun.then(|| self.held.words_of(&line)).flatten();
        let said = words.map(|(_, words)| {
            let part = crate::held::split(&words, way.heard).1;
            let (heard, rest) = crate::held::split(part, at);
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
            waiting: if unheard {
                way.taken.clone()
            } else {
                Vec::new()
            },
            cut: CutHeard {
                line,
                heard: way.heard + at,
                unheard,
            },
            said: said.filter(|own| !own.text.is_empty() || !own.unheard.is_empty()),
            decision: begun.then(|| self.held.decision()).flatten(),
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
        let speaks = crate::held::Speaks::of(line, world.as_ref());
        let open = self.held.unheard(cut, judged.as_ref(), &speaks);
        open.iter().any(|open| open.care)
    }

    /// `sound`, begun at `start_us` and with no words, cut the last answer: the model says what is
    /// said now, and is told what the lamp `was` at as it came. No words when how much was heard of it is not known, or a
    /// line was said since, or a stop.
    pub async fn hear_no_words(&self, sound: String, start_us: u64, was: LineWas) -> Option<Heard> {
        let _turn = self.aloud_turn.lock().await;
        self.let_go_of_the_waiting(&[]).await;
        let cut = self.last_cut.lock().ok().and_then(|cut| cut.clone());
        let ids = [sound.clone()];
        let mut line = Line {
            line: sound,
            words: String::new(),
            // Nobody called the lamp by it.
            why: None,
            note: false,
            who: None,
            face: None,
            start_us,
            cut: None,
            earlier: Vec::new(),
            care: false,
            was: Some(was),
            early: false,
            voice: None,
        };
        // A stop pressed while the sound still went on ends it too.
        let begun = Line {
            was: None,
            ..line.clone()
        };
        let over = !self.all_waiting().is_empty() || self.ended_since(&begun);
        let Some(cut) = cut.filter(|cut| !cut.unheard && !over) else {
            self.nothing_to_say(&line.line).await;
            self.decides_nothing(&line.line, quiet::NO_WORDS);
            return None;
        };
        line.cut = Some(cut);
        let (heard, _) = self.answer_as(line, &ids, &begun).await;
        Some(heard)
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
            let id = line.line.clone();
            let better = read_better(self, line, read);
            if better.is_none() {
                self.had_no_words(&id);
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

    /// `line`, which only the stream took as for the lamp, had no words in it: the talk begun for it
    /// is not said.
    fn had_no_words(&self, line: &str) {
        eprintln!("pai-mind: line {line}: no words in it when read again: not answered");
        self.drop_begun(line, "no_words");
        self.decides_nothing(line, quiet::NO_WORDS);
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
                let id = read.line.clone();
                read_better(self, one.line, read).map_or(Reread::NoLine(id), Reread::Answered)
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
    /// everybody who follows a line, but of `answering`: those lines' own answer tells it.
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
                    gone.push((one.line.line.clone(), why, one.decided));
                    false
                }
                None => true,
            });
        }
        for (line, why, decided) in gone {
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

    /// Tells what became of `line`, to which nothing is said or done, and why (`mind/decision`): whoever
    /// follows a line by its id hears of each one that is the lamp's, without waiting for another line.
    fn decides_nothing(&self, line: &str, why: &str) {
        self.publish_soon(Decision {
            id: new_id("d"),
            cause: "line".to_owned(),
            cause_id: line.to_owned(),
            also: Vec::new(),
            acts: Vec::new(),
            said: false,
            says: Vec::new(),
            quiet: Some(why.to_owned()),
            withheld: None,
            over: None,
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

    /// Whether a line is being answered, or its answer is still being said.
    async fn still_answering(&self) -> bool {
        if self.answering.load(Ordering::SeqCst) > 0 {
            return true;
        }
        let senses = self.senses.clone();
        let world = tokio::task::spawn_blocking(move || senses.world()).await;
        let world = world.ok().flatten();
        world.as_ref().and_then(crate::talk_in).is_some()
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
        let turn = self.newest.fetch_add(1, Ordering::SeqCst) + 1;
        let id = new_id("d");
        let answers = line.line.clone();
        let said_us = line.said_us();
        let called = line.why != Some(CalledWhy::ForMe);
        let care = line.care && !line.is_note();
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
            asked: called && !line.is_note(),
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
                self.keep_said(&answers, said_us, said);
                let _ = over_tx.send(match said {
                    Said::Whole => Some(AnswerOver::Whole),
                    Said::Cut(_) => Some(AnswerOver::Cut),
                    Said::Nothing | Said::Unheard => None,
                });
                let whole = matches!(said, Said::Whole | Said::Nothing);
                let whole = whole && newest() && !ended();
                self.sleep_after(&answers, whole, newest).await;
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
            };
            mind.hear_aloud(note).await;
        });
    }

    /// Puts the lamp to sleep, if somebody asked for that in `line` and its answer was said `whole`. The
    /// gate is asked only now: a mute ends every answer begun before it ([`Self::ended_since`]), and
    /// what a person asked for that waits for the voice, a timer that is due, so that is told first. A
    /// stop meanwhile ends that one, and the lamp sleeps: they had heard its good night. With a newer
    /// line, no longer `newest`, they talk with it again, and it stays awake; a program's note is no line
    /// of theirs. That line is told so, as is the next one of an answer that was cut or a gate that refused.
    async fn sleep_after(&self, line: &str, whole: bool, newest: impl Fn() -> bool) {
        let Some(sleep) = (self.to_sleep.lock().ok())
            .and_then(|mut asked| asked.take_if(|asked| asked.line == line))
        else {
            return;
        };
        if whole && self.asked_beside(line).await {
            const WAITS: &str = "you have said good night, and sleep once something they asked for before has been \
                 told. If they speak to you before that, as now, you are still awake and stay so.";
            self.held.not_done(line, &sleep.call, "waits", Some(WAITS));
            while newest() && self.asked_beside(line).await {
                tokio::time::sleep(LOOK_EVERY).await;
            }
            if !newest() {
                eprintln!("pai-mind: line {line}: asked to sleep, and a newer line came first");
                return;
            }
        }
        let slept = if whole {
            let (actors, ask) = (self.actors.clone(), sleep.ask);
            tokio::task::spawn_blocking(move || crate::acts::sleep(actors.as_ref(), &ask))
                .await
                .unwrap_or_else(|_| Err("failed".to_owned()))
        } else {
            Err(crate::rules::why::CUT.to_owned())
        };
        if let Err(why) = slept {
            eprintln!("pai-mind: line {line}: asked to sleep, and still awake: {why}");
            let awake = if whole {
                "you said you would sleep and did not: you are still awake, and hear and see as before."
            } else {
                "your answer was cut before its end, so you are still awake."
            };
            self.held.not_done(line, &sleep.call, &why, Some(awake));
        } else {
            self.held.done(line, &sleep.call);
        }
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
    /// Something a person asked for that waits for the voice meanwhile ("your tea is ready", in a
    /// long story), or what a part of the lamp has to say, is told as the sentence under way ends: the
    /// talk ends there, `pai-act` gives the turn to what waits, and the rest is said after it as a talk
    /// of its own (contract 0.275).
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
            before: 0,
            written: Some(written),
            end: None,
            went_out: String::new(),
            trouble: None,
        };
        self.no_moment.store(false, Ordering::SeqCst);
        // What was heard of the parts before this one.
        let (mut part, mut heard) = (1, 0);
        let said = loop {
            let kept = (&mut *taken, &mut *place);
            match self.say_part(talk, part, &on, &mut left, kept).await {
                Part::GaveWay(more) => {
                    heard += more;
                    if let Ok(mut way) = self.on_its_way.lock()
                        && let Some(way) = way.as_mut().filter(|way| way.line == talk.answers)
                    {
                        way.heard = heard;
                    }
                }
                Part::Over(Said::Whole) => break Said::Whole,
                Part::Over(Said::Cut(more)) => break Said::Cut(more.map(|more| heard + more)),
                Part::Over(said) if part == 1 => break said,
                // Parts that ran out before anybody heard them, and then this one was let go of.
                Part::Over(Said::Nothing | Said::Unheard) if heard == 0 => break Said::Unheard,
                Part::Over(Said::Nothing | Said::Unheard) => break Said::Cut(Some(heard)),
            }
            part += 1;
        };
        self.no_moment.store(false, Ordering::SeqCst);
        said
    }

    /// Says what is `left` of `talk` to say, its part `part`: to its end, or up to the end of a
    /// sentence where it gives way.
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
        let way = self.gives_way(talk);
        tokio::pin!(over, way);
        let (mut begun, mut n) = (false, 0);
        let mut begins_by = Instant::now();
        // What the voice was given of it.
        let (mut given, mut marks) = (String::new(), Vec::new());
        let went = loop {
            while let Ok(more) = left.words.try_recv() {
                left.text.push_str(&more);
            }
            if left.text.is_empty() && left.open {
                tokio::select! {
                    went = &mut over, if begun => break Ends::Went(went),
                    () = self.ended(on) => break Ends::Off,
                    at = &mut way, if begun => break Ends::GivesWay(at),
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
                    }
                    left.text.push_str(&words);
                    left.trouble = Some(Trouble::Line(line));
                }
            }
            if !on() {
                break Ends::Off;
            }
            let at = left.text.floor_char_boundary(TalkPiece::MOST_BYTES);
            let rest = left.text.split_off(at);
            let last = !left.open && rest.is_empty();
            let text = std::mem::replace(&mut left.text, rest);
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
                talk: id.clone(),
                n,
                text,
                marks: new.iter().map(|(mark, _)| mark.clone()).collect(),
                ended: last.then_some(ended),
                why: limit.map(|_| TalkPiece::USAGE_LIMIT.to_owned()),
                back_at: limit.flatten(),
                // Known before any of those words are written ([`Self::may_say_a_sign_in`]).
                withheld: (self.untold([&talk.answers.to_owned()]))
                    .map(|_| pai_msgs::memory_record::Withheld::SignIn),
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
                                heard: 0,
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
                let mut room = true;
                break loop {
                    tokio::select! {
                        went = &mut over => break Ends::Went(went),
                        () = self.ended(on) => break Ends::Off,
                        at = &mut way, if room => {
                            // Its last sentence ends the talk by itself.
                            room = !split_at(&given, at).1.trim().is_empty();
                            if room {
                                break Ends::GivesWay(at);
                            }
                        }
                    }
                };
            }
        };
        if !begun {
            return Part::Over(Said::Nothing);
        }
        let went = match went {
            Ends::Went(Some(went)) => Some(went),
            Ends::GivesWay(at) => {
                self.take_back(&first).await;
                let by = Instant::now() + crate::acts::ASK_LIMIT;
                let went = self.how_it_went(&first, by).await;
                // One the person cut in that same moment is theirs, and has no more to say.
                let theirs = (self.actors.outcome(&first, Instant::now()))
                    .is_some_and(|end| crate::repair::cut_by_the_person(&end));
                if matches!(went, Some((Went::Cut, _))) && !theirs {
                    return Part::GaveWay(left.go_on_from(&given, at, marks));
                }
                went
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
        if matches!(went, Some((Went::Dropped, _)))
            && on()
            && self.ran_out(&first).await
            && self.still_good(left.made.as_ref()).await
        {
            self.no_moment.store(true, Ordering::SeqCst);
            return Part::GaveWay(left.go_on_from(&given, 0, marks));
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
        } else if let Some((Went::Did, _)) = went
            && left.trouble == Some(Trouble::Line(trouble::OFFLINE))
        {
            self.say_when_online_again();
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

    /// Whether an answer `made` a while ago is still to be said. Not after a forget since, as its words may be of what was
    /// forgotten; one that answers "forget that" is made after its own. Not with nobody there, and not once somebody
    /// is there who wasn't: they didn't hear the question. In a private room everybody may hear everything.
    async fn still_good(&self, made: Option<&Made>) -> bool {
        let world = self.world().await.unwrap_or_default();
        let known = |who: &String| made.is_none_or(|made| made.before_whom.contains(who));
        made.is_none_or(|made| made.forgot_us == self.senses.forgot_us())
            && world["here"]["someone"] != false
            && (self.senses.private_room() || crate::looked::in_view(&world).iter().all(known))
    }

    /// Whether something a person asked for, and not in `line`, has the voice's turn or waits for it.
    async fn asked_beside(&self, line: &str) -> bool {
        let (senses, line) = (self.senses.clone(), line.to_owned());
        tokio::task::spawn_blocking(move || senses.asked_beside(&line))
            .await
            .unwrap_or(false)
    }

    /// Returns as a sentence of `talk` ends while something else that is to be told waits for the voice
    /// ([`crate::Senses::asked_beside`]): how many characters of the words said now there are up to
    /// there. Never for an answer to words that may mean harm, nor while the line with a place to turn is to come at the end of this
    /// one, whoever says it ([`Mind::place_told`]): what waits comes after that.
    async fn gives_way(&self, talk: &Talk<'_>) -> u32 {
        loop {
            let (senses, line) = (self.senses.clone(), talk.answers.to_owned());
            let ends = tokio::task::spawn_blocking(move || {
                let its = senses.asked_beside(&line) && senses.answering_now() == Some(line);
                its.then(|| senses.sentence_ends()).flatten()
            });
            match ends.await.ok().flatten() {
                // It ends before the next look.
                Some((at, left))
                    if left <= LOOK_EVERY && !talk.care && !self.place_told().follows =>
                {
                    tokio::time::sleep(left).await;
                    return at;
                }
                _ => tokio::time::sleep(LOOK_EVERY).await,
            }
        }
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
        let said = self.say_line(talk.answers, talk.lines, words).await;
        if said && place.is_none() && line == trouble::OFFLINE {
            self.say_when_online_again();
        }
        said
    }

    /// Says `words`, all there is of a talk of its own that answers `line`, and tells whether they were
    /// heard whole.
    async fn say_line(&self, line: &str, lines: &[String], words: String) -> bool {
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
            talk: id.clone(),
            n: 1,
            text: words,
            marks: Vec::new(),
            ended: Some(AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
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

    /// The lamp said that it can't reach the internet and will be back: once it can again, it says so,
    /// if somebody is there to hear it. Not when a line was said to it since: that one's answer shows it.
    fn say_when_online_again(&self) {
        let Some(mind) = self.me.upgrade() else {
            return;
        };
        let turn = self.newest.load(Ordering::SeqCst);
        tokio::spawn(async move {
            while mind.senses.online() != Some(true) {
                tokio::time::sleep(ONLINE_EVERY).await;
                if mind.newest.load(Ordering::SeqCst) != turn {
                    return;
                }
            }
            let there = mind.world().await;
            if there.is_some_and(|world| world["people_in_view"].as_u64().unwrap_or(0) > 0) {
                let words = trouble::in_language(trouble::BACK_ONLINE, &mind.senses.place().1);
                mind.say_line("", &[], words.to_owned()).await;
            }
        });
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
                .say_line(line, &[line.to_owned()], words.to_owned())
                .await;
        }
        // That talk may be refused before the voice has it. This says of the line what is said of every other.
        self.publish(Decision {
            id: new_id("d"),
            cause: "line".to_owned(),
            cause_id: line.to_owned(),
            also: Vec::new(),
            acts: Vec::new(),
            said,
            says: Vec::new(),
            quiet: (!said).then(|| quiet::NO_WORDS.to_owned()),
            withheld: None,
            over: said.then_some(AnswerOver::Whole),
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
            talk: id.clone(),
            n: 1,
            text: String::new(),
            marks: Vec::new(),
            ended: Some(ended),
            why: None,
            back_at: None,
            withheld: None,
        };
        let _ = self.say_piece(&talk, piece).await;
    }

    /// One piece given to the action layer: nothing, or the refusal's code.
    async fn say_piece(&self, talk: &Talk<'_>, piece: TalkPiece) -> Result<(), String> {
        let actors = self.actors.clone();
        let (cause, answers) = (talk.id.to_owned(), talk.answers.to_owned());
        let call_id = crate::moment::say_id(&piece.talk, piece.n);
        let taken = tokio::task::spawn_blocking(move || {
            actors.say_piece(&call_id, &cause, &piece, &answers)
        })
        .await
        .unwrap_or_else(|_| Err("failed".to_owned()));
        if let Err(why) = &taken {
            eprintln!("pai-mind: {}: no more of it is taken: {why}", talk.id);
        }
        taken
    }

    /// The talk whose first piece was asked as `first` ends here: no more of it is written.
    async fn take_back(&self, first: &str) {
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
    /// by `by`: by the voice (`robot/outcome`), an event that may be lost, or else by the lamp's last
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
    /// The line may mean harm to themselves: its answer is said in one ([`Mind::gives_way`]).
    care: bool,
    /// It answers somebody's words of need, and is no note.
    to_them: bool,
    /// Every line it answers.
    lines: &'a [String],
    marks: Option<WordMarks>,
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
    /// The characters of the parts before this one.
    before: u32,
    /// How the writing ended, once it is known.
    written: Option<oneshot::Receiver<Written>>,
    end: Option<Written>,
    /// The words the voice was given, those of the parts before this one with them: each once.
    went_out: String,
    /// What it says of the model that failed, once it has, whichever part it stands in: these words are
    /// whole.
    trouble: Option<Trouble>,
}

impl Left {
    /// The next of the words, as they are written.
    async fn more(&mut self) {
        match self.words.recv().await {
            Some(more) => self.text.push_str(&more),
            None => self.open = false,
        }
    }

    /// The marks put since the piece before, each before the words it stands in, counted over this
    /// part's own words.
    fn take_marks(&mut self, talk: &Talk<'_>) -> Vec<crate::Marked> {
        let new = talk.marks.as_ref().and_then(|marks| marks.lock().ok());
        let new = new.map_or_else(Vec::new, |mut marks| std::mem::take(&mut *marks));
        let mut marks = std::mem::take(&mut self.marks);
        marks.extend(new.into_iter().map(|(mut mark, request)| {
            mark.at = mark.at.saturating_sub(self.before);
            (mark, request)
        }));
        marks
    }

    /// The part `given` to the voice gave way after its first `at` characters: the rest of it, with
    /// its `marks`, is to be said yet. How many characters of it were heard, spaces left out.
    fn go_on_from(&mut self, given: &str, at: u32, marks: Vec<crate::Marked>) -> u32 {
        let (said, rest) = split_at(given, at);
        let next = rest.trim_start();
        let cut = (given.chars().count() - next.chars().count()) as u32;
        self.text.insert_str(0, next);
        self.went_out
            .truncate(self.went_out.len().saturating_sub(next.len()));
        self.before += cut;
        // The feeling that holds there is told again before the rest, for the voice begins anew. Its move was made.
        let mut feelings = (marks.iter()).filter(|(mark, _)| mark.holds && mark.at <= cut);
        let holds = feelings.next_back().map(|(mark, _)| mark.clone());
        let holds = holds.filter(|mark| mark.at < at && mark.voice.is_some());
        let still = marks.into_iter().filter(|(mark, _)| mark.at >= at);
        self.marks = (holds.into_iter().map(|mark| (mark, None)))
            .chain(still)
            .map(|(mut mark, request)| {
                mark.at = mark.at.saturating_sub(cut);
                (mark, request)
            })
            .collect();
        said.chars().filter(|c| !c.is_whitespace()).count() as u32
    }
}

/// `words` where their first `at` characters end.
fn split_at(words: &str, at: u32) -> (&str, &str) {
    let end = words.char_indices().nth(at as usize);
    words.split_at(end.map_or(words.len(), |(end, _)| end))
}

/// What was so as an answer was made ([`Mind::still_good`]).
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
    /// The rest is said in a part of its own: after something a person asked for, or as the voice had no moment for it.
    /// How much of it was heard, spaces left out.
    GaveWay(u32),
}

/// What ends a part of a talk.
enum Ends {
    /// The voice, or none when its word was lost.
    Went(Option<(Went, Option<u32>)>),
    /// A newer line, or a stop.
    Off,
    /// The talk itself, after so many characters, for what waits.
    GivesWay(u32),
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
    line.earlier = older.iter().map(earlier).collect();
    Some(line)
}

/// `line` as one that goes beside a newer.
fn earlier(line: &Line) -> EarlierLine {
    EarlierLine {
        line: line.line.clone(),
        words: line.words.clone(),
        who: line.who,
        called: Called {
            open: true,
            why: line.why,
        },
        start_us: line.start_us,
        early: line.early,
        voice: line.voice,
        face: line.face.clone(),
    }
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
