//! What comes in on `speak/say`, read: who asks, for whom, until when, and the words.
use crate::desk::Ask;
use pai_bus::action::Goal;
use pai_msgs::{
    ActFor, ActRequest, AnswerEnd, Claim, LineBy, LineSource, OwnSound, Priority, Ring, SaidLine,
    TalkPiece, chosen_voice::fit_voice, is_id,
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
    /// A timer's ring alone: what a person set is due, and words would go to somebody else now, as on the phone.
    Ring(Box<Ask>),
    /// More of a talk's.
    More(TalkPiece),
}

impl Read {
    /// Its times, which its asker gave on the host's clock at `hosts_us`, on the bus's, which says `now_us`: the same on a
    /// lamp, and a scene's on the virtual one.
    pub fn on_the_bus(mut self, hosts_us: u64, now_us: u64) -> Self {
        if let Self::First(ask, _) | Self::Play(ask, _) | Self::Own(ask, _) = &mut self {
            let there = |at: u64| (now_us + at).saturating_sub(hosts_us);
            (ask.asked_us, ask.by_us) = (there(ask.asked_us), there(ask.by_us));
        }
        self
    }
}

const ACT: &str = "pai-act.service";
const MIND: &str = "pai-mind.service";
/// The `skill` of a paired computer's line, whose name is in `by`.
const COMPUTER: &str = "control";

