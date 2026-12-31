//! What each act came to (the ends on `act/progress`, contract "An ask, a claim, an outcome"; the mind's
//! checklist, test 35): an actor that takes an ask ends it with one outcome, and the model is told
//! an act is done only when that outcome says so, and that it failed when it says that.
//!
//! - The outcomes are kept by their `ask` as they come ([`Kept`]), read off the bus by one thread
//!   ([`read`]): on Linux only from the actors the mind asks.
//! - After a round's acts, the words that follow wait for those acts' outcomes together, up to
//!   [`OUTCOME_WAIT`] in all. An act still going then (a nod not yet over, a long skill) is told
//!   as started, never as done ([`told`]); of one that has no length nobody knows it then ([`not_known`]).
//! - An act that waits for another ([`NOT_BEGUN`]) is told as that, with what it waits for, until its
//!   start is told ([`Kept::goes`]).
//! - An ask its actor refused has no outcome and is not waited for, nor is a read, which
//!   its actor ends with none (`list_reminders`, `crate::has_outcome`): told at
//!   once, with no `state`, as `remember` is.
//! - The voice's end of the mind's own words is kept too: a cut by the person is what the next
//!   line is told of ([`Kept::cut_of`], `crate::repair`).
use pai_bus::Bus;
use pai_msgs::{
    ActProgress, ActSort, ActStatus, Change, Effect, RobotOutcome, TaskWork, TasksProgress,
    WaitsFor, Went, WorkStatus,
};
use serde_json::Value;
use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

/// The most the words after a round's acts wait for those acts' outcomes, all of them together.
/// A setting's outcome comes as its reply does; a nod's at its end, about a second on.
pub const OUTCOME_WAIT: Duration = Duration::from_millis(1_500);
/// The most they wait for a motion's ([`crate::acts::goes_on`]) when the person has heard nothing
/// yet: it goes on for seconds, so a longer wait is only silence. Time for one refused at once.
pub const MOTION_WAIT: Duration = Duration::from_millis(300);
/// Outcomes kept, the newest last: a line asks a few acts, and other parts' asks end on the same
/// topic meanwhile.
pub const KEPT: usize = 64;
/// How long the reader waits for the next outcome before it looks again.
const READ_EVERY: Duration = Duration::from_millis(500);
/// The reader's name on the topic.
const SUBSCRIBER: &str = "mind";

/// The `state` of an act that was taken and waits for another to end (`act/ask`'s `waits`), and what for.
/// Told as `started`, or as waiting with nothing named, the talk said "Watch me go!", and in 1 answer of 75 that
/// it waits; told the name, in 13 of 15 (26 Dec, #12992).
pub const NOT_BEGUN: &str = "not_begun";
pub const WAITS_FOR: &str = "waits_for";
/// What comes next for it, told beside both, and also where nothing can be named (the third of three moves). Told only
/// that it hadn't begun, "nod, and then shake your head" had the shake asked for a second time while the first waited
/// behind the nod, and it shook its head twice (30 Dec, #13196).
pub const COMES_BY_ITSELF: &str =
    "It is taken and comes by itself, in its turn. Asked for again it would come twice.";

/// What the actors said.
#[derive(Default)]
struct Said {
    /// The newest outcomes, by ask.
    outcomes: VecDeque<(RobotOutcome, Option<u64>)>,
    /// The newest acts that wait or began, by ask, as `act/progress` last told them.
    goes: VecDeque<ActProgress>,
    /// Keep the work with its store. The answer to a start and a later read
    /// must be able to refer to the very same report.
    works: Option<Arc<TasksProgress>>,
    /// The publisher instance on the last report.
    writer: Option<String>,
}

/// A report already known at handoff. The detailed words stay with the
/// work reader, which knows who may hear them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub status: WorkStatus,
    pub why: Option<String>,
    /// Only a final tasks/progress entry knows. An act can end before it arrives.
    pub owed: Option<bool>,
}

/// What an ask for work came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Began {
    /// It began, there.
    Begun(Option<String>),
    /// A question on this job is occupying the agent.
    Blocked(u64),
    Not(String),
    Reported(Report),
    /// A failure arrived ahead of the work report that will tell it.
    AwaitingFailure,
    /// A new publisher has no row for the ask. Its end can still be on the bus.
    MissingAfterRestart,
}

/// What each ask came to, and a wake for whoever waits on one.
#[derive(Default)]
pub struct Kept {
    said: Mutex<Said>,
    arrived: Condvar,
}

impl Kept {
    /// One outcome kept, the oldest let go past [`KEPT`]; anyone waiting is woken. An end may come twice, and
    /// the first one counts (contract 0.336).
    pub fn keep(&self, outcome: RobotOutcome) {
        self.keep_for(outcome, None);
    }

    // The task number survives the conversion to RobotOutcome here. Without
    // it a failed job whose end arrives first looks like a refused request.
    fn keep_for(&self, outcome: RobotOutcome, task: Option<u64>) {
        if let Ok(mut said) = self.said.lock()
            && said.of(&outcome.ask).is_none()
        {
            said.outcomes.push_back((outcome, task));
            while said.outcomes.len() > KEPT {
                said.outcomes.pop_front();
            }
        }
        self.arrived.notify_all();
    }

    /// An act that waits, or that began.
    pub fn goes(&self, act: ActProgress) {
        if let Ok(mut said) = self.said.lock() {
            said.goes.retain(|one| one.id != act.id);
            said.goes.push_back(act);
            while said.goes.len() > KEPT {
                said.goes.pop_front();
            }
        }
        self.arrived.notify_all();
    }

    /// Whether the act asked under `ask` was told to have begun.
    pub fn has_begun(&self, ask: &str) -> bool {
        let said = self.said.lock();
        said.is_ok_and(|said| {
            (said.goes.iter()).any(|act| act.id == ask && act.status == ActStatus::Started)
        })
    }

    /// The move or the skill asked under `ask`, as the model is told that another waits for it. None of
    /// words, nor of one that hasn't begun itself or is over.
    pub fn named(&self, ask: &str) -> Option<String> {
        let said = self.said.lock().ok()?;
        let act = said.goes.iter().find(|act| act.id == ask)?;
        let moves = matches!(act.kind, ActSort::Move | ActSort::Skill);
        if !moves || act.status != ActStatus::Started || said.of(ask).is_some() {
            return None;
        }
        // `act.happy_wiggle`, `move.nod`.
        let name = act.what.rsplit('.').next()?.replace('_', " ");
        Some(format!("your {name}, which is still going on"))
    }

