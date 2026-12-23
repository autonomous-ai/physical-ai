//! The stream's acts carried out (the Dec 22 design, piece 3; contract
//! 0.33, `thought/step`). Each step of `pai-thought` ends in a list of
//! actions, and the choice asks each actor for its own:
//!
//! - `body`: a named move, `body/move`.
//! - `light`: a light that lapses, `light/request`. **The ring rests**
//!   after a light the stream set ([`LIGHT_REST_US`]): another of its own
//!   within it is passed over, but `settle` and `off` always go.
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
//! comes a beat after the first and never on a metronome. The gate is
//! weighed again as each goes; a newer step with moves of its own replaces
//! what still waits. **Every gate kept.** Each act is the lamp's own
//! (`ActFor::Own`), so a `gate/hold` of its output holds it, an unheard or
//! stale gate holds them all, a skill included, and words wait while
//! `gate/senses` is shut. The world view's holds and a person's kept rules
//! hold them as they hold the lamp's own impulses. This module only decides:
//! the bus is [`crate::run`]'s.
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
    /// Passed over, with a short code: `busy`, `resting`, `kept`, `held`, `shut`, `world_holds`,
    /// `kept_rule`, `not_for_lamp`, `not_ours`, `empty`, `too_long` or
    /// `too_many`.
    Passed { kind: String, why: &'static str },
}

/// What holds the lamp's own acts, as the impulse path reads it
/// (`crate::decide`): the gate, the world view's holds and the people's kept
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
    /// When the stream last changed the ring's light ([`LIGHT_REST_US`]).
    lit_at: Option<u64>,
    /// The stream's light on the ring now: its colour, its level, its
    /// claim's end ([`HOLDS_US`]) and its ask's id. The same light asked
    /// again renews it under that id.
    lit: Option<(String, u8, u64, String)>,
    /// The side the last glance went to: the next goes the other way.
    glanced_left: bool,
    /// The moving step's later moves, in its order ([`Steps::due`]).
    following: std::collections::VecDeque<Ask>,
    /// When the next of them goes: set once the head is free.
    follow_at: Option<u64>,
    /// Pauses taken, for the next of [`PAUSES_US`].
    paused: usize,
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
        Some(ask)
    }

    /// Whether the head is moving for step `id`, or one of its moves waits.
    fn moving_for(&self, id: &str) -> bool {
        let prefix = format!("{id}-");
        self.under_way
            .iter()
            .any(|(output, ask, _)| *output == Output::Move && ask.starts_with(&prefix))
            || !self.following.is_empty()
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
        // A newer step with moves of its own replaces the moves still
        // waiting: the stream's newest wish for the head wins.
        if step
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
                    let name = self.move_of(what);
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
            let id = format!("{}-{n}", step.id);
            let cause = step.id.clone();
            let what = action.what.trim();
            let ask = match kind {
                "body" if !what.is_empty() => Some(Ask::Move {
                    id,
                    cause,
                    name: self.move_of(what),
                }),
                "light" => match self.light_of(action) {
                    Some(light) if self.kept(&light, now_us) => {
                        taken.push(passed("kept"));
                        continue;
                    }
                    Some(light) if self.light_rests(&light, now_us) => {
                        taken.push(passed("resting"));
                        continue;
                    }
                    light => light.map(|light| self.light_asked(light, id, cause, now_us)),
                },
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
            taken.push(Taken::Asked(ask));
        }
        taken
    }
}

/// The level a light takes when the step names only its colour.
pub const LEVEL: u8 = 3;
/// How long the ring rests after a light the stream set, before another of
/// its lights goes (passed over as `resting`). `settle` and `off` always go,
/// since they give the ring back, and start the rest too, so the light never
/// flickers between a colour and the ring's own. With one thought a second, a
/// light at every step would read as a switch, not as a mood (Peter-actor's
/// c7974002730 and Quiet 2's c7974218003 on #12464; CLAUDE.md rule 8). 20 s
/// is a choice, not a measure.
pub const LIGHT_REST_US: u64 = 20_000_000;
/// The same light asked again renews the stream's light, under the id of
/// the ask it renews (`pai-light`: "a renewal keeps the id of the ask it
/// renews"), so the ring keeps one ask and it ends once, `did`, when the
/// stream stops asking (Quiet 2's c7976272570 on #12464; before, each
/// renewal was a new ask that replaced the one before, and in World's run of
/// nonstop, c7975822251, all 112 ended `cut`). It renews only once the claim
/// has this long left at most, half of [`HOLDS_US`], and is passed over
/// (`kept`) before that: a renewal at every step would say nothing new. Half
/// the claim keeps the light lit with steps as far as 5 s apart.
pub const RENEWS_WITHIN_US: u64 = HOLDS_US / 2;

