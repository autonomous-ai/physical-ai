//! What the lamp's own eyes say that somebody is doing (`world/doing`), put into a sentence for a thought (contract 0.621, the PM on #13392, 1 January: no fact is kept from the thinking that a
//! picture sends it anyway). It begins no thought and holds none back; only that they are on the phone does, as before.
use pai_msgs::WorldDoing;

/// The sentence, with how sure the eyes are, and that they are often wrong. No share is named: of clips in which each kind
/// comes as often as another they read 303 of 400 right (`docs/eyes.md`, "The activity read"), and at a desk, where most is work, a rare word is wrong far more often (Mirror PM on #13392). Nothing where they
/// see something else or aren't sure, which isn't that somebody does nothing. With `several` in view it is the nearest one's.
pub fn told(doing: &WorldDoing, several: bool) -> String {
    let what = match doing.kind.as_str() {
        "working" => "working",
        "reading" => "reading",
        "eating" => "eating",
        "drinking" => "drinking",
        pai_mind::moment::ON_A_CALL => "on a call",
        "resting" => "resting",
        _ => return String::new(),
    };
    let who = match several {
        true => "the one nearest to you seems to have",
        false => "they seem to have",
    };
    let long = pai_world_text::now::for_how_long(u64::from(doing.since_s) * 1_000_000);
    format!(
        "By your own eyes, which often misread this, {who} been {what} for {long} ({:.1} sure).\n",
        doing.sure
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doing(kind: &str) -> WorldDoing {
        WorldDoing {
            track: Some("f1".into()),
            kind: kind.into(),
            sure: 0.82,
            since_s: 180,
        }
    }

    #[test]
    fn it_says_what_they_do_and_that_it_may_be_wrong() {
        assert_eq!(
            told(&doing("reading"), false),
            "By your own eyes, which often misread this, they seem to have been reading for 3 min (0.8 sure).\n"
        );
        assert!(
            told(&doing("on_a_call"), true)
                .contains("the one nearest to you seems to have been on a call for 3 min")
        );
        assert_eq!(
            told(&WorldDoing::cleared(), false),
            "",
            "not sure is no word"
        );
        assert_eq!(
            told(&doing("juggling"), false),
            "",
            "nor is one it doesn't know"
        );
    }

    /// Every kind that the eyes can read has its word.
    #[test]
    fn no_kind_is_left_out() {
        for kind in [
            "working",
            "reading",
            "eating",
            "drinking",
            "on_a_call",
            "resting",
        ] {
            assert!(!told(&doing(kind), false).is_empty(), "{kind}");
        }
    }
}
