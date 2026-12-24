//! The skill made, or turned off or back on, in this conversation, for this
//! person: what "the skill you just made", "that skill", "the new one" and
//! "it" mean right after a make or a turn (#7660; with
//! `PAI_MADE_SKILL_OFF_SAID` on, `made_skill::off_said_on`). On lamp-9adf
//! (stock 14060, 18 Nov) after a make of "water reminder", "Turn off the
//! skill you just made." was answered "I found no skill of yours with a name
//! like 'water skill'"; after a make of "daily stretch reminder", "Hmm,
//! actually, turn off the skill you just made." listed all 25 of theirs; and
//! "turn it back on" got "Yes?". The model was never told which skill the
//! lamp had just made with them.
//!
//! - **Kept in code, told to the model.** A `make_skill` call that made a
//!   skill ([`after_make`]) or turned one off or on ([`after_turn`]) keeps
//!   its name, for the line's person when the line is the owner's
//!   (`services::owner_of`, as a turn is the owner's alone): another
//!   person's make never counts. For [`KEPT_FOR`] after each make or turn
//!   (never carried on by their lines), each heard line of theirs is told
//!   one short note ([`note`]): what the lamp made or turned with them,
//!   newest first, by name, and which call does what with it: `make_skill`
//!   to turn it off, on or remove it, and to use it as for any skill, its
//!   own function, `use_skill` with its name or `make_skill` `run` (as
//!   `made_turn::off_note` says, #7562), never a second make. Which one
//!   a line means is the model's to judge, never a list of words (the
//!   owner's ruling, 13 Nov), told as one quick question at most (the
//!   first builder's ruling on #7715, 23:14): the one that fits is acted
//!   on, never asked; more than one that fits is asked once, naming them so
//!   one word answers it ("The water one or the stretch one?",
//!   [`ASK_WHICH`]); none that fits goes to `make_skill`, which finds it
//!   among all of theirs or says plainly there's none like it, never a
//!   question ([`NOTE_NONE_FITS`], [`NONE_FITS`]). A line about anything
//!   else is answered as it is. In the per-turn notes, never in
//!   `make_skill`'s description, which stays within its bytes.
//! - **Candidates, this conversation's first.** A turn whose name found none
//!   offers theirs (`made_turn::CANDIDATES`); those made or turned in this
//!   conversation come first, each marked [`IN_THIS_CONVERSATION`], and the
//!   model is told so ([`candidates`]), with the same one, several and
//!   none. With none made or turned in this conversation, it is told that
//!   too: a line that means one made just now has none like that, said
//!   plainly, never a guess and never a question.
//!
//! No file, no round trip: a few names in this process's memory, and the
//! made skills' index read only to leave out one no longer kept (a skill
//! removed since, or every one once a factory reset emptied the made
//! skills' folder; the memory itself goes when `pai-voice` restarts). The
//! owner's "forget everything" clears it ([`forget_with_everything`]). The
//! journal names no skill.
use crate::made_skill;
use crate::made_turn::{CANDIDATES, TURN_OFF, TURN_ON};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// How long a make or a turn is told after it was done, as the thread's
/// own `thread::REMEMBERED_FOR` (10 minutes): the person's lines never
/// carry it on.
pub const KEPT_FOR: Duration = crate::thread::REMEMBERED_FOR;

/// The answer's key that marks a candidate made or turned in this
/// conversation: what was done with it, and when.
pub const IN_THIS_CONVERSATION: &str = "in_this_conversation";

/// The most of a conversation's makes and turns kept for a person.
const KEPT_MOST: usize = 8;

/// Whose conversations are kept at once.
const PEOPLE: usize = 4;

/// Said "just now" within this long; in minutes after.
const JUST_NOW: Duration = Duration::from_secs(90);

/// What was done with a skill in the conversation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Done {
    Made,
    Off,
    On,
}

/// A skill made or turned in the conversation: its written name, what, and
/// when, and for a make on the lamp the request it was made in (#10046:
/// a run in that same request is never named by it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub name: String,
    pub done: Done,
    pub at: Instant,
    pub request: Option<u64>,
}

struct Talk {
    person: String,
    /// Oldest first.
    events: Vec<Event>,
}

