//! Long work for the lamp's agent (`pai-tasks`), handed over as the voice hands it today
//! (`crates/voice/src/agent_tasks.rs`), with R12's yes checked in code
//! (`docs/brain-v3-mind-checklist.md`, rows 33, 135 and 155): a task handed to an agent always
//! gets its own yes.
//!
//! - [`START_TASK`] offers the work: `tasks/status`, then `tasks/prepare`. Nothing starts; the
//!   model reads the work back and asks.
//! - [`CONFIRM_TASK`] starts it on a later line's yes: `tasks/status`, then the `tasks/run` goal,
//!   a `confirm` of what was prepared.
//! - A plain no ([`plain_no`]) drops it. Work the mind lets go (declined, replaced, lapsed) is
//!   never asked of pai-tasks again: pai-mind is no caller of `tasks/cancel` (contract 0.6), so
//!   it lapses there after `CONFIRM_MS`.
//!
//! The mind keeps the one offer waiting ([`Offer`]) and decides in code whether a yes may start
//! it ([`unconfirmable`]); the model is offered [`CONFIRM_TASK`] only while one could.
use crate::bus_door::SOURCE;
use pai_bus::Bus;
use pai_bus::action;
use pai_bus::service::{Client, Writer};
use pai_msgs::{Claim, PersonSlot};
use serde_json::{Value, json};
use std::io;
use std::time::{Duration, Instant};

/// Long work offered to the lamp's agent: prepared by pai-tasks, read back, not started.
pub const START_TASK: &str = "start_agent_task";
/// The prepared work started, on the person's yes, by `tasks/run`.
pub const CONFIRM_TASK: &str = "confirm_agent_task";
/// Where the target's alias is read, and the alias without it: copies of the voice's
/// `TARGET_ENVIRONMENT` and `DEFAULT_TARGET` (`crates/voice/src/agent_tasks.rs`).
pub const TARGET_ENVIRONMENT: &str = "PAI_TASKS_TARGET";
pub const DEFAULT_TARGET: &str = "office";
/// The lamp's own target (pai-tasks' `PAI_TARGET`, the voice's #5978): Hermes or OpenClaw on the
/// lamp itself. Work goes there when no target is set and pai-tasks has no [`DEFAULT_TARGET`]
/// (a lamp with no computer paired), as the voice's lamp alone is offered then (#6547).
pub const LAMP_TARGET: &str = "lamp";
/// A yes counts this long after the work was prepared: a copy of the voice's `CONFIRM_WITHIN`
/// and pai-tasks' `CONFIRM_MS`, past which the prepared work has expired.
pub const CONFIRM_WITHIN: Duration = Duration::from_secs(120);
/// Time the model's answer is given before the offer lapses: a yes is offered [`CONFIRM_TASK`]
/// only with this much left. The fast model's first-piece ceiling.
pub const ANSWER_MARGIN: Duration = crate::model::FIRST_WITHIN;
/// pai-tasks, the one server whose answers about work are taken (`deploy/product/pai-tasks.service`).
pub const TASKS: Writer = Writer::new("pai-tasks.service", "pai");

/// The note the model is given beside a later line while prepared work waits for its yes: the
/// voice's `pending_note` text, word for word (its plain case), `who` the one doing the work.
pub fn pending_note(who: &str) -> String {
    format!(
        "(For you to know, not to answer: you have prepared a task for {who} and asked the person whether to start it. If they say yes now, call {CONFIRM_TASK}; do not call {START_TASK} again for that work.)"
    )
}

/// The voice's note when the person said a plain no to the work read back
/// (`crates/voice/src/agent_tasks.rs`, `DECLINED_NOTE`), word for word.
pub const DECLINED_NOTE: &str = "(For you to know: they said no to the task you read back. It is dropped and nothing was started. Say only, in the conversation's language, that you won't start it. Call nothing.)";

fn function(name: &str, description: &str, parameters: Value) -> Value {
    json!({"type": "function", "function": {
        "name": name, "description": description, "parameters": parameters,
    }})
}

