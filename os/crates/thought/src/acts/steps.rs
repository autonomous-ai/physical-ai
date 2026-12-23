//! The stream's acts carried out (the Dec 22 design, piece 3; contract
//! 0.33, `thought/step`). Each step of `pai-thought` ends in a list of
//! actions, and the choice asks each actor for its own:
//!
//! - `body`: a named move, `body/move`.
//! - `light`: a light that lapses, `light/request`.
//! - `skill`: `skills/run`, as a function with its arguments.
//! - `talk`: what to say, never the words. `pai-mind` words every line, so
//!   the lamp has one voice: it is asked on `mind/moment`'s `talk`. One that
//!   answers a person's line goes only when `pai-call` said that line was for
//!   the lamp.
//! - `task`: passed over for now, until a task's prepare and confirm with
//!   `pai-tasks` are agreed.
//! - `note` and `intention`: not the choice's. Memory reads the step's notes,
//!   and the stream keeps its intentions in its own history.
//!
//! **One at a time for each of the head, the light and the voice.** An act on
//! an output still under way, until its outcome or its claim's end, passes
//! the new one over: the stream steps again in seconds and asks again if it
//! still wants it. **A step's own moves follow one another** ("lean, then
//! look"): a later move of the step that is moving waits, in the step's
//! order, and goes once the move before it ended, after a short pause that is
//! a little different each time ([`PAUSES_US`]), as a person's second move
//! comes a beat after the first and never on a metronome. **The head rests**
//! after a move the stream asked ([`MOVE_REST_US`]), unless a step answers a
//! person. The gate is weighed again as each goes; a newer step with moves
//! of its own replaces what still waits. **Every gate kept.** Each act is the lamp's own
//! (`ActFor::Own`), so a `gate/hold` of its output holds it, an unheard or
//! stale gate holds them all, a skill included, and words wait while
//! `gate/senses` is shut. The world view's holds and a person's kept rules
//! hold them as they hold the lamp's own impulses. This module only decides:
//! the bus is [`super::Carrier`]'s.
use pai_msgs::{ActFor, ActionKind, GateHold, Output, StepAction, ThoughtStep, Went};
use serde_json::{Map, Value};

/// How long an act holds its output with no outcome: its claim's length. An
/// outcome is an event and may be lost.
pub const HOLDS_US: u64 = 10_000_000;
/// The pause between a move's end and the next move of its step, taken in
/// turn: a beat, a little different from one time to the next.
pub const PAUSES_US: [u64; 4] = [180_000, 260_000, 220_000, 320_000];
/// The most acts one step may ask: a step that asks more is the model
/// running on, and the rest are passed over.
pub const MOST_ACTS: usize = 6;
/// How long the head rests after a move the stream asked, before a step's
/// move of its own goes (passed over as `resting`). A step that answers a
/// person (a `talk` with `answers`, that line for the lamp) moves at once, and
/// a step's later moves follow as ever. The stream steps every few seconds,
/// and with one thought a second a move at each would read as a fidget, not
/// as a lamp moving when it means something (Peter-actor's c7974002730 and
/// the PM's 06:36 item 2 on #12464; CLAUDE.md rule 8). 20 s is a choice, not
/// a measure.
pub const MOVE_REST_US: u64 = 20_000_000;

/// A kind's name, as the step writes it and the journal says it.
fn kind_name(kind: ActionKind) -> &'static str {
    match kind {
        ActionKind::Body => "body",
        ActionKind::Light => "light",
        ActionKind::Skill => "skill",
        ActionKind::Talk => "talk",
        ActionKind::Task => "task",
        ActionKind::Note => "note",
        ActionKind::Intention => "intention",
    }
}

/// An action's settings as one object, as its actor's ask takes them.
fn args_of(action: &StepAction) -> Value {
    Value::Object(action.args.clone().into_iter().collect())
}

/// An ask for one actor, with its id (`<step>-<n>`) and its cause (the step).
#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    Move {
        id: String,
        cause: String,
        name: String,
    },
    /// `back`: the step's `settle`, the light given back to what the
    /// ring shows by itself (its claim asked again, already lapsed).
    Light {
        id: String,
        cause: String,
        light: Map<String, Value>,
        back: bool,
    },
    Skill {
        id: String,
        cause: String,
        skill: String,
        args: Value,
    },
    Talk {
        id: String,
        cause: String,
        what: String,
        /// The person's line it answers (the action's `answers`), if any.
        answers: Option<String>,
    },
    Task {
        id: String,
        cause: String,
        what: String,
        args: Value,
    },
}

impl Ask {
    /// The ask's own id, which its outcome names.
    pub fn id(&self) -> &str {
        match self {
            Self::Move { id, .. }
            | Self::Light { id, .. }
            | Self::Skill { id, .. }
            | Self::Talk { id, .. }
            | Self::Task { id, .. } => id,
        }
    }
}

/// What became of one action.
#[derive(Clone, Debug, PartialEq)]
pub enum Taken {
    /// Asked of its actor.
    Asked(Ask),
    /// A later move of the step that is moving: it follows the one before
    /// ([`Steps::due`]).
    Follows { kind: String },
    /// Passed over, with a short code: `busy`, `held`, `shut`, `world_holds`,
    /// `kept_rule`, `not_for_lamp`, `not_ours`, `unknown_move`, `empty`, `too_long` or
    /// `too_many`.
    Passed { kind: String, why: &'static str },
}

/// What holds the lamp's own acts, as the impulse path reads it
/// (`pai-choice`'s `decide`, retired): the gate, the world view's holds and the people's kept
/// rules. A step's acts are all the lamp's own, so each holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gate {
    /// `gate/senses`' `open`, `gate/hold`: `None` is unheard or stale, which
    /// holds every act.
    pub senses_open: Option<bool>,
    pub hold: Option<GateHold>,
    /// `world/state`'s `hold[]` scopes (with the voice's mute and the slide
    /// as a hold on speaking).
    pub world_holds: Vec<String>,
    /// A person's kept rule holds the lamp speaking first now
    /// (`memory/rules`): a step's talk that answers nobody, and its skill.
    pub rule_holds_own: bool,
}

