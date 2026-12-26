//! What comes in on `speak/say`, read: who asks, for whom, until when, and the words.
use crate::desk::Ask;
use pai_bus::action::Goal;
use pai_msgs::{
    ActFor, AnswerEnd, Claim, LineBy, LineSource, OwnSound, Priority, SaidLine, TalkPiece,
    chosen_voice::fit_voice, is_id,
};
use serde::Deserialize;
use serde_json::Value;
use std::path::PathBuf;

/// A goal, read.
#[derive(Debug)]
pub enum Read {
    /// The first words of an ask, or all of them.
    First(Box<Ask>, TalkPiece),
    /// A recording to be played.
    Play(Box<Ask>, PathBuf),
    /// A sound of the lamp's own.
    Own(Box<Ask>, OwnSound),
    /// More of a talk's.
    More(TalkPiece),
}

const ACT: &str = "pai-act.service";
const MIND: [&str; 2] = ["pai-mind.service", ACT];
const SKILLS: &str = "pai-skills.service";
const SEEN: &str = "pai-seen.service";
/// The `skill` of a paired computer's line, whose name is in `by`.
const COMPUTER: &str = "control";
/// They say only what a person asked for: the app's two doors.
const PERSONS: [&str; 2] = ["pai-cloud.service", "pai-control.service"];

/// Whose the words are that `unit` asks for at `priority`; none where it may not ask at that.
fn whose(unit: &str, priority: Option<Priority>, caused: bool) -> Option<ActFor> {
    match (unit, priority) {
        // A line somebody said to the lamp is what gives its answer a person's rank.
        (unit, Some(Priority::Person)) if MIND.contains(&unit) => caused.then_some(ActFor::Person),
        (unit, Some(Priority::Safety)) if MIND.contains(&unit) => None,
        // Weighed already, by whoever began the act they are said in.
        (unit, Some(Priority::Skill)) if MIND.contains(&unit) => Some(ActFor::Owed),
        (unit, _) if MIND.contains(&unit) => Some(ActFor::Own),
        (SKILLS, None | Some(Priority::Idle | Priority::Skill)) => Some(ActFor::Owed),
        // Any other names no rank.
        (_, Some(_)) => None,
        (SEEN, None) => Some(ActFor::Owed),
        (unit, None) if PERSONS.contains(&unit) => Some(ActFor::Person),
        (_, None) => Some(ActFor::Own),
    }
}

fn text(body: &Value, field: &str) -> Option<String> {
    body.get(field)?.as_str().map(str::to_owned)
}

/// `words` without how they are to be said, which stands in `[]`: that is told nowhere (0.256).
fn untagged(words: &str) -> String {
    let mut inside = 0_u32;
    let mut said = String::with_capacity(words.len());
    for c in words.chars() {
        match c {
            '[' => inside += 1,
            ']' if inside > 0 => inside -= 1,
            _ if inside == 0 => said.push(c),
            _ => {}
        }
    }
    said.trim().to_owned()
}

/// Reads `goal`, which came at `now_us`, or says why it isn't taken.
pub fn read(goal: &Goal, now_us: u64) -> Result<Read, &'static str> {
    let unit = goal.caller.unit.as_deref().ok_or("not_allowed")?;
    of(&goal.body, unit, &goal.call_id, now_us)
}