/// The task functions the model is offered, with the voice's names and wire: [`CONFIRM_TASK`]
/// only while prepared work waits for a yes this line could give.
pub fn tools(waiting: bool) -> Vec<Value> {
    let mut tools = vec![function(
        START_TASK,
        "Prepare long work the person asks for (writing or changing code, research, making a \
         file or an app) for the lamp's agent, which does it and tells them when it is done. \
         Call it only when they ask for such work, with the work in their words, whole. It does \
         not start the work: read the work back in a few words and ask if you should hand it \
         over. Never do the work yourself.",
        json!({"type": "object", "properties": {"task": {"type": "string",
            "description": "The work, as the person asked for it."}}, "required": ["task"]}),
    )];
    if waiting {
        tools.push(function(
            CONFIRM_TASK,
            "Start the work you prepared with start_agent_task. Call it only when the person has \
             just said yes to the work you read back; never on your own, and not if they said no \
             or something else. Say in a few words that you are handing it over.",
            json!({"type": "object", "properties": {}}),
        ));
    }
    tools
}

/// One ask of pai-tasks: its id, its cause (the line it answers), today's claim.
#[derive(Debug, Clone, PartialEq)]
pub struct TaskAsk {
    pub id: String,
    pub cause: Option<String>,
    pub claim: Claim,
}

/// Work pai-tasks prepared: its id and digest, which the confirm names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prepared {
    pub id: u64,
    pub digest: String,
}

/// Where long work goes: pai-tasks on the bus, or a test's list. Blocking: the mind calls it off
/// its answer's task. Each answer is Ok, or pai-tasks' short refusal code.
pub trait Tasks: Send + Sync + 'static {
    /// The work, in the person's words (private: only on the ask), prepared and not started.
    fn prepare(&self, ask: &TaskAsk, task: &str) -> Result<Prepared, String>;
    /// The prepared work started: `tasks/run`, its goal's call id the ask's id.
    fn run(&self, ask: &TaskAsk, prepared: &Prepared) -> Result<(), String>;
    /// The computer the work goes to.
    fn target(&self) -> String {
        DEFAULT_TARGET.to_owned()
    }
}

/// Work prepared and read back, waiting for its person's yes.
#[derive(Debug, Clone)]
pub(crate) struct Offer {
    /// The offer's line, and the person who said it.
    pub line: String,
    pub who: Option<PersonSlot>,
    pub prepared: Prepared,
    pub at: Instant,
    /// The revocation counter right after its start: kept only if no no or start moved it since.
    pub generation: u64,
}

/// Codes of a [`CONFIRM_TASK`] the mind refused itself, told to the model and in the decision.
pub mod confirm_refused {
    /// No prepared work waits.
    pub const NO_OFFER: &str = "no_offer";
    /// The confirm came in the offer's own answer, before any yes.
    pub const SAME_LINE: &str = "same_line";
    /// Past [`super::CONFIRM_WITHIN`].
    pub const LAPSED: &str = "lapsed";
}

/// Why a yes on `line` could not start `offer`, `margin` before its time is up; None when it
/// could. As the voice's `may_confirm`, and contract 0.6's consent: a later line within the time
/// allowed, with no check of who said it. The offer's `who` is kept for the record (the journal
/// line of each start): refusing two placed people waits for a test with real people.
pub(crate) fn unconfirmable(offer: &Offer, line: &str, margin: Duration) -> Option<&'static str> {
    if offer.line == line {
        Some(confirm_refused::SAME_LINE)
    } else if offer.at.elapsed() + margin > CONFIRM_WITHIN {
        Some(confirm_refused::LAPSED)
    } else {
        None
    }
}

/// The most bytes of a code the decision and the model are given, as a decision's setting holds.
pub const MOST_CODE: usize = 32;

/// A refusal's code as the decision and the model are told it: kept when it is a short code
/// (`pai_msgs::is_code`, at most [`MOST_CODE`] bytes), else `refused`, so no free text a server
/// wrote reaches the decision.
pub fn short_code(code: &str) -> String {
    if code.len() <= MOST_CODE && pai_msgs::is_code(code) {
        code.to_owned()
    } else {
        "refused".to_owned()
    }
}

