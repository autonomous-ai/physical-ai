//! The executive: what the lamp can be asked to do to itself, and the doing.
//!
//! The voice's model asks for a function by name (docs/tools.md). It never
//! supplies anything else: a name, and for two functions one word out of a
//! closed list. Each name maps to steps this code owns. Before every step
//! the present state is read; after it the state is read again; and what
//! goes back to the model is what was established, in words it can say:
//! "The light is orange now", "The light is already at its
//! brightest", "I could not confirm it changed". A command that was tried
//! is finished: nothing is retried and nothing is handed on.
//!
//! The executive owns no conversation and no microphone. The
//! speaker's volume is the voice's (`pai-volume`). It asks the
//! ring's owner for a light over the bus (`light/command`), reading back
//! what that owner says it shows (`light/state`). A function whose
//! hardware is not there is not offered: the list handed to the voice
//! (`tools.json`) holds only what can be done now.
//!
//! What is kept of V1 and what is not is in docs/actions.md. In short:
//! the idea is kept (the model names a command, the code owns the step,
//! every change is read back, and the result is said as it is); the light's arithmetic is still V1's and
//! is to be replaced by a colour and a level when the ring's owner is
//! built.

pub mod gate;
pub mod light;
pub mod schedule;
pub mod server;

use serde_json::{Value, json};

// What every setting shares, whichever part serves it.
pub use pai_ipc::settled::{
    Function, Outcome, SAID_LINES, SHORT_ALREADY_NEXT, SHORT_ALREADY_SAY, SHORT_DONE_SAY,
    SHORT_NEXT, already_say, catalog_file, is_short, short_say,
};

/// The functions that can be carried out now.
pub fn catalog(light: bool) -> Vec<Function> {
    let plain = |name, description| Function {
        name,
        description,
        parameters: None,
    };
    let mut functions = Vec::new();
    if light {
        let names = pai_msgs::Light::COLOURS;
        functions.extend([
            plain(
                "light_on",
                "Switch your own light on, when someone asks for light and names no colour.",
            ),
            plain("light_off", "Switch your own light off."),
            Function {
                name: "light_colour",
                description: "Your light can change colour: set your own light to one of its colours by name: white, warm (a warm white), orange, yellow, red, pink, purple (violet), blue, cyan or green. White and warm are colours here, not brightness: \"make your light white\" is white, and a bare \"make it warm\" or \"warm light\" is warm. For a step from where it is, \"warmer\", \"cooler\", or a little, a bit, a touch or slightly warm(er) or cool(er), use light_warmer or light_cooler.",
                parameters: Some(json!({
                    "type": "object",
                    "properties": {"colour": {"type": "string", "enum": names}},
                    "required": ["colour"]
                })),
            },
            plain(
                "light_brighter",
                "Make your own light a step brighter, keeping its colour, when someone asks for more light or to turn the light up. Not for white or whiter: white is a colour (light_colour, or light_cooler for a step). Not for \"turn yourself up\": that is your voice (volume_up).",
            ),
            plain(
                "light_dimmer",
                "Make your own light a step dimmer, keeping its colour, when someone says it is too bright or harsh, or asks for it softer, a touch softer, gentler or lower, or to turn the light down. \"Softer\" with nothing said of your voice or sound is your light. Not for \"turn yourself down\": that is your voice (volume_down).",
            ),
            plain(
                "light_warmer",
                "Make your own light a step warmer in tone (white, then warm, then orange), keeping its brightness, when someone asks for it warmer, cosier or more golden, or a little, a bit, a touch or slightly warm or warmer (\"make the light a little warm\" is a step). Only a bare \"make it warm\" or \"warm light\", or another colour by name, is light_colour.",
            ),
            plain(
                "light_cooler",
                "Make your own light a step cooler in tone (orange, then warm, then white), keeping its brightness, when someone asks for it cooler, whiter, a cooler white, crisper or more like daylight, or a little, a bit, a touch or slightly cool or cooler (\"make the light a little cool\" is a step). Only a bare \"make it white\" or \"white light\", or another colour by name, is light_colour.",
            ),
        ]);
    }
    functions
}

/// The hardware the executive may use, each part there or not.
pub struct Executive<L> {
    pub light: Option<L>,
}

impl<L: light::Light> Executive<L> {
    /// What can be done now.
    pub fn offered(&mut self) -> Vec<Function> {
        let light = self.light.as_mut().is_some_and(|light| light.there());
        catalog(light)
    }

