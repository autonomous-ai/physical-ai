//! Whether one of the lamp's skills fits this moment (contract 0.326): a short question of its own to
//! the stream's model, beside the steps, so no step waits for it. It is given each skill's own sentence
//! on what it is for, the day so far and the facts of now, and answers with a name or none. Asked when
//! those facts have changed, never by a clock: how long somebody has sat is one of them, in whole
//! minutes. The model thinks a little before it answers ([`pai_mind::route::thinking_first`]): told in
//! the lamp's own words it named the right one in 16 of 18 moments so, and in 13 of 24 without.
use crate::stream::Call;
use pai_mind::model::{Ask, Model};
use serde_json::json;
use std::sync::Arc;

/// What it is asked, SKILLS being their list.
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/fits.md");
/// What it is asked next, of a skill with several steps: SKILL and STEPS.
const STEP: &str = include_str!("../../../deploy/robots/lamp/thought/fits-step.md");
/// Its answer when no skill fits.
const NONE: &str = "none";
/// Told when the lamp's health is known and no part of it is told as not working ([`parts_told`]): the report's own words, no verdict.
pub const NONE_DOWN: &str = "No part of you is told as not working now";
/// The longest of a part's own words told beside it, in bytes ([`own_words`]): past it, its name alone.
const STATE_MOST: usize = 64;

/// What the question is told of the lamp's parts as a whole, beside each one that isn't well (`pai_mind::now::Now::words`): that none
/// is told as not working, where its health is known (`self.health`) and is `ok` or a `warn`, and every part that isn't well still works (`warn`,
/// told "Working in you, but not as it should"). `not-feeling-well` is for a part that has failed, and nothing said that none had: on
/// Finn (31 Dec) it was picked with no part told as not working, and with the eyes' service told as "busy or unreachable" and working, a
/// glance away from the lamp the one thing new (#13317, `os/tools/brain-counts/e23-repeat/replay_finn.py --dump`). A part that works
/// but not as it should is named beside it with the first clause of what it says, word for word ([`own_words`]), or by its name alone
/// where that is too long, so the line isn't read as all being as it should: "No part of you is told as not working now (seen: the
/// perception service is busy or unreachable)." It says what the report says and judges no part: some parts report at `warn` what
/// is a failure ("the camera stopped giving pictures"), and "none has failed" beside it was untrue (the Lead, 1 Jan).
pub fn parts_told(world: &serde_json::Value, unwell: &[pai_msgs::SelfUnwell]) -> String {
    let works = |one: &pai_msgs::SelfUnwell| one.level == pai_msgs::Level::Warn;
    let health = world["self"]["health"].as_str();
    let well = health.is_some_and(|code| code == "ok" || code.starts_with("warn"));
    if !well || !unwell.iter().all(works) {
        return String::new();
    }
    let slow: Vec<String> = (unwell.iter())
        .map(|one| match own_words(&one.says) {
            Some(words) => format!("{}: {words}", one.part),
            None => one.part.clone(),
        })
        .collect();
    match slow.is_empty() {
        true => format!("{NONE_DOWN}.\n"),
        false => format!("{NONE_DOWN} ({}).\n", slow.join("; ")),
    }
}

/// A change of the lamp's health (`world/events` `health`) as it is told, its `ref` being the world's code: `ok`, or the level and the
/// worst part (`warn:seen`). In the words of the lines of now (`pai_mind::now::Now::words`), never the code: a part at `warn` still
/// works, and "health (warn:seen)" among what had just happened said only that its health had changed. On Finn on 31 December it
/// stood there 7 s old at 14:30:44, with no part told as not working, and `not-feeling-well` was picked in 30 of 40 asks, and in 17 of
/// 40 beside "No part of you is told as not working now" (#13317). A code of another shape is told as it was.
pub fn health_told(code: &str) -> String {
    let (level, part) = code.split_once(':').unwrap_or((code, ""));
    let told = match (level, part) {
        ("ok", _) => NONE_DOWN.to_lowercase(),
        ("warn", "") => "a part of you is working, but not as it should".to_owned(),
        ("warn", part) => format!("working in you, but not as it should: {part}"),
        ("error" | "stale", "") => "a part of you is not working now".to_owned(),
        ("error" | "stale", part) => format!("not working in you now: {part}"),
        _ => return format!("health ({code})"),
    };
    format!("health: {told}")
}

/// How a part says it is, in its own words: the first clause of what it says, up to a ':', a ';' or a sentence's end, as it is
/// ("the perception service is busy or unreachable: its frames are held back"). None where it is empty or longer than
/// [`STATE_MOST`]. Its own subject stays: "the disk is filling up" is the board's disk, not the board.
fn own_words(says: &str) -> Option<&str> {
    let clause = says.split([':', ';']).next().unwrap_or_default();
    let clause = clause.split(". ").next().unwrap_or_default().trim();
    (!clause.is_empty() && clause.len() <= STATE_MOST).then_some(clause)
}

