//! What its own light does while nobody is there (contract 0.533): whether it goes out until somebody is back, and whether it comes
//! on again. A short question of its own to the stream's model, beside the steps, as [`crate::once`] is. On the list with its skills, where
//! none is right most of the time, it was no question about the light: by day it stayed on in 10 of 10 (Qwen, 28 Dec).
//!
//! It is asked as something about the light is new, or as it said itself that it would look again, and until it has answered. No clock asks,
//! and no line said in the next room: with either, one yes by chance would do (Light and Builder 3, 28 Dec).
use crate::stream::View;
use pai_mind::model::Ask;
use pai_mind::now::for_how_long;
use serde_json::json;

/// What it is asked, ASKS being [`BURNS`] or [`OUT`].
const PROMPT: &str = include_str!("../../../deploy/robots/lamp/thought/light.md");
const BURNS: &str = "It burns there for no one. Do you let it go out until somebody is back, or leave it on? \
One who asked you to leave it on, in whatever words and for whomever, has it on until they take that back or the time they named for it \
is over, all night too and however long they are gone: nothing below weighs against it. With no such wish: whoever has only \
just gone is mostly back in a little while, by day too, and a light that goes out behind everybody who gets up is \
restless: leave it on, and look again. Once they are away for longer, a light that nobody sees is for nothing, and it goes out. Where \
it is dark without it, it waits longer: who comes in without a word would stand in the dark, and you don't see them. How it was with \
your light off holds for that hour of the day: what was light in the morning is dark in the evening. Once they have been gone for long, \
nobody is back soon.\n\
Answer with one line. Either \"out: \" and why. Or \"on, again in N min: \" and why, N being in how long you look at it again: \
nobody asks you before.";
const OUT: &str = "You had let it go out as nobody was there, and without it it is dark. Do you light it again until \
somebody is there? Yes for somebody who is just coming in, or who said that they would be back about now. A sudden sound in the dark just \
now may be somebody at the door, and better a light for nobody than them in the dark. With nothing heard and nobody expected it stays \
out: else a light goes on and off in a dark room.\n\
Answer with one line. Either \"out: \" and why. Or \"on, again in N min: \" and why, N being in how long you look whether somebody \
has come: nobody asks you before.";

/// Its light in an empty place, for one question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Light {
    /// It burns there for no one; else it has let it go out, and it is dark.
    pub burns: bool,
    /// How dark it is there without it, as far as it has seen.
    dark: Option<bool>,
    /// The newest sudden sound there, once it is out ([`may_be_somebody`]).
    sound_us: Option<u64>,
}

/// Whether an event of the world, as the thinking is told it, may be somebody who comes in where it is dark. That the room got busy or quiet
/// comes from the talk next door, 34 times in four hours with nobody there (Builder 3, 28 Dec), and the air is nobody.
pub(crate) fn may_be_somebody(event: &str) -> bool {
    event.split(' ').next() == Some("sudden_sound")
}

/// Its light as it has to do with an empty place now, and what it is told of it. That nobody counts as there says less than that its
/// eyes have seen the place empty: who sleeps at the desk with their face down no longer does (contract 0.390).
pub(crate) fn of(view: &View, sound_us: Option<u64>, now_us: u64) -> Option<(Light, String)> {
    let light = view.now.light.as_ref().filter(|_| view.nobody_here)?;
    let gone = view.world["seen"]["face_ms_ago"].as_u64();
    let gone = gone.map_or(String::new(), |ms| {
        format!(" The last face there was {} ago.", for_how_long(ms * 1_000))
    });
    let since = |at_us: u64| for_how_long(now_us.saturating_sub(at_us));
    let unlit = view.world["seen"]["unlit"].clone();
    let unlit = serde_json::from_value::<pai_msgs::SeenUnlit>(unlit).ok();
    let dark = unlit.as_ref().map(|unlit| unlit.dark);
    let own_out = !light.light.on && light.whose == pai_msgs::LightOwner::Lamp;
    if light.light.on && view.world["here"]["seen_empty"] == true {
        let without = match unlit {
            Some(unlit) => format!(
                "With your light off it was {} there, {} ago{}.",
                if unlit.dark { "dark" } else { "light" },
                since(unlit.at_us),
                at_the_clock(view, now_us.saturating_sub(unlit.at_us))
            ),
            None => "How dark it is there with your light off you haven't seen yet.".to_owned(),
        };
        // Told only how long it burns, it put out again what it had lit a minute before for a sound, 4 of 8 times (Qwen, 28 Dec).
        let again = light.ask.as_ref().is_some_and(|ask| ask.ends_with(ASK));
        let lit = light.since_us.map_or(String::new(), |at_us| match again {
            true => format!(
                " You had let your light go out, and lit it again {} ago, as somebody might have been coming in.",
                since(at_us)
            ),
            false => format!(" Your light has been on for {}.", since(at_us)),
        });
        let told =
            format!("Your eyes have looked, and nobody is at your place.{gone}{lit} {without}\n");
        let light = Light {
            burns: true,
            dark,
            sound_us: None,
        };
        return Some((light, told));
    }
    if own_out && view.now.eyes.is_some_and(|eyes| eyes.dark) {
        let out = light.since_us.map_or(String::new(), |at_us| {
            format!(" You let your light go out {} ago.", since(at_us))
        });
        let since_out = |at_us: &u64| light.since_us < Some(*at_us);
        let heard = sound_us.filter(since_out).map_or(String::new(), |at_us| {
            let ago = crate::stream::ago(now_us.saturating_sub(at_us));
            format!(" You heard a sudden sound there {ago}.")
        });
        let light = Light {
            burns: false,
            dark,
            sound_us,
        };
        return Some((
            light,
            format!("It is dark, and nobody is there.{gone}{out}{heard}\n"),
        ));
    }
    None
}

