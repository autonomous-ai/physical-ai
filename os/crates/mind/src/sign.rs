//! What the ring shows over the light (`light/sign`), in words, for somebody who asks "what was that light?". Its looks
//! come from the program that drew it, and the reason stands here in one place, never worked out of a colour.
use pai_msgs::{LightSign, SignLooks, SignMoves, SignWhat};
use std::time::Duration;

/// Why each sign shows, while it does and once it is over. None for one that is told as the act it is ([`crate::lately`]), and for its voice and a hand on
/// its head, which are told by themselves.
fn reason(what: SignWhat) -> Option<(&'static str, &'static str)> {
    Some(match what {
        SignWhat::Offline => (
            "you can't reach the internet",
            "you couldn't reach the internet",
        ),
        SignWhat::Slide => (
            "your privacy slide is shut",
            "your privacy slide was shut, so you could neither hear nor see",
        ),
        SignWhat::Muted => ("you are muted", "you were muted"),
        SignWhat::Asleep => ("you are asleep", "you were asleep"),
        SignWhat::Updating => (
            "you are installing an update",
            "you were installing an update",
        ),
        SignWhat::Updated => ("your update is done", "your update was done"),
        SignWhat::UpdateFailed => ("your update didn't work", "your update didn't work"),
        SignWhat::WillSleep => (
            "somebody holds your button to put you to sleep",
            "somebody held your button to put you to sleep",
        ),
        SignWhat::WillTurnOff => (
            "somebody holds your button to turn you off",
            "somebody held your button to turn you off",
        ),
        SignWhat::WillOpenSetup => (
            "somebody holds RESET to set your Wi-Fi again",
            "somebody held RESET to set your Wi-Fi again",
        ),
        SignWhat::WillReset => (
            "somebody holds RESET, which erases you",
            "somebody held RESET, which erases you",
        ),
        SignWhat::Folds => (
            "you get ready to be unplugged",
            "you got ready to be unplugged",
        ),
        SignWhat::Hears
        | SignWhat::Called
        | SignWhat::Touched
        | SignWhat::Notice
        | SignWhat::Startled
        | SignWhat::Thinks
        | SignWhat::WaitsForThem
        | SignWhat::Speaks
        | SignWhat::Hand => return None,
    })
}

/// How it looks, or looked.
fn looks(looks: &SignLooks, now: bool) -> String {
    let colour = match looks.colour.as_deref() {
        None => String::new(),
        // As a person who saw it would name the ring's amber.
        Some("warm") => " orange".to_owned(),
        Some(colour) => format!(" {colour}"),
    };
    let (is, was) = match looks.moves {
        SignMoves::Still => ("is lit", "was lit"),
        SignMoves::Brighter => return if now { "is brighter" } else { "got brighter" }.to_owned(),
        SignMoves::Darker => return if now { "is darker" } else { "got darker" }.to_owned(),
        SignMoves::Breathes => ("slowly breathes", "slowly breathed"),
        SignMoves::Round => ("has light going round", "had light going round"),
        SignMoves::Blinks => ("blinks", "blinked"),
        SignMoves::WithVoice => ("moves with your voice", "moved with your voice"),
        SignMoves::Dark => ("is dark", "was dark"),
    };
    format!("{}{colour}", if now { is } else { was })
}

/// One that is over, told beside when it began: "your ring slowly breathed red, for 3 min, as …".
pub fn over(what: SignWhat, looks: &SignLooks, lasted: Duration) -> Option<String> {
    let (_, reason) = reason(what)?;
    let looked = self::looks(looks, false);
    let lasted = crate::ago(lasted);
    let lasted = lasted.trim_end_matches(" ago");
    Some(format!("your ring {looked}, for {lasted}, as {reason}"))
}

/// The one that shows now, told before the light under it.
pub fn now(sign: &LightSign, now_us: u64) -> Option<String> {
    let (reason, _) = reason(sign.what?)?;
    let since = Duration::from_micros(now_us.saturating_sub(sign.since_us?));
    let looks = looks(sign.looks.as_ref()?, true);
    Some(format!(
        "Your ring {looks} now, since {}, as {reason}.",
        crate::ago(since)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const SECOND: Duration = Duration::from_secs(1);
    const MIN: Duration = Duration::from_secs(60);

    fn looks(colour: Option<&str>, moves: SignMoves) -> SignLooks {
        SignLooks {
            colour: colour.map(str::to_owned),
            moves,
        }
    }

    /// What shows now stands before the light it covers, and goes with it.
    #[test]
    fn the_sign_that_shows_is_told_before_the_light_under_it() {
        let minute = 60_000_000_u64;
        let mut world = json!({"self": {
            "light": {"on": true, "colour": "warm", "level": 3, "whose": "person", "since_us": minute, "drawn": true},
            "sign": {"what": "updating", "since_us": 9 * minute, "looks": {"colour": "warm", "moves": "round"}}}});
        let told = |world: &Value| crate::now::Now::of(world).words(10 * minute);
        let text = told(&world);
        let sign = text.find("Your ring has light going round orange now, since 1 min ago, as you are installing an update.");
        let light = text.find("Your light now:");
        assert!(sign.is_some() && sign < light, "{text}");
        world["self"]["sign"] = json!({});
        assert!(!told(&world).contains("Your ring"), "none shows");
    }

    /// The words the count asks with are the ones that are told (`tools/brain-counts/lately/signs.py`).
    #[test]
    fn the_counts_words_are_these() {
        use SignMoves::{Breathes, Dark, Still};
        let over = |what, colour, moves| over(what, &looks(colour, moves), 3 * MIN).unwrap();
        let now = LightSign {
            what: Some(SignWhat::Updating),
            since_us: Some(1),
            looks: Some(looks(None, Breathes)),
            of: None,
        };
        let words = json!({
            "slide": over(SignWhat::Slide, Some("red"), Breathes),
            "slide, no light chosen": over(SignWhat::Slide, None, Dark),
            "offline": over(SignWhat::Offline, Some("warm"), Breathes),
            "asleep": over(SignWhat::Asleep, Some("warm"), Breathes),
            "will_sleep": super::over(SignWhat::WillSleep, &looks(Some("blue"), Still), 2 * SECOND).unwrap(),
            "updating": super::now(&now, 120_000_001).unwrap(),
        });
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tools/brain-counts/lately/sign-words.json"
        );
        let kept: Value = serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        assert_eq!(kept, words, "{words:#}");
    }

    /// One that has an entry as an act, its voice and a hand are told by those, and by nothing here.
    #[test]
    fn what_is_told_already_has_no_second_line() {
        for what in [
            SignWhat::Called,
            SignWhat::Thinks,
            SignWhat::Speaks,
            SignWhat::Hand,
        ] {
            assert_eq!(over(what, &looks(None, SignMoves::Brighter), MIN), None);
        }
    }
}
