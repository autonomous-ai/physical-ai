//! The stand-in voice's `voice/say` on the bus, as the real voice serves it
//! (`pai-speak`), for the virtual lamp's own parts: the
//! mind's words at a moment above all, which have no other way to be said.
//! A goal is a line (`text`), taken and said in its turn, one line at a time
//! with the say socket's. A goal with a `cause` or a `claim` is a Brain v3
//! ask (`docs/brain-v3-contract.md`, "An ask, a claim, an outcome"): checked
//! at the door, and once taken ended with exactly one end on `act/progress` under
//! its call id, on the bus's clock (the scene's, on a scene). A claimed ask
//! below a claim a say holds now is refused, `outranked`, and told `dropped`
//! by the holder. Only closed codes cross the bus: the words go on
//! `voice/line` and the local echo channel `voice/saying`, as the real voice's do.
//!
//! A talk comes in pieces (`talk`, `n`; contract 0.153). The stand-in has no
//! streaming voice: it gathers them and says the talk once its last piece is
//! in ([`crate::brain`]). One with no `answers_line` is a remark, under its
//! own name. Which line is being answered is told on `voice/now`, as the real
//! voice tells it: from the line's settled verdict until its talk ends.
//!
//! Who asks is told by the parts' table (`pai_bus::sim_units`), as a lamp's
//! kernel would: the door lists the real voice's callers, so the mind may take
//! back a talk it began ([`CALLERS`]). A claim is held to what the voice takes
//! from the mind (`person` only with a cause).

use super::{State, locked, tell, tell_worded, utter};
use crate::{brain::Break, phonon_say::Phonon};
use pai_bus::{
    Bus, Publisher,
    action::{Goal, Outcome, Server},
    service::Writer,
};
use pai_msgs::{
    ActProgress, ActRequest, ActSort, Actor, AnswerEnd, CallKind, CallVerdict, CalledWhy, Claim,
    GateMaySay, GateStop, HearingTurn, OwnSound, Priority, Ring, RobotOutcome, SaidLine, Speech,
    TalkPiece, TurnState, VoiceNow, VoicePhrase, Went,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    cell::Cell,
    io,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

/// The action's name and type, as the real voice serves it.
pub const NAME: &str = pai_msgs::SAY_ACTION;
pub const TYPE: &str = "pai_msgs/Say";
/// A say's act, by name, on `act/progress`, as the real voice names it.
const WHAT: &str = "say";
/// How long the real voice's `hm` and `waking` last (`pai-speak`, `own_sound`).
const HM_MS: u32 = 360;
const WAKING_MS: u32 = 620;
/// And a timer's ring, 0.8 s.
const RING_MS: u32 = 800;
/// Who may ask it, as the real voice lists them. A caller let in
/// as the same user has no unit, and an action's goal can be ended only by the unit that asked it.
const CALLERS: [Writer; 7] = [
    Writer::new("pai-control.service", "pai"),
    Writer::new("pai-cloud.service", "pai"),
    Writer::new("pai-body.service", "pai"),
    Writer::new("pai-skills.service", "pai"),
    Writer::new("pai-seen.service", "pai"),
    Writer::new("pai-mind.service", "pai"),
    Writer::new("pai-act.service", "pai"),
];
/// Why a say a person stopped ended, as the real voice says it.
const INTERRUPTED: &str = "user_interrupted";
/// A person, as an end names them.
const PERSON: &str = "person";
/// Why one ended that the gate doesn't let be said, as `pai-speak` says it.
const SHUT: &str = "shut";
/// How long a called line waits for its talk before the stand-in takes the
/// mind for gone.
const ANSWER_WAIT: Duration = Duration::from_secs(20);
/// The most a line that somebody cut waits for theirs to be over.
const LINE_OPEN_MOST: Duration = Duration::from_secs(20);
/// How long the door waits for a goal before it looks at its cancels and
/// ends again.
const POLL: Duration = Duration::from_millis(20);

/// A Brain v3 ask taken with its line: its id, cause and claim.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ask {
    pub id: String,
    pub cause: Option<String>,
    pub claim: Option<Claim>,
}

/// The clock a claim made on this host is on: the kernel's boot, or `host`
/// where the bus knows none (macOS), as `pai-mind` names it.
fn host_clock() -> &'static str {
    pai_bus::kernel_boot_id().unwrap_or("host")
}

impl Ask {
    /// The ask of a goal that is refused, however little of it can be read.
    fn named(goal: &Goal) -> Option<Self> {
        let given = |field: &str| goal.body.get(field).filter(|value| !value.is_null());
        let cause = given("cause");
        (pai_msgs::is_id(&goal.call_id) && (cause.is_some() || given("claim").is_some())).then(
            || Self {
                id: goal.call_id.clone(),
                cause: (cause.and_then(Value::as_str))
                    .filter(|cause| pai_msgs::is_id(cause))
                    .map(str::to_owned),
                claim: None,
            },
        )
    }
}

/// The ask goal `call_id`'s `body` carries, checked at `now_us` on the
/// host's clock: none for today's, with neither a cause nor a claim; or why
/// it is refused, as a closed code (the real voice's `Ask::admit`).
pub(super) fn admit(call_id: &str, body: &Value, now_us: u64) -> Result<Option<Ask>, &'static str> {
    let cause = match body.get("cause") {
        None | Some(Value::Null) => None,
        Some(Value::String(cause)) if pai_msgs::is_id(cause) => Some(cause.clone()),
        Some(_) => return Err("invalid_cause"),
    };
    let claim = match body.get("claim") {
        None | Some(Value::Null) => None,
        Some(claim) => {
            Some(serde_json::from_value::<Claim>(claim.clone()).map_err(|_| "invalid_claim")?)
        }
    };
    if cause.is_none() && claim.is_none() {
        return Ok(None);
    }
    if !pai_msgs::is_id(call_id) {
        return Err("invalid_ask_id");
    }
    if let Some(claim) = &claim {
        if claim.check().is_err() || !pai_msgs::is_code(&claim.source) {
            return Err("invalid_claim");
        }
        if claim.priority == Priority::Person && cause.is_none() {
            return Err("person_needs_cause");
        }
        if claim.clock_id != host_clock() {
            return Err("claim_other_clock");
        }
        if claim.until_us <= now_us {
            return Err("claim_expired");
        }
        if claim.until_us - now_us > Claim::MOST_US {
            return Err("claim_too_long");
        }
    }
    Ok(Some(Ask {
        id: call_id.to_owned(),
        cause,
        claim,
    }))
}

