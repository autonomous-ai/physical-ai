//! Offer the available choices and say what stands in the way of those a person can restore.
use super::{Read, acts, tasks};
use crate::WorkPlaces;
use serde_json::Value;

/// The task service distinguishes an empty list from a first look still under way.
/// Name computers before filtering, so two of the same name never swap places.
pub(crate) fn work_places(answer: &Value) -> WorkPlaces {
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
    // Dropping an offline destination could send a named job to the default instead.
    // pai-tasks checks the actual destination again at handover.
    computers.retain(|pc| !pc.agents.is_empty());
    WorkPlaces {
        names: pai_msgs::places(&computers),
        offline: computers
            .into_iter()
            .filter(|pc| pc.online == Some(false))
            .map(|pc| pc.name)
            .collect(),
        lamp_agent: settled.then_some(lamp),
    }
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
        let available =
            |name: &str| (body || !needs(name, "body")) && (!no_lamp || !needs(name, "lamp_agent"));
        read.skills.retain_mut(|skill| {
            if !available(&skill.skill) {
                return false;
            }
            if read.camera_waits.contains(&skill.skill) {
                let description = &mut skill.declared["function"]["description"];
                *description = format!(
                    "{}{}",
                    description.as_str().unwrap_or_default(),
                    tasks::CAMERA_WAITS
                )
                .into();
            } else if !camera && needs(&skill.skill, "camera") {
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
        read.paged.retain_mut(|page| {
            if no_lamp || !available(&page.skill) {
                return false;
            }
            // A page can be scheduled for later. Today's slide says nothing about then.
            if !camera && needs(&page.skill, "camera") {
                page.does
                    .push_str(" Your camera is closed now. It must be open when this skill runs.");
            }
            true
        });
        Self {
            camera,
            remote_only: no_lamp && !read.places.is_empty(),
            no_destination: no_lamp && read.places.is_empty(),
            known_skills,
        }
    }

    pub(super) fn keep(&self, tools: &mut Vec<Value>, offline: &[String]) {
        tools.retain_mut(|tool| match tool["function"]["name"].as_str() {
            // An empty selection mustn't restore the fallback for an unread catalogue.
            Some(acts::RUN_SKILL) => !self.known_skills,
            Some(tasks::START_TASK) => {
                let on = &mut tool["function"]["parameters"]["properties"]["on"];
                if self.remote_only && let Some(places) = on["enum"].as_array_mut() {
                    places.retain(|place| place != pai_msgs::ROBOT);
                }
                if !offline.is_empty() {
                    let description = on["description"].as_str().unwrap_or_default();
                    let names = serde_json::json!(offline);
                    on["description"] = format!(
                        "{description} Offline now: {names}. Keep the computer they named even when it is offline."
                    ).into();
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
            assert_eq!(work_places(&answer), WorkPlaces::default());
        }
        let reply = json!({"targets":[
            {"alias":"lamp","engine":"hermes","installed":false},
            {"alias":"office","engine":"codex","name":"Desk","status":"offline"},
            {"alias":"other","name":"Desk","engine":"claude"},
            {"alias":"empty","engine":"codex","installed":false}
        ]});
        assert_eq!(
            work_places(&reply),
            WorkPlaces {
                names: vec!["Desk".into(), "Desk 2".into()],
                offline: vec!["Desk".into()],
                lamp_agent: Some(false)
            }
        );
        assert_eq!(
            work_places(&json!({"targets":[]})),
            WorkPlaces {
                lamp_agent: Some(false),
                ..Default::default()
            }
        );
    }
}
