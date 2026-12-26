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

/// A skill that is on, as `skills/brief` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    /// Its own sentence on when it is for.
    pub when: String,
    /// What it does, for the agent that does it.
    pub does: String,
    /// Its steps by name, for one with several.
    pub steps: Vec<String>,
    /// An agent does it by its page, so `pai-tasks` starts it.
    pub page: bool,
    /// When it last ran, by the wall clock.
    pub did_ms: Option<u64>,
    pub did_parts: Vec<(pai_msgs::DidWhat, pai_msgs::Went)>,
}

/// The skills the lamp may start by itself: those that are on and say when they are for (`when`), but
/// one that would be refused, as its owner hasn't said yes to the camera it needs. The lamp's own small
/// acts say none: beside them on one list the model weighed thirty-four without end, and the thinking's
/// own step does them anyway.
pub fn skills(reply: &serde_json::Value) -> Vec<Skill> {
    let listed = reply["skills"].as_array().into_iter().flatten();
    listed
        .filter_map(|listed| serde_json::from_value(listed.clone()).ok())
        .filter(|listed: &pai_msgs::SkillListed| {
            !listed.camera_waits && matches!(listed.turned, None | Some(pai_msgs::SkillTurn::On))
        })
        .filter_map(|listed| {
            Some(Skill {
                name: listed.skill,
                when: listed.when?,
                does: listed.does,
                steps: listed.on,
                page: listed.page,
                did_ms: listed.did_ms,
                did_parts: listed.did_parts,
            })
        })
        .collect()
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

/// What the model is told before the moment: the skills, each with how long ago it was `last` done, then
/// `page`, what memory gives of the day.
pub fn opening(skills: &[Skill], last: impl Fn(&Skill) -> Option<String>, page: &str) -> String {
    let list: Vec<String> = (skills.iter())
        .map(|skill| match last(skill) {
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
        })
        .collect();
    with_page(&PROMPT.trim().replace("SKILLS", &list.join("\n")), page)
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
    ) -> (Self, Ask) {
        let ask = asked(opening, &moment);
        let asking = Self {
            n,
            moment,
            page: page.to_owned(),
            of: None,
            job: None,
            public,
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
            if let Ok(text) = &result {
                pick.job = serde_json::from_str(text.trim()).unwrap_or_default();
                pick.why = pick.job["because"]
                    .as_str()
                    .and_then(crate::handover::brief)
                    .map(str::to_owned);
            }
            return Fits::Ended(Some(pick), result);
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
        let name = named(&text, skills.iter().map(|skill| skill.name.as_str()));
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
            let told = (STEP.trim())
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
        tools: Vec::new(),
    }
}

/// Whether an answer names nothing on purpose, not a skill that isn't there.
pub(crate) fn is_none(answer: &str) -> bool {
    named(&answer.to_lowercase(), [NONE].into_iter()).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let told = opening(&skills, |_| Some("3 min ago".into()), "");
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
            {"skill": "music-sway", "does": "It sways."},
        ]});
        let skills = skills(&reply);
        let names: Vec<&str> = skills.iter().map(|skill| skill.name.as_str()).collect();
        assert_eq!(names, ["sip-of-water", "posture", "morning-mail"]);
        assert_eq!(skills[1].steps, ["neck", "trunk"]);
        assert!(skills[2].page && !skills[0].page);
        let last = |skill: &Skill| (skill.name != "posture").then(|| "17 min ago".to_owned());
        let told = opening(&skills, last, "What they asked of you:\n1. No water.");
        assert!(told.contains(
            "\n- sip-of-water: A hint to drink. You last did it 17 min ago.\n- posture: They sit badly.\n"
        ));
        assert!(told.contains("Once a morning. You last asked to start it 17 min ago."));
        let without_page = opening(&skills, last, "");
        assert!(without_page.contains("or with: none"));
        assert_eq!(
            told,
            format!("{without_page}\n\nWhat they asked of you:\n1. No water.")
        );
    }
}