/// The highest claim among `held` that holds at `now_us` and is above
/// `ask`'s: the holder an ask that cannot be taken names.
fn outranked_by<'a>(
    ask: &Ask,
    held: impl Iterator<Item = &'a Ask>,
    now_us: u64,
) -> Option<&'a Claim> {
    let mine = ask.claim.as_ref()?.priority;
    held.filter_map(|other| other.claim.as_ref())
        .filter(|claim| claim.holds_at(host_clock(), now_us) && claim.priority > mine)
        .max_by_key(|claim| claim.priority)
}

/// How a taken say ended: begun or not, and why it stopped, if it did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Ended {
    pub begun: bool,
    pub stopped: Option<&'static str>,
    /// Of a talk: how many of its characters were heard.
    pub heard: Option<u32>,
}

/// Its one outcome's kind, reason and by: said whole is `did`; stopped by
/// its asker is `cut` once begun and `dropped` before; begun too late is
/// `dropped`, `expired`.
pub(super) fn went(ended: Ended, ask: &Ask) -> (Went, Option<String>, Option<String>) {
    let asker = ask.claim.as_ref().map(|claim| claim.source.clone());
    match (ended.begun, ended.stopped) {
        (true, None) => (Went::Did, None, None),
        (true, Some(INTERRUPTED)) => (
            Went::Cut,
            Some(INTERRUPTED.to_owned()),
            Some(PERSON.to_owned()),
        ),
        (true, Some(why)) => (Went::Cut, Some(why.to_owned()), asker),
        (false, Some("cancelled")) => (Went::Dropped, Some("cancelled".to_owned()), asker),
        (false, Some(INTERRUPTED)) => (
            Went::Dropped,
            Some(INTERRUPTED.to_owned()),
            Some(PERSON.to_owned()),
        ),
        (false, why) => (
            Went::Dropped,
            Some(why.unwrap_or("dropped").to_owned()),
            None,
        ),
    }
}

/// What a line is said with: the voice's `voice/line` and `voice/state`, its
/// bus, and Phonon when the container speaks through it.
#[derive(Clone)]
struct Voices {
    lines: Arc<Mutex<Publisher>>,
    state: Arc<Mutex<State>>,
    bus: Bus,
    phonon: Option<Arc<Phonon>>,
    /// Where a talk's words and phrases are told, and its request number.
    talks: Arc<TalkTopics>,
    /// The answer that sounds now, where a call may come in between its sentences.
    answer: Arc<Mutex<Option<Arc<Break>>>>,
    /// What begins to sound, by its cancel, and when.
    begun: mpsc::Sender<(Arc<AtomicBool>, u64)>,
}

impl Voices {
    /// What `cancelled` takes back begins to sound now: whoever asked for it is told ([`Door::begun`]).
    fn begins(&self, cancelled: &Arc<AtomicBool>) -> u64 {
        let at_us = self.bus.now().monotonic_us;
        let _ = self.begun.send((Arc::clone(cancelled), at_us));
        at_us
    }
}

struct TalkTopics {
    said: Mutex<Publisher>,
    phrases: Mutex<Publisher>,
    sound: Mutex<crate::brain::Sound>,
    request: AtomicU64,
}

/// A talk whose pieces are still coming.
#[derive(Clone, Debug, Default)]
struct Talk {
    id: String,
    /// The heard line it answers, or its own name for a remark.
    line: String,
    remark: bool,
    /// The latest it may begin, on the host's clock.
    start_by: Option<u64>,
    /// The number its next piece has.
    next: u32,
    words: crate::brain::Answer,
    ended: Option<AnswerEnd>,
    /// Nothing may come between its sentences.
    unbroken: bool,
    /// It may come between two sentences of an answer ([`comes_between`]).
    between: bool,
    /// Somebody said another line to the lamp ([`Now::lets_go`]), or stop: not begun, it isn't said.
    let_go: Arc<AtomicBool>,
}

impl Talk {
    /// Takes `piece`; one taken already is taken again, its words said once.
    fn take(&mut self, piece: TalkPiece) -> Result<(), &'static str> {
        if piece.n < self.next {
            return Ok(());
        }
        if piece.n > self.next || self.ended.is_some() {
            return Err("piece_missing");
        }
        self.next += 1;
        self.words.marks.extend(piece.marks);
        self.words.words.push_str(&piece.text);
        self.ended = piece.ended;
        self.unbroken |= piece.unbroken;
        Ok(())
    }
}

/// One say taken and not yet ended.
struct Taken {
    goal: String,
    ask: Option<Ask>,
    asked_us: u64,
    cancel: Arc<AtomicBool>,
    talk: Option<Talk>,
    /// A person set it to sound at its time.
    rings: bool,
    /// Why it ended and by whom, where that isn't its asker's own taking back.
    ended_by: Option<(&'static str, &'static str)>,
    /// A person told the lamp to stop or to wait since it was asked.
    quieted: bool,
}

/// Who ends an ask of `asked_us` by what the lamp `may` say, if anybody, as `Saying::goes_by` of `pai-speak` has it: a person,
/// for as long as they want quiet, and in a fault the gate.
fn shut_by(may: &GateMaySay, asked_us: u64, rings: bool, begun: bool) -> Option<&'static str> {
    let unheard = !begun && !may.lets(rings);
    (unheard || may.ends(asked_us)).then(|| may.ends_before_us.map_or("pai-gate", |_| PERSON))
}

impl Taken {
    /// Ends it, if the lamp may not say it any more. What ended it before keeps the word.
    fn goes_by(&mut self, may: &GateMaySay, done: &mpsc::Sender<(String, Ended)>, state: &State) {
        if self.cancel.load(Ordering::SeqCst) {
            return;
        }
        let begun = state.says(&self.cancel);
        if let Some(by) = shut_by(may, self.asked_us, self.rings, begun) {
            self.ends((SHUT, by), done);
        }
    }

    fn ends(&mut self, by: (&'static str, &'static str), done: &mpsc::Sender<(String, Ended)>) {
        self.ended_by = Some(by);
        self.cancel.store(true, Ordering::SeqCst);
        self.nobody_says(done);
    }

    /// Ended with its last piece not in, nobody is saying it: this is its end.
    fn nobody_says(&self, done: &mpsc::Sender<(String, Ended)>) {
        if self.talk.as_ref().is_some_and(|talk| talk.ended.is_none()) {
            let _ = done.send((self.goal.clone(), not_begun("cancelled", Some(0))));
        }
    }

