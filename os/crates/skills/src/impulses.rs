//! Impulses (Brain v3, piece 4, `docs/brain-v3.md`): a skill that would
//! start something by itself does not act the moment its trigger holds. It
//! raises an impulse on `skills/impulses`, and the choice (pai-choice) lets
//! it through at an opening (`skills/run`), holds it or drops it.
//!
//! Every run a trigger starts with its question raises one, but the four
//! that ask their actor directly ([`direct`]: a reflex, a look or a change
//! made for nobody, a warning) and what nobody weighs (an add-on, the
//! lamp's own sleep). Four have an impulse of their own shape: Reminders,
//! whose due reminder is **owed** (kept until it is said, with plain words
//! for when the mind is late); Welcome back, whose hello is a **moment** (it
//! lives as long as its say would, a minute); Music sway, whose sway is the
//! lamp's **own** idea with no words; and the four seen reactions (Seen
//! drink, eat, tired and celebrate), whose remarks are **own** with words,
//! what was seen as their one fact. Any other skill (a nudge such as Sit
//! back or Posture, Task news, Onboarding, a reaction) takes its shape from
//! what its run would say ([`speech`]): no words is **own** without words;
//! a note the voice words is **own** with words, the mind wording it from
//! the note as its brief; words only the skill has (its exact lines, words
//! kept by a source, a service read, an agent's news) are **owed** with a
//! plain way, so the mind never words them. None runs on its own timer.
//!
//! This module holds the impulses and says what each is; the program
//! publishes them, answers `skills/run` and says the plain words. Ids,
//! names, numbers and states only go on the topic: a reminder's own words
//! are read from Schedule only when they are said, into the framing
//! [`PLAIN_REMINDER`] carries.
use crate::{Call, Run};
use pai_msgs::{RobotOutcome, Undone, Went};
use serde::Serialize;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// `skills/impulses`: kept, renewed each second while any is raised.
pub const TOPIC: &str = "skills/impulses";
pub const TYPE: &str = "pai_msgs/Impulses";
/// How often the impulses are said again while any is raised.
pub const RENEW_US: u64 = 1_000_000;
/// The skills that raise impulses in place of running on their own.
pub const REMINDERS: &str = "reminders";
pub const WELCOME_BACK: &str = "welcome-back";
pub const MUSIC_SWAY: &str = "music-sway";
pub const SEEN_DRINK: &str = "seen-drink";
pub const SEEN_EAT: &str = "seen-eat";
pub const SEEN_TIRED: &str = "seen-tired";
pub const SEEN_CELEBRATE: &str = "seen-celebrate";

/// What a seen reaction saw, by its skill: the impulse's one fact, a
/// closed name. None for any other skill.
pub fn seen_of(skill: &str) -> Option<&'static str> {
    match skill {
        SEEN_DRINK => Some("drink"),
        SEEN_EAT => Some("eat"),
        // A yawn or a stretch, its two triggers: either is tired.
        SEEN_TIRED => Some("tired"),
        SEEN_CELEBRATE => Some("celebrate"),
        _ => None,
    }
}
/// A due reminder is owed for as long as Schedule keeps it: two hours.
pub const OWED_FOR_US: u64 = 2 * 3_600 * 1_000_000;
/// The hello lives as long as its say would (`expires = "60s"`).
pub const MOMENT_FOR_US: u64 = 60 * 1_000_000;
/// A sway lives as long as the skill kept one for a turn to end
/// (`wait = "1m"`): the music may have stopped after that.
pub const SWAY_FOR_US: u64 = 60 * 1_000_000;
/// A remark on what was seen lives as long as the skill kept a rise for a
/// turn to end (`wait = "3m"`): dropped three minutes after it was seen.
pub const SEEN_FOR_US: u64 = 3 * 60 * 1_000_000;
/// Any other impulse of the lamp's own (a nudge) lives three minutes, as a
/// seen remark does: not let through by then, it is let go, and its
/// trigger may raise it again.
pub const OWN_FOR_US: u64 = 3 * 60 * 1_000_000;

/// What a run would say, as its impulse tells the choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speech {
    /// No words: a move, a light, a sound.
    None,
    /// A note the voice words (`do.say` as a string): the mind can word it.
    Note,
    /// Words only the skill has: its exact lines, words kept by a source
    /// (Schedule, Tasks, setup), a service read, an agent task's news.
    Own,
}

/// What `calls` would say: the skill's own words over a note, a note over
/// none. A say table's `text` is its own words; its `note`, a note.
pub fn speech(calls: &[Call]) -> Speech {
    let own = calls.iter().any(|call| match call {
        Call::Words(words) => words.exact,
        Call::SayFrom(..) | Call::ServiceRead(_) | Call::Task(_) => true,
        _ => false,
    });
    if own {
        Speech::Own
    } else if calls
        .iter()
        .any(|call| matches!(call, Call::Say(_) | Call::Words(_)))
    {
        Speech::Note
    } else {
        Speech::None
    }
}

/// The soonest a say table in `calls` is spent (`expires`), in
/// microseconds: an impulse for it lives no longer than its words would.
pub fn words_expire_us(calls: &[Call]) -> Option<u64> {
    calls
        .iter()
        .filter_map(|call| match call {
            Call::Words(words) => Some(words.expires_ms.saturating_mul(1_000)),
            _ => None,
        })
        .min()
}

/// A skill that never raises an impulse and asks its actor directly
/// (contract 0.7, "What the choice decides, and what it does not"): a
/// reflex (Laugh glance), a look or a change made for nobody (Watch you
/// leave, Light out), and a warning (Smoky air). Each still carries a claim
/// of its priority, obeys `gate/hold` (a warning apart) and ends with one
/// `robot/outcome` whose cause is its own id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Direct {
    /// The act, as `robot/outcome`'s `what` names it.
    pub what: &'static str,
    /// Its claim's priority: `skill`, or `safety` for a warning.
    pub priority: &'static str,
    /// Whether it speaks: `gate/hold`'s `speak` holds what does, `move` and
    /// `light` what doesn't, as the choice reads them.
    pub words: bool,
    /// A warning: `gate/hold` doesn't hold it (its rule is settled when it
    /// is calibrated for the product; until then it is as today).
    pub warning: bool,
}

pub const LAUGH_GLANCE: &str = "laugh-glance";
pub const WATCH_YOU_LEAVE: &str = "watch-you-leave";
pub const LIGHT_OUT: &str = "light-out";
pub const SMOKY_AIR: &str = "smoky-air";