fn of(body: &Value, unit: &str, call: &str, now_us: u64) -> Result<Read, &'static str> {
    let is_talk = body.get("talk").is_some_and(|talk| !talk.is_null());
    let file = text(body, "file").map(PathBuf::from);
    let sound = match body.get("sound") {
        None => None,
        Some(sound) => Some(OwnSound::deserialize(sound).map_err(|_| "no_such_sound")?),
    };
    if sound.is_some() && !MIND.contains(&unit) {
        return Err("not_allowed");
    }
    let wordless = file.is_some() || sound.is_some();
    if wordless && (is_talk || body.get("text").is_some()) || file.is_some() && sound.is_some() {
        return Err("not_a_line");
    }
    let piece = if wordless {
        None
    } else if is_talk {
        Some(serde_json::from_value::<TalkPiece>(body.clone()).map_err(|_| "invalid_piece")?)
    } else {
        // One line, its words as they are: they are all there.
        let exact = body.get("exact").and_then(Value::as_bool) == Some(true);
        let words = text(body, "text")
            .filter(|words| exact && !words.trim().is_empty())
            .ok_or("not_a_line")?;
        Some(TalkPiece {
            talk: call.to_owned(),
            n: 1,
            text: words,
            marks: serde_json::from_value(body.get("marks").cloned().unwrap_or(Value::Null))
                .unwrap_or_default(),
            ended: Some(AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
        })
    };
    if let Some(piece) = piece.as_ref().filter(|_| is_talk) {
        piece.check().map_err(|_| "invalid_piece")?;
        if !MIND.contains(&unit) {
            return Err("not_allowed");
        }
        if piece.n > 1 {
            return Ok(Read::More(piece.clone()));
        }
    }
    let cause = text(body, "cause").filter(|cause| is_id(cause));
    let claim = match body.get("claim").filter(|claim| !claim.is_null()) {
        None => None,
        Some(claim) => Some(
            serde_json::from_value::<Claim>(claim.clone())
                .ok()
                .filter(|claim| {
                    let ours = pai_bus::kernel_boot_id().unwrap_or(&claim.clock_id);
                    claim.check().is_ok() && claim.holds_at(ours, now_us)
                })
                .ok_or("invalid_claim")?,
        ),
    };
    let priority = claim.as_ref().map(|claim| claim.priority);
    let whose = whose(unit, priority, cause.is_some()).ok_or("claim_not_allowed")?;
    let number = |field| body.get(field).and_then(Value::as_u64);
    let ms_from_now = |ms: u64| now_us.saturating_add(ms.saturating_mul(1_000));
    let (lasts, begins_by) = (
        number("expires_in_ms").map(ms_from_now),
        number("start_before_us"),
    );
    // How long it may wait, as its asker said it: a line in one way, an answer in the other.
    let waits = lasts.is_some() || is_talk && begins_by.is_some();
    let by_us = [lasts, begins_by, claim.as_ref().map(|claim| claim.until_us)];
    let by_us = by_us.into_iter().flatten().min().ok_or("no_deadline")?;
    if by_us <= now_us {
        return Err("expired");
    }
    // An act's own sound, as the lamp's: it begins at once or not at all.
    let of_an_act = body.get("act").and_then(Value::as_bool) == Some(true);
    if of_an_act && unit != ACT {
        return Err("not_allowed");
    }
    let gives_way = of_an_act || sound.is_some();
    // Nothing is made ahead here yet.
    if body.get("made_only").and_then(Value::as_bool) == Some(true) {
        return Err("not_made");
    }
    let voice = match body.get("voice").and_then(Value::as_str) {
        None => None,
        Some(name) => fit_voice(name).map_err(|_| "no_such_voice")?,
    };
    if voice.is_some() && (is_talk || wordless) {
        return Err("no_such_voice");
    }
    let line = piece.as_ref().map(|piece| {
        let (by, app) = match text(body, "skill") {
            _ if is_talk => (LineBy::Lamp, None),
            Some(skill) if skill == COMPUTER => (LineBy::Computer, text(body, "by")),
            skill => (LineBy::Skill, skill),
        };
        SaidLine {
            text: if is_talk {
                String::new()
            } else {
                untagged(&piece.text)
            },
            by,
            source: if is_talk {
                LineSource::Reply
            } else {
                LineSource::Exact
            },
            app,
            request: None,
            cut: false,
            scope: None,
            ask: Some(call.to_owned()),
            own: None,
            answers: text(body, "answers_line").filter(|line| is_id(line)),
        }
    });
    let ask = Ask {
        id: call.to_owned(),
        cause,
        source: claim.map(|claim| claim.source),
        whose,
        asked_us: now_us,
        by_us,
        waits: waits && !gives_way,
        voice,
        line,
        gives_way,
        speech: sound.is_none(),
    };
    let ask = Box::new(ask);
    Ok(match (piece, file, sound) {
        (Some(piece), ..) => Read::First(ask, piece),
        (None, Some(file), _) => Read::Play(ask, file),
        (None, None, Some(sound)) => Read::Own(ask, sound),
        (None, None, None) => return Err("not_a_line"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn first(body: &Value, unit: &str) -> Result<Ask, &'static str> {
        match of(body, unit, "c-1", S)? {
            Read::First(ask, _) => Ok(*ask),
            other => panic!("{other:?}"),
        }
    }

    fn claim(priority: &str) -> Value {
        json!({"source": "mind", "priority": priority, "until_us": 4 * S,
            "clock_id": pai_bus::kernel_boot_id().unwrap_or("here")})
    }

    #[test]
    fn a_line_and_an_answer_wait_as_long_as_their_asker_said() {
        let line = json!({"skill": "body", "text": "Hi.", "exact": true, "expires_in_ms": 2_000});
        let ask = first(&line, "pai-body.service").unwrap();
        assert_eq!(
            (ask.by_us, ask.waits, ask.whose),
            (3 * S, true, ActFor::Own)
        );
        assert_eq!(
            first(&line, "pai-cloud.service").unwrap().whose,
            ActFor::Person
        );
        let talk = json!({"talk": "t", "n": 1, "text": "Hi", "start_before_us": 9 * S,
            "cause": "l-1", "claim": claim("person")});
        let ask = first(&talk, "pai-act.service").unwrap();
        assert_eq!(
            (ask.by_us, ask.waits, ask.whose),
            (4 * S, true, ActFor::Person)
        );
        assert_eq!(ask.source.as_deref(), Some("mind"));
        assert_eq!(first(&talk, "pai-cloud.service"), Err("not_allowed"));
        let more = json!({"talk": "t", "n": 2, "text": "there."});
        assert!(matches!(
            of(&more, "pai-act.service", "c-2", S),
            Ok(Read::More(_))
        ));
    }

    #[test]
    fn an_acts_own_sound_begins_at_once_or_not_at_all() {
        let mut sound = json!({"skill": "act", "text": "[sleepy] Mrrrow?", "exact": true,
            "act": true, "made_only": false, "expires_in_ms": 60_000, "cause": "a-1",
            "claim": claim("skill")});
        let ask = first(&sound, "pai-act.service").unwrap();
        assert!(ask.gives_way && !ask.waits);
        assert_eq!(ask.line.unwrap().text, "Mrrrow?");
        sound["made_only"] = json!(true);
        assert_eq!(first(&sound, "pai-act.service"), Err("not_made"));
        sound["claim"] = json!(null);
        assert_eq!(first(&sound, "pai-body.service"), Err("not_allowed"));
    }

    #[test]
    fn a_recording_is_asked_for_by_its_file_alone() {
        let ring = json!({"file": "/sounds/ring.wav", "expires_in_ms": 9});
        let Ok(Read::Play(ask, file)) = of(&ring, "pai-skills.service", "c-1", S) else {
            panic!("not taken");
        };
        assert_eq!((ask.whose, ask.waits), (ActFor::Owed, true));
        assert_eq!(file, PathBuf::from("/sounds/ring.wav"));
        let both =
            json!({"file": "/sounds/ring.wav", "text": "Hi.", "exact": true, "expires_in_ms": 9});
        assert_eq!(first(&both, "pai-skills.service"), Err("not_a_line"));
    }

    #[test]
    fn a_sound_of_its_own_is_the_minds_to_ask_and_is_no_speech() {
        let hm = json!({"sound": "hm", "expires_in_ms": 500});
        let Ok(Read::Own(ask, OwnSound::Hm)) = of(&hm, "pai-mind.service", "c-1", S) else {
            panic!("not taken");
        };
        assert!(ask.gives_way && !ask.waits && !ask.speech && ask.line.is_none());
        assert_eq!(first(&hm, "pai-cloud.service"), Err("not_allowed"));
        let other = json!({"sound": "moo", "expires_in_ms": 500});
        assert_eq!(first(&other, "pai-mind.service"), Err("no_such_sound"));
        let both = json!({"sound": "hm", "text": "Hi.", "exact": true, "expires_in_ms": 500});
        assert_eq!(first(&both, "pai-mind.service"), Err("not_a_line"));
    }

    #[test]
    fn what_may_not_be_asked_is_refused() {
        let with = |more: Value| {
            let mut body = json!({"skill": "x", "text": "Hi.", "exact": true, "expires_in_ms": 9});
            for (field, value) in more.as_object().unwrap() {
                body[field] = value.clone();
            }
            body
        };
        let mind = "pai-mind.service";
        for (body, unit, why) in [
            // Words for the mind to word: they are asked of the mind.
            (with(json!({"exact": false})), mind, "not_a_line"),
            (with(json!({"expires_in_ms": 0})), mind, "expired"),
            (with(json!({"expires_in_ms": null})), mind, "no_deadline"),
            (with(json!({"text": ""})), mind, "not_a_line"),
            (
                with(json!({"claim": claim("person")})),
                mind,
                "claim_not_allowed",
            ),
            (
                with(json!({"claim": claim("skill")})),
                "pai-body.service",
                "claim_not_allowed",
            ),
            (with(json!({"claim": {"source": 1}})), mind, "invalid_claim"),
        ] {
            assert_eq!(first(&body, unit), Err(why), "{body}");
        }
    }
}