/// A skill that is on, as `skills/brief` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// Its own sentence on when it is for.
    pub when: String,
    /// What its file asks for in numbers ([`crate::needed`]).
    pub starts: Vec<pai_msgs::SkillStart>,
    /// What it does, for the agent that does it.
    pub does: String,
    /// Its steps by name, for one with several.
    pub steps: Vec<String>,
    /// The fact that tells one of them is so, by its path in `world/state` (contract 0.520).
    pub seen: Vec<(String, String)>,
    /// An agent does it by its page, so `pai-tasks` starts it.
    pub page: bool,
    /// When it last ran, by the wall clock.
    pub did_ms: Option<u64>,
    pub did_parts: Vec<(pai_msgs::DidWhat, pai_msgs::Went)>,
}

impl Skill {
    /// Whether a fact of the world tells of `kind`.
    pub fn tells_of(&self, kind: &str) -> bool {
        self.seen.iter().any(|(its, _)| its == kind)
    }

    /// Whether `kind` tells how the lamp itself is (`self.condition`), and nothing of the room or of anybody in it: for that no better moment comes.
    pub fn is_of_itself(&self, kind: &str) -> bool {
        (self.seen.iter()).any(|(its, path)| its == kind && path == "self.condition")
    }

    /// Whether `kind`, told of at `at_us`, is so still without a break. Where the world says since when it is (`air.dusty_since_us`), one that began later is
    /// another. While a fact isn't said at all nobody knows that it ended.
    pub fn goes_on(&self, kind: &str, at_us: u64, world: &serde_json::Value) -> bool {
        let mut facts = self.seen.iter().filter(|(its, _)| its == kind);
        facts.all(|(_, path)| {
            let at = |path: &str| world.pointer(&format!("/{}", path.replace('.', "/")));
            let said = at(path).and_then(|said| said.as_str());
            let of = path.rsplit_once('.').map_or("", |(of, _)| of);
            let since_us = at(&format!("{of}.{kind}_since_us")).and_then(|since| since.as_u64());
            said.is_none_or(|said| {
                is_said(said, kind) && since_us.is_none_or(|since| since <= at_us)
            })
        })
    }

    /// The skill as it may be picked while the `world` is so: without the kinds that a fact tells of, where that fact doesn't.
    /// Asked which of its kinds is right, the model can't answer "none", and it named one that nobody had seen. None where
    /// no kind is left.
    pub fn as_it_is(&self, world: &serde_json::Value) -> Option<Self> {
        let so = |kind: &String| {
            let mut facts = self.seen.iter().filter(|(its, _)| its == kind);
            facts.all(|(_, path)| {
                let said = world.pointer(&format!("/{}", path.replace('.', "/")));
                (said.and_then(|said| said.as_str())).is_some_and(|said| is_said(said, kind))
            })
        };
        let steps: Vec<String> = self.steps.iter().filter(|kind| so(kind)).cloned().collect();
        (self.steps.is_empty() || !steps.is_empty()).then(|| Self {
            steps,
            ..self.clone()
        })
    }
}

/// Whether a fact that reads `said` says that it is `kind`: "very_stuffy" says that it is stuffy as well.
fn is_said(said: &str, kind: &str) -> bool {
    let stronger = said.strip_suffix(kind).is_some_and(|by| by.ends_with('_'));
    said == kind || stronger
}

/// Both ways the lamp can choose work use the engine's current list.
/// A switch can stay on during a rest after unnoticed suggestions.
/// The engine removes the rest at its deadline and publishes skills/changed.
/// A page that reaches the owner's account (`account`, contract 0.578) is the talk's: its work reaches
/// the account only with a person's line, which the lamp's own start doesn't have.
pub fn available(listed: &pai_msgs::SkillListed) -> bool {
    !listed.camera_waits
        && (!listed.page || !listed.account)
        && listed.rest.is_none()
        && matches!(listed.turned, None | Some(pai_msgs::SkillTurn::On))
}

/// The skills the lamp may start by itself: those that are on and say when they are for (`when`), but
/// one that would be refused, as its owner hasn't said yes to the camera it needs. The lamp's own small
/// acts say none: beside them on one list the model weighed thirty-four without end, and the thinking's
/// own step does them anyway.
pub fn skills(reply: &serde_json::Value) -> Vec<Skill> {
    let listed = reply["skills"].as_array().into_iter().flatten();
    listed
        .filter_map(|listed| serde_json::from_value(listed.clone()).ok())
        .filter(available)
        .filter_map(|listed| {
            Some(Skill {
                name: listed.skill,
                when: listed.when?,
                starts: listed.starts,
                does: listed.does,
                steps: listed.on,
                seen: (listed.kinds.into_iter())
                    .filter_map(|kind| Some((kind.kind, kind.seen?)))
                    .collect(),
                page: listed.page,
                did_ms: listed.did_ms,
                did_parts: listed.did_parts,
            })
        })
        .collect()
}

