//! What a person asks of the lamp's own light, by name: on, off, a colour,
//! brighter, dimmer, warmer, cooler ([`catalog`]). Each is worked out from the
//! light the ring says it shows, and is a new light to ask for or an answer at
//! once ([`Job`]); [`crate::calls`] asks it and waits for the ring.
//!
//! The rules: on and off keep the colour and the level; a colour switches the
//! light on; brighter and dimmer are one level, and stop at the ends; warmer
//! and cooler are one step along white, warm and orange, keep the level, and
//! stop at the ends. A light that is off is not dark: the ring keeps a faint
//! glow, the sign that the lamp can hear, and the answer says so.
//!
//! While something is drawn over the person's light (a skill's glow, a
//! self-test's colour) nothing is "already" so: the person's light is asked for
//! even when it is theirs, since a person's ask is what ends the glow (#993).
use pai_ipc::settled::{Function, Outcome};
use pai_msgs::{ActionServer, Light};
use serde_json::{Value, json};

/// What one ask comes to.
#[derive(Clone, Debug, PartialEq)]
pub enum Job {
    /// Answered with nothing to change.
    Over(Outcome),
    /// This light is to be asked for; once the ring shows it, `said`.
    Ask { light: Light, said: String },
}

const UNREAD: &str = "I could not tell what my light is showing.";
const OFF: &str = "My light is off. The faint glow that is left shows I am still listening.";
const NO_COLOUR: &str = "That is not a colour my light can show.";
/// What a light asked for and never shown is answered.
pub const UNCONFIRMED: &str = "I asked for it but could not confirm my light changed.";

/// The light's warmth, coolest first: white, the amber warm, and orange, each
/// with less green and blue than the one before.
pub const WARMTH: [&str; 3] = ["white", "warm", "orange"];

/// A colour as every answer says it: `warm` is a warm white. Said bare, "a step
/// cooler, warm now" came back as "Okay, warmed it up a step" (#1367): the
/// model heard the colour's name as the way it went.
fn spoken(colour: &str) -> &str {
    if colour == "warm" {
        "warm white"
    } else {
        colour
    }
}

/// What a light made `colour` is answered with: "My light is blue now.".
pub fn colour_line(colour: &str) -> String {
    format!("My light is {} now.", spoken(colour))
}

fn already(said: impl Into<String>) -> Job {
    Job::Over(Outcome::Already(said.into()))
}

fn failed(said: &str) -> Job {
    Job::Over(Outcome::Failed(said.into()))
}

fn ask(light: Light, said: impl Into<String>) -> Job {
    let said = said.into();
    Job::Ask { light, said }
}

/// The job `name` with `args`, from `shown`, the light the ring says it shows,
/// and whether something is drawn over it (`covered`). None for a name that is
/// not one of the light's, or one with arguments it does not take.
pub fn job(name: &str, args: &Value, shown: Option<Light>, covered: bool) -> Option<Job> {
    if name == "light_colour" {
        // One word, and one of the ten: any other is refused before anything is read.
        let asked = args
            .as_object()
            .filter(|args| args.len() == 1)
            .and_then(|args| args.get("colour"))
            .and_then(Value::as_str)
            .filter(|asked| Light::is_colour(asked));
        return Some(match (asked, shown) {
            (None, _) => failed(NO_COLOUR),
            (_, None) => failed(UNREAD),
            (Some(asked), Some(now)) => colour(asked, now, covered),
        });
    }
    let steps: fn(Light, bool) -> Job = match name {
        "light_on" => on,
        "light_off" => off,
        "light_brighter" => brighter,
        "light_dimmer" => dimmer,
        "light_warmer" => |now, covered| warmth(now, covered, true),
        "light_cooler" => |now, covered| warmth(now, covered, false),
        _ => return None,
    };
    let nothing = args.is_null() || args.as_object().is_some_and(serde_json::Map::is_empty);
    nothing.then(|| shown.map_or_else(|| failed(UNREAD), |now| steps(now, covered)))
}

