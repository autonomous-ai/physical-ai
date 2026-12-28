//! What a person asks of their timers and reminders: set, repeat, list, cancel, move, snooze.
//! Each is one named call with its arguments ([`catalog`] has the words a model reads), checked
//! here, done once on the store, read back, and answered with what was established. The store's
//! own thread does a whole call at a time ([`crate::runtime`]), so nothing changes between its
//! reads and its change. A change the store didn't confirm is unknown, and never asked again.
use crate::{
    engine::{text_error, valid_text},
    protocol::{Asker, Guard, Request, refusal},
    time::{
        Deadline, Fold, MAX_AFTER_SECONDS, MAX_EVERY_MINUTES, Repeat, Weekday, When, validate_zone,
    },
};
pub use pai_msgs::ScheduleCaller as Caller;
use serde::Deserialize;
use serde_json::{Value, json};
use std::ffi::OsStr;

/// A function as a model is told of it (docs/tools.md).
#[derive(Clone, Debug, Eq, PartialEq, serde::Serialize)]
pub struct Function {
    pub name: &'static str,
    pub description: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parameters: Option<Value>,
}

/// The tool [`with_move`] adds, after the six [`NAMES`].
pub const MOVE: &str = "move_reminder";
/// The tool [`with_move`] adds after that one.
pub const CHANGE_TIMER: &str = "change_timer";
/// Leave out occurrences without ending their series.
pub const SKIP: &str = "skip_reminder";
const ADDED: [&str; 3] = [MOVE, CHANGE_TIMER, SKIP];
/// The one tool that only reads.
pub const LIST: &str = "list_reminders";

/// The schedule tools that change an existing timer or reminder.
pub fn with_move(mut catalog: Vec<Function>) -> Vec<Function> {
    let time = json!({"type":"string","description":"The new local time in exact HH:MM, 00:00 through 23:59."});
    catalog.push(Function {
        name: MOVE,
        description: MOVE_DESCRIBED,
        parameters: Some(json!({"type":"object","properties":{
            "id":{"type":"integer","minimum":1,"description":"An exact ID from list_reminders; never guess one."},
            "text":{"type":"string","description":"What the reminder is for, in the person's words (\"go home\"), when no id is known."},
            "time":time,
            "day":{"type":"string","description":"The day it is to come on, from the time now: today, tomorrow or exact YYYY-MM-DD. For one that repeats it changes nothing."}
        },"required":["time","day"]})),
    });
    catalog.push(Function {
        name: CHANGE_TIMER,
        description: CHANGE_TIMER_DESCRIBED,
        parameters: Some(json!({"type":"object","properties":{
            "id":{"type":"integer","minimum":1},
            "more_seconds":{"type":"integer","description":"So much longer than now, in whole seconds; less than 0 for shorter."},
            "left_seconds":{"type":"integer","minimum":1,"description":"So long from now, in whole seconds, whatever was left."}
        },"required":["id"]})),
    });
    catalog.push(Function {
        name: SKIP,
        description: "Leave out part of a repeating reminder only when asked. Keep the series. To put a day back ('I can make it after all, remind me then too'), give the existing series id, that day and restore=true. Its usual times are already set. Use this for a temporary stop, including 'no water reminders today', 'skip tomorrow' or 'not this week'. Choose by id from the list or by text. A day without a time skips every occurrence that day. Give through for a range, including the last day. If they are back on Friday, Thursday is the last day off. Name the last day off when confirming a pause.",
        parameters: Some(json!({
          "type": "object",
          "properties": {
            "id": {
              "type": "integer",
              "minimum": 1,
              "description": "The series id from the list."
            },
            "text": {
              "type": "string",
              "description": "What the reminder is for, when its id is unknown."
            },
            "day": {
              "type": "string",
              "description": "First day to skip or the one day to restore: today, tomorrow, a lowercase weekday or YYYY-MM-DD. next skips one occurrence. this_week skips today through Sunday."
            },
            "restore": {
              "type":"boolean",
              "description":"True brings back the usual reminders on one skipped day, as in 'do remind me today after all'. Omit time and through. False leaves that day out."
            },
            "through": {
              "type": "string",
              "description": "Last day to skip, inclusive. For a pause through Saturday use day=today, through=saturday. To resume on Saturday use through=friday."
            },
            "time": {
              "type": "string",
              "description": "HH:MM only for one particular time on the specified day."
            }
          },
          "required": [
            "day"
          ]
        })),
    });
    catalog
}

/// `change_timer`'s description, as Bench M2 counted it (#12964, 26 Dec): with it 21 of 24 changes were right, without it 9. There
/// was no call for "Two more minutes", and the talk said yes and did nothing.
const CHANGE_TIMER_DESCRIBED: &str = "Change how long a timer they set still runs, when they want more time, less, or another end: \"two more minutes\", \"make it ten\", \"let it ring at three\". It keeps the timer and its words. Give its id from what you are told of the timers, and either `more_seconds` or `left_seconds`. It answers when it rings now.";

/// `move_reminder`'s description.
const MOVE_DESCRIBED: &str = "Change the time of a reminder the person set, only when asked: \"move my 4 PM reminder to 4:30\", \"make the go-home reminder 5 o'clock\". It keeps the reminder's words and how it repeats (daily stays daily, weekly keeps its weekday) and changes only its time; never cancel and set it again yourself. Give its id from the current list, or, with no id, its text: the words of what it reminds them of. If several match, or none, you are told which and nothing moves: ask which, naming each in a few words. A timer, or a reminder every so many minutes or hours, is not moved by clock: you are told so. Say the change once, with its new time and how it repeats, only after moved is true.";
/// Told beside a list that left out `hidden` reminders or timers as
/// someone's own ([`HIDDEN`]): never told as the whole list, and
/// nothing of them guessed.
pub const HIDDEN: &str = "hidden: how many more reminders or timers are set that belong to someone, left out of this list. Never call this list all that is set, or say none are set, and never guess what they are, when, or whose. Say there are that many more that belong to someone, and if they are theirs, to ask again where you can see their face.";
/// Told beside a list asked `pending_only` that left out items set but not
/// yet due (#1595).
pub const NOT_YET_DUE: &str = "Timers or reminders are set that are not due yet, so they are not in this list. List again without pending_only before saying none are set, or to find one to cancel.";

macro_rules! list_before {
    () => {
        "Read one bounded page of active timers and reminders, oldest first. Each item's kind is timer (set with set_timer) or reminder. To say what is set, or to find one to cancel, leave pending_only out. If next_after_id is present, use it as after_id to read more; never describe an incomplete page as the whole list. If not_yet_due, how many are set and not yet due in all, is more than 0, timers or reminders are set: list again without pending_only before saying none are."
    };
}
macro_rules! list_asked {
    () => {
        "Any question about their own reminders or timers at any point, in any wording or language, even one that sounds a word short, is answered only after calling this in that turn, not lamp_help. set_day/set_clock say when each was set, as 'yesterday at 09:00'; if null, say you don't know when. Never list reminders unasked."
    };
}
macro_rules! list_said {
    () => {
        "said_recently: said in the last 7 days; said_day/said_clock: when you said it; waiting_for_answer: said late, unanswered. Asked what was set earlier, use both lists: 'I reminded you at 10:49'. Older ones are in neither: ask recall."
    };
}
/// `list_reminders`' description before questions about reminders were
/// named in it: the first part of every description since.
pub const LIST_BEFORE: &str = list_before!();
/// What `list_reminders`' description adds (the person's call, 30 Oct): a
/// question about a reminder, what is set, when it is due or when it was
/// set, is answered from this list, not from memory, and the list is never
/// read out unasked (rule 8). Any such question, in any wording or language,
/// even one heard a word short, is answered only after the call in that turn
/// (#7987: the exact phrases' forced call stays as it is). Their own
/// reminders and timers, at any point in a conversation, are this, not
/// faq's `lamp_help`, which tells how reminders work (#8181: in gate 1126
/// a 2nd line's reminders question went there); "(what is set, when due or
/// set)" left to fit 1,024 bytes. On both routes: they declare the same
/// catalog.
pub const LIST_ASKED: &str = list_asked!();
/// What it adds for reminders already said (29e7, 2 Nov: four said late,
/// then gone, and six minutes later "I don't see either still set").
pub const LIST_SAID: &str = list_said!();
/// `list_reminders`' description.
pub const LIST_DESCRIBED: &str = concat!(list_before!(), " ", list_asked!(), " ", list_said!());

/// Told beside a list whose `said_recently` holds one just said, with its
/// id (C68): it may still be snoozed or cancelled.
pub const JUST_SAID: &str = "A said_recently item with an id was just said and can still be changed: 'snooze it' or 'again in N minutes' is snooze_reminder, 'cancel it' is cancel_reminder, with that id.";

/// How long a snooze is when the person gives no length ("snooze it"):
/// five minutes, as the lamp says it.
pub const SNOOZE_DEFAULT_SECONDS: u64 = 300;

/// Told when a snooze or cancel names a one-time reminder said longer ago
/// than `crate::engine::SAID_SNOOZABLE_MS`, or already snoozed or
/// cancelled since (C68): nothing changed.
pub const SAID_TOO_LONG_AGO: &str = "That reminder was already said, and it can no longer be snoozed or cancelled: nothing was snoozed or cancelled now. Say so plainly, never that it is snoozed; if they still want it, offer to set it again.";

/// Beside the time one is due, where a time was asked for. `pai-mind` puts the time in words for the talk, and says so in its
/// place. One asked for by its length says that instead ([`runs_for`]): with this beside "twenty seconds" the lamp said "it'll
/// ring at four twenty-eight and fifty-one" (27 Dec).
pub const SAY_CLOCK: &str =
    "Say its time as `clock`, the local HH:MM it is due, never read from `local`.";

/// How long a timer runs from now, in the terms it was asked for: "20 seconds", "1 hour 30 minutes".
pub fn runs_for(seconds: u64) -> String {
    let units = [
        ("day", seconds / 86_400),
        ("hour", seconds / 3_600 % 24),
        ("minute", seconds / 60 % 60),
        ("second", seconds % 60),
    ];
    let said: Vec<String> = (units.iter())
        .filter(|(_, n)| *n > 0)
        .map(|(unit, n)| format!("{n} {unit}{}", if *n == 1 { "" } else { "s" }))
        .collect();
    said.join(" ")
}

/// Where a change that was made says what they have to be told of it, whatever was said before. Not `next`, which also
/// says how to speak of a change that is done, as the light's does: nothing is missing there.
pub const TELL_THEM: &str = "tell_them";

/// Those with the same words that run beside the new one ([`same_words_run`]).
pub const STILL_RUNNING: &str = "still_running";

/// Told when one is set or put off while the time of day isn't known.
pub const NO_CLOCK: &str = "It is saved, and is counted from now. You don't know the time of day just now: say how long it takes, and no time.";

/// Voice reserves 16 bytes in its provider's 4096-byte tool-result allowance.
pub const MAX_RESULT_BYTES: usize = 4096 - 16;
pub const NAMES: [&str; 6] = [
    "set_timer",
    "set_reminder",
    "repeat_reminder",
    "list_reminders",
    "cancel_reminder",
    "snooze_reminder",
];

pub fn is_tool(name: &str) -> bool {
    NAMES.contains(&name) || ADDED.contains(&name)
}

/// `on` only (#8182), read by pai-voice alone (this catalog always asks): a
/// timer or a reminder whose length or time the person's words did not give
/// is never guessed. Off unless set.
pub const ASKS_HOW_LONG_SWITCH: &str = "PAI_TIMER_ASKS_HOW_LONG";