/// A run's answers that prove the work did not start: refused before it was sent (`no_status`,
/// `no_session`, `no_store`), by the bus or pai-tasks' route (`not_allowed`, `untrusted`,
/// `watch_disabled`, `bad_request`, `wrong_operation`), or by pai-tasks before its commit
/// (`expired`, `bad_guard`, `conflict`, `request_conflict`, `stale_session`,
/// `stale_confirmation`, `not_found`, `not_confirmed`). Every other answer may follow a commit:
/// `uncertain`, `storage`, `timed_out`, `unavailable`, `failed`, and `busy`, which pai-tasks also
/// answers when its goal can't be taken after the owner committed the confirm.
pub const NOTHING_RAN: [&str; 16] = [
    "no_status",
    "no_session",
    "no_store",
    "not_allowed",
    "untrusted",
    "watch_disabled",
    "bad_request",
    "wrong_operation",
    "expired",
    "bad_guard",
    "conflict",
    "request_conflict",
    "stale_session",
    "stale_confirmation",
    "not_found",
    "not_confirmed",
];

/// The words a plain no is made of, at least one of them, and the words it may have beside them:
/// copies of the voice's `NO_WORDS` and `NO_BESIDE` (`crates/voice/src/services.rs`), its
/// Vietnamese words with them.
pub(crate) const NO_WORDS: [&str; 13] = [
    "no", "nope", "nah", "don't", "dont", "cancel", "stop", "không", "đừng", "thôi", "hủy", "huỷ",
    "never",
];
const NO_BESIDE: [&str; 9] = [
    "please", "lamp", "hey", "it", "that", "thanks", "mind", "now", "đi",
];

/// Whether `words` are a plain no and nothing else ("No.", "Don't start it.", "Cancel."): a copy
/// of the voice's `plain_no` (`crates/voice/src/services.rs`). At most six words, no question, a
/// no word in it, and "send", "start", "begin", "do" or "run" only after "don't", "dont" or
/// "đừng", so "no, start it" is never a no.
pub fn plain_no(words: &str) -> bool {
    if words.trim_end().ends_with('?') {
        return false;
    }
    let words: Vec<String> = words
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|word| {
            word.trim_matches(['\'', '’'])
                .replace('’', "'")
                .to_lowercase()
        })
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() || words.len() > 6 {
        return false;
    }
    let mut no = false;
    let mut negated = false;
    for word in &words {
        let word = word.as_str();
        if NO_WORDS.contains(&word) {
            no = true;
            negated |= matches!(word, "don't" | "dont" | "đừng");
        } else if matches!(word, "send" | "gửi" | "start" | "begin" | "do" | "run") {
            if !negated {
                return false;
            }
        } else if !NO_BESIDE.contains(&word) {
            return false;
        }
    }
    no
}

/// The longest one call about work (a prepare or a run, each with its status) waits for
/// pai-tasks, every try included: a copy of the voice's `agent_tasks::DEADLINE`, longer than
/// pai-tasks' own 1.1 s so that a change it is unsure of can be asked for again.
pub const TASK_LIMIT: Duration = Duration::from_millis(3_500);
/// What pai-tasks answers when it cannot say whether a change was made, or when it never began:
/// asked again, exactly, which gives back what was done if it was. Copies of the voice's
/// `ASK_AGAIN` and `AGAIN_AFTER` (`crates/voice/src/agent_tasks.rs`).
pub const ASK_AGAIN: [&str; 3] = ["uncertain", "busy", "timeout"];
pub const AGAIN_AFTER: Duration = Duration::from_millis(100);

/// Long work asked of pai-tasks on the bus, with the requests the voice sends it today
/// (`crates/voice/src/agent_tasks.rs`). Prepare: `tasks/status` for the store's guard, then
/// `tasks/prepare` with the work and the target. Run, on the person's later yes: the status
/// again, then the `tasks/run` goal, a `confirm` of what was prepared. The prepare's and the
/// goal's call ids are their asks' ids, so pai-tasks' outcome carries the run's; both bodies
/// carry the ask's `cause` and `claim` (contract 0.6), and pai-tasks puts the confirm's cause in
/// the run's outcome. No `tasks/cancel`: pai-mind is no caller of it.
pub struct BusTasks {
    bus: Bus,
    /// The target work was last prepared on: [`TARGET_ENVIRONMENT`]'s, else [`DEFAULT_TARGET`]
    /// until pai-tasks refuses it, then [`LAMP_TARGET`].
    target: std::sync::Mutex<String>,
    /// Whether [`TARGET_ENVIRONMENT`] named the target: then it is the only one asked.
    named_target: bool,
    /// A test's: each reply named as `pai-tasks.service`'s in the kernel's place.
    #[cfg(any(test, feature = "test-seam"))]
    named: bool,
}

