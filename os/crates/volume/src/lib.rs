//! The speaker's volume: what the lamp can be asked of it, and the doing (docs/volume.md).
//!
//! The talker's model asks for a function by name and supplies nothing else. Before every step the
//! present level is read; after it the level is read again; and what goes back is what was
//! established, in words the lamp can say. A command that was tried is finished: nothing is retried.
//!
//! `pai-voice` runs [`service`] on a thread of its own, the one writer of the speaker's control.
//! Every change is asked through `pai-act` and ends on `act/progress`.
pub mod caps;
pub mod caps_service;
pub mod kept_volume;
pub mod service;
pub mod sound;
pub mod speaker_state;
pub mod volume_out;

use pai_ipc::settled::{Function, Outcome};
use pai_ipc::volume_call::LEVEL;
use serde_json::{Value, json};
use sound::{Mixer, Volume};

/// Whether `name` asks for a change, and so is an act: every function here but the read.
pub fn changes(name: &str) -> bool {
    pai_msgs::Actor::VOLUME_CALLS.contains(&name) || name == pai_msgs::SET_SETTING
}

/// The volume asked as one of the lamp's settings (`set_setting`, contract 0.167): the change of
/// [`call`]'s it is. None for a setting that isn't the volume, and a value it doesn't take.
pub fn setting_asked(args: &Value) -> Option<(&'static str, Value)> {
    let (setting, value) = pai_msgs::Setting::asked(args)?;
    if setting.owner != pai_msgs::SettingOwner::Volume {
        return None;
    }
    Some(match value.as_str() {
        "louder" => ("volume_step", json!({"step": "up"})),
        "quieter" => ("volume_step", json!({"step": "down"})),
        "mute" => ("volume_muted", json!({"muted": true})),
        "unmute" => ("volume_muted", json!({"muted": false})),
        level => ("volume_to", json!({"volume": level.parse::<u8>().ok()?})),
    })
}

/// What the change's end is told as on `act/progress`: `set_setting.volume` when it was asked as a
/// setting, as `pai-act` names the others, so that the record says which it was; else its own name.
pub fn told_as(name: &str, args: &Value) -> String {
    (name == pai_msgs::SET_SETTING && setting_asked(args).is_some())
        .then(|| pai_msgs::RobotOutcome::act(name, Some(pai_msgs::VOLUME)))
        .flatten()
        .unwrap_or_else(|| name.to_owned())
}

/// [`call`]'s answer to such a change, told as a setting's: the volume now, and `already` when it
/// was that `before`; and what it was and is ([`change`]), so that it can be put back where it was.
pub fn as_setting(reply: Value, before: Option<u8>) -> Value {
    if reply["ok"] != true {
        return reply;
    }
    let now = &reply["result"]["level"]["volume"];
    let mut result = json!({"name": pai_msgs::VOLUME, "value": now});
    if reply["result"]["already"] == true || before.is_some_and(|was| *now == was) {
        result["already"] = json!(true);
    }
    if let (Some(before), Some(now)) = (before, now.as_u64()) {
        change(before, now as u8).beside(&mut result);
    }
    json!({"ok": true, "result": result})
}

/// The volume before and after, 0 to 100, as its act's end tells it.
pub fn change(was: u8, now: u8) -> pai_msgs::Change {
    pai_msgs::Change {
        thing: "your volume".to_owned(),
        was: pai_msgs::State::Number(was.into()),
        now: pai_msgs::State::Number(now.into()),
        kept: None,
    }
}

/// The functions the talker's model is told of.
pub fn catalog() -> Vec<Function> {
    [
        (
            "volume_up",
            "Make your own voice louder by one step, when someone asks you to speak up, be louder or turn yourself up, or says you are too quiet. \"Turn yourself up\" and \"louder\" are your voice; \"turn the light up\" is your light (light_brighter).",
        ),
        (
            "volume_down",
            "Make your own voice quieter by one step, when someone asks you to keep it down, be quieter, speak more quietly or turn yourself down, or says you are too loud. \"Turn yourself down\" and \"quieter\" are your voice; \"turn the light down\" is your light (light_dimmer). Not for \"softer\" alone: that is your light too, unless they say it of your voice or sound.",
        ),
        (
            "volume_mute",
            "Silence your own speaker until you are asked to unmute it.",
        ),
        (
            "volume_unmute",
            "Bring your own speaker back after it was muted.",
        ),
    ]
    .map(|(name, description)| Function {
        name,
        description,
        parameters: None,
    })
    .into()
}

const NONE_HERE: &str = "this lamp has no volume control";