    /// The work there is now, as `tasks/progress` says it.
    pub fn works(&self, works: TasksProgress) {
        self.works_from(works, None);
    }

    pub(crate) fn works_from(&self, works: TasksProgress, writer: Option<String>) {
        if let Ok(mut said) = self.said.lock() {
            said.works = Some(Arc::new(works));
            said.writer = writer;
        }
        self.arrived.notify_all();
    }

    /// The same report that answers whether a request has begun.
    pub(crate) fn progress(&self) -> Option<Arc<TasksProgress>> {
        self.said.lock().ok()?.works.clone()
    }

    /// The outcome of `ask`, kept already or coming before `until`; none by then, nor once a light for a
    /// while shines: it was done as it was lit, and its outcome comes as it goes out.
    pub fn wait(&self, ask: &str, until: Instant) -> Option<RobotOutcome> {
        self.wait_for(until, |said| {
            let ended = said.of(ask).cloned();
            (ended.is_some() || said.shines(ask)).then_some(ended)
        })
        .flatten()
    }

    /// What came of the work asked for as `ask` at `at_us`, once `pai-tasks` said so; none when it
    /// hasn't by `until`.
    pub fn began(&self, ask: &str, at_us: u64, until: Instant) -> Option<Began> {
        self.wait_for(until, |said| {
            let work = said.work(ask);
            if let Some(work) = work.filter(|work| work.status != WorkStatus::Started) {
                return Some(Began::Reported(Report {
                    status: work.status,
                    why: work.why.clone().or_else(|| {
                        (work.status == WorkStatus::Failed
                            && work.untold == Some(TaskWork::NEVER_BEGAN))
                        .then(|| NOT_BEGUN.to_owned())
                    }),
                    owed: Some(work.untold.is_some()),
                }));
            }
            // A retained "started" or "waiting" can predate the end.
            if let Some((end, task)) = said.ended(ask) {
                let status = match end.outcome {
                    Went::Did => WorkStatus::Done,
                    Went::Cut => WorkStatus::Stopped,
                    Went::Failed | Went::Dropped
                        if work.is_some_and(|work| work.waits_for == Some(WaitsFor::Turn)) =>
                    {
                        return Some(Began::AwaitingFailure);
                    }
                    Went::Failed | Went::Dropped if work.is_some() || task.is_some() => {
                        WorkStatus::Failed
                    }
                    Went::Failed | Went::Dropped => {
                        return Some(Began::Not(
                            end.why.clone().unwrap_or_else(|| "refused".to_owned()),
                        ));
                    }
                };
                return Some(Began::Reported(Report {
                    status,
                    why: None,
                    owed: None,
                }));
            }
            match work {
                Some(work) if work.waits_for == Some(WaitsFor::Turn) => {
                    work.blocked_by.map(Began::Blocked)
                }
                Some(work) => Some(Began::Begun(work.on.clone())),
                None => (said.works.as_ref().and_then(|report| report.since_us) > Some(at_us))
                    .then_some(Began::MissingAfterRestart),
            }
        })
    }

    /// Whether `pai-tasks` has the work asked for as `ask`, begun or not: then `tasks/progress` tells
    /// what becomes of it.
    pub fn has(&self, ask: &str) -> bool {
        let said = self.said.lock();
        said.is_ok_and(|said| said.work(ask).is_some())
    }

    /// A failure can reach us before the report that owes it. Both
    /// the first reply and a later look wait for that report while the
    /// publisher that listed the job in the queue is still there.
    pub(crate) fn reply_to(
        &self,
        ask: &str,
        at_us: u64,
        until: Instant,
        bus: &Bus,
    ) -> Option<Began> {
        let reply = self.began(ask, at_us, until);
        // A refusal may never have had a row. A restarted publisher's
        // snapshot may also omit an end already saved on the bus.
        let saved = || {
            let list = pai_ipc::act_ends::held(bus, "tasks").ok()??;
            let act = list.end_of(ask)?;
            act.check().ok()?;
            let end = act.end().filter(|end| end.who == pai_msgs::Actor::Tasks)?;
            self.keep_for(end, act.task);
            self.began(ask, at_us, Instant::now())
        };
        let reply = match reply {
            None | Some(Began::MissingAfterRestart) => saved().or(reply),
            _ => reply,
        }?;
        if !matches!(reply, Began::AwaitingFailure | Began::Not(_)) {
            return Some(reply);
        }
        let (writer, why) = {
            let said = self.said.lock().ok()?;
            match said.work(ask) {
                Some(work) if work.waits_for == Some(WaitsFor::Turn) => {}
                // A report arrived between the two reads. Use the new status.
                Some(_) => {
                    drop(said);
                    return self.began(ask, at_us, Instant::now());
                }
                None => return Some(reply),
            }
            (said.writer.clone(), said.of(ask)?.why.clone())
        };
        // An unknown writer is no evidence that the old one went away.
        let Ok(writers) = bus.publishers(TasksProgress::TOPIC) else {
            return Some(Began::AwaitingFailure);
        };
        if writers
            .iter()
            .any(|one| writer.as_ref().is_none_or(|id| id == &one.boot))
        {
            return Some(Began::AwaitingFailure);
        }
        Some(Began::Not(why.unwrap_or_else(|| "refused".to_owned())))
    }

    fn wait_for<T>(&self, until: Instant, found: impl Fn(&Said) -> Option<T>) -> Option<T> {
        let mut said = self.said.lock().ok()?;
        loop {
            if let Some(found) = found(&said) {
                return Some(found);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return None;
            }
            said = self.arrived.wait_timeout(said, left).ok()?.0;
        }
    }