/// Whether [`ASKS_HOW_LONG_SWITCH`] is `on` in this process's environment.
pub fn asks_how_long_from_environment() -> bool {
    pai_env::var_os(ASKS_HOW_LONG_SWITCH).as_deref() == Some(OsStr::new("on"))
}

/// The existing provider's small Schema vocabulary. Runtime validation below
/// is stricter than a model schema; byte limits and unknown fields are checked.
pub fn catalog() -> Vec<Function> {
    with_move(asking_how_long(catalog_with(true), true))
}

/// `catalog` with [`ASKS_HOW_LONG_SWITCH`] on (`on`): `set_timer` and
/// `set_reminder` say to ask for a length or time not given.
pub fn asking_how_long(mut catalog: Vec<Function>, on: bool) -> Vec<Function> {
    if on {
        for function in &mut catalog {
            match function.name {
                "set_timer" => function.description = SET_TIMER_ASKS,
                "set_reminder" => function.description = SET_REMINDER_ASKS,
                _ => {}
            }
        }
    }
    catalog
}

/// `set_timer`'s description with [`ASKS_HOW_LONG_SWITCH`] on: off's, and
/// to ask for a length the words did not give. When it asks what a timer is
/// for, its words are fixed and name the timer, so the voice's reply lends
/// the asked line's length (`reminders::asked_gave_when` in pai-voice; the
/// Reviewer-lead's P2 on #8274).
const SET_TIMER_ASKS: &str = "Set a timer or a relative reminder only when asked. For a duration from now, such as 'in two minutes', 'in ten minutes', or 'in an hour', use this tool with the requested label and whole seconds (120, 600, or 3600 respectively); never round to a clock time. If the person's words give no length, never choose one: set nothing and ask only, in a few words, 'For how long?', then set it from their answer. If you ask what it is for, ask only 'What's the timer for?'. Confirm the returned time only after durable success. If the outcome is unknown, list current reminders before asking again.";

/// `set_reminder`'s with the switch on: off's, and to ask for a time the
/// words did not give, and what it is for in fixed words, as `set_timer`'s.
const SET_REMINDER_ASKS: &str = "Set one reminder at a requested local clock time, such as 'at nine tomorrow morning'. For relative times from now, use set_timer with the requested label and whole seconds instead; do not round to HH:MM. If the person's words give no time, never choose one: set nothing and ask only, in a few words, 'What time?', then set it from their answer. Ask for missing or ambiguous intent; to ask what it is for, ask only 'What should I remind you about?'. Never calculate a Unix timestamp.";

/// [`catalog`] with a reminder every so often (`every`), as a lamp has it, or
/// without, for a test.
pub fn catalog_with(every: bool) -> Vec<Function> {
    let text = json!({"type":"string","description":"A short label: 1 to 300 UTF-8 bytes, without control characters."});
    let seconds = json!({"type":"integer","minimum":1,"maximum":MAX_AFTER_SECONDS});
    // Not required, nor a reminder's time: what the call must have is made up when the person said
    // none ("Set a tea timer." set 3 minutes or 4, "Remind me to call my mum." ten o'clock). Without
    // it [`Failure::NoLength`] and [`Failure::NoTime`] answer.
    let wake = json!({"type":"boolean","description":"True only when they ask you to wake them from sleep. Leave it out for ordinary timers and reminders."});
    let theirs = json!({"type":"integer","minimum":1,"maximum":MAX_AFTER_SECONDS,"description":"The length they said, in whole seconds. Leave it out when they said none: then nothing is set, and you ask them for how long."});
    let their_time = json!({"type":"string","description":"The time they said, as local HH:MM, 00:00 through 23:59. Leave it out when they said none: then nothing is set, and you ask them what time."});
    let time =
        json!({"type":"string","description":"Local time in exact HH:MM, 00:00 through 23:59."});
    let zone = json!({"type":"string","description":"An IANA time-zone name, only if specified; otherwise use the lamp's configured zone."});
    let id = json!({"type":"integer","minimum":1,"description":"An exact ID from list_reminders; never guess one."});
    let function = |name, description, properties, required| Function {
        name,
        description,
        parameters: Some(json!({"type":"object","properties":properties,"required":required})),
    };
    vec![
        function(
            NAMES[0],
            "Set a timer or a relative reminder only when asked. For a duration from now, such as 'in two minutes', 'in ten minutes', or 'in an hour', use this tool with the requested label and whole seconds (120, 600, or 3600 respectively); never round to a clock time. Confirm the returned time only after durable success. If the outcome is unknown, list current reminders before asking again.",
            json!({"text":text,"wake":wake,"seconds":theirs}),
            json!(["text"]),
        ),
        function(
            NAMES[1],
            "Set one reminder at a requested local clock time, such as 'at nine tomorrow morning'. For relative times from now, use set_timer with the requested label and whole seconds instead; do not round to HH:MM. Ask for missing or ambiguous intent; never calculate a Unix timestamp.",
            json!({"text":text,"wake":wake,"time":their_time,"day":{"type":"string","description":"today, tomorrow, next, or exact YYYY-MM-DD; omitted means the next strictly future occurrence."},"zone":zone,"fold":{"type":"string","enum":["earlier","later","reject"]}}),
            json!(["text"]),
        ),
        if every {
            function(
                NAMES[2],
                "Repeat a reminder daily or weekly at the requested local time, or every so many minutes or hours. Weekly needs a weekday; daily must omit it; both need time. For 'every hour', 'every 2 hours' or 'every 20 minutes', use every interval with whole minutes or whole hours, never both, from a minute to 24 hours, and no time; with a span such as 'from 8 to 6', add from and to as HH:MM (either order; one across midnight is fine): it comes at both ends too. 'Stop reminding me' cancels the whole series with cancel_reminder.",
                json!({"text":text,"wake":wake,"time":time,"every":{"type":"string","enum":["daily","weekly","interval"]},"weekday":{"type":"string","enum":["monday","tuesday","wednesday","thursday","friday","saturday","sunday"]},"minutes":{"type":"integer","minimum":1,"maximum":MAX_EVERY_MINUTES},"hours":{"type":"integer","minimum":1,"maximum":MAX_EVERY_MINUTES / 60},"from":time,"to":time,"zone":zone}),
                json!(["text", "every"]),
            )
        } else {
            function(
                NAMES[2],
                "Repeat a reminder daily or weekly at the requested local time. Weekly needs a weekday; daily must omit it.",
                json!({"text":text,"wake":wake,"time":time,"every":{"type":"string","enum":["daily","weekly"]},"weekday":{"type":"string","enum":["monday","tuesday","wednesday","thursday","friday","saturday","sunday"]},"zone":zone}),
                json!(["text", "time", "every"]),
            )
        },
        function(
            NAMES[3],
            LIST_DESCRIBED,
            json!({"pending_only":{"type":"boolean","description":"true lists only items that are due now and not yet said; leave it out to list everything that is set."},"after_id":{"type":"integer","minimum":0}}),
            json!([]),
        ),
        function(
            NAMES[4],
            "Permanently cancel a timer or reminder the person set, only when asked. If the person names a break and wants the series to continue, use skip_reminder. For a permanent cancellation, as in \"cancel my water reminder\", give its id from the current list (read without pending_only), or its text if no id is known. By text, only a single matching item is cancelled. With several matches or none, you are told and nothing is cancelled. For a timer, cancel only an item whose kind is timer. For a reminder, only one whose kind is reminder. Leave the lamp's own hints to its skills.",
            json!({"id":id,"text":{"type":"string","description":"What the reminder or timer is for, in the person's words (\"drink water\"), when no id is known."}}),
            json!([]),
        ),
        function(
            NAMES[5],
            "Postpone the selected currently due occurrence by whole seconds. This preserves a repeating reminder's original schedule. Use an ID from the current list. A one-time reminder just said (said_recently with an id) is set again that many seconds from now. 'Snooze it' with no length is 300 seconds. Never say it is snoozed unless this returns committed.",
            json!({"id":id,"seconds":seconds}),
            json!(["id", "seconds"]),
        ),
    ]
}

/// The tools on one store: each of a call's reads and its change goes to `ask`, which gives the
/// store's reply ([`crate::engine::Engine::answer`], a refusal as [`crate::protocol::refusal`]).
pub struct Tools<'a> {
    ask: &'a dyn Fn(&Request) -> Value,
    /// The agent's work that asks (`agent:7`), when one does. What it sets keeps that in the id of its
    /// ask (`agent:7.` and the rest), which is stored with each item, and it changes no other.
    work: Option<&'a str>,
    /// The line behind the act. A new act id can still answer the same line.
    line: Option<&'a str>,
}

impl<'a> Tools<'a> {
    pub fn new(ask: &'a dyn Fn(&Request) -> Value) -> Self {
        Self {
            ask,
            work: None,
            line: None,
        }
    }

    /// `{"ok":true,"result":{…}}`, or `{"ok":false,"code","error"}`. Successful result objects fit
    /// Voice's separate model-result budget. Failure sentences are fixed and
    /// never contain the caller's reminder text or an owner's arbitrary error.
    pub fn call(&self, name: &str, args: &Value) -> Value {
        self.call_with(name, args, None)
    }

    /// [`Self::call`] for a voice line: only `caller`'s reminders are
    /// listed, cancelled or snoozed, and one it sets is kept as its setter's.
    pub fn call_for(&self, name: &str, args: &Value, caller: &Caller) -> Value {
        self.call_with(name, args, Some(caller))
    }

    /// Every reminder and timer `person` (a memory person id) set,
    /// cancelled: their "forget everything about me", or the app removing
    /// them entirely. `{"ok":true,"result":{"forgotten":n}}`, or a fixed
    /// failure, as [`Self::call`] gives one.
    pub fn forget_person(&self, person: &str) -> Value {
        let forgot = (|| {
            if !pai_msgs::known::is_person_id(person) {
                return Err(Failure::BadArguments);
            }
            let before = self.ask(&Request::Status {})?;
            let (store_id, revision) = identity(&before)?;
            let request = Request::Forget {
                guard: guard(store_id, revision, None)?,
                person: person.to_owned(),
            };
            let reply = self.ask(&request)?;
            let (store, after) = identity(&reply).map_err(|_| Failure::Uncertain)?;
            let forgotten = reply["forgotten"].as_u64();
            match (request.guard(), forgotten) {
                (Some(guard), Some(forgotten))
                    if store == guard.store_id && guard.revision.checked_add(1) == Some(after) =>
                {
                    Ok(json!({"forgotten":forgotten}))
                }
                _ => Err(Failure::Uncertain),
            }
        })();
        match forgot {
            Ok(result) => json!({"ok":true,"result":result}),
            Err(why) => failure(why),
        }
    }

    fn call_with(&self, name: &str, args: &Value, caller: Option<&Caller>) -> Value {
        match parse(name, args).and_then(|call| self.perform(call, caller)) {
            Ok(result) if result.to_string().len() <= MAX_RESULT_BYTES => {
                json!({"ok":true,"result":result})
            }
            Ok(_) => failure(Failure::Uncertain),
            Err(why) => failure(why),
        }
    }

    fn ask(&self, request: &Request) -> Result<Value, Failure> {
        let mutation = request.guard().is_some();
        self.ask_raw(request)?
            .map_err(|refusal| refused(&refusal, mutation))
    }