    /// Its talk, if it is one of `those`, isn't said any more unless it has begun.
    fn let_go(&self, done: &mpsc::Sender<(String, Ended)>, those: impl Fn(&Talk) -> bool) {
        let Some(talk) = self.talk.as_ref().filter(|talk| those(talk)) else {
            return;
        };
        talk.let_go.store(true, Ordering::SeqCst);
        // With its last piece not in, nobody is saying it.
        if talk.ended.is_none() {
            let _ = done.send((self.goal.clone(), not_begun(INTERRUPTED, Some(0))));
        }
    }
}

/// Says `body`'s line once its turn comes, unless `cancelled` first or its
/// time to start (`start_before_us` on the host's clock, its claim's
/// `until_us`, `expires_in_ms` from `taken`) is past by then.
fn speak(
    body: &Value,
    ask: Option<&Ask>,
    taken: Instant,
    cancelled: &Arc<AtomicBool>,
    voices: &Voices,
) -> Ended {
    // Over before it is looked at: an act's own waits for no turn, where that is seen of the others.
    if cancelled.load(Ordering::SeqCst) {
        return not_begun("cancelled", None);
    }
    if body["act"] == true {
        return speak_for_an_act(body, ask, cancelled, voices);
    }
    let turn = Arc::clone(&locked(&voices.state).turn);
    let start_by = [
        body["start_before_us"].as_u64(),
        ask.and_then(|ask| ask.claim.as_ref())
            .map(|claim| claim.until_us),
    ];
    let late = || {
        start_by
            .into_iter()
            .flatten()
            .any(|by| pai_ipc::monotonic_us() >= by)
            || body["expires_in_ms"]
                .as_u64()
                .is_some_and(|ms| taken.elapsed() >= Duration::from_millis(ms))
    };
    // The mind's own line, which answers nobody, waits while anyone is heard, for as long as it may begin.
    // What a person asked to be told of, as a due reminder, starts in a pause of the talk.
    // A warning waits for nobody, whoever asks for it, as `pai-speak` has it.
    let warns = body[ActRequest::WARNS] == true;
    let own = body["skill"] == "mind" && !body["answers_line"].is_string() && !warns;
    let quiet = its_moment(ask, voices);
    // A skill's lets whoever says a line finish, as `pai-speak` does.
    let skills = body["skill"] != "mind" && !warns;
    let answers = body["answers_line"].as_str().unwrap_or_default();
    let over_them = || skills && anothers_line(&voices.bus, answers);
    let ready = || late() || (!own || quiet()) && !over_them();
    let between = (warns || comes_between(body, ask)).then_some(voices);
    let Some(_turn) = its_turn(&turn, cancelled, ready, between) else {
        return not_begun("cancelled", None);
    };
    if late() {
        return not_begun("expired", None);
    }
    if rings_alone(body) {
        // It has no words, and says so: by that the mind knows that it rang and told nothing.
        return Ended {
            heard: Some(0),
            ..make_a_sound(RING_MS, cancelled, voices)
        };
    }
    let at_us = voices.bus.now().monotonic_us;
    tell(&voices.lines, body, ask.map(|ask| ask.id.as_str()), at_us);
    let stopped = match (ask, body["text"].as_str()) {
        (Some(ask), Some(words)) if body["exact"] == true && body["skill"].is_string() => {
            let marks = Vec::<pai_msgs::WordMark>::deserialize(&body["marks"]).unwrap_or_default();
            crate::brain::exact_sound(
                &voices.bus,
                (words, &marks),
                &ask.id,
                (&voices.talks.phrases, &voices.talks.sound),
                body[pai_msgs::ActRequest::PRIVATE_READ] == true,
                |begun| uttered(body, cancelled, voices, begun, None),
            )
        }
        _ => uttered(body, cancelled, voices, &mut || {}, None),
    };
    let over_us = voices.bus.now().monotonic_us;
    let ask = ask.map(|ask| ask.id.as_str());
    tell_worded(&voices.lines, body, ask, over_us, stopped.is_some());
    Ended {
        begun: true,
        stopped,
        heard: None,
    }
}

/// Says an act's own sound (contract 0.256), as the real voice does: now, or not at all.
/// It is told without its tags.
fn speak_for_an_act(
    body: &Value,
    ask: Option<&Ask>,
    cancelled: &Arc<AtomicBool>,
    voices: &Voices,
) -> Ended {
    let turn = Arc::clone(&locked(&voices.state).turn);
    let Ok(_turn) = turn.try_lock() else {
        return not_begun("speaking", None);
    };
    if someone_talks(&voices.bus) {
        return not_begun("someone_talking", None);
    }
    if let Some(sound) = its_sound(body) {
        let ms = match sound {
            OwnSound::Hm => HM_MS,
            OwnSound::Waking => WAKING_MS,
            OwnSound::Breath => OwnSound::BREATH_MS,
        };
        return make_a_sound(ms, cancelled, voices);
    }
    let line = SaidLine {
        private_read: false,
        text: untagged(body["text"].as_str().unwrap_or_default()),
        by: pai_msgs::LineBy::Lamp,
        source: pai_msgs::LineSource::Cached,
        app: None,
        request: None,
        cut: false,
        scope: None,
        ask: ask.map(|ask| ask.id.clone()),
        own: None,
        answers: None,
    };
    let at_us = voices.bus.now().monotonic_us;
    let _ = locked(&voices.lines).publish_json(at_us, &line);
    let sound = json!({"text": line.text, "exact": true});
    Ended {
        begun: true,
        stopped: uttered(&sound, cancelled, voices, &mut || {}, None),
        heard: None,
    }
}

/// The lamp's own sound that `body` asks for (contract 0.304).
fn its_sound(body: &Value) -> Option<OwnSound> {
    OwnSound::deserialize(&body["sound"]).ok()
}

/// A timer that rings with no words, as `pai-speak` takes it from the mind: they are on the phone.
fn rings_alone(body: &Value) -> bool {
    body[Ring::ARG] == json!(Ring::Timer)
        && body[pai_msgs::ActRequest::RINGS] == true
        && (["talk", "text", "file", "sound"].iter()).all(|has| body.get(has).is_none())
}