    /// Carry out one call. A name that is not offered, and anything but the
    /// one word a function takes, is refused before any hardware is read.
    pub fn call(&mut self, name: &str, args: &Value) -> Outcome {
        let nothing = args.as_object().is_none_or(serde_json::Map::is_empty) || args.is_null();
        let unknown = || Outcome::Failed("I can't do that.".into());
        match name {
            "light_on" | "light_off" | "light_brighter" | "light_dimmer" | "light_warmer"
            | "light_cooler"
                if nothing =>
            {
                let Some(light) = self.light.as_mut() else {
                    return unknown();
                };
                if !light.there() {
                    return unknown();
                }
                match name {
                    "light_on" => light::on(light),
                    "light_off" => light::off(light),
                    "light_brighter" => light::brighter(light),
                    "light_warmer" => light::warmer(light),
                    "light_cooler" => light::cooler(light),
                    _ => light::dimmer(light),
                }
            }
            "light_colour" => {
                let Some(light) = self.light.as_mut() else {
                    return unknown();
                };
                if !light.there() {
                    return unknown();
                }
                // One word, and one of the ten.
                let asked = args
                    .as_object()
                    .filter(|object| object.len() == 1)
                    .and_then(|object| object.get("colour"))
                    .and_then(Value::as_str);
                match asked {
                    Some(name) => light::colour(light, name),
                    None => Outcome::Failed("That is not a colour my light can show.".into()),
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
        assert_eq!(all.len(), 7);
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
        // The file is the shape the voice reads, and only one function
        // takes anything: a colour out of the ten.
        let file: Value = serde_json::from_str(&catalog_file(&all)).unwrap();
        let listed = file["tools"].as_array().unwrap();
        assert_eq!(listed.len(), 7);
        let taking: Vec<&Value> = listed
            .iter()
            .filter(|f| f.get("parameters").is_some())
            .collect();
        assert_eq!(taking.len(), 1);
        assert_eq!(
            taking[0]["parameters"]["properties"]["colour"]["enum"]
                .as_array()
                .unwrap()
                .len(),
            10
        );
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

    #[test]
    fn white_and_warm_are_named_as_colours_not_brightness() {
        // lamp-4ace, 17 Oct 15:26 (the first builder on #1316): "make your
        // light white" and "make it whiter" each went to light_brighter.
        let all = catalog(true);
        let said = |name: &str| all.iter().find(|f| f.name == name).unwrap().description;
        for colour in pai_msgs::Light::COLOURS {
            assert!(said("light_colour").contains(colour), "{colour}");
        }
        assert!(said("light_colour").contains("not brightness"));
        assert!(said("light_brighter").contains("Not for white or whiter"));
        assert!(said("light_cooler").contains("whiter, a cooler white"));
        assert!(said("light_warmer").contains("Only a bare \"make it warm\""));
    }

    /// lamp-52e6, build 12104 (#6456): "Hold on, hey Lamp, make the light a
    /// little warmer" was heard as "...a little warm." and no tool was
    /// called, since light_colour took "make it warm" and light_warmer sent
    /// every "warm" to light_colour. A little, a bit, a touch or slightly
    /// warm(er) or cool(er) is a step; only a bare "make it warm" or "warm
    /// light" is the colour.
    #[test]
    fn a_little_warm_is_a_step_not_the_colour() {
        let all = catalog(true);
        let said = |name: &str| all.iter().find(|f| f.name == name).unwrap().description;
        for (step, way) in [("light_warmer", "warm"), ("light_cooler", "cool")] {
            let text = said(step);
            assert!(
                text.contains(&format!(
                    "a little, a bit, a touch or slightly {way} or {way}er"
                )),
                "{step}"
            );
            assert!(text.contains(&format!("\"make the light a little {way}\" is a step")));
            assert!(text.contains("Only a bare"), "{step}");
            assert!(!text.contains("included, use light_colour"), "{step}");
        }
        let colour = said("light_colour");
        assert!(colour.contains("a bare \"make it warm\" or \"warm light\" is warm"));
        assert!(colour.contains("a little, a bit, a touch or slightly warm(er) or cool(er)"));
        assert!(colour.contains("use light_warmer or light_cooler"));
        for function in &all {
            assert!(function.description.len() <= 1_024, "{}", function.name);
        }
    }

    /// The first builder's light scene on lamp-4ace (18 Oct, #1367): "a
    /// touch softer, please" turned the volume down. "Softer" alone is the
    /// light's, the volume's only when said of the voice or sound.
    #[test]
    fn softer_alone_is_the_light() {
        let all = catalog(true);
        let said = |name: &str| all.iter().find(|f| f.name == name).unwrap().description;
        assert!(said("light_dimmer").contains("a touch softer"));
        assert!(said("light_dimmer").contains("nothing said of your voice or sound is your light"));
    }

    /// lamp-4ace, 19 Oct (the batteries at 11:10 and 13:03, #1712): the
    /// DeepSeek route took "turn yourself down a bit" and "turn yourself
    /// back up" for the light both times, where Gemini Live turned the
    /// voice. "Turn yourself", louder and quieter are the voice; the light
    /// turned up or down is the light. The names stay as every route knows
    /// them.
    #[test]
    fn the_light_turned_up_or_down_is_the_light_never_the_voice() {
        let all = catalog(true);
        let said = |name: &str| all.iter().find(|f| f.name == name).unwrap().description;
        assert!(said("light_brighter").contains("turn the light up"));
        assert!(
            said("light_brighter")
                .contains("Not for \"turn yourself up\": that is your voice (volume_up)")
        );
        assert!(said("light_dimmer").contains("turn the light down"));
        assert!(
            said("light_dimmer")
                .contains("Not for \"turn yourself down\": that is your voice (volume_down)")
        );
        assert_eq!(
            all.iter().map(|f| f.name).collect::<Vec<_>>(),
            [
                "light_on",
                "light_off",
                "light_colour",
                "light_brighter",
                "light_dimmer",
                "light_warmer",
                "light_cooler"
            ]
        );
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