    /// [`Self::ask`] with a refusal given back as it came.
    fn ask_raw(&self, request: &Request) -> Result<Result<Value, Value>, Failure> {
        let mutation = request.guard().is_some();
        let reply = (self.ask)(request);
        match reply["ok"].as_bool() {
            Some(true) => {
                identity(&reply).map_err(|_| invalid_reply(mutation))?;
                Ok(Ok(reply))
            }
            Some(false) => Ok(Err(reply)),
            None => Err(invalid_reply(mutation)),
        }
    }

    fn perform(&self, call: Call, caller: Option<&Caller>) -> Result<Value, Failure> {
        // With `everyone` the line sees every item; what it sets is still its setter's.
        let asker = (caller.filter(|caller| !caller.everyone)).map(|caller| caller.asker.clone());
        if let Call::List {
            after_id,
            pending_only,
        } = call
        {
            let reply = self.ask(&Request::ListSet {
                after_id,
                limit: 8,
                pending_only,
                asker: asker.clone(),
            })?;
            // How many the room's line left out as someone's own.
            let hidden = reply["hidden"].as_u64().filter(|_| asker.is_some());
            let mut listed = page(
                &reply,
                after_id,
                pending_only,
                hidden.is_some(),
                self.work,
                caller.and_then(|c| c.asker.person.as_deref()),
            )?;
            if let Some(hidden) = hidden.filter(|hidden| *hidden > 0) {
                listed["hidden"] = json!(hidden);
                listed["hidden_note"] = json!(HIDDEN);
            }
            // A line's own count of what is set and not yet due, from the
            // same reply, never the whole store's (#4527's P2).
            // A list of everyone's has none: that one is counted from `Status`.
            let own_waiting = reply["not_yet_due"].as_u64().filter(|_| asker.is_some());
            if let Some(waiting) = own_waiting {
                if pending_only && waiting > 0 {
                    listed["not_yet_due"] = json!(waiting);
                    listed["next"] = json!(NOT_YET_DUE);
                }
            } else if pending_only && asker.is_none() {
                // #1595: a list of what is due leaves out what is set and not
                // yet due, and "nothing due" read as "nothing set" let a timer
                // the person asked to cancel ring. Said as a count, best
                // effort: the list itself stands if the count can't be read.
                if let Some(waiting) = self
                    .ask(&Request::Status {})
                    .ok()
                    .and_then(|status| {
                        Some(
                            status["items"]
                                .as_u64()?
                                .saturating_sub(status["pending"].as_u64()?),
                        )
                    })
                    .filter(|waiting| *waiting > 0)
                {
                    listed["not_yet_due"] = json!(waiting);
                    listed["next"] = json!(NOT_YET_DUE);
                }
            }
            return Ok(listed);
        }
        // By text: the asker's own list, read as list_reminders reads it,
        // then the one match cancelled by id, as any cancel is.
        let call = match call {
            Call::Move { by, time, day } => {
                return self.move_one(by, time, day, caller);
            }
            Call::ChangeTimer { id, left } => return self.change_timer(id, &left, caller),
            Call::CancelText { text } => {
                let matches = self.matching(|item| by_text(item, &text), true, caller)?;
                match matches.as_slice() {
                    [one] => Call::Cancel {
                        id: one["id"].as_u64().ok_or(Failure::Unavailable)?,
                    },
                    _ => {
                        let found: Vec<Value> = matches
                            .iter()
                            .map(|item| json!({"id":item["id"],"kind":item["kind"],"text":item["text"],"repeat":item["repeat"]}))
                            .collect();
                        let next = if found.is_empty() {
                            "Nothing they set matches those words: say so in a few words, and cancel nothing."
                        } else {
                            "More than one matches: ask which, naming each in a few words, and cancel by its id once they say."
                        };
                        return Ok(json!({"cancelled": false, "matches": found, "next": next}));
                    }
                }
            }
            call => call,
        };
        if let Call::Cancel { id } | Call::Snooze { id, .. } = &call {
            self.its_own(*id, caller)?;
        }
        // Snooze obtains guard and delivery from the SAME Get reply. A
        // line's set reads its own first page, which says what it has set
        // already with the same words (29e7, 2 Nov: a second water timer set
        // beside the first). Other mutations use Status. No conflict or
        // uncertain mutation is retried.
        let before = match (&call, &asker) {
            (Call::Snooze { id, .. }, _) => {
                match self.ask_raw(&Request::Get { id: *id })? {
                    Ok(reply) => reply,
                    // Gone from the set list: one just said, from the said
                    // record, may still be snoozed (C68).
                    Err(refusal) if refusal["error"] == "not_found" => {
                        self.said_again(*id, asker.as_ref())?
                    }
                    Err(refusal) => return Err(refused(&refusal, false)),
                }
            }
            // The same read supplies the revision and the original setter.
            // The selected item can be well beyond the first page.
            (
                Call::Set {
                    replaces: Some(id), ..
                },
                _,
            ) => self.ask(&Request::ListSet {
                after_id: id.checked_sub(1).ok_or(Failure::NotFound)?,
                limit: 1,
                pending_only: false,
                asker: asker.clone(),
            })?,
            (Call::Set { .. }, _) if caller.is_some() => match self.ask_raw(&Request::ListSet {
                after_id: 0,
                limit: 8,
                pending_only: false,
                asker: asker.clone(),
            })? {
                Ok(reply) => reply,
                Err(_) => self.ask(&Request::Status {})?,
            },
            _ => self.ask(&Request::Status {})?,
        };
        let (store_id, revision) = identity(&before)?;
        let mut guard = guard(store_id, revision, self.work)?;
        if let (
            Call::Set {
                text,
                when,
                wake,
                replaces: None,
            },
            Some(line),
            Some(caller),
            None,
        ) = (&call, self.line, caller, self.work)
        {
            // Keep a stable id for this line's particular timer or reminder.
            // An agent's own work keeps its existing ownership prefix.
            guard.request_id = set_request(store_id, line, caller, text, when, *wake);
            if let Some(mut set) = self.set_already(&before, &guard.request_id, asker.as_ref())? {
                match when {
                    When::After { seconds } => set["runs_for"] = json!(runs_for(*seconds)),
                    _ if set["clock"].is_string() => set["say"] = json!(SAY_CLOCK),
                    _ => {}
                }
                return Ok(set);
            }
        }
        let new_text = match &call {
            Call::Set { text, .. } => Some(text.clone()),
            _ => None,
        };
        let same = match &call {
            Call::Set {
                text,
                replaces: None,
                ..
            } => {
                let line = self.line.map(|line| of_line(store_id, line));
                same_words_set(&before, text, line.as_deref())
            }
            _ => Vec::new(),
        };
        let request = match call {
            Call::Set {
                text,
                when,
                wake,
                replaces,
            } => Request::Set {
                wake,
                guard,
                text,
                when,
                person: match replaces {
                    None => caller.and_then(|caller| caller.setter.clone()),
                    Some(id) => original_setter(&before, id)?,
                },
            },
            Call::Skip(skip) => {
                let id = match skip.id {
                    Some(id) => id,
                    None => {
                        let text = skip.text.as_deref().ok_or(Failure::BadArguments)?;
                        let matches = self.matching(|item| by_text(item, text), false, caller)?;
                        match matches.as_slice() {
                            [one] => one["id"].as_u64().ok_or(Failure::Unavailable)?,
                            [] => return Err(Failure::NotFound),
                            _ => {
                                return Ok(
                                    json!({"skipped":false, "next":"More than one matches. Ask which reminder to skip. Nothing changed."}),
                                );
                            }
                        }
                    }
                };
                self.its_own(id, caller)?;
                Request::Skip {
                    guard,
                    id,
                    restore: skip.restore,
                    day: skip.day,
                    through: skip.through,
                    time: skip.time,
                    asker,
                }
            }
            Call::Cancel { id } => Request::Cancel { guard, id, asker },
            Call::Snooze { id, seconds } => {
                let delivery = match before["said_delivery"].as_u64() {
                    Some(delivery) => delivery,
                    None => {
                        let item = item(&before["item"]).map_err(|_| Failure::Unavailable)?;
                        if item.id != id {
                            return Err(Failure::Unavailable);
                        }
                        // For a line, Schedule says first whether it is
                        // theirs at all: someone else's is not found, never
                        // "not due".
                        if item.state != "pending" && asker.is_none() {
                            return Err(Failure::NotPending);
                        }
                        item.delivery
                    }
                };
                Request::Snooze {
                    guard,
                    id,
                    delivery,
                    seconds,
                    asker,
                }
            }
            Call::List { .. }
            | Call::CancelText { .. }
            | Call::Move { .. }
            | Call::ChangeTimer { .. } => {
                unreachable!(
                    "list, a cancel by text, a move and a changed timer resolved before mutation"
                )
            }
        };
        let response = match (self.ask(&request), &request) {
            // Said longer ago than its window: told so, never only "no
            // longer active" (C68).
            (
                Err(Failure::NotFound),
                Request::Cancel { id, asker, .. } | Request::Snooze { id, asker, .. },
            ) => {
                return Err(match self.said_again(*id, asker.as_ref()) {
                    Err(Failure::SaidTooLongAgo) => Failure::SaidTooLongAgo,
                    _ => Failure::NotFound,
                });
            }
            (response, _) => response?,
        };
        let mut done = committed(&request, &response)?;
        if before["wall_trusted"] == false && done["clock"].is_string() {
            for guess in ["due_unix_ms", "local", "clock", "say"] {
                done[guess].take();
            }
            done[TELL_THEM] = json!(NO_CLOCK);
        }
        let new = done["id"].as_u64();
        let same: Vec<_> = same
            .into_iter()
            .filter(|one| one["id"].as_u64() != new)
            .collect();
        if done["status"] == "committed" && !same.is_empty() {
            let text = new_text.as_deref().unwrap_or_default();
            let told = same_words_run(text, &same, done["runs_for"].is_string());
            done[STILL_RUNNING] = json!(same);
            done["message"].take();
            done[TELL_THEM] = match done[TELL_THEM].as_str() {
                Some(too) => json!(format!("{too} {told}")),
                None => json!(told),
            };
        }
        Ok(done)
    }
}

