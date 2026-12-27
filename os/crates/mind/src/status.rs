//! `status`: what is set up on this robot, read when a person asks about it (contract 0.188): the
//! computer work goes to, the linked accounts, the health and crash reports, the settings. A read, as a search is: it
//! changes nothing, so it is no act of the decision and has no outcome. Each part is told by the
//! program that holds it, and one that doesn't answer is told as not known ([`told`]): the model
//! never guesses it.
//!
//! - `usage_reports`: `pai-cloud`'s kept `reports/state`.
//! - `settings`: the volume (`speaker/volume`, `pai-voice`), the language and the voice
//!   (`setup/language`, `setup/voice`, setup), whether the camera is open (`gate/senses`, `pai-gate`), and the two yeses about
//!   looking (`consent/state`, `pai-voice`), each as what it allows.
//! - `yourself` ([`runs_on`]): the model that answers this talk, which the mind knows itself, and the
//!   agent its longer work goes to on the robot (`tasks/engines`, `pai-tasks`). Who asks what it is
//!   doesn't ask for a setting: named among them, it looked for 11 of 22 (26 Dec).
//! - `sounds` ([`sounds`]): what the last sounds in the room were like, by `world/state`. A name is a guess that a model takes
//!   for a fact (23 of 24, 26 Dec), so nobody is told one who didn't ask.
//! - `accounts`: asked of `pai-services` (`services/linked`), which keeps the links and says no when
//!   nobody can tell that it is their owner who asks. For a person's line alone.
//! - `computer`: asked of `pai-tasks` ([`COMPUTERS`]), which knows the sign-in and each computer.
//!
//! The facts alone go to the model, and it words them.
pub use pai_msgs::status::*;
use pai_msgs::{SoundHeard, SoundsHeard};
use serde_json::{Value, json};
use std::time::Duration;

/// The function's name, as the model calls it.
pub const NAME: &str = "status";
/// What it runs on itself, which the mind alone can tell: beside [`OF`].
pub const YOURSELF: &str = "yourself";
/// What the last sounds in the room were, which the world tells to nobody else: beside [`OF`].
pub const SOUNDS: &str = "sounds";
/// Read by the talk alone on a speaker's own line.
pub const VISITS: &str = "visit_sharing";
pub const PRIVATE: &str = "Only the person asking can hear their own permission, when you know who is speaking and they are alone.";
/// The computer's whole wait: `pai-tasks` answers from what it holds.
pub const WITHIN: Duration = crate::acts::ASK_LIMIT;

/// The function as the model is given it.
pub fn tool() -> Value {
    json!({"type": "function", "function": {
        "name": NAME,
        "description": "Read what is set up, what you run on yourself, and what a sound was, when someone asks about it. \"accounts\": which of their \
            accounts are linked to you, as mail, calendar or notes; they link one in the app. \"computer\": whether \
            Harness is signed in, the computers and agents work can go to, which are on, and where \
            new work goes now. \
            \"usage_reports\": whether you send health and crash reports to Autonomous. \
            \"settings\": your volume, your language, speaking pace, which voice you speak in, whether your camera is open, and whether \
            you may notice what people do and read their faces. \
            \"visit_sharing\": whether the person asking lets you tell others they came by. Their own permission, read in private. \
            \"yourself\": which language model you think with, and which agent (Hermes, OpenClaw) does your longer jobs. \
            \"sounds\": what the last noises in the room sounded like to you, as when they ask what that was.",
        "parameters": {"type": "object", "properties": {"of": {"type": "string",
                "enum": ([&OF[..], &[YOURSELF, SOUNDS, VISITS]].concat())}},
            "required": ["of"]},
    }})
}

/// What the model is told in place of a part nobody answered for. It read the code `away` as
/// itself being away, or as something not allowed, and said so.
const NOT_KNOWN: &str = "not known just now: the part of you that knows doesn't answer";

/// `answer` as the model is told it: no answer in words, whichever way it failed to come.
pub fn told(mut answer: Value) -> Value {
    if matches!(
        answer["why"].as_str(),
        Some(why::AWAY | why::LATE | why::FAILED)
    ) {
        answer["why"] = json!(NOT_KNOWN);
    }
    answer
}

/// `yourself`: the `model` that would answer now, whether it is a person's own `by_their_key`, and the
/// robot's own `agent`. One nobody can name is in `not_known_just_now`: the model named a wrong one with
/// nothing to go by (#8729).
pub fn runs_on(model: &str, by_their_key: bool, agent: Option<String>) -> Value {
    let model = (!model.is_empty()).then(|| match by_their_key {
        true => format!("{model}, with their own key"),
        false => model.to_owned(),
    });
    let (mut told, mut away) = (json!({"ok": true}), Vec::new());
    for (what, name) in [("language_model", model), (AGENT, agent)] {
        match name {
            Some(name) => told[what] = json!(name),
            None => away.push(what),
        }
    }
    if !away.is_empty() {
        told["not_known_just_now"] = json!(away);
    }
    told
}

