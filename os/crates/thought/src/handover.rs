//! The part of a skill request that only the thinking knows (contract 0.424).
//! A choice refers to the wishes in that question, even if memory changes before the answer.
use crate::stream::View;
use pai_msgs::{TaskAnswer, TaskHandover, memory_asked::TO_ITSELF, memory_page::One};
use serde_json::Value;

const CHOOSES: &str = "Choose then: summary for an answer to say in one or two sentences, verbatim to read it exactly, silent if the work itself is enough. Give only the numbers of wishes that apply to how to do this job. Keep names, private details and other wishes out.";

/// How the thinking hands on a named task: the same at each moment and on every lamp, so it stands in the opening and in no moment.
pub fn how_to_hand_on() -> String {
    format!(
        r#"For a named task choose the answer and wishes in its arguments, like {{"skill":"NAME","then":"summary","wishes":[]}}. {CHOOSES}"#
    )
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    language: Option<String>,
    // Only for rechecking the audience and routing an answer. Never in a prompt.
    person: Option<String>,
    wishes: Vec<One>,
}

impl Choices {
    /// Number only entries in this very moment. An owner’s instructions
    /// can apply in company without becoming material for the worker.
    pub fn install(view: &mut View, language: Option<String>, each: &[One], alone: Option<&str>) {
        let mut choices = Self {
            language,
            ..Default::default()
        };
        if !view.closed && view.in_need_us.is_none() {
            let alone = alone.filter(|_| view.people == 1 && !view.nobody_here);
            choices.person = alone.map(str::to_owned);
            let held = crate::day::held(each, view.wall_ms);
            for (line, one) in view.asked.iter_mut().zip(held) {
                if one.secret
                    || one.text == TO_ITSELF
                    || (one.until_unix_ms.is_some() && view.wall_ms.is_none())
                    || (one.person.is_some() && one.person.as_deref() != alone)
                {
                    continue;
                }
                choices.wishes.push(one.clone());
                *line = format!("Wish {}: {line}", choices.wishes.len());
            }
        }
        view.choices = choices;
    }

    #[cfg(test)]
    pub fn example(
        view: &mut View,
        language: Option<String>,
        wishes: &[pai_msgs::memory_asked::Asked],
        person: Option<&str>,
    ) {
        let each: Vec<_> = wishes
            .iter()
            .map(|w| One {
                person: person.map(str::to_owned),
                by: "somebody".into(),
                text: w.text.clone(),
                secret: w.secret,
                at_unix_ms: w.id,
                until_unix_ms: w.until_unix_ms,
                id: w.when.as_ref().map(|_| w.id),
                when: w.when.clone(),
            })
            .collect();
        view.asked = crate::day::holds(&each, None, view.wall_ms);
        Self::install(view, language, &each, person);
    }

    // This other question never sees the step or its private instructions.
    fn public_wishes(&self, text: &mut String) {
        for (n, wish) in self.wishes.iter().enumerate() {
            text.push_str(&format!("Wish {}: {}\n", n + 1, wish.text));
        }
    }
}

/// Facts at the time of the question. No picture, transcript or page goes to the agent.
#[derive(Clone, Debug)]
pub(crate) struct Seen {
    choices: Choices,
    when: String,
    audience: &'static str,
    talking: bool,
}

impl Seen {
    pub fn at(view: &View) -> Self {
        Self {
            choices: view.choices.clone(),
            when: view.time.clone(),
            audience: match view.people {
                _ if view.closed => "view closed",
                0 if view.nobody_here => "nobody present",
                0 => "nobody in view",
                1 => "one person in view",
                _ => "several people in view",
            },
            talking: view.conversation_open,
        }
    }

