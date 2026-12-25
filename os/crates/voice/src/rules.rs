//! What a person teaches the lamp about how to behave with them (#813):
//! corrections and standing preferences, kept as short plain rules. The
//! voice only reads them, as it starts, and says them on the bus; nothing
//! here keeps, forgets or tells one.
//!
//! Off unless the provider worker has `PAI_MEMORY_RULES=on` and the Days
//! memory (`PAI_MEMORY_DAYS=on`); without both
//! the memory is not asked for them.
//!
//! - **Kept beside, never in, a person's memory**: the rules of the person
//!   with memory id `p-<hex>` are the memory's `kept` entries of scope
//!   `r-<hex>`, and the room's of `r-everyone` ([`scope`]). So a recall
//!   never returns a rule, and a rule is never told to anyone else.
//! - **A typed fact for the policy** ([`facts`], `pai_msgs::Rules` on
//!   `memory/rules`): whether someone asked the lamp not to speak first,
//!   at all or in the mornings. Never the words of a rule.
//!
//! No word of a rule is ever logged.

use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{
        Condvar, Mutex, OnceLock,
        mpsc::{Receiver, SyncSender, sync_channel},
    },
    time::{Duration, Instant},
};

/// Only the exact value `on` enables rules, and only with the Days memory.
/// The coordinator passes this one setting through its cleared worker
/// environment, like `PAI_MEMORY_DAYS`.
pub const ENVIRONMENT: &str = "PAI_MEMORY_RULES";

/// What a read of one scope asks for: the store's most, so that every rule
/// is listed, told and counted in the fact, never a newest slice of them.
const READ_BYTES: u64 = 16_384;
/// What a rule about speaking first is marked with in the memory.
const QUIET: &str = "[quiet] ";
const QUIET_MORNINGS: &str = "[quiet_mornings] ";
/// What a rule about one kind of thing said unprompted is marked with,
/// after any of the two above: `[unprompted <about> <limit>...] `.
const TYPED: &str = "[unprompted ";

static ON: OnceLock<bool> = OnceLock::new();
static BUS: OnceLock<PathBuf> = OnceLock::new();

pub fn from_environment() -> bool {
    pai_env::var(ENVIRONMENT).ok().as_deref() == Some("on")
}

#[cfg(test)]
thread_local! {
    /// The switch for one test's own thread ([`on_for_test`]): the process
    /// switch is set once, and other tests read it off.
    static ON_FOR_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether this test's thread has the switch on ([`set_on_for_test`]).
#[cfg(test)]
fn on_for_test() -> bool {
    ON_FOR_TEST.with(std::cell::Cell::get)
}

#[cfg(not(test))]
fn on_for_test() -> bool {
    false
}

/// The switch on or off for the calling test's thread alone.
#[cfg(test)]
pub(crate) fn set_on_for_test(on: bool) {
    ON_FOR_TEST.with(|cell| cell.set(on));
}

/// Set once, by [`crate::remember::start`].
pub(crate) fn switch(on: bool) {
    let _ = ON.set(on);
}

pub fn on() -> bool {
    ON.get() == Some(&true) || on_for_test()
}

/// Where the typed fact is published: the bus's root, when the voice has a
/// bus. Without it the rules still work; the policy is not told. With the
/// bus, the room's rules are read from the memory on `memory` and said at
/// once (#1747): one call, so the start's fact is never left out.
pub fn bus_on(root: &Path, memory: &Path) {
    let _ = BUS.set(root.to_owned());
    crate::remember::tell_rules_at_start(memory.to_owned());
}

/// The memory's scope for the rules of this person ([`crate::remember::person_id`]),
/// or of the room's for `None`: beside their memory, never in it.
pub fn scope(person: Option<&str>) -> String {
    let person = person.map_or("everyone", |id| id.strip_prefix("p-").unwrap_or(id));
    format!("r-{person}")
}

/// The limits a typed mark's words give, for the kinds it is about: the
/// greeting, news, and whether the light is kept on (#1677). An unknown
/// word is left out: a newer voice's limit is not enforced by this one,
/// rather than misread.
fn limits(mark: &str) -> (pai_msgs::Unprompted, bool, bool, bool) {
    let mut words = mark.split(' ');
    let about = words.next().unwrap_or_default();
    let mut limits = pai_msgs::Unprompted::default();
    for word in words {
        match word.split_once('=') {
            None if word == "never" => limits.never = true,
            None if word == "not_while_talking" => limits.not_while_talking = true,
            Some(("not_before", minute)) => limits.not_before_minute = minute.parse().ok(),
            Some(("not_from", minute)) => limits.not_from_minute = minute.parse().ok(),
            _ => {}
        }
    }
    (
        limits,
        matches!(about, "greeting" | "both"),
        matches!(about, "news" | "both"),
        about == "light" && limits.never,
    )
}

/// Every limit of both, the strictest winning: the latest `not_before`,
/// the earliest `not_from`.
fn strictest(a: pai_msgs::Unprompted, b: pai_msgs::Unprompted) -> pai_msgs::Unprompted {
    pai_msgs::Unprompted {
        never: a.never || b.never,
        not_before_minute: a.not_before_minute.max(b.not_before_minute),
        not_from_minute: match (a.not_from_minute, b.not_from_minute) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        },
        not_while_talking: a.not_while_talking || b.not_while_talking,
    }
}