/// The skill's direct act, if it is one of the four.
pub fn direct(skill: &str) -> Option<Direct> {
    let (what, priority, words, warning) = match skill {
        LAUGH_GLANCE => ("look", "skill", false, false),
        WATCH_YOU_LEAVE => ("move", "skill", false, false),
        LIGHT_OUT => ("light", "skill", false, false),
        SMOKY_AIR => ("say", "safety", true, true),
        _ => return None,
    };
    Some(Direct {
        what,
        priority,
        words,
        warning,
    })
}

/// The outcome of a direct act that wasn't made (held, or one already
/// under way): `dropped`, `why`, its own id as ask and cause.
pub fn dropped_outcome(
    id: &str,
    what: &str,
    why: &str,
    by: Option<&str>,
    at_us: u64,
) -> pai_msgs::RobotOutcome {
    pai_msgs::RobotOutcome {
        ask: id.to_owned(),
        cause: Some(id.to_owned()),
        who: pai_msgs::Actor::Skills,
        what: what.to_owned(),
        outcome: pai_msgs::Went::Dropped,
        why: Some(why.to_owned()),
        by: by.map(str::to_owned),
        by_ask: None,
        from: None,
        at_us,
        took_ms: 0,
        undone: Vec::new(),
    }
}

/// Whether a run `skill`'s trigger made still starts by itself once the stream picks when
/// a skill runs (the Dec 22 design): a warning (Smoky air), which nobody's moment may hold
/// back, and a reminder the person set, said when it's due. Every other trigger starts
/// nothing: the stream asks by `skills/run`.
pub fn keeps_own_clock(skill: &str) -> bool {
    skill == REMINDERS || direct(skill).is_some_and(|direct| direct.warning)
}

/// Whether `skill`'s impulse has a shape of its own (Reminders, Welcome
/// back, Music sway, the seen reactions). Once the stream picks when a skill
/// runs, none is raised in the program, and `skills/run` runs each by name
/// but Reminders ([`keeps_own_clock`]). Every other skill that starts something by
/// itself raises one too, shaped by [`speech`].
pub fn raises(skill: &str) -> bool {
    skill == REMINDERS || skill == WELCOME_BACK || skill == MUSIC_SWAY || seen_of(skill).is_some()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Owed,
    Moment,
    Own,
}

/// One impulse as the topic says it (the contract's shape).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Impulse {
    pub id: String,
    pub skill: String,
    pub kind: Kind,
    pub words: bool,
    /// The skill has a plain way to say it if the mind is late (contract
    /// 0.3: a bool, the impulse carries no words). A reminder's plain way is
    /// the skill's own run, its look and `from = "schedule"`: the voice says
    /// it, with its own words, and tells Schedule, so a reminder has one
    /// speaker however it comes due.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plain: bool,
    /// The contract's person slot; not known here yet.
    pub person: Option<u8>,
    pub since_us: u64,
    pub until_us: u64,
    pub facts: Map<String, Value>,
}

/// The reminder an owed impulse is for, as Schedule names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub store_id: String,
    pub id: u64,
    pub delivery: u64,
}

impl Due {
    /// The oldest due reminder in a `schedule/due` value, if one is offered.
    pub fn oldest(schedule: &Value) -> Option<Due> {
        let oldest = &schedule["oldest"];
        Some(Due {
            store_id: schedule["store_id"].as_str()?.to_owned(),
            id: oldest["id"].as_u64()?,
            delivery: oldest["delivery"].as_u64()?,
        })
    }
}

/// Whether the due reminder `due` was already started, kept in `said`: a reminder the person
/// set is said once for each delivery Schedule offers, however often its trigger fires again
/// (the voice back at rest while it is still pending). One Schedule has moved past is
/// forgotten, and at most 64 are kept. The voice owns a reminder's delivery and re-rings one
/// late by a new delivery, so a start counts as said.
pub fn said_again(said: &mut Vec<Due>, due: &Due) -> bool {
    said.retain(|kept| kept.store_id == due.store_id && kept.id >= due.id);
    if said.contains(due) {
        return true;
    }
    said.push(due.clone());
    if said.len() > 64 {
        said.remove(0);
    }
    false
}

/// One impulse held: what is said of it, the run it lets through, and for
/// a reminder, which one.
#[derive(Debug)]
pub struct Raised {
    pub impulse: Impulse,
    /// Taken when the run is let through; an owed impulse stays raised
    /// until it is said.
    pub run: Option<Run>,
    pub due: Option<Due>,
    /// The hello's person, as the memory knows them (never on a topic): the
    /// hello once an hour to each person.
    pub greets: Option<String>,
}

/// One hello an hour to each person, as the old gate held it.
pub const HELLO_EVERY_US: u64 = 3_600_000_000;
/// The one person every hello to a face the memory doesn't know shares, as
/// the old gate's `SOMEONE` did: such a hello goes once an hour too, never
/// at every arrival (Reviewer 1 on #11791). A memory's id is never this.
pub const SOMEONE: &str = "someone";

/// Every impulse raised, at most one a skill.
#[derive(Debug, Default)]
pub struct Impulses {
    held: BTreeMap<String, Raised>,
    count: u64,
    /// The reminders said, so a renewed `schedule/due` raises none again
    /// before Schedule moves on.
    said: Vec<Due>,
    /// When each person was last greeted, as the memory knows them.
    greeted: std::collections::HashMap<String, u64>,
    /// Hellos let through and not yet said, by impulse: whom each greets.
    greeting: std::collections::HashMap<String, String>,
    /// The last time they were said, and whether they changed since.
    told_us: Option<u64>,
    changed: bool,
    /// A tag of this process's start, in every id: an id is never made
    /// twice, across restarts too (contract 0.2).
    tag: String,
}

impl Impulses {
    pub fn new() -> Self {
        Self::default()
    }

    /// Impulses whose ids carry `tag`, the process's start.
    pub fn tagged(tag: &str) -> Self {
        Self {
            tag: tag.to_owned(),
            ..Self::default()
        }
    }

    /// A run of a skill that raises impulses, made by its trigger at
    /// `now_us`: an impulse in its place, taking the place of that skill's
    /// last. `schedule` is `schedule/due`'s newest value, for a reminder.
    /// None if nothing is raised (a reminder already said).
    pub fn raise(&mut self, run: Run, now_us: u64, schedule: Option<&Value>) -> Option<String> {
        self.raise_for(run, now_us, schedule, None)
    }