impl Talk {
    /// When the newest of its events was done.
    fn last(&self) -> Option<Instant> {
        self.events.last().map(|event| event.at)
    }
}

/// Each person's conversation: what the lamp made and turned in it.
#[derive(Default)]
pub struct Conversations {
    talks: Vec<Talk>,
}

impl Conversations {
    /// Makes and turns done longer than [`KEPT_FOR`] before `now`, and the
    /// conversations left with none, dropped.
    fn ended(&mut self, now: Instant) {
        for talk in &mut self.talks {
            talk.events
                .retain(|event| now.saturating_duration_since(event.at) <= KEPT_FOR);
        }
        self.talks.retain(|talk| !talk.events.is_empty());
    }

    /// Every conversation's, forgotten.
    fn clear(&mut self) {
        self.talks.clear();
    }

    /// `name` `done` in `person`'s conversation at `now`.
    pub fn keep(&mut self, person: &str, name: &str, done: Done, now: Instant) {
        self.keep_in(person, name, done, now, None);
    }

    /// [`Conversations::keep`], done in `request` when known.
    fn keep_in(
        &mut self,
        person: &str,
        name: &str,
        done: Done,
        now: Instant,
        request: Option<u64>,
    ) {
        self.ended(now);
        let at = match self.talks.iter().position(|talk| talk.person == person) {
            Some(at) => at,
            None => {
                if self.talks.len() >= PEOPLE
                    && let Some(oldest) =
                        (0..self.talks.len()).min_by_key(|at| self.talks[*at].last())
                {
                    self.talks.remove(oldest);
                }
                self.talks.push(Talk {
                    person: person.to_owned(),
                    events: Vec::new(),
                });
                self.talks.len() - 1
            }
        };
        let talk = &mut self.talks[at];
        talk.events
            .retain(|event| !(event.name == name && event.done == done));
        talk.events.push(Event {
            name: name.to_owned(),
            done,
            at: now,
            request,
        });
        if talk.events.len() > KEPT_MOST {
            talk.events.remove(0);
        }
    }

    /// Whether anyone's conversation holds a make within [`KEPT_FOR`] of
    /// `now`.
    pub fn any_made(&mut self, now: Instant) -> bool {
        self.ended(now);
        self.talks
            .iter()
            .any(|talk| talk.events.iter().any(|event| event.done == Done::Made))
    }

    /// What was made and turned in `person`'s conversation within
    /// [`KEPT_FOR`] of `now`, oldest first. Reading it carries nothing on.
    pub fn of(&mut self, person: &str, now: Instant) -> Vec<Event> {
        self.ended(now);
        self.talks
            .iter()
            .find(|talk| talk.person == person)
            .map(|talk| talk.events.clone())
            .unwrap_or_default()
    }
}

static CONVERSATIONS: std::sync::Mutex<Conversations> =
    std::sync::Mutex::new(Conversations { talks: Vec::new() });

#[cfg(test)]
std::thread_local! {
    /// A test's own, so parallel tests never share them.
    static FOR_TEST: std::cell::RefCell<Conversations> =
        std::cell::RefCell::new(Conversations::default());
}

/// This process's conversations, shared by every thread of the second
/// worker: a tool call's thread keeps, a later line's thread reads.
fn shared<R>(each: impl FnOnce(&mut Conversations) -> R) -> R {
    let mut kept = CONVERSATIONS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    each(&mut kept)
}

/// Tests: how many things were made or turned in `person`'s conversation,
/// on this test's thread.
#[cfg(test)]
pub(crate) fn kept_for_test(person: &str) -> usize {
    with(|kept| kept.of(person, Instant::now()).len())
}

/// This process's conversations ([`shared`]; a test's own thread's in a
/// test, so parallel tests never share them).
fn with<R>(each: impl FnOnce(&mut Conversations) -> R) -> R {
    #[cfg(test)]
    {
        FOR_TEST.with(|kept| each(&mut kept.borrow_mut()))
    }
    #[cfg(not(test))]
    {
        shared(each)
    }
}

/// How long ago `at` was at `now`, as said.
fn ago(at: Instant, now: Instant) -> String {
    let since = now.saturating_duration_since(at);
    if since < JUST_NOW {
        return "just now".to_owned();
    }
    match (since.as_secs() + 30) / 60 {
        1 => "1 minute ago".to_owned(),
        minutes => format!("{minutes} minutes ago"),
    }
}

