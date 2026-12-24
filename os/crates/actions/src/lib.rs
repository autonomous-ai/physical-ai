//! The executive: what the lamp can be asked to do to itself, and the doing.
//!
//! The voice's model asks for a function by name (docs/tools.md). It never
//! supplies anything else. Each name maps to steps this code owns. Before every step
//! the present state is read; after it the state is read again; and what
//! goes back to the model is what was established, in words it can say:
//! "The volume is now 60 out of 100", "I could not confirm it changed". A command that was tried
//! is finished: nothing is retried and nothing is handed on.
//!
//! The executive owns no conversation and no microphone. It writes the
//! speaker's volume control, which nothing else writes. A function whose
//! hardware is not there is not offered: the list handed to the voice
//! (`tools.json`) holds only what can be done now. The light is
//! `pai-light`'s (`light/call`).
//!
//! What is kept of V1 and what is not is in docs/actions.md. In short:
//! the idea is kept (the model names a command, the code owns the step,
//! every change is read back, and the result is said as it is); the sound
//! steps are this crate's own.

pub mod caps;
pub mod caps_service;
pub mod gate;
pub mod kept_volume;
pub mod schedule;
pub mod server;
pub mod sound;
pub mod speaker_state;
pub mod volume_out;

use serde_json::{Value, json};

// What every setting shares, whichever part serves it.
pub use pai_ipc::settled::{
    Function, Outcome, SAID_LINES, SHORT_ALREADY_NEXT, SHORT_ALREADY_SAY, SHORT_DONE_SAY,
    SHORT_NEXT, already_say, catalog_file, is_short, short_say,
};

/// The functions that can be carried out now.
pub fn catalog(sound: bool) -> Vec<Function> {
    let plain = |name, description| Function {
        name,
        description,
        parameters: None,
    };
    let mut functions = Vec::new();
    if sound {
        functions.extend([
            plain(
                "volume_up",
                "Make your own voice louder by one step, when someone asks you to speak up, be louder or turn yourself up, or says you are too quiet. \"Turn yourself up\" and \"louder\" are your voice; \"turn the light up\" is your light (light_brighter).",
            ),
            plain(
                "volume_down",
                "Make your own voice quieter by one step, when someone asks you to keep it down, be quieter, speak more quietly or turn yourself down, or says you are too loud. \"Turn yourself down\" and \"quieter\" are your voice; \"turn the light down\" is your light (light_dimmer). Not for \"softer\" alone: that is your light too, unless they say it of your voice or sound.",
            ),
            plain(
                "volume_mute",
                "Silence your own speaker until you are asked to unmute it.",
            ),
            plain("volume_unmute", "Bring your own speaker back after it was muted."),
        ]);
    }
    functions
}

/// The app's calls (#1396), never offered to the model. The voice keeps
/// the same list (`pai_voice::tools::APP_CALLS`) and a test of its holds
/// the two equal.
pub use pai_ipc::settled::VOLUME_NUMBERS as APP_CALLS;

/// Whether `name` is one of the app's calls.
pub fn is_app_call(name: &str) -> bool {
    APP_CALLS.contains(&name)
}

/// The hardware the executive may use, each part there or not.
pub struct Executive<S> {
    pub sound: Option<sound::Volume<S>>,
}

impl<S: sound::Mixer> Executive<S> {
    /// What can be done now.
    pub fn offered(&mut self) -> Vec<Function> {
        catalog(self.sound.is_some())
    }

    /// One of the app's calls (#1396), answered with numbers, not
    /// sentences: `volume_level`, `volume_to` with `{"volume": 0..100}`, and
    /// for pai-control's `volume` op `volume_step` with `{"step": "up" |
    /// "down"}` and `volume_muted` with `{"muted": true | false}`. The step
    /// and the mute are the voice's own (`volume_up`, `volume_mute`, ...): the
    /// same steps, floor and ceiling, and an unmute back to where it was.
    /// They are never in the model's list, so only a caller on the socket
    /// that names them (`pai-cloud`) asks them. `None` for any other name.
    pub fn app_call(&mut self, name: &str, args: &Value) -> Option<Value> {
        if !is_app_call(name) {
            return None;
        }
        let Some(volume) = self.sound.as_mut() else {
            return Some(json!({"ok": false, "error": "this lamp has no volume control"}));
        };
        // The voice's own change, then the level it left, or why not.
        let changed = |outcome: Outcome, volume: &mut sound::Volume<S>| match outcome {
            Outcome::Done(_) | Outcome::Already(_) => volume.level(),
            Outcome::Failed(why) => Err(why),
        };
        let level = match name {
            "volume_level" => volume.level(),
            "volume_step" => match args.get("step").and_then(Value::as_str) {
                Some("up") => {
                    let outcome = volume.up();
                    changed(outcome, volume)
                }
                Some("down") => {
                    let outcome = volume.down();
                    changed(outcome, volume)
                }
                _ => Err("step must be \"up\" or \"down\"".to_owned()),
            },
            "volume_muted" => match args.get("muted").and_then(Value::as_bool) {
                Some(true) => {
                    let outcome = volume.mute();
                    changed(outcome, volume)
                }
                Some(false) => {
                    let outcome = volume.unmute();
                    changed(outcome, volume)
                }
                None => Err("muted must be true or false".to_owned()),
            },
            _ => match args
                .get("volume")
                .and_then(Value::as_u64)
                .filter(|volume| *volume <= 100)
            {
                Some(share) => volume.to_share(share as u8),
                None => Err("volume must be a whole number from 0 to 100".to_owned()),
            },
        };
        Some(match level {
            Ok(level) => json!({"ok": true, "level": level}),
            Err(why) => json!({"ok": false, "error": why}),
        })
    }