    /// [`Self::raise`], with the person a hello is for as the memory knows
    /// them: one greeted within the hour gets no hello.
    pub fn raise_for(
        &mut self,
        run: Run,
        now_us: u64,
        schedule: Option<&Value>,
        greets: Option<String>,
    ) -> Option<String> {
        let skill = run.skill.clone();
        // A hello to a face not known greets `SOMEONE`, so its hour holds.
        let greets = skill_greets(&skill).then(|| greets.unwrap_or_else(|| SOMEONE.to_owned()));
        if skill == WELCOME_BACK
            && let Some(person) = &greets
            && self
                .greeted
                .get(person)
                .is_some_and(|at| now_us.saturating_sub(*at) < HELLO_EVERY_US)
        {
            return None;
        }
        let mut words = true;
        let (kind, plain, until_us, due, facts, person) = if skill == MUSIC_SWAY {
            // A small sway, no words: the choice asks the skill itself
            // (`skills/run`), only to someone settled at the desk and
            // never into talk. No plain words: nothing is owed.
            words = false;
            (
                Kind::Own,
                false,
                now_us + SWAY_FOR_US,
                None,
                Map::new(),
                None,
            )
        } else if let Some(seen) = seen_of(&skill) {
            // One light line about what was seen at the desk: the lamp's own
            // idea, with words, so the choice asks the mind to word it at an
            // opening and the skill only turns to the face. What was seen is
            // its one fact, a closed name; no count (the skill's own rule).
            // No plain words: nothing is owed, and the mind late is silence.
            // Seen tired has two triggers, a yawn then a stretch: its fact
            // names the one that fired, so the remark names what was seen.
            let seen = match (skill.as_str(), run.from.as_ref().map(|from| from.0)) {
                (SEEN_TIRED, Some(0)) => "yawn",
                (SEEN_TIRED, Some(1)) => "stretch",
                _ => seen,
            };
            let mut facts = Map::new();
            facts.insert("seen".into(), json!(seen));
            (Kind::Own, false, now_us + SEEN_FOR_US, None, facts, None)
        } else if skill == REMINDERS {
            let due = schedule.and_then(Due::oldest);
            if due.as_ref().is_some_and(|due| self.said.contains(due)) {
                return None;
            }
            // The same reminder raised again (a renewed queue): kept as it is.
            if let Some(held) = self.held.get(&skill)
                && held.due.is_some()
                && held.due == due
            {
                return Some(held.impulse.id.clone());
            }
            let oldest = schedule.map(|value| &value["oldest"]);
            let mut facts = Map::new();
            facts.insert(
                "pending".into(),
                json!(
                    schedule
                        .and_then(|value| value["pending"].as_u64())
                        .unwrap_or(0)
                ),
            );
            facts.insert(
                "late".into(),
                json!(
                    oldest
                        .and_then(|value| value["late"].as_bool())
                        .unwrap_or(false)
                ),
            );
            if let Some(late_by) = oldest.and_then(|value| value["late_by_ms"].as_u64()) {
                facts.insert("late_by_s".into(), json!(late_by / 1_000));
            }
            (
                Kind::Owed,
                due.is_some(),
                now_us + OWED_FOR_US,
                due,
                facts,
                None,
            )
        } else if run
            .ask
            .as_ref()
            .is_none_or(|question| question["act"] != crate::HELLO)
        {
            // Any other skill that starts something by itself (a nudge, its
            // news, its first words, a reaction): the lamp's own idea unless
            // its words are the skill's own. What its run would say decides.
            let (kind, words_now, plain) = match speech(&run.calls) {
                // No words: the choice asks the skill itself (`skills/run`),
                // to someone settled, never into talk.
                Speech::None => (Kind::Own, false, false),
                // A note the voice would word: the mind words it at an
                // opening, from the note as its brief. No plain way: nothing
                // is owed, and the mind late is silence.
                Speech::Note => (Kind::Own, true, false),
                // Words only the skill has (its exact lines, what it keeps
                // from a source, a service read, an agent's news): the mind
                // never words them, so the choice runs the skill plain, at
                // any quiet, never over a person talking to the lamp.
                Speech::Own => (Kind::Owed, true, true),
            };
            words = words_now;
            // As long as its words would wait, or by its kind.
            let lives_us = words_expire_us(&run.calls).unwrap_or(if kind == Kind::Owed {
                OWED_FOR_US
            } else {
                OWN_FOR_US
            });
            let until_us = now_us + lives_us;
            (kind, plain, until_us, None, Map::new(), None)
        } else {
            let question = run.ask.as_ref();
            let mut facts = Map::new();
            for fact in ["away_min", "there_s"] {
                if let Some(value) = question.and_then(|question| question[fact].as_u64()) {
                    facts.insert(fact.into(), json!(value));
                }
            }
            // The contract's person slot is not known to the skills yet.
            let person = None;
            // The hello has a plain way: Welcome back's own hello, which the
            // choice runs once when the mind is late or leaves it (contract
            // 0.8), as the lamp says it today.
            (
                Kind::Moment,
                true,
                now_us + MOMENT_FOR_US,
                None,
                facts,
                person,
            )
        };
        self.count += 1;
        let id = format!("{skill}-{}-{}", self.tag, self.count);
        let key = held_key(&run);
        self.held.insert(
            key,
            Raised {
                impulse: Impulse {
                    id: id.clone(),
                    skill,
                    kind,
                    words,
                    plain,
                    person,
                    since_us: now_us,
                    until_us,
                    facts,
                },
                run: Some(run),
                due,
                greets,
            },
        );
        self.changed = true;
        Some(id)
    }

    /// The impulse `id`, if it is raised.
    pub fn get(&self, id: &str) -> Option<&Raised> {
        self.held.values().find(|raised| raised.impulse.id == id)
    }

    /// Its run, to be let through: taken once.
    pub fn take_run(&mut self, id: &str) -> Option<Run> {
        let raised = self
            .held
            .values_mut()
            .find(|raised| raised.impulse.id == id)?;
        let run = raised.run.take();
        // A moment let through is over; an owed one waits to be said.
        if raised.impulse.kind != Kind::Owed {
            if let Some(person) = raised.greets.take() {
                self.greeting.insert(id.to_owned(), person);
            }
            if let Some(key) = self.key_of(id) {
                self.held.remove(&key);
            }
            self.changed = true;
        }
        run
    }

    /// The impulse `id` was said: it is let go, and its reminder is not
    /// raised again.
    pub fn said(&mut self, id: &str, now_us: u64) {
        if let Some(person) = self.greeting.remove(id) {
            self.greeted.insert(person, now_us);
        }
        if let Some(key) = self.key_of(id) {
            if let Some(raised) = self.held.remove(&key) {
                if let Some(person) = raised.greets {
                    self.greeted.insert(person, now_us);
                }
                if let Some(due) = raised.due {
                    self.said.push(due);
                    if self.said.len() > 64 {
                        self.said.remove(0);
                    }
                }
            }
            self.changed = true;
        }
        // A person greeted over an hour ago is free to be greeted again.
        self.greeted
            .retain(|_, at| now_us.saturating_sub(*at) < HELLO_EVERY_US);
    }