impl Tools<'_> {
    /// Whether the work that asks set `id` itself: an agent changes nothing else, not even what the
    /// person it works for set. Everyone else's ask passes.
    fn its_own(&self, id: u64, caller: Option<&Caller>) -> Result<(), Failure> {
        if self.work.is_none() {
            return Ok(());
        }
        match (self.matching(|item| item["id"] == id, true, caller)?).as_slice() {
            [] => Err(Failure::NotFound),
            [one, ..] if one["yours"] == true => Ok(()),
            _ => Err(Failure::NotYours),
        }
    }

    /// The asker's own items, read as list_reminders reads them, that `wanted`
    /// takes; with `said`, a one just said too, which may still be cancelled
    /// (C68).
    fn matching(
        &self,
        wanted: impl Fn(&Value) -> bool,
        said: bool,
        caller: Option<&Caller>,
    ) -> Result<Vec<Value>, Failure> {
        let mut matches = Vec::new();
        let mut after_id = 0;
        for _ in 0..MOST_TEXT_PAGES {
            let listed = self.perform(
                Call::List {
                    after_id,
                    pending_only: false,
                },
                caller,
            )?;
            let items = listed["items"].as_array().cloned().unwrap_or_default();
            matches.extend(items.iter().filter(|item| wanted(item)).cloned());
            if said {
                let said = listed["said_recently"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                matches.extend(
                    said.iter()
                        .filter(|one| one["id"].is_u64() && wanted(one))
                        .cloned(),
                );
            }
            match (
                listed["complete"].as_bool(),
                listed["next_after_id"].as_u64(),
            ) {
                (Some(false), Some(next)) if next > after_id => after_id = next,
                _ => break,
            }
        }
        Ok(matches)
    }

    /// `move_reminder` (#8840): the one reminder `by` names, set again at
    /// `time` with its words, its repeat, its zone and (for a one-time one
    /// moved with no `day`) its date, as its setter's, then the old one
    /// cancelled. Never neither: a failed set changes nothing. If the cancel
    /// fails, both stay and the person is told (`old_kept`). Several or none
    /// matching, a timer, or an interval series: told, and nothing changes.
    fn move_one(
        &self,
        by: By,
        time: String,
        day: Option<String>,
        caller: Option<&Caller>,
    ) -> Result<Value, Failure> {
        let matches = match &by {
            By::Id(id) => self.matching(|item| item["id"] == *id, false, caller)?,
            By::Text(text) => self.matching(|item| by_text(item, text), false, caller)?,
        };
        let one = match matches.as_slice() {
            [one] => one.clone(),
            _ => {
                let found: Vec<Value> = matches
                    .iter()
                    .map(|item| json!({"id":item["id"],"kind":item["kind"],"text":item["text"],"repeat":item["repeat"],"clock":item["clock"]}))
                    .collect();
                let next = match (&by, found.is_empty()) {
                    (By::Id(_), true) => {
                        "No reminder they set has that id: list them again, and move nothing."
                    }
                    (By::Text(_), true) => {
                        "Nothing they set matches those words: say so in a few words, and move nothing."
                    }
                    _ => {
                        "More than one matches: ask which, naming each in a few words, and move it by its id once they say."
                    }
                };
                return Ok(json!({"moved": false, "matches": found, "next": next}));
            }
        };
        if self.work.is_some() && one["yours"] != true {
            return Err(Failure::NotYours);
        }
        // A move replaces the item. Never discard exceptions by replacing a series.
        if one.get("skipped").is_some() {
            return Ok(
                json!({"moved":false, "id":one["id"], "next":"This reminder has dates set aside. Its time stays the same until those dates pass."}),
            );
        }
        let not_by_clock = || {
            Ok(
                json!({"moved": false, "id": one["id"], "text": one["text"], "next": "This is a timer, or a reminder every so many minutes or hours: it is not moved by clock. For a timer, change_timer gives it another end; else say so in a few words, and offer a new one in its place: set that first, and cancel this one once it is set."}),
            )
        };
        if one["you_do_it"] == true {
            // Set again here it would only be said: whoever sets it for the talk is the talk.
            return Ok(
                json!({"moved": false, "id": one["id"], "text": one["text"], "next": "This is something you do yourself then. Set it anew for the new time, with yours, and cancel this one."}),
            );
        }
        if one["kind"] != "reminder" {
            return not_by_clock();
        }
        // A one-time item's zone and date are in its `local`,
        // `YYYY-MM-DDTHH:MM:SS+HH:MM[Zone]`: moved with no `day`, it stays on
        // its own date (the Reviewer-lead's P2 on #8945: "move it to 10"
        // for tomorrow's must not become today's).
        let local = one["local"].as_str().unwrap_or_default();
        let local_zone = local
            .rsplit_once('[')
            .and_then(|(_, zone)| zone.strip_suffix(']'))
            .map(str::to_owned);
        let local_day = local.get(..10).filter(|d| self::day(d)).map(str::to_owned);
        let zone = one["repeat"]["zone"].as_str().map(str::to_owned);
        let (when, repeat) = match one["repeat"]["kind"].as_str() {
            None if one["repeat"].is_null() => (
                When::At {
                    time: time.clone(),
                    day: day.or(local_day),
                    zone: local_zone,
                    fold: None,
                },
                "once",
            ),
            Some("daily") => (
                When::Daily {
                    time: time.clone(),
                    zone,
                },
                "daily",
            ),
            Some("weekly") => {
                let weekday: Weekday = serde_json::from_value(one["repeat"]["weekday"].clone())
                    .map_err(|_| Failure::Unavailable)?;
                (
                    When::Weekly {
                        weekday,
                        time: time.clone(),
                        zone,
                    },
                    "weekly",
                )
            }
            Some("every") => return not_by_clock(),
            _ => return Err(Failure::Unavailable),
        };
        let mut moved = self.in_its_place(&one, when, "moved", caller)?;
        moved["repeat"] = json!(repeat);
        moved["weekday"] = one["repeat"]["weekday"].clone();
        if moved["moved"] == true {
            moved["message"] =
                json!("Moved. Say it once: its words, the new time, and how it repeats.");
        }
        Ok(moved)
    }

    /// `change_timer`: the timer `id` rings so much later or sooner, or so long from now, set again with its words as its
    /// setter's, and the old one cancelled.
    fn change_timer(
        &self,
        id: u64,
        left: &Left,
        caller: Option<&Caller>,
    ) -> Result<Value, Failure> {
        let not = |next: &str| Ok(json!({"changed": false, "id": id, "next": next}));
        let found = self.matching(|item| item["id"] == id, false, caller)?;
        let Some(one) = found.first() else {
            return not("No timer they set has that id: list them again, and change nothing.");
        };
        if self.work.is_some() && one["yours"] != true {
            return Err(Failure::NotYours);
        }
        if one["kind"] != "timer" {
            return not("That is a reminder, not a timer: move_reminder gives it another time.");
        }
        let seconds = match left {
            Left::Now(seconds) => *seconds,
            Left::More(more) => {
                let reply = self.ask(&Request::Get { id })?;
                let left_ms = reply["item"]["remaining_ms"]
                    .as_i64()
                    .ok_or(Failure::Unavailable)?;
                let after_ms = more
                    .checked_mul(1_000)
                    .and_then(|more_ms| more_ms.checked_add(left_ms));
                // To the nearest second, as it was set.
                let after_s = after_ms
                    .and_then(|ms| ms.checked_add(500))
                    .map(|ms| ms / 1_000);
                match after_s.and_then(|s| u64::try_from(s).ok()) {
                    None | Some(0) => {
                        return not(
                            "There is less than that left on it, so nothing changed: say so, and ask whether it is over.",
                        );
                    }
                    Some(seconds) => seconds,
                }
            }
        };
        self::seconds(seconds)?;
        let when = When::After { seconds };
        let mut changed = self.in_its_place(one, when, "changed", caller)?;
        if changed["changed"] == true {
            // In the terms they asked in: "five more minutes" was told as "6 minutes 43 seconds".
            changed["message"] = json!(match left {
                Left::Now(_) => "Changed. Say once how long it runs now.".to_owned(),
                Left::More(more) => format!(
                    "Changed: {} {} than it was. Say that.",
                    runs_for(more.unsigned_abs()),
                    if *more < 0 { "shorter" } else { "longer" }
                ),
            });
        }
        Ok(changed)
    }

    /// `one` set again at `when`, with its words and as its setter's, and then the old one cancelled. Never neither: a failed
    /// set changes nothing. If the cancel fails, both stay, and the person is told (`old_kept`). `done` is what says that it
    /// was done.
    fn in_its_place(
        &self,
        one: &Value,
        when: When,
        done: &str,
        caller: Option<&Caller>,
    ) -> Result<Value, Failure> {
        let old = one["id"].as_u64().ok_or(Failure::Unavailable)?;
        let text = one["text"].as_str().ok_or(Failure::Unavailable)?.to_owned();
        let set = self.perform(
            Call::Set {
                text: text.clone(),
                when,
                wake: one["wake"] == true,
                replaces: Some(old),
            },
            caller,
        )?;
        let new = set["id"].as_u64().ok_or(Failure::Uncertain)?;
        let mut told = json!({"status": "committed", "id": new, "old_id": old, "text": text, "due_unix_ms": set["due_unix_ms"], "local": set["local"], "clock": set["clock"]});
        for how in ["say", "runs_for"] {
            if set[how].is_string() {
                told[how] = set[how].clone();
            }
        }
        told[done] = json!(true);
        // Set while the time of day isn't known: how to say that.
        if set["clock"].is_null() {
            told[TELL_THEM] = json!(NO_CLOCK);
        }
        if let Err(why) = self.perform(Call::Cancel { id: old }, caller) {
            // The new one is set and the old one may still be: never told
            // as done.
            told[done] = json!(false);
            told["old_kept"] = json!(true);
            told["message"] = json!(failure(why)["error"]);
            told["next"] = json!(
                "The new time is set, but the old one may still be set too: say so plainly, and offer to cancel the old one by old_id."
            );
        }
        Ok(told)
    }

    /// The one-time item `id` just said, from the said record as `asker`'s
    /// line hears it, to snooze (C68): that page, its store and revision,
    /// with `said_delivery`, the delivery said. One said longer ago than
    /// `crate::engine::SAID_SNOOZABLE_MS` is
    /// [`Failure::SaidTooLongAgo`]; none of that id, [`Failure::NotFound`].
    fn said_again(&self, id: u64, asker: Option<&Asker>) -> Result<Value, Failure> {
        let request = Request::ListSet {
            after_id: 0,
            limit: 8,
            pending_only: false,
            asker: asker.cloned(),
        };
        let Ok(mut page) = self.ask_raw(&request)? else {
            return Err(Failure::NotFound);
        };
        let said = page["said"].as_array().cloned().unwrap_or_default();
        let mut found = false;
        for one in said.iter().filter(|one| one["id"].as_u64() == Some(id)) {
            found = true;
            if one["can_snooze_or_cancel"] == true
                && let Some(delivery) = one["delivery"].as_u64().filter(|d| *d > 0)
            {
                page["said_delivery"] = json!(delivery);
                return Ok(page);
            }
        }
        Err(if found {
            Failure::SaidTooLongAgo
        } else {
            Failure::NotFound
        })
    }
}

/// A person's whole "forget everything about me": `{"op":"schedule_forget","person":"p-…"}`,
/// exactly. Every reminder they set goes. Never a model's call: an op of its own.
pub const FORGET_OP: &str = "schedule_forget";

/// A developer's program's line of `schedule/call`, whole in the call's `args`: any but a read, and
/// never a model's call. Its `result` is the line's own reply, whole.
pub const CHANGE: &str = pai_msgs::Actor::SCHEDULE_CHANGE;

/// A line's own reply, as the answer to the act that carried it.
fn own(reply: &Value) -> Value {
    let code = reply.get("code").or_else(|| reply.get("error"));
    json!({"ok": reply["ok"] == true, "code": code, "result": reply})
}

/// What a [`CHANGE`] carries.
#[derive(Clone, Debug)]
enum Carried {
    Store(Request),
    Ask(Ask),
}

impl Carried {
    /// The line in `args`; none for a read, for another [`CHANGE`] and for what no line is.
    fn of(args: &Value) -> Option<Self> {
        match Ask::of(args) {
            Some(ask) => match (&ask.what, ask.act()) {
                (What::Own(_), _) | (_, None | Some(CHANGE)) => None,
                _ => Some(Self::Ask(ask)),
            },
            None => serde_json::from_value::<Request>(args.clone())
                .ok()
                .filter(|request| !request.reads())
                .map(Self::Store),
        }
    }
}

/// One line of `schedule/call` asked in a person's terms: a tool by its name (`op` `call`), or
/// [`FORGET_OP`]. Every other line is the store's own ([`Request`]).
#[derive(Clone, Debug)]
pub struct Ask {
    what: What,
    /// The act's id and its cause, as the contract has them: what its end on `act/progress` names.
    pub id: Option<String>,
    pub cause: Option<String>,
    /// The agent's work it is for, as its claim names it ([`pai_msgs::ActRequest::agents`]).
    work: Option<String>,
}