/// Each skill once, by the last done with it, newest first.
fn newest(events: &[Event]) -> Vec<&Event> {
    let mut newest: Vec<&Event> = Vec::new();
    for event in events.iter().rev() {
        if !newest.iter().any(|kept| kept.name == event.name) {
            newest.push(event);
        }
    }
    newest
}

/// What the model is told when more than one of the skills it was told
/// could be the one a line means: one quick question, naming them so one
/// word answers it (the first builder's ruling on #7715, 23:14: "keep the
/// one question, worded to be quick").
pub const ASK_WHICH: &str = "If more than one fits and their line doesn't say which, ask once, \
     short, naming only those that fit so one word answers it, as in \"The water one or the \
     stretch one?\", and call nothing.";

/// What the model is told when none of the skills it was told fits the
/// line: no such skill, said plainly, never a question (the same ruling).
pub const NONE_FITS: &str = "If none fits, say plainly, in a few words, that they have no skill \
     like that, and ask nothing: never which one they mean.";

/// A turn's answer `told` with its candidates (`made_turn::CANDIDATES`),
/// those made or turned in the conversation (`events`, oldest first)
/// first, each marked [`IN_THIS_CONVERSATION`], and the model told so: one
/// that fits is called, more than one marked asked once ([`ASK_WHICH`]),
/// none said plainly ([`NONE_FITS`]); with nothing made or turned in it,
/// told they have none like that, never a question and never a pick. Any
/// other answer as it is.
pub fn candidates(mut told: Value, events: &[Event], now: Instant) -> Value {
    let Some(offered) = told.get_mut(CANDIDATES).and_then(Value::as_array_mut) else {
        return told;
    };
    let newest = newest(events);
    let mut first: Vec<Value> = Vec::new();
    for event in &newest {
        let spoken = made_skill::spoken_name(&event.name);
        if let Some(at) = offered
            .iter()
            .position(|offered| offered["name"].as_str() == Some(spoken.as_str()))
        {
            let mut candidate = offered.remove(at);
            candidate[IN_THIS_CONVERSATION] = json!(format!(
                "{} {}",
                match event.done {
                    Done::Made => "made",
                    Done::Off => "turned off",
                    Done::On => "turned back on",
                },
                ago(event.at, now)
            ));
            first.push(candidate);
        }
    }
    let marked = first.len();
    first.append(offered);
    *offered = first;
    let added = if marked > 0 {
        let which = if marked > 1 {
            format!(" {ASK_WHICH}")
        } else {
            String::new()
        };
        format!(
            " Those with {IN_THIS_CONVERSATION} were made or turned off or on in this \
             conversation, newest first. When their line means one of those without saying its \
             name: if only one fits, it is that one: call again with its name and never ask.\
             {which} {NONE_FITS}"
        )
    } else if newest.is_empty() {
        " None of theirs was made, turned off or turned on in this conversation: when their \
         line means one made or changed just now without saying its name, they have none like \
         that: say so plainly, in a few words, ask nothing and call nothing; never choose one \
         for them."
            .to_owned()
    } else {
        String::new()
    };
    if let Some(next) = told["next"].as_str() {
        told["next"] = json!(format!("{next}{added}"));
    }
    told
}

/// The name a `make_skill` answer `told` made, if it made one.
fn made_by(told: &Value) -> Option<&str> {
    told["made"]
        .as_str()
        .filter(|_| told.get("error").is_none())
}

/// The name a `make_skill` turn's answer `told` turned, and whether off.
fn turned_by(told: &Value) -> Option<(&str, bool)> {
    let off = told["off"].as_bool()?;
    let name = told[if off { TURN_OFF } else { TURN_ON }].as_str()?;
    Some((name, off))
}

/// A make's answer `told`, kept for `person` (the owner's line, else
/// none) at `now`.
pub fn kept_from_make(told: &Value, person: Option<&str>, now: Instant) {
    kept_from_make_in(told, person, now, None);
}

