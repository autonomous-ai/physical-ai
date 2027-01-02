//! Whether the lamp is acting without a word: its body moves, or a skill
//! runs (`body/posture`, `skills/events`). `pai-stop` listens then and
//! `pai-mind` takes a stop then, as both do while the lamp speaks.
//!
//! What a stop may take is what somebody or something set going, never what
//! the body does by itself at rest: its breath turns a joint as a move does
//! (contract 0.128). So `pai-stop` listens whenever a joint turns, and
//! `pai-mind` goes by [`Acting::set_going`]. An act of light alone turns no
//! joint, so neither the body nor a skill tells of it: `act/now` does.
use crate::{
    ActFrom, ActHeld, ActNow, BodyLease, BodyMoveRequest, BodyNow, BodyPosture, LeaseState,
    SkillEvent, SkillStage, Stand, StandMotion,
};
use std::time::Duration;

/// A run nobody has said is done is taken for over after this long.
const RUN_MOST_US: u64 = 600_000_000;
/// Said as done for an ask refused because the skill already runs: that run
/// goes on.
const STILL_UNDER_WAY: &str = "its last run is still under way";

/// Fed what is read, it tells whether the lamp is acting.
#[derive(Debug, Default)]
pub struct Acting {
    /// The last posture: whether a joint turned, and when it was read.
    posture: Option<(bool, u64)>,
    /// Whether it was rising or folding then, and when that was read.
    stands: Option<(bool, u64)>,
    /// Whether a move played (`body/now`), and when that was read.
    plays: Option<(bool, u64)>,
    /// Whether a computer held the body (`body/lease`), and when that was read.
    held: Option<(bool, u64)>,
    /// Whether an act that somebody asked for or a program began had its turn (`act/now`), and
    /// when that was read.
    acts: Option<(bool, u64)>,
    /// The same without its own answers to a hand, which are asked by that hand: its "hm" at a tap.
    told_to: Option<(bool, u64)>,
    /// The skills let run and not done yet, and since when.
    runs: Vec<(String, u64)>,
}

impl Acting {
    pub fn new() -> Self {
        Self::default()
    }

    /// `body/posture`, read at `now_us`.
    pub fn posture(&mut self, posture: &BodyPosture, now_us: u64) {
        self.posture = Some((posture.moving, now_us));
        let stands = matches!(posture.stand, Stand::Rising | Stand::Folding);
        self.stands = Some((stands, now_us));
    }

    /// What `world/state` has of the body, read at `now_us`: `body/now`, which says also whether it stands up or folds, and whether the
    /// arm moves so that somebody sees it. `None` is unknown: whoever has the body may well move it.
    pub fn by_world(&mut self, body: Option<&BodyNow>, arm_moves: Option<bool>, now_us: u64) {
        if let Some(body) = body {
            self.body(body, now_us);
            let motion = body.stand_motion;
            let stands = matches!(motion, Some(StandMotion::Rising | StandMotion::Folding));
            self.stands = Some((stands, now_us));
        }
        self.posture = Some((arm_moves.unwrap_or(true), now_us));
    }

    /// `body/now`, read at `now_us`.
    pub fn body(&mut self, body: &BodyNow, now_us: u64) {
        let plays = body.ask.is_some() || body.reflex.is_some() || body.other;
        self.plays = Some((plays, now_us));
    }

    /// `body/lease`, read at `now_us`.
    pub fn lease(&mut self, lease: &BodyLease, now_us: u64) {
        self.held = Some((lease.state == LeaseState::Held, now_us));
    }

    /// `act/now`, read at `now_us`. An act marked in an answer's words says who talks and names no
    /// line, so the talker's counts either way. The lamp's own idea is none of these, and a move or
    /// a look of the body's isn't either: `body/now` says when one plays, and a look may be held long after.
    pub fn act(&mut self, act: &ActNow, now_us: u64) {
        let an_act = |act: &ActHeld| {
            (act.what.as_deref()).is_some_and(|name| !BodyMoveRequest::is_own(name))
        };
        let told = |act: &ActHeld| {
            let from = matches!(
                act.from,
                ActFrom::Talk | ActFrom::App | ActFrom::Computer | ActFrom::Skill | ActFrom::Agent
            );
            // Asked by somebody, whoever does it: a dance that the thinking takes up at their word. What `pai-expression` does is asked by
            // the hand itself.
            let asked = act.asked_by.is_some() && act.from != ActFrom::Expression;
            (from || asked) && an_act(act)
        };
        let is = act
            .head
            .now
            .as_ref()
            .is_some_and(|act| act.asked_by.is_some() && an_act(act) || told(act));
        self.acts = Some((is, now_us));
        self.told_to = Some((act.head.now.as_ref().is_some_and(told), now_us));
    }

