//! The voice's side of a talk said as it is written (contract 0.153): each piece is a `voice/say`
//! goal of its own, asked in order on one thread, and `pai-voice` ends the first one's as the talk's.
//! A sound of an act's own (contract 0.250) is one goal, which begins at once or not at all.
use crate::{ACT_WAIT, BUS_NAME, Replied, claim_for, turns};
use pai_bus::{Bus, action::Client};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// The client, and the talk the voice took last: its ask, and the goal that is the whole talk's. The
/// sounds of the act that made the last one are kept the same way, each with that act.
pub(crate) struct Voice {
    client: Client,
    talk: Option<(String, String)>,
    sounds: Vec<(String, String)>,
    sounds_of: Option<String>,
}

impl Voice {
    fn on(bus: &Bus) -> io::Result<Self> {
        let client = Client::new_private(bus, "voice/say", "pai_msgs/Say", BUS_NAME)?;
        Ok(Self {
            client,
            talk: None,
            sounds: Vec::new(),
            sounds_of: None,
        })
    }

    fn goal(&mut self, id: &str, body: &Value) -> io::Result<Result<String, String>> {
        // How a talk went comes on `robot/outcome`: what the goals say of it is read away.
        while self.client.feedback(Duration::ZERO)?.is_some() {}
        while self.client.result(Duration::ZERO)?.is_some() {}
        self.client.goal(id, body, ACT_WAIT)
    }
}

/// A first or a later piece, or a talk's stop, asked of the voice.
pub(crate) fn ask(bus: &Bus, slot: &mut Option<Voice>, ask: turns::Ask) -> Replied {
    if slot.is_none() {
        match Voice::on(bus) {
            Ok(voice) => *slot = Some(voice),
            Err(error) => return Replied::failed(&error),
        }
    }
    let Some(voice) = slot.as_mut() else {
        return Replied::refused("refused");
    };
    let asked = match ask {
        turns::Ask::Hush { id, of } => {
            let mut asked = voice.talk.iter().chain(&voice.sounds);
            let Some((_, goal)) = asked.find(|(ask, _)| *ask == of) else {
                return Replied::refused("over");
            };
            let goal = goal.clone();
            return match voice.client.cancel(&id, &goal, ACT_WAIT) {
                Ok(()) => Replied::taken(),
                // A talk that ended meanwhile has nothing to stop: its outcome says how it went.
                Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                    Replied::refused("over")
                }
                Err(error) => {
                    *slot = None;
                    Replied::failed(&error)
                }
            };
        }
        turns::Ask::More { id, piece } => voice.goal(&id, &json!(*piece)),
        turns::Ask::Say {
            id,
            cause,
            answers,
            piece,
            begins_by_us,
            priority,
            holds_us,
        } => {
            let mut body = json!(*piece);
            body["cause"] = json!(cause);
            body["claim"] = json!(claim_for(priority, holds_us));
            if let Some(line) = answers {
                body["answers_line"] = json!(line);
            }
            if let Some(by_us) = begins_by_us {
                body["start_before_us"] = json!(by_us);
            }
            let goal = voice.goal(&id, &body);
            if let Ok(Ok(goal)) = &goal {
                voice.talk = Some((id, goal.clone()));
            }
            goal
        }
        turns::Ask::Sound {
            id,
            cause,
            words,
            made,
            priority,
        } => {
            let claim = claim_for(priority, pai_msgs::Claim::MOST_US);
            let body = json!({
                "skill": pai_msgs::ACT_SOUND_SKILL, "text": words, "exact": true, "act": true,
                "made_only": made, "expires_in_ms": pai_msgs::Claim::MOST_US / 1_000,
                "cause": cause, "claim": claim,
            });
            let goal = voice.goal(&id, &body);
            if let Ok(Ok(goal)) = &goal {
                if voice.sounds_of != cause {
                    voice.sounds.clear();
                    voice.sounds_of = cause;
                }
                voice.sounds.push((id, goal.clone()));
            }
            goal
        }
        _ => return Replied::refused("not_ours"),
    };
    match asked {
        Ok(Ok(_)) => Replied::taken(),
        Ok(Err(why)) => Replied::refused(&why),
        Err(error) => {
            // A failed call leaves the client in doubt: a new one next time.
            *slot = None;
            Replied::failed(&error)
        }
    }
}
