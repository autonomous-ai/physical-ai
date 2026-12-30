//! What a person asks of the lamp's own light: one tool, `light {to}`, whose `to` is on, off, a
//! colour, a level, brighter, dimmer, warmer or cooler ([`catalog`]). Each is worked out from the
//! light the ring says it shows, and is a new light to ask for or an answer at
//! once ([`Job`]); [`crate::calls`] asks it and waits for the ring.
//!
//! The rules: on and off keep the colour and the level; a colour or a level switches the
//! light on; brighter and dimmer are one level, and stop at the ends; warmer
//! and cooler are one step along white, warm and orange, keep the level, and
//! stop at the ends. A light that is off is not dark: the ring keeps a faint
//! glow, the sign that the lamp can hear, and the answer says so.
//!
//! While something is drawn over the person's light (a skill's glow, a
//! self-test's colour) nothing is "already" so: the person's light is asked for
//! even when it is theirs, since a person's ask is what ends the glow (#993).
use crate::looks::Look;
use pai_ipc::settled::{Function, Outcome};
use pai_msgs::{Light, LightPattern, PatternKind};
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
pub const NO_SUCH: &str = "That is not something my light can do.";
/// The tool's name.
pub const LIGHT: &str = "light";
/// What `to` takes beside the ten colours and the levels.
const WAYS: [&str; 6] = ["on", "off", "brighter", "dimmer", "warmer", "cooler"];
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

/// What `light` was asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Asked {
    /// The one word, or, of a light asked for whole, its colour, or `off`.
    pub to: String,
    /// The light whole, colour and level at once, as the app sets it.
    pub whole: Option<Light>,
    /// For how long, and then as it was. None, and no `until` either: it stays, as the person's own light.
    pub seconds: Option<u64>,
    /// How it moves, for a light that ends by itself.
    pub pattern: Option<PatternKind>,
    /// It ends by who is there: sooner than its `seconds`, or by this alone.
    pub until: Option<Until>,
    /// The scene `to` names, if it is one and no colour.
    pub look: Option<Look>,
}

impl Asked {
    /// Whether it goes back by itself to the light the person has.
    pub fn ends(&self) -> bool {
        self.seconds.is_some() || self.until.is_some()
    }
}

/// The argument for a light that ends by who is there: one of [`Until`].
pub const UNTIL: &str = "until";

/// Who has to be there, or gone, for a light to end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Until {
    /// It is for while nobody is there: whoever comes has their own light at once.
    Someone,
    /// It is for whoever is there now, and stays for as long as they do.
    Nobody,
}

impl Until {
    /// Why such a light would be for no one, with `someone` there, nobody, or None while that isn't known. For while nobody is
    /// there, it would be over in the first look; for whoever is there, it would stand until they come and go again. Its asker
    /// is refused it: answered yes, light out was "done" a minute after they left, and their light burned on until they were back.
    pub fn for_no_one(self, someone: Option<bool>) -> Option<&'static str> {
        match (self, someone) {
            (Self::Someone, Some(true)) => Some("Somebody may still be here, so my light stays."),
            (Self::Someone, None) => {
                Some("I can't tell whether anybody is here, so my light stays.")
            }
            (Self::Nobody, Some(false)) => Some("Nobody is here."),
            (Self::Someone, Some(false)) | (Self::Nobody, _) => None,
        }
    }
}

/// The longest a light may be asked for to end by itself: a day. Longer is a light that stays.
pub const MOST_SECONDS: u64 = 24 * 60 * 60;
const PATTERNS: [&str; 3] = ["breathe", "candle", "pulse"];