/// A request is evidence of intent. Only the task list can tell us when
/// we actually saw that page running or finished. Its line_us dates the ask.
#[derive(Debug)]
pub(crate) struct Request {
    ask: String,
    at_us: u64,
    running_us: Option<u64>,
    result: Option<(u64, String)>,
}

fn state(work: &pai_msgs::TaskWork) -> &'static str {
    use pai_msgs::WorkStatus::*;
    match work.status {
        Started => match work.waits_for {
            Some(pai_msgs::WaitsFor::Turn) => "waiting to start",
            Some(pai_msgs::WaitsFor::Person) => "waiting for an answer",
            None => "running",
        },
        Done => "completed",
        Failed if work.why.is_some() => "could not start",
        Failed => "failed",
        Unsure => "start unconfirmed",
        Stopped => "stopped",
    }
}

impl Request {
    pub fn new(ask: String, at_us: u64) -> Self {
        Self {
            ask,
            at_us,
            running_us: None,
            result: None,
        }
    }

    pub fn observe(
        &mut self,
        works: Option<&pai_msgs::TasksProgress>,
        ends: &[crate::stream::Did],
        now_us: u64,
    ) {
        if let Some(did) = ends.iter().find(|did| did.ask == self.ask) {
            self.result
                .get_or_insert_with(|| (did.at_us, did.went.clone()));
        }
        let Some(works) = works else { return };
        let Some(work) = works
            .tasks
            .iter()
            .find(|w| w.ask.as_ref() == Some(&self.ask))
        else {
            if works.since_us > Some(self.at_us) && self.running_us.is_none() {
                self.result
                    .get_or_insert_with(|| (now_us, "not found after restart".into()));
            }
            return;
        };
        use pai_msgs::WorkStatus::*;
        match work.status {
            Started if work.waits_for.is_none() => {
                self.running_us.get_or_insert(now_us);
            }
            Done | Failed | Stopped => {
                let status = state(work);
                if self.result.as_ref().is_none_or(|(_, old)| old != status) {
                    self.result = Some((now_us, status.into()));
                }
            }
            _ => {}
        }
    }
}

/// Name the request and the observations separately. A newer failed
/// request never gets the time or result of an earlier completed job.
pub(crate) fn page_history(
    name: &str,
    request: Option<&Request>,
    works: Option<&pai_msgs::TasksProgress>,
    now_us: u64,
) -> String {
    let ago = |at| crate::stream::ago(now_us.saturating_sub(at));
    let tasks = || {
        works
            .iter()
            .flat_map(|list| &list.tasks)
            .filter(|w| w.skill.as_deref() == Some(name))
    };
    let mut text = String::new();
    if let Some(r) = request {
        text.push_str(&format!("{name}: you asked to start it {}.", ago(r.at_us)));
        if let Some(at) = r.running_us {
            text.push_str(&format!(" First seen running {}.", ago(at)));
        }
        if let Some((at, what)) = &r.result {
            text.push_str(&format!(" Reported {what} {}.", ago(*at)));
        } else if let Some(work) = tasks().find(|w| w.ask.as_ref() == Some(&r.ask)) {
            text.push_str(&format!(" Task status: {}.", state(work)));
        } else {
            text.push_str(" No end reported.");
        }
        text.push('\n');
    }
    if let Some(work) = tasks()
        .filter(|w| request.is_none_or(|r| w.ask.as_ref() != Some(&r.ask)))
        .max_by_key(|w| w.id)
    {
        let when = if work.line_us == 0 {
            "before this boot".into()
        } else {
            ago(work.line_us)
        };
        text.push_str(&format!(
            "{name}: task requested {when}, status {}.\n",
            state(work)
        ));
    }
    text
}

fn part((what, went): &(pai_msgs::DidWhat, pai_msgs::Went)) -> String {
    use pai_msgs::{DidWhat, Went};
    let name = match what {
        DidWhat::Spoke => "speech",
        DidWhat::Moved => "movement",
        DidWhat::Lit => "light",
        DidWhat::StartedTask => "handover",
    };
    let end = match went {
        Went::Did => "completed",
        Went::Dropped => "did not start",
        Went::Failed => "failed",
        Went::Cut => "was stopped",
    };
    format!("{name} {end}")
}