/// One kept rule, without its mark.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: u64,
    pub at_unix_ms: u64,
    pub text: String,
    pub quiet: bool,
    pub quiet_mornings: bool,
    /// Its limits on the greeting, and on news, said unprompted.
    pub hello: pai_msgs::Unprompted,
    pub news: pai_msgs::Unprompted,
    /// Asked to keep the light on: light-out never starts (#1677).
    pub keep_light_on: bool,
}

/// A record ID as the store gives them, 1 to `i64::MAX`; anything else is
/// a malformed answer.
pub fn valid_id(id: &Value) -> Option<u64> {
    id.as_u64().filter(|id| *id > 0 && *id <= i64::MAX as u64)
}

/// The rules in the memory's answer to `kept`, oldest first.
pub fn rules(answer: &Value) -> Option<Vec<Rule>> {
    if answer["ok"] != true {
        return None;
    }
    answer
        .get("entries")?
        .as_array()?
        .iter()
        .map(|entry| {
            parse(
                entry.get("id").and_then(valid_id)?,
                entry.get("at_unix_ms")?.as_u64()?,
                entry.get("text")?.as_str()?,
            )
        })
        .collect()
}

/// One kept rule from its stored text, its marks read off.
fn parse(id: u64, at_unix_ms: u64, text: &str) -> Option<Rule> {
    let (quiet, quiet_mornings, text) = if let Some(text) = text.strip_prefix(QUIET) {
        (true, false, text)
    } else if let Some(text) = text.strip_prefix(QUIET_MORNINGS) {
        (false, true, text)
    } else {
        (false, false, text)
    };
    let none = pai_msgs::Unprompted::default();
    let (text, hello, news, keep_light_on) = match text
        .strip_prefix(TYPED)
        .and_then(|text| text.split_once("] "))
    {
        Some((mark, text)) => {
            let (limits, hello, news, light) = limits(mark);
            let only = |about| if about { limits } else { none };
            (text, only(hello), only(news), light)
        }
        None => (text, none, none, false),
    };
    Some(Rule {
        id,
        at_unix_ms,
        text: text.to_owned(),
        quiet,
        quiet_mornings,
        hello,
        news,
        keep_light_on,
    })
}

/// The memory's request for every rule of a scope.
pub fn read_request(scope: &str) -> Value {
    json!({"op":"kept","person":scope,"max_bytes":READ_BYTES})
}

/// The room's rules, and the known person's when someone is, read before
/// `until`. `None` when either could not be had.
#[allow(clippy::type_complexity)]
pub fn read(
    ask: impl Fn(&Value, Duration) -> Option<Value>,
    person: Option<&str>,
    until: Instant,
) -> Option<(Vec<Rule>, Option<Vec<Rule>>)> {
    let one = |person: Option<&str>| {
        let left = until.checked_duration_since(Instant::now())?;
        rules(&ask(&read_request(&scope(person)), left)?)
    };
    let room = one(None)?;
    let theirs = match person {
        Some(person) => Some(one(Some(person))?),
        None => None,
    };
    Some((room, theirs))
}