    /// Which of `decisions` had its words cut by the person, the newest kept: the voice's end of the
    /// words caused by it is `cut`, by `person`. A cut by a higher claim or by the mind's own cancel, to
    /// make room, is no person's.
    pub fn cut_of(&self, decisions: &[String]) -> Option<String> {
        let said = self.said.lock().ok()?;
        said.outcomes
            .iter()
            .rev()
            .map(|(outcome, _)| outcome)
            .filter(|outcome| crate::repair::cut_by_the_person(outcome))
            .find_map(|outcome| {
                outcome
                    .cause
                    .as_ref()
                    .filter(|cause| decisions.contains(cause))
                    .cloned()
            })
    }
}

impl Said {
    fn work(&self, ask: &str) -> Option<&TaskWork> {
        self.works
            .as_ref()?
            .tasks
            .iter()
            .find(|work| work.ask.as_deref() == Some(ask))
    }

    fn of(&self, ask: &str) -> Option<&RobotOutcome> {
        self.ended(ask).map(|(end, _)| end)
    }

    fn ended(&self, ask: &str) -> Option<&(RobotOutcome, Option<u64>)> {
        self.outcomes.iter().find(|(outcome, _)| outcome.ask == ask)
    }

    /// Whether the ring shows the light asked under `ask` (`pai-light`, of one that ends by itself).
    fn shines(&self, ask: &str) -> bool {
        (self.goes.iter()).any(|act| {
            act.id == ask && act.kind == ActSort::Light && act.status == ActStatus::Started
        })
    }
}

/// `tasks/progress` for the thread `name`, by its one writer.
#[cfg(all(target_os = "linux", not(test)))]
pub(crate) fn subscribe_works(bus: &Bus, name: &str) -> io::Result<pai_bus::Subscriber> {
    let (topic, kind) = (TasksProgress::TOPIC, TasksProgress::TYPE);
    bus.subscribe_from(topic, name, kind, TasksProgress::WRITERS)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(all(target_os = "linux", not(test))))]
pub(crate) fn subscribe_works(bus: &Bus, name: &str) -> io::Result<pai_bus::Subscriber> {
    bus.subscribe_typed(TasksProgress::TOPIC, name, TasksProgress::TYPE)
}

/// `act/progress`' reader.
pub(crate) fn subscribe(bus: &Bus) -> io::Result<pai_bus::Subscriber> {
    pai_ipc::act_ends::subscribe(bus, SUBSCRIBER)
}

/// Starts the thread that keeps each outcome on `bus` in `kept`, for as long as the mind runs.
/// The subscription is made here, so a bus that refuses it fails the start.
pub fn read(bus: &Bus, kept: Arc<Kept>) -> io::Result<()> {
    let subscriber = subscribe(bus)?;
    keep_from(subscriber, kept)
}

/// As [`read`], the work there is, as the world has it (`self.tasks`), and which run of the tasks part said it.
pub fn read_works(bus: &Bus, kept: Arc<Kept>) -> io::Result<()> {
    let mut works = crate::from_world::Reads::on(
        crate::from_world::subscribe(bus, "mind_works")?,
        |world| Some((world.works()?, world.works_by().map(str::to_owned))),
        subscribe_works(bus, "mind_works")?,
        |message| Some((message.parse().ok()?, Some(message.header.boot.clone()))),
    );
    let reads = move || loop {
        match works.next() {
            Ok(Some((works, by))) => kept.works_from(works, by),
            Ok(None) => {
                let _ = pai_bus::wait(works.both(), READ_EVERY);
            }
            Err(error) => {
                eprintln!("pai-mind: the work there is: {error}");
                std::thread::sleep(READ_EVERY);
            }
        }
    };
    (std::thread::Builder::new().name("mind-works".into()))
        .spawn(reads)
        .map(drop)
}

/// The reading thread, on a subscription already made (a test names its senders).
pub fn keep_from(subscriber: pai_bus::Subscriber, kept: Arc<Kept>) -> io::Result<()> {
    each(subscriber, "mind-outcomes", move |act: ActProgress, _| {
        if act.check().is_err() {
            return;
        }
        match act.end() {
            Some(end) => kept.keep_for(end, act.task),
            None => kept.goes(act),
        }
    })
}

/// Gives each message of `subscriber` to `take`, on a thread of that `name`.
fn each<T: serde::de::DeserializeOwned>(
    mut subscriber: pai_bus::Subscriber,
    name: &str,
    take: impl Fn(T, String) + Send + 'static,
) -> io::Result<()> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(move || {
            loop {
                match subscriber.recv(READ_EVERY) {
                    Ok(Some(message)) => {
                        if let Ok(said) = message.parse() {
                            take(said, message.header.boot);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
                        eprintln!("pai-mind: {}: {error}", subscriber.topic());
                        std::thread::sleep(READ_EVERY);
                    }
                }
            }
        })
        .map(|_| ())
}

/// Volume has an optional measured difference (0.420). Keep uncertainty explicit
/// in the talk's private answer so a successful write alone cannot finish the turn.
pub(crate) const UNMEASURED: &str = "whether the volume changed is unknown";

pub(crate) fn volume(what: &str) -> bool {
    what == "set_setting.volume" || pai_msgs::Actor::VOLUME_CALLS.contains(&what)
}

/// What the model is told of an act its actor took (`taken`, `{ok: true, ...}`), once its outcome
/// came or the wait ended: done only on `did`; not done, with the actor's reason or how it went,
/// otherwise; and started, not done, while no outcome has come. One that waits for another ([`NOT_BEGUN`]) is
/// told as that until it has `begun`, with the act `ahead` of it by its name ([`Kept::named`]).
///
/// What each thing was and is (contract 0.420) its actor says in its reply or on its end: from the end
/// it goes beside the rest here, of one that failed too, as the list of what happened lately has it.
pub fn told(
    taken: Value,
    outcome: Option<&RobotOutcome>,
    begun: bool,
    ahead: Option<String>,
) -> Value {
    let end = outcome.map(pai_msgs::HappenedAct::from);
    tell(taken, end.as_ref(), begun, ahead)
}

/// What was known at the time and how the same ask ended. Leave replies
/// already settled alone except for their public measurements.
pub(crate) fn since(mut reply: Value, end: &pai_msgs::HappenedAct) -> Value {
    if !matches!(reply["state"].as_str(), Some("started" | NOT_BEGUN)) && !is_open(&reply) {
        measurements(&mut reply, &end.changes);
        return reply;
    }
    reply["earlier_state"] = reply["state"].as_str().unwrap_or("unknown").into();
    settles(&mut reply);
    tell(reply, Some(end), true, None)
}