/// A sound of the lamp's own is no speech: `voice/state` stays as it is and no line is told. It takes
/// its time, silently, and a stop cuts it.
fn make_a_sound(ms: u32, cancelled: &Arc<AtomicBool>, voices: &Voices) -> Ended {
    locked(&voices.state).sounds(cancelled);
    voices.begins(cancelled);
    super::wait(Duration::from_millis(ms.into()), cancelled);
    let by_a_person = locked(&voices.state).over(cancelled);
    let cut = cancelled.load(Ordering::SeqCst).then_some("cancelled");
    Ended {
        begun: true,
        stopped: if by_a_person { Some(INTERRUPTED) } else { cut },
        heard: None,
    }
}

/// `text` without what stands in square brackets, which only tells a voice how to say it.
fn untagged(text: &str) -> String {
    let mut open = false;
    let kept = text.chars().filter(|c| {
        let tag = open || *c == '[';
        open = tag && *c != ']';
        !tag
    });
    kept.collect::<String>().trim().to_owned()
}

fn not_begun(why: &'static str, heard: Option<u32>) -> Ended {
    Ended {
        begun: false,
        stopped: Some(why),
        heard,
    }
}

/// The pause the real voice starts its words for a person in.
const ANSWER_PAUSE: Duration = Duration::from_millis(300);

/// Whether words that answer no line may begin now: nobody is heard, or they are for a person
/// ([`speak`]) and who talks has paused.
fn its_moment(ask: Option<&Ask>, voices: &Voices) -> impl Fn() -> bool {
    let for_person = (ask.and_then(|ask| ask.claim.as_ref()))
        .is_some_and(|claim| claim.priority == pai_msgs::Priority::Person);
    let spoke = Cell::new(Instant::now());
    move || {
        if a_face_speaks(&voices.bus) {
            spoke.set(Instant::now());
        }
        !someone_talks(&voices.bus) || (for_person && spoke.get().elapsed() >= ANSWER_PAUSE)
    }
}

/// Whether the eyes' newest look has a face that speaks.
fn a_face_speaks(bus: &Bus) -> bool {
    let speaks = |face: &pai_msgs::Face| {
        face.speaking
            .is_some_and(|speaking| speaking.state == pai_msgs::SpeakingState::Yes)
    };
    (bus.latest(pai_msgs::Faces::TOPIC).ok().flatten())
        .filter(|look| !look.expired)
        .and_then(|look| look.parse::<pai_msgs::Faces>().ok())
        .is_some_and(|look| look.faces.iter().any(speaks))
}

/// Whether someone is talking, as `world/state` says now; no fresh view is nobody.
fn someone_talks(bus: &Bus) -> bool {
    bus.latest("world/state")
        .ok()
        .flatten()
        .filter(|view| !view.expired)
        .and_then(|view| view.parse::<Value>().ok())
        .is_some_and(|view| view["someone_talking"] == true)
}

/// Whether another line than `answers` is open, or over with words and not judged yet: `pai-speak` lets whoever
/// says it finish (`Desk::quiet`).
fn anothers_line(bus: &Bus, answers: &str) -> bool {
    let turn = (bus.latest(HearingTurn::TOPIC).ok().flatten())
        .and_then(|told| Some((told.expired, told.parse::<HearingTurn>().ok()?)));
    let Some((lapsed, turn)) = turn.filter(|(_, turn)| turn.line != answers) else {
        return false;
    };
    match turn.state {
        TurnState::GoesOn => false,
        TurnState::Ended => {
            let judged = (bus.latest(CallVerdict::TOPIC).ok().flatten())
                .and_then(|told| told.parse::<CallVerdict>().ok())
                .is_some_and(|verdict| verdict.settled && verdict.line == turn.line);
            !lapsed && turn.words != Some(false) && !judged
        }
        _ => !lapsed,
    }
}

/// Whether an ask may come between two sentences of an answer, as `pai-speak`'s door reads it (contract 0.401): `pai-act`
/// grants it so, or the mind owes it to a person and it answers no line.
fn comes_between(body: &Value, ask: Option<&Ask>) -> bool {
    let for_person = (ask.and_then(|ask| ask.claim.as_ref()))
        .is_some_and(|claim| claim.priority == Priority::Person);
    body["between"] == true || (body["answers"] == false && for_person)
}

/// The voice's turn: its own, or a break in the answer that sounds, which goes on once this is over.
enum Turn<'a> {
    Own {
        _held: std::sync::MutexGuard<'a, ()>,
    },
    Between {
        answer: Arc<Break>,
        bus: Bus,
    },
}

impl Drop for Turn<'_> {
    fn drop(&mut self) {
        if let Self::Between { answer, bus } = self {
            answer.goes_on(bus.now().monotonic_us);
        }
    }
}

/// The voice's turn once it is `ready`, one line at a time; none when `cancelled` first. One that may come `between` two
/// sentences takes its turn at the end of the one that sounds, if the answer may give way.
fn its_turn<'a>(
    turn: &'a Mutex<()>,
    cancelled: &AtomicBool,
    mut ready: impl FnMut() -> bool,
    between: Option<&Voices>,
) -> Option<Turn<'a>> {
    // The answer it waits for, and the end of the sentence that sounded when it was ready.
    let mut after: Option<(Arc<Break>, u64)> = None;
    loop {
        if cancelled.load(Ordering::SeqCst) {
            return None;
        }
        if !ready() {
            thread::sleep(POLL);
            continue;
        }
        match turn.try_lock() {
            Ok(held) => return Some(Turn::Own { _held: held }),
            Err(std::sync::TryLockError::Poisoned(poisoned)) => {
                return Some(Turn::Own {
                    _held: poisoned.into_inner(),
                });
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                if let Some(voices) = between
                    && let Some(answer) = locked(&voices.answer).clone()
                {
                    let now_us = voices.bus.now().monotonic_us;
                    if !(after.as_ref()).is_some_and(|(of, _)| Arc::ptr_eq(of, &answer)) {
                        let end_us = answer.next_end(now_us);
                        after = end_us.map(|end_us| (Arc::clone(&answer), end_us));
                    }
                    if let Some((_, end_us)) = &after
                        && answer.gives_way(*end_us, now_us)
                    {
                        return Some(Turn::Between {
                            answer,
                            bus: voices.bus.clone(),
                        });
                    }
                }
                thread::sleep(POLL);
            }
        }
    }
}