/// What the model is told before the moment: the skills, each with how long ago it was `last` done, or how
/// what its file asks for stands `now`, then `page`, what memory gives of the day.
pub fn opening(
    skills: &[Skill],
    last: impl Fn(&Skill) -> Option<String>,
    now: impl Fn(&Skill) -> Option<String>,
    page: &str,
) -> String {
    let told = |skill: &Skill| match last(skill) {
        Some(ago) if skill.page => format!(
            "- {}: {} You last asked to start it {ago}.",
            skill.name, skill.when
        ),
        Some(ago) if !skill.did_parts.is_empty() => {
            let parts = skill
                .did_parts
                .iter()
                .map(part)
                .collect::<Vec<_>>()
                .join(", ");
            format!("- {}: {} Last run {ago}, {parts}.", skill.name, skill.when)
        }
        Some(ago) => format!("- {}: {} You last did it {ago}.", skill.name, skill.when),
        None => format!("- {}: {}", skill.name, skill.when),
    };
    // When it was last done is one of the numbers.
    let list: Vec<String> = (skills.iter())
        .map(|skill| match now(skill) {
            Some(now) => {
                let mut told = format!("- {}: {} {now}", skill.name, skill.when);
                // Only what went wrong with it: that it was done is told.
                let ended = |(_, went): &(_, pai_msgs::Went)| *went == pai_msgs::Went::Did;
                if !skill.did_parts.iter().all(ended) {
                    let parts: Vec<String> = skill.did_parts.iter().map(part).collect();
                    told.push_str(&format!(" Of its last run: {}.", parts.join(", ")));
                }
                told
            }
            None => told(skill),
        })
        .zip(skills)
        .map(|(told, skill)| match seen_now(skill) {
            Some(seen) => format!("{told} Now: {seen}."),
            None => told,
        })
        .collect();
    with_page(
        &pai_mind::robot::asked(PROMPT.trim()).replace("SKILLS", &list.join("\n")),
        page,
    )
}

/// Those of its kinds that a fact of the world tells of and that are offered, as that fact holds ([`Skill::as_it_is`]): "air.feel
/// says stuffy (met)". None with none. Without it, a skill whose fact held was told only by its own sentence, with nothing to
/// say that the air was stuffy just then: Kai, 30 Dec, 73 questions with stuffy air and none picked.
fn seen_now(skill: &Skill) -> Option<String> {
    let held: Vec<String> = (skill.seen.iter())
        .filter(|(kind, _)| skill.steps.contains(kind))
        .map(|(kind, path)| format!("{path} says {kind} (met)"))
        .collect();
    (!held.is_empty()).then(|| held.join("; "))
}

fn with_page(told: &str, page: &str) -> String {
    match page.is_empty() {
        true => told.to_owned(),
        false => format!("{told}\n\n{page}"),
    }
}

/// The skill named in `answer`, among `skills`: its first word, whatever marks are around it.
fn named<'a>(answer: &str, mut names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let word = answer.trim_start_matches(|c: char| !c.is_alphanumeric());
    let end = word.find(|c: char| !(c.is_alphanumeric() || c == '-' || c == '_'));
    let word = &word[..end.unwrap_or(word.len())];
    names.find(|name| *name == word)
}

/// Why now, as `answer` says it behind the name: one line, as long as any other of a skill's.
fn why_of(answer: &str) -> Option<String> {
    let (_, why) = answer.trim().lines().next()?.split_once(':')?;
    let why = why.trim_matches(|c: char| c.is_whitespace() || c == '*' || c == '`');
    let most = pai_msgs::SkillsBriefReply::BRIEF_MOST;
    let cut = (0..=most.min(why.len()))
        .rev()
        .find(|at| why.is_char_boundary(*at))?;
    let why = &why[..cut];
    (!why.is_empty() && !why.contains(char::is_control)).then(|| why.to_owned())
}

/// One question under way.
pub(crate) struct Fitting {
    /// Its number, for its id.
    pub n: u64,
    /// The day and the facts it was told, for the question about the step.
    moment: String,
    page: String,
    /// The skill picked and why, while its step is being asked.
    of: Option<Box<Pick>>,
    /// A page job is worded in a new conversation without the day or the picker's reply.
    job: Option<Box<Pick>>,
    public: String,
    /// The skills it was asked about, by name: the day tells of others too, and an answer may name one.
    offered: Vec<String>,
    call: Call,
}

/// What came of a question.
pub(crate) enum Fits {
    /// Nothing yet.
    Waits,
    /// It asks which step of the skill it picked.
    Asks(Ask),
    /// It ended: what it picked, or none; what the model wrote, or why it failed.
    Ended(Option<Box<Pick>>, Result<String, String>),
}

/// A skill picked for the moment.
pub(crate) struct Pick {
    pub skill: Skill,
    pub job: serde_json::Value,
    pub step: Option<String>,
    /// Why now, in the model's own words, for the line it says ([`pai_msgs::MindTalk::WHY`]).
    pub why: Option<String>,
}

impl Fitting {
    pub fn ask(
        model: &Arc<dyn Model>,
        opening: &str,
        page: &str,
        moment: String,
        public: String,
        n: u64,
        offered: Vec<String>,
    ) -> (Self, Ask) {
        let ask = asked(opening, &moment);
        let asking = Self {
            n,
            moment,
            page: page.to_owned(),
            of: None,
            job: None,
            public,
            offered,
            call: Call::as_long_as_it_takes(model, ask.clone()),
        };
        (asking, ask)
    }