    /// Carry out one call. A name that is not offered, and one with anything
    /// beside it, is refused before any hardware is read.
    pub fn call(&mut self, name: &str, args: &Value) -> Outcome {
        let nothing = args.as_object().is_none_or(serde_json::Map::is_empty) || args.is_null();
        let unknown = || Outcome::Failed("I can't do that.".into());
        match name {
            "volume_up" | "volume_down" | "volume_mute" | "volume_unmute" if nothing => {
                let Some(volume) = self.sound.as_mut() else {
                    return unknown();
                };
                match name {
                    "volume_up" => volume.up(),
                    "volume_down" => volume.down(),
                    "volume_mute" => volume.mute(),
                    _ => volume.unmute(),
                }
            }
            _ => unknown(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_can_be_done_now_is_offered_and_every_function_is_one_the_voice_accepts() {
        assert!(catalog(false).is_empty());
        let all = catalog(true);
        assert_eq!(
            all.iter().map(|f| f.name).collect::<Vec<_>>(),
            ["volume_up", "volume_down", "volume_mute", "volume_unmute"]
        );
        // The bounds the provider link puts on a function (docs/tools.md).
        for function in &all {
            let mut name = function.name.bytes();
            assert!(name.next().is_some_and(|first| first.is_ascii_lowercase()));
            assert!(name.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
            assert!(function.name.len() <= 48 && function.description.len() <= 1_024);
            assert!(
                function
                    .parameters
                    .as_ref()
                    .is_none_or(|p| p.is_object() && p.to_string().len() <= 4_096)
            );
        }
        // The file is the shape the voice reads, and no function takes
        // anything.
        let file: Value = serde_json::from_str(&catalog_file(&all)).unwrap();
        let listed = file["tools"].as_array().unwrap();
        assert_eq!(listed.len(), 4);
        assert!(listed.iter().all(|f| f.get("parameters").is_none()));
        assert!(catalog_file(&all).len() < 65_536);
    }

    #[test]
    fn a_light_or_volume_call_done_or_already_is_answered_short_only_with_the_switch() {
        let done = Outcome::Done("The light is warm now.".into());
        for (name, say) in [
            ("light_warmer", "Warmer."),
            ("light_colour", "Done."),
            ("light_off", "Done."),
            ("volume_up", "Louder."),
            ("volume_down", "Quieter."),
            ("volume_mute", "Done."),
        ] {
            let short = json!({"ok": true, "result": {"result": "The light is warm now.", "next": SHORT_NEXT, "say": say}});
            assert_eq!(done.line_for(name), short, "{name}");
            // At most two words (#2877).
            assert!(say.split_whitespace().count() <= 2, "{name}");
        }
        // The app's numbers and anything else are not the light or the
        // volume changed for the model.
        for name in ["volume_level", "volume_to", "set_timer", "recall"] {
            assert!(!is_short(name), "{name}");
            assert_eq!(done.line_for(name), done.line(), "{name}");
        }
        let failed = Outcome::Failed("I could not confirm it changed.".into());
        assert_eq!(failed.line_for("light_warmer"), failed.line());
        // Nothing changed: its own words, and the model told so (the first
        // builder on #4710, 17:35).
        let already = Outcome::Already("My light is already orange.".into());
        for (name, say) in [
            ("light_colour", "It already is."),
            ("light_warmer", "I'm already as warm as I go."),
            ("light_dimmer", "I'm already as dim as I go."),
            ("volume_down", "I'm already as quiet as I go."),
        ] {
            assert_eq!(
                already.line_for(name),
                json!({"ok": true, "result": {"result": "My light is already orange.", "already": true, "next": SHORT_ALREADY_NEXT, "say": say}}),
                "{name}"
            );
        }
        assert_eq!(already.line_for("set_timer"), already.line());
        assert_eq!(
            already.line(),
            json!({"ok": true, "result": {"result": "My light is already orange."}})
        );
        assert!(SHORT_ALREADY_NEXT.contains("Nothing changed"));
        assert!(!SHORT_ALREADY_NEXT.contains("such as") && !SHORT_ALREADY_NEXT.contains('"'));
        assert!(SHORT_NEXT.contains("a word or two"));
        // No one word to repeat after every change (rule 8): no example,
        // quoted or not.
        assert!(!SHORT_NEXT.contains("such as") && !SHORT_NEXT.contains('"'));
    }

    /// lamp-4ace, 19 Oct (the batteries at 11:10 and 13:03, #1712): the
    /// DeepSeek route took "turn yourself down a bit" and "turn yourself
    /// back up" for the light both times, where Gemini Live turned the
    /// voice. "Turn yourself", louder and quieter are the voice; the light
    /// turned up or down is the light, and so is "softer" with nothing said
    /// of the voice (18 Oct, #1367). The light's own half is
    /// `pai_light::jobs`' to say.
    #[test]
    fn turning_yourself_up_or_down_is_the_voice() {
        let all = catalog(true);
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
    fn an_outcome_is_one_line_the_voice_can_hand_to_the_model() {
        assert_eq!(
            Outcome::Done("The volume is now 60 out of 100.".into()).line(),
            json!({"ok":true,"result":{"result":"The volume is now 60 out of 100."}})
        );
        assert_eq!(
            Outcome::Failed("I could not confirm it changed.".into()).line(),
            json!({"ok":false,"error":"I could not confirm it changed."})
        );
    }
}