/// Speaks `body`'s line in the turn it holds, and gives what stopped it. An `answer` that gave way lasts as much longer.
fn uttered(
    body: &Value,
    cancelled: &Arc<AtomicBool>,
    voices: &Voices,
    begun: &mut dyn FnMut(),
    answer: Option<&Break>,
) -> Option<&'static str> {
    locked(&voices.state).begin(body, cancelled);
    let from_us = voices.begins(cancelled);
    begun();
    utter(body, cancelled, voices.phonon.as_deref());
    if let Some(answer) = answer {
        let over_us = voices.bus.now().monotonic_us.max(from_us);
        while !cancelled.load(Ordering::SeqCst)
            && answer.its_time(voices.bus.now().monotonic_us) < over_us
        {
            thread::sleep(POLL);
        }
    }
    let by_a_person = locked(&voices.state).end(cancelled);
    if by_a_person {
        Some(INTERRUPTED)
    } else {
        cancelled.load(Ordering::SeqCst).then_some("cancelled")
    }
}

/// Says a talk whose last piece is in, once its turn comes. As `pai-speak` does, it begins none while somebody
/// else's line is open or nobody knows yet for whom it was, and ends one unheard that had no moment to begin
/// by its time. A remark waits for its moment as an exact line does ([`speak`]) too.
fn speak_talk(
    talk: &Talk,
    ask: Option<&Ask>,
    cancelled: &Arc<AtomicBool>,
    voices: &Voices,
) -> Ended {
    let words = talk.words.words.trim();
    if words.is_empty() {
        return match talk.ended {
            Some(AnswerEnd::Whole) => Ended {
                begun: true,
                stopped: None,
                heard: Some(0),
            },
            _ => not_begun("no_answer", Some(0)),
        };
    }
    let turn = Arc::clone(&locked(&voices.state).turn);
    let late = || (talk.start_by).is_some_and(|by| pai_ipc::monotonic_us() >= by);
    let quiet = its_moment(ask, voices);
    let mut moment = false;
    let let_go = || talk.let_go.load(Ordering::SeqCst);
    let ready = || {
        moment = !anothers_line(&voices.bus, &talk.line) && (!talk.remark || quiet());
        moment || late() || let_go()
    };
    let between = talk.between.then_some(voices);
    let Some(_turn) = its_turn(&turn, cancelled, ready, between) else {
        return not_begun("cancelled", Some(0));
    };
    if let_go() {
        return not_begun(INTERRUPTED, Some(0));
    }
    if !moment {
        return not_begun("expired", Some(0));
    }
    let TalkTopics {
        said,
        phrases,
        sound,
        request,
    } = &*voices.talks;
    let request = request.fetch_add(1, Ordering::Relaxed) + 1;
    let marks = crate::brain::marks_of_trimmed(&talk.words);
    let answer = crate::brain::Said {
        of: &talk.line,
        remark: talk.remark,
        words,
        marks: &marks,
        request,
        ask: ask.map(|ask| ask.id.as_str()),
    };
    let gives_way = Arc::new(Break::default());
    let told = crate::brain::Told {
        bus: &voices.bus,
        said,
        lines: &mut |at_us, line| {
            if line.cut && locked(&voices.state).spoken_over {
                told_once_they_are_done(voices, line.clone(), at_us);
            } else {
                let _ = locked(&voices.lines).publish_json(at_us, line);
            }
        },
        phrases,
        sound,
        gives_way: &gives_way,
    };
    // Only on a scene's clock, where nothing sounds: a computer's own speech can't be held and go on.
    let may = !talk.remark
        && !talk.between
        && !talk.unbroken
        && voices.bus.this_boot() == Some(crate::scene::BOOT_ID);
    let mut stopped = None;
    let (_, heard) = crate::brain::say_answer(told, &answer, |begun| {
        let mut begins = || {
            begun();
            if may {
                gives_way.begins(voices.bus.now().monotonic_us, words);
                *locked(&voices.answer) = Some(Arc::clone(&gives_way));
            }
        };
        let body = json!({"text": words});
        stopped = uttered(&body, cancelled, voices, &mut begins, Some(&*gives_way));
        if may {
            gives_way.ends();
            *locked(&voices.answer) = None;
        }
        stopped.is_none()
    });
    Ended {
        begun: true,
        stopped,
        heard: Some(heard),
    }
}

/// Tells `line`, which somebody cut at `cut_us` by beginning to speak, once theirs is over: the real
/// voice tells the end of a talk at once, and its `voice/line` only then (3.6 s late on the test
/// lamp, 25 Dec 07:19).
fn told_once_they_are_done(voices: &Voices, line: SaidLine, cut_us: u64) {
    let (bus, lines) = (voices.bus.clone(), Arc::clone(&voices.lines));
    let mut turns = bus.subscribe_typed(HearingTurn::TOPIC, "sim_say", HearingTurn::TYPE);
    thread::spawn(move || {
        let by = Instant::now() + LINE_OPEN_MOST;
        while let Ok(turns) = &mut turns
            && Instant::now() < by
        {
            let turn = turns.recv(by.saturating_duration_since(Instant::now()));
            let Ok(turn) = turn else {
                break;
            };
            let turn = turn.and_then(|turn| turn.parse::<HearingTurn>().ok());
            if turn.is_some_and(|turn| turn.state == TurnState::Ended && turn.since_us >= cut_us) {
                break;
            }
        }
        let _ = locked(&lines).publish_json(bus.now().monotonic_us, &line);
    });
}

/// The door's own: its outcomes' publisher, on the bus's clock.
struct Door {
    server: Server,
    outcomes: pai_ipc::act_ends::ActEnds,
    bus: Bus,
}

impl Door {
    /// `ask` is the voice's until its end is told, as `pai-voice` keeps it.
    fn takes(&self, ask: &Ask, deadline: Instant) -> bool {
        let held = pai_msgs::ActHeldAsk {
            id: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Voice,
            what: WHAT.into(),
            at_us: self.bus.now().monotonic_us,
        };
        self.outcomes.holds().takes(held, deadline)
    }

    /// Says no to `goal` and tells that end when it is an ask, as `pai-voice` does (contract 0.336). A
    /// talk's later piece is none: the talk has the end.
    fn refuse(&mut self, goal: Goal, why: &str, by: Option<String>) {
        let ask = Ask::named(&goal);
        let _ = self.server.refuse(goal, why);
        if let Some(ask) = ask {
            let now_us = self.bus.now().monotonic_us;
            let end = (Went::Dropped, Some(why.to_owned()), by);
            self.tell(&ask, end, now_us, None);
        }
    }

