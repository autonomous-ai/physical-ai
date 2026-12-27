//! Select what can start from the facts already read for this question.
use super::{Read, acts, tasks};
use serde_json::Value;

/// The task service distinguishes an empty list from a first look still under way.
/// Name computers before filtering, so two of the same name never swap places.
pub(crate) fn work_places(answer: &Value) -> (Vec<String>, Option<bool>) {
    let Some(targets) = answer["targets"].as_array() else {
        return Default::default();
    };
    let lamp = targets.iter().any(|target| {
        target["alias"] == pai_msgs::OWN_TARGET
            && target["installed"] != false
            && target["engine"]
                .as_str()
                .is_some_and(|name| !name.is_empty())
    });
    let settled = lamp || !matches!(answer["lamp"].as_str(), Some("starting" | "installing"));
    let mut computers = pai_msgs::computers(answer);
    computers.retain(|pc| pc.online != Some(false) && !pc.agents.is_empty());
    (pai_msgs::places(&computers), settled.then_some(lamp))
}

pub(super) struct Offer {
    pub(super) camera: bool,
    remote_only: bool,
    no_destination: bool,
    known_skills: bool,
}

impl Offer {
    pub(super) fn select(read: &mut Read, acts: &pai_msgs::ActLibrary) -> Self {
        let camera =
            crate::see::refused(read.world.as_ref(), None, true) != crate::see::why::CLOSED;
        let body = acts.available.is_none_or(|parts| parts.body);
        let no_lamp = read.lamp_agent == Some(false);
        let known_skills =
            !read.skills.is_empty() || !read.paged.is_empty() || read.requires.is_object();
        let needs = |name: &str, part: &str| {
            read.requires[name]
                .as_array()
                .is_some_and(|parts| parts.iter().any(|v| v == part))
        };
        let available = |name: &str| {
            (body || !needs(name, "body"))
                && (camera || !needs(name, "camera"))
                && (!no_lamp || !needs(name, "lamp_agent"))
        };
        read.skills.retain_mut(|skill| {
            if !available(&skill.skill) || read.camera_waits.contains(&skill.skill) {
                return false;
            }
            // A watch already under way can still be turned off.
            if !camera && needs(&skill.skill, "watch") {
                let turn = &mut skill.declared["function"]["parameters"]["properties"]["turn"];
                let Some(choices) = turn.get_mut("enum").and_then(Value::as_array_mut) else {
                    return false;
                };
                choices.retain(|choice| choice == "off");
                return !choices.is_empty();
            }
            true
        });
        // A page always goes to the lamp, even with a computer paired.
        read.paged
            .retain(|page| !no_lamp && !page.camera_waits && available(&page.skill));
        Self {
            camera,
            remote_only: no_lamp && !read.places.is_empty(),
            no_destination: no_lamp && read.places.is_empty(),
            known_skills,
        }
    }

    pub(super) fn keep(&self, tools: &mut Vec<Value>) {
        tools.retain_mut(|tool| match tool["function"]["name"].as_str() {
            // An empty selection mustn't restore the fallback for an unread catalogue.
            Some(acts::RUN_SKILL) => !self.known_skills,
            Some(tasks::START_TASK) => {
                if self.remote_only {
                    let on = &mut tool["function"]["parameters"]["properties"]["on"];
                    if let Some(places) = on["enum"].as_array_mut() {
                        places.retain(|place| place != pai_msgs::ROBOT);
                    }
                }
                !self.no_destination
            }
            _ => true,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn an_empty_list_is_not_a_missing_answer_and_computers_keep_their_names() {
        for answer in [
            json!({}),
            json!({"targets":[],"lamp":"starting"}),
            json!({"targets":[],"lamp":"installing"}),
        ] {
            assert_eq!(work_places(&answer), (vec![], None));
        }
        let reply = json!({"targets":[
            {"alias":"lamp","engine":"hermes","installed":false},
            {"alias":"office","engine":"codex","name":"Desk","status":"offline"},
            {"alias":"other","name":"Desk","engine":"claude"},
            {"alias":"empty","engine":"codex","installed":false}
        ]});
        assert_eq!(work_places(&reply), (vec!["Desk 2".into()], Some(false)));
        assert_eq!(work_places(&json!({"targets":[]})), (vec![], Some(false)));
    }
}