    /// Only anonymous observations and eligible wishes, never the first prompt.
    pub fn occasion(&self, facts: &str) -> String {
        let mut text = format!(
            "{} {}. {}\n{}",
            self.when,
            self.audience,
            if self.talking {
                "A conversation is in progress."
            } else {
                ""
            },
            facts
        );
        text.push_str(r#"Return just one JSON object: {"goal":"what to do this time","because":"why now from the facts","then":"summary","wishes":[]}."#);
        text.push_str(&format!(" {CHOOSES}\n"));
        self.choices.public_wishes(&mut text);
        text
    }

    /// A free answer could echo any wish it saw, even one it did not select.
    pub fn still_public(&self, now: &View) -> bool {
        self.choices.person == now.choices.person
            && self
                .choices
                .wishes
                .iter()
                .all(|wish| now.choices.wishes.contains(wish))
    }

    /// A spoken result of the lamp's own initiative has to belong to
    /// the same recognised listener at selection and dispatch.
    pub fn address(&self, now: &View, job: &mut TaskHandover) {
        if !matches!(job.then, Some(TaskAnswer::Verbatim | TaskAnswer::Summary)) {
            return;
        }
        job.for_person = self
            .choices
            .person
            .clone()
            .filter(|id| now.choices.person.as_ref() == Some(id));
        if job.for_person.is_none() {
            job.then = Some(TaskAnswer::Silent);
        }
    }

    pub fn handover(
        &self,
        now: &View,
        age_us: u64,
        reason: Option<&str>,
        args: &Value,
    ) -> Option<TaskHandover> {
        let mut wishes = Vec::new();
        if let Some(numbers) = args.get("wishes") {
            for number in numbers.as_array()? {
                let index = usize::try_from(number.as_u64()?.checked_sub(1)?).ok()?;
                let wish = self.choices.wishes.get(index)?;
                if self.choices.person != now.choices.person || !now.choices.wishes.contains(wish) {
                    return None;
                }
                if !wishes.contains(&wish.text) {
                    wishes.push(wish.text.clone());
                }
            }
        }
        let when = if self.when.is_empty() {
            crate::stream::ago(age_us)
        } else {
            format!("at {}", self.when)
        };
        let conversation = if self.talking {
            ", conversation in progress"
        } else {
            ""
        };
        let reason = reason
            .and_then(brief)
            .unwrap_or("The lamp chose this skill");
        let then = match args.get("then") {
            None => TaskAnswer::Summary,
            Some(value) => serde_json::from_value(value.clone()).ok()?,
        };
        Some(TaskHandover {
            because: Some(format!(
                "{reason} (observed {when}, {}{conversation}). Check again before interrupting.",
                self.audience
            )),
            speaks: Some(self.choices.language.clone().unwrap_or_else(|| "en".into())),
            then: Some(then),
            wishes,
            ..Default::default()
        })
    }
}

pub(crate) fn silent() -> TaskHandover {
    TaskHandover {
        then: Some(TaskAnswer::Silent),
        ..Default::default()
    }
}

pub(crate) fn brief(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty()
        && !text.contains(char::is_control)
        && text.len() <= pai_msgs::SkillsBriefReply::BRIEF_MOST)
        .then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::memory_asked::Asked;
    use serde_json::json;

    #[test]
    fn only_the_wishes_shown_and_still_applicable_may_leave() {
        let mut view = View {
            people: 1,
            wall_ms: Some(100),
            ..View::default()
        };
        let mut wishes = ["Never share", TO_ITSELF, "Expired", "Keep it short"]
            .map(|text| Asked::of_kept(1, text));
        wishes[0].secret = true;
        wishes[2].until_unix_ms = Some(100);
        wishes[3].until_unix_ms = Some(101);
        // One that waits for something is on memory's list and not among those told: it moves no number.
        let mut waits = Asked::of_kept(1, "When I'm back: call");
        waits.when = Some("When I'm back".into());
        let mut wishes = wishes.to_vec();
        wishes.insert(0, waits);
        Choices::example(&mut view, None, &wishes, Some("person-a"));
        let seen = Seen::at(&view);
        let step = view.asked.join("\n");
        assert!(
            how_to_hand_on()
                .contains(r#"{"skill":"NAME","then":"summary","wishes":[]}. Choose then: "#)
        );
        assert_eq!(step.matches("Keep it short").count(), 1);
        assert_eq!(step.matches("Wish 1:").count(), 1);
        assert!(!step.contains("Wish 2:") && !step.contains("Expired"));
        let text = seen.occasion("here");
        assert!(text.contains("Wish 1: Keep it short"));
        for word in ["person-a", TO_ITSELF, "Never share", "Expired"] {
            assert!(!text.contains(word));
        }
        for index in [json!(2), json!(0), json!(-1), json!("invented")] {
            assert!(
                seen.handover(&view, 0, None, &json!({"wishes":[index]}))
                    .is_none()
            );
        }
        let selected = json!({"wishes":[1]});
        assert_eq!(
            seen.handover(&view, 0, None, &selected).unwrap().wishes,
            ["Keep it short"]
        );
        for (people, id, time) in [
            (1, "person-b", Some(100)),
            (2, "person-a", Some(100)),
            (1, "person-a", Some(101)),
            (1, "person-a", None),
        ] {
            view.people = people;
            view.wall_ms = time;
            Choices::example(&mut view, None, &wishes, Some(id));
            assert!(!seen.still_public(&view));
            assert!(seen.handover(&view, 0, None, &selected).is_none());
        }
    }
}
