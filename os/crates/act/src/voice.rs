//! The voice's side of a talk said as it is written (contract 0.153): each piece is a `voice/say`
//! goal of its own, asked in order on one thread, and `pai-voice` ends the first one's as the talk's.
//! A sound of an act's own (contract 0.256) is one goal, which begins at once or not at all.
use crate::{ACT_WAIT, BUS_NAME, Replied, TAKEN_BACK, claim_for, turns, unanswered};
use pai_bus::{
    Bus,
    action::{Client, UNKNOWN_GOAL},
};
use pai_ipc::act_ends::VOICE;
use serde_json::{Value, json};
use std::io;

/// The client, the last talk and the line it may pause for. That one is known longer than any client: a call
/// that failed leaves the client in doubt, not the talk. The sounds of the act that made the last one
/// are kept too, each ask with its goal.
#[derive(Default)]
pub(crate) struct Voice {
    client: Option<Client>,
    talk: Option<Talk>,
    between: Option<Talk>,
    /// The warning it was asked last, which goes into the talk and leaves it its place.
    warning: Option<(String, String)>,
    sounds: Vec<(String, String)>,
    sounds_of: Option<String>,
}

struct Talk {
    /// Its own id, the same on each of its pieces.
    talk: String,
    /// The first piece's ask.
    ask: String,
    /// The goal that is the whole talk's.
    goal: String,
}

impl Voice {
    fn client(&mut self, bus: &Bus) -> io::Result<&mut Client> {
        let client = match self.client.take() {
            Some(client) => client,
            // How a talk went comes on `act/progress`: what the goals say of it isn't listened to.
            None => {
                Client::asking_private(bus, pai_msgs::SAY_ACTION, pai_msgs::SAY_TYPE, BUS_NAME)?
            }
        };
        Ok(self.client.insert(client))
    }

    fn goal(&mut self, bus: &Bus, id: &str, body: &Value) -> io::Result<Result<String, String>> {
        let asked = (self.client(bus)).and_then(|client| client.goal(id, body, ACT_WAIT));
        self.client.take_if(|_| asked.is_err());
        asked
    }

    /// Ends the whole talk with `goal`: false when it has ended by itself meanwhile, and its outcome
    /// says how.
    fn cancel(&mut self, bus: &Bus, id: &str, goal: &str) -> io::Result<bool> {
        match (self.client(bus)).and_then(|client| client.cancel(id, goal, ACT_WAIT)) {
            Ok(()) => Ok(true),
            Err(error) if error.to_string() == UNKNOWN_GOAL => Ok(false),
            Err(error) => {
                self.client = None;
                Err(error)
            }
        }
    }

    /// The talk with `goal` ends, since a piece of it was given up under `id`: the voice may have
    /// that piece, and would wait for the rest for good. Whether the voice said that it is over.
    fn take_back(&mut self, bus: &Bus, id: &str, goal: &str) -> bool {
        let back = self.cancel(bus, &format!("{id}-back"), goal);
        if let Err(error) = &back {
            eprintln!("pai-act: {id}: not taken back: {error}");
        }
        back.is_ok()
    }
}