/// The actor's end means the same thing before and after the spoken answer.
fn tell(
    mut taken: Value,
    outcome: Option<&pai_msgs::HappenedAct>,
    begun: bool,
    ahead: Option<String>,
) -> Value {
    if let Some(end) = outcome
        && RobotOutcome::is_not_known(end.outcome, end.why.as_deref())
    {
        measurements(&mut taken, &end.changes);
        return not_known(taken);
    }
    // Nobody knew whether it was taken: its end tells, or that it has begun, as of a light for a while that shines.
    if is_open(&taken) {
        if outcome.is_none() && !begun {
            return taken;
        }
        settles(&mut taken);
    }
    if taken["state"] == NOT_BEGUN {
        let waits = outcome.is_none() && !begun;
        if let Some(fields) = taken.as_object_mut() {
            fields.remove(WAITS_FOR);
            // It holds only as long as it waits.
            if fields
                .get("next")
                .is_some_and(|next| next == COMES_BY_ITSELF)
            {
                fields.remove("next");
            }
        }
        if waits {
            if let Some(ahead) = ahead {
                taken[WAITS_FOR] = ahead.into();
            }
            if taken["next"].is_null() {
                taken["next"] = COMES_BY_ITSELF.into();
            }
            return taken;
        }
    }
    match outcome {
        Some(outcome) if outcome.outcome == Went::Did => {
            taken["state"] = "done".into();
            // Told where it isn't what "done" says by itself ([`crate::acts::changed`]).
            match outcome.effect {
                None if volume(&outcome.what) => taken["effect"] = UNMEASURED.into(),
                Some(Effect::Changed) | None => {}
                Some(effect) => taken["effect"] = serde_json::json!(effect),
            }
        }
        Some(outcome) => {
            let went = match outcome.outcome {
                Went::Did => "did",
                Went::Dropped => "dropped",
                Went::Failed => "failed",
                Went::Cut => "cut",
            };
            taken["ok"] = false.into();
            taken["state"] = went.into();
            taken["why"] = outcome.why.as_deref().unwrap_or(went).into();
        }
        None => taken["state"] = "started".into(),
    }
    // A run that was done may still have a step that wasn't: which one matters is the model's.
    if let Some(outcome) = outcome.filter(|outcome| !outcome.undone.is_empty()) {
        taken["undone"] = serde_json::json!(outcome.undone);
    }
    let replied = [&taken, &taken["result"]].map(Change::of_reply);
    // The act can have taken effect and still be lost on restart. Even if the
    // lamp spoke as it asked, that part of the answer is still owed.
    if taken["next"].is_null()
        && (taken["result"]["until_restart"] == true
            || replied.iter().flatten().any(|one| one.kept == Some(false))
            || outcome.is_some_and(|end| end.changes.iter().any(|one| one.kept == Some(false))))
    {
        taken["next"] = "The unsaved changes are in effect now but won't survive a restart.".into();
    }
    if let Some(end) = outcome {
        measurements(&mut taken, &end.changes);
        // Completion and change are different facts. An actor can tell us
        // the effect in its reply when the end has only the measurements.
        if end.outcome == Went::Did {
            let effect = end
                .effect
                .or_else(|| Effect::of_reply(&taken))
                .or_else(|| Effect::of_reply(&taken["result"]));
            if let Some(effect @ (Effect::Already | Effect::Nothing)) = effect {
                taken["effect"] = serde_json::json!(effect);
                taken["changed"] = false.into();
            }
        }
    }
    taken
}

/// The public measurements on an act's end, once, where the reply didn't give them.
pub(crate) fn measurements(taken: &mut Value, changes: &[Change]) {
    if changes.is_empty()
        || [&*taken, &taken["result"]]
            .into_iter()
            .any(|v| !Change::of_reply(v).is_empty())
    {
        return;
    }
    match changes {
        [one] => one.beside(taken),
        more => taken["changes"] = serde_json::json!(more),
    }
}

/// Why an ask wasn't done that nobody answered for in time.
pub(crate) const NO_ANSWER: &str = "no_answer";

/// Whether what was told of an ask is no answer to it: nobody knew then, and its end still settles it. `no_answer` is told as
/// not done, as the talk said "done" more often to anything else (contract 0.226), and yet its part may have it.
pub(crate) fn is_open(told: &Value) -> bool {
    told["ok"] == "maybe" || told["ok"] == false && told["why"] == NO_ANSWER
}

/// `told` of an ask nobody had answered for, now that its end is here.
pub(crate) fn settles(told: &mut Value) {
    told["ok"] = true.into();
    if let Some(fields) = told.as_object_mut() {
        fields.remove("why");
        if fields.get("state").is_some_and(|state| state == "not_done") {
            fields.remove("state");
        }
    }
}

/// What the model is told of an act that is done as it is taken, a setting or a timer, when neither its beginning nor
/// its end came in [`OUTCOME_WAIT`]. As `started` it was told as done, 12 times of 12 ("There, a bit warmer."); so, "I
/// asked for warmer, but I can't tell if it took" (27 Dec, #12992).
pub fn not_known(mut taken: Value) -> Value {
    if let Some(told) = taken.as_object_mut() {
        // Nor what it waited for, or what was to be said once it was taken: neither is so any more.
        for field in ["state", WAITS_FOR] {
            told.remove(field);
        }
        // Beside a picture it says what may be said of that, which is there whatever became of the pose: without it a page
        // nobody had checked would be judged (Builder 2b on #13038).
        if !told.contains_key("picture") {
            told.remove("next");
        }
    }
    taken["ok"] = "maybe".into();
    taken["why"] =
        "its answer has not come: it may be done or not, and asked again it could be done twice"
            .into();
    taken
}

/// Nobody is there to do it. By the bare code none of thirty was told as done, but a job as not begun in 6 of 10 alone: "I
/// don't know which website you mean". In these words 30 of 30 said that it didn't work.
const NOBODY_THERE: &str = "the part of you that does this isn't there just now, so nothing was done or begun. It isn't \
     about what they asked";