/// Whose the words are that are asked for at `priority`; none where nobody may ask at that.
fn whose(priority: Option<Priority>, caused: bool) -> Option<ActFor> {
    match priority {
        // A line somebody said to the lamp is what gives its answer a person's rank.
        Some(Priority::Person) => caused.then_some(ActFor::Person),
        Some(Priority::Safety) => None,
        // Weighed already, by whoever began the act they are said in.
        Some(Priority::Skill) => Some(ActFor::Owed),
        _ => Some(ActFor::Own),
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

/// The ask that `goal` is, by its name, and what it is asked for: none for a later piece of a talk.
pub fn named(goal: &Goal) -> Option<(String, Option<String>)> {
    let later = goal.body.get("n").and_then(Value::as_u64) > Some(1);
    let id = goal.call_id.clone();
    let cause = text(&goal.body, "cause").filter(|cause| is_id(cause));
    (!later && is_id(&id)).then_some((id, cause))
}

pub(crate) fn of(body: &Value, unit: &str, call: &str, now_us: u64) -> Result<Read, &'static str> {
    let is_talk = body.get("talk").is_some_and(|talk| !talk.is_null());
    let file = text(body, "file").map(PathBuf::from);
    let sound = match body.get("sound") {
        None => None,
        Some(sound) => Some(OwnSound::deserialize(sound).map_err(|_| "no_such_sound")?),
    };
    if sound.is_some() && unit != ACT {
        return Err("not_allowed");
    }
    let rings_alone = body.get(Ring::ARG).is_some()
        && !is_talk
        && ["text", "file", "sound"]
            .iter()
            .all(|has| body.get(has).is_none());
    let wordless = file.is_some() || sound.is_some() || rings_alone;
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
            whole_so_far: false,
            unbroken: false,
            talk: call.to_owned(),
            n: 1,
            text: words,
            marks: serde_json::from_value(body.get("marks").cloned().unwrap_or(Value::Null))
                .unwrap_or_default(),
            ended: Some(AnswerEnd::Whole),
            why: None,
            back_at: None,
            withheld: None,
            own: None,
        })
    };
    if let Some(piece) = piece.as_ref().filter(|_| is_talk) {
        piece.check().map_err(|_| "invalid_piece")?;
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
    let whose = whose(priority, cause.is_some()).ok_or("claim_not_allowed")?;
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
    // Its two askers say it: the mind of what is due, `pai-act` of a warning.
    let warns = body.get(ActRequest::WARNS).and_then(Value::as_bool) == Some(true);
    let beside_talk =
        unit == MIND && body.get(ActRequest::BESIDE_TALK).and_then(Value::as_bool) == Some(true);
    let rings = body.get(ActRequest::RINGS).and_then(Value::as_bool) == Some(true);
    let gives_way = of_an_act || sound.is_some();
    let ring = match body.get(Ring::ARG) {
        Some(ring) if rings && unit == MIND => {
            Some(Ring::deserialize(ring).map_err(|_| "no_such_sound")?)
        }
        Some(_) => return Err("not_allowed"),
        None => None,
    };
    // It grows until somebody is awake, and then they are told why.
    if rings_alone && ring != Some(Ring::Timer) {
        return Err("not_a_line");
    }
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
    let private_read = body.get(ActRequest::PRIVATE_READ).and_then(Value::as_bool) == Some(true);
    let line = piece.as_ref().map(|piece| {
        let (by, app) = match text(body, "skill") {
            _ if is_talk => (LineBy::Lamp, None),
            Some(skill) if skill == COMPUTER => (LineBy::Computer, text(body, "by")),
            skill => (LineBy::Skill, skill),
        };
        SaidLine {
            withheld: None,
            private_read,
            // The speech engine gets the intact piece. The shared line only
            // tells that the skill spoke, with the id that closes its ask.
            text: if is_talk || private_read {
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
            // The mind rings for a scheduled call. A part may ring for a warning too.
            own: match unit == MIND && rings {
                true => Some(pai_msgs::OwnLine::Reminder),
                false => piece.own,
            },
            answers: text(body, "answers_line").filter(|line| is_id(line)),
        }
    });
    // The mind says which of its lines answer nobody; one a person asked to be told of is at their rank.
    let answers_nobody = body.get("answers").and_then(Value::as_bool) == Some(false);
    let own = answers_nobody && whose != ActFor::Person;
    let ask = Ask {
        id: call.to_owned(),
        cause,
        source: claim.map(|claim| claim.source),
        whose,
        asked_us: now_us,
        by_us,
        waits: waits && !gives_way,
        own,
        answers_nobody,
        voice,
        line,
        private_read,
        gives_way,
        rings,
        ring,
        warns,
        beside_talk,
        between: (unit == ACT && body.get("between").and_then(Value::as_bool) == Some(true))
            || (answers_nobody && whose == ActFor::Person),
        speech: sound.is_none(),
    };
    let ask = Box::new(ask);
    Ok(match (piece, file, sound) {
        (Some(piece), ..) => Read::First(ask, piece),
        (None, Some(file), _) => Read::Play(ask, file),
        (None, None, Some(sound)) => Read::Own(ask, sound),
        (None, None, None) if rings_alone => Read::Ring(ask),
        (None, None, None) => return Err("not_a_line"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// It is heard on a sleeping lamp only where its asker says so.
    #[test]
    fn what_rings_is_said_by_its_asker() {
        let mut body = json!({"skill": "smoky-air", "text": "Smoke.", "exact": true,
            "expires_in_ms": 9_000});
        assert!(!first(&body, ACT).unwrap().rings);
        body["rings"] = json!(true);
        assert!(first(&body, ACT).unwrap().rings);
    }

    /// The mind alone can have judged that a remark may be said beside the talk of others.
    #[test]
    fn what_may_be_said_beside_others_is_said_by_the_mind() {
        let mut body = json!({"skill": "mind", "text": "Hi!", "exact": true, "answers": false,
            "expires_in_ms": 9_000});
        assert!(!first(&body, MIND).unwrap().beside_talk);
        body[ActRequest::BESIDE_TALK] = json!(true);
        assert!(first(&body, MIND).unwrap().beside_talk);
        assert!(!first(&body, ACT).unwrap().beside_talk);
    }

    const S: u64 = 1_000_000;

    /// In a scene the two clocks are far apart: it still waits as long as its asker said.
    #[test]
    fn an_ask_waits_as_long_on_the_buss_clock() {
        let body = json!({"skill": "wind-down", "text": "Good night.", "exact": true,
            "start_before_us": 9 * S});
        let on = |now_us| match of(&body, ACT, "c-1", S).unwrap().on_the_bus(S, now_us) {
            Read::First(ask, _) => (ask.asked_us, ask.by_us),
            other => panic!("{other:?}"),
        };
        assert_eq!(on(S), (S, 9 * S), "one clock, as on a lamp");
        assert_eq!(on(700 * S), (700 * S, 708 * S));
    }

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
    fn a_private_read_reaches_the_speaker_but_not_the_shared_line() {
        let mut body = json!({"skill":"agenda","text":"Tea with Sam.", "exact":true,
                              "expires_in_ms":2000,"private_read":true});
        let Read::First(ask, piece) = of(&body, ACT, "read-1", S).unwrap() else {
            panic!()
        };
        assert_eq!(piece.text, "Tea with Sam.");
        let line = ask.line.unwrap();
        assert!(line.text.is_empty());
        assert!(line.private_read);
        assert_eq!(line.ask.as_deref(), Some("read-1"));
        assert_eq!(line.app.as_deref(), Some("agenda"));
        body.as_object_mut().unwrap().remove("private_read");
        assert_eq!(
            first(&body, ACT).unwrap().line.unwrap().text,
            "Tea with Sam."
        );
    }

    #[test]
    fn a_line_and_an_answer_wait_as_long_as_their_asker_said() {
        let line = json!({"skill": "app", "text": "Hi.", "exact": true, "expires_in_ms": 2_000,
            "claim": claim("skill")});
        let ask = first(&line, "pai-act.service").unwrap();
        assert_eq!(
            (ask.by_us, ask.waits, ask.whose),
            (3 * S, true, ActFor::Owed)
        );
        let talk = json!({"talk": "t", "n": 1, "text": "Hi", "start_before_us": 9 * S,
            "cause": "l-1", "claim": claim("person")});
        let ask = first(&talk, "pai-act.service").unwrap();
        assert_eq!(
            (ask.by_us, ask.waits, ask.whose),
            (4 * S, true, ActFor::Person)
        );
        assert_eq!(ask.source.as_deref(), Some("mind"));
        let more = json!({"talk": "t", "n": 2, "text": "there."});
        assert!(matches!(
            of(&more, "pai-act.service", "c-2", S),
            Ok(Read::More(_))
        ));
    }

    /// The lamp's own remark, an answer, what a person asked to be told of, and a skill's line.
    #[test]
    fn its_own_remark_is_known_by_what_the_mind_says_of_it() {
        let line = json!({"skill": "mind", "text": "Hi.", "exact": true, "expires_in_ms": 9, "cause": "d-1"});
        for (answers, rank, own) in [
            (json!(false), "skill", true),
            (json!(true), "skill", false),
            (json!(false), "person", false),
            (json!(null), "skill", false),
        ] {
            let mut body = line.clone();
            (body["answers"], body["claim"]) = (answers, claim(rank));
            assert_eq!(first(&body, "pai-act.service").unwrap().own, own, "{body}");
        }
    }

    /// What is due comes as the mind sends it: a talk of one piece, at a person's rank, that answers nobody.
    #[test]
    fn only_the_minds_scheduled_call_is_a_reminder() {
        for mut goal in [
            json!({"talk":"t1","n":1,"text":"Tea.","ended":"whole","start_before_us":9*S}),
            json!({"skill":"lamp","exact":true,"text":"Tea.","expires_in_ms":5000}),
        ] {
            goal["cause"] = json!("due-1");
            goal["claim"] = claim("person");
            goal["answers"] = json!(false);
            let own = |body: &Value, unit: &str| first(body, unit).unwrap().line.unwrap().own;
            assert_eq!(own(&goal, "pai-mind.service"), None);
            goal[ActRequest::RINGS] = json!(true);
            assert_eq!(
                own(&goal, "pai-mind.service"),
                Some(pai_msgs::OwnLine::Reminder)
            );
            assert_eq!(own(&goal, ACT), None);
        }
    }

    /// Only the mind has something ring, and only what a person set.
    #[test]
    fn a_ring_is_the_minds_to_ask_for() {
        let mut goal = json!({"talk":"t1","n":1,"text":"Tea.","ended":"whole","start_before_us":9*S,
            "cause": "due-1", "claim": claim("person"), "answers": false, "rings": true});
        assert_eq!(first(&goal, MIND).unwrap().ring, None);
        goal[Ring::ARG] = json!("wake_up");
        assert_eq!(first(&goal, MIND).unwrap().ring, Some(Ring::WakeUp));
        assert_eq!(first(&goal, ACT).unwrap_err(), "not_allowed");
        goal["rings"] = json!(false);
        assert_eq!(first(&goal, MIND).unwrap_err(), "not_allowed");
        (goal["rings"], goal[Ring::ARG]) = (json!(true), json!("drum"));
        assert_eq!(first(&goal, MIND).unwrap_err(), "no_such_sound");
    }

    /// A timer rings alone where the mind asks for no words with it. Nobody else may, and no wake-up call does.
    #[test]
    fn a_timer_may_ring_without_a_word() {
        let mut goal = json!({"start_before_us": 9 * S, "expires_in_ms": 5_000, "cause": "due-1", "answers": false,
            "claim": claim("person"), "rings": true, "ring": "timer"});
        let read = |body: &Value, unit| of(body, unit, "c-1", S);
        let Ok(Read::Ring(ask)) = read(&goal, MIND) else {
            panic!("no ring");
        };
        assert!(ask.rings && ask.between && ask.waits && ask.speech && !ask.gives_way && !ask.own);
        assert!(ask.line.is_none());
        assert_eq!(read(&goal, ACT).unwrap_err(), "not_allowed");
        goal["ring"] = json!("wake_up");
        assert_eq!(read(&goal, MIND).unwrap_err(), "not_a_line");
        goal["ring"] = json!("timer");
        goal["rings"] = json!(false);
        assert_eq!(read(&goal, MIND).unwrap_err(), "not_allowed");
    }

    /// A sentence no model wrote says which it is; an answer doesn't.
    #[test]
    fn the_lamps_own_sentence_keeps_its_name() {
        let mut goal = json!({"talk": "d-1", "n": 1, "text": "I'm back online.", "ended": "whole",
            "start_before_us": 9 * S, "claim": claim("skill")});
        let own = |body: &Value| first(body, "pai-act.service").unwrap().line.unwrap().own;
        assert_eq!(own(&goal), None);
        goal["own"] = json!("back_online");
        assert_eq!(own(&goal), Some(pai_msgs::OwnLine::BackOnline));
    }

    #[test]
    fn what_is_due_answers_nobody() {
        let mut due = json!({"talk": "d-1-s1", "n": 1, "text": "Your tea is ready.", "ended": "whole",
            "answers": false, "start_before_us": 9 * S, "cause": "due-1", "claim": claim("person")});
        let ask = first(&due, "pai-mind.service").unwrap();
        assert!(ask.answers_nobody && !ask.own);
        due["answers"] = json!(true);
        due["answers_line"] = json!("l-1");
        let ask = first(&due, "pai-mind.service").unwrap();
        assert!(!ask.answers_nobody);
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
        assert_eq!(first(&sound, "pai-mind.service"), Err("not_allowed"));
    }

    #[test]
    fn a_recording_is_asked_for_by_its_file_alone() {
        let ring = json!({"file": "/sounds/ring.wav", "expires_in_ms": 9, "claim": claim("skill")});
        let Ok(Read::Play(ask, file)) = of(&ring, "pai-act.service", "c-1", S) else {
            panic!("not taken");
        };
        assert_eq!((ask.whose, ask.waits), (ActFor::Owed, true));
        assert_eq!(file, PathBuf::from("/sounds/ring.wav"));
        let both =
            json!({"file": "/sounds/ring.wav", "text": "Hi.", "exact": true, "expires_in_ms": 9});
        assert_eq!(first(&both, "pai-act.service"), Err("not_a_line"));
    }

    #[test]
    fn a_sound_of_its_own_comes_from_an_act_alone_and_is_no_speech() {
        let hm = json!({"sound": "hm", "expires_in_ms": 500});
        let Ok(Read::Own(ask, OwnSound::Hm)) = of(&hm, "pai-act.service", "c-1", S) else {
            panic!("not taken");
        };
        assert!(ask.gives_way && !ask.waits && !ask.speech && ask.line.is_none());
        assert_eq!(first(&hm, "pai-mind.service"), Err("not_allowed"));
        let other = json!({"sound": "moo", "expires_in_ms": 500});
        assert_eq!(first(&other, "pai-act.service"), Err("no_such_sound"));
        let both = json!({"sound": "hm", "text": "Hi.", "exact": true, "expires_in_ms": 500});
        assert_eq!(first(&both, "pai-act.service"), Err("not_a_line"));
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
                with(json!({"claim": claim("safety")})),
                mind,
                "claim_not_allowed",
            ),
            (with(json!({"claim": {"source": 1}})), mind, "invalid_claim"),
        ] {
            assert_eq!(first(&body, unit), Err(why), "{body}");
        }
    }
}