    /// `taken` began to sound at `at_us`: its asker is told, and so is `act/progress`, as by `pai-speak`.
    fn begun(&mut self, taken: &Taken, at_us: u64) {
        let begun = json!({"event": "begun", "at_us": at_us});
        let _ = self.server.feedback(&taken.goal, &begun);
        let Some(ask) = &taken.ask else {
            return;
        };
        let ids = (ask.id.as_str(), ask.cause.as_deref());
        let took_ms = at_us.saturating_sub(taken.asked_us) / 1_000;
        let started = ActProgress::started(ids, ActSort::Speech, WHAT.into(), at_us, took_ms);
        if self.outcomes.goes_on(&started).is_err() {
            eprintln!("pai-sim: the stand-in voice's start was not said");
        }
    }

    fn tell(
        &mut self,
        ask: &Ask,
        (outcome, why, by): (Went, Option<String>, Option<String>),
        asked_us: u64,
        heard: Option<u32>,
    ) {
        let at_us = self.bus.now().monotonic_us;
        let value = RobotOutcome {
            ask: ask.id.clone(),
            cause: ask.cause.clone(),
            who: Actor::Voice,
            what: WHAT.into(),
            outcome,
            effect: None,
            changes: Vec::new(),
            why,
            by: by.filter(|_| outcome != Went::Did),
            by_ask: None,
            from: None,
            at_us,
            took_ms: at_us.saturating_sub(asked_us) / 1_000,
            undone: Vec::new(),
            heard,
        };
        debug_assert!(value.check().is_ok(), "{value:?}");
        if self.outcomes.tell(at_us, &value).is_err() {
            eprintln!("pai-sim: the stand-in voice's act/progress was not said");
        }
    }
}

/// Which line the voice answers now (`voice/now`): the one whose talk is
/// being said, or else the newest called one still to be answered.
struct Now {
    bus: Bus,
    verdicts: pai_bus::Subscriber,
    /// Where the gate asks a stop of everybody, a hand's too.
    stops: pai_bus::Subscriber,
    out: Publisher,
    waits: Option<(String, Instant)>,
    /// The newest line settled as said to the lamp.
    settled: Option<String>,
    /// Somebody said a stop or a wait since that was last looked at: when. As the gate, by the first verdict that says so.
    quieted_us: Option<u64>,
    told: Option<VoiceNow>,
}

impl Now {
    fn on(bus: &Bus) -> io::Result<Self> {
        let mut out = bus.publisher_declared(VoiceNow::TOPIC, &VoiceNow::declaration(), "voice")?;
        out.stamp_monotonic_clock();
        Ok(Self {
            bus: bus.clone(),
            verdicts: bus.subscribe_typed(CallVerdict::TOPIC, "sim_say", CallVerdict::TYPE)?,
            stops: bus.subscribe_typed(ActRequest::TOPIC, "sim_say", ActRequest::TYPE)?,
            out,
            waits: None,
            settled: None,
            quieted_us: None,
            told: None,
        })
    }

    /// The talk that answers `line` is over.
    fn over(&mut self, line: &str) {
        self.waits.take_if(|(waits, _)| waits == line);
    }

    /// Whether an answer is owed and none of it is here yet.
    fn owed(&self) -> bool {
        self.told.as_ref().is_some_and(|told| told.owed)
    }

    /// Reads the verdicts. The line it gives was just settled as said to the lamp: as `pai-speak` does
    /// (`Desk::settled`), the mind's talks that answer another and haven't begun aren't said.
    fn lets_go(&mut self) -> Option<String> {
        // `pai-act` takes a talk back for the same stop, which is here before that.
        while let Ok(Some(message)) = self.stops.recv(Duration::ZERO) {
            if let Some(stop) = GateStop::read(&message) {
                self.quieted_us = Some(stop.said());
            }
        }
        let mut newest = None;
        while let Ok(Some(message)) = self.verdicts.recv(Duration::ZERO) {
            let Ok(verdict) = message.parse::<CallVerdict>() else {
                continue;
            };
            // Said again for its second reading, it lets nothing go twice.
            if verdict.settled
                && verdict.called.open
                && self.settled.as_ref() != Some(&verdict.line)
            {
                self.settled = Some(verdict.line.clone());
                newest.clone_from(&self.settled);
            }
            if matches!(verdict.kind, Some(CallKind::Stop | CallKind::Pause)) {
                self.quieted_us = Some(verdict.ended_us.unwrap_or(verdict.at_us));
                self.waits = None;
            } else if verdict.settled
                && verdict.called.open
                && verdict.called.why != Some(CalledWhy::ForMe)
            {
                self.waits = Some((verdict.line, Instant::now()));
            }
        }
        newest
    }

    /// Tells it, on a change and once a second. `said`: the lines whose talks
    /// are taken, the oldest first.
    fn tell<'a>(&mut self, mut said: impl Iterator<Item = &'a str>) {
        self.waits
            .take_if(|(_, since)| since.elapsed() >= ANSWER_WAIT);
        let waits = self.waits.as_ref().map(|(line, _)| line.as_str());
        let answers = said.next();
        let owed = answers.is_none() && waits.is_some();
        let answers = answers.or(waits).map(str::to_owned);
        let at_us = self.bus.now().monotonic_us;
        if self.told.as_ref().is_some_and(|last| {
            last.answers == answers
                && last.owed == owed
                && at_us.saturating_sub(last.at_us) < 1_000_000
        }) {
            return;
        }
        let now = VoiceNow {
            answers,
            at_us,
            owed,
            silent: false,
            heard: None,
        };
        if self.out.publish_json(at_us, &now).is_err() {
            eprintln!("pai-sim: the line answered was not told");
        }
        self.told = Some(now);
    }
}

/// Serves `voice/say` on `asks`, forever: each line said in its turn with the
/// say socket's, told on `voice/line` and `voice/state` as theirs are, and
/// ended on `act/progress`, on `bus`. The goals are taken on `asks`, the
/// host's clock, as the mind sends them and every actor judges an ask
/// (contract 0.12); only what is said follows a scene's clock on `bus`. Served
/// on the scene's clock, an ask stamped on the host's was judged by the two
/// wall clocks, which a scene sets apart (`--at`, or played fast), and dropped
/// as stale unseen: the mind's moment then read `quiet: late`.
pub(super) fn serve(
    asks: &Bus,
    bus: &Bus,
    lines: Arc<Mutex<Publisher>>,
    state: Arc<Mutex<State>>,
    phonon: Option<Arc<Phonon>>,
) -> io::Result<()> {
    // Only the virtual lamp's own build reads the table: a test's takes its own process.
    let own = [Writer::same_user()];
    let callers = if pai_bus::sim_units::SIM_PATHS {
        &CALLERS[..]
    } else {
        &own[..]
    };
    let server = Server::bind_private(asks, NAME, TYPE, "voice", callers)?;
    serve_on(server, bus, lines, state, phonon)
}