/// The output an act takes, if it takes one of the three.
fn output_of(kind: &str) -> Option<Output> {
    match kind {
        "body" => Some(Output::Move),
        "light" => Some(Output::Light),
        "talk" => Some(Output::Speak),
        _ => None,
    }
}

/// The acts under way, one at most for each output.
#[derive(Clone, Debug, Default)]
pub struct Steps {
    under_way: Vec<(Output, String, u64)>,
    last_step: Option<String>,
    /// The colour and level last asked: `dim` and `lift` go from it.
    shown: Option<(String, u8)>,
    /// The side the last glance went to: the next goes the other way.
    glanced_left: bool,
    /// The moving step's later moves, in its order ([`Steps::due`]).
    following: std::collections::VecDeque<Ask>,
    /// When the next of them goes: set once the head is free.
    follow_at: Option<u64>,
    /// Pauses taken, for the next of [`PAUSES_US`].
    paused: usize,
    /// When the stream last asked the head for a move ([`MOVE_REST_US`]).
    moved_at: Option<u64>,
    /// That move's ask, and the rest before it: a move refused or dropped
    /// never moved the head, so it gives the rest before it back.
    last_move: Option<(String, Option<u64>)>,
}

/// Whether the gate or the world view's holds hold the lamp's own move now.
/// A person's kept rules don't: they hold only what makes the lamp speak on
/// its own, and a move is how it asks politely (the PM's 02:04 ruling 1 on
/// #11876, which #12395 builds for a step's first act).
fn move_held(gate: &Gate) -> bool {
    let held = match (&gate.hold, gate.senses_open) {
        (Some(hold), Some(_)) => hold.holds(ActFor::Own, Output::Move),
        _ => true,
    };
    let world = GateHold {
        scopes: gate.world_holds.clone(),
        why: None,
    };
    held || world.holds(ActFor::Own, Output::Move)
}

impl Steps {
    pub fn new() -> Self {
        Self::default()
    }

    /// An act ended (`robot/outcome` names its ask, and how it `went`): its
    /// output is free. A move that didn't end done (a person's stop cut it,
    /// its holder dropped it, it failed) ends its step's plan: the moves
    /// still waiting after it are passed over, so the lamp never carries on
    /// with a lean's look after being told to stop. Returns how many.
    pub fn outcome(&mut self, ask: &str, went: &Went) -> usize {
        let moved = self
            .under_way
            .iter()
            .any(|(output, id, _)| *output == Output::Move && id == ask);
        self.under_way.retain(|(_, id, _)| id != ask);
        if matches!(went, Went::Dropped)
            && let Some((id, before)) = &self.last_move
            && id == ask
        {
            self.moved_at = *before;
            self.last_move = None;
        }
        if !moved || matches!(went, Went::Did) {
            return 0;
        }
        self.follow_at = None;
        let passed = self.following.len();
        self.following.clear();
        passed
    }

    /// The next move of the moving step, if one is due at `now_us`: the head
    /// free, and the pause after the move before it over. Weighed against
    /// `gate` as it goes: held, what still waits is passed over.
    pub fn due(&mut self, gate: &Gate, now_us: u64) -> Option<Ask> {
        if self.following.is_empty() || !self.free(Output::Move, now_us) {
            self.follow_at = None;
            return None;
        }
        let at = *self.follow_at.get_or_insert_with(|| {
            let pause = PAUSES_US[self.paused % PAUSES_US.len()];
            self.paused = self.paused.wrapping_add(1);
            now_us.saturating_add(pause)
        });
        if now_us < at {
            return None;
        }
        self.follow_at = None;
        if move_held(gate) {
            self.following.clear();
            return None;
        }
        let ask = self.following.pop_front()?;
        self.under_way.push((
            Output::Move,
            ask.id().to_owned(),
            now_us.saturating_add(HOLDS_US),
        ));
        self.last_move = Some((ask.id().to_owned(), self.moved_at));
        self.moved_at = Some(now_us);
        Some(ask)
    }

    /// Whether the head is moving for step `id`, or one of its moves waits.
    fn moving_for(&self, id: &str) -> bool {
        let prefix = format!("{id}-");
        self.under_way
            .iter()
            .any(|(output, ask, _)| *output == Output::Move && ask.starts_with(&prefix))
            || self
                .following
                .iter()
                .any(|ask| ask.id().starts_with(&prefix))
    }

    /// Whether `output` is free at `now_us`: no act under way, or its hold lapsed.
    fn free(&mut self, output: Output, now_us: u64) -> bool {
        self.under_way.retain(|(_, _, until)| *until > now_us);
        !self.under_way.iter().any(|(taken, _, _)| *taken == output)
    }