/// What `args` ask for: `to`, the one word it is to be, `seconds` or `until` for a light that ends by itself,
/// and beside it a `pattern`, which with neither stays for as long as they do; or `light` alone, a light whole that stays ([`whole`]). None for anything
/// else, or anything more.
pub fn asked(args: &Value) -> Option<Asked> {
    let args = args.as_object()?;
    if let Some(light) = args.get(WHOLE).filter(|_| args.len() == 1) {
        return whole(light);
    }
    let known = |name: &String| ["to", "seconds", "pattern", UNTIL].contains(&name.as_str());
    if !args.keys().all(known) {
        return None;
    }
    let seconds = match args.get("seconds") {
        None => None,
        Some(seconds) => Some((seconds.as_u64()).filter(|s| (1..=MOST_SECONDS).contains(s))?),
    };
    let pattern = match args.get("pattern") {
        None => None,
        Some(pattern) => Some(serde_json::from_value(pattern.clone()).ok()?),
    };
    let until = match args.get(UNTIL) {
        None => None,
        Some(until) => Some(match until.as_str()? {
            "someone" => Until::Someone,
            "nobody" => Until::Nobody,
            _ => return None,
        }),
    };
    let to = to(args)?;
    let look = Look::named(&to);
    if look.is_some() && pattern.is_some() {
        // A scene moves by itself.
        return None;
    }
    // "Candlelight, please" names no time: it stays for as long as they do. Refused, nothing came (Light, 28 Dec).
    let for_them = (pattern.is_some() || look.is_some()) && seconds.is_none();
    Some(Asked {
        to,
        whole: None,
        seconds,
        pattern,
        until: until.or(for_them.then_some(Until::Nobody)),
        look,
    })
}

/// The argument for a light whole. The app's alone ([`crate::Calls`]), and no model is told of it.
pub const WHOLE: &str = "light";

/// A light whole, `{on, colour, level}`, if there is such a light.
fn whole(light: &Value) -> Option<Asked> {
    let light: Light = serde_json::from_value(light.clone()).ok()?;
    light.check().ok()?;
    let to = if light.on {
        light.colour.as_str()
    } else {
        "off"
    };
    Some(Asked {
        to: to.to_owned(),
        whole: Some(light),
        seconds: None,
        pattern: None,
        until: None,
        look: None,
    })
}

/// The one word `to`, a level as a number or a word.
fn to(args: &serde_json::Map<String, Value>) -> Option<String> {
    let to = match args.get("to")? {
        Value::String(to) => to.clone(),
        Value::Number(level) => level.to_string(),
        _ => return None,
    };
    let known = WAYS.contains(&to.as_str()) || Light::LOOKS.contains(&to.as_str());
    (known || Light::is_colour(&to) || level_of(&to).is_some()).then_some(to)
}

fn level_of(to: &str) -> Option<u8> {
    (1..=Light::BRIGHTEST).find(|level| level.to_string() == to)
}

/// How `light` moves as `kind`, at the kind's own time, a breath down to the lowest level, and the
/// light it moves in: `light`, raised where it is too low to the level the kind is seen at. None
/// where the light is off.
pub fn pattern(kind: PatternKind, light: Light) -> Option<(LightPattern, Light)> {
    let pattern = LightPattern {
        kind,
        period_ms: LightPattern::default_ms(kind),
        low: 1,
        beat_ms: None,
        high_us: None,
    };
    let seen = |level: &u8| pattern.check(*level).is_ok();
    let level = (light.level..=Light::BRIGHTEST).find(seen)?;
    light.on.then_some((pattern, Light { level, ..light }))
}

/// What a light that ends by itself is answered with: `seconds` from now, or as `until` has it.
pub fn for_a_while_line(light: &Light, asked: &Asked) -> String {
    let Asked {
        seconds,
        until,
        look,
        ..
    } = *asked;
    let time = match (seconds, until) {
        (Some(1), _) => "for 1 second".to_owned(),
        (Some(60), _) => "for 1 minute".to_owned(),
        (Some(3600), _) => "for 1 hour".to_owned(),
        (Some(s), _) if s % 3600 == 0 => format!("for {} hours", s / 3600),
        (Some(s), _) if s % 60 == 0 => format!("for {} minutes", s / 60),
        (Some(s), _) => format!("for {s} seconds"),
        (None, Some(Until::Nobody)) => "until nobody is there".to_owned(),
        (None, _) => "until somebody comes".to_owned(),
    };
    let is = if light.on {
        format!(
            "{}, at level {} of {}",
            match look {
                Some(look) => look.spoken(),
                None => spoken(&light.colour),
            },
            light.level,
            Light::BRIGHTEST
        )
    } else {
        "off".to_owned()
    };
    format!("My light will be {is}, {time}, and then as it was.")
}