    fn chosen(&mut self, model: &Arc<dyn Model>, mut pick: Box<Pick>, text: String) -> Fits {
        if !pick.skill.page {
            return Fits::Ended(Some(pick), Ok(text));
        }
        // Nothing from the private conversation may become instructions to the
        // worker. Even a multi-step choice carries only an installed step name.
        pick.why = None;
        let step = pick.step.as_deref().unwrap_or_default();
        let job = format!(
            "You picked one of your skills, {}. {} {}",
            pick.skill.name, pick.skill.does, step
        );
        let ask = asked(&job, &self.public);
        self.call = Call::as_long_as_it_takes(model, ask.clone());
        self.job = Some(pick);
        Fits::Asks(ask)
    }

    pub fn taken(&mut self, model: &Arc<dyn Model>, skills: &[Skill]) -> Fits {
        let result = match self.call.taken() {
            None => return Fits::Waits,
            Some(result) => result,
        };
        if let Some(mut pick) = self.job.take() {
            // No answer isn't a yes: work nobody could word doesn't begin.
            let text = match result {
                Err(why) => return Fits::Ended(None, Err(why)),
                Ok(text) => text,
            };
            pick.job = crate::find::object(&text).unwrap_or_default();
            let said = |key: &str| pick.job[key].as_str().and_then(crate::handover::brief);
            if said("goal").is_none() {
                let why = format!("no job for {} in the answer", pick.skill.name);
                return Fits::Ended(None, Err(why));
            }
            pick.why = said("because").map(str::to_owned);
            return Fits::Ended(Some(pick), Ok(text));
        }
        let text = match result {
            Err(why) => return Fits::Ended(None, Err(why)),
            Ok(text) => text,
        };
        if let Some(mut pick) = self.of.take() {
            let names = pick.skill.steps.iter().map(String::as_str);
            let Some(step) = named(&text, names) else {
                return Fits::Ended(None, Ok(text));
            };
            pick.step = Some(step.to_owned());
            return self.chosen(model, pick, text);
        }
        let name = named(&text, self.offered.iter().map(String::as_str));
        let Some(skill) = skills
            .iter()
            .find(|skill| Some(skill.name.as_str()) == name)
        else {
            return Fits::Ended(None, Ok(text));
        };
        let choice = Box::new(Pick {
            skill: skill.clone(),
            step: skill.steps.first().cloned(),
            why: why_of(&text),
            job: serde_json::Value::Null,
        });
        if skill.steps.len() > 1 {
            let told = pai_mind::robot::asked(STEP.trim())
                .replace("STEPS", &skill.steps.join(", "))
                .replace("SKILL", &format!("{}: {}", skill.name, skill.when));
            let ask = asked(&with_page(&told, &self.page), &self.moment);
            self.call = Call::as_long_as_it_takes(model, ask.clone());
            self.of = Some(choice);
            return Fits::Asks(ask);
        }
        self.chosen(model, choice, text)
    }
}

fn asked(opening: &str, moment: &str) -> Ask {
    Ask {
        messages: vec![
            json!({"role": "system", "content": opening}),
            json!({"role": "user", "content": moment}),
        ],
        ..Ask::default()
    }
    // Nobody gives it up by the clock.
    .of("whether a skill fits", 1_000)
}

