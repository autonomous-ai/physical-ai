//! A remark about the lamp is not a call, on the second route in a busy room
//! (#4175), off unless `PAI_REMARK_ABOUT_IT=on`.
//!
//! On lamp-4ace on 28 October, in build 8327's busy_day check, two
//! colleagues talked at a desk. "That lamp is cute, where did you get it?"
//! was heard as "That lamp is cute." and let out for the lamp's name heard
//! in the room's sound; the lamp answered "Thanks. I'd blush if I could."
//! Its own answer then made a conversation going on, and the next two desk
//! lines ("Do you want coffee? I'm going downstairs.", heard as "Do you want
//! confidence?", and "Yes please, a latte, no sugar.") were answered as part
//! of it.
//!
//! With the switch, in a busy room:
//! - a line let out only for the name heard ([`talked_about`]: every "lamp"
//!   in its words follows "that", "this", "the", "your" and the like), with
//!   no face turned to the lamp, no tap and no call in its words, is held:
//!   the lamp was talked about, not to, and a living thing says nothing;
//! - a line let out for the name heard in the room's sound alone, with no
//!   call in its words, no face turned and no tap, opens no conversation:
//!   its answer neither starts the call's window nor renews the one going
//!   on, so the next line needs a sign of its own.
//!
//! A line said to the lamp ("Lamp, is it cute?", "Hey lamp") keeps its call:
//! its "lamp" follows no determiner. So does one that asks or tells it
//! something with the lamp as its object ("Turn off the lamp.", "Can you dim
//! the lamp?", "Is the lamp on?"): a clause that names the lamp and asks
//! anything is no remark ([`crate::remarks::asks_in`]). Without the switch,
//! as before.

/// Why the rule holds a remark, as its journal says it after "held back: ".
pub const HELD: &str =
    "a busy room: the lamp was talked about, not to (a remark about it), so it says nothing";

/// Words that make the "lamp" after them a thing talked about.
const ABOUT: &[&str] = &[
    "that", "this", "the", "your", "my", "a", "our", "his", "her", "their", "these", "those",
];

/// Words that ask the lamp to move when a clause begins with them ("Tilt
/// the lamp up.", "Point the lamp at my desk."): its head's own moves, which
/// [`crate::remarks::asks_in`]'s doing words leave out (Reviewer-three's
/// narrower P2 on #4201).
const MOVES: &[&str] = &[
    "lower", "raise", "lift", "tilt", "point", "aim", "move", "face", "nod", "lean", "angle",
    "bend", "swing", "rotate", "bring", "shine", "light", "wake",
];

/// Comparatives of its light or place that state a need when they come
/// after the lamp ("I need the lamp brighter."). "Lighter" is left out: it
/// is said of weight too ("My lamp is lighter than yours."), and a bare
/// "need" or "want" is no need ("I want that lamp.", "We need a lamp like
/// that."). A comparative right before "than" compares and asks nothing:
/// "That lamp is brighter than mine." (Thirteen's P3 on #4239).
const MORE: &[&str] = &[
    "brighter", "dimmer", "darker", "warmer", "cooler", "higher", "lower", "closer",
];

/// Whether a clause says "lamp" or "lamb" (one or many, or its own).
fn named(clause: &str) -> bool {
    clause
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .map(str::to_lowercase)
        .any(|word| {
            matches!(
                word.trim_end_matches("'s"),
                "lamp" | "lamps" | "lamb" | "lambs"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
}