impl BusTasks {
    /// The target from [`TARGET_ENVIRONMENT`], else [`DEFAULT_TARGET`], as the voice reads it. The
    /// voice's pick of the lamp's own target when pai-tasks has one (#5978) is not made here.
    pub fn new(bus: Bus) -> Self {
        let named = pai_env::var(TARGET_ENVIRONMENT)
            .ok()
            .filter(|target| !target.is_empty());
        Self {
            bus,
            named_target: named.is_some(),
            target: std::sync::Mutex::new(named.unwrap_or_else(|| DEFAULT_TARGET.to_owned())),
            #[cfg(any(test, feature = "test-seam"))]
            named: false,
        }
    }

    /// [`Self::new`] whose requests take only `pai-tasks.service`'s replies, each reply's sender
    /// named so by the bus's test seam (root here: `pai` is no user on a test machine), so a test
    /// runs the lamp's path on Linux too; with `test-seam`, another crate's test (pai-sim's tasks
    /// stand-in).
    #[cfg(any(test, feature = "test-seam"))]
    pub fn named_for_test(bus: Bus) -> Self {
        Self {
            named: true,
            ..Self::new(bus)
        }
    }

    /// One request, its body kept whole (its guard's request id with it) on each try.
    fn ask(&self, until: Instant, call: &str, op: &str, body: &Value) -> Result<Value, String> {
        let stem = format!("pai_msgs/Tasks{}{}", op[..1].to_ascii_uppercase(), &op[1..]);
        let name = format!("tasks/{op}");
        // The person's words go on `prepare`: on a lamp, only pai-tasks' reply is taken.
        #[cfg(target_os = "linux")]
        let client = Client::new_private_from(&self.bus, &name, &stem, SOURCE, &[TASKS]);
        // Off Linux no reply's sender is named, and a named server's reply is never taken.
        #[cfg(not(target_os = "linux"))]
        let client = Client::new_private(&self.bus, &name, &stem, SOURCE);
        #[cfg(any(test, feature = "test-seam"))]
        let client = if self.named {
            const NAMED: &[Writer] = &[Writer::new("pai-tasks.service", "root")];
            let namer = Box::new(|_: Option<&pai_bus::service::Caller>| {
                Some(pai_bus::service::Caller {
                    pid: 1,
                    uid: 0,
                    unit: Some("pai-tasks.service".into()),
                })
            });
            Client::new_private_from_naming(&self.bus, &name, &stem, SOURCE, NAMED, namer)
        } else {
            client
        };
        let mut client = client.map_err(|_| "unavailable".to_owned())?;
        tried(until, call, |id, left| match client.call(id, body, left) {
            Ok(reply) if reply["ok"] == false => {
                Err(reply["code"].as_str().unwrap_or("refused").to_owned())
            }
            Ok(reply) => Ok(reply),
            Err(error) => Err(refusal(&error)),
        })
    }

    fn status(&self, until: Instant, call: &str) -> Result<Value, String> {
        self.ask(until, call, "status", &json!({}))
    }
}

/// `once` tried with the time left before `until`, and again, as the voice's `ask_until_sure`,
/// while pai-tasks answers one of [`ASK_AGAIN`] and more than [`AGAIN_AFTER`] is left after the
/// try, under call ids `call`, `call-a1`, `call-a2`, ...: the bus keeps each
/// call id's reply and gives it back, so a try under the same id would never reach pai-tasks.
/// At most 35 tries within [`TASK_LIMIT`], so the longest suffix is `-a34`.
fn tried<T>(
    until: Instant,
    call: &str,
    mut once: impl FnMut(&str, Duration) -> Result<T, String>,
) -> Result<T, String> {
    let left = || until.saturating_duration_since(Instant::now());
    let mut tries = 0;
    loop {
        let id = match tries {
            0 => call.to_owned(),
            n => format!("{call}-a{n}"),
        };
        tries += 1;
        match once(&id, left()) {
            Err(code) if ASK_AGAIN.contains(&code.as_str()) && left() > AGAIN_AFTER => {
                std::thread::sleep(AGAIN_AFTER);
            }
            done => return done,
        }
    }
}