    /// A hello let through and not said (refused, or its say not spoken):
    /// whom it would have greeted is forgotten, so they can be greeted.
    pub fn forget_greeting(&mut self, id: &str) {
        self.greeting.remove(id);
    }

    /// Let go of the impulse `id`, if it is raised.
    pub fn withdraw_id(&mut self, id: &str) {
        if let Some(key) = self.key_of(id) {
            self.withdraw(&key);
        }
    }

    /// Let go of the impulse held under `key` (its skill, or its skill and
    /// item), if there is one.
    pub fn withdraw(&mut self, key: &str) {
        if self.held.remove(key).is_some() {
            self.changed = true;
        }
    }

    /// Past their time: let go. Also an owed reminder Schedule no longer
    /// offers as its oldest (said another way, or cut by Schedule).
    pub fn expire(&mut self, now_us: u64, schedule: Option<&Value>) {
        let offered = schedule.and_then(Due::oldest);
        let before = self.held.len();
        self.held.retain(|_, raised| {
            raised.impulse.until_us > now_us && (raised.due.is_none() || raised.due == offered)
        });
        // Schedule moved past a reminder said: forget it.
        if let Some(offered) = &offered {
            self.said
                .retain(|due| due.store_id == offered.store_id && due.id >= offered.id);
        }
        if self.held.len() != before {
            self.changed = true;
        }
    }

    /// The impulses that are a moment, each by the key it is held under
    /// (its skill), with its id: the program lets one go when its trigger
    /// no longer holds.
    pub fn moments(&self) -> Vec<(String, String)> {
        self.held
            .iter()
            .filter(|(_, raised)| raised.impulse.kind == Kind::Moment)
            .map(|(key, raised)| (key.clone(), raised.impulse.id.clone()))
            .collect()
    }

    /// The run held under `key`, to ask the engine whether it still holds.
    pub fn run_of(&self, key: &str) -> Option<&Run> {
        self.held.get(key).and_then(|raised| raised.run.as_ref())
    }

    /// The message to publish now, if it is time: at a change, and each
    /// second while any is raised (one empty message when the last goes).
    pub fn due_message(&mut self, now_us: u64) -> Option<Value> {
        let renew = !self.held.is_empty()
            && self
                .told_us
                .is_none_or(|told| now_us.saturating_sub(told) >= RENEW_US);
        if !(self.changed || renew) {
            return None;
        }
        self.changed = false;
        self.told_us = Some(now_us);
        Some(self.message())
    }

    pub fn message(&self) -> Value {
        let mut impulses: Vec<&Impulse> =
            self.held.values().map(|raised| &raised.impulse).collect();
        impulses.sort_by_key(|impulse| impulse.since_us);
        json!({ "impulses": impulses })
    }

    /// The key the impulse `id` is held under.
    fn key_of(&self, id: &str) -> Option<String> {
        self.held
            .iter()
            .find(|(_, raised)| raised.impulse.id == id)
            .map(|(key, _)| key.clone())
    }
}

/// The key an impulse is held under: its skill, so a skill's newer impulse
/// takes the place of its last; and for an item's run (`trigger.each`, one
/// task's news) its skill and item, so one item's never takes another's place.
fn held_key(run: &Run) -> String {
    match &run.from {
        Some((_, Some(item))) => format!("{}#{item}", run.skill),
        _ => run.skill.clone(),
    }
}

/// Why `skills/run` asked for an impulse's plain way is refused, if it is:
/// only an owed impulse, or a moment that has a plain way (the hello,
/// contract 0.8), has one; never the lamp's own.
pub fn plain_refused(kind: Kind, plain: bool, asked_plain: bool) -> Option<&'static str> {
    (asked_plain && (!plain || kind == Kind::Own)).then_some("no_plain_words")
}

/// Whether `skill`'s impulse is a hello (once an hour to each person).
fn skill_greets(skill: &str) -> bool {
    skill == WELCOME_BACK
}

/// What ended a run before all of it was made, as `robot/outcome` tells it: `dropped` when nothing
/// of it began, `cut` when some had, `failed` when it couldn't go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCut {
    pub went: Went,
    pub why: String,
    pub by: Option<String>,
}

/// What a run's steps came to, as facts: each is told where it is known, and none is read back out
/// of the words the journal has. The default is a run with every step done and no say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunWent {
    /// What ended the run before all of it was made.
    pub cut: Option<RunCut>,
    /// Each step that wasn't done.
    pub undone: Vec<Undone>,
    /// Whether any of it was made: its line begun, a light shown, a clip played.
    pub begun: bool,
    /// Of a run with a say, whether it was spoken to its end.
    pub spoken: Option<bool>,
}

impl RunWent {
    /// A run that was never made.
    pub fn not_made(why: &str) -> Self {
        Self::over(Went::Dropped, why, None)
    }

    /// A run that ended so, with no steps of its own to tell of.
    pub fn over(went: Went, why: &str, by: Option<&str>) -> Self {
        Self {
            cut: Some(RunCut {
                went,
                why: why.to_owned(),
                by: by.map(str::to_owned),
            }),
            ..Self::default()
        }
    }

    /// The same, of a run that hides itself: which move it made is the skill's own.
    pub fn hidden(mut self) -> Self {
        for step in &mut self.undone {
            step.what = step.what.split('.').next().unwrap_or_default().to_owned();
        }
        self
    }

    /// The end of a run told in words alone: a linked service's read or write, an add-on's
    /// proposal ([`outcome_of_run`]).
    pub fn of_words(words: &str) -> Self {
        let cut = match outcome_of_run(words) {
            ("did", _) => None,
            (went, why) => Some(RunCut {
                went: if went == "failed" {
                    Went::Failed
                } else {
                    Went::Dropped
                },
                why: why.unwrap_or_else(|| "not_known".to_owned()),
                by: None,
            }),
        };
        Self {
            cut,
            ..Self::default()
        }
    }

    /// The whole run's end, with why and by whom, for `robot/outcome`. What cut the run is its end.
    /// Else a run whose say wasn't spoken ends as that say did, and one of which nothing was made
    /// ends as its first step did. Any other run is done, and [`RunWent::undone`] says what of it
    /// wasn't.
    pub fn ended(&self) -> (Went, Option<&str>, Option<&str>) {
        if let Some(cut) = &self.cut {
            // `dropped` says of a run that none of it was made.
            let went = match cut.went {
                Went::Dropped if self.begun => Went::Cut,
                went => went,
            };
            return (went, Some(&cut.why), cut.by.as_deref());
        }
        let step = match self.spoken {
            Some(false) => self
                .undone
                .iter()
                .find(|step| step.what == RobotOutcome::SAY),
            _ if !self.begun => self.undone.first(),
            _ => None,
        };
        match step {
            Some(step) => (step.outcome, Some(&step.why), step.by.as_deref()),
            None if self.spoken == Some(false) => (Went::Failed, Some("unsaid"), None),
            None => (Went::Did, None, None),
        }
    }
}