#[derive(Clone, Debug)]
enum What {
    Tool {
        name: &'static str,
        args: Value,
        caller: Caller,
    },
    Forget(String),
    /// A program's own line, sent as an act ([`CHANGE`]).
    Own(Box<Carried>),
    /// Not a tool's name, or fields no ask has: refused, and nothing is read or changed.
    Malformed(&'static str),
}

impl Ask {
    /// The ask in `line`, or none for the store's own request.
    pub fn of(line: &Value) -> Option<Self> {
        let op = line.get("op")?.as_str()?;
        let fields = line.as_object()?;
        let id = |key: &str| {
            line.get(key)
                .and_then(Value::as_str)
                .filter(|id| pai_msgs::is_id(id))
                .map(str::to_owned)
        };
        let what = match op {
            FORGET_OP => match line["person"].as_str() {
                Some(person) if fields.len() == 2 => What::Forget(person.to_owned()),
                _ => What::Malformed(FORGET_OP),
            },
            "call" => {
                let name = line["name"].as_str().and_then(|name| {
                    NAMES
                        .into_iter()
                        .chain(ADDED)
                        .chain([CHANGE])
                        .find(|known| *known == name)
                });
                let exact = fields.keys().all(|key| {
                    matches!(
                        key.as_str(),
                        "op" | "name" | "args" | "caller" | "id" | "cause" | "claim"
                    )
                });
                let caller = line.get("caller").map_or_else(
                    || Ok(Caller::default()),
                    |caller| serde_json::from_value(caller.clone()),
                );
                match (name, line.get("args"), caller) {
                    (Some(CHANGE), Some(args), _) if exact && line.get("caller").is_none() => {
                        Carried::of(args)
                            .map_or(What::Malformed(CHANGE), |line| What::Own(Box::new(line)))
                    }
                    (Some(CHANGE), ..) => What::Malformed(CHANGE),
                    (Some(name), Some(args), Ok(caller)) if exact => What::Tool {
                        name,
                        args: args.clone(),
                        caller,
                    },
                    (name, ..) => What::Malformed(name.unwrap_or("unknown")),
                }
            }
            _ => return None,
        };
        Some(Self {
            what,
            id: id("id"),
            cause: id("cause"),
            work: line["claim"]["source"]
                .as_str()
                .filter(|source| source.starts_with(pai_msgs::ActRequest::AGENTS))
                .map(str::to_owned),
        })
    }

    /// The act's name for its end on `act/progress`; none for a read, which is no act.
    pub fn act(&self) -> Option<&'static str> {
        match &self.what {
            What::Tool { name, .. } | What::Malformed(name) => changes(name).then_some(*name),
            What::Forget(_) => Some(FORGET_OP),
            What::Own(_) => Some(CHANGE),
        }
    }

    /// Only a change of timer length makes a replacement timer. The
    /// tool authorizes the selected timer before asking for a new one.
    pub(crate) fn replaced_timer(&self) -> Option<u64> {
        match &self.what {
            What::Tool {
                name: CHANGE_TIMER,
                args,
                ..
            } => args["id"].as_u64(),
            _ => None,
        }
    }

    /// Only a person's named change gets private before and after details.
    pub(crate) fn changing_for(&self) -> Option<&Caller> {
        match &self.what {
            What::Tool { name, caller, .. } if changes(name) => Some(caller),
            _ => None,
        }
    }

    /// Done on the store `ask` reaches.
    pub fn answer(&self, ask: &dyn Fn(&Request) -> Value) -> Value {
        let tools = Tools {
            ask,
            line: self.cause.as_deref(),
            work: self.work.as_deref(),
        };
        match &self.what {
            What::Tool { name, args, caller } => tools.call_for(name, args, caller),
            What::Forget(person) => tools.forget_person(person),
            What::Own(line) => own(&match &**line {
                Carried::Store(request) => ask(request),
                Carried::Ask(line) => line.answer(ask),
            }),
            What::Malformed(CHANGE) => own(&refusal(
                "bad_request",
                "Send one bounded JSON object with a recognized operation and fields. A read is asked of schedule/call itself.",
            )),
            What::Malformed(_) => failure(Failure::BadArguments),
        }
    }

    /// The answer when none came from the store: `started`, it may have been done all the same.
    pub fn unanswered(&self, started: bool) -> Value {
        match &self.what {
            What::Own(line) if matches!(**line, Carried::Ask(_)) => own(&unanswered(started)),
            What::Own(_) if started => own(&refusal(
                "uncertain",
                "No receipt arrived. Read status and retry only the exact guarded request; it may have committed.",
            )),
            What::Own(_) => own(&refusal(
                "unavailable",
                "Schedule did not start this request; nothing changed.",
            )),
            _ => unanswered(started && self.act().is_some()),
        }
    }
}

/// The answer when none came from the store: `may_have`, the change may have been made all the same.
pub(crate) fn unanswered(may_have: bool) -> Value {
    failure(if may_have {
        Failure::Uncertain
    } else {
        Failure::Unavailable
    })
}

/// The answer to arguments no tool takes.
pub(crate) fn bad_arguments() -> Value {
    failure(Failure::BadArguments)
}

/// A confirmed result, whether returned to a person or carried for a program.
pub(crate) fn effect(result: &Value) -> Option<pai_msgs::Effect> {
    use pai_msgs::Effect;
    match result["status"].as_str() {
        Some("committed") if result["old_kept"] == true => Some(Effect::Partly),
        Some("committed") => Some(Effect::Changed),
        Some("already_set") => Some(Effect::Already),
        _ if ["cancelled", "changed", "moved", "skipped"]
            .iter()
            .any(|key| result[*key] == false) =>
        {
            Some(Effect::Nothing)
        }
        _ => None,
    }
}

/// Whether the tool `name` changes what is set, so that it ends with an `act/progress`: every one
/// but the list.
pub fn changes(name: &str) -> bool {
    name != LIST
}

/// The store already keeps the setting request id with the item. Fit even
/// a full-length line id there, without copying private words or person ids
/// into the public view. Separate two timers asked for in the same breath.
fn set_request(
    store: &str,
    line: &str,
    caller: &Caller,
    text: &str,
    when: &When,
    wake: bool,
) -> String {
    use sha2::{Digest, Sha256};
    let (kind, when) = match when {
        When::After { seconds } => ("timer", json!(seconds)),
        when => ("reminder", json!(when)),
    };
    let key = json!([kind, store, line, caller.setter, words(text), when, wake]);
    let this = format!("{:x}", Sha256::digest(key.to_string()));
    format!("{}{}", of_line(store, line), &this[..48])
}

/// How the ids of all that one line sets begin.
fn of_line(store: &str, line: &str) -> String {
    use sha2::{Digest, Sha256};
    let line = format!("{:x}", Sha256::digest(json!([store, line]).to_string()));
    format!("{}-", &line[..12])
}

impl Tools<'_> {
    /// Look through every visible page. A timer or reminder on a later page is
    /// still the same after another request has been committed or the store reopened.
    fn set_already(
        &self,
        first: &Value,
        request: &str,
        asker: Option<&Asker>,
    ) -> Result<Option<Value>, Failure> {
        let mut page = first;
        let mut following;
        let mut after = 0;
        loop {
            if let Some(item) = page["items"]
                .as_array()
                .and_then(|items| items.iter().find(|item| item["request_id"] == request))
            {
                let id = item["id"].as_u64().ok_or(Failure::Uncertain)?;
                let delivery = item["delivery"].as_u64().ok_or(Failure::Uncertain)?;
                let mut result = json!({"status":"already_set","id":id,"delivery":delivery,
                    "message":"This request already set that one. Nothing new was added."});
                if page["wall_trusted"] != false {
                    let (due, local) = resolved(item)?;
                    result["due_unix_ms"] = json!(due);
                    result["local"] = json!(local);
                    result["clock"] = json!(clock_of(local));
                }
                return Ok(Some(result));
            }
            let Some(next) = page["next_after_id"].as_u64() else {
                return Ok(None);
            };
            if next <= after {
                return Err(Failure::Unavailable);
            }
            after = next;
            following = self.ask(&Request::ListSet {
                after_id: after,
                limit: 8,
                pending_only: false,
                asker: asker.cloned(),
            })?;
            if identity(&following)? != identity(first)? {
                return Err(Failure::Conflict);
            }
            page = &following;
        }
    }
}

/// Read the setter from the selected item on the store's private page.
/// A missing item or a missing person on a personal item cannot grant the
/// whole room access. The id stays inside the store.
fn original_setter(page: &Value, id: u64) -> Result<Option<String>, Failure> {
    let item = &page["items"][0];
    if item["id"] != id {
        return Err(Failure::NotFound);
    }
    if item["set_by_room"] == true {
        return Ok(None);
    }
    let person = item["person"].as_str().ok_or(Failure::Unavailable)?;
    Ok(Some(person.to_owned()))
}

/// The same words, as a person hears them: case and spacing aside.
fn same_words(a: &str, b: &str) -> bool {
    words(a) == words(b)
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// Told where another with the same words, `text`, runs still (29e7, 2 Nov: a five-minute and a two-minute water timer,
/// both left set). It says what is so. With what to do *if* the new one replaces it and *if* both are wanted, beside "saved",
/// it was taken for saved: told aloud in 2 of 20, and in 18 of 20 as it stands here (our Qwen, 28 Dec, #13038).
pub fn same_words_run(text: &str, before: &[Value], timer: bool) -> String {
    let timers = timer && before.iter().all(|one| one["kind"] == "timer");
    let what = if timers {
        "timers"
    } else {
        "timers or reminders"
    };
    let (many, still, which) = match before.len() {
        1 => (
            "two".to_owned(),
            "the one from before still runs",
            "the one from before",
        ),
        more => (
            (more + 1).to_string(),
            "those from before still run",
            "those from before",
        ),
    };
    format!(
        "They have {many} {what} \"{text}\" now: this one, and {still}. Tell them that, and ask whether {which} should go."
    )
}

/// The items in a `list_set` page with the same words as `text`, set and
/// not yet due, as `{id, kind, text, rings_at}`; none from a reply without items. Not what the same `line` set: whoever
/// says "ten minutes, and one for twenty" wants both. When one rings isn't told while the time of day isn't known.
fn same_words_set(page: &Value, text: &str, line: Option<&str>) -> Vec<Value> {
    let its = |item: &Value| {
        let id = item["request_id"].as_str();
        line.zip(id).is_some_and(|(line, id)| id.starts_with(line))
    };
    let clock = page["wall_trusted"] != false;
    page["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|item| {
            item["state"] != "pending"
                && item["text"].as_str().is_some_and(|t| same_words(t, text))
                && !its(item)
        })
        .filter_map(|item| {
            Some(
                json!({"id":item["id"].as_u64()?,"kind":item["kind"].as_str()?,"text":item["text"].as_str()?,
                "rings_at":item["local"].as_str().filter(|_| clock).and_then(clock_of)}),
            )
        })
        .collect()
}

/// A fresh compare-and-set guard on the store's identity and revision.
fn guard(store_id: &str, revision: u64, work: Option<&str>) -> Result<Guard, Failure> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| Failure::Unavailable)?;
    let random: String = random.iter().map(|b| format!("{b:02x}")).collect();
    Ok(Guard {
        store_id: store_id.into(),
        revision,
        request_id: work.map_or_else(|| random.clone(), |work| format!("{work}.{random}")),
    })
}

/// Whether `work` set the item whose ask was `request_id` ([`guard`]).
fn set_in(work: &str, request_id: Option<&str>) -> bool {
    request_id
        .and_then(|id| id.strip_prefix(work))
        .is_some_and(|rest| rest.starts_with('.'))
}

