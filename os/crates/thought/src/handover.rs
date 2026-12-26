//! The part of a skill request that only the thinking knows (contract 0.424).
//! A choice refers to the wishes in that question, even if memory changes before the answer.
use crate::stream::View;
use pai_msgs::{
    TaskAnswer, TaskHandover,
    memory_asked::{Asked, TO_ITSELF},
};
use serde_json::Value;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    enabled: bool,
    language: Option<String>,
    // Only for rechecking the audience. Never in the prompt or request.
    person: Option<String>,
    wishes: Vec<Asked>,
}

impl Choices {
    pub fn new(
        view: &View,
        language: Option<String>,
        room: &[Asked],
        alone: Option<(&str, &[Asked])>,
    ) -> Self {
        let mut choices = Self {
            enabled: true,
            language,
            ..Default::default()
        };
        if view.closed || view.in_need_us.is_some() {
            return choices;
        }
        let personal = alone.filter(|_| view.people == 1 && !view.nobody_here);
        choices.person = personal.map(|(id, _)| id.to_owned());
        let eligible = room
            .iter()
            .chain(personal.into_iter().flat_map(|(_, wishes)| wishes));
        for wish in eligible {
            if !wish.secret
                && wish.text != TO_ITSELF
                && (wish.until_unix_ms.is_none() || view.wall_ms.is_some_and(|now| wish.holds(now)))
            {
                choices.wishes.push(wish.clone());
            }
        }
        choices
    }

    fn tell(&self, text: &mut String) {
        text.push_str(" Choose then: summary for an answer to say in one or two sentences, verbatim to read it exactly, silent if the work itself is enough. Give only the numbers of wishes that apply to how to do this job. Keep names, private details and other wishes out.\n");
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

    pub fn instruction(&self, text: &mut String) {
        if self.choices.enabled {
            text.push_str(r#"
For a named task choose the answer and wishes in its arguments, like {"skill":"NAME","then":"summary","wishes":[]}."#);
            self.choices.tell(text);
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
        self.choices.tell(&mut text);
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
        view.choices = Choices::new(&view, None, &[], Some(("person-a", &wishes)));
        let seen = Seen::at(&view);
        let mut text = String::new();
        seen.instruction(&mut text);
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
            view.choices = Choices::new(&view, None, &[], Some((id, &wishes)));
            assert!(!seen.still_public(&view));
            assert!(seen.handover(&view, 0, None, &selected).is_none());
        }
    }
}