/// Told of the calendar at once that nobody is there, the talk said "let me try once more", was told the same, and spent 18 s on it
/// (the lamp, 29 Dec, #13080). It is so right after the call alone: who says "try again" in a while is to be heard.
const SAME_AGAIN: &str = ". Asked again now it says the same.";
/// With `ok` maybe and why alone, 25 of 30 were told as done; with this one (our Qwen, 27 Dec, #13006;
/// `os/tools/brain-counts/ends/not_there.py`).
const CANT_TELL: &str = "Tell them that you asked for it and can't tell yet whether it was done. Don't say that it is, and \
     don't ask again by yourself.";

/// What came of a call, as the model reads it right after: the program's codes in words, where a code alone misled it.
pub(crate) fn in_words(result: &Value) -> Value {
    let mut told = nobody_in_words(result);
    if told["why"] == NOBODY_THERE {
        told["why"] = (NOBODY_THERE.to_owned() + SAME_AGAIN).into();
    }
    if told["ok"] == "maybe" && told["next"].is_null() {
        told["next"] = CANT_TELL.into();
    }
    told
}

/// The same of a call of an earlier answer, whose time to tell them is over.
pub(crate) fn nobody_in_words(result: &Value) -> Value {
    let mut told = result.clone();
    if told["ok"] == false && told["why"] == NOT_THERE {
        told["why"] = NOBODY_THERE.into();
    }
    told
}

/// Why an ask wasn't done whose part isn't there.
const NOT_THERE: &str = "not_there";

#[cfg(test)]
mod tests {
    use super::*;

    /// An act nobody answered for may be done. Its end settles it, whenever that comes, and until then it stands as
    /// not answered. An end whose part can't tell leaves it open. One that failed, or was let go of, did.
    #[test]
    fn what_nobody_knows_is_no_not_done_and_its_end_settles_it() {
        let act = |went, why: Option<&str>| {
            pai_msgs::HappenedAct::from(&RobotOutcome {
                why: why.map(str::to_owned),
                ..outcome("a-1", went, None)
            })
        };
        // Only the model reads it in words: what is kept has the code, which its end still settles.
        let gone = crate::acts::not_taken("not_there");
        let told = in_words(&gone);
        assert_eq!(
            (&told["state"], &told["why"]),
            (
                &"not_done".into(),
                &(NOBODY_THERE.to_owned() + SAME_AGAIN).into()
            )
        );
        // Of an earlier answer's call nothing is said of asking again: by then it may be there.
        assert_eq!(nobody_in_words(&gone)["why"], NOBODY_THERE);
        let maybe = not_known(serde_json::json!({}));
        assert_eq!(in_words(&maybe)["next"], CANT_TELL);
        assert_eq!(
            (nobody_in_words(&maybe), &maybe["next"]),
            (maybe.clone(), &Value::Null)
        );
        for other in [
            crate::acts::not_taken("held"),
            serde_json::json!({"ok": true, "state": "done"}),
        ] {
            assert_eq!(in_words(&other), other);
        }
        let looked = serde_json::json!({"ok": true, "state": "started", "next": "It couldn't be checked.",
            "picture": {"ok": true}});
        let looked = in_words(&not_known(looked));
        assert_eq!(
            (&looked["ok"], &looked["next"], &looked["state"]),
            (
                &"maybe".into(),
                &"It couldn't be checked.".into(),
                &Value::Null
            )
        );
        let open = crate::acts::not_taken("no_answer");
        assert!(is_open(&open) && is_open(&not_known(serde_json::json!({}))));
        assert!(!is_open(&crate::acts::not_taken("held")));
        assert_eq!(tell(open.clone(), None, false, None), open, "nothing came");
        let begun = tell(open.clone(), None, true, None);
        assert_eq!(
            (&begun["ok"], &begun["state"]),
            (&true.into(), &"started".into())
        );
        let done = since(open.clone(), &act(Went::Did, None));
        assert_eq!(
            (&done["ok"], &done["state"]),
            (&true.into(), &"done".into())
        );
        assert!(done["why"].is_null(), "{done}");
        // One that waited its turn, or came with words for when it is taken, keeps neither beside a "nobody can tell".
        let lost = act(Went::Failed, Some(RobotOutcome::NOT_KNOWN));
        for left in [
            serde_json::json!({"ok": true, "state": NOT_BEGUN, WAITS_FOR: "d-0-a1"}),
            serde_json::json!({"ok": true, "next": "Say that the story begins."}),
        ] {
            let result = tell(left, Some(&lost), true, None);
            assert_eq!(result, maybe);
            assert_eq!(in_words(&result)["next"], CANT_TELL);
        }
        let taken = serde_json::json!({"ok": true});
        for (went, why, told) in [
            (Went::Failed, RobotOutcome::NOT_KNOWN, "maybe"),
            (Went::Failed, RobotOutcome::UNCERTAIN, "maybe"),
            (Went::Failed, "servo", "failed"),
            // Its part had it on no list once its time was over: nobody has it.
            (Went::Dropped, "no_answer", "dropped"),
            (Went::Dropped, RobotOutcome::NOT_KNOWN, "dropped"),
        ] {
            for before in [&taken, &open] {
                let result = tell(before.clone(), Some(&act(went, Some(why))), true, None);
                let is = match result["ok"] == "maybe" {
                    true => &result["ok"],
                    false => &result["state"],
                };
                assert_eq!(is, told, "{went:?} {why}: {result}");
            }
        }
    }