#[derive(Clone, Copy, Debug)]
enum Failure {
    BadArguments,
    BadText(&'static str),
    /// A timer whose asker gave no length.
    NoLength,
    /// A reminder whose asker gave no time.
    NoTime,
    Unavailable,
    Uncertain,
    Conflict,
    NotFound,
    /// An agent's work asked for one it did not set itself.
    NotYours,
    SkipsFull,
    NotSeries,
    NotPending,
    /// A one-time reminder said longer ago than it may be snoozed or
    /// cancelled ([`SAID_TOO_LONG_AGO`]).
    SaidTooLongAgo,
    BadTime,
    Full,
}

fn failure(why: Failure) -> Value {
    let (code, text) = match why {
        Failure::BadText(reason) => ("bad_text", reason),
        Failure::BadArguments => (
            "bad_arguments",
            "I need a valid reminder label, time and exact arguments before I can do that.",
        ),
        Failure::NoLength => (
            "no_length",
            "They gave no length, so no timer is set. Ask them for how long, in a few words.",
        ),
        Failure::NoTime => (
            "no_time",
            "They gave no time, so no reminder is set. Ask them what time, in a few words.",
        ),
        Failure::Unavailable => (
            "unavailable",
            "I cannot use my reminder store just now. Please try reading the current reminders later.",
        ),
        Failure::Uncertain => (
            "uncertain",
            "I could not confirm that change. It may have happened. Please list the current reminders before asking me to make the change again.",
        ),
        Failure::Conflict => (
            "conflict",
            "The reminders changed while I was checking. Please list the current reminders before choosing that change again.",
        ),
        Failure::NotFound => ("not_found", "That reminder or timer is no longer active."),
        Failure::NotYours => (
            "not_yours",
            "This work did not set that one. It changes only what it set itself, marked yours in the list; the person can change any of theirs by asking the robot.",
        ),
        Failure::SkipsFull => (
            "skips_full",
            "No more dates fit beside this reminder. The series and all its skips are unchanged.",
        ),
        Failure::NotSeries => (
            "not_series",
            "Choose a repeating reminder. Nothing changed.",
        ),
        Failure::NotPending => (
            "not_pending",
            "That exact reminder is not currently due. Please list the current reminders before choosing one to snooze.",
        ),
        Failure::SaidTooLongAgo => ("said_too_long_ago", SAID_TOO_LONG_AGO),
        Failure::BadTime => (
            "bad_time",
            "I cannot set that time just now. Please clarify the date, time zone or repeated clock time, and check that my clock is ready.",
        ),
        Failure::Full => (
            "full",
            "My reminder store is full. Please list the current reminders and cancel one before adding another.",
        ),
    };
    json!({"ok":false,"error":text,"code":code})
}

fn invalid_reply(mutation: bool) -> Failure {
    if mutation {
        Failure::Uncertain
    } else {
        Failure::Unavailable
    }
}

fn refused(reply: &Value, mutation: bool) -> Failure {
    match reply["error"].as_str() {
        Some("conflict" | "bad_guard") => Failure::Conflict,
        Some("not_found") => Failure::NotFound,
        Some("skips_full") => Failure::SkipsFull,
        Some("not_series") => Failure::NotSeries,
        Some("stale_delivery") => Failure::NotPending,
        Some("bad_time") => Failure::BadTime,
        Some("full") => Failure::Full,
        Some("bad_text") => Failure::BadText(
            "Nothing was scheduled. Use nonblank text up to 300 UTF-8 bytes without control characters.",
        ),
        Some("bad_request" | "too_long" | "incomplete" | "busy" | "unavailable") => {
            Failure::Unavailable
        }
        // In particular storage errors can occur after commit; timeout or an
        // unrecognized error never proves a mutation did not take effect.
        _ => invalid_reply(mutation),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Skip {
    #[serde(default)]
    restore: bool,
    id: Option<u64>,
    text: Option<String>,
    day: String,
    through: Option<String>,
    time: Option<String>,
}

enum Call {
    Skip(Skip),
    Set {
        wake: bool,
        text: String,
        when: When,
        /// The item whose time changes. It keeps its setter and is a new
        /// request even when the words and length match the original.
        replaces: Option<u64>,
    },
    List {
        after_id: u64,
        pending_only: bool,
    },
    Cancel {
        id: u64,
    },
    /// Cancel the one item whose text holds these words ([`by_text`]).
    CancelText {
        text: String,
    },
    /// A reminder's time changed, its words and repeat kept (#8840).
    Move {
        by: By,
        time: String,
        day: Option<String>,
    },
    Snooze {
        id: u64,
        seconds: u64,
    },
    /// A timer still to come rings at another time, its words kept.
    ChangeTimer {
        id: u64,
        left: Left,
    },
}
/// How long a changed timer still runs.
enum Left {
    /// So much longer than now, or shorter.
    More(i64),
    /// So long from now, whatever was left.
    Now(u64),
}
/// Which item a move names: an id from the list, or words of its text.
enum By {
    Id(u64),
    Text(String),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    id: Option<u64>,
    text: Option<String>,
    time: String,
    day: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ChangedTimer {
    id: u64,
    more_seconds: Option<i64>,
    left_seconds: Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Timer {
    #[serde(default)]
    wake: bool,
    text: String,
    seconds: Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reminder {
    #[serde(default)]
    wake: bool,
    text: String,
    time: Option<String>,
    day: Option<String>,
    zone: Option<String>,
    fold: Option<Fold>,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Every {
    Daily,
    Weekly,
    /// Every so many minutes or hours (`interval`).
    Interval,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Repeating {
    #[serde(default)]
    wake: bool,
    text: String,
    #[serde(default)]
    time: Option<String>,
    every: Every,
    weekday: Option<Weekday>,
    zone: Option<String>,
    #[serde(default)]
    minutes: Option<u32>,
    #[serde(default)]
    hours: Option<u32>,
    #[serde(default)]
    from: Option<String>,
    #[serde(default)]
    to: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Listing {
    #[serde(default)]
    after_id: u64,
    #[serde(default)]
    pending_only: bool,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cancel {
    #[serde(default)]
    id: Option<u64>,
    #[serde(default)]
    text: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Snooze {
    id: u64,
    seconds: u64,
}

fn decode<T: serde::de::DeserializeOwned>(value: &Value) -> Result<T, Failure> {
    if value
        .as_object()
        .is_none_or(|fields| fields.values().any(Value::is_null))
    {
        return Err(Failure::BadArguments);
    }
    serde_json::from_value(value.clone()).map_err(|_| Failure::BadArguments)
}
/// At most this many list pages are read to find a cancel's text.
const MOST_TEXT_PAGES: usize = 8;

/// Whether a listed item's text holds `words`, case and edge spaces aside:
/// "stop reminding me to drink water" with `drink water` finds "Drink water".
fn by_text(item: &Value, words: &str) -> bool {
    let words = words.trim().to_lowercase();
    !words.is_empty()
        && item["text"]
            .as_str()
            .is_some_and(|text| text.to_lowercase().contains(&words))
}

fn seconds(value: u64) -> Result<(), Failure> {
    (1..=MAX_AFTER_SECONDS)
        .contains(&value)
        .then_some(())
        .ok_or(Failure::BadArguments)
}
fn time(value: &str) -> bool {
    let b = value.as_bytes();
    b.len() == 5
        && b[2] == b':'
        && [b[0], b[1], b[3], b[4]].iter().all(u8::is_ascii_digit)
        && &b[..2] <= b"23"
        && &b[3..] <= b"59"
}
fn day(value: &str) -> bool {
    if matches!(value, "today" | "tomorrow" | "next") {
        return true;
    }
    let b = value.as_bytes();
    if b.len() != 10
        || b[4] != b'-'
        || b[7] != b'-'
        || b.iter()
            .enumerate()
            .any(|(i, b)| i != 4 && i != 7 && !b.is_ascii_digit())
    {
        return false;
    }
    let year: u16 = value[..4].parse().unwrap_or(0);
    let month: usize = value[5..7].parse().unwrap_or(0);
    let day: u8 = value[8..].parse().unwrap_or(0);
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) {
        return false;
    }
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let max = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ][month - 1];
    (1..=max).contains(&day)
}
fn calendar(time_of_day: &str, zone: Option<&str>) -> Result<(), Failure> {
    if !time(time_of_day) || zone.is_some_and(|z| validate_zone(z).is_err()) {
        return Err(Failure::BadArguments);
    }
    Ok(())
}
/// The words and the time of a call that sets a timer or a reminder, for whoever keeps it as something
/// else ([`Request::SetYours`]); else what the model is told of it, as these functions tell it.
pub fn asked(name: &str, args: &Value) -> Result<(String, When), Value> {
    match parse(name, args) {
        Ok(Call::Set { text, when, .. }) => Ok((text, when)),
        Ok(_) => Err(failure(Failure::BadArguments)),
        Err(why) => Err(failure(why)),
    }
}

fn parse(name: &str, value: &Value) -> Result<Call, Failure> {
    let call = match name {
        "set_timer" => {
            let a: Timer = decode(value)?;
            let length = a.seconds.ok_or(Failure::NoLength)?;
            seconds(length)?;
            Call::Set {
                wake: a.wake,
                text: a.text,
                when: When::After { seconds: length },
                replaces: None,
            }
        }
        "set_reminder" => {
            let a: Reminder = decode(value)?;
            let time = a.time.ok_or(Failure::NoTime)?;
            calendar(&time, a.zone.as_deref())?;
            if a.day.as_deref().is_some_and(|d| !day(d)) {
                return Err(Failure::BadArguments);
            }
            Call::Set {
                wake: a.wake,
                text: a.text,
                when: When::At {
                    time,
                    day: a.day,
                    zone: a.zone,
                    fold: a.fold,
                },
                replaces: None,
            }
        }
        "repeat_reminder" => {
            let a: Repeating = decode(value)?;
            let when = match (a.every, a.weekday) {
                (Every::Interval, None) => {
                    let window = match (a.from, a.to) {
                        (Some(from), Some(to)) if time(&from) && time(&to) => {
                            (Some(from), Some(to))
                        }
                        (None, None) => (None, None),
                        _ => return Err(Failure::BadArguments),
                    };
                    let step = match (a.minutes, a.hours) {
                        (Some(minutes), None) => Some(minutes),
                        (None, Some(hours)) => hours.checked_mul(60),
                        _ => None,
                    };
                    if a.time.is_some()
                        || !step.is_some_and(|step| (1..=MAX_EVERY_MINUTES).contains(&step))
                        || a.zone.as_deref().is_some_and(|z| validate_zone(z).is_err())
                    {
                        return Err(Failure::BadArguments);
                    }
                    When::Every {
                        minutes: a.minutes,
                        hours: a.hours,
                        from: window.0,
                        to: window.1,
                        zone: a.zone,
                    }
                }
                (Every::Interval, _) => return Err(Failure::BadArguments),
                (every, weekday) => {
                    if a.minutes.is_some()
                        || a.hours.is_some()
                        || a.from.is_some()
                        || a.to.is_some()
                    {
                        return Err(Failure::BadArguments);
                    }
                    let time_of_day = a.time.ok_or(Failure::BadArguments)?;
                    calendar(&time_of_day, a.zone.as_deref())?;
                    match (every, weekday) {
                        (Every::Daily, None) => When::Daily {
                            time: time_of_day,
                            zone: a.zone,
                        },
                        (Every::Weekly, Some(weekday)) => When::Weekly {
                            weekday,
                            time: time_of_day,
                            zone: a.zone,
                        },
                        _ => return Err(Failure::BadArguments),
                    }
                }
            };
            Call::Set {
                wake: a.wake,
                text: a.text,
                when,
                replaces: None,
            }
        }
        "list_reminders" => {
            let a: Listing = decode(value)?;
            Call::List {
                after_id: a.after_id,
                pending_only: a.pending_only,
            }
        }
        "cancel_reminder" => {
            let a: Cancel = decode(value)?;
            match (a.id, a.text) {
                (Some(0), _) | (Some(_), Some(_)) | (None, None) => {
                    return Err(Failure::BadArguments);
                }
                (Some(id), None) => Call::Cancel { id },
                (None, Some(text)) if valid_text(&text) => Call::CancelText { text },
                (None, Some(_)) => return Err(Failure::BadArguments),
            }
        }
        SKIP => {
            let a: Skip = decode(value)?;
            match (a.id, &a.text) {
                (Some(id), None) if id != 0 => {}
                (None, Some(text)) if valid_text(text) => {}
                _ => return Err(Failure::BadArguments),
            }
            if let Some(time) = &a.time {
                calendar(time, None)?;
            }
            Call::Skip(a)
        }
        MOVE => {
            let a: Move = decode(value)?;
            if a.day.as_deref().is_some_and(|d| !day(d)) {
                return Err(Failure::BadArguments);
            }
            calendar(&a.time, None)?;
            let by = match (a.id, a.text) {
                (Some(0), _) | (Some(_), Some(_)) | (None, None) => {
                    return Err(Failure::BadArguments);
                }
                (Some(id), None) => By::Id(id),
                (None, Some(text)) if valid_text(&text) => By::Text(text),
                (None, Some(_)) => return Err(Failure::BadArguments),
            };
            Call::Move {
                by,
                time: a.time,
                day: a.day,
            }
        }
        CHANGE_TIMER => {
            let a: ChangedTimer = decode(value)?;
            let left = match (a.more_seconds, a.left_seconds) {
                (Some(more), None) if more != 0 => Left::More(more),
                (None, Some(left)) => {
                    seconds(left)?;
                    Left::Now(left)
                }
                _ => return Err(Failure::BadArguments),
            };
            if a.id == 0 {
                return Err(Failure::BadArguments);
            }
            Call::ChangeTimer { id: a.id, left }
        }
        "snooze_reminder" => {
            let a: Snooze = decode(value)?;
            seconds(a.seconds)?;
            if a.id == 0 {
                return Err(Failure::BadArguments);
            }
            Call::Snooze {
                id: a.id,
                seconds: a.seconds,
            }
        }
        _ => return Err(Failure::BadArguments),
    };
    if let Call::Set { text, .. } = &call
        && let Some(reason) = text_error(text)
    {
        return Err(Failure::BadText(reason));
    }
    Ok(call)
}

fn identity(reply: &Value) -> Result<(&str, u64), Failure> {
    let store = reply["store_id"]
        .as_str()
        .filter(|s| {
            s.len() == 32
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or(Failure::Unavailable)?;
    let revision = reply["revision"].as_u64().ok_or(Failure::Unavailable)?;
    Ok((store, revision))
}
/// The due time's local wall clock, `HH:MM`, from `local` (RFC 9557,
/// "2026-10-25T21:07:34.939+07:00[Asia/Ho_Chi_Minh]"): the time the model
/// says. On lamp-4ace on 25 Oct it read "07:34" out of such a string and
/// said "seven thirty-four" for a reminder due at 21:07, and "eight
/// forty-seven" for a timer due at 21:08.
pub fn clock_of(local: &str) -> Option<String> {
    let hm = local.split_once('T')?.1.get(..5)?;
    let b = hm.as_bytes();
    (b[2] == b':' && b[..2].iter().all(u8::is_ascii_digit) && b[3..].iter().all(u8::is_ascii_digit))
        .then(|| hm.to_owned())
}
fn resolved(reply: &Value) -> Result<(i64, &str), Failure> {
    let due = reply["due_unix_ms"].as_i64().ok_or(Failure::Uncertain)?;
    let local = reply["local"].as_str().ok_or(Failure::Uncertain)?;
    Deadline {
        unix_ms: due,
        elapsed: None,
        repeat: None,
        local: local.into(),
    }
    .check()
    .map_err(|_| Failure::Uncertain)?;
    Ok((due, local))
}
fn committed(request: &Request, reply: &Value) -> Result<Value, Failure> {
    let guard = request.guard().ok_or(Failure::Uncertain)?;
    let (store, revision) = identity(reply).map_err(|_| Failure::Uncertain)?;
    if let Request::Skip { id, restore, .. } = request
        && store == guard.store_id
        && revision == guard.revision
        && reply["id"] == *id
        && reply["skipped"] == false
    {
        let (due, local) = resolved(reply)?;
        let message = if *restore {
            "No skipped times remain to put back that day. Nothing changed. Say when the next one is due."
        } else {
            "No reminders in this series are left in that period. Nothing changed. Say when the next one is due using local and clock."
        };
        return Ok(
            json!({"status":"unchanged","id":id,"skipped":false,"local":local,"clock":clock_of(local),
            "due_unix_ms":due,"message":message}),
        );
    }
    if store != guard.store_id || guard.revision.checked_add(1) != Some(revision) {
        return Err(Failure::Uncertain);
    }
    let id = reply["id"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or(Failure::Uncertain)?;
    let delivery = reply["delivery"]
        .as_u64()
        .filter(|n| *n > 0)
        .ok_or(Failure::Uncertain)?;
    match request {
        Request::Set { when, .. } if delivery == 1 => {
            let (due, local) = resolved(reply)?;
            let mut result = json!({"status":"committed","id":id,"delivery":delivery,"due_unix_ms":due,"local":local,"clock":clock_of(local),"message":"The timer or reminder is saved."});
            match when {
                When::After { seconds } => result["runs_for"] = json!(runs_for(*seconds)),
                _ => result["say"] = json!(SAY_CLOCK),
            }
            Ok(result)
        }
        Request::Skip {
            id: asked, restore, ..
        } if *asked == id
            && reply["restored"] == *restore
            && reply["skipped"]
                .as_array()
                .is_some_and(|s| *restore || !s.is_empty()) =>
        {
            let (due, local) = resolved(reply)?;
            let mut result = json!({"status":"committed","id":id,"delivery":delivery,"skipped":reply["skipped"],"restored":restore,"local":local,"clock":clock_of(local),"due_unix_ms":due});
            if *restore {
                result["message"] =
                    json!("The remaining reminders for that day are back. The series continues.");
            } else {
                // Keep the pause in the message. The talk rewrites "say"
                // when it puts the next due time into words.
                // The store appends exactly this break. The next due time
                // might precede it, and an older skip may be later still.
                let added = reply["skipped"]
                    .as_array()
                    .and_then(|a| a.last())
                    .ok_or(Failure::Uncertain)?;
                let pause: crate::time::skips::Omission =
                    serde_json::from_value(added.clone()).map_err(|_| Failure::Uncertain)?;
                if !pause.valid() {
                    return Err(Failure::Uncertain);
                }
                if let Some(last) = pause.last_silent_day() {
                    result["last_silent_day"] = json!(last);
                    result["message"] = json!(format!(
                        "The last day off for this reminder is {last}. The series continues."
                    ));
                } else {
                    result["message"] = json!(format!(
                        "Only the occurrence on {} is skipped. The series continues.",
                        pause.days()
                    ));
                }
            }
            Ok(result)
        }
        Request::Cancel { id: asked, .. } if *asked == id && reply["cancelled"] == true => Ok(
            json!({"status":"committed","id":id,"cancelled":true,"message":"The selected timer or whole reminder series is cancelled."}),
        ),
        Request::Snooze {
            id: asked,
            delivery: old,
            seconds,
            ..
        } if *asked == id && old.checked_add(1) == Some(delivery) && reply["snoozed"] == true => {
            let (due, local) = resolved(reply)?;
            Ok(
                json!({"status":"committed","id":id,"delivery":delivery,"snoozed":true,"due_unix_ms":due,"local":local,"clock":clock_of(local),"message":"The current occurrence is postponed; its repeating schedule is unchanged.","again_in":runs_for(*seconds)}),
            )
        }
        _ => Err(Failure::Uncertain),
    }
}

#[derive(Deserialize)]
struct Item {
    #[serde(default)]
    wake: bool,
    id: u64,
    delivery: u64,
    text: String,
    kind: String,
    state: String,
    due_unix_ms: i64,
    local: String,
    repeat: Option<Repeat>,
    snoozed: bool,
    late: bool,
    /// When it was set, in the lamp's zone (`list_set`): absent from an
    /// older Schedule service, null when it can't be said ([`set_at`]).
    #[serde(default)]
    set_local: Option<String>,
    #[serde(default)]
    set_day: Option<String>,
    /// Set by no one (`list_set`, #8840); absent from an older Schedule.
    #[serde(default)]
    set_by_room: Option<bool>,
    /// The talk does it itself then ([`Request::SetYours`]).
    #[serde(default)]
    you_do_it: bool,
    /// The id of the ask that set it: whose work, when an agent's did.
    #[serde(default)]
    request_id: Option<String>,
}
/// When an item was set, as the model is told it: its day (`today`,
/// `yesterday` or `YYYY-MM-DD`) and its local `HH:MM`, both or neither. An
/// item without them (an older Schedule, a zone it can't name) is told as
/// set at an unknown time, never guessed.
fn set_at(item: &Item) -> (Option<String>, Option<String>) {
    let day = item
        .set_day
        .as_deref()
        .filter(|d| matches!(*d, "today" | "yesterday") || (d.len() == 10 && day(d)));
    match (day, item.set_local.as_deref().and_then(clock_of)) {
        (Some(day), Some(clock)) => (Some(day.to_owned()), Some(clock)),
        _ => (None, None),
    }
}
fn item(value: &Value) -> Result<Item, Failure> {
    if value.get("repeat").is_none() {
        return Err(Failure::Unavailable);
    }
    let item: Item = serde_json::from_value(value.clone()).map_err(|_| Failure::Unavailable)?;
    if item.id == 0
        || item.delivery == 0
        || !valid_text(&item.text)
        || !matches!(item.kind.as_str(), "timer" | "reminder" | "skill")
        || !matches!(
            item.state.as_str(),
            "pending" | "scheduled" | "waiting_for_clock"
        )
    {
        return Err(Failure::Unavailable);
    }
    resolved(value).map_err(|_| Failure::Unavailable)?;
    if let Some(repeat) = &item.repeat {
        let (time_of_day, zone, date) = match repeat {
            Repeat::Daily { time, zone, date }
            | Repeat::Weekdays { time, zone, date }
            | Repeat::Days {
                time, zone, date, ..
            }
            | Repeat::Weekly {
                time, zone, date, ..
            }
            | Repeat::Every {
                time, zone, date, ..
            } => (time, zone, date),
        };
        if let Repeat::Days { days, .. } = repeat
            && !crate::time::valid_days(days)
        {
            return Err(Failure::Unavailable);
        }
        if !time(time_of_day) || validate_zone(zone).is_err() || date.len() != 10 || !day(date) {
            return Err(Failure::Unavailable);
        }
        if let Repeat::Every {
            minutes, from, to, ..
        } = repeat
            && (!(1..=MAX_EVERY_MINUTES).contains(minutes)
                || from.is_some() != to.is_some()
                || from.as_deref().is_some_and(|t| !time(t))
                || to.as_deref().is_some_and(|t| !time(t)))
        {
            return Err(Failure::Unavailable);
        }
    }
    Ok(item)
}
/// Room kept in a probe for what is added after the page: the count of what
/// is not yet due (#1595), and of what is someone's own ([`HIDDEN`]).
fn reserve(probe: &mut Value, pending_only: bool, hidden: bool) {
    if pending_only {
        probe["not_yet_due"] = json!(u64::MAX);
        probe["next"] = json!(NOT_YET_DUE);
    }
    if hidden {
        probe["hidden"] = json!(u64::MAX);
        probe["hidden_note"] = json!(HIDDEN);
    }
}

fn page(
    reply: &Value,
    after_id: u64,
    pending_only: bool,
    hidden: bool,
    work: Option<&str>,
    asking: Option<&str>,
) -> Result<Value, Failure> {
    let values = reply["items"]
        .as_array()
        .filter(|v| v.len() <= 8)
        .ok_or(Failure::Unavailable)?;
    let server_next = match reply.get("next_after_id") {
        Some(Value::Null) => None,
        Some(v) => Some(v.as_u64().ok_or(Failure::Unavailable)?),
        None => return Err(Failure::Unavailable),
    };
    let mut checked = Vec::new();
    let mut previous = after_id;
    for value in values {
        let i = item(value)?;
        if i.id <= previous || (pending_only && i.state != "pending") {
            return Err(Failure::Unavailable);
        }
        previous = i.id;
        let mut one = json!({"id":i.id,"kind":i.kind,"text":i.text,"state":i.state,"local":i.local,"clock":clock_of(&i.local),"due_unix_ms":i.due_unix_ms,"repeat":i.repeat,"snoozed":i.snoozed,"late":i.late});
        if let Some(skipped) = value.get("skipped") {
            one["skipped"] = skipped.clone();
        }
        if reply["wall_trusted"] != false
            && let Some(set) = value["set_unix_ms"].as_i64()
        {
            if let Some(first) = value["first_set_unix_ms"].as_i64() {
                one["first_set_unix_ms"] = json!(first);
            }
            one["set_unix_ms"] = json!(set);
            if i.kind == "timer"
                && let Some(end) = value["original_due_unix_ms"].as_i64()
            {
                one["seconds"] = json!(end.saturating_sub(set) / 1000);
            }
        }
        let (set_day, set_clock) = set_at(&i);
        one["set_day"] = json!(set_day);
        one["set_clock"] = json!(set_clock);
        // The caller can learn the relation, never a memory id. "yours"
        // below belongs to a computer's job, not to the person asking.
        if let Some(setter) = value["person"].as_str() {
            one["set_by"] = json!(match asking {
                Some(id) if id == setter => "the person asking",
                Some(_) => "someone else",
                None => "a known person",
            });
        }
        // Set by no one: a move keeps it the room's (#8840).
        if i.wake {
            one["wake"] = json!(true);
        }
        if i.set_by_room == Some(true) {
            one["set_by_room"] = json!(true);
        }
        if i.you_do_it {
            one["you_do_it"] = json!(true);
        }
        if let Some(work) = work {
            one["yours"] = json!(set_in(work, i.request_id.as_deref()));
        }
        checked.push(one);
    }
    if server_next.is_some_and(|n| values.is_empty() || n != previous) {
        return Err(Failure::Unavailable);
    }
    let mut items = Vec::new();
    for value in &checked {
        items.push(value.clone());
        let mut probe = json!({"items":items,"next_after_id":u64::MAX,"pending_only":pending_only,"complete":false});
        reserve(&mut probe, pending_only, hidden);
        if probe.to_string().len() > MAX_RESULT_BYTES {
            items.pop();
            break;
        }
    }
    if items.is_empty() && !checked.is_empty() {
        return Err(Failure::Unavailable);
    }
    let next = if items.len() < checked.len() {
        items.last().and_then(|i| i["id"].as_u64())
    } else {
        server_next
    };
    let mut listed = json!({"items":items,"next_after_id":next,"pending_only":pending_only,"complete":next.is_none()});
    if let Some(said) = reply.get("said") {
        said_recently(&mut listed, said, pending_only, hidden, work)?;
    }
    Ok(listed)
}

/// The reminders already said (`list_set`'s `said`, 29e7, 2 Nov), as the
/// model is told them: newest first, each with when it was due and said,
/// as a day and a local `HH:MM`, whether on time, and whether it waits for
/// an answer; as many as fit, with `said_complete` false when some don't.
fn said_recently(
    listed: &mut Value,
    said: &Value,
    pending_only: bool,
    hidden: bool,
    work: Option<&str>,
) -> Result<(), Failure> {
    let said = said
        .as_array()
        .filter(|said| said.len() <= crate::engine::SAID_KEPT)
        .ok_or(Failure::Unavailable)?;
    let day_of = |value: &Value| {
        value
            .as_str()
            .filter(|d| matches!(*d, "today" | "yesterday") || (d.len() == 10 && day(d)))
            .map(str::to_owned)
    };
    let mut views = Vec::new();
    for one in said {
        let text = one["text"]
            .as_str()
            .filter(|t| valid_text(t))
            .ok_or(Failure::Unavailable)?;
        let kind = one["kind"]
            .as_str()
            .filter(|k| matches!(*k, "timer" | "reminder"))
            .ok_or(Failure::Unavailable)?;
        let (Some(on_time), Some(waiting)) = (
            one["on_time"].as_bool(),
            one["waiting_for_answer"].as_bool(),
        ) else {
            return Err(Failure::Unavailable);
        };
        let clock = |field: &str| one[field].as_str().and_then(clock_of);
        let (said_day, said_clock) = match (day_of(&one["said_day"]), clock("said_local")) {
            (Some(day), Some(clock)) => (Some(day), Some(clock)),
            _ => (None, None),
        };
        let (due_day, due_clock) = match (day_of(&one["due_day"]), clock("due_local")) {
            (Some(day), Some(clock)) => (Some(day), Some(clock)),
            _ => (None, None),
        };
        let mut view = json!({"text":text,"kind":kind,"said_day":said_day,"said_clock":said_clock,
            "due_day":due_day,"due_clock":due_clock,"on_time":on_time,"waiting_for_answer":waiting});
        // Just said, so it may still be snoozed or cancelled by its id (C68).
        if one["can_snooze_or_cancel"] == true
            && let Some(id) = one["id"].as_u64().filter(|id| *id > 0)
        {
            view["id"] = json!(id);
            if let Some(work) = work {
                view["yours"] = json!(set_in(work, one["request_id"].as_str()));
            }
        }
        views.push(view);
    }
    let mut kept = Vec::new();
    for view in &views {
        kept.push(view.clone());
        let mut probe = listed.clone();
        probe["said_recently"] = json!(kept);
        probe["said_complete"] = json!(false);
        probe["said_note"] = json!(JUST_SAID);
        reserve(&mut probe, pending_only, hidden);
        if probe.to_string().len() > MAX_RESULT_BYTES {
            kept.pop();
            break;
        }
    }
    listed["said_complete"] = json!(kept.len() == views.len());
    if kept.iter().any(|one| one.get("id").is_some()) {
        listed["said_note"] = json!(JUST_SAID);
    }
    listed["said_recently"] = json!(kept);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repeat(args: Value) -> Result<When, Failure> {
        match parse("repeat_reminder", &args)? {
            Call::Set { when, .. } => Ok(when),
            _ => Err(Failure::BadArguments),
        }
    }

    /// `PAI_TIMER_ASKS_HOW_LONG` (#8182): on, `set_timer` says to ask "For
    /// how long?" and `set_reminder` "What time?" when the words gave none,
    /// and never to choose one; off, the catalog is as it was, byte for byte.
    #[test]
    fn the_setter_says_whether_they_asked_to_be_woken() {
        for (name, mut args) in [
            ("set_timer", json!({"text":"Seven","seconds":60})),
            ("set_reminder", json!({"text":"Seven","time":"07:00"})),
            (
                "repeat_reminder",
                json!({"text":"Seven","time":"07:00","every":"daily"}),
            ),
        ] {
            assert!(matches!(
                parse(name, &args),
                Ok(Call::Set { wake: false, .. })
            ));
            args["wake"] = json!(true);
            assert!(matches!(
                parse(name, &args),
                Ok(Call::Set { wake: true, .. })
            ));
        }
    }

    #[test]
    fn set_timer_and_set_reminder_say_to_ask_only_with_the_switch() {
        let off = asking_how_long(catalog_with(false), false);
        assert_eq!(
            serde_json::to_string(&off).unwrap(),
            serde_json::to_string(&catalog_with(false)).unwrap()
        );
        let on = asking_how_long(catalog_with(false), true);
        let said = |name| on.iter().find(|f| f.name == name).unwrap().description;
        assert!(
            said("set_timer").contains("For how long?"),
            "{}",
            said("set_timer")
        );
        assert!(said("set_timer").contains("never choose one"));
        assert!(
            said("set_reminder").contains("What time?"),
            "{}",
            said("set_reminder")
        );
        // The label questions are fixed too, each naming the schedule, so a
        // reply to one lends the asked line's time (the Reviewer-lead's P2
        // on #8274: "What's it for?" lent nothing).
        assert!(
            said("set_reminder").contains("'What should I remind you about?'"),
            "{}",
            said("set_reminder")
        );
        assert!(
            said("set_timer").contains("'What's the timer for?'"),
            "{}",
            said("set_timer")
        );
        for (was, now) in catalog_with(false).iter().zip(&on) {
            if !matches!(was.name, "set_timer" | "set_reminder") {
                assert_eq!(was.description, now.description);
            }
        }
    }

    /// Without `every` the catalog offers no interval; `repeat_reminder` takes
    /// minutes or hours, 15 minutes to 24 hours, never both, with an optional
    /// window of both ends.
    #[test]
    fn an_interval_repeats_within_its_bounds() {
        let off = catalog_with(false);
        assert_eq!(
            off[2].parameters.as_ref().unwrap()["properties"]["every"]["enum"],
            json!(["daily", "weekly"])
        );
        assert!(off[2].parameters.as_ref().unwrap()["properties"]["minutes"].is_null());
        let on = catalog_with(true);
        assert_eq!(
            on[2].parameters.as_ref().unwrap()["properties"]["every"]["enum"],
            json!(["daily", "weekly", "interval"])
        );
        let hourly = json!({"text":"Drink some water","every":"interval","hours":1});
        assert_eq!(
            repeat(hourly).unwrap(),
            When::Every {
                minutes: None,
                hours: Some(1),
                from: None,
                to: None,
                zone: None
            }
        );
        let windowed =
            json!({"text":"Water","every":"interval","minutes":90,"from":"22:00","to":"02:00"});
        assert!(matches!(
            repeat(windowed).unwrap(),
            When::Every {
                minutes: Some(90),
                from: Some(_),
                to: Some(_),
                ..
            }
        ));
        for wrong in [
            json!({"text":"t","every":"interval","minutes":0}),
            json!({"text":"t","every":"interval","hours":25}),
            json!({"text":"t","every":"interval","minutes":60,"hours":1}),
            json!({"text":"t","every":"interval"}),
            json!({"text":"t","every":"interval","minutes":60,"from":"08:00"}),
            json!({"text":"t","every":"interval","minutes":60,"time":"09:00"}),
            json!({"text":"t","every":"daily","time":"09:00","minutes":60}),
        ] {
            assert!(repeat(wrong.clone()).is_err(), "{wrong}");
        }
        assert!(repeat(json!({"text":"t","every":"daily","time":"09:00"})).is_ok());
        assert!(repeat(json!({"text":"t","every":"daily"})).is_err());
    }
}