/// [`kept_from_make`], made in `request` when known.
fn kept_from_make_in(told: &Value, person: Option<&str>, now: Instant, request: Option<u64>) {
    if let (Some(person), Some(name)) = (person, made_by(told)) {
        with(|kept| kept.keep_in(person, name, Done::Made, now, request));
    }
}

/// A turn's answer `told`, kept for `person` (the owner's line, else none)
/// at `now`, and given back with this conversation's [`candidates`].
pub fn kept_from_turn(told: Value, person: Option<&str>, now: Instant) -> Value {
    let Some(person) = person else {
        return candidates(told, &[], now);
    };
    if let Some((name, off)) = turned_by(&told) {
        let done = if off { Done::Off } else { Done::On };
        with(|kept| kept.keep(person, name, done, now));
        return told;
    }
    let events = with(|kept| kept.of(person, now));
    candidates(told, &events, now)
}

/// [`kept_from_make`] on the lamp, the line's memory scope `lease`: with
/// the switch on.
pub fn after_make(told: &Value, request: u64, lease: Option<&crate::memory_scope::ScopeLease>) {
    after_make_by(told, request, || crate::services::owner_of(lease));
}

/// [`after_make`] with the line's owner read by `owner`: a make that
/// waited its turn (`PAI_MAKE_QUEUE`, #7679) has no lease when it runs,
/// and gives the owner read at its ask.
pub fn after_make_by(told: &Value, request: u64, owner: impl FnOnce() -> Option<String>) {
    if !made_skill::off_said_on() || made_by(told).is_none() {
        return;
    }
    let person = owner();
    if person.is_some() {
        eprintln!("pai-voice: request {request}: a skill made in the owner's conversation, kept");
    }
    kept_from_make_in(told, person.as_deref(), Instant::now(), Some(request));
}

/// [`kept_from_turn`] on the lamp, the line's memory scope `lease`.
pub fn after_turn(
    told: Value,
    request: u64,
    lease: Option<&crate::memory_scope::ScopeLease>,
) -> Value {
    let person = crate::services::owner_of(lease);
    let told = kept_from_turn(told, person.as_deref(), Instant::now());
    if told[CANDIDATES].as_array().is_some_and(|offered| {
        offered
            .iter()
            .any(|one| one.get(IN_THIS_CONVERSATION).is_some())
    }) {
        eprintln!(
            "pai-voice: request {request}: a turn's candidates begin with those of this conversation"
        );
    }
    told
}

/// The made skills' folder whose index a note is held to: the product's
/// (a test's own, or none, in a test).
fn made_directory() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    {
        MADE_HERE.with(|here| here.borrow().clone())
    }
    #[cfg(not(test))]
    {
        Some(std::path::PathBuf::from(made_skill::DIRECTORY))
    }
}

#[cfg(test)]
std::thread_local! {
    /// [`made_directory`] as a test of this thread sets it.
    static MADE_HERE: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// The owner's "forget everything about me", marked by the second route's
/// guard: what the lamp made and turned with them goes too, as their voice
/// print does. Another person's forget, an unmarked one, or one whose
/// memory was not emptied, leaves it; `told` is as it was either way.
pub fn forget_with_everything(
    told: (Value, bool),
    lease: &crate::memory_scope::ScopeLease,
) -> (Value, bool) {
    if !lease.everything_marked() {
        return told;
    }
    forget_if(told, lease.admitted_person(), &crate::person::owner_ids())
}

/// [`forget_with_everything`] once its mark is judged: every conversation
/// kept is cleared when `admitted`, the line's person, is one of `owners`
/// and `told` says their memory was emptied.
pub(crate) fn forget_if(
    told: (Value, bool),
    admitted: Option<&str>,
    owners: &[String],
) -> (Value, bool) {
    let emptied =
        told.0["forgotten"] == true || told.0["note"] == json!("I was keeping nothing of them.");
    let theirs = admitted.is_some_and(|admitted| owners.iter().any(|owner| owner == admitted));
    if emptied && theirs {
        with(Conversations::clear);
        eprintln!(
            "pai-voice: the skills made or turned in the conversation: forgotten with everything"
        );
    }
    told
}

/// Whether `function` runs `newest`, a made skill's name, and no other
/// skill (the reviewer-lead's P2-1 on #10328): a run now names the skill by
/// its folder name, so only that name exactly (`by_tool` false); a tool's
/// call names it by its function, which pai-skills runs as the skill whose
/// `skill.toml` declares it, so only the tool `newest`'s installed
/// `skill.toml` declares (one file, at most 64 KiB read). A function merely
/// written like the name (`dim_now` for `dim-now`) may be another skill's
/// own tool, and a skill that declares no tool has no function a call can
/// run: neither is it.
fn is_newest(function: &str, by_tool: bool, newest: &str) -> bool {
    use std::io::Read as _;
    if !by_tool {
        return function == newest;
    }
    const MOST: u64 = 64 * 1024;
    let file = installed_directory().join(newest).join("skill.toml");
    let mut bytes = Vec::new();
    std::fs::File::open(file)
        .and_then(|file| file.take(MOST + 1).read_to_end(&mut bytes))
        .ok()
        .filter(|read| *read as u64 <= MOST)
        .and_then(|_| String::from_utf8(bytes).ok())
        .and_then(|text| toml::from_str::<toml::Table>(&text).ok())
        .is_some_and(|table| table.get("tool").and_then(|tool| tool.as_str()) == Some(function))
}

/// The installed skills' folder [`is_newest`] reads: the product's (a
/// test's own, as it sets it).
fn installed_directory() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(here) = INSTALLED_HERE.with(|here| here.borrow().clone()) {
        return here;
    }
    crate::skill_words::installed_folder()
}