fn serve_on(
    server: Server,
    bus: &Bus,
    lines: Arc<Mutex<Publisher>>,
    state: Arc<Mutex<State>>,
    phonon: Option<Arc<Phonon>>,
) -> io::Result<()> {
    let mut outcomes = pai_ipc::act_ends::ActEnds::on(bus, "voice")?;
    if bus.this_boot() == Some(crate::scene::BOOT_ID) {
        outcomes.stamp_monotonic_clock();
    }
    let mut door = Door {
        server,
        outcomes,
        bus: bus.clone(),
    };
    let (begun, begins) = mpsc::channel();
    let voices = Voices {
        lines,
        state,
        bus: bus.clone(),
        phonon,
        talks: Arc::new(talk_topics(bus)?),
        answer: Arc::default(),
        begun,
    };
    let mut now = Now::on(bus)?;
    let mut gate = bus.subscribe_typed(GateMaySay::TOPIC, "sim_say", GateMaySay::TYPE)?;
    // It stands until the gate says otherwise. A lamp with no gate is never muted.
    let mut may: Option<GateMaySay> = None;
    let (done, ended) = mpsc::channel::<(String, Ended)>();
    let mut active: Vec<Taken> = Vec::new();
    loop {
        // Got first and seen to last, as in `pai-speak`: its asker takes it back for what it heard, which is here by now.
        let taken_back = door.server.recv_cancel(Duration::ZERO).ok().flatten();
        while let Ok(Some(message)) = gate.recv(Duration::ZERO) {
            let said = message.parse::<GateMaySay>().ok();
            may = said.filter(|may| may.check().is_ok()).or(may);
        }
        if let Some(may) = &may {
            let state = locked(&voices.state);
            for taken in &mut active {
                taken.goes_by(may, &done, &state);
            }
        }
        if let Some(line) = now.lets_go() {
            for taken in &mut active {
                let its_cause = taken.ask.as_ref().and_then(|ask| ask.cause.as_ref());
                if its_cause == Some(&line) {
                    continue;
                }
                let another = taken.talk.as_ref().is_some_and(|talk| talk.line != line);
                let ended = taken.cancel.load(Ordering::SeqCst);
                if another && !ended && locked(&voices.state).says(&taken.cancel) {
                    // The words it was said over: they talk now.
                    taken.ends((INTERRUPTED, PERSON), &done);
                } else {
                    taken.let_go(&done, |talk| talk.line != line);
                }
            }
        }
        // What was asked since they said it isn't what they stopped.
        if let Some(said_us) = now.quieted_us.take() {
            for taken in active.iter_mut().filter(|taken| taken.asked_us <= said_us) {
                taken.quieted = true;
            }
        }
        if let Some(cancel) = taken_back
            && let Some(taken) = (active.iter_mut()).find(|taken| taken.goal == cancel.goal_id)
            && !taken.cancel.load(Ordering::SeqCst)
        {
            if taken.quieted {
                taken.ends((INTERRUPTED, PERSON), &done);
            } else {
                taken.cancel.store(true, Ordering::SeqCst);
                taken.nobody_says(&done);
            }
        }
        // As `Desk::stop` does: all that was asked before they said it ends.
        let stopped_us = locked(&voices.state).stopped_us.take();
        if let Some(stopped_us) = stopped_us {
            for taken in active.iter().filter(|taken| taken.asked_us <= stopped_us) {
                taken.let_go(&done, |_| true);
            }
        }
        loop {
            let over = ended.try_recv();
            // What is over began before that, and is told so first.
            while let Ok((cancel, at_us)) = begins.try_recv() {
                if let Some(taken) = (active.iter()).find(|it| Arc::ptr_eq(&it.cancel, &cancel)) {
                    door.begun(taken, at_us);
                }
            }
            let Ok((goal, how)) = over else {
                break;
            };
            let Some(at) = active.iter().position(|taken| taken.goal == goal) else {
                continue;
            };
            let taken = active.remove(at);
            let mut how = how;
            how.stopped = (how.stopped).map(|why| taken.ended_by.map_or(why, |(why, _)| why));
            if let Some(talk) = &taken.talk {
                now.over(&talk.line);
            }
            let (result, body) = match how {
                Ended { stopped: None, .. } => (Outcome::Succeeded, json!({"outcome": "spoken"})),
                Ended {
                    stopped: Some("cancelled"),
                    ..
                } => (
                    Outcome::Cancelled,
                    json!({"outcome": "dropped", "why": "cancelled"}),
                ),
                Ended {
                    stopped: Some(why), ..
                } => (Outcome::Failed, json!({"outcome": "dropped", "why": why})),
            };
            let _ = door.server.finish(&goal, result, &body);
            if let Some(ask) = &taken.ask {
                let (went, why, by) = went(how, ask);
                let who = taken.ended_by.filter(|_| went != Went::Did);
                let by = who.map(|(_, by)| by.to_owned()).or(by);
                door.tell(ask, (went, why, by), taken.asked_us, how.heard);
            }
        }
        let talks = active.iter().filter_map(|taken| taken.talk.as_ref());
        now.tell(
            talks
                .filter(|talk| !talk.remark)
                .map(|talk| talk.line.as_str()),
        );
        match door.server.recv_goal(POLL) {
            Ok(Some(goal)) => {
                // What answers nobody and came just after that verdict, as `Desk::may` has it: what rings at its time is taken, and
                // so is a warning.
                let taken =
                    [ActRequest::RINGS, ActRequest::WARNS].map(|why| goal.body[why] == true);
                if now.owed() && goal.body["answers"] == false && !taken.contains(&true) {
                    door.refuse(goal, VoiceNow::ANSWER_FIRST, None);
                } else if let Some(taken) =
                    take(&mut door, goal, &mut active, &done, &voices, may.as_ref())
                {
                    active.push(taken);
                }
            }
            Ok(None) => {}
            Err(_) => thread::sleep(POLL),
        }
    }
}