    /// Work that waited for its turn and then failed isn't told as begun, whichever comes first, its end or
    /// the list that says so.
    #[test]
    fn work_that_waited_and_failed_never_began() {
        let kept = Kept::default();
        let list = |more: Value| {
            let mut work = serde_json::json!({"id": 1, "status": "started", "ask": "d-1-a1",
                "line_us": 5, "cause": "l-1", "on": "office"});
            (work.as_object_mut().unwrap()).extend(more.as_object().unwrap().clone());
            let now = serde_json::json!({"store_id": "0a1b2c3d".repeat(4), "tasks": [work]});
            kept.works(serde_json::from_value(now).unwrap());
        };
        let began = || kept.began("d-1-a1", 1, Instant::now());
        let waits = serde_json::json!({"waits_for": "turn"});
        list(waits.clone());
        assert_eq!(began(), None);
        for (status, why) in [
            (WorkStatus::Failed, Some("folder_missing")),
            (WorkStatus::Unsure, None),
            (WorkStatus::Failed, None),
            (WorkStatus::Done, None),
            (WorkStatus::Stopped, None),
        ] {
            list(json!({"status":status, "why":why, "untold":1}));
            let report = Report {
                status,
                why: why.map(str::to_owned),
                owed: Some(true),
            };
            assert_eq!(began(), Some(Began::Reported(report)));
        }
        list(waits);
        let end = serde_json::json!({"ask": "d-1-a1", "who": "tasks", "what": "run",
            "outcome": "failed", "why": "folder_missing", "at_us": 9, "took_ms": 1});
        kept.keep(serde_json::from_value(end).unwrap());
        assert_eq!(began(), Some(Began::AwaitingFailure));
        list(json!({"status":"started"}));
        assert_eq!(
            began(),
            Some(Began::Reported(Report {
                status: WorkStatus::Failed,
                why: None,
                owed: None,
            }))
        );
    }

    /// Every part the mind asks tells its own ends, and the mind takes each, as its product unit runs it:
    /// pai-tasks' was refused until it was listed (the agent task's run).
    #[test]
    fn every_actor_the_mind_asks_is_taken_as_its_unit_runs() {
        let units = [
            (
                "pai-body",
                include_str!("../../../deploy/product/pai-body.service"),
            ),
            (
                "pai-schedule",
                include_str!("../../../deploy/product/pai-schedule.service"),
            ),
            (
                "pai-skills",
                include_str!("../../../deploy/product/pai-skills.service"),
            ),
            (
                "pai-tasks",
                include_str!("../../../deploy/product/pai-tasks.service"),
            ),
            (
                "pai-light",
                include_str!("../../../deploy/product/pai-light.service"),
            ),
            (
                "pai-speak",
                include_str!("../../../deploy/product/pai-speak.service"),
            ),
            (
                "pai-sound",
                include_str!("../../../deploy/product/pai-sound.service"),
            ),
            (
                "pai-act",
                include_str!("../../../deploy/product/pai-act.service"),
            ),
        ];
        for (name, unit) in units {
            let user = unit
                .lines()
                .find_map(|line| line.strip_prefix("User="))
                .unwrap_or("root")
                .trim();
            let unit_name = format!("{name}.service");
            assert!(
                ActProgress::WRITERS
                    .iter()
                    .any(|writer| writer.unit == unit_name && writer.user == user),
                "{unit_name} as {user}"
            );
        }
        assert_eq!(ActProgress::WRITERS.len(), units.len());
    }
    use pai_msgs::Actor;
    use serde_json::json;

    fn outcome(ask: &str, went: Went, why: Option<&str>) -> RobotOutcome {
        RobotOutcome {
            ask: ask.into(),
            cause: Some("l-1".into()),
            who: Actor::Body,
            what: "nod".into(),
            outcome: went,
            effect: None,
            changes: Vec::new(),
            why: why.map(Into::into),
            by: None,
            by_ask: None,
            from: None,
            at_us: 1,
            took_ms: 900,
            undone: Vec::new(),
            heard: None,
        }
    }

    #[test]
    fn a_late_end_replaces_uncertainty_and_a_wait_without_losing_the_effect() {
        let mut end = outcome("a", Went::Did, None);
        end.effect = Some(Effect::Already);
        let end = pai_msgs::HappenedAct::from(&end);
        for (reply, earlier) in [
            (not_known(json!({"ok":true})), "unknown"),
            (
                json!({"ok":true,"state":NOT_BEGUN,"waits_for":"a turn","next":COMES_BY_ITSELF}),
                NOT_BEGUN,
            ),
        ] {
            let refreshed = since(reply, &end);
            assert_eq!(
                refreshed,
                json!({"ok":true,"state":"done","earlier_state":earlier,
                "effect":"already","changed":false})
            );
        }
    }

    #[test]
    fn only_the_final_work_report_says_if_the_person_is_owed_an_answer() {
        for (went, status) in [
            (Went::Did, WorkStatus::Done),
            (Went::Failed, WorkStatus::Failed),
            (Went::Cut, WorkStatus::Stopped),
        ] {
            for prior in [false, true] {
                for owed in [false, true] {
                    let kept = Kept::default();
                    let list = |state, untold: Option<u64>| {
                        let report: TasksProgress = serde_json::from_value(json!({
                            "store_id":"a".repeat(32), "tasks":[{"id":3, "ask":"ask-7",
                            "line_us":2,"status":state,"untold":untold}]
                        }))
                        .unwrap();
                        report.check().unwrap();
                        kept.works(report);
                    };
                    if prior {
                        list(WorkStatus::Started, None);
                    }
                    let end = RobotOutcome {
                        who: Actor::Tasks,
                        what: "run".into(),
                        ..outcome("ask-7", went, (went == Went::Failed).then_some("failed"))
                    };
                    kept.keep_for(end, Some(3));
                    let read = || kept.began("ask-7", 2, Instant::now());
                    let expected = |owed| {
                        Some(Began::Reported(Report {
                            status,
                            why: None,
                            owed,
                        }))
                    };
                    assert_eq!(read(), expected(None));
                    list(status, owed.then_some(1));
                    assert_eq!(read(), expected(Some(owed)));
                }
            }
        }
    }

    #[test]
    fn a_failed_job_is_distinct_from_a_refusal_even_before_the_first_work_report() {
        let root = tempfile::Builder::new()
            .prefix("mt")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let live = Arc::new(Kept::default());
        let sub = bus
            .subscribe_typed(ActProgress::TOPIC, SUBSCRIBER, ActProgress::TYPE)
            .unwrap();
        keep_from(sub, Arc::clone(&live)).unwrap();
        let mut tasks = pai_ipc::act_ends::ActEnds::on(&bus, "tasks").unwrap();
        for (ask, task, expected) in [
            (
                "job",
                Some(7),
                Began::Reported(Report {
                    status: WorkStatus::Failed,
                    why: None,
                    owed: None,
                }),
            ),
            ("refused", None, Began::Not("failed".into())),
        ] {
            let end = RobotOutcome {
                who: Actor::Tasks,
                what: "run".into(),
                ..outcome(ask, Went::Failed, Some("failed"))
            };
            tasks.tell_for(1, &end, task).unwrap();
            let until = Instant::now() + Duration::from_secs(2);
            assert_eq!(live.began(ask, 1, until), Some(expected.clone()));
            let late = Kept::default();
            assert_eq!(
                late.reply_to(ask, 1, Instant::now(), &bus),
                Some(expected.clone())
            );
            // An empty report from a new publisher must not hide a saved end.
            let restarted = Kept::default();
            restarted.works(
                serde_json::from_value(json!({
                    "store_id":"a".repeat(32),"since_us":2,"tasks":[]
                }))
                .unwrap(),
            );
            assert_eq!(
                restarted.reply_to(ask, 1, Instant::now(), &bus),
                Some(expected)
            );
        }
    }