/// Whether an answer names nothing on purpose, not a skill that isn't there.
pub(crate) fn is_none(answer: &str) -> bool {
    named(&answer.to_lowercase(), [NONE].into_iter()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part's own words are its first clause as it says it, its subject and all; none where that is empty or too long.
    #[test]
    fn a_part_says_how_it_is_in_its_first_clause() {
        for (says, words) in [
            (
                "the perception service is busy or unreachable: its frames are held back",
                Some("the perception service is busy or unreachable"),
            ),
            (
                "seated: the elbow sat down hot twice in an hour",
                Some("seated"),
            ),
            (
                "the disk is filling up: 12% of it is free",
                Some("the disk is filling up"),
            ),
            (
                "Schedule is full. Read unscheduled_skills for the pages without a time",
                Some("Schedule is full"),
            ),
            ("no sound reaches it", Some("no sound reaches it")),
            (
                "its elbow pushed as hard as it may and did not move, in two long rests' tries: the lamp stays folded",
                None,
            ),
            ("", None),
        ] {
            assert_eq!(own_words(says), words, "{says}");
        }
    }

    /// A kind that a fact tells of is offered only while it does, and a skill with none left isn't: leaned in for half an hour with
    /// "sit back" off and no reading of how they sit, posture is nobody's choice (Reviewer 4 on #13038).
    #[test]
    fn a_kind_is_offered_only_where_its_fact_is() {
        let listed = |on: &[&str]| {
            let kinds: Vec<_> = (["neck", "trunk"].iter())
                .map(|kind| json!({"kind": kind, "skill": "posture-alone", "turned": "on", "seen": "signals.desk.posture.region"}))
                .chain([json!({"kind": "leaning_in", "skill": "sit-back", "turned": "on"})])
                .collect();
            skills(
                &json!({"skills": [{"skill": "posture", "does": "Says it.", "when": "They sit badly.", "turned": "on",
                "on": on, "kinds": kinds}]}),
            )
        };
        let of = |on: &[&str], signals| {
            let world = json!({"signals": signals});
            listed(on)[0].as_it_is(&world).map(|skill| skill.steps)
        };
        let all = ["leaning_in", "neck", "trunk"];
        let neck = json!({"desk": {"posture": {"region": "neck"}}});
        assert_eq!(of(&all, neck.clone()).unwrap(), ["leaning_in", "neck"]);
        assert_eq!(of(&all, json!({"desk": {}})).unwrap(), ["leaning_in"]);
        assert_eq!(of(&all, json!(null)).unwrap(), ["leaning_in"]);
        assert_eq!(of(&["neck", "trunk"], neck).unwrap(), ["neck"]);
        assert_eq!(of(&["neck", "trunk"], json!({"desk": {}})), None);
    }

    /// By a whole message of the world, as `pai-world` writes it: dust lies beside `signals`, and looked for in them it was never
    /// found, so the lamp said "stuffy" of it in 10 of 10 plays (28 Dec).
    #[test]
    fn dust_is_found_where_the_world_says_it() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
        let seen = |skill: &str| -> Vec<(String, String)> {
            let file = std::fs::read_to_string(folder.join(skill).join("skill.toml")).unwrap();
            let (_, seen) = file.split_once("\n[seen]\n").unwrap();
            let lines = seen.lines().take_while(|line| line.contains(" = "));
            let lines = lines.map(|line| line.split_once(" = ").unwrap());
            lines
                .map(|(kind, path)| (kind.to_owned(), path.trim_matches('"').to_owned()))
                .collect()
        };
        let air = Skill {
            steps: vec!["stuffy".into(), "dusty".into()],
            seen: seen("stuffy-air"),
            ..Skill::default()
        };
        let mut world: pai_msgs::WorldView = serde_json::from_value(json!({
            "people_in_view": 1, "known_in_view": 0, "facing_lamp": 1, "someone_talking": false,
            "talking_to": "unknown", "voices_recent": 0, "conversation_open": false,
            "window_left_ms": 0, "tasks_running": 0, "privacy": "open", "muted": false,
            "quiet_hours": false, "room": "quiet", "at_ms": 1, "seq": 1
        }))
        .unwrap();
        let (dusty, clean) = (pai_msgs::AirDust::Dusty, pai_msgs::AirDust::NotElevated);
        for (feel, dust, kinds) in [
            ("fine", dusty, &["dusty"][..]),
            ("stuffy", clean, &["stuffy"]),
            ("very_stuffy", clean, &["stuffy"]),
            ("very_stuffy", dusty, &["stuffy", "dusty"]),
            // Nobody is told of air that is neither, whatever made the thinking think of it.
            ("fine", clean, &[]),
            ("unknown", clean, &[]),
        ] {
            let said = json!({"feel": feel, "dust": dust});
            world.air = Some(serde_json::from_value(said).unwrap());
            let told = serde_json::to_value(&world).unwrap();
            let steps = air.as_it_is(&told).map_or(Vec::new(), |skill| skill.steps);
            assert_eq!(steps, kinds, "{feel} {dust:?}");
        }
        // And how they sit: with their head up, in good air, there's nothing to ask. As the world writes it, from the eyes' own word.
        let sits = Skill {
            steps: vec!["leaning_in".into(), "neck".into()],
            seen: seen("posture"),
            ..Skill::default()
        };
        let read = json!({"region": "neck"});
        for (state, posture, kinds) in [
            (pai_msgs::Activity::LeaningIn, None, &["leaning_in"][..]),
            (
                pai_msgs::Activity::LeaningIn,
                Some(&read),
                &["leaning_in", "neck"],
            ),
            (pai_msgs::Activity::HeadDown, Some(&read), &["neck"]),
            (pai_msgs::Activity::AtDesk, None, &[]),
            (pai_msgs::Activity::Away, None, &[]),
        ] {
            let told = json!({"signals": {"desk": {"state": state, "posture": posture}}});
            let steps = sits.as_it_is(&told).map_or(Vec::new(), |skill| skill.steps);
            assert_eq!(steps, kinds, "{state:?}");
        }
    }

    /// As the files on the lamp have it, by a whole message of the world: a lamp of which nothing has failed isn't asked whether it feels ill, nor one with
    /// somebody there whether its light may go out. Told once it goes on through a word of the world without a beginning; a second part that fails is another.
    #[test]
    fn what_ails_it_and_an_empty_room_are_facts_of_the_world() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../skills");
        let of = |name: &str, kind: &str, path: &str| {
            let file = std::fs::read_to_string(folder.join(name).join("skill.toml")).unwrap();
            assert!(
                file.contains(&format!("[was]\n{kind} = \"{name}\"\n")),
                "{name}"
            );
            assert!(
                file.contains(&format!("[seen]\n{kind} = \"{path}\"\n")),
                "{name}"
            );
            assert!(file.contains(&format!("on = \"{kind}\"\n")), "{name}");
            Skill {
                name: name.into(),
                steps: vec![kind.into()],
                seen: vec![(kind.into(), path.into())],
                ..Skill::default()
            }
        };
        let ill = of("not-feeling-well", "failed", "self.condition");
        let out = of("light-out", "nobody", "self.light_for");
        let world = |lamp: serde_json::Value| {
            let lamp: pai_msgs::WorldSelf = serde_json::from_value(lamp).unwrap();
            json!({ "self": serde_json::to_value(lamp).unwrap() })
        };
        for (lamp, feels_ill, goes_out) in [
            (json!({}), false, false),
            (json!({"condition": "well"}), false, false),
            (json!({"condition": "failed"}), true, false),
            (json!({"light_for": "somebody"}), false, false),
            (json!({"light_for": "nobody"}), false, true),
        ] {
            let world = world(lamp);
            assert_eq!(ill.as_it_is(&world).is_some(), feels_ill, "{world}");
            assert_eq!(out.as_it_is(&world).is_some(), goes_out, "{world}");
        }
        for (lamp, goes_on) in [
            (json!({}), true),
            (json!({"condition": "failed"}), true),
            (json!({"condition": "failed", "failed_since_us": 90}), true),
            (
                json!({"condition": "failed", "failed_since_us": 110}),
                false,
            ),
            (json!({"condition": "well"}), false),
        ] {
            assert_eq!(
                ill.goes_on("failed", 100, &world(lamp.clone())),
                goes_on,
                "{lamp}"
            );
        }
        // Out by the skill nobody says whom it burns for: it is over as somebody has come.
        assert!(out.goes_on("nobody", 100, &world(json!({}))));
        assert!(!out.goes_on("nobody", 100, &world(json!({"light_for": "somebody"}))));
    }

    /// A kind whose fact holds is told so beside the skill's own sentence, as a met number is, for any skill that has one: else
    /// nothing in the line said the air was stuffy, and Kai left it unpicked 73 times (30 Dec).
    #[test]
    fn a_fact_that_holds_is_told_as_met() {
        let reply = json!({"skills": [
            {"skill": "stuffy-air", "does": "Says so.", "when": "The air is stuffy or dusty.", "turned": "on",
             "on": ["stuffy", "dusty"], "kinds": [
                {"kind": "stuffy", "skill": "stuffy-air", "turned": "on", "seen": "air.feel"},
                {"kind": "dusty", "skill": "stuffy-air", "turned": "on", "seen": "air.dust"}]},
            {"skill": "posture", "does": "Says it.", "when": "They sit badly.", "turned": "on",
             "on": ["neck", "trunk"], "kinds": [
                {"kind": "neck", "skill": "posture", "turned": "on", "seen": "signals.desk.posture.region"},
                {"kind": "trunk", "skill": "posture", "turned": "on", "seen": "signals.desk.posture.region"}]},
            {"skill": "sip-of-water", "does": "Turns to you.", "when": "A hint to drink.", "turned": "on"},
        ]});
        let world = json!({"air": {"feel": "very_stuffy", "dust": "not_elevated"},
            "signals": {"desk": {"posture": {"region": "neck"}}}});
        let offered: Vec<Skill> = (skills(&reply).iter())
            .filter_map(|skill| skill.as_it_is(&world))
            .collect();
        let told = opening(&offered, |_| Some("2 h ago".into()), |_| None, "");
        assert!(
            told.contains("- stuffy-air: The air is stuffy or dusty. You last did it 2 h ago. Now: air.feel says stuffy (met).\n"),
            "{told}"
        );
        assert!(told.contains("- posture: They sit badly. You last did it 2 h ago. Now: signals.desk.posture.region says neck (met).\n"), "{told}");
        assert!(
            told.contains("- sip-of-water: A hint to drink. You last did it 2 h ago.\n"),
            "{told}"
        );
        assert!(
            !told.contains("dusty (met)") && !told.contains("trunk (met)"),
            "{told}"
        );
    }

    #[test]
    fn a_name_is_the_first_word_whatever_marks_are_around_it() {
        let names = ["sip-of-water", "seen-drink", "seen"];
        let of = |answer: &str| named(answer, names.into_iter());
        assert_eq!(of("sip-of-water"), Some("sip-of-water"));
        assert_eq!(of("**seen-drink**\nThey drank."), Some("seen-drink"));
        assert_eq!(of("- `seen`."), Some("seen"));
        for none in ["none", "sip-of-tea", "It is sip-of-water", "", "---"] {
            assert_eq!(of(none), None, "{none}");
        }
        assert!(is_none("None."));
        assert!(!is_none("sip-of-tea"));
        assert!(is_none("none: they've only just sat down."));
    }

    #[test]
    fn why_it_was_picked_is_what_stands_behind_the_name() {
        let why = |answer: &str| why_of(answer);
        let eyes = Some("they rubbed their eyes a minute ago.".to_owned());
        assert_eq!(
            why("rest-your-eyes: they rubbed their eyes a minute ago."),
            eyes
        );
        assert_eq!(
            why("**rest-your-eyes:** they rubbed their eyes a minute ago.\nMore."),
            eyes
        );
        for none in ["rest-your-eyes", "rest-your-eyes:", ""] {
            assert_eq!(why(none), None, "{none}");
        }
        assert_eq!(why(&format!("a: {}", "é".repeat(400))).unwrap().len(), 300);
    }

    #[test]
    fn what_was_said_and_what_was_stopped_stand_beside_the_same_time() {
        let listed = serde_json::json!({"skills": [{
            "skill": "water", "does": "Drink.", "when": "Thirsty.", "asked": false, "page": false,
            "did_ms": 42, "did_parts": [["spoke","did"],["moved","cut"]]
        }]});
        let skills = skills(&listed);
        let told = opening(&skills, |_| Some("3 min ago".into()), |_| None, "");
        assert!(
            told.contains("Last run 3 min ago, speech completed, movement was stopped."),
            "{told}"
        );
        assert!(!told.contains("You last did it"));
    }

    #[test]
    fn each_question_names_its_place_once() {
        assert_eq!(PROMPT.matches("SKILLS").count(), 1);
        assert_eq!(STEP.matches("SKILL").count(), 1);
        assert_eq!(STEP.matches("STEPS").count(), 1);
    }

    /// The thinking has the list from the world: a page that reaches an account isn't there to pick by that one either, and is the talk's. Joined without it, each
    /// such page would have counted as one that needs nobody's word (Sounds on #13392, 1 January).
    #[test]
    fn a_page_that_reaches_an_account_is_not_picked_by_the_worlds_list_either() {
        let listed: Vec<pai_msgs::SkillListed> = serde_json::from_value(json!([
            {"skill": "morning-mail", "does": "The mail.", "when": "Once a morning.", "turned": "on", "page": true, "account": true},
            {"skill": "act-it-out", "does": "Acts it out.", "when": "They tell a story.", "turned": "on", "page": true},
        ]))
        .unwrap();
        let can = serde_json::to_value(pai_msgs::WorldCan::of(&listed)).unwrap();
        let can: pai_msgs::WorldCan = serde_json::from_value(can).unwrap();
        let by_world = can.listed(&pai_msgs::SkillNow::of(&listed));
        let names: Vec<String> = skills(&json!({"skills": by_world}))
            .into_iter()
            .map(|skill| skill.name)
            .collect();
        assert_eq!(names, ["act-it-out"]);
    }

    /// Those that are off, for good or until tomorrow, and those that say no moment aren't there to pick.
    #[test]
    fn only_a_skill_that_is_on_may_be_picked() {
        let reply = json!({"brief": null, "skills": [
            {"skill": "sip-of-water", "does": "Turns to you.", "when": "A hint to drink.", "turned": "on"},
            {"skill": "posture", "does": "Says it.", "when": "They sit badly.", "turned": "on", "on": ["neck", "trunk"]},
            {"skill": "stand-up", "does": "Get up.", "when": "They sat long.", "turned": "off"},
            {"skill": "wind-down", "does": "Good night.", "when": "It is late.", "turned": "off_until_tomorrow"},
            {"skill": "smoky-air", "does": "Warns of smoke.", "turned": "on"},
            {"skill": "find-it", "does": "Looks for it.", "when": "It is lost.", "turned": "on", "camera_waits": true},
            {"skill": "morning-mail", "does": "The mail.", "when": "Once a morning.", "turned": "on", "page": true},
            {"skill": "inbox-at-noon", "does": "Reads mail.", "when": "At noon.", "turned": "on", "page": true, "account": true},
            {"skill": "music-sway", "does": "It sways."},
        ]});
        let skills = skills(&reply);
        let names: Vec<&str> = skills.iter().map(|skill| skill.name.as_str()).collect();
        assert_eq!(names, ["sip-of-water", "posture", "morning-mail"]);
        assert_eq!(skills[1].steps, ["neck", "trunk"]);
        assert!(skills[2].page && !skills[0].page);
        let last = |skill: &Skill| (skill.name != "posture").then(|| "17 min ago".to_owned());
        let told = opening(
            &skills,
            last,
            |_| None,
            "What they asked of you:\n1. No water.",
        );
        assert!(told.contains(
            "\n- sip-of-water: A hint to drink. You last did it 17 min ago.\n- posture: They sit badly.\n"
        ));
        assert!(told.contains("Once a morning. You last asked to start it 17 min ago."));
        let without_page = opening(&skills, last, |_| None, "");
        assert!(without_page.contains("or with: none"));
        assert_eq!(
            told,
            format!("{without_page}\n\nWhat they asked of you:\n1. No water.")
        );
    }
}