/// Takes `goal`, or refuses it with a closed code; a taken one is said on
/// its own thread, which tells `done` how it ended.
fn take(
    door: &mut Door,
    goal: Goal,
    active: &mut [Taken],
    done: &mpsc::Sender<(String, Ended)>,
    voices: &Voices,
    may: Option<&GateMaySay>,
) -> Option<Taken> {
    let mut body = goal.body.clone();
    let asked_us = door.bus.now().monotonic_us;
    let mut talk = None;
    // A recording is played as a computer's clip is.
    let file = body["file"].as_str().map(str::to_owned);
    if let Some(file) = &file {
        if !std::path::Path::new(file).is_file() {
            let _ = door.server.refuse(goal, "not_played");
            return None;
        }
        body["clip"] = json!(file);
        body["exact"] = json!(true);
    }
    if body.get("talk").is_some_and(|talk| !talk.is_null()) {
        let piece = TalkPiece::deserialize(&body).ok();
        let Some(piece) = piece.filter(|piece| piece.check().is_ok()) else {
            door.refuse(goal, "invalid_piece", None);
            return None;
        };
        let of = |taken: &&mut Taken| taken.talk.as_ref().is_some_and(|had| had.id == piece.talk);
        if let Some(taken) = active.iter_mut().find(of) {
            more(door, goal, taken, piece, done, voices);
            return None;
        }
        if piece.n != 1 {
            door.refuse(goal, "cut", None);
            return None;
        }
        let remark = body["answers_line"].is_null();
        let line = if remark {
            Some(piece.talk.as_str())
        } else {
            body["answers_line"].as_str()
        };
        let Some(line) = line.filter(|line| pai_msgs::is_id(line)) else {
            door.refuse(goal, "invalid_line", None);
            return None;
        };
        let mut begun = Talk {
            id: piece.talk.clone(),
            line: line.to_owned(),
            remark,
            start_by: body["start_before_us"].as_u64(),
            next: 1,
            ..Talk::default()
        };
        let _ = begun.take(piece);
        talk = Some(begun);
    } else if file.is_none()
        && its_sound(&body).is_none()
        && !rings_alone(&body)
        && body["text"]
            .as_str()
            .is_none_or(|text| text.trim().is_empty())
    {
        door.refuse(goal, "no_text", None);
        return None;
    }
    let ask = match admit(&goal.call_id, &body, pai_ipc::monotonic_us()) {
        Ok(ask) => ask,
        Err(why) => {
            door.refuse(goal, why, None);
            return None;
        }
    };
    // `pai-speak` ranks nobody, and lets a warning go before whatever sounds: the mind's, at `skill`, too.
    if let Some(ask) = &ask
        && body[ActRequest::WARNS] != true
        && let Some(holder) = outranked_by(
            ask,
            active.iter().filter_map(|taken| taken.ask.as_ref()),
            pai_ipc::monotonic_us(),
        )
    {
        let by = Some(holder.source.clone());
        door.refuse(goal, "outranked", by);
        return None;
    }
    if let Some(ask) = &ask
        && !door.takes(ask, goal.deadline)
    {
        door.refuse(goal, "too_late", None);
        return None;
    }
    let id = door.server.accept(goal).ok()?;
    let rings = body[ActRequest::RINGS] == true;
    // Asked where it may not be said, it never begins.
    let ended_by = (may.and_then(|may| shut_by(may, asked_us, rings, false))).map(|by| (SHUT, by));
    let cancel = Arc::new(AtomicBool::new(ended_by.is_some()));
    if let Some(talk) = &mut talk {
        talk.between = comes_between(&body, ask.as_ref());
    }
    if talk.is_some() {
        let taken = Taken {
            goal: id,
            ask,
            asked_us,
            cancel,
            talk,
            rings,
            ended_by,
            quieted: false,
        };
        if ended_by.is_some() {
            taken.nobody_says(done);
        }
        say_if_whole(&taken, done, voices);
        return Some(taken);
    }
    let (spoken, done, voices) = (Arc::clone(&cancel), done.clone(), voices.clone());
    let (goal, its_ask, taken) = (id.clone(), ask.clone(), Instant::now());
    thread::spawn(move || {
        let how = speak(&body, its_ask.as_ref(), taken, &spoken, &voices);
        let _ = done.send((goal, how));
    });
    Some(Taken {
        goal: id,
        ask,
        asked_us,
        cancel,
        talk: None,
        rings,
        ended_by,
        quieted: false,
    })
}

/// The next piece of a talk taken: its goal ends as soon as it is in.
fn more(
    door: &mut Door,
    goal: Goal,
    taken: &mut Taken,
    piece: TalkPiece,
    done: &mpsc::Sender<(String, Ended)>,
    voices: &Voices,
) {
    let Some(talk) = &mut taken.talk else {
        return;
    };
    let ended = talk.ended.is_some();
    let took = if taken.cancel.load(Ordering::SeqCst) {
        Err("cut")
    } else {
        talk.take(piece)
    };
    if let Err(why) = took {
        door.refuse(goal, why, None);
        return;
    }
    if let Ok(id) = door.server.accept(goal) {
        let _ = door
            .server
            .finish(&id, Outcome::Succeeded, &json!({"outcome": "taken"}));
    }
    if !ended {
        say_if_whole(taken, done, voices);
    }
}

/// Says a talk, on a thread of its own, once its last piece is in.
fn say_if_whole(taken: &Taken, done: &mpsc::Sender<(String, Ended)>, voices: &Voices) {
    let Some(talk) = taken.talk.clone().filter(|talk| talk.ended.is_some()) else {
        return;
    };
    let (goal, ask, cancel) = (taken.goal.clone(), taken.ask.clone(), taken.cancel.clone());
    let (done, voices) = (done.clone(), voices.clone());
    thread::spawn(move || {
        let how = speak_talk(&talk, ask.as_ref(), &cancel, &voices);
        let _ = done.send((goal, how));
    });
}

/// The topics an answer is told on, on `bus`'s own clock.
fn talk_topics(bus: &Bus) -> io::Result<TalkTopics> {
    let mut said = bus.publisher_declared(Speech::TOPICS[1], &Speech::declaration(), "voice")?;
    let mut phrases =
        bus.publisher_declared(VoicePhrase::TOPIC, &VoicePhrase::declaration(), "voice")?;
    said.stamp_monotonic_clock();
    phrases.stamp_monotonic_clock();
    Ok(TalkTopics {
        said: Mutex::new(said),
        phrases: Mutex::new(phrases),
        sound: Mutex::new(crate::brain::Sound::on(bus)?),
        request: AtomicU64::new(0),
    })
}

#[cfg(test)]
mod tests;