/// A step's light: what the ring is asked to show.
#[derive(Clone, Debug, PartialEq)]
struct StepLight {
    on: bool,
    colour: String,
    level: u8,
    /// The step's `settle`: the ring given back to its own light.
    back: bool,
}

impl StepLight {
    /// Whether it gives the ring back (`settle`) or puts it out (`off`).
    fn gives_back(&self) -> bool {
        self.back || !self.on
    }
}

/// A step's light word, evened out: trimmed, lower case, with no end
/// punctuation, so "Settle." is `settle`.
fn light_word(what: &str) -> String {
    what.trim()
        .trim_end_matches(['.', '!', ',', ';', ':'])
        .trim_end()
        .to_ascii_lowercase()
}

impl Steps {
    /// A step's body word as a move `body/move` plays by name (the stream's
    /// words, `robots/lamp/thought/record.md`): `look` turns to the face in
    /// view, a `glance` goes left, then right, as a person's would, and
    /// `turn away` lowers the head. Any other word goes as it is, and the
    /// body refuses one it doesn't play.
    fn move_of(&mut self, what: &str) -> String {
        match what.to_ascii_lowercase().as_str() {
            "look" => "look_at_face".into(),
            "glance" => {
                self.glanced_left = !self.glanced_left;
                if self.glanced_left {
                    "look_left".into()
                } else {
                    "look_right".into()
                }
            }
            "turn away" | "turn_away" => "look_down".into(),
            other => other.replace(' ', "_"),
        }
    }

    /// Whether a step's `light` rests at `now_us`: it changes the ring
    /// within [`LIGHT_REST_US`] of the stream's last change. The same light as
    /// the stream's on the ring renews it and never rests, so a mood the
    /// stream keeps asking for stays lit; `settle` and `off` give the ring
    /// back and never rest either.
    fn light_rests(&self, light: &StepLight, now_us: u64) -> bool {
        !light.gives_back()
            && !self.renews(light, now_us)
            && self
                .lit_at
                .is_some_and(|at| now_us < at.saturating_add(LIGHT_REST_US))
    }

    /// Whether `light` is the stream's light on the ring now with more than
    /// [`RENEWS_WITHIN_US`] of its claim left: nothing to ask yet.
    fn kept(&self, light: &StepLight, now_us: u64) -> bool {
        self.renews(light, now_us)
            && self
                .lit
                .as_ref()
                .is_some_and(|(_, _, until, _)| until.saturating_sub(now_us) > RENEWS_WITHIN_US)
    }

    /// Whether `light` is the stream's light on the ring now, its claim not
    /// yet lapsed: asked again, it renews that claim and changes nothing.
    fn renews(&self, light: &StepLight, now_us: u64) -> bool {
        !light.gives_back()
            && self.lit.as_ref().is_some_and(|(colour, level, until, _)| {
                *colour == light.colour && *level == light.level && now_us < *until
            })
    }

    /// A step's light asked at `now_us`, as `light/request`'s `light`: a
    /// change starts the ring's rest, a renewal doesn't and goes under the
    /// id of the ask it renews, with this step as its cause.
    fn light_asked(&mut self, light: StepLight, id: String, cause: String, now_us: u64) -> Ask {
        let renewed = self
            .renews(&light, now_us)
            .then(|| self.lit.as_ref().map(|(_, _, _, id)| id.clone()))
            .flatten();
        if renewed.is_none() {
            self.lit_at = Some(now_us);
        }
        let id = renewed.unwrap_or(id);
        if light.gives_back() {
            self.lit = None;
        } else {
            self.shown = Some((light.colour.clone(), light.level));
            self.lit = Some((
                light.colour.clone(),
                light.level,
                now_us.saturating_add(HOLDS_US),
                id.clone(),
            ));
        }
        let mut asked = Map::new();
        asked.insert("on".into(), Value::Bool(light.on));
        asked.insert("colour".into(), Value::String(light.colour));
        asked.insert("level".into(), Value::from(light.level));
        Ask::Light {
            id,
            cause,
            light: asked,
            back: light.back,
        }
    }