/// What the clock said `ago_us` ago: ", at 09:05". Told how long ago alone, it took how light it was in the morning for how it is in the
/// evening, 8 of 10 times (Qwen, 28 Dec).
fn at_the_clock(view: &View, ago_us: u64) -> String {
    let Some((minute, _)) = view.clock else {
        return String::new();
    };
    let day = 24 * 60;
    let ago = (ago_us / 60_000_000) % day;
    let at = (u64::from(minute) + day - ago) % day;
    format!(", at {:02}:{:02}", at / 60, at % 60)
}

/// What a step is told beside that its light is off, while it had let it go out: told only "off", it wished for light 55 times in two
/// hours alone (Builder 3, 28 Dec).
pub(crate) fn beside_it(view: &View) -> &'static str {
    let out = |light: &pai_msgs::WorldLight| {
        !light.light.on && light.ask.as_ref().is_some_and(|ask| ask.ends_with(ASK))
    };
    match view.nobody_here && view.now.light.as_ref().is_some_and(out) {
        true => "You let your light go out yourself until somebody is there, and nobody is.\n",
        false => "",
    }
}

/// The question: `asked` is what everybody asked of it, and `moment` its day and how things are.
pub(crate) fn ask(light: &Light, asked: &str, moment: &str) -> Ask {
    let mut told = PROMPT
        .trim()
        .replace("ASKS", if light.burns { BURNS } else { OUT });
    if !asked.is_empty() {
        told = format!("{told}\n\n{asked}");
    }
    Ask {
        messages: vec![
            json!({"role": "system", "content": told}),
            json!({"role": "user", "content": moment}),
        ],
        ..Ask::default()
    }
    .of("whether its light burns for nobody", 200)
}

/// What it answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Answer {
    /// Its light goes out, or on again. One that it lights is looked at again in so long, if it said when: asked anew a minute after its own
    /// choice, it took that back, 4 of 10 times (Qwen, 28 Dec).
    Turn(Option<u64>),
    /// It stays as it is, and is looked at again in so long, if it said when.
    Stays(Option<u64>),
}

/// Reads "out: they have gone", "on, again in 20 min: ...". None: it can't be read, and that is no answer.
pub(crate) fn read(burns: bool, said: &str) -> Option<Answer> {
    let said = said.trim_start_matches(|c: char| !c.is_alphanumeric());
    let end = said.find(|c: char| !c.is_alphanumeric());
    let (word, rest) = said.split_at(end.unwrap_or(said.len()));
    match (word.to_ascii_lowercase().as_str(), burns) {
        ("out", true) => Some(Answer::Turn(None)),
        ("on", false) => Some(Answer::Turn(again_us(rest))),
        ("out", false) => Some(Answer::Stays(None)),
        // When it looks again is half of this answer.
        ("on", true) => again_us(rest).map(|us| Answer::Stays(Some(us))),
        _ => None,
    }
}

/// "again in 20 min", "again in 1.5 h": in how long it looks again, as it said itself.
pub fn again_us(said: &str) -> Option<u64> {
    let (_, rest) = said.split_once("again in")?;
    let rest = rest.trim_start();
    let end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
    let (number, unit) = rest.split_at(end);
    let unit_us = match unit.trim_start().chars().next()? {
        'm' => 60e6,
        'h' => 3_600e6,
        _ => return None,
    };
    let number = number.parse::<f64>().ok().filter(|number| *number > 0.0)?;
    Some((number * unit_us) as u64)
}

/// How the ask of its light ends, by which `world/state` tells it from any other light of its own.
pub(crate) const ASK: &str = "-light-0";

/// When it is asked, and what of it is answered.
#[derive(Default)]
pub(crate) struct Asked {
    answered: Option<Light>,
    again_us: Option<u64>,
    /// The last question came to nothing: asked again once the model has answered a step, and not before.
    missed: bool,
    /// What it asked of its light, by its ask, and whether that burned: until it is so.
    pub turned: Option<(String, bool)>,
}

impl Asked {
    /// Whether it is to be asked about its light now.
    pub fn due(&self, light: &Light, now_us: u64) -> bool {
        let new = self.answered.as_ref() != Some(light);
        let again = self.again_us.is_some_and(|at_us| at_us <= now_us);
        (new || again) && !self.missed && self.turned.is_none()
    }

    /// `light` was answered, to be looked at again at `again_us`.
    pub fn stays(&mut self, light: Light, again_us: Option<u64>) {
        *self = Self {
            answered: Some(light),
            again_us,
            ..Self::default()
        };
    }

    /// No answer came, or what it asked of its light didn't come to be.
    pub fn came_to_nothing(&mut self) {
        self.turned = None;
        self.missed = true;
    }

    /// The model has answered a step.
    pub fn answers_again(&mut self) {
        self.missed = false;
    }
}