/// Why an ask's claim (contract: `{source, priority, clock_id, until_us}`,
/// today's `pai_msgs::Claim`) is refused, if it is: missing or misshapen,
/// on another host's clock, lapsed, or held past the longest a claim may
/// (30 s and the read's margin). `local_clock` is this host's boot id, if
/// known; a claim on the `host` clock is a host that knew none.
pub fn claim_refused(
    claim: &Value,
    local_clock: Option<&str>,
    now_us: u64,
) -> Option<&'static str> {
    let Ok(claim) = serde_json::from_value::<pai_msgs::Claim>(claim.clone()) else {
        return Some("no_claim");
    };
    if claim.check().is_err() {
        return Some("bad_claim");
    }
    if let Some(local) = local_clock
        && claim.clock_id != local
        && claim.clock_id != "host"
    {
        return Some("other_clock");
    }
    if claim.until_us <= now_us {
        return Some("claim_lapsed");
    }
    if claim.until_us - now_us > pai_msgs::Claim::MOST_US + pai_msgs::Claim::READ_EARLY_US {
        return Some("claim_too_long");
    }
    None
}

/// How a run told in words alone went ([`RunWent::of_words`]): `did` unless they say it was
/// refused, dropped, let go or failed.
pub fn outcome_of_run(why: &str) -> (&'static str, Option<String>) {
    let why = why.to_ascii_lowercase();
    for word in ["superseded", "refused", "dropped", "expired", "unsaid"] {
        if why.contains(word) {
            return ("dropped", Some(word.into()));
        }
    }
    for word in ["not reached", "failed", "error"] {
        if why.contains(word) {
            return ("failed", Some(word.replace(' ', "_")));
        }
    }
    ("did", None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Call, Run};

    const S: u64 = 1_000_000;

    fn due(id: u64, delivery: u64) -> Value {
        json!({"store_id": "0123456789abcdef0123456789abcdef", "revision": 3, "enabled": true,
               "ready": true, "pending": 1, "waiting_for_clock": 0,
               "oldest": {"id": id, "delivery": delivery, "due_unix_ms": 0, "late": false}})
    }

    /// A due reminder is started once per delivery; a new delivery, or the next reminder, is
    /// started; one Schedule moved past is forgotten.
    #[test]
    fn a_due_reminder_is_started_once_per_delivery() {
        let mut said = Vec::new();
        let first = Due::oldest(&due(7, 1)).unwrap();
        assert!(!said_again(&mut said, &first));
        assert!(said_again(&mut said, &first));
        assert!(!said_again(&mut said, &Due::oldest(&due(7, 2)).unwrap()));
        assert!(!said_again(&mut said, &Due::oldest(&due(8, 1)).unwrap()));
        assert!(said.iter().all(|kept| kept.id >= 8), "{said:?}");
    }

    fn reminder_run() -> Run {
        Run::made(REMINDERS, vec![], vec![Call::Say("x".into())])
    }

    fn hello_run() -> Run {
        let mut run = Run::made(WELCOME_BACK, vec![], vec![Call::Say("hello".into())]);
        run.ask =
            Some(json!({"act": "hello", "skill": WELCOME_BACK, "away_min": 12, "there_s": 3}));
        run
    }

    #[test]
    fn a_due_reminder_is_owed_with_plain_words_and_no_text_of_its_own() {
        let mut impulses = Impulses::new();
        let schedule = due(7, 1);
        let id = impulses
            .raise(reminder_run(), 10 * S, Some(&schedule))
            .unwrap();
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["id"], id);
        assert_eq!(impulse["kind"], "owed");
        assert_eq!(impulse["words"], true);
        assert_eq!(impulse["plain"], true);
        assert_eq!(impulse["until_us"], 10 * S + OWED_FOR_US);
        assert_eq!(impulse["facts"]["pending"], 1);
        // Renewed each second, not between.
        assert!(impulses.due_message(10 * S + 500_000).is_none());
        assert!(impulses.due_message(11 * S).is_some());
        // The same reminder raised again keeps its impulse.
        assert_eq!(
            impulses.raise(reminder_run(), 12 * S, Some(&schedule)),
            Some(id.clone())
        );
        // Let through without its plain words, it stays until said.
        assert!(impulses.take_run(&id).is_some());
        assert!(impulses.get(&id).is_some());
        impulses.said(&id, 13 * S);
        assert!(impulses.get(&id).is_none());
        assert_eq!(impulses.due_message(13 * S).unwrap()["impulses"], json!([]));
        // Said: Schedule's same reminder raises nothing again.
        assert!(
            impulses
                .raise(reminder_run(), 14 * S, Some(&schedule))
                .is_none()
        );
        // Its next delivery (a snooze) is owed anew.
        assert!(
            impulses
                .raise(reminder_run(), 15 * S, Some(&due(7, 2)))
                .is_some()
        );
    }

    #[test]
    fn a_reminder_schedule_no_longer_offers_is_let_go() {
        let mut impulses = Impulses::new();
        let id = impulses
            .raise(reminder_run(), 10 * S, Some(&due(7, 1)))
            .unwrap();
        impulses.expire(11 * S, Some(&due(7, 1)));
        assert!(impulses.get(&id).is_some());
        impulses.expire(
            12 * S,
            Some(&json!({"store_id": "0123456789abcdef0123456789abcdef", "pending": 0})),
        );
        assert!(impulses.get(&id).is_none());
    }

    #[test]
    fn the_hello_is_a_moment_for_a_minute_with_its_facts() {
        let mut impulses = Impulses::new();
        let id = impulses.raise(hello_run(), 10 * S, None).unwrap();
        let raised = impulses.get(&id).unwrap();
        assert_eq!(raised.impulse.kind, Kind::Moment);
        assert!(
            raised.impulse.plain,
            "the hello has a plain way (contract 0.8)"
        );
        assert_eq!(raised.impulse.facts["away_min"], 12);
        assert_eq!(impulses.moments(), [(WELCOME_BACK.to_owned(), id.clone())]);
        // Its id carries the process's start, and fits a contract id.
        let tagged = Impulses::tagged("18f2a3b4c5d-1f2")
            .raise(hello_run(), S, None)
            .unwrap();
        assert_eq!(tagged, "welcome-back-18f2a3b4c5d-1f2-1");
        assert!(format!("say-{tagged}").len() <= 64);
        impulses.expire(10 * S + MOMENT_FOR_US, None);
        assert!(impulses.get(&id).is_none());
        // Let through, a moment is over.
        let id = impulses.raise(hello_run(), 100 * S, None).unwrap();
        assert!(impulses.take_run(&id).is_some());
        assert!(impulses.get(&id).is_none());
    }

    #[test]
    fn a_runs_outcome_is_did_unless_a_step_was_not_made() {
        assert_eq!(
            outcome_of_run("body.gaze: sent; gesture: played"),
            ("did", None)
        );
        assert_eq!(
            outcome_of_run("gesture: dropped (another skill holds the body)").0,
            "dropped"
        );
        assert_eq!(
            outcome_of_run("the body's socket was not reached").0,
            "failed"
        );
    }

    #[test]
    fn an_asks_claim_is_checked_before_anything_runs() {
        let claim = |clock: &str, until_us: u64| json!({"source": "policy", "priority": "skill", "clock_id": clock, "until_us": until_us});
        assert_eq!(
            claim_refused(&claim("b1", 20 * S), Some("b1"), 10 * S),
            None
        );
        assert_eq!(claim_refused(&claim("host", 20 * S), None, 10 * S), None);
        assert_eq!(
            claim_refused(&Value::Null, Some("b1"), 10 * S),
            Some("no_claim")
        );
        assert_eq!(
            claim_refused(&claim("b2", 20 * S), Some("b1"), 10 * S),
            Some("other_clock")
        );
        assert_eq!(
            claim_refused(&claim("b1", 10 * S), Some("b1"), 10 * S),
            Some("claim_lapsed")
        );
        assert_eq!(
            claim_refused(&claim("b1", 50 * S), Some("b1"), 10 * S),
            Some("claim_too_long")
        );
    }

    /// Seen drink: the lamp's own idea with words, for three minutes, what
    /// was seen its one fact, no count and no plain words.
    #[test]
    fn a_drink_seen_is_the_lamps_own_idea_with_words_for_three_minutes() {
        let mut impulses = Impulses::tagged("t1");
        let mut run = Run::made(SEEN_DRINK, vec![], vec![]);
        run.ask = Some(json!({"policy": "nudge", "skill": SEEN_DRINK}));
        let id = impulses.raise(run, 10 * S, None).unwrap();
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["id"], id);
        assert_eq!(impulse["kind"], "own");
        assert_eq!(impulse["words"], true);
        assert!(impulse.get("plain").is_none(), "{impulse}");
        assert_eq!(impulse["until_us"], 10 * S + SEEN_FOR_US);
        assert_eq!(impulse["facts"], json!({"seen": "drink"}));
        let read: pai_msgs::Impulses = serde_json::from_value(message).unwrap();
        read.check().unwrap();
        assert!(impulses.moments().is_empty());
        assert!(impulses.take_run(&id).is_some());
        assert!(impulses.get(&id).is_none());
        let late = impulses
            .raise(Run::made(SEEN_DRINK, vec![], vec![]), 100 * S, None)
            .unwrap();
        impulses.expire(100 * S + SEEN_FOR_US, None);
        assert!(impulses.get(&late).is_none());
    }

    /// Seen eat: as Seen drink, its fact `eat`.
    #[test]
    fn eating_seen_is_raised_as_a_drink_is_with_its_own_fact() {
        let mut impulses = Impulses::tagged("t1");
        let id = impulses
            .raise(Run::made(SEEN_EAT, vec![], vec![]), 10 * S, None)
            .unwrap();
        let raised = impulses.get(&id).unwrap();
        assert_eq!(raised.impulse.kind, Kind::Own);
        assert!(raised.impulse.words && !raised.impulse.plain);
        assert_eq!(raised.impulse.until_us, 10 * S + SEEN_FOR_US);
        assert_eq!(raised.impulse.facts["seen"], "eat");
        assert_eq!(seen_of(SEEN_DRINK), Some("drink"));
        assert_eq!(seen_of(SEEN_TIRED), Some("tired"));
        assert_eq!(seen_of(SEEN_CELEBRATE), Some("celebrate"));
        assert_eq!(seen_of(MUSIC_SWAY), None);
    }

    /// Seen tired's fact is the trigger that fired: its first, a yawn; its
    /// second, a stretch; `tired` with neither known.
    #[test]
    fn seen_tired_names_the_yawn_or_the_stretch_that_fired() {
        let mut impulses = Impulses::tagged("t1");
        for (from, seen) in [(Some(0), "yawn"), (Some(1), "stretch"), (None, "tired")] {
            let mut run = Run::made(SEEN_TIRED, vec![], vec![]);
            run.from = from.map(|index| (index, None));
            let id = impulses.raise(run, 10 * S, None).unwrap();
            assert_eq!(impulses.get(&id).unwrap().impulse.facts["seen"], seen);
        }
    }

    /// The four that ask their actor directly never raise, and carry their
    /// act and their claim's priority; the warning is the gate's warning.
    #[test]
    fn the_four_direct_acts_never_raise_and_carry_their_act_and_priority() {
        for skill in [LAUGH_GLANCE, WATCH_YOU_LEAVE, LIGHT_OUT, SMOKY_AIR] {
            assert!(direct(skill).is_some(), "{skill}");
            assert!(!raises(skill), "{skill}");
        }
        assert_eq!(direct(MUSIC_SWAY), None);
        assert_eq!(direct(REMINDERS), None);
        let watch = direct(WATCH_YOU_LEAVE).unwrap();
        assert_eq!((watch.what, watch.priority), ("move", "skill"));
        assert_eq!(direct(LAUGH_GLANCE).unwrap().what, "look");
        assert_eq!(direct(LIGHT_OUT).unwrap().what, "light");
        let smoke = direct(SMOKY_AIR).unwrap();
        assert_eq!((smoke.what, smoke.priority), ("say", "safety"));
        assert!(smoke.words && smoke.warning);
        // The gate's own list of warnings names the same one (#11902).
        assert!(crate::gate::WARNINGS.contains(&SMOKY_AIR));
    }

    /// A held or doubled direct act's outcome is the contract's, its id (the
    /// longest skill's, with a start tag and a count) as ask and cause.
    #[test]
    fn a_direct_act_not_made_is_told_in_the_contracts_shape() {
        let id = format!("{WATCH_YOU_LEAVE}-18f2a3b4c5d-1f2-4294967295");
        let held = dropped_outcome(&id, "move", "gate_holds", Some("pai-gate"), 5);
        assert_eq!(held.check(), Ok(()));
        assert_eq!(held.cause.as_deref(), Some(id.as_str()));
        assert_eq!(held.outcome, pai_msgs::Went::Dropped);
        let doubled = dropped_outcome(&id, "move", "under_way", None, 5);
        assert_eq!(doubled.check(), Ok(()));
    }

    #[test]
    fn a_runs_end_is_told_from_its_steps_as_facts() {
        let undone = |what: &str, outcome: Went, why: &str| Undone {
            what: what.into(),
            outcome,
            why: why.into(),
            by: None,
        };
        let light = undone("light", Went::Failed, "not_reached");
        // A run that hides itself names the verb alone.
        let hid = RunWent {
            undone: vec![undone("move.dance_chill", Went::Cut, "stop"), light.clone()],
            ..RunWent::default()
        };
        let named = hid.hidden().undone;
        assert_eq!((&*named[0].what, &*named[1].what), ("move", "light"));
        let cases = [
            // Every step done, with a say and without.
            (
                RunWent {
                    spoken: Some(true),
                    begun: true,
                    ..RunWent::default()
                },
                "did",
                None,
            ),
            (RunWent::default(), "did", None),
            // Danced, without the light: done, and the light is told as undone.
            (
                RunWent {
                    undone: vec![light.clone()],
                    begun: true,
                    ..RunWent::default()
                },
                "did",
                None,
            ),
            // Nothing of it was made.
            (
                RunWent {
                    undone: vec![light.clone()],
                    ..RunWent::default()
                },
                "failed",
                Some("not_reached"),
            ),
            // A say that wasn't spoken is the run's end, whatever else was made.
            (
                RunWent {
                    undone: vec![light, undone("say", Went::Cut, "user_interrupted")],
                    begun: true,
                    spoken: Some(false),
                    ..RunWent::default()
                },
                "cut",
                Some("user_interrupted"),
            ),
            (
                RunWent {
                    spoken: Some(false),
                    ..RunWent::default()
                },
                "failed",
                Some("unsaid"),
            ),
            (RunWent::not_made("refused"), "dropped", Some("refused")),
            (
                RunWent {
                    begun: true,
                    ..RunWent::not_made("hand")
                },
                "cut",
                Some("hand"),
            ),
            // A linked service's end is still told in words.
            (
                RunWent::of_words("read: refused, not yours"),
                "dropped",
                Some("refused"),
            ),
            (RunWent::of_words("read: 3 mails"), "did", None),
        ];
        for (n, (went, outcome, why)) in cases.into_iter().enumerate() {
            let (told, code, _) = went.ended();
            assert_eq!((json!(told), code), (json!(outcome), why), "case {n}");
        }
    }

    #[test]
    fn the_hello_goes_once_an_hour_to_a_person() {
        let mut impulses = Impulses::new();
        let ana = Some("p-0123456789abcdef".to_owned());
        let id = impulses
            .raise_for(hello_run(), 10 * S, None, ana.clone())
            .unwrap();
        assert!(impulses.take_run(&id).is_some());
        impulses.said(&id, 12 * S);
        // Within the hour: no hello for the same person, one for another.
        assert!(
            impulses
                .raise_for(hello_run(), 600 * S, None, ana.clone())
                .is_none()
        );
        assert!(
            impulses
                .raise_for(
                    hello_run(),
                    600 * S,
                    None,
                    Some("p-fedcba9876543210".into())
                )
                .is_some()
        );
        // An hour on, again.
        assert!(
            impulses
                .raise_for(hello_run(), 12 * S + HELLO_EVERY_US, None, ana)
                .is_some()
        );
    }

    #[test]
    fn the_hello_has_a_plain_way_and_the_door_takes_it() {
        let mut impulses = Impulses::new();
        let id = impulses.raise(hello_run(), 10 * S, None).unwrap();
        let raised = impulses.get(&id).unwrap();
        assert!(raised.impulse.plain);
        assert_eq!(
            plain_refused(raised.impulse.kind, raised.impulse.plain, true),
            None
        );
        assert_eq!(plain_refused(Kind::Owed, true, true), None);
        assert_eq!(plain_refused(Kind::Own, true, true), Some("no_plain_words"));
        assert_eq!(
            plain_refused(Kind::Moment, false, true),
            Some("no_plain_words")
        );
        assert_eq!(plain_refused(Kind::Moment, false, false), None);
        // The topic still reads as the contract's (0.8: a plain moment).
        let read: pai_msgs::Impulses = serde_json::from_value(impulses.message()).unwrap();
        read.check().unwrap();
    }

    #[test]
    fn a_hello_to_a_face_not_known_goes_once_an_hour_too() {
        let mut impulses = Impulses::new();
        let id = impulses.raise_for(hello_run(), 10 * S, None, None).unwrap();
        assert!(impulses.take_run(&id).is_some());
        impulses.said(&id, 12 * S);
        // Another face not known within the hour: no hello.
        assert!(
            impulses
                .raise_for(hello_run(), 600 * S, None, None)
                .is_none()
        );
        // A person the memory knows is still greeted.
        assert!(
            impulses
                .raise_for(
                    hello_run(),
                    600 * S,
                    None,
                    Some("p-0123456789abcdef".into())
                )
                .is_some()
        );
        // An hour on, a face not known is greeted again.
        let mut impulses = Impulses::new();
        let id = impulses.raise_for(hello_run(), 10 * S, None, None).unwrap();
        assert!(impulses.take_run(&id).is_some());
        impulses.said(&id, 12 * S);
        assert!(
            impulses
                .raise_for(hello_run(), 12 * S + HELLO_EVERY_US, None, None)
                .is_some()
        );
    }

    #[test]
    fn a_hello_not_said_greets_nobody() {
        let mut impulses = Impulses::new();
        let ana = Some("p-0123456789abcdef".to_owned());
        let id = impulses
            .raise_for(hello_run(), 10 * S, None, ana.clone())
            .unwrap();
        assert!(impulses.take_run(&id).is_some());
        impulses.forget_greeting(&id);
        impulses.said(&id, 12 * S);
        assert!(impulses.raise_for(hello_run(), 20 * S, None, ana).is_some());
    }

    #[test]
    fn only_the_skills_moved_to_impulses_raise() {
        assert!(raises("reminders"));
        assert!(raises("welcome-back"));
        assert!(raises("music-sway"));
        assert!(raises("seen-drink"));
        assert!(raises("seen-eat"));
        assert!(raises("seen-tired"));
        assert!(raises("seen-celebrate"));
        assert!(!raises("light-out"));
        assert!(!raises("stretch-break"));
        assert!(!raises("watch-you-leave"));
    }

    /// Music sway: the lamp's own idea, with no words and no plain words,
    /// for a minute; let through once, then over.
    #[test]
    fn the_sway_is_the_lamps_own_idea_with_no_words_for_a_minute() {
        let mut impulses = Impulses::tagged("t1");
        let sway = || Run::made(MUSIC_SWAY, vec![], vec![]);
        let id = impulses.raise(sway(), 10 * S, None).unwrap();
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["id"], id);
        assert_eq!(impulse["skill"], MUSIC_SWAY);
        assert_eq!(impulse["kind"], "own");
        assert_eq!(impulse["words"], false);
        assert!(impulse.get("plain").is_none(), "{impulse}");
        assert_eq!(impulse["until_us"], 10 * S + SWAY_FOR_US);
        assert_eq!(impulse["facts"], json!({}));
        let read: pai_msgs::Impulses = serde_json::from_value(message).unwrap();
        read.check().unwrap();
        // Not a moment: the program doesn't withdraw it as the hello's is.
        assert!(impulses.moments().is_empty());
        // Raised again, it takes the place of the last.
        let again = impulses.raise(sway(), 11 * S, None).unwrap();
        assert_ne!(again, id);
        assert!(impulses.get(&id).is_none());
        // Let through once, it is over.
        assert!(impulses.take_run(&again).is_some());
        assert!(impulses.get(&again).is_none());
        // Never let through, it lapses after its minute.
        let late = impulses.raise(sway(), 100 * S, None).unwrap();
        impulses.expire(100 * S + SWAY_FOR_US, None);
        assert!(impulses.get(&late).is_none());
    }

    fn words(exact: bool, expires_ms: u64) -> Call {
        Call::Words(crate::Words {
            words: "Mm, that's nice.".into(),
            exact,
            priority: 8,
            expires_ms,
            question: false,
            may_end_unsaid: false,
            count: None,
        })
    }

    /// A skill's own run, as its trigger makes it: its question for the
    /// choice, `act` as `question()` names a nudge.
    fn nudge(skill: &str, calls: Vec<Call>) -> Run {
        let mut run = Run::made(skill, vec![], calls);
        run.ask = Some(json!({"skill": skill, "act": "unprompted"}));
        run.from = Some((0, None));
        run
    }

    #[test]
    fn what_a_run_would_say_is_none_a_note_or_the_skills_own_words() {
        assert_eq!(speech(&[]), Speech::None);
        assert_eq!(speech(&[Call::Look]), Speech::None);
        assert_eq!(speech(&[Call::Say("sit back".into())]), Speech::Note);
        assert_eq!(speech(&[words(false, 60_000)]), Speech::Note);
        assert_eq!(speech(&[words(true, 3_000)]), Speech::Own);
        assert_eq!(
            speech(&[Call::SayFrom(crate::Source::Tasks, None)]),
            Speech::Own
        );
        // The skill's own words over a note.
        assert_eq!(
            speech(&[Call::Say("a note".into()), words(true, 3_000)]),
            Speech::Own
        );
        assert_eq!(words_expire_us(&[words(true, 3_000)]), Some(3_000_000));
        assert_eq!(words_expire_us(&[Call::Say("x".into())]), None);
    }

    /// Sit back and the other nudges (the PM's 11:49 on #11876): raised, never
    /// run on their own. A note is the lamp's own idea with words, for the
    /// mind to word; no plain way, three minutes.
    #[test]
    fn a_nudge_with_a_note_is_the_lamps_own_idea_with_words_for_three_minutes() {
        let mut impulses = Impulses::tagged("t1");
        let run = nudge("sit-back", vec![Call::Look, Call::Say("sit back".into())]);
        let id = impulses.raise(run, 10 * S, None).unwrap();
        assert!(id.starts_with("sit-back-t1-"), "{id}");
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["kind"], "own");
        assert_eq!(impulse["words"], true);
        assert!(impulse.get("plain").is_none(), "{impulse}");
        assert_eq!(impulse["until_us"], 10 * S + OWN_FOR_US);
        assert_eq!(impulse["facts"], json!({}));
        let read: pai_msgs::Impulses = serde_json::from_value(message).unwrap();
        read.check().unwrap();
        assert!(impulses.moments().is_empty());
        // Let through once, it is over; never let through, it lapses.
        assert!(impulses.take_run(&id).is_some());
        let late = impulses
            .raise(
                nudge("sit-back", vec![Call::Say("sit back".into())]),
                100 * S,
                None,
            )
            .unwrap();
        impulses.expire(100 * S + OWN_FOR_US, None);
        assert!(impulses.get(&late).is_none());
    }

    #[test]
    fn a_nudge_with_no_words_is_the_lamps_own_idea_without_words() {
        let mut impulses = Impulses::tagged("t1");
        impulses
            .raise(nudge("feelings", vec![Call::Look]), 10 * S, None)
            .unwrap();
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["kind"], "own");
        assert_eq!(impulse["words"], false);
        assert!(impulse.get("plain").is_none(), "{impulse}");
    }

    /// Words only the skill has (Head pat's exact lines, Task news from
    /// Tasks): owed, with a plain way, so the mind never words them and the
    /// choice runs the skill plain. It lives as long as its words would.
    #[test]
    fn the_skills_own_words_are_owed_with_a_plain_way_for_as_long_as_they_wait() {
        let mut impulses = Impulses::tagged("t1");
        let pat = impulses
            .raise(nudge("head-pat", vec![words(true, 3_000)]), 10 * S, None)
            .unwrap();
        let message = impulses.due_message(10 * S).unwrap();
        let impulse = &message["impulses"][0];
        assert_eq!(impulse["kind"], "owed");
        assert_eq!(impulse["words"], true);
        assert_eq!(impulse["plain"], true);
        assert_eq!(impulse["until_us"], 10 * S + 3 * S);
        let read: pai_msgs::Impulses = serde_json::from_value(message).unwrap();
        read.check().unwrap();
        // Owed: it stays raised until said, and its plain way is taken.
        assert!(plain_refused(Kind::Owed, true, true).is_none());
        impulses.said(&pat, 11 * S);
        assert!(impulses.get(&pat).is_none());
        // Words kept by a source, no `expires`: as long as Schedule's.
        let news = impulses
            .raise(
                nudge("task-news", vec![Call::SayFrom(crate::Source::Tasks, None)]),
                20 * S,
                None,
            )
            .unwrap();
        assert_eq!(
            impulses.get(&news).unwrap().impulse.until_us,
            20 * S + OWED_FOR_US
        );
    }

    #[test]
    fn the_topic_is_the_contracts_impulses() {
        let mut impulses = Impulses::tagged("t1");
        impulses.raise(reminder_run(), 10 * S, Some(&due(7, 1)));
        impulses.raise(hello_run(), 11 * S, None);
        let message = impulses.message();
        let read: pai_msgs::Impulses = serde_json::from_value(message).unwrap();
        read.check().unwrap();
        assert_eq!(read.impulses.len(), 2);
        assert_eq!(TYPE, pai_msgs::Impulses::TYPE);
    }
}