    /// A step's light, and whether it is given back. The stream's words,
    /// evened out ([`light_word`]): `warm` (the lamp's resting amber at
    /// [`LEVEL`]), `dim` and `lift` (the light last asked, a step lower or
    /// higher), `settle` (given back) and `off`; or one of
    /// [`pai_msgs::Light::COLOURS`], at `args.level` (1 to
    /// [`pai_msgs::Light::BRIGHTEST`]) or [`LEVEL`]. None for anything else:
    /// the ring would refuse it.
    fn light_of(&self, action: &StepAction) -> Option<StepLight> {
        let what = light_word(&action.what);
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
        Some(StepLight {
            on,
            colour,
            level,
            back,
        })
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
        let third = steps.step(
            &step("s3", json!([{"kind": "body", "what": "look_left"}])),
            &open(),
            &no,
            2_000,
        );
        assert_eq!(asked(&third).len(), 1);
        // No outcome: the hold lapses after its claim.
        let fourth = steps.step(
            &step("s4", json!([{"kind": "body", "what": "nod"}])),
            &open(),
            &no,
            2_000 + HOLDS_US,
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
        use crate::rules::{Kind, keep_quiet};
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

    /// A step taken at `now_us` under an open gate, each light freed once
    /// it's sent, as `run` does.
    fn sent(steps: &mut Steps, step: &ThoughtStep, now_us: u64) -> Vec<Taken> {
        let taken = steps.step(step, &open(), &no, now_us);
        for ask in asked(&taken) {
            if let Ask::Light { id, .. } = ask {
                steps.outcome(id, &Went::Did);
            }
        }
        taken
    }

    /// The ring rests after a light the stream set: another of its lights
    /// within `LIGHT_REST_US` is passed over as `resting`, and the step's other
    /// acts go. `settle` and `off` always go, and start the rest themselves. A
    /// light passed over isn't the light last asked, so `dim` and `lift` go
    /// from the one shown.
    #[test]
    fn the_ring_rests_after_the_streams_light() {
        let light = |id: &str, word: &str| step(id, json!([{"kind": "light", "what": word}]));
        let level = |taken: &[Taken]| match asked(taken)[..] {
            [Ask::Light { light, .. }] => light["level"].clone(),
            ref other => panic!("{other:?}"),
        };
        let mut steps = Steps::new();
        assert_eq!(level(&sent(&mut steps, &light("s1", "warm"), 0)), json!(3));
        // Within the rest: the light is passed over, the nod still goes.
        let both = json!([{"kind": "light", "what": "lift"}, {"kind": "body", "what": "nod"}]);
        let soon = sent(&mut steps, &step("s2", both), 5_000_000);
        assert_eq!(passed(&soon), vec![("light", "resting")]);
        assert!(matches!(asked(&soon)[..], [Ask::Move { .. }]));
        let at = LIGHT_REST_US;
        let blue = sent(&mut steps, &light("s3", "blue"), at - 1);
        assert_eq!(passed(&blue), vec![("light", "resting")]);
        // Once rested: `dim` goes from the warm 3 shown, not the lift passed over.
        assert_eq!(level(&sent(&mut steps, &light("s4", "dim"), at)), json!(2));
        // `settle` and `off` give the ring back within the rest, and rest it.
        for (n, word) in ["settle", "off"].into_iter().enumerate() {
            let taken = sent(
                &mut steps,
                &light(&format!("g{n}"), word),
                at + 1 + n as u64,
            );
            assert!(
                matches!(asked(&taken)[..], [Ask::Light { .. }]),
                "{word}: {taken:?}"
            );
        }
        let rested = at + 2 + LIGHT_REST_US;
        let warm = sent(&mut steps, &light("s5", "warm"), rested - 1);
        assert_eq!(passed(&warm), vec![("light", "resting")]);
        assert_eq!(
            asked(&sent(&mut steps, &light("s6", "warm"), rested)).len(),
            1
        );
    }

    /// The stream's light asked again while it shows renews it: it goes and
    /// starts no rest, so a mood the stream keeps stays lit and never pulses
    /// between its colour and the ring's own (Quiet 2's HOLD on #12517). Only a
    /// change rests: after the claim lapsed, or after `settle`, the same light
    /// is a change again.
    #[test]
    fn the_same_light_renews_and_only_a_change_rests() {
        let light = |id: &str, word: &str| step(id, json!([{"kind": "light", "what": word}]));
        let goes = |taken: &[Taken]| matches!(asked(taken)[..], [Ask::Light { .. }]);
        let mut steps = Steps::new();
        for (n, at) in [0, 8, 16, 24, 32].into_iter().enumerate() {
            let taken = sent(&mut steps, &light(&format!("w{n}"), "warm"), at * 1_000_000);
            assert!(goes(&taken), "warm kept at {at} s: {taken:?}");
        }
        // A change within 20 s of the first warm rests: renewals restart nothing.
        let blue = sent(&mut steps, &light("b1", "blue"), 12_000_000);
        assert_eq!(passed(&blue), vec![("light", "resting")]);
        assert!(goes(&sent(&mut steps, &light("b2", "blue"), LIGHT_REST_US)));
        // The same colour at another level is a change.
        let brighter = json!([{"kind": "light", "what": "blue", "args": {"level": 5}}]);
        let taken = sent(&mut steps, &step("b3", brighter), LIGHT_REST_US + 1_000_000);
        assert_eq!(passed(&taken), vec![("light", "resting")]);
        // Lapsed: the ring shows its own again, so the same light is a change.
        let mut steps = Steps::new();
        assert!(goes(&sent(&mut steps, &light("l1", "warm"), 0)));
        let again = sent(&mut steps, &light("l2", "warm"), HOLDS_US + 1);
        assert_eq!(passed(&again), vec![("light", "resting")]);
        // Given back: the same light is a change, and a word evened out still
        // gives the ring back.
        let mut steps = Steps::new();
        assert!(goes(&sent(&mut steps, &light("g1", "warm"), 0)));
        assert!(goes(&sent(
            &mut steps,
            &light("g2", " Settle. "),
            1_000_000
        )));
        let again = sent(&mut steps, &light("g3", "warm"), 2_000_000);
        assert_eq!(passed(&again), vec![("light", "resting")]);
    }

    /// The same light asked at every step, as nonstop asks it: it renews only
    /// once its claim has `RENEWS_WITHIN_US` left, and is passed over as
    /// `kept` before that, and every renewal goes under the first ask's id,
    /// so the ring keeps one ask and never cuts it (World's run on #12464:
    /// one new ask a step, all `cut` before `did`). The light never lapses
    /// between them.
    #[test]
    fn a_light_asked_at_every_step_renews_once_half_its_claim_is_left() {
        let light = |id: &str| step(id, json!([{"kind": "light", "what": "warm"}]));
        for every in [1_300_000, 5_000_000] {
            let mut steps = Steps::new();
            let mut asked_at = Vec::new();
            let mut kept = 0;
            for n in 0..(60_000_000 / every) {
                let at = n * every;
                let taken = sent(&mut steps, &light(&format!("w{n}")), at);
                match (&asked(&taken)[..], &passed(&taken)[..]) {
                    ([Ask::Light { id, cause, .. }], []) => {
                        assert_eq!(id, "w0-0", "every {every} us, at {at}: one ask");
                        assert_eq!(*cause, format!("w{n}"), "the renewing step");
                        asked_at.push(at);
                    }
                    ([], [("light", "kept")]) => kept += 1,
                    other => panic!("every {every} us, at {at}: {other:?}"),
                }
            }
            for pair in asked_at.windows(2) {
                let apart = pair[1] - pair[0];
                assert!(apart >= RENEWS_WITHIN_US, "every {every} us: {asked_at:?}");
                assert!(
                    apart < HOLDS_US,
                    "lapsed between, every {every} us: {asked_at:?}"
                );
            }
            if every < RENEWS_WITHIN_US {
                assert!(kept > asked_at.len(), "every {every} us: {kept}");
            }
        }
    }

    /// Quiet 2's case (c7976272570): warm at 0 is asked, at 4 s it is kept,
    /// at 8 s it renews under the first ask's id, and blue at 12 s rests.
    #[test]
    fn a_renewal_goes_under_the_id_it_renews() {
        let light = |id: &str, word: &str| step(id, json!([{"kind": "light", "what": word}]));
        let mut steps = Steps::new();
        let first = sent(&mut steps, &light("a", "warm"), 0);
        assert!(matches!(asked(&first)[..], [Ask::Light { id, .. }] if id == "a-0"));
        let early = sent(&mut steps, &light("b", "warm"), 4_000_000);
        assert_eq!(passed(&early), vec![("light", "kept")]);
        let renewal = sent(&mut steps, &light("c", "warm"), 8_000_000);
        assert!(
            matches!(asked(&renewal)[..], [Ask::Light { id, cause, .. }] if id == "a-0" && cause == "c"),
            "{renewal:?}"
        );
        let blue = sent(&mut steps, &light("d", "blue"), 12_000_000);
        assert_eq!(passed(&blue), vec![("light", "resting")]);
        // A change starts a new ask under its own id.
        let blue = sent(&mut steps, &light("e", "blue"), LIGHT_REST_US);
        assert!(matches!(asked(&blue)[..], [Ask::Light { id, .. }] if id == "e-0"));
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
                    n as u64 * HOLDS_US,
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
        let mut steps = Steps::new();
        let mut light = |n: usize, word: &str| {
            let taken = steps.step(
                &step(&format!("l{n}"), json!([{"kind": "light", "what": word}])),
                &open(),
                &no,
                // Each once the ring has rested after the one before.
                n as u64 * LIGHT_REST_US,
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