/// The typed fact for the policy: the room's rules and theirs together.
pub fn facts(person: Option<&str>, room: &[Rule], theirs: &[Rule]) -> pai_msgs::Rules {
    let all = || room.iter().chain(theirs);
    pai_msgs::Rules {
        person: person.unwrap_or("everyone").to_owned(),
        quiet: all().any(|rule| rule.quiet),
        quiet_mornings: all().any(|rule| rule.quiet || rule.quiet_mornings),
        rules: u32::try_from(all().count()).unwrap_or(u32::MAX),
        hello: all()
            .map(|rule| rule.hello)
            .fold(Default::default(), strictest),
        news: all()
            .map(|rule| rule.news)
            .fold(Default::default(), strictest),
        // The room's (#1677): the light is one thing everyone at the lamp
        // shares, and it goes out only when nobody is there.
        keep_light_on: room.iter().any(|rule| rule.keep_light_on),
    }
}

/// Say the fact on `memory/rules`, kept until the next, from a thread of its
/// own: the bus's file work never holds up a session's note or a call.
/// Coalescing: only the newest fact waits, and an older one not yet said is
/// replaced. A bus that cannot be used is said once and changes nothing
/// else.
pub fn publish(facts: &pai_msgs::Rules) {
    // A test's own switch ([`set_on_for_test`]) never says anything on the
    // process's one bus, which another test may be reading.
    if on_for_test() {
        return;
    }
    let Some(root) = BUS.get() else { return };
    SAID.store(true, std::sync::atomic::Ordering::Release);
    // Held only to put or take one fact, never across the bus's work: a
    // newer fact must not be dropped because the publisher is taking one.
    match WAITING.lock() {
        Ok(mut waiting) => *waiting = Some(facts.clone()),
        Err(_) => return,
    }
    let wake = WAKE.get_or_init(|| {
        let (wake, woken) = sync_channel::<()>(1);
        let root = root.clone();
        let spawned = std::thread::Builder::new()
            .name("pai-voice-rules-bus".into())
            .spawn(move || publisher(&root, &woken));
        if spawned.is_err() {
            eprintln!("pai-voice provider: no thread for the rules' bus; they are not published");
        }
        wake
    });
    let _ = wake.try_send(());
}

/// Whether any fact has been given to the publisher since this process
/// started.
static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether a fact has been said since the start.
pub fn said() -> bool {
    SAID.load(std::sync::atomic::Ordering::Acquire)
}

/// The room's fact read at the voice's start (#1747): said only if no
/// session or rule has said one first, so a newer fact with a known
/// person's limits is never replaced by the room's alone.
pub fn publish_first(facts: &pai_msgs::Rules) {
    if on_for_test() {
        return;
    }
    if !said() {
        publish(facts);
    }
}

/// The newest fact not yet said, and the publisher thread's wake-up.
static WAITING: Mutex<Option<pai_msgs::Rules>> = Mutex::new(None);
static WAKE: OnceLock<SyncSender<()>> = OnceLock::new();

fn publisher(root: &Path, woken: &Receiver<()>) {
    let mut out: Option<pai_bus::Publisher> = None;
    let mut said = false;
    while woken.recv().is_ok() {
        let Some(facts) = WAITING.lock().ok().and_then(|mut waiting| waiting.take()) else {
            continue;
        };
        // A test holds this to stand for a bus whose file work hangs.
        #[cfg(test)]
        let _stalled = tests::STALL.lock();
        if out.is_none() {
            out = pai_bus::Bus::new(root)
                .and_then(|bus| {
                    bus.publisher_declared(
                        pai_msgs::Rules::TOPIC,
                        &pai_msgs::Rules::declaration(),
                        crate::bus_out::SOURCE,
                    )
                })
                .map_err(|error| {
                    if !std::mem::replace(&mut said, true) {
                        eprintln!(
                            "pai-voice provider: rules are not published on the bus: {error}"
                        );
                    }
                })
                .ok();
        }
        if let Some(publisher) = out.as_mut() {
            crate::bus_out::loud(publisher.publish_json(0, &facts), publisher.topic());
        }
        let (count, changed) = &HANDLED;
        if let Ok(mut count) = count.lock() {
            *count += 1;
            changed.notify_all();
        }
    }
}