    /// `skills/events`, read at `now_us`.
    pub fn skill(&mut self, event: &SkillEvent, now_us: u64) {
        match event.stage {
            SkillStage::Answered if event.allowed == Some(true) => {
                self.runs.retain(|(skill, _)| *skill != event.skill);
                self.runs.push((event.skill.clone(), now_us));
            }
            SkillStage::Done if !event.why.contains(STILL_UNDER_WAY) => {
                self.runs.retain(|(skill, _)| *skill != event.skill);
            }
            _ => {}
        }
    }

    /// Whether a joint is turning. `None` when nothing has said for
    /// [`BodyPosture::LASTS`].
    pub fn moves(&self, now_us: u64) -> Option<bool> {
        still_said(self.posture, BodyPosture::LASTS, now_us)
    }

    /// Whether it does what somebody or something set going: a move plays, it
    /// stands up or folds, a computer that holds the body moves it, a skill
    /// runs, or an act somebody asked for has its turn, be it of light alone. Its breath, a small shift at rest and following a face are none of
    /// these, however fast a joint turns.
    pub fn set_going(&self, now_us: u64) -> bool {
        let says = |said, lasts| still_said(said, lasts, now_us) == Some(true);
        says(self.plays, BodyNow::LASTS)
            || says(self.stands, BodyPosture::LASTS)
            || says(self.held, BodyLease::LASTS) && self.moves(now_us) == Some(true)
            || self.acts(now_us)
            || self.runs(now_us)
    }

    /// Whether an act somebody asked for or a program began has its turn.
    pub fn acts(&self, now_us: u64) -> bool {
        still_said(self.acts, ActNow::LASTS, now_us) == Some(true)
    }

    /// Whether it does what somebody or a program told it to, be it by a word in its answer. Its own answer to a hand isn't that, so
    /// this is what a hand may end.
    pub fn told_to(&self, now_us: u64) -> bool {
        still_said(self.told_to, ActNow::LASTS, now_us) == Some(true)
    }

    /// Whether a skill runs.
    pub fn runs(&self, now_us: u64) -> bool {
        self.runs
            .iter()
            .any(|&(_, since_us)| now_us.saturating_sub(since_us) <= RUN_MOST_US)
    }

    /// Whether it moves by what somebody or something set going, as in a dance, be it a skill's or an
    /// act of `pai-act`'s. Its breath moves it too, for much of the day, and there is nothing in it to
    /// stop.
    pub fn performs(&self, now_us: u64) -> bool {
        self.moves(now_us) == Some(true) && self.set_going(now_us)
    }
}

