//! Asks that need no model, done at the usage limit (#7346, done-when 4).
//! While the relay refuses the chat with its
//! usage limit, a heard English line that is plainly a light or volume
//! ask runs the same function the model would have called, and the lamp
//! says that function's own short line. Other requests follow the ordinary usage-limit path.
//!
//! The words are matched whole: once the lamp's name, a greeting and
//! politeness are set aside, every word left must belong to the ask, so
//! "it's too bright outside" or "is the light on?" is no ask. A question
//! is never one.

#[cfg(test)]
mod tests {
    use super::*;

    /// Each line and the function it asks for; `None` for no plain ask.
    #[test]
    fn matches_only_plain_light_and_volume_asks() {
        let cases: &[(&str, Option<(&str, Value)>)] = &[
            ("Turn the light on.", Some(("light_on", json!({})))),
            (
                "Hey Lamp, lights off please.",
                Some(("light_off", json!({}))),
            ),
            ("Switch off the light", Some(("light_off", json!({})))),
            ("Lights out.", Some(("light_off", json!({})))),
            ("Make it brighter.", Some(("light_brighter", json!({})))),
            ("Brighter?", None),
            ("Lamp, it's too dark", None),
            ("Too dark.", Some(("light_brighter", json!({})))),
            ("Turn the light up.", Some(("light_brighter", json!({})))),
            ("Dim the light.", Some(("light_dimmer", json!({})))),
            (
                "Turn the light down a bit.",
                Some(("light_dimmer", json!({}))),
            ),
            ("Too bright.", Some(("light_dimmer", json!({})))),
            (
                "Make it a little warmer.",
                Some(("light_warmer", json!({}))),
            ),
            (
                "Make the light a bit warm.",
                Some(("light_warmer", json!({}))),
            ),
            (
                "Make it warm.",
                Some(("light_colour", json!({"colour": "warm"}))),
            ),
            ("Cooler please.", Some(("light_cooler", json!({})))),
            (
                "Make the light red.",
                Some(("light_colour", json!({"colour": "red"}))),
            ),
            (
                "Turn it blue.",
                Some(("light_colour", json!({"colour": "blue"}))),
            ),
            (
                "Set the light to violet.",
                Some(("light_colour", json!({"colour": "purple"}))),
            ),
            ("Louder.", Some(("volume_up", json!({})))),
            ("Speak up.", Some(("volume_up", json!({})))),
            ("Turn yourself up.", Some(("volume_up", json!({})))),
            ("Turn the volume down.", Some(("volume_down", json!({})))),
            ("Quieter, please.", Some(("volume_down", json!({})))),
            ("Too loud.", Some(("volume_down", json!({})))),
            // Not plain: questions, talk, the ambiguous and the mixed.
            ("Is the light on?", None),
            ("What time is it?", None),
            ("Set a timer for five minutes.", None),
            ("It's too bright outside today.", None),
            ("Turn it up.", None),
            ("Turn it off.", None),
            ("Red.", None),
            ("Cool, thanks.", None),
            ("Turn the light louder.", None),
            ("Make your voice brighter.", None),
            ("Make it brighter and tell me a joke.", None),
            ("Turn the light on and the volume up.", None),
            ("I said the lights were brighter yesterday.", None),
            ("", None),
            // The name and a greeting, read as a call reads them (#7612:
            // asks said with the name were not done at the limit).
            (
                "Hey Lamp, make it brighter.",
                Some(("light_brighter", json!({}))),
            ),
            ("hey lamb quieter", Some(("volume_down", json!({})))),
            (
                "Hey, Lamp. Turn the light red.",
                Some(("light_colour", json!({"colour": "red"}))),
            ),
            ("Hello Lamp, quieter.", Some(("volume_down", json!({})))),
            (
                "Hey Lampy, make it brighter.",
                Some(("light_brighter", json!({}))),
            ),
            (
                "Lynn, turn the light red.",
                Some(("light_colour", json!({"colour": "red"}))),
            ),
            (
                "Make it brighter, Lamp.",
                Some(("light_brighter", json!({}))),
            ),
            ("Hey Lamp, is the light on?", None),
            ("Hey Lampy, what time is it", None),
            // A word written for the name, not said as one, stays a word.
            ("Make the plan brighter.", None),
        ];
        for (said, want) in cases {
            assert_eq!(&matched(said), want, "{said:?}");
        }
    }

    /// Each line and whether it plainly asks the lamp's time (#7642).
    #[test]
    fn asks_the_time_only_plainly() {
        let cases = [
            ("What time is it?", true),
            ("Hey lamp, what time is it now?", true),
            ("Hey Lampy, what time is it", true),
            ("What's the time, please?", true),
            ("What\u{2019}s the time?", true),
            ("What is the time?", true),
            ("Can you tell me the time?", true),
            ("Do you know what time it is?", true),
            ("What time is it in London?", false),
            ("What time does the shop close?", false),
            ("What time is the meeting?", false),
            ("Set a timer for five minutes.", false),
            ("Time to go.", false),
            ("", false),
        ];
        for (said, want) in cases {
            assert_eq!(asks_the_time(said), want, "{said:?}");
        }
    }
}