    /// One step at `now_us`, under `gate`. `for_lamp` says whether a line was
    /// for the lamp (`pai-call`'s verdict, by the line's id): a `talk` that
    /// answers a person's line (its `answers`) goes only then. A step
    /// already taken (the stream says it again) asks nothing.
    pub fn step(
        &mut self,
        step: &ThoughtStep,
        gate: &Gate,
        for_lamp: &dyn Fn(&str) -> bool,
        now_us: u64,
    ) -> Vec<Taken> {
        if self.last_step.as_deref() == Some(step.id.as_str()) {
            return Vec::new();
        }
        self.last_step = Some(step.id.clone());
        // A step answering a person, a line said to the lamp, may move at
        // once; any other rests the head after the stream's last move.
        let answering = step.actions.iter().any(|action| {
            action.kind == ActionKind::Talk && action.answers.as_deref().is_some_and(for_lamp)
        });
        let resting = !answering
            && self
                .moved_at
                .is_some_and(|at| now_us < at.saturating_add(MOVE_REST_US));
        // A newer step with moves of its own replaces the moves still
        // waiting: the stream's newest wish for the head wins. One whose
        // moves rest doesn't: it would pass the head's plan over for nothing.
        if !resting
            && step
                .actions
                .iter()
                .any(|action| action.kind == ActionKind::Body)
        {
            self.following.clear();
            self.follow_at = None;
        }
        let mut taken = Vec::new();
        for (n, action) in step.actions.iter().enumerate() {
            let kind = kind_name(action.kind);
            let passed = |why| Taken::Passed {
                kind: kind.to_owned(),
                why,
            };
            if n >= MOST_ACTS {
                taken.push(passed("too_many"));
                continue;
            }
            if matches!(kind, "note" | "intention") {
                taken.push(passed("not_ours"));
                continue;
            }
            // A body action names one of the stream's words, or one of the
            // body's own names; anything else is passed over here, never
            // asked of the body to be refused.
            let body = match kind {
                "body" => match body_word(&action.what) {
                    Some(word) => Some(word),
                    None if action.what.trim().is_empty() => {
                        taken.push(passed("empty"));
                        continue;
                    }
                    None => {
                        taken.push(passed("unknown_move"));
                        continue;
                    }
                },
                _ => None,
            };
            let output = output_of(kind);
            // What a hold judges the act by: a skill or a task is held as a
            // move is, as the impulse path holds one without words, and its
            // own words, light and moves meet their actors' gates as well.
            let judged = output.unwrap_or(Output::Move);
            // The gate unheard or stale holds everything the lamp starts by
            // itself, a skill too; so do its `own` and `all` scopes.
            let held = match (&gate.hold, gate.senses_open) {
                (Some(hold), Some(_)) => hold.holds(ActFor::Own, judged),
                _ => true,
            };
            if held {
                taken.push(passed("held"));
                continue;
            }
            if output == Some(Output::Speak) && gate.senses_open != Some(true) {
                taken.push(passed("shut"));
                continue;
            }
            let world = GateHold {
                scopes: gate.world_holds.clone(),
                why: None,
            };
            if world.holds(ActFor::Own, judged) {
                taken.push(passed("world_holds"));
                continue;
            }
            // The people's kept rules are about the lamp speaking first: they
            // hold a talk that answers nobody and a skill, which may speak.
            // A nod, a light and a talk answering a line said to the lamp
            // go, as a person would still look up and answer.
            let speaks_first = kind == "skill" || (kind == "talk" && action.answers.is_none());
            if gate.rule_holds_own && speaks_first {
                taken.push(passed("kept_rule"));
                continue;
            }
            if kind == "talk"
                && let Some(line) = &action.answers
                && !for_lamp(line)
            {
                taken.push(passed("not_for_lamp"));
                continue;
            }
            if let Some(output) = output
                && !self.free(output, now_us)
            {
                let what = action.what.trim();
                if output == Output::Move
                    && !what.is_empty()
                    && self.moving_for(&step.id)
                    && self.following.len() < MOST_ACTS
                {
                    let name = self.move_of(body.as_deref().unwrap_or(what));
                    self.following.push_back(Ask::Move {
                        id: format!("{}-{n}", step.id),
                        cause: step.id.clone(),
                        name,
                    });
                    taken.push(Taken::Follows {
                        kind: kind.to_owned(),
                    });
                    continue;
                }
                taken.push(passed("busy"));
                continue;
            }
            if output == Some(Output::Move) && resting && !self.moving_for(&step.id) {
                taken.push(passed("resting"));
                continue;
            }
            let id = format!("{}-{n}", step.id);
            let cause = step.id.clone();
            let what = action.what.trim();
            let ask = match kind {
                "body" if !what.is_empty() => Some(Ask::Move {
                    id,
                    cause,
                    name: self.move_of(body.as_deref().unwrap_or(what)),
                }),
                "light" => self.light_of(action).map(|(light, back)| Ask::Light {
                    id,
                    cause,
                    light,
                    back,
                }),
                "skill" if !what.is_empty() => Some(Ask::Skill {
                    id,
                    cause,
                    skill: what.to_owned(),
                    args: args_of(action),
                }),
                "talk" if !what.is_empty() => {
                    if what.len() > pai_msgs::MindTalk::WHAT_MOST {
                        taken.push(passed("too_long"));
                        continue;
                    }
                    Some(Ask::Talk {
                        id,
                        cause,
                        what: what.to_owned(),
                        answers: action.answers.clone(),
                    })
                }
                "task" if !what.is_empty() => Some(Ask::Task {
                    id,
                    cause,
                    what: what.to_owned(),
                    args: args_of(action),
                }),
                _ => {
                    taken.push(passed("empty"));
                    continue;
                }
            };
            let Some(ask) = ask else {
                taken.push(passed("empty"));
                continue;
            };
            if let Some(output) = output {
                self.under_way
                    .push((output, ask.id().to_owned(), now_us.saturating_add(HOLDS_US)));
            }
            if output == Some(Output::Move) {
                self.last_move = Some((ask.id().to_owned(), self.moved_at));
                self.moved_at = Some(now_us);
            }
            taken.push(Taken::Asked(ask));
        }
        taken
    }
}

/// The stream's body words, as `record.md` offers them, the longest first.
pub const BODY_WORDS: [&str; 5] = ["turn away", "glance", "lean", "look", "nod"];

/// A body action's word: one of [`BODY_WORDS`] as the action begins ("glance
/// at the door" is `glance`), or one of the body's own names
/// ([`pai_msgs::BodyMoveRequest::NAMED`]) exactly. None for anything else.
/// It reads the stream's own vocabulary at the head of `what`, never the
/// meaning of the rest.
fn body_word(what: &str) -> Option<String> {
    let what = what.trim().to_ascii_lowercase();
    let what = what.trim_end_matches(|c: char| c.is_ascii_punctuation());
    // One of the body's own names, written with spaces or not ("look down"
    // is `look_down`).
    let named = what.replace(' ', "_");
    if pai_msgs::BodyMoveRequest::NAMED.contains(&named.as_str()) {
        return Some(named);
    }
    let what = what.replace('_', " ");
    let (word, rest) = BODY_WORDS.iter().find_map(|word| {
        let rest = what.strip_prefix(*word)?;
        (rest.is_empty() || rest.starts_with(|c: char| !c.is_ascii_alphanumeric()))
            .then_some((*word, rest.trim_start()))
    })?;
    // `look` turns the head to the face in view. So it is taken bare or as
    // "look at …", and any other aim after it ("look away", "look out of the
    // window") is passed over: the head would go the opposite way.
    if word == "look" && !(rest.is_empty() || rest == "at" || rest.starts_with("at ")) {
        return None;
    }
    Some(word.to_owned())
}