/// What was read, unless it is older than its topic is good for.
fn still_said(said: Option<(bool, u64)>, lasts: Duration, now_us: u64) -> Option<bool> {
    let lasts_us = lasts.as_micros() as u64;
    said.filter(|&(_, at_us)| now_us.saturating_sub(at_us) <= lasts_us)
        .map(|(is, _)| is)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ActQueue, Aim};

    const S: u64 = 1_000_000;

    fn posture(moving: bool) -> BodyPosture {
        BodyPosture {
            stand: Stand::Standing,
            share: 100,
            aim: Aim {
                yaw_rad: 0.0,
                pitch_rad: 0.0,
            },
            moving,
            at_us: 1,
            since_us: 1,
            asked: None,
            by_hand: false,
            waits_for_hand: false,
        }
    }

    fn event(skill: &str, stage: SkillStage, why: &str) -> SkillEvent {
        SkillEvent {
            skill: skill.into(),
            stage,
            why: why.into(),
            allowed: (stage == SkillStage::Answered).then_some(true),
        }
    }

    #[test]
    fn a_body_nobody_tells_of_is_not_called_still() {
        let mut acting = Acting::new();
        assert_eq!(acting.moves(S), None);
        acting.posture(&posture(true), 10 * S);
        assert_eq!(acting.moves(11 * S), Some(true));
        acting.posture(&posture(false), 12 * S);
        assert_eq!(acting.moves(15 * S), Some(false));
        assert_eq!(acting.moves(15 * S + 1), None);
    }

    #[test]
    fn a_skill_runs_from_its_yes_to_its_done() {
        let mut acting = Acting::new();
        acting.skill(&event("dance", SkillStage::Asked, ""), S);
        assert!(!acting.runs(S));
        acting.skill(&event("dance", SkillStage::Answered, ""), 2 * S);
        acting.skill(&event("timer", SkillStage::Done, ""), 3 * S);
        assert!(acting.runs(3 * S));
        let refused = format!("not made: {STILL_UNDER_WAY}");
        acting.skill(&event("dance", SkillStage::Done, &refused), 4 * S);
        assert!(acting.runs(4 * S), "the first run goes on");
        acting.skill(&event("dance", SkillStage::Done, "moved"), 5 * S);
        assert!(!acting.runs(5 * S));
        acting.skill(&event("dance", SkillStage::Answered, ""), 6 * S);
        assert!(!acting.runs(6 * S + RUN_MOST_US + 1), "never said done");
    }

    #[test]
    fn it_performs_only_while_what_was_set_going_moves_it() {
        let mut acting = Acting::new();
        acting.posture(&posture(true), S);
        assert!(!acting.performs(S), "it breathes");
        acting.skill(&event("dance", SkillStage::Answered, ""), S);
        assert!(acting.performs(S));
        acting.posture(&posture(false), 2 * S);
        assert!(!acting.performs(2 * S), "a skill of words alone");
        acting.posture(&posture(true), 3 * S);
        assert!(!acting.performs(6 * S + 1), "nothing says it moves");
        acting.posture(&posture(true), 7 * S);
        acting.skill(&event("dance", SkillStage::Done, "moved"), 7 * S);
        assert!(!acting.performs(7 * S));
    }

    /// `pai-act` plays a dance with no word on `skills/events`: four of 40 stops over a dance and a
    /// light show scored 0.878 to 0.900 and were missed (#12964, 26 Dec).
    #[test]
    fn it_performs_while_an_act_somebody_asked_for_moves_it() {
        let act = |from, what: &str| {
            let now = ActHeld {
                id: "a-1".into(),
                from,
                kind: None,
                asked_by: None,
                cause: None,
                what: Some(what.into()),
                since_us: 1,
                beat: None,
            };
            ActNow {
                head: ActQueue {
                    now: Some(now),
                    waiting: Vec::new(),
                },
                ..ActNow::default()
            }
        };
        let mut acting = Acting::new();
        acting.act(&act(ActFrom::Talk, "dance_529"), S);
        assert!(!acting.performs(S), "nothing says it moves");
        acting.posture(&posture(true), S);
        assert!(acting.performs(S));
        acting.posture(&posture(false), 2 * S);
        assert!(!acting.performs(2 * S), "of light alone, or still in it");
        acting.posture(&posture(true), 3 * S);
        acting.act(&ActNow::default(), 3 * S);
        assert!(!acting.performs(3 * S), "it is over, and it breathes");
    }

    fn body(ask: Option<&str>, reflex: Option<&str>, other: bool) -> BodyNow {
        BodyNow {
            ask: ask.map(str::to_owned),
            reflex: reflex.map(str::to_owned),
            other,
            since_us: 1,
            sits_since_us: None,
            arm_seat: None,
            stand_motion: None,
        }
    }

    fn lease(state: LeaseState) -> BodyLease {
        BodyLease {
            state,
            why: None,
            since_us: 1,
        }
    }

    #[test]
    fn by_the_world_it_stands_up_and_who_has_the_body_may_move_it() {
        let mut acting = Acting::new();
        let mut now = body(None, None, false);
        now.stand_motion = Some(StandMotion::Still);
        acting.by_world(Some(&now), Some(true), S);
        assert!(!acting.set_going(S), "it breathes");
        now.stand_motion = Some(StandMotion::Rising);
        acting.by_world(Some(&now), Some(true), 2 * S);
        assert!(acting.set_going(2 * S));
        now.stand_motion = None;
        acting.by_world(Some(&now), None, 3 * S);
        assert!(!acting.set_going(3 * S));
        acting.lease(&lease(LeaseState::Held), 3 * S);
        assert!(acting.set_going(3 * S), "nobody says that it stands still");
        acting.by_world(None, Some(false), 4 * S);
        assert!(!acting.set_going(4 * S));
    }

    #[test]
    fn a_breath_is_nothing_anyone_set_going() {
        let mut acting = Acting::new();
        acting.posture(&posture(true), S);
        acting.body(&body(None, None, false), S);
        acting.lease(&lease(LeaseState::Free), S);
        assert_eq!(acting.moves(S), Some(true), "a joint turns");
        assert!(!acting.set_going(S));
    }

    #[test]
    fn a_move_a_stand_a_computer_and_a_skill_are_set_going() {
        for plays in [
            body(Some("m-1"), None, false),
            body(None, Some(BodyNow::CALLED), false),
            body(None, None, true),
        ] {
            let mut acting = Acting::new();
            acting.body(&plays, S);
            assert!(acting.set_going(4 * S), "{plays:?}");
            assert!(!acting.set_going(4 * S + 1), "a body gone plays nothing");
        }
        for (stand, is) in [
            (Stand::Rising, true),
            (Stand::Folding, true),
            (Stand::Standing, false),
            (Stand::Folded, false),
        ] {
            let mut acting = Acting::new();
            acting.posture(
                &BodyPosture {
                    stand,
                    ..posture(true)
                },
                S,
            );
            assert_eq!(acting.set_going(S), is, "{stand:?}");
        }
        for (state, moving, is) in [
            (LeaseState::Held, true, true),
            (LeaseState::Held, false, false),
            (LeaseState::Suspended, true, false),
        ] {
            let mut acting = Acting::new();
            acting.lease(&lease(state), S);
            acting.posture(&posture(moving), S);
            assert_eq!(acting.set_going(S), is, "{state:?}, moving {moving}");
        }
        let mut acting = Acting::new();
        acting.skill(&event("dance", SkillStage::Answered, ""), S);
        assert!(acting.set_going(S));
    }

    #[test]
    fn an_act_of_light_alone_is_set_going_by_who_asked_for_it() {
        for (from, asked_by, what, is) in [
            (ActFrom::Talk, Some("line-1"), Some("light_show"), true),
            (ActFrom::Skill, None, Some("light_show"), true),
            (ActFrom::Computer, None, Some("light_show"), true),
            // Marked in the words of its answer: no line is named.
            (ActFrom::Talk, None, Some("light_show"), true),
            // Its own idea.
            (ActFrom::Thought, None, Some("light_show"), false),
            // A look somebody asked for is held long after it got there.
            (ActFrom::Talk, Some("line-1"), Some("aim_user"), false),
            (ActFrom::Talk, Some("line-1"), Some("look"), false),
            (ActFrom::Talk, Some("line-1"), None, false),
        ] {
            let now = ActNow {
                head: ActQueue {
                    now: Some(ActHeld {
                        id: "a-1".into(),
                        from,
                        kind: None,
                        asked_by: asked_by.map(str::to_owned),
                        cause: None,
                        what: what.map(str::to_owned),
                        since_us: 1,
                        beat: None,
                    }),
                    waiting: Vec::new(),
                },
                ..ActNow::default()
            };
            let mut acting = Acting::new();
            acting.act(&now, S);
            assert_eq!(
                acting.set_going(4 * S),
                is,
                "{from:?} {asked_by:?} {what:?}"
            );
            assert!(!acting.set_going(4 * S + 1), "pai-act is gone");
            acting.act(&now, 5 * S);
            acting.act(&ActNow::default(), 5 * S);
            assert!(!acting.set_going(5 * S), "it is over");
        }
    }

    #[test]
    fn a_refused_ask_is_said_in_the_skills_words() {
        let skills = concat!(env!("CARGO_MANIFEST_DIR"), "/../skills/src/main.rs");
        let skills = std::fs::read_to_string(skills).unwrap();
        assert!(skills.contains(&format!("not made: {STILL_UNDER_WAY}")));
    }
}
