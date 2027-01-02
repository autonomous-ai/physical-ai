//! For `tools/brain-v3-acceptance/run-lamps-wire.py` only: says on one virtual lamp's bus what its
//! voice, its speaker, its gate or its ears would, from lines on standard input, `saying WORDS`,
//! `private WORDS`, `over`, `stop`, and for a sentence with its name in it `named WORDS` and `sounding` (its first moment
//! plays now), and `turn LINE` for a person's line with words, over. It stays alive, so a reader can see who sent.
use pai_bus::{Bus, monotonic_us};
use pai_msgs::{
    ActRequest, GateStop, HearingTurn, PlayedEnd, SpeakerPlayed, StopBy, TurnState, VoiceSaying,
};
use std::io::BufRead;

fn main() -> std::io::Result<()> {
    let mut args = std::env::args().skip(1);
    let (Some(root), Some(part)) = (args.next(), args.next()) else {
        return Err(std::io::Error::other(
            "usage: lamps-stand-in BUS speak|sound|gate|hear",
        ));
    };
    let bus = Bus::new(std::path::PathBuf::from(root))?;
    let (topic, declaration) = match part.as_str() {
        "speak" => (VoiceSaying::TOPIC, VoiceSaying::declaration()),
        "sound" => (SpeakerPlayed::TOPIC, SpeakerPlayed::declaration()),
        "hear" => (HearingTurn::TOPIC, HearingTurn::declaration()),
        _ => (ActRequest::TOPIC, ActRequest::declaration()),
    };
    let mut publisher = bus.publisher_declared(topic, &declaration, &part)?;
    let mut said = 0;
    for line in std::io::stdin().lock().lines() {
        let line = line?;
        let (what, words) = line.split_once(' ').unwrap_or((line.as_str(), ""));
        said += 1;
        let named = matches!(what, "named" | "sounding");
        let of = if named { "say-name" } else { "say-1" }.to_owned();
        let now = monotonic_us();
        match what {
            "turn" => publisher.publish_json(
                now,
                &HearingTurn {
                    line: words.to_owned(),
                    state: TurnState::Ended,
                    since_us: now,
                    request: None,
                    words: Some(true),
                    began_after: false,
                    faint: false,
                },
            )?,
            "saying" | "private" | "named" => publisher.publish_json(
                now,
                &VoiceSaying {
                    private_read: what == "private",
                    of,
                    at: 0,
                    words: words.to_owned(),
                    from: 0,
                    to: None,
                },
            )?,
            "over" | "sounding" => publisher.publish_json(
                now,
                &SpeakerPlayed {
                    of: Some(of),
                    from: 0,
                    to: 480,
                    start_us: now,
                    end_us: now + 10_000,
                    level: 0.5,
                    coming: Vec::new(),
                    ended: (!named).then_some(PlayedEnd::Whole),
                },
            )?,
            _ => publisher.publish_json(
                now,
                &GateStop {
                    id: format!("touch-{said}"),
                    by: StopBy::Touch,
                    at_us: now,
                    said_us: None,
                }
                .asks(),
            )?,
        };
    }
    Ok(())
}
