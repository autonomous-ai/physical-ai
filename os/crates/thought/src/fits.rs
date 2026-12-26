//! Whether one of the lamp's skills fits this moment (contract 0.326): a short question of its own to
//! the stream's model, beside the steps, so no step waits for it. It is given each skill's own sentence
//! on what it is for, the day so far and the facts of now, and answers with a name or none. Asked when
//! those facts have changed, never by a clock: how long somebody has sat is one of them, in whole
//! minutes. The model thinks a little before it answers ([`pai_mind::route::thinking_first`]): told in
//! the lamp's own words it named the right one in 16 of 18 moments so, and in 13 of 24 without.
use crate::stream::{Call, STEP_WITHIN};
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
    /// When it last did what it is for, by the wall clock.
    pub did_ms: Option<u64>,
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
            })
        })
        .collect()
}

/// What the model is told before the moment: the skills, each with how long ago it was `last` done, then
/// `page`, what memory gives of the day.
pub fn opening(skills: &[Skill], last: impl Fn(&Skill) -> Option<String>, page: &str) -> String {
    let list: Vec<String> = (skills.iter())
        .map(|skill| match last(skill) {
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

/// One question under way.
pub(crate) struct Fitting {
    /// Its number, for its id.
    pub n: u64,
    /// The day and the facts it was told, for the question about the step.
    moment: String,
    page: String,
    /// The skill picked, while its step is being asked.
    of: Option<Skill>,
    call: Call,
}

/// What came of a question.
pub(crate) enum Fits {
    /// Nothing yet.
    Waits,
    /// It asks which step of the skill it picked.
    Asks(Ask),
    /// It ended: the skill and its step, or none; what the model wrote, or why it failed.
    Ended(Option<(Skill, Option<String>)>, Result<String, String>),
}

impl Fitting {
    pub fn ask(
        model: &Arc<dyn Model>,
        opening: &str,
        page: &str,
        moment: String,
        n: u64,
    ) -> (Self, Ask) {
        let ask = asked(opening, &moment);
        let asking = Self {
            n,
            moment,
            page: page.to_owned(),
            of: None,
            call: Call::start(model, ask.clone(), STEP_WITHIN),
        };
        (asking, ask)
    }

    /// Its answer once it has come. A skill with several steps is asked about once more.
    pub fn taken(&mut self, model: &Arc<dyn Model>, skills: &[Skill]) -> Fits {
        let text = match self.call.taken() {
            None => return Fits::Waits,
            Some(Err(why)) => return Fits::Ended(None, Err(why)),
            Some(Ok(text)) => text,
        };
        if let Some(skill) = self.of.take() {
            let step = named(&text, skill.steps.iter().map(String::as_str)).map(str::to_owned);
            // With no step named there is nothing to run.
            return Fits::Ended(step.map(|step| (skill, Some(step))), Ok(text));
        }
        let name = named(&text, skills.iter().map(|skill| skill.name.as_str()));
        let picked = skills
            .iter()
            .find(|skill| Some(skill.name.as_str()) == name);
        match picked {
            Some(skill) if skill.steps.len() > 1 => {
                let told = (STEP.trim())
                    .replace("STEPS", &skill.steps.join(", "))
                    .replace("SKILL", &format!("{}: {}", skill.name, skill.when));
                let ask = asked(&with_page(&told, &self.page), &self.moment);
                self.call = Call::start(model, ask.clone(), STEP_WITHIN);
                self.of = Some(skill.clone());
                Fits::Asks(ask)
            }
            Some(skill) => Fits::Ended(
                Some((skill.clone(), skill.steps.first().cloned())),
                Ok(text),
            ),
            None => Fits::Ended(None, Ok(text)),
        }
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
        let last = |skill: &Skill| (skill.name == "sip-of-water").then(|| "17 min ago".to_owned());
        let told = opening(&skills, last, "What they asked of you:\n1. No water.");
        assert!(told.contains(
            "\n- sip-of-water: A hint to drink. You last did it 17 min ago.\n- posture: They sit badly.\n"
        ));
        assert!(told.ends_with("or with: none\n\nWhat they asked of you:\n1. No water."));
    }
}