    #[test]
    fn an_unmeasured_volume_needs_an_answer_even_when_the_call_succeeded() {
        for name in ["volume_to", "set_setting.volume"] {
            let mut end = outcome("speaker", Went::Did, None);
            end.who = Actor::Voice;
            end.what = name.into();
            let reply = |end: &RobotOutcome| told(json!({"ok":true}), Some(end), true, None);
            let unknown = reply(&end);
            assert_eq!(unknown["state"], "done");
            assert_eq!(unknown["effect"], UNMEASURED);
            assert!(!crate::acts::all_did(&[unknown]));
            end.effect = Some(Effect::Already);
            assert_eq!(reply(&end)["effect"], "already");
            end.effect = Some(Effect::Changed);
            assert!(crate::acts::all_did(&[reply(&end)]));
            end.outcome = Went::Failed;
            assert!(reply(&end)["effect"].is_null());
        }
    }

    /// The last progress report and the end of the run travel on different topics.
    #[test]
    fn a_task_waiting_its_turn_cannot_hide_the_end_of_its_ask() {
        let progress = || {
            serde_json::from_value(json!({"store_id": "a".repeat(32), "since_us": 1,
                "tasks": [{"id": 7, "ask":"ask-7", "line_us":2, "status":"started",
                    "waits_for":"turn", "on":"robot"}]}))
            .unwrap()
        };
        for end_first in [false, true] {
            for (went, why, expected) in [
                (Went::Failed, Some("failed"), Began::AwaitingFailure),
                (Went::Dropped, Some("off"), Began::AwaitingFailure),
                (
                    Went::Did,
                    None,
                    Began::Reported(Report {
                        status: WorkStatus::Done,
                        why: None,
                        owed: None,
                    }),
                ),
                (
                    Went::Cut,
                    None,
                    Began::Reported(Report {
                        status: WorkStatus::Stopped,
                        why: None,
                        owed: None,
                    }),
                ),
            ] {
                let kept = Kept::default();
                let end = RobotOutcome {
                    who: Actor::Tasks,
                    what: "run".into(),
                    ..outcome("ask-7", went, why)
                };
                if end_first {
                    kept.keep(end);
                    kept.works(progress());
                } else {
                    kept.works(progress());
                    kept.keep(outcome("other", Went::Did, None));
                    assert_eq!(kept.began("ask-7", 2, Instant::now()), None);
                    kept.keep(end);
                }
                assert_eq!(kept.began("ask-7", 2, Instant::now()), Some(expected));
            }
        }
    }

    #[test]
    fn done_only_on_did_and_a_failure_says_why() {
        let taken = json!({"ok": true});
        let did = outcome("d-a1", Went::Did, None);
        assert_eq!(
            told(taken.clone(), Some(&did), true, None),
            json!({"ok": true, "state": "done"})
        );
        // A dance whose move never reached the body, with its light shown.
        let lit = RobotOutcome {
            undone: vec![pai_msgs::Undone {
                what: "move.dance_chill".into(),
                outcome: Went::Failed,
                why: "not_reached".into(),
                by: None,
            }],
            ..did
        };
        assert_eq!(
            told(taken.clone(), Some(&lit), true, None),
            json!({"ok": true, "state": "done", "undone": [
                {"what": "move.dance_chill", "outcome": "failed", "why": "not_reached"}]})
        );
        let failed = outcome("d-a1", Went::Failed, Some("stalled"));
        assert_eq!(
            told(taken.clone(), Some(&failed), true, None),
            json!({"ok": false, "state": "failed", "why": "stalled"})
        );
        let dropped = outcome("d-a1", Went::Dropped, None);
        assert_eq!(
            told(taken.clone(), Some(&dropped), true, None),
            json!({"ok": false, "state": "dropped", "why": "dropped"})
        );
        assert_eq!(
            told(taken, None, false, None),
            json!({"ok": true, "state": "started"})
        );
    }

    /// The light says what it was and is on its end alone, a setting in its reply too: the answer has it once
    /// either way, in the words of the list of what happened lately.
    #[test]
    fn what_it_was_and_is_comes_with_the_answer() {
        let light = Change::of(
            "your light",
            "white at level 1 of 5",
            "white at level 1 of 5",
        );
        let end = |went, changes: &[Change]| RobotOutcome {
            changes: changes.to_vec(),
            effect: (went == Went::Did).then_some(Effect::Already),
            ..outcome("d-a1", went, None)
        };
        let taken = json!({"ok": true});
        let same = "white at level 1 of 5";
        assert_eq!(
            told(
                taken.clone(),
                Some(&end(Went::Did, std::slice::from_ref(&light))),
                true,
                None
            ),
            json!({"ok": true, "state": "done", "effect": "already", "changed":false,
                "thing": "your light", "was": same, "now": same})
        );
        let volume = Change::of("volume", "50", "60");
        let both = [light.clone(), volume];
        let failed = told(taken, Some(&end(Went::Failed, &both)), true, None);
        assert_eq!(failed["ok"], false);
        assert_eq!(Change::of_reply(&failed), both);
        // Its reply said it already.
        let replied = json!({"ok": true, "result": {"thing": "volume", "was": 50, "now": 60}});
        let told = told(replied, Some(&end(Went::Did, &both[1..])), true, None);
        assert!(
            told["thing"].is_null() && told["changes"].is_null(),
            "{told}"
        );
        assert_eq!(told["result"]["now"], 60);
    }