/// A first or a later piece, or a talk's stop, asked of the voice.
pub(crate) fn ask(bus: &Bus, voice: &mut Voice, ask: turns::Ask) -> Replied {
    match ask {
        turns::Ask::Hush { id, of } => {
            let talk = voice
                .talk
                .iter()
                .chain(&voice.between)
                .map(|talk| (&talk.ask, &talk.goal));
            let sounds = voice.sounds.iter().map(|(ask, goal)| (ask, goal));
            let warning = voice.warning.iter().map(|(ask, goal)| (ask, goal));
            let Some((_, goal)) = talk
                .chain(warning)
                .chain(sounds)
                .find(|(ask, _)| **ask == of)
            else {
                return Replied::refused("over");
            };
            let goal = goal.clone();
            match voice.cancel(bus, &id, &goal) {
                Ok(true) => Replied::taken(),
                Ok(false) => Replied::refused("over"),
                Err(error) => Replied::failed(&error),
            }
        }
        turns::Ask::More { id, piece } => match voice.goal(bus, &id, &json!(*piece)) {
            Ok(Ok(_)) => Replied::taken(),
            Ok(Err(why)) => Replied::refused(&why),
            Err(error) => {
                let open = voice
                    .talk
                    .iter()
                    .chain(&voice.between)
                    .find(|talk| talk.talk == piece.talk);
                if let Some(goal) = open.map(|talk| talk.goal.clone()) {
                    voice.take_back(bus, &id, &goal);
                }
                Replied::failed(&error)
            }
        },
        turns::Ask::Say {
            id,
            cause,
            answers,
            between,
            piece,
            begins_by_us,
            priority,
            holds_us,
            whose,
            rings,
        } => {
            // All its words are there, and what the voice says goes on after it: that keeps its place.
            let warns = whose.as_ref().is_some_and(|whose| whose.warns);
            let mut body = match whose {
                None => json!(*piece),
                // All its words are there: the voice says them as theirs, not as a talk of the lamp's.
                Some(turns::Whose {
                    skill,
                    private_read,
                    by,
                    file,
                    voice,
                    ..
                }) => {
                    let left_us = begins_by_us.map_or(holds_us, |by_us| {
                        by_us.saturating_sub(pai_ipc::monotonic_us())
                    });
                    let mut line = match file {
                        Some(file) => json!({"file": file}),
                        None => json!({"text": piece.text, "marks": piece.marks, "exact": true}),
                    };
                    if private_read {
                        line[pai_msgs::ActRequest::PRIVATE_READ] = json!(true);
                    }
                    line["skill"] = json!(skill);
                    line["expires_in_ms"] = json!((left_us / 1_000).max(1));
                    if let Some(by) = by {
                        line["by"] = json!(by);
                    }
                    if let Some(voice) = voice {
                        line["voice"] = json!(voice);
                    }
                    if warns {
                        line[pai_msgs::ActRequest::WARNS] = json!(true);
                    }
                    line
                }
            };
            if rings {
                body[pai_msgs::ActRequest::RINGS] = json!(true);
            }
            if between {
                body["between"] = json!(true);
            }
            body["cause"] = json!(cause);
            body["claim"] = json!(claim_for(priority, holds_us));
            if let Some(line) = answers {
                body["answers_line"] = json!(line);
            }
            if let Some(by_us) = begins_by_us {
                body["start_before_us"] = json!(by_us);
            }
            match voice.goal(bus, &id, &body) {
                Ok(Ok(goal)) => {
                    // One with nothing to say is never the talk under way.
                    if warns {
                        voice.warning = Some((id, goal));
                    } else if !piece.has_nothing() {
                        let slot = if between {
                            &mut voice.between
                        } else {
                            &mut voice.talk
                        };
                        *slot = Some(Talk {
                            talk: piece.talk,
                            ask: id,
                            goal,
                        });
                    }
                    Replied::taken()
                }
                Ok(Err(why)) => Replied::told(&why),
                // Whether the voice has it isn't known, nor its goal. The same call asked again is
                // answered as the first one was, and one it never had is past its time to begin.
                Err(error) if error.kind() == io::ErrorKind::TimedOut => {
                    body["start_before_us"] = json!(pai_ipc::monotonic_us());
                    match voice.goal(bus, &id, &body) {
                        // The voice tells the end of what it says is over; else its asker is told here.
                        Ok(Ok(goal)) if voice.take_back(bus, &id, &goal) => {
                            Replied::told(TAKEN_BACK)
                        }
                        Ok(Err(why)) => Replied::told(&why),
                        Ok(Ok(_)) | Err(_) => unanswered(bus, VOICE, &id, &error),
                    }
                }
                Err(error) => unanswered(bus, VOICE, &id, &error),
            }
        }
        turns::Ask::Sound {
            id,
            cause,
            words,
            own,
            made,
            priority,
        } => {
            let claim = claim_for(priority, pai_msgs::Claim::MOST_US);
            let expires_in_ms = pai_msgs::Claim::MOST_US / 1_000;
            let body = match own {
                Some(sound) => json!({
                    "sound": sound, "act": true, "expires_in_ms": expires_in_ms,
                    "cause": cause, "claim": claim,
                }),
                None => json!({
                "skill": pai_msgs::ACT_SOUND_SKILL, "text": words, "exact": true, "act": true,
                "made_only": made, "expires_in_ms": expires_in_ms,
                "cause": cause, "claim": claim,
                }),
            };
            match voice.goal(bus, &id, &body) {
                Ok(Ok(goal)) => {
                    if voice.sounds_of != cause {
                        voice.sounds.clear();
                        voice.sounds_of = cause;
                    }
                    voice.sounds.push((id, goal));
                    Replied::taken()
                }
                Ok(Err(why)) => Replied::told(&why),
                Err(error) => unanswered(bus, VOICE, &id, &error),
            }
        }
        _ => Replied::refused("not_ours"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_bus::action::{Outcome, Server};
    use std::{sync::mpsc, thread, time::Duration};

    fn piece(n: u32) -> Box<pai_msgs::TalkPiece> {
        let piece = json!({"talk": "t1", "n": n, "text": "words "});
        serde_json::from_value(piece).unwrap()
    }

    fn first() -> turns::Ask {
        turns::Ask::Say {
            id: "p1".into(),
            cause: None,
            answers: Some("l1".into()),
            between: false,
            piece: piece(1),
            begins_by_us: Some(pai_ipc::monotonic_us() + 9_000_000),
            priority: pai_msgs::Priority::Person,
            holds_us: 1_000_000,
            whose: None,
            rings: false,
        }
    }

    /// What `asks` are answered by a voice that takes `slow` only after the asker gave up, and the
    /// goals it was asked and the stops it got: none, when it no longer `stops`. A goal `w…` is a warning:
    /// it goes into the talk, and lasts until the next one begins.
    fn with_a_voice_slow_on(
        slow: &str,
        stops: bool,
        asks: Vec<turns::Ask>,
    ) -> (Vec<String>, Vec<String>) {
        let name = format!("/tmp/act-{slow}-{stops}-{}", std::process::id());
        let root = std::path::PathBuf::from(name);
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let mut voice = Server::bind_private_for_test(
            &bus,
            pai_msgs::SAY_ACTION,
            pai_msgs::SAY_TYPE,
            "voice",
            &[pai_bus::Writer::new("pai-act.service", "root")],
            pai_bus::caller::Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-act.service".into()),
            },
        )
        .unwrap();
        let (slow, (done, over)) = (slow.to_owned(), mpsc::channel::<()>());
        let speaks = thread::spawn(move || {
            let (mut heard, mut talk) = (Vec::new(), None);
            let mut warning = None;
            while over.try_recv() == Err(mpsc::TryRecvError::Empty) {
                if let Ok(Some(goal)) = voice.recv_goal(Duration::from_millis(2)) {
                    heard.push(goal.call_id.clone());
                    if goal.call_id == slow {
                        thread::sleep(ACT_WAIT + Duration::from_millis(100));
                    }
                    let warns = goal.call_id.starts_with('w').then(|| goal.call_id.clone());
                    let id = voice.accept(goal).unwrap();
                    if let Some(call) = warns {
                        if let Some((_, before)) = warning.replace((call, id)) {
                            let said = json!({"outcome": "said"});
                            let _ = voice.finish(&before, Outcome::Succeeded, &said);
                        }
                    } else if talk.is_none() {
                        talk = Some(id);
                    } else {
                        let _ = voice.finish(&id, Outcome::Succeeded, &json!({"outcome": "taken"}));
                    }
                }
                if stops && let Ok(Some(cancel)) = voice.recv_cancel(Duration::ZERO) {
                    let its = warning.take_if(|(_, goal)| *goal == cancel.goal_id);
                    if let Some((call, _)) = its {
                        heard.push(format!("stopped {call}"));
                    } else {
                        assert_eq!(Some(&cancel.goal_id), talk.as_ref());
                        heard.push("stopped".to_owned());
                    }
                    let cut = json!({"outcome": "cut"});
                    let _ = voice.finish(&cancel.goal_id, Outcome::Cancelled, &cut);
                }
            }
            heard
        });
        let mut asker = Voice::default();
        let said = asks.into_iter().map(|one| ask(&bus, &mut asker, one));
        let said = said.map(|replied| replied.why).collect();
        let _ = done.send(());
        let heard = speaks.join().unwrap();
        let _ = std::fs::remove_dir_all(&root);
        (said, heard)
    }

    #[test]
    fn a_story_break_keeps_the_storys_cancellation_goal() {
        let mut other = first();
        if let turns::Ask::Say {
            id, between, piece, ..
        } = &mut other
        {
            *id = "other".into();
            *between = true;
            piece.talk = "other".into();
        }
        let stop = turns::Ask::Hush {
            id: "stop".into(),
            of: "p1".into(),
        };
        let (said, heard) = with_a_voice_slow_on("neither", true, vec![first(), other, stop]);
        assert_eq!(said, ["", "", ""]);
        assert_eq!(heard, ["p1", "other", "stopped"]);
    }

    /// A warning goes into the talk, and either of them can be taken back. Of two warnings the one that is
    /// asked for ends: the second, begun once the first was over, and never by the first one's name.
    #[test]
    fn a_warning_is_taken_back_and_the_talk_it_went_into_too() {
        let warning = |call: &str| {
            let mut warning = first();
            if let turns::Ask::Say {
                id, piece, whose, ..
            } = &mut warning
            {
                *id = call.into();
                piece.talk = call.into();
                *whose = Some(turns::Whose {
                    skill: "smoky-air".into(),
                    by: None,
                    private_read: false,
                    file: None,
                    voice: None,
                    warns: true,
                });
            }
            warning
        };
        let stop = |of: &str| turns::Ask::Hush {
            id: "stop".into(),
            of: of.into(),
        };
        for (calls, of, why, ends) in [
            (&["w1"][..], "w1", "", Some("stopped w1")),
            (&["w1"], "p1", "", Some("stopped")),
            (&["w1", "w2"], "w2", "", Some("stopped w2")),
            (&["w1", "w2"], "p1", "", Some("stopped")),
            (&["w1", "w2"], "w1", "over", None),
        ] {
            let warnings = calls.iter().map(|call| warning(call));
            let asks = [first()].into_iter().chain(warnings).chain([stop(of)]);
            let (said, heard) = with_a_voice_slow_on("neither", true, asks.collect());
            assert_eq!(said.last().unwrap(), why, "{of} of {calls:?}");
            let asked = ["p1"].iter().chain(calls).copied();
            assert_eq!(heard, asked.chain(ends).collect::<Vec<_>>(), "{of}");
        }
    }

    /// The voice had the piece after all: it isn't left with a talk whose rest never comes.
    #[test]
    fn a_talk_whose_later_piece_is_given_up_is_taken_back() {
        let (id, of) = ("w1".to_owned(), "p1".to_owned());
        let more = turns::Ask::More {
            id: "p2".into(),
            piece: piece(2),
        };
        let asks = vec![first(), more, turns::Ask::Hush { id, of }];
        let (said, heard) = with_a_voice_slow_on("p2", true, asks);
        assert_eq!(said, ["", crate::NO_ANSWER, "over"]);
        assert_eq!(heard, ["p1", "p2", "stopped"]);
    }

    /// Its goal wasn't told in time: the same call says it, and the voice, who has the talk, tells its
    /// end.
    #[test]
    fn a_talk_whose_first_piece_is_given_up_is_taken_back() {
        let (said, heard) = with_a_voice_slow_on("p1", true, vec![first()]);
        assert_eq!(said, [TAKEN_BACK]);
        assert_eq!(heard, ["p1", "stopped"]);
    }

    /// Nobody said that the talk is over, so its asker is told that no answer came, as for any other.
    #[test]
    fn a_talk_the_voice_does_not_give_back_is_told_as_unanswered() {
        let (said, heard) = with_a_voice_slow_on("p1", false, vec![first()]);
        assert_eq!(said, [crate::NO_ANSWER]);
        assert_eq!(heard, ["p1"]);
    }
}