/// `sounds`, of `world/state` at `now_us`: each with how sure its names are and when it was heard. That it could make out none and
/// that none had a name are two answers.
pub fn sounds(world: Option<&Value>, now_us: u64) -> Value {
    let signals = world.map(|world| world["signals"]["sounds"].clone());
    let Some(sounds) = signals.and_then(|it| serde_json::from_value::<SoundsHeard>(it).ok()) else {
        return none(why::AWAY);
    };
    let ago = |at_us: u64| crate::now::for_how_long(now_us.saturating_sub(at_us));
    let one = |sound: &SoundHeard| {
        let names = sound.sounded_like.iter();
        let names: Vec<String> = names
            .map(|guess| format!("{} ({}% sure)", guess.name, guess.sure_percent))
            .collect();
        json!({"sounded_like": names.join(" or "), "began": format!("{} ago", ago(sound.since_us)),
            "heard_last": format!("{} ago", ago(sound.until_us))})
    };
    let mut told = json!({"ok": true, "newest_first": sounds.heard.iter().rev().map(one).collect::<Vec<_>>(),
        "these_are": "guesses by the sound alone, and often wrong; a sound with no name isn't among them"});
    if let Some(until_us) = sounds.own_voice_until_us {
        told["your_own_voice"] = json!(format!(
            "you were sounding yourself until {} ago, and can't tell what else sounded meanwhile",
            ago(until_us)
        ));
    }
    match crate::now::no_ear_for_sounds(&sounds.listening, now_us) {
        Some(why) => told["but"] = json!(why.trim_end()),
        None => told["listening_for"] = json!(ago(sounds.listening.since_us)),
    }
    told
}

/// `computer` with the robot's own agent beside it: that is who has the work when it goes to `robot`.
pub fn with_agent(mut computer: Value, agent: Option<String>) -> Value {
    if computer["ok"] == true
        && let Some(agent) = agent
    {
        computer[AGENT] = json!(agent);
    }
    computer
}

/// The robot's own agent, as the model is told it.
const AGENT: &str = "agent_on_you";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_runs_on_is_named_or_told_as_not_known() {
        assert_eq!(
            runs_on("deepseek-flash", false, Some("hermes".into())),
            json!({"ok": true, "language_model": "deepseek-flash", "agent_on_you": "hermes"})
        );
        assert_eq!(
            runs_on("gpt-5-mini", true, None),
            json!({"ok": true, "language_model": "gpt-5-mini, with their own key",
                "not_known_just_now": ["agent_on_you"]})
        );
        assert_eq!(
            runs_on("", false, None)["not_known_just_now"],
            json!(["language_model", "agent_on_you"])
        );
        let computer = || json!({"ok": true, "work_goes_to": "robot"});
        assert_eq!(
            with_agent(computer(), Some("hermes".into())),
            json!({"ok": true, "work_goes_to": "robot", "agent_on_you": "hermes"})
        );
        assert_eq!(with_agent(computer(), None), computer());
        assert_eq!(
            with_agent(none(why::AWAY), Some("hermes".into())),
            none(why::AWAY)
        );
    }

    /// A name, none, no ear for one, and nobody who says: four answers.
    #[test]
    fn a_sound_is_told_as_a_guess_and_no_ear_for_one_is_no_silence() {
        const S: u64 = 1_000_000;
        let of = |sounds: Value| sounds_of(&json!({"signals": {"sounds": sounds}}));
        fn sounds_of(world: &Value) -> Value {
            sounds(Some(world), 1_000 * S)
        }
        let rang = json!([{"since_us": 700 * S, "until_us": 701 * S, "sounded_like": [{"name": "Dog", "sure_percent": 91}]},
            {"since_us": 980 * S, "until_us": 996 * S, "sounded_like": [
                {"name": "Telephone bell ringing", "sure_percent": 94}, {"name": "Alarm", "sure_percent": 61}]}]);
        let told = of(json!({"listening": {"since_us": 400 * S}, "heard": rang}));
        assert_eq!(
            told["newest_first"][0]["sounded_like"],
            "Telephone bell ringing (94% sure) or Alarm (61% sure)"
        );
        assert_eq!(told["newest_first"][0]["began"], "20 s ago");
        assert_eq!(told["newest_first"][0]["heard_last"], "4 s ago");
        assert_eq!(told["newest_first"][1]["sounded_like"], "Dog (91% sure)");
        assert_eq!(told["listening_for"], "10 min");
        let none_heard = of(json!({"listening": {"since_us": 400 * S}}));
        assert_eq!(
            (&none_heard["newest_first"], &none_heard["ok"]),
            (&json!([]), &json!(true))
        );
        assert!(none_heard.get("your_own_voice").is_none());
        let spoke = of(json!({"listening": {"since_us": 400 * S}, "own_voice_until_us": 996 * S}));
        assert_eq!(
            spoke["your_own_voice"],
            "you were sounding yourself until 4 s ago, and can't tell what else sounded meanwhile"
        );
        let shut = of(json!({"listening": {"since_us": 820 * S, "cannot": "shut"}}));
        assert!(
            shut["but"]
                .as_str()
                .unwrap()
                .contains("as your ears are shut"),
            "{shut}"
        );
        assert!(shut.get("listening_for").is_none());
        assert_eq!(told_away(), json!({"ok": false, "why": NOT_KNOWN}));
        fn told_away() -> Value {
            super::told(sounds(Some(&json!({"signals": {}})), 0))
        }
    }
    /// The journal's codes never reach the model: it took `away` for itself.
    #[test]
    fn no_answer_is_told_in_words_and_every_other_answer_as_it_is() {
        for why in [why::AWAY, why::LATE, why::FAILED] {
            assert_eq!(told(none(why)), json!({"ok": false, "why": NOT_KNOWN}));
        }
        for answer in [none(why::UNKNOWN), json!({"ok": true, "sending": true})] {
            assert_eq!(told(answer.clone()), answer);
        }
    }
}