/// Whether `name` is one of the light's functions.
pub fn is_job(name: &str) -> bool {
    ActionServer::Light
        .operation(name)
        .is_some_and(|known| known == name && known != "unknown")
}

/// On, in the colour and at the level it had.
fn on(now: Light, covered: bool) -> Job {
    if now.on && !covered {
        return already("My light is already on.");
    }
    let said = format!("My light is on, {}.", spoken(&now.colour));
    ask(Light { on: true, ..now }, said)
}

fn off(now: Light, covered: bool) -> Job {
    if !now.on && !covered {
        return already("My light is already off.");
    }
    ask(Light { on: false, ..now }, OFF)
}

/// One of the ten colours, on, at the level it had.
fn colour(name: &str, now: Light, covered: bool) -> Job {
    if now.on && now.colour == name && !covered {
        return already(format!("My light is already {}.", spoken(name)));
    }
    let light = Light {
        on: true,
        colour: name.to_owned(),
        ..now
    };
    ask(light, colour_line(name))
}

/// One level up, keeping the colour. A light that is off comes on as it was:
/// asked for more light, the first thing is to have any.
fn brighter(now: Light, covered: bool) -> Job {
    let most = Light::BRIGHTEST;
    if !now.on {
        let said = format!("My light is on, at level {} of {most}.", now.level);
        return ask(Light { on: true, ..now }, said);
    }
    if now.level >= most {
        return if covered {
            ask(now, "My light is at its brightest.")
        } else {
            already("My light is already at its brightest.")
        };
    }
    let level = now.level + 1;
    let said = format!("My light is a step brighter, at level {level} of {most}.");
    ask(Light { level, ..now }, said)
}

/// One level down, keeping the colour. The lowest level is not off: darkness is
/// asked for by name.
fn dimmer(now: Light, covered: bool) -> Job {
    if !now.on {
        return if covered {
            ask(now, OFF)
        } else {
            already("My light is already off.")
        };
    }
    if now.level <= 1 {
        return if covered {
            ask(now, "My light is at its dimmest.")
        } else {
            already("My light is already at its dimmest. I can switch it off if you like.")
        };
    }
    let level = now.level - 1;
    let most = Light::BRIGHTEST;
    let said = format!("My light is a step dimmer, at level {level} of {most}.");
    ask(Light { level, ..now }, said)
}

/// One step along [`WARMTH`]. A light in another colour becomes warm, or white,
/// which is no step from it: then the answer says only what it is now (#1316).
/// It comes on, at its level.
fn warmth(now: Light, covered: bool, warmer: bool) -> Job {
    let at = WARMTH.iter().position(|shade| *shade == now.colour);
    let next = match at {
        None if warmer => Some("warm"),
        None => Some("white"),
        Some(at) if warmer => WARMTH.get(at + 1).copied(),
        Some(at) => at.checked_sub(1).map(|below| WARMTH[below]),
    };
    let Some(colour) = next else {
        let end = if warmer { "warm" } else { "cool" };
        if now.on && !covered {
            return already(format!(
                "My light is already as {end} as it goes, {}.",
                now.colour
            ));
        }
        let said = format!("My light is on, as {end} as it goes, {}.", now.colour);
        return ask(Light { on: true, ..now }, said);
    };
    let said = if at.is_some() {
        format!(
            "My light is a step {}, from {} to {}.",
            if warmer { "warmer" } else { "cooler" },
            spoken(&now.colour),
            spoken(colour)
        )
    } else {
        colour_line(colour)
    };
    let light = Light {
        on: true,
        colour: colour.to_owned(),
        ..now
    };
    ask(light, said)
}

/// The light's functions as the lamp's model is told of them.
pub fn catalog() -> Vec<Function> {
    let plain = |name, description| Function {
        name,
        description,
        parameters: None,
    };
    let names = Light::COLOURS;
    vec![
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
    ]
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