/// Carries out one call: its answer's line. One of the [`catalog`]'s is answered in words, one of
/// `VOLUME_NUMBERS` (the app's and a paired computer's) with the level it left. A name that is
/// neither, and an argument that isn't the function's, is refused before the control is read.
pub fn call<M: Mixer>(sound: &mut Option<Volume<M>>, name: &str, args: &Value) -> Value {
    let refused = |why: &str| json!({"ok": false, "code": "bad_request", "error": why});
    let nothing = args.is_null() || args.as_object().is_some_and(serde_json::Map::is_empty);
    if !(name == LEVEL || changes(name)) {
        return json!({"ok": false, "code": "unknown_operation", "error": "I can't do that."});
    }
    let Some(volume) = sound.as_mut() else {
        return json!({"ok": false, "code": "unavailable", "error": NONE_HERE});
    };
    let outcome = match name {
        "volume_up" | "volume_down" | "volume_mute" | "volume_unmute" if !nothing => {
            return refused("I can't do that.");
        }
        "volume_up" => return volume.up().line_for(name),
        "volume_down" => return volume.down().line_for(name),
        "volume_mute" => return volume.mute().line_for(name),
        "volume_unmute" => return volume.unmute().line_for(name),
        "volume_step" => match args["step"].as_str() {
            Some("up") => volume.up(),
            Some("down") => volume.down(),
            _ => return refused("step must be \"up\" or \"down\""),
        },
        "volume_muted" => match args["muted"].as_bool() {
            Some(true) => volume.mute(),
            Some(false) => volume.unmute(),
            None => return refused("muted must be true or false"),
        },
        "volume_to" => match args["volume"].as_u64().filter(|share| *share <= 100) {
            Some(share) => {
                let now = volume.to_share(share as u8);
                let same = volume.measured().is_some_and(|(was, now)| was == now);
                return marked(numbers(now), same);
            }
            None => return refused("volume must be a whole number from 0 to 100"),
        },
        _ => return numbers(volume.level()),
    };
    let already = matches!(outcome, Outcome::Already(_));
    let level = match outcome {
        // Read back by the change itself, or by the look that found nothing to change.
        Outcome::Done(_) | Outcome::Already(_) => volume
            .heard()
            .ok_or_else(|| "I could not read my speaker's volume.".to_owned()),
        Outcome::Failed(why) => Err(why),
    };
    marked(numbers(level), already)
}

/// `reply`, saying so when all is as it was: its act's end takes it from there ([`pai_msgs::Effect::of_reply`]).
fn marked(mut reply: Value, already: bool) -> Value {
    if already && reply["ok"] == true {
        reply["result"]["already"] = json!(true);
    }
    reply
}