#[cfg(test)]
std::thread_local! {
    /// [`installed_directory`] as a test of this thread sets it.
    static INSTALLED_HERE: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// [`installed_directory`] for this test's thread alone.
#[cfg(test)]
pub(crate) fn set_installed_here(here: Option<std::path::PathBuf>) {
    INSTALLED_HERE.with(|cell| *cell.borrow_mut() = here);
}

/// The owner's newest make in `events` (oldest first, as
/// [`Conversations::of`] gives them), the one skill a model's run in
/// `request` may be taken as named by (#10046, gap U2, the owner's yes on
/// #9961: right after a make, "Run that new skill now" was refused
/// `pai_skills::NOT_NAMED`, as the heard words named no skill in full,
/// #8475). No words are matched: within the window, any model's run of it
/// on a heard line of the owner counts ([`run_named_here`]). None with
/// nothing made, and none when the newest make was made in `request`
/// itself: the owner asked for the make in that turn, not yet for its run.
/// An older make once another was made is never it, nor a make turned off
/// or on by voice since: a stray turn on of one turned off in the app
/// leaves no trace in the off list (the pre-review of 3d9a2ad675).
pub fn named_make(events: &[Event], request: u64) -> Option<&str> {
    let at = events.iter().rposition(|event| event.done == Done::Made)?;
    let made = &events[at];
    let turned = events[at + 1..].iter().any(|event| event.name == made.name);
    (!turned && made.request != Some(request)).then_some(made.name.as_str())
}

/// Whether a model's run of a made skill (`function`: its folder name for
/// a run now, or a tool's function, `by_tool`, [`is_newest`]) is the
/// owner's newest make here ([`named_make`]),
/// taken as named though the heard words named it in no full call
/// (`spoken_ask` false). The one rule for every route
/// that runs a made skill for the voice (a run now, `made_run::ran_named`;
/// `use_skill` or the skill's own function, `tools::ask_with_context`),
/// which then says [`crate::tools::JUST_MADE`] on its line to pai-skills,
/// never [`crate::tools::SPOKEN_ASK`]: the run goes, but is never handed
/// over as asked aloud, so each of its sends keeps its own spoken yes even
/// when the voice's record names the skill from an earlier named ask.
/// Only on a line `heard` in the room (an app's text or the lamp's own
/// turn never carries a named ask, #8475), of the line's owner (its memory
/// scope `lease`, `services::owner_of`: none for anyone else's line, but in
/// the private room, `PAI_PRIVATE_ROOM`, whoever speaks is the owner), for
/// a make still in the made skills' index and not turned off now (a stray
/// call never turns it back on). The make's name when it is, which the
/// line says as [`crate::tools::JUST_MADE`]: pai-skills takes the word
/// only for a run of that skill, so a call its function gives to another
/// skill (one that took the same tool first, so the make's own copy was
/// never loaded) is no word (the pre-review of e4091148f5).
pub fn run_named_here(
    spoken_ask: Option<bool>,
    function: &str,
    by_tool: bool,
    request: u64,
    heard: bool,
    lease: Option<&crate::memory_scope::ScopeLease>,
) -> Option<String> {
    if !heard || spoken_ask != Some(false) {
        return None;
    }
    // In memory first: with nothing made within the window, no owner, file
    // or index is read.
    if !with(|kept| kept.any_made(Instant::now())) {
        return None;
    }
    let newest = crate::services::owner_of(lease).and_then(|person| {
        let events = with(|kept| kept.of(&person, Instant::now()));
        named_make(&events, request).map(str::to_owned)
    });
    // Still in the made skills' index (not removed since) and on, read
    // only for the one that matched.
    let named = newest
        .filter(|newest| is_newest(function, by_tool, newest))
        .filter(|newest| {
            made_directory().is_none_or(|directory| {
                made_skill::entries(&directory)
                    .iter()
                    .any(|entry| entry["name"].as_str() == Some(newest))
            })
        })
        .filter(|newest| {
            !crate::skill_about::turned_off(&state_directory())
                .is_ok_and(|off| off.contains(newest))
        });
    if named.is_some() {
        eprintln!(
            "pai-voice: request {request}: a run of the skill the owner just made, taken as named, never as asked aloud (#10046)"
        );
    }
    named
}

/// pai-skills' state folder whose off list [`run_named_here`] reads: the
/// product's (a test's own, as it sets it).
fn state_directory() -> std::path::PathBuf {
    #[cfg(test)]
    if let Some(here) = STATE_HERE.with(|here| here.borrow().clone()) {
        return here;
    }
    std::path::PathBuf::from(crate::skill_about::STATE_DIR)
}

#[cfg(test)]
std::thread_local! {
    /// [`state_directory`] as a test of this thread sets it.
    static STATE_HERE: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// [`state_directory`] for this test's thread alone.
#[cfg(test)]
pub(crate) fn set_state_here(here: Option<std::path::PathBuf>) {
    STATE_HERE.with(|cell| *cell.borrow_mut() = here);
}

/// Tests: [`made_in_for_test`] in request 0, which no test's run is.
#[cfg(test)]
pub(crate) fn made_for_test(name: &str) {
    made_in_for_test(name, 0);
}

/// Tests: `name` made in `request` in the conversation of the owner of a
/// line with no memory scope (`services::owner_of(None)`), on this test's
/// thread; none kept when that line has no owner.
#[cfg(test)]
pub(crate) fn made_in_for_test(name: &str, request: u64) {
    if let Some(person) = crate::services::owner_of(None) {
        with(|kept| kept.keep_in(&person, name, Done::Made, Instant::now(), Some(request)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::made_remove::tests::made_here;
    use crate::make_skill_local::tests::keeping;

    const OWNER: &str = "owner-7660";

    /// The product's conversations are one for the whole worker: what one
    /// thread keeps (a tool call's), another reads (a later line's).
    #[test]
    fn what_one_thread_keeps_another_reads() {
        let person = format!("cross-thread-{}", std::process::id());
        let now = Instant::now();
        let keeper = person.clone();
        std::thread::spawn(move || {
            shared(|kept| kept.keep(&keeper, "water-reminder", Done::Made, now));
        })
        .join()
        .unwrap();
        let reader = person.clone();
        let read = std::thread::spawn(move || shared(|kept| kept.of(&reader, now)))
            .join()
            .unwrap();
        assert_eq!(read.len(), 1, "{read:?}");
        assert_eq!(read[0].name, "water-reminder");
        assert_eq!(read[0].done, Done::Made);
        shared(|kept| kept.talks.retain(|talk| talk.person != person));
    }

    /// #10046 (gap U2): "Run that new skill now" right after a make: the
    /// owner's newest make within the window is the one named. Another
    /// person's make, a make older than the window, an older make once
    /// another was made, or a make in the run's own request: none. Fails on
    /// code that never reads the conversation's makes, or that names the
    /// make in its own request.
    #[test]
    fn only_the_owners_newest_make_in_the_window_and_another_request_is_named() {
        let at = Instant::now();
        let secs = |n: u64| at + Duration::from_secs(n);
        let mut kept = Conversations::default();
        kept.keep_in(OWNER, "morning-mail", Done::Made, at, Some(3));
        let named = |kept: &mut Conversations, person: &str, now: Instant, request: u64| {
            named_make(&kept.of(person, now), request).map(str::to_owned)
        };
        assert_eq!(
            named(&mut kept, OWNER, secs(30), 4).as_deref(),
            Some("morning-mail")
        );
        // The make's own request ("make it and run it now"): not named.
        assert_eq!(named(&mut kept, OWNER, secs(30), 3), None);
        // Another person's line: their conversation holds no make.
        assert_eq!(named(&mut kept, "guest", secs(30), 4), None);
        // Stale: past the window, nothing is named.
        let stale = at + KEPT_FOR + Duration::from_secs(1);
        assert_eq!(named(&mut kept, OWNER, stale, 4), None);
        // Another skill made later: only it is "that new skill"; a turn
        // since doesn't make a skill the newest make.
        kept.keep_in(OWNER, "morning-mail", Done::Made, at, Some(3));
        kept.keep_in(OWNER, "desk-mail-check", Done::Made, secs(60), Some(5));
        kept.keep(OWNER, "coffee-time", Done::Off, secs(90));
        assert_eq!(
            named(&mut kept, OWNER, secs(120), 6).as_deref(),
            Some("desk-mail-check")
        );
        // The newest made in this request: none, never the older one.
        assert_eq!(named(&mut kept, OWNER, secs(120), 5), None);
        // Turned on (or off) by voice since its make, as a stray turn on of
        // one turned off in the app: none.
        kept.keep(OWNER, "desk-mail-check", Done::On, secs(150));
        assert_eq!(named(&mut kept, OWNER, secs(160), 6), None);
    }

    /// The reviewer-lead's P2-1 on #10328: a run is taken as the newest
    /// make's only by the make's own name (a run now) or its own declared
    /// tool (a tool's call), never by a function merely written like its
    /// name, which may be another skill's tool: here the newest make
    /// `desk-mail-check` declares `written_desk_mail`, and another skill's
    /// tool is `desk_mail_check`. Fails on the old `_` for `-` match.
    #[test]
    fn only_the_newest_makes_own_name_or_tool_is_it_never_a_look_alike() {
        let (root, keeping) = keeping("just-made-tool");
        made_here(&keeping, &[("desk-mail-check", true)]);
        let state = root.join("state");
        std::fs::create_dir_all(&state).unwrap();
        let installed = root.join("installed");
        for (name, tool) in [
            ("desk-mail-check", "written_desk_mail"),
            ("mail-desk", "desk_mail_check"),
        ] {
            std::fs::create_dir_all(installed.join(name)).unwrap();
            std::fs::write(
                installed.join(name).join("skill.toml"),
                format!("tool = \"{tool}\"\n"),
            )
            .unwrap();
        }
        MADE_HERE.with(|here| *here.borrow_mut() = Some(keeping.directory.clone()));
        set_state_here(Some(state));
        set_installed_here(Some(installed.clone()));
        crate::person::set_private_room_for_test(Some(true));
        made_in_for_test("desk-mail-check", 3);
        let rule = |function: &str, by_tool: bool| {
            run_named_here(Some(false), function, by_tool, 4, true, None).is_some()
        };
        // The word names the make itself, never the function.
        assert_eq!(
            run_named_here(Some(false), "written_desk_mail", true, 4, true, None).as_deref(),
            Some("desk-mail-check")
        );
        assert!(rule("written_desk_mail", true));
        assert!(!rule("desk_mail_check", true));
        assert!(!rule("desk-mail-check", true));
        assert!(rule("desk-mail-check", false));
        assert!(!rule("desk_mail_check", false));
        // A make that declares no tool: no call of a function is it.
        std::fs::write(installed.join("desk-mail-check").join("skill.toml"), "").unwrap();
        assert!(!rule("desk_mail_check", true));
        assert!(rule("desk-mail-check", false));
        MADE_HERE.with(|here| *here.borrow_mut() = None);
        set_state_here(None);
        set_installed_here(None);
        crate::person::set_private_room_for_test(None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