/// How many facts the publisher thread has handled, published or not: what
/// a test waits on instead of the clock.
static HANDLED: (Mutex<u64>, Condvar) = (Mutex::new(0), Condvar::new());

#[cfg(test)]
fn handled() -> u64 {
    *HANDLED.0.lock().unwrap()
}

/// Wait until the publisher thread has handled a fact after `seen`. The
/// timeout only guards against a hung test; it decides nothing.
#[cfg(test)]
fn wait_handled(seen: u64) {
    let (count, changed) = &HANDLED;
    let (count, timeout) = changed
        .wait_timeout_while(count.lock().unwrap(), Duration::from_secs(60), |count| {
            *count <= seen
        })
        .unwrap();
    assert!(
        !timeout.timed_out(),
        "the publisher handled nothing: {count}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The voice's route says the rules' fact on the bus (#5409): it
    /// started the memory but never `bus_on`, so `memory/rules` stayed empty
    /// and pai-policy's `--rules` held nothing.
    #[test]
    fn the_second_route_says_the_rules_on_the_bus() {
        assert!(
            include_str!("second_provider/worker.rs")
                .contains("crate::rules::bus_on(root, socket)")
        );
    }

    fn rule(id: u64, text: &str) -> Rule {
        rules(&json!({"ok":true,"entries":[{"id":id,"at_unix_ms":1,"text":text}]})).unwrap()[0]
            .clone()
    }

    #[test]
    fn the_mark_becomes_the_typed_fact_and_never_reaches_the_model() {
        let morning = rule(1, "[quiet_mornings] Do not speak first in the morning.");
        assert_eq!(morning.text, "Do not speak first in the morning.");
        let name = rule(2, "Call them Minh.");
        let fact = facts(Some("p-1"), &[name], &[morning]);
        assert_eq!(
            fact,
            pai_msgs::Rules {
                person: "p-1".into(),
                quiet: false,
                quiet_mornings: true,
                rules: 2,
                hello: Default::default(),
                news: Default::default(),
                keep_light_on: false,
            }
        );
        let never = rule(3, "[quiet] Never speak first.");
        let fact = facts(None, &[never], &[]);
        assert!(fact.quiet && fact.quiet_mornings && fact.person == "everyone");
    }

    /// #813: "don't greet me before nine" and "no news while I'm on a call"
    /// become the policy's hard rules, kept as a mark the model never sees.
    #[test]
    fn a_rule_about_greeting_or_news_becomes_typed_limits_for_the_policy() {
        let greet = rule(
            1,
            "[unprompted greeting not_before=540] Do not greet them before nine.",
        );
        let call_news = rule(
            2,
            "[unprompted news not_while_talking] No news while they are on a call.",
        );
        let late = rule(
            3,
            "[quiet_mornings] [unprompted both not_from=1320] Nothing unasked after ten at night.",
        );
        assert_eq!(greet.text, "Do not greet them before nine.");
        assert_eq!(late.text, "Nothing unasked after ten at night.");
        assert!(late.quiet_mornings);
        let fact = facts(Some("p-1"), &[late], &[greet, call_news]);
        assert_eq!(
            fact.hello,
            pai_msgs::Unprompted {
                not_before_minute: Some(540),
                not_from_minute: Some(1320),
                ..Default::default()
            }
        );
        assert_eq!(
            fact.news,
            pai_msgs::Unprompted {
                not_from_minute: Some(1320),
                not_while_talking: true,
                ..Default::default()
            }
        );
        // The strictest of two windows; a word a newer voice wrote is left out.
        let earlier = rule(
            4,
            "[unprompted greeting not_from=1260 louder] Quiet from nine at night.",
        );
        assert_eq!(
            facts(
                None,
                &[earlier],
                &[rule(5, "[unprompted greeting never] Never greet.")]
            )
            .hello,
            pai_msgs::Unprompted {
                never: true,
                not_from_minute: Some(1260),
                ..Default::default()
            }
        );
        // A rule with no limit is told to sessions and enforces nothing.
        let fact = facts(None, &[rule(6, "Call them Minh.")], &[]);
        assert_eq!((fact.hello, fact.news), Default::default());
    }

    /// What the publisher thread waits on while a test stands for a bus
    /// whose file work hangs (a declaration FIFO nobody writes, on the lamp).
    pub(super) static STALL: Mutex<()> = Mutex::new(());

    /// The only test that names a bus: [`BUS`] is set once per process.
    /// A bus that hangs does not hold up who says a fact; once it moves the
    /// fact is kept there. Nothing here waits on the clock but a hang guard.
    #[test]
    fn the_fact_is_kept_on_the_bus_and_a_stalled_bus_never_holds_up_who_says_it() {
        use std::{
            io::{BufRead, BufReader, Write},
            os::unix::net::UnixListener,
        };
        let root = PathBuf::from(format!("/tmp/lvr-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        // A memory with two of the room's rules and no session note, answering every
        // request: a failed open is closed by the client in the background.
        let socket = root.join("m.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut line = String::new();
                BufReader::new(stream.try_clone().unwrap())
                    .read_line(&mut line)
                    .ok();
                let answer = if line.contains("\"kept\"") {
                    json!({"ok":true,"entries":[
                        {"id":1,"at_unix_ms":1,"text":"[quiet] Never speak first."},
                        {"id":2,"at_unix_ms":2,"text":"[unprompted light never] Keep the light on."}
                    ]})
                } else {
                    json!({"ok":false,"error":"storage"})
                };
                let _ = stream.write_all(format!("{answer}\n").as_bytes());
            }
        });
        // The bus taken with the memory: the room's rules are said with no
        // session at all (#1747), as after a reboot before anyone speaks,
        // a kept "keep the light on" with them.
        bus_on(&root, &socket);
        let bus = pai_bus::Bus::new(&root).unwrap();
        let at_start = facts(
            None,
            &[
                rule(1, "[quiet] Never speak first."),
                rule(2, "[unprompted light never] Keep the light on."),
            ],
            &[],
        );
        assert!(at_start.keep_light_on);
        let mut said_at_start = None;
        for _ in 0..500 {
            said_at_start = bus
                .latest(pai_msgs::Rules::TOPIC)
                .ok()
                .flatten()
                .and_then(|message| message.parse::<pai_msgs::Rules>().ok());
            if said_at_start.is_some() {
                break;
            }
            // A hang guard only: the start's thread publishes once.
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(said_at_start.as_ref(), Some(&at_start));
        let stalled = STALL.lock().unwrap();
        let before = handled();
        let started = Instant::now();
        publish(&at_start);
        let took = started.elapsed();
        assert!(took < Duration::from_millis(300), "{took:?}");
        // The publisher is still held: nothing it was given is done.
        assert_eq!(handled(), before);
        drop(stalled);
        let fact = facts(
            Some("p-1"),
            &[],
            &[rule(
                1,
                "[quiet_mornings] Do not speak first in the morning.",
            )],
        );
        // Each try waits for the publisher to handle a fact, not for the
        // clock; another test's fact can be the one handled, so a few tries.
        let mut kept = None;
        for _ in 0..20 {
            let seen = handled();
            publish(&fact);
            wait_handled(seen);
            kept = bus
                .latest(pai_msgs::Rules::TOPIC)
                .ok()
                .flatten()
                .and_then(|message| message.parse::<pai_msgs::Rules>().ok());
            if kept.as_ref() == Some(&fact) {
                break;
            }
        }
        assert_eq!(kept, Some(fact));
        let _ = std::fs::remove_dir_all(root);
    }
}