/// The job `args` ask for, from `shown`, the light the ring says it shows,
/// and whether something is drawn over it (`covered`). What the light can't do
/// is refused before anything is read.
pub fn job(args: &Value, shown: Option<Light>, covered: bool) -> Job {
    let Some(asked) = asked(args) else {
        return failed(NO_SUCH);
    };
    // For a while, it is asked for even when it is so already: it may be changed meanwhile.
    let covered = covered || asked.ends();
    let Asked {
        to, whole, look, ..
    } = asked;
    let Some(now) = shown else {
        return failed(UNREAD);
    };
    if let Some(look) = look {
        // Begun by its own line, as every light that ends by itself is.
        return ask(look.nearest(&now), String::new());
    }
    if let Some(light) = whole {
        return if light == now && !covered {
            already("My light is already like that.")
        } else if light.on {
            let said = colour_line(&light.colour);
            ask(light, said)
        } else {
            ask(light, OFF)
        };
    }
    match to.as_str() {
        "on" => on(now, covered),
        "off" => off(now, covered),
        "brighter" => brighter(now, covered),
        "dimmer" => dimmer(now, covered),
        "warmer" => warmth(now, covered, true),
        "cooler" => warmth(now, covered, false),
        to => match level_of(to) {
            Some(level) => at_level(level, now, covered),
            None => colour(to, now, covered),
        },
    }
}

/// Whether `args` ask for a light worked out from the one they see: a step, a level or a colour. On and off are
/// about their own.
pub fn goes_from_what_shows(args: &Value) -> bool {
    asked(args).is_some_and(|asked| asked.whole.is_none() && !["on", "off"].contains(&&*asked.to))
}

/// Whether `args` ask for the most light there is: the brightest level by name, or more than that, which `shown` has already.
pub fn wants_most(args: &Value, shown: Option<&Light>) -> bool {
    let has_most = shown.is_some_and(|light| light.on && light.level >= Light::BRIGHTEST);
    let most = |to: &str| level_of(to) == Some(Light::BRIGHTEST) || to == "brighter" && has_most;
    asked(args).is_some_and(|asked| asked.whole.is_none() && !asked.ends() && most(&asked.to))
}

/// What they are told as a limit on the light goes for them.
pub const NO_LIMIT_NOW: &str = "My light was held down for the night. It isn't any more until the next, and gets brighter now.";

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

/// One of the levels, on, in the colour it had.
fn at_level(level: u8, now: Light, covered: bool) -> Job {
    let most = Light::BRIGHTEST;
    if now.on && now.level == level && !covered {
        return already(format!("My light is already at level {level} of {most}."));
    }
    let said = format!("My light is at level {level} of {most} now.");
    let light = Light {
        on: true,
        level,
        ..now
    };
    ask(light, said)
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

/// The light's one tool as the lamp's model is told of it.
pub fn catalog() -> Vec<Function> {
    let to: Vec<String> = (WAYS.iter().chain(&Light::COLOURS))
        .map(|word| (*word).to_owned())
        .chain((1..=Light::BRIGHTEST).map(|level| level.to_string()))
        .collect();
    vec![Function {
        name: LIGHT,
        description: "Change your own light, when somebody asks for it. Without seconds it holds until you put your light out yourself, as you do when nobody is there; what they want of it for then, however they say it, is from_now_on. seconds only when they say for how long, and then it goes back to what it was: \"your light on for ten minutes\" is on with seconds 600, and no timer. For \"a moment\", 5. pattern is how it moves, beside to: \"be a candle\" is to warm, pattern candle; without seconds it stays for as long as they are here. A colour by its name: warm is a warm white, and white and warm are colours, not brightness (\"make it warm\" is warm, \"make it white\" is white). brighter and dimmer are one step, for more light, or for a light too bright, harsh or not soft enough; 1 to 5 goes straight to that level: \"as bright as you can\" is 5, \"as low as you can\" is 1. warmer (cosier, more golden) and cooler (whiter, more like daylight) are one step in tone, also for \"a little warm\" or \"a bit cooler\". on and off keep its colour. \"Turn yourself up\" or \"down\" is your voice, not your light.",
        parameters: Some(json!({
            "type": "object",
            "properties": {
                "to": {"type": "string", "enum": to},
                "seconds": {"type": "integer", "minimum": 1, "maximum": MOST_SECONDS},
                "pattern": {"type": "string", "enum": PATTERNS}
            },
            "required": ["to"]
        })),
    }]
}

#[cfg(test)]
#[path = "jobs_tests.rs"]
mod tests;
