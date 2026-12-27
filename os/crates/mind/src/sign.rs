//! What the ring shows over the light (`light/sign`), in words, for somebody who asks "what was that light?". Its looks
//! come from the program that drew it, and the reason stands here in one place, never worked out of a colour.
use pai_msgs::{LightSign, SignLooks, SignMoves, SignWhat};
use std::time::Duration;

/// Why each sign shows. None for one that is told as the act it is ([`crate::lately`]), and for its voice and a hand on
/// its head, which are told by themselves.
fn reason(what: SignWhat) -> Option<&'static str> {
    Some(match what {
        SignWhat::Offline => "you couldn't reach the internet",
        SignWhat::Slide => "your privacy slide was shut, so you could neither hear nor see",
        SignWhat::Muted => "you were muted",
        SignWhat::Asleep => "you were asleep",
        SignWhat::Updating => "you were installing an update",
        SignWhat::Updated => "your update was done",
        SignWhat::UpdateFailed => "your update didn't work",
        SignWhat::WillSleep => "somebody held your button to put you to sleep",
        SignWhat::WillTurnOff => "somebody held your button to turn you off",
        SignWhat::WillOpenSetup => "somebody held RESET to set your Wi-Fi again",
        SignWhat::WillReset => "somebody held RESET, which erases you",
        SignWhat::Folds => "you got ready to be unplugged",
        SignWhat::Called
        | SignWhat::Touched
        | SignWhat::Notice
        | SignWhat::Startled
        | SignWhat::Thinks
        | SignWhat::WaitsForThem
        | SignWhat::Speaks
        | SignWhat::Hand => return None,
    })
}

fn looked(looks: &SignLooks) -> String {
    let colour = match looks.colour.as_deref() {
        None => String::new(),
        // As a person who saw it would name the ring's amber.
        Some("warm") => " orange".to_owned(),
        Some(colour) => format!(" {colour}"),
    };
    match looks.moves {
        SignMoves::Still => format!("was lit{colour}"),
        SignMoves::Brighter => "got brighter".to_owned(),
        SignMoves::Darker => "got darker".to_owned(),
        SignMoves::Breathes => format!("breathed{colour}, slowly"),
        SignMoves::Round => format!("had a point of{colour} light going round"),
        SignMoves::Blinks => format!("blinked{colour}"),
        SignMoves::WithVoice => "moved with your voice".to_owned(),
        SignMoves::Dark => "was dark".to_owned(),
    }
}

/// One that is over, told beside when it began: "your ring breathed red, slowly, for 3 min, as …".
pub fn over(what: SignWhat, looks: &SignLooks, lasted: Duration) -> Option<String> {
    let reason = reason(what)?;
    let lasted = pai_msgs::status::long(lasted);
    Some(format!(
        "your ring {}, for {lasted}, as {reason}",
        looked(looks)
    ))
}

/// The one that shows now, told before the light under it.
pub fn now(sign: &LightSign, now_us: u64) -> Option<String> {
    let reason = reason(sign.what?)?;
    let since = Duration::from_micros(now_us.saturating_sub(sign.since_us?));
    let looks = looked(sign.looks.as_ref()?);
    Some(format!(
        "Over your light your ring shows a sign now, since {}: it {looks}, as {reason}.",
        crate::ago(since)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};

    const MIN: Duration = Duration::from_secs(60);

    fn looks(colour: Option<&str>, moves: SignMoves) -> SignLooks {
        SignLooks {
            colour: colour.map(str::to_owned),
            moves,
        }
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
            "will_sleep": over(SignWhat::WillSleep, Some("blue"), Still),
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