/// A refused call's short code: the server's reason (`not allowed` is `not_allowed`), or
/// `unavailable` for a pai-tasks away, late or saying more than a code.
fn refusal(error: &io::Error) -> String {
    let code = error.to_string().replace(' ', "_");
    if pai_msgs::is_code(&code) {
        code
    } else {
        "unavailable".to_owned()
    }
}

/// A copy of the voice's `nonce()`: request ids that a restarted mind never gives again.
fn nonce() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_nanos())
}

/// The store's guard from a status answer, as the voice makes it, its request id unique:
/// `mind-<step>-<nonce>`, at most 31 bytes, within pai-tasks' 64.
fn guard(status: &Value, step: &str) -> Result<Value, String> {
    match (status["store_id"].as_str(), status["revision"].as_u64()) {
        (Some(store), Some(revision)) => Ok(json!({"store_id": store, "revision": revision,
            "request_id": format!("mind-{step}-{}", nonce())})),
        _ => Err("no_store".to_owned()),
    }
}

/// The `tasks/run` goal's confirm, from a fresh status, with the ask's cause and claim
/// (contract 0.6): refused before it is sent when the status has no store or no session, as the
/// voice refuses.
pub fn confirm(status: &Value, ask: &TaskAsk, prepared: &Prepared) -> Result<Value, String> {
    let session = status["summary"]["session_id"]
        .as_str()
        .ok_or_else(|| "no_session".to_owned())?;
    Ok(
        json!({"op": "confirm", "guard": guard(status, "r")?, "id": prepared.id,
        "prepared_digest": prepared.digest, "session_id": session, "cause": ask.cause,
        "claim": ask.claim}),
    )
}

impl Tasks for BusTasks {
    fn prepare(&self, ask: &TaskAsk, task: &str) -> Result<Prepared, String> {
        let id = &ask.id;
        let until = Instant::now() + TASK_LIMIT;
        let status = self.status(until, &format!("{id}-s"))?;
        let prepare = |target: &str| -> Result<Value, String> {
            Ok(json!({"guard": guard(&status, "p")?, "text": task,
                "target": target, "cause": ask.cause, "claim": ask.claim}))
        };
        let target = self.target();
        // The ask's bus call id is its ask id (contract 0.6).
        let prepared = match self.ask(until, id, "prepare", &prepare(&target)?) {
            // No target set and none of that alias here (a lamp with no computer paired: "prepare
            // refused: target" on the main test lamp, 21 Dec): the lamp's own, once, under a
            // call id of its own, since the bus gives a call id's first reply back. The refusal
            // changed nothing, so the same status's guard holds.
            Err(code) if code == "target" && !self.named_target && target != LAMP_TARGET => {
                let prepared = self.ask(
                    until,
                    &format!("{id}-lamp"),
                    "prepare",
                    &prepare(LAMP_TARGET)?,
                )?;
                *self
                    .target
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner) = LAMP_TARGET.to_owned();
                prepared
            }
            other => other?,
        };
        match (
            prepared["id"].as_u64(),
            prepared["prepared_digest"].as_str(),
        ) {
            (Some(id), Some(digest)) => Ok(Prepared {
                id,
                digest: digest.to_owned(),
            }),
            _ => Err("not_prepared".to_owned()),
        }
    }

    fn run(&self, ask: &TaskAsk, prepared: &Prepared) -> Result<(), String> {
        let id = &ask.id;
        let until = Instant::now() + TASK_LIMIT;
        // Nothing is sent before this status answers, so its failure proves nothing ran.
        let status = self
            .status(until, &format!("{id}-c"))
            .map_err(|_| "no_status".to_owned())?;
        let confirm = confirm(&status, ask, prepared)?;
        let mut run =
            action::Client::new_private(&self.bus, "tasks/run", "pai_msgs/TasksRun", SOURCE)
                .map_err(|_| "unavailable".to_owned())?;
        // One try: a goal is an ask, and one under another call id would be an ask the
        // decision never named. pai-tasks' `uncertain` comes back as it is, so the offer is
        // forgotten, never cancelled; a refusal before pai-tasks' commit keeps it for the next yes.
        let left = until.saturating_duration_since(Instant::now());
        match run.goal(id, &confirm, left) {
            Ok(Ok(_)) => Ok(()),
            Ok(Err(code)) => Err(code),
            Err(error) => Err(refusal(&error)),
        }
    }

    fn target(&self) -> String {
        self.target
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}