    #[test]
    fn an_act_that_waits_for_another_has_not_begun_until_its_start_is_told() {
        let kept = Kept::default();
        let act = |id: &str, what: &str, kind: ActSort| {
            ActProgress::started((id, None), kind, what.to_owned(), 5, 0)
        };
        kept.goes(act("d-0-a1", "act.happy_wiggle", ActSort::Move));
        kept.goes(act("d-0-s1", "say", ActSort::Speech));
        kept.goes(ActProgress::waits(
            ("d-1-a1", None),
            ActSort::Move,
            "act.dance".into(),
            6,
        ));
        let ahead = "your happy wiggle, which is still going on";
        assert_eq!(kept.named("d-0-a1").as_deref(), Some(ahead));
        assert_eq!((kept.named("d-0-s1"), kept.named("d-9")), (None, None));
        assert_eq!(kept.named("d-1-a1"), None);
        let taken = json!({"ok": true, "state": NOT_BEGUN, WAITS_FOR: "d-0-a1"});
        let now = |outcome: Option<&RobotOutcome>| {
            let begun = kept.has_begun("d-1-a1");
            told(taken.clone(), outcome, begun, kept.named("d-0-a1"))
        };
        assert_eq!(
            now(None),
            json!({"ok": true, "state": NOT_BEGUN, WAITS_FOR: ahead, "next": COMES_BY_ITSELF})
        );
        // What can't be named leaves no id for the model to read.
        assert_eq!(
            told(taken.clone(), None, false, None),
            json!({"ok": true, "state": NOT_BEGUN, "next": COMES_BY_ITSELF})
        );
        kept.keep(outcome("d-0-a1", Went::Did, None));
        assert_eq!(kept.named("d-0-a1"), None);
        kept.goes(act("d-1-a1", "act.dance", ActSort::Move));
        assert_eq!(now(None), json!({"ok": true, "state": "started"}));
        let did = outcome("d-1-a1", Went::Did, None);
        assert_eq!(now(Some(&did)), json!({"ok": true, "state": "done"}));
    }

    #[test]
    fn a_wait_takes_an_outcome_kept_before_it_or_coming_during_it() {
        let kept = Arc::new(Kept::default());
        kept.keep(outcome("early", Went::Did, None));
        let soon = Instant::now() + Duration::from_millis(50);
        assert_eq!(kept.wait("early", soon).unwrap().ask, "early");
        let later = Arc::clone(&kept);
        let teller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            later.keep(outcome("late", Went::Failed, None));
        });
        let started = Instant::now();
        let got = kept.wait("late", started + Duration::from_secs(2));
        teller.join().unwrap();
        assert_eq!(got.unwrap().outcome, Went::Failed);
        assert!(
            started.elapsed() < Duration::from_secs(1),
            "woken, not timed out"
        );
        let none = Instant::now();
        assert!(
            kept.wait("never", none + Duration::from_millis(40))
                .is_none()
        );
        assert!(none.elapsed() >= Duration::from_millis(40));
    }

    /// "Light it up for a second and read it to me": the wait ends as the light shines, not as it goes out. A
    /// move's is its end.
    #[test]
    fn a_wait_for_a_light_ends_as_it_shines() {
        let kept = Arc::new(Kept::default());
        let act = |id: &str, kind| ActProgress::started((id, None), kind, "on".to_owned(), 5, 0);
        let (later, lit) = (Arc::clone(&kept), act("lit", ActSort::Light));
        let teller = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            later.goes(lit);
        });
        let began = Instant::now();
        assert!(kept.wait("lit", began + Duration::from_secs(5)).is_none());
        teller.join().unwrap();
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "woken, not timed out"
        );
        kept.goes(act("nod", ActSort::Move));
        let began = Instant::now();
        assert!(
            kept.wait("nod", began + Duration::from_millis(40))
                .is_none()
        );
        assert!(began.elapsed() >= Duration::from_millis(40));
        kept.keep(outcome("lit", Went::Cut, None));
        assert_eq!(kept.wait("lit", Instant::now()).unwrap().outcome, Went::Cut);
    }

    /// An outcome said on the bus is kept by its ask; one the contract's check refuses is not.
    #[test]
    fn an_outcome_on_the_bus_is_kept_by_its_ask() {
        let root = tempfile::Builder::new()
            .prefix("mo")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = Bus::new(root.path()).unwrap();
        let kept = Arc::new(Kept::default());
        let subscriber = bus
            .subscribe_typed(ActProgress::TOPIC, SUBSCRIBER, ActProgress::TYPE)
            .unwrap();
        keep_from(subscriber, Arc::clone(&kept)).unwrap();
        let mut body = pai_ipc::act_ends::ActEnds::on(&bus, "body").unwrap();
        let mut unchecked = outcome("bad ask", Went::Did, None);
        unchecked.what = "nod".into();
        body.tell(1, &unchecked).unwrap();
        body.tell(2, &outcome("l-9-a1", Went::Did, None)).unwrap();
        let until = Instant::now() + Duration::from_secs(2);
        assert_eq!(kept.wait("l-9-a1", until).unwrap().outcome, Went::Did);
        assert!(kept.wait("bad ask", Instant::now()).is_none());
    }

    /// Two ends of one ask, whichever comes first: that one stands, as `pai-world` has it (contract 0.336).
    #[test]
    fn the_first_end_of_an_ask_counts() {
        let ends = [
            outcome("a-1", Went::Dropped, Some("no_answer")),
            outcome("a-1", Went::Dropped, Some("too_late")),
        ];
        for (first, second) in [(0, 1), (1, 0)] {
            let kept = Kept::default();
            kept.keep(ends[first].clone());
            kept.keep(ends[second].clone());
            assert_eq!(
                kept.wait("a-1", Instant::now()).unwrap().why,
                ends[first].why
            );
        }
    }

    #[test]
    fn only_the_newest_are_kept() {
        let kept = Kept::default();
        for n in 0..KEPT + 3 {
            kept.keep(outcome(&format!("a{n}"), Went::Did, None));
        }
        let now = Instant::now();
        assert!(kept.wait("a0", now).is_none());
        assert!(kept.wait("a2", now).is_none());
        assert!(kept.wait("a3", now).is_some());
        assert!(kept.wait(&format!("a{}", KEPT + 2), now).is_some());
    }
}