/// The level a light takes when the step names only its colour.
pub const LEVEL: u8 = 3;

impl Steps {
    /// A step's body word as a move `body/move` plays by name (the stream's
    /// words, `robots/lamp/thought/record.md`): `look` turns to the face in
    /// view, a `glance` goes left, then right, as a person's would, and
    /// `turn away` lowers the head. Any other word goes as it is, and the
    /// body refuses one it doesn't play.
    fn move_of(&mut self, word: &str) -> String {
        match word {
            "look" => "look_at_face".into(),
            "glance" => {
                self.glanced_left = !self.glanced_left;
                if self.glanced_left {
                    "look_left".into()
                } else {
                    "look_right".into()
                }
            }
            "turn away" => "look_down".into(),
            other => other.to_owned(),
        }
    }

    /// A step's light, as `light/request`'s `light`, and whether it is given
    /// back. The stream's words: `warm` (the lamp's resting amber at
    /// [`LEVEL`]), `dim` and `lift` (the light last asked, a step lower or
    /// higher), `settle` (given back) and `off`; or one of
    /// [`pai_msgs::Light::COLOURS`], at `args.level` (1 to
    /// [`pai_msgs::Light::BRIGHTEST`]) or [`LEVEL`]. None for anything else:
    /// the ring would refuse it.
    fn light_of(&mut self, action: &StepAction) -> Option<(Map<String, Value>, bool)> {
        let what = action.what.trim().to_ascii_lowercase();
        let (colour, level) = self.shown.clone().unwrap_or(("warm".into(), LEVEL));
        let brightest = pai_msgs::Light::BRIGHTEST;
        let (on, colour, level, back) = match what.as_str() {
            "off" => (false, colour, level, false),
            "settle" => (true, colour, level, true),
            "dim" => (true, colour, level.saturating_sub(1).max(1), false),
            "lift" => (true, colour, (level + 1).min(brightest), false),
            named if pai_msgs::Light::COLOURS.contains(&named) => {
                let level = match action.args.get("level") {
                    None | Some(Value::Null) => LEVEL,
                    Some(level) => level
                        .as_u64()
                        .filter(|level| (1..=u64::from(brightest)).contains(level))
                        .map(|level| level as u8)?,
                };
                (true, named.to_owned(), level, false)
            }
            _ => return None,
        };
        if on && !back {
            self.shown = Some((colour.clone(), level));
        }
        let mut light = Map::new();
        light.insert("on".into(), Value::Bool(on));
        light.insert("colour".into(), Value::String(colour));
        light.insert("level".into(), Value::from(level));
        Some((light, back))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn open() -> Gate {
        Gate {
            senses_open: Some(true),
            hold: Some(GateHold {
                scopes: Vec::new(),
                why: None,
            }),
            ..Gate::default()
        }
    }

    fn holding(scopes: &[&str]) -> Gate {
        Gate {
            hold: Some(GateHold {
                scopes: scopes.iter().map(|scope| scope.to_string()).collect(),
                why: Some("asleep".into()),
            }),
            ..open()
        }
    }

    fn no(_: &str) -> bool {
        false
    }

    fn yes(line: &str) -> bool {
        line == "line-7"
    }

    fn step(id: &str, actions: Value) -> ThoughtStep {
        ThoughtStep {
            id: id.into(),
            at_us: 0,
            cause: pai_msgs::StepCause::Clock,
            cause_id: None,
            answers: pai_msgs::StepAnswers::default(),
            actions: serde_json::from_value(actions).unwrap(),
        }
    }

    fn asked(taken: &[Taken]) -> Vec<&Ask> {
        taken
            .iter()
            .filter_map(|taken| match taken {
                Taken::Asked(ask) => Some(ask),
                _ => None,
            })
            .collect()
    }

    fn passed(taken: &[Taken]) -> Vec<(&str, &str)> {
        taken
            .iter()
            .filter_map(|taken| match taken {
                Taken::Passed { kind, why } => Some((kind.as_str(), *why)),
                _ => None,
            })
            .collect()
    }

    /// Each kind goes to its actor, with the step as its cause and its own id;
    /// notes and intentions aren't the choice's.
    #[test]
    fn each_kind_goes_to_its_actor() {
        let mut steps = Steps::new();
        let taken = steps.step(
            &step(
                "s1",
                json!([
                    {"kind": "body", "what": "nod"},
                    {"kind": "light", "what": "warm"},
                    {"kind": "talk", "what": "greet him"},
                    {"kind": "skill", "what": "timer", "args": {"minutes": 5}},
                    {"kind": "note", "what": "likes tea"},
                    {"kind": "intention", "what": "ask about the trip later"},
                ]),
            ),
            &open(),
            &no,
            1_000,
        );
        let asks = asked(&taken);
        assert_eq!(asks.len(), 4);
        assert!(
            matches!(asks[0], Ask::Move { name, cause, id } if name == "nod" && cause == "s1" && id == "s1-0")
        );
        assert!(
            matches!(asks[1], Ask::Light { light, .. } if light["colour"] == "warm" && light["on"] == true)
        );
        assert!(matches!(asks[2], Ask::Talk { what, answers: None, .. } if what == "greet him"));
        assert!(
            matches!(asks[3], Ask::Skill { skill, args, .. } if skill == "timer" && args["minutes"] == 5)
        );
        assert_eq!(
            passed(&taken),
            vec![("note", "not_ours"), ("intention", "not_ours")]
        );
    }

    /// One at a time for each output: a second move while the first is under
    /// way is passed over, and goes again once the first's outcome came or its
    /// hold lapsed. Another output is not held by it.
    #[test]
    fn one_act_at_a_time_on_each_output() {
        let mut steps = Steps::new();
        let first = steps.step(
            &step("s1", json!([{"kind": "body", "what": "nod"}])),
            &open(),
            &no,
            0,
        );
        assert_eq!(asked(&first).len(), 1);
        let second = steps.step(
            &step(
                "s2",
                json!([{"kind": "body", "what": "look_left"}, {"kind": "light", "what": "warm"}]),
            ),
            &open(),
            &no,
            1_000,
        );
        assert_eq!(passed(&second), vec![("body", "busy")]);
        assert_eq!(asked(&second).len(), 1, "the light isn't held by the head");
        steps.outcome("s1-0", &Went::Did);
        // Once the head has rested after the first (`MOVE_REST_US`).
        let third = steps.step(
            &step("s3", json!([{"kind": "body", "what": "look_left"}])),
            &open(),
            &no,
            MOVE_REST_US,
        );
        assert_eq!(asked(&third).len(), 1);
        // No outcome: the hold lapses after its claim (`HOLDS_US`, within the
        // rest), so the next goes once the head has rested.
        let fourth = steps.step(
            &step("s4", json!([{"kind": "body", "what": "nod"}])),
            &open(),
            &no,
            2 * MOVE_REST_US,
        );
        assert_eq!(asked(&fourth).len(), 1);
    }

    /// "Lean, then look": a step's later moves follow its first, in order,
    /// each a beat after the one before ended (its outcome), the beats a
    /// little different; a newer step's moves replace what still waits, and
    /// a hold that comes meanwhile passes what waits over.
    #[test]
    fn a_steps_moves_follow_one_another() {
        let lean_then_look = step(
            "s1",
            json!([
                {"kind": "body", "what": "lean"},
                {"kind": "light", "what": "warm"},
                {"kind": "body", "what": "look"},
                {"kind": "body", "what": "nod"},
            ]),
        );
        let mut steps = Steps::new();
        let taken = steps.step(&lean_then_look, &open(), &no, 0);
        assert!(matches!(asked(&taken)[0], Ask::Move { name, .. } if name == "lean"));
        let follows = taken
            .iter()
            .filter(|t| matches!(t, Taken::Follows { .. }))
            .count();
        assert_eq!(follows, 2);
        assert!(passed(&taken).is_empty());
        // Nothing while the lean plays.
        assert_eq!(steps.due(&open(), 1_000_000), None);
        steps.outcome("s1-0", &Went::Did);
        // A beat after it ended, the look; then, after its own, the nod.
        assert_eq!(steps.due(&open(), 2_800_000), None);
        assert_eq!(steps.due(&open(), 2_800_000 + PAUSES_US[0] - 1), None);
        let look = steps.due(&open(), 2_800_000 + PAUSES_US[0]).unwrap();
        assert!(
            matches!(&look, Ask::Move { name, id, cause } if name == "look_at_face" && id == "s1-2" && cause == "s1")
        );
        assert_eq!(steps.due(&open(), 3_500_000), None, "the head is busy");
        steps.outcome("s1-2", &Went::Did);
        assert_eq!(steps.due(&open(), 4_000_000), None);
        assert_eq!(steps.due(&open(), 4_000_000 + PAUSES_US[1] - 1), None);
        let nod = steps.due(&open(), 4_000_000 + PAUSES_US[1]).unwrap();
        assert!(matches!(&nod, Ask::Move { name, .. } if name == "nod"));
        assert_ne!(PAUSES_US[0], PAUSES_US[1]);
        steps.outcome("s1-3", &Went::Did);
        assert_eq!(steps.due(&open(), 9_000_000), None, "nothing more waits");

        // A person's stop cuts the lean, or its holder drops it: the look
        // and the nod are passed over, never played after the stop.
        for went in [Went::Cut, Went::Dropped, Went::Failed] {
            let mut steps = Steps::new();
            steps.step(&lean_then_look, &open(), &no, 0);
            assert_eq!(steps.outcome("s1-0", &went), 2, "{went:?}");
            assert_eq!(steps.due(&open(), 2_000_000), None, "{went:?}");
            assert_eq!(steps.due(&open(), 9_000_000), None, "{went:?}");
        }
        // An act that isn't the moving one (the light) passes nothing over.
        let mut steps = Steps::new();
        steps.step(&lean_then_look, &open(), &no, 0);
        assert_eq!(steps.outcome("s1-1", &Went::Cut), 0);

        // A newer step with moves replaces what waits; one without keeps it.
        let mut steps = Steps::new();
        steps.step(
            &step(
                "s1",
                json!([{"kind": "body", "what": "lean"}, {"kind": "body", "what": "look"}]),
            ),
            &open(),
            &no,
            0,
        );
        steps.step(
            &step("s2", json!([{"kind": "light", "what": "warm"}])),
            &open(),
            &no,
            500_000,
        );
        steps.outcome("s1-0", &Went::Did);
        steps.due(&open(), 2_000_000);
        assert!(
            steps.due(&open(), 3_000_000).is_some(),
            "a light-only step keeps it"
        );
        let mut steps = Steps::new();
        steps.step(
            &step(
                "s1",
                json!([{"kind": "body", "what": "lean"}, {"kind": "body", "what": "look"}]),
            ),
            &open(),
            &no,
            0,
        );
        let newer = steps.step(
            &step("s2", json!([{"kind": "body", "what": "nod"}])),
            &open(),
            &no,
            500_000,
        );
        assert_eq!(
            passed(&newer),
            vec![("body", "busy")],
            "another step's move is busy"
        );
        steps.outcome("s1-0", &Went::Did);
        steps.due(&open(), 2_000_000);
        assert!(
            steps.due(&open(), 3_000_000).is_some(),
            "a newer step whose moves rest keeps it"
        );
        // A newer step answering a person replaces it.
        let mut steps = Steps::new();
        steps.step(
            &step(
                "s1",
                json!([{"kind": "body", "what": "lean"}, {"kind": "body", "what": "look"}]),
            ),
            &open(),
            &no,
            0,
        );
        let answering = steps.step(
            &step(
                "s2",
                json!([
                    {"kind": "body", "what": "nod"},
                    {"kind": "talk", "what": "answer her", "answers": "line-7"},
                ]),
            ),
            &open(),
            &yes,
            500_000,
        );
        assert_eq!(passed(&answering), vec![("body", "busy")]);
        steps.outcome("s1-0", &Went::Did);
        steps.due(&open(), 2_000_000);
        assert_eq!(steps.due(&open(), 3_000_000), None, "replaced");

        // A hold meanwhile: what waits is passed over.
        let mut steps = Steps::new();
        steps.step(
            &step(
                "s1",
                json!([{"kind": "body", "what": "lean"}, {"kind": "body", "what": "look"}]),
            ),
            &open(),
            &no,
            0,
        );
        steps.outcome("s1-0", &Went::Did);
        steps.due(&open(), 2_000_000);
        assert_eq!(steps.due(&holding(&["move"]), 3_000_000), None);
        assert_eq!(steps.due(&open(), 4_000_000), None);
        assert_eq!(steps.due(&open(), 5_000_000), None);
        // A kept rule holds no move: the look still follows the lean.
        let mut steps = Steps::new();
        steps.step(
            &step(
                "s1",
                json!([{"kind": "body", "what": "lean"}, {"kind": "body", "what": "look"}]),
            ),
            &open(),
            &no,
            0,
        );
        steps.outcome("s1-0", &Went::Did);
        let ruled = Gate {
            rule_holds_own: true,
            ..open()
        };
        steps.due(&ruled, 2_000_000);
        assert!(
            matches!(steps.due(&ruled, 3_000_000), Some(Ask::Move { name, .. }) if name == "look_at_face")
        );
        // A move from an earlier step while another plays is still busy.
        let mut steps = Steps::new();
        steps.step(
            &step("s1", json!([{"kind": "body", "what": "nod"}])),
            &open(),
            &no,
            0,
        );
        let other = steps.step(
            &step("s2", json!([{"kind": "body", "what": "look"}])),
            &open(),
            &no,
            100,
        );
        assert_eq!(passed(&other), vec![("body", "busy")]);
    }

    /// The head rests after a move the stream asked: a step's own move within
    /// `MOVE_REST_US` of it is passed over as `resting`, while the step's
    /// other acts go. A step answering a person moves at once, and starts a
    /// rest of its own.
    #[test]
    fn the_head_rests_after_the_streams_move() {
        let mut steps = Steps::new();
        let nod = |id: &str| step(id, json!([{"kind": "body", "what": "nod"}]));
        assert_eq!(asked(&steps.step(&nod("s1"), &open(), &no, 0)).len(), 1);
        steps.outcome("s1-0", &Went::Did);
        let soon = steps.step(
            &step(
                "s2",
                json!([{"kind": "body", "what": "nod"}, {"kind": "light", "what": "warm"}]),
            ),
            &open(),
            &no,
            5_000_000,
        );
        assert_eq!(passed(&soon), vec![("body", "resting")]);
        assert!(matches!(asked(&soon)[..], [Ask::Light { .. }]));
        // Answering a line said to the lamp: at once.
        let answering = json!([
            {"kind": "body", "what": "nod"},
            {"kind": "talk", "what": "answer her", "answers": "line-7"},
        ]);
        let taken = steps.step(&step("s3", answering.clone()), &open(), &yes, 6_000_000);
        assert!(matches!(asked(&taken)[0], Ask::Move { name, .. } if name == "nod"));
        steps.outcome("s3-0", &Went::Did);
        // A line not for the lamp is no answer: the head rests.
        let taken = steps.step(&step("s4", answering), &open(), &no, 7_000_000);
        assert_eq!(
            passed(&taken),
            vec![("body", "resting"), ("talk", "not_for_lamp")]
        );
        let at = 6_000_000 + MOVE_REST_US;
        assert_eq!(
            passed(&steps.step(&nod("s5"), &open(), &no, at - 1)),
            vec![("body", "resting")]
        );
        assert_eq!(asked(&steps.step(&nod("s6"), &open(), &no, at)).len(), 1);
        // A move refused or dropped never moved the head: it gives the rest
        // before it back, so the next goes once that rest is over.
        steps.outcome("s6-0", &Went::Dropped);
        assert_eq!(
            asked(&steps.step(&nod("s7"), &open(), &no, at + 1)).len(),
            1
        );
        steps.outcome("s7-0", &Went::Did);
        assert_eq!(
            passed(&steps.step(&nod("s8"), &open(), &no, at + 2)),
            vec![("body", "resting")]
        );
    }

    /// Every gate kept: a hold of an output holds its acts, an unheard gate
    /// holds them all, and words wait while the senses are shut or unheard.
    #[test]
    fn the_gate_holds_and_shuts() {
        let acts = json!([
            {"kind": "body", "what": "nod"},
            {"kind": "talk", "what": "say hi"},
            {"kind": "skill", "what": "timer"},
        ]);
        let mut steps = Steps::new();
        let all_held = vec![("body", "held"), ("talk", "held"), ("skill", "held")];
        // A skill is held as a move without words is, as the impulse path
        // holds it.
        let taken = steps.step(&step("a", acts.clone()), &holding(&["move"]), &no, 0);
        assert_eq!(passed(&taken), vec![("body", "held"), ("skill", "held")]);
        for scopes in [&["own"][..], &["all"]] {
            let taken = Steps::new().step(&step("b", acts.clone()), &holding(scopes), &no, 0);
            assert_eq!(passed(&taken), all_held, "{scopes:?}");
        }
        let unheard = Steps::new().step(&step("c", acts.clone()), &Gate::default(), &no, 0);
        assert_eq!(passed(&unheard), all_held);
        // Senses unheard, the hold heard: still held, a skill too.
        let senses_unheard = Gate {
            senses_open: None,
            ..open()
        };
        let taken = Steps::new().step(&step("e", acts.clone()), &senses_unheard, &no, 0);
        assert_eq!(passed(&taken), all_held);
        let shut = Gate {
            senses_open: Some(false),
            ..open()
        };
        let taken = Steps::new().step(&step("d", acts), &shut, &no, 0);
        assert_eq!(passed(&taken), vec![("talk", "shut")]);
    }

    /// The world view's holds and a person's kept rules hold a step's acts.
    /// A kept rule ("don't say hello", "no news before nine") holds what
    /// speaks first, a talk that answers nobody and a skill, and lets a nod,
    /// a light and a talk answering a line said to the lamp go.
    #[test]
    fn the_worlds_holds_and_the_kept_rules_hold_a_step() {
        let acts = json!([
            {"kind": "body", "what": "nod"},
            {"kind": "light", "what": "warm"},
            {"kind": "talk", "what": "greet him"},
            {"kind": "skill", "what": "timer"},
        ]);
        let ruled = Gate {
            rule_holds_own: true,
            ..open()
        };
        let taken = Steps::new().step(&step("k1", acts.clone()), &ruled, &no, 0);
        assert_eq!(asked(&taken).len(), 2, "the nod and the light go");
        assert_eq!(
            passed(&taken),
            vec![("talk", "kept_rule"), ("skill", "kept_rule")]
        );
        let answering = step(
            "k2",
            json!([{"kind": "talk", "what": "answer her", "answers": "line-7"}]),
        );
        let taken = Steps::new().step(&answering, &ruled, &yes, 0);
        assert_eq!(asked(&taken).len(), 1, "a talk answering a line goes");
        let speak_held = Gate {
            world_holds: vec!["speak".into()],
            ..open()
        };
        let taken = Steps::new().step(&step("k4", acts), &speak_held, &no, 0);
        assert_eq!(passed(&taken), vec![("talk", "world_holds")]);
    }

    /// Every kept rule there is, read as the lamp reads it (`rules.rs`) and put
    /// to a step of each kind of act: while it holds, the talk that answers
    /// nobody and the skill wait, and the nod, the light and the answer go.
    /// Once it doesn't hold, all five go.
    #[test]
    fn each_kept_rule_holds_only_the_acts_that_speak_first() {
        use super::super::rules::{Kind, keep_quiet};
        use pai_msgs::{Rules, Unprompted};
        let none = || Rules {
            person: "everyone".into(),
            quiet: false,
            quiet_mornings: false,
            rules: 1,
            hello: Unprompted::default(),
            news: Unprompted::default(),
            keep_light_on: false,
        };
        let never = || Unprompted {
            never: true,
            ..Unprompted::default()
        };
        let from_nine = || Unprompted {
            not_before_minute: Some(9 * 60),
            ..Unprompted::default()
        };
        let until_ten = || Unprompted {
            not_from_minute: Some(22 * 60),
            ..Unprompted::default()
        };
        let not_talking = || Unprompted {
            not_while_talking: true,
            ..Unprompted::default()
        };
        let hello = |hello| Rules { hello, ..none() };
        let news = |news| Rules { news, ..none() };
        // The rule, when it holds, and when it doesn't (never, for one that
        // always does): the minute of the day and whether the room is quiet.
        type When = (u16, bool);
        let (eight, noon, three, late) = (8 * 60, 12 * 60, 15 * 60, 23 * 60);
        #[rustfmt::skip]
        let table: Vec<(&str, Rules, When, Option<When>)> = vec![
            ("quiet", Rules { quiet: true, ..none() }, (three, true), None),
            ("quiet mornings", Rules { quiet_mornings: true, ..none() }, (eight, true), Some((noon, true))),
            ("no hello", hello(never()), (three, true), None),
            ("no hello before nine", hello(from_nine()), (eight, true), Some((three, true))),
            ("no hello after ten", hello(until_ten()), (late, true), Some((three, true))),
            ("no hello while talking", hello(not_talking()), (three, false), Some((three, true))),
            ("no news", news(never()), (three, true), None),
            ("no news before nine", news(from_nine()), (eight, true), Some((three, true))),
            ("no news after ten", news(until_ten()), (late, true), Some((three, true))),
            ("no news while talking", news(not_talking()), (three, false), Some((three, true))),
        ];
        // What a step's acts come to under `rules`, the answer in a step of
        // its own: one talk at a time.
        let acts = |rules: &Rules, (minute, room_quiet): When| {
            let gate = Gate {
                rule_holds_own: keep_quiet(rules, Kind::Unprompted, Some(minute), room_quiet),
                ..open()
            };
            let own = step(
                "own",
                json!([
                    {"kind": "body", "what": "nod"},
                    {"kind": "light", "what": "warm"},
                    {"kind": "talk", "what": "greet him"},
                    {"kind": "skill", "what": "timer"},
                ]),
            );
            let answer = step(
                "answer",
                json!([{"kind": "talk", "what": "answer her", "answers": "line-7"}]),
            );
            [own, answer]
                .iter()
                .flat_map(|step| Steps::new().step(step, &gate, &yes, 0))
                .map(|taken| match taken {
                    Taken::Asked(Ask::Move { .. }) => "nod",
                    Taken::Asked(Ask::Light { .. }) => "light",
                    Taken::Asked(Ask::Talk { answers: None, .. }) => "own talk",
                    Taken::Asked(Ask::Talk { .. }) => "answer",
                    Taken::Asked(Ask::Skill { .. }) => "skill",
                    Taken::Asked(Ask::Task { .. }) => "task",
                    Taken::Passed { why, .. } => why,
                    Taken::Follows { .. } => "follows",
                })
                .collect::<Vec<_>>()
        };
        for (name, rules, holds, free) in table {
            assert_eq!(
                acts(&rules, holds),
                ["nod", "light", "kept_rule", "kept_rule", "answer"],
                "{name}, while it holds"
            );
            if let Some(free) = free {
                assert_eq!(
                    acts(&rules, free),
                    ["nod", "light", "own talk", "skill", "answer"],
                    "{name}, once it doesn't"
                );
            }
        }
    }

    /// A talk that answers a person's line goes only when that line was for
    /// the lamp; the stream's own talk goes on its own.
    #[test]
    fn a_talk_answering_a_line_needs_it_for_the_lamp() {
        let answering = json!([{"kind": "talk", "what": "answer her", "answers": "line-7"}]);
        let taken = Steps::new().step(&step("t1", answering.clone()), &open(), &no, 0);
        assert_eq!(passed(&taken), vec![("talk", "not_for_lamp")]);
        let taken = Steps::new().step(&step("t2", answering), &open(), &yes, 0);
        assert!(
            matches!(asked(&taken)[0], Ask::Talk { answers: Some(line), .. } if line == "line-7")
        );
        let own = json!([{"kind": "talk", "what": "the plant looks dry"}]);
        let taken = Steps::new().step(&step("t3", own), &open(), &no, 0);
        assert_eq!(asked(&taken).len(), 1);
    }

    /// A step said again asks nothing twice; an empty or unknown act is passed
    /// over with its reason, and a step that runs on stops at MOST_ACTS.
    #[test]
    fn repeats_empties_and_strays() {
        let mut steps = Steps::new();
        let one = step("r1", json!([{"kind": "skill", "what": "timer"}]));
        assert_eq!(asked(&steps.step(&one, &open(), &no, 0)).len(), 1);
        assert!(steps.step(&one, &open(), &no, 10).is_empty());
        let odd = step(
            "r2",
            json!([
                {"kind": "talk", "what": "  "},
                {"kind": "light", "what": ""},
                {"kind": "light", "what": "mauve"},
                {"kind": "light", "what": "blue", "args": {"level": 9}},
            ]),
        );
        assert_eq!(
            passed(&steps.step(&odd, &open(), &no, 20)),
            vec![
                ("talk", "empty"),
                ("light", "empty"),
                ("light", "empty"),
                ("light", "empty"),
            ]
        );
        let off = step("r4", json!([{"kind": "light", "what": "Off"}]));
        let taken = Steps::new().step(&off, &open(), &no, 0);
        assert!(matches!(asked(&taken)[0], Ask::Light { light, .. } if light["on"] == false));
        let many: Vec<Value> = (0..MOST_ACTS + 2)
            .map(|n| json!({"kind": "task", "what": format!("t{n}")}))
            .collect();
        let taken = steps.step(&step("r3", Value::Array(many)), &open(), &no, 30);
        assert_eq!(asked(&taken).len(), MOST_ACTS);
        assert_eq!(
            passed(&taken),
            vec![("task", "too_many"), ("task", "too_many")]
        );
    }

    /// The stream's own words: the body's map to moves the body plays by
    /// name, a glance goes one way then the other, and the light's go from
    /// the light last asked.
    #[test]
    fn the_streams_words() {
        let mut steps = Steps::new();
        let names: Vec<String> = ["look", "glance", "glance", "turn away", "nod", "lean"]
            .iter()
            .enumerate()
            .map(|(n, word)| {
                let taken = steps.step(
                    &step(&format!("b{n}"), json!([{"kind": "body", "what": word}])),
                    &open(),
                    &no,
                    n as u64 * MOVE_REST_US,
                );
                match asked(&taken)[0] {
                    Ask::Move { name, .. } => name.clone(),
                    other => panic!("{other:?}"),
                }
            })
            .collect();
        assert_eq!(
            names,
            [
                "look_at_face",
                "look_left",
                "look_right",
                "look_down",
                "nod",
                "lean"
            ]
        );
        // The stream's slips: its word at the head of the action is taken,
        // the body's own names go as they are, and anything else is passed
        // over without asking the body.
        for (what, name) in [
            ("glance at the door", Some("look_left")),
            ("Look at him.", Some("look_at_face")),
            ("nod.", Some("nod")),
            ("turn away from the window", Some("look_down")),
            ("turn_away", Some("look_down")),
            ("lean in", Some("lean")),
            ("headshake", Some("headshake")),
            ("look_up", Some("look_up")),
            ("look down", Some("look_down")),
            ("Look left.", Some("look_left")),
            ("look away", None),
            ("look out of the window", None),
            ("look at the door", Some("look_at_face")),
            ("wave", None),
            ("looking around", None),
            ("nodding slowly", None),
            ("tilt the head", None),
        ] {
            let taken = Steps::new().step(
                &step("w", json!([{"kind": "body", "what": what}])),
                &open(),
                &no,
                0,
            );
            match name {
                Some(name) => {
                    assert!(
                        matches!(asked(&taken).first(), Some(Ask::Move { name: asked, .. }) if asked == name),
                        "{what}: {taken:?}"
                    );
                }
                None => assert_eq!(passed(&taken), vec![("body", "unknown_move")], "{what}"),
            }
        }
        let mut steps = Steps::new();
        let mut light = |n: usize, word: &str| {
            let taken = steps.step(
                &step(&format!("l{n}"), json!([{"kind": "light", "what": word}])),
                &open(),
                &no,
                0,
            );
            match asked(&taken).first() {
                Some(Ask::Light { light, back, .. }) => {
                    steps.outcome(&format!("l{n}-0"), &Went::Did);
                    Some((light["colour"].clone(), light["level"].clone(), *back))
                }
                _ => None,
            }
        };
        assert_eq!(light(0, "warm"), Some((json!("warm"), json!(3), false)));
        assert_eq!(light(1, "lift"), Some((json!("warm"), json!(4), false)));
        assert_eq!(light(2, "lift"), Some((json!("warm"), json!(5), false)));
        assert_eq!(light(3, "lift"), Some((json!("warm"), json!(5), false)));
        assert_eq!(light(4, "dim"), Some((json!("warm"), json!(4), false)));
        assert_eq!(light(5, "settle"), Some((json!("warm"), json!(4), true)));
        assert_eq!(light(6, "sparkle"), None);
    }
}