fn numbers(level: Result<sound::Level, String>) -> Value {
    match level {
        Ok(level) => json!({"ok": true, "result": {"level": level}}),
        Err(why) => json!({"ok": false, "error": why}),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_function_is_an_act_with_words_of_its_own_and_the_read_is_none() {
        for function in catalog() {
            assert!(changes(function.name), "{}", function.name);
            assert!(pai_ipc::settled::is_short(function.name));
            assert!(function.description.len() <= 1_024 && function.parameters.is_none());
        }
        assert!(!changes(LEVEL));
        for name in pai_ipc::settled::VOLUME_NUMBERS {
            assert_eq!(changes(name), name != LEVEL, "{name}");
        }
        assert_eq!(pai_msgs::Actor::VOLUME_CALLS.len(), catalog().len() + 3);
    }

    #[test]
    fn a_volume_step_is_distinct_from_its_target_level() {
        let ask = |value: Value| setting_asked(&json!({"name":"volume","value":value})).unwrap();
        assert_eq!(ask(json!("louder")), ("volume_step", json!({"step":"up"})));
        assert_eq!(
            ask(json!("quieter")),
            ("volume_step", json!({"step":"down"}))
        );
        assert_eq!(ask(json!(10)), ("volume_to", json!({"volume":10})));
    }

    #[test]
    fn a_change_asked_as_a_setting_ends_under_the_settings_name() {
        let louder = json!({"name": "volume", "value": "louder"});
        assert_eq!(told_as("set_setting", &louder), "set_setting.volume");
        assert_eq!(
            told_as("volume_step", &json!({"step": "up"})),
            "volume_step"
        );
        // None of the volume's: it isn't told as the volume's either.
        let reports = json!({"name": "usage_reports", "value": "off"});
        assert_eq!(told_as("set_setting", &reports), "set_setting");
    }

    /// #13107, lamp-74ff 30 Dec: "I can barely hear you, turn it up" was muted. Both lines the models are told of
    /// the volume send that to louder, a step up, and keep mute for silence; louder is never a mute.
    #[test]
    fn turning_it_up_is_a_step_up_never_a_mute() {
        let talk = pai_msgs::Setting::description();
        let tool = pai_msgs::RobotTool::named("set_setting")
            .and_then(|tool| tool.inputs(pai_msgs::ToolCaller::Talk))
            .unwrap();
        let tool = tool["properties"]["value"]["description"].as_str().unwrap();
        for told in [talk.as_str(), tool] {
            assert!(
                told.contains("louder") && told.contains("\"turn it up\""),
                "{told}"
            );
            assert!(told.contains("\"I can barely hear you\""), "{told}");
            assert!(
                told.contains("only when they ask for silence, never for up"),
                "{told}"
            );
        }
        let up = setting_asked(&json!({"name": "volume", "value": "louder"})).unwrap();
        assert_eq!(up, ("volume_step", json!({"step": "up"})));
    }

    /// #1712, lamp-4ace 19 Oct: "yourself" turned down or up is the voice, never the light; "softer"
    /// alone is the light's.
    #[test]
    fn turning_yourself_down_or_up_is_the_voice() {
        let all = catalog();
        let said = |name: &str| all.iter().find(|f| f.name == name).unwrap().description;
        for (voice, words) in [
            ("volume_up", ["turn yourself up", "louder", "too quiet"]),
            ("volume_down", ["turn yourself down", "quieter", "too loud"]),
        ] {
            for word in words {
                assert!(said(voice).contains(word), "{voice}: {word}");
            }
        }
        assert!(said("volume_up").contains("\"turn the light up\" is your light (light_brighter)"));
        assert!(
            said("volume_down").contains("\"turn the light down\" is your light (light_dimmer)")
        );
        assert!(said("volume_down").contains("Not for \"softer\" alone: that is your light"));
    }

    #[test]
    fn a_call_is_answered_in_words_or_numbers_and_a_wrong_one_touches_nothing() {
        let mut sound = Some(Volume::new(
            sound::tests::Fake {
                level: 50,
                ..Default::default()
            },
            100,
        ));
        // An absolute write can say "already" only with a fresh baseline.
        let dir = tempfile::Builder::new()
            .prefix("vol")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = pai_bus::Bus::new(dir.path()).unwrap();
        let reporter = pai_ipc::action_evidence::Reporter::new(
            &bus,
            pai_msgs::ActionServer::Actions,
            &[pai_msgs::ActionCapability::Volume],
        )
        .unwrap();
        sound = sound.map(|volume| volume.reporting(reporter));
        let mut ask = |name: &str, args: Value| call(&mut sound, name, &args);
        assert_eq!(ask("volume_up", json!({}))["result"]["say"], "Louder.");
        let level = |answer: Value| answer["result"]["level"]["volume"].clone();
        assert_eq!(level(ask("volume_level", json!({}))), 70);
        assert_eq!(level(ask("volume_to", json!({"volume": 35}))), 35);
        assert_eq!(level(ask("volume_step", json!({"step": "up"}))), 55);
        assert_eq!(level(ask("volume_muted", json!({"muted": true}))), 0);
        assert_eq!(level(ask("volume_muted", json!({"muted": false}))), 55);
        // The same again changes nothing, and says so.
        for (name, args) in [
            ("volume_to", json!({"volume": 40})),
            ("volume_muted", json!({"muted": true})),
        ] {
            for already in [Value::Null, json!(true)] {
                let answer = ask(name, args.clone());
                assert_eq!(answer["ok"], true, "{name}");
                assert_eq!(answer["result"]["already"], already, "{name}");
            }
        }
        for (name, args) in [
            ("volume_up", json!({"by": 3})),
            ("volume_to", json!({"volume": 101})),
            ("volume_step", json!({"step": "sideways"})),
            ("volume_muted", json!({})),
        ] {
            assert_eq!(ask(name, args)["code"], "bad_request", "{name}");
        }
        assert_eq!(ask("light_on", json!({}))["code"], "unknown_operation");
        // The last valid requests set 40 and muted it. Neither may have changed.
        assert_eq!(level(ask("volume_level", json!({}))), 0);
        assert_eq!(level(ask("volume_muted", json!({"muted": false}))), 40);
        let mut none = None::<Volume<sound::tests::Fake>>;
        assert_eq!(
            call(&mut none, "volume_up", &json!({}))["code"],
            "unavailable"
        );
    }
}
