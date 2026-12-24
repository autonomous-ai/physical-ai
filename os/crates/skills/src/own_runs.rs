//! What `pai-skills` starts and tells by itself. The stream picks when a skill
//! runs (`act/request`, carried by `pai-act` to `skills/run`); a skill's own
//! trigger only offers its run. Two kinds of run keep their own clock
//! ([`keeps_own_clock`]): a warning, and a reminder the person set, said once
//! for each delivery ([`said_again`]). Beside them, the direct acts' names
//! ([`direct`]), the check of an ask's claim ([`claim_refused`]) and what a
//! run came to, for `robot/outcome` ([`RunWent`]).
use pai_msgs::{RobotOutcome, Undone, Went};
use serde_json::Value;

pub const REMINDERS: &str = "reminders";

/// A skill whose own run asks its actor directly (contract 0.7): a
/// reflex (Laugh glance), a look or a change made for nobody (Watch you
/// leave, Light out), and a warning (Smoky air). Each still carries a claim
/// of its priority, obeys `gate/hold` (a warning apart) and ends with one
/// `robot/outcome` whose cause is its own id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Direct {
    /// The act, as `robot/outcome`'s `what` names it.
    pub what: &'static str,
    /// Its claim's priority: `skill`, or `safety` for a warning.
    pub priority: &'static str,
    /// Whether it speaks: `gate/hold`'s `speak` holds what does, `move` and
    /// `light` what doesn't, as the choice reads them.
    pub words: bool,
    /// A warning: `gate/hold` doesn't hold it (its rule is settled when it
    /// is calibrated for the product; until then it is as today).
    pub warning: bool,
}

pub const LAUGH_GLANCE: &str = "laugh-glance";
pub const WATCH_YOU_LEAVE: &str = "watch-you-leave";
pub const LIGHT_OUT: &str = "light-out";
pub const SMOKY_AIR: &str = "smoky-air";

/// The skill's direct act, if it is one of the four.
pub fn direct(skill: &str) -> Option<Direct> {
    let (what, priority, words, warning) = match skill {
        LAUGH_GLANCE => ("look", "skill", false, false),
        WATCH_YOU_LEAVE => ("move", "skill", false, false),
        LIGHT_OUT => ("light", "skill", false, false),
        SMOKY_AIR => ("say", "safety", true, true),
        _ => return None,
    };
    Some(Direct {
        what,
        priority,
        words,
        warning,
    })
}

/// The outcome of a direct act that wasn't made (held, or one already
/// under way): `dropped`, `why`, its own id as ask and cause.
pub fn dropped_outcome(
    id: &str,
    what: &str,
    why: &str,
    by: Option<&str>,
    at_us: u64,
) -> pai_msgs::RobotOutcome {
    pai_msgs::RobotOutcome {
        ask: id.to_owned(),
        cause: Some(id.to_owned()),
        who: pai_msgs::Actor::Skills,
        what: what.to_owned(),
        outcome: pai_msgs::Went::Dropped,
        why: Some(why.to_owned()),
        by: by.map(str::to_owned),
        by_ask: None,
        from: None,
        at_us,
        took_ms: 0,
        undone: Vec::new(),
    }
}

/// Whether a run `skill`'s trigger made still starts by itself once the stream picks when
/// a skill runs (the Dec 22 design): a warning (Smoky air), which nobody's moment may hold
/// back, and a reminder the person set, said when it's due. Every other trigger starts
/// nothing: the stream asks by `skills/run`.
pub fn keeps_own_clock(skill: &str) -> bool {
    skill == REMINDERS || direct(skill).is_some_and(|direct| direct.warning)
}

/// A due reminder, as Schedule names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub store_id: String,
    pub id: u64,
    pub delivery: u64,
}

impl Due {
    /// The oldest due reminder in a `schedule/due` value, if one is offered.
    pub fn oldest(schedule: &Value) -> Option<Due> {
        let oldest = &schedule["oldest"];
        Some(Due {
            store_id: schedule["store_id"].as_str()?.to_owned(),
            id: oldest["id"].as_u64()?,
            delivery: oldest["delivery"].as_u64()?,
        })
    }
}

/// Whether the due reminder `due` was already started, kept in `said`: a reminder the person
/// set is said once for each delivery Schedule offers, however often its trigger fires again
/// (the voice back at rest while it is still pending). One Schedule has moved past is
/// forgotten, and at most 64 are kept. The voice owns a reminder's delivery and re-rings one
/// late by a new delivery, so a start counts as said.
pub fn said_again(said: &mut Vec<Due>, due: &Due) -> bool {
    said.retain(|kept| kept.store_id == due.store_id && kept.id >= due.id);
    if said.contains(due) {
        return true;
    }
    said.push(due.clone());
    if said.len() > 64 {
        said.remove(0);
    }
    false
}

/// What ended a run before all of it was made, as `robot/outcome` tells it: `dropped` when nothing
/// of it began, `cut` when some had, `failed` when it couldn't go on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunCut {
    pub went: Went,
    pub why: String,
    pub by: Option<String>,
}

/// What a run's steps came to, as facts: each is told where it is known, and none is read back out
/// of the words the journal has. The default is a run with every step done and no say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RunWent {
    /// What ended the run before all of it was made.
    pub cut: Option<RunCut>,
    /// Each step that wasn't done.
    pub undone: Vec<Undone>,
    /// Whether any of it was made: its line begun, a light shown, a clip played.
    pub begun: bool,
    /// Of a run with a say, whether it was spoken to its end.
    pub spoken: Option<bool>,
}

impl RunWent {
    /// A run that was never made.
    pub fn not_made(why: &str) -> Self {
        Self::over(Went::Dropped, why, None)
    }

    /// A run that ended so, with no steps of its own to tell of.
    pub fn over(went: Went, why: &str, by: Option<&str>) -> Self {
        Self {
            cut: Some(RunCut {
                went,
                why: why.to_owned(),
                by: by.map(str::to_owned),
            }),
            ..Self::default()
        }
    }

    /// The same, of a run that hides itself: which move it made is the skill's own.
    pub fn hidden(mut self) -> Self {
        for step in &mut self.undone {
            step.what = step.what.split('.').next().unwrap_or_default().to_owned();
        }
        self
    }

    /// The whole run's end, with why and by whom, for `robot/outcome`. What cut the run is its end.
    /// Else a run whose say wasn't spoken ends as that say did, and one of which nothing was made
    /// ends as its first step did. Any other run is done, and [`RunWent::undone`] says what of it
    /// wasn't.
    pub fn ended(&self) -> (Went, Option<&str>, Option<&str>) {
        if let Some(cut) = &self.cut {
            // `dropped` says of a run that none of it was made.
            let went = match cut.went {
                Went::Dropped if self.begun => Went::Cut,
                went => went,
            };
            return (went, Some(&cut.why), cut.by.as_deref());
        }
        let step = match self.spoken {
            Some(false) => self
                .undone
                .iter()
                .find(|step| step.what == RobotOutcome::SAY),
            _ if !self.begun => self.undone.first(),
            _ => None,
        };
        match step {
            Some(step) => (step.outcome, Some(&step.why), step.by.as_deref()),
            None if self.spoken == Some(false) => (Went::Failed, Some("unsaid"), None),
            None => (Went::Did, None, None),
        }
    }
}

/// Why an ask's claim (contract: `{source, priority, clock_id, until_us}`,
/// today's `pai_msgs::Claim`) is refused, if it is: missing or misshapen,
/// on another host's clock, lapsed, or held past the longest a claim may
/// (30 s and the read's margin). `local_clock` is this host's boot id, if
/// known; a claim on the `host` clock is a host that knew none.
pub fn claim_refused(
    claim: &Value,
    local_clock: Option<&str>,
    now_us: u64,
) -> Option<&'static str> {
    let Ok(claim) = serde_json::from_value::<pai_msgs::Claim>(claim.clone()) else {
        return Some("no_claim");
    };
    if claim.check().is_err() {
        return Some("bad_claim");
    }
    if let Some(local) = local_clock
        && claim.clock_id != local
        && claim.clock_id != "host"
    {
        return Some("other_clock");
    }
    if claim.until_us <= now_us {
        return Some("claim_lapsed");
    }
    if claim.until_us - now_us > pai_msgs::Claim::MOST_US + pai_msgs::Claim::READ_EARLY_US {
        return Some("claim_too_long");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const S: u64 = 1_000_000;

    fn due(id: u64, delivery: u64) -> Value {
        json!({"store_id": "0123456789abcdef0123456789abcdef", "revision": 3, "enabled": true,
               "ready": true, "pending": 1, "waiting_for_clock": 0,
               "oldest": {"id": id, "delivery": delivery, "due_unix_ms": 0, "late": false}})
    }

    /// A due reminder is started once per delivery; a new delivery, or the next reminder, is
    /// started; one Schedule moved past is forgotten.
    #[test]
    fn a_due_reminder_is_started_once_per_delivery() {
        let mut said = Vec::new();
        let first = Due::oldest(&due(7, 1)).unwrap();
        assert!(!said_again(&mut said, &first));
        assert!(said_again(&mut said, &first));
        assert!(!said_again(&mut said, &Due::oldest(&due(7, 2)).unwrap()));
        assert!(!said_again(&mut said, &Due::oldest(&due(8, 1)).unwrap()));
        assert!(said.iter().all(|kept| kept.id >= 8), "{said:?}");
    }

    #[test]
    fn an_asks_claim_is_checked_before_anything_runs() {
        let claim = |clock: &str, until_us: u64| json!({"source": "policy", "priority": "skill", "clock_id": clock, "until_us": until_us});
        assert_eq!(
            claim_refused(&claim("b1", 20 * S), Some("b1"), 10 * S),
            None
        );
        assert_eq!(claim_refused(&claim("host", 20 * S), None, 10 * S), None);
        assert_eq!(
            claim_refused(&Value::Null, Some("b1"), 10 * S),
            Some("no_claim")
        );
        assert_eq!(
            claim_refused(&claim("b2", 20 * S), Some("b1"), 10 * S),
            Some("other_clock")
        );
        assert_eq!(
            claim_refused(&claim("b1", 10 * S), Some("b1"), 10 * S),
            Some("claim_lapsed")
        );
        assert_eq!(
            claim_refused(&claim("b1", 50 * S), Some("b1"), 10 * S),
            Some("claim_too_long")
        );
    }

    /// The four that ask their actor directly never raise, and carry their
    /// act and their claim's priority; the warning is the gate's warning.
    #[test]
    fn the_four_direct_acts_carry_their_act_and_priority() {
        for skill in [LAUGH_GLANCE, WATCH_YOU_LEAVE, LIGHT_OUT, SMOKY_AIR] {
            assert!(direct(skill).is_some(), "{skill}");
        }
        assert_eq!(direct("music-sway"), None);
        assert_eq!(direct(REMINDERS), None);
        let watch = direct(WATCH_YOU_LEAVE).unwrap();
        assert_eq!((watch.what, watch.priority), ("move", "skill"));
        assert_eq!(direct(LAUGH_GLANCE).unwrap().what, "look");
        assert_eq!(direct(LIGHT_OUT).unwrap().what, "light");
        let smoke = direct(SMOKY_AIR).unwrap();
        assert_eq!((smoke.what, smoke.priority), ("say", "safety"));
        assert!(smoke.words && smoke.warning);
        // The gate's own list of warnings names the same one (#11902).
        assert!(crate::gate::WARNINGS.contains(&SMOKY_AIR));
    }

    /// A held or doubled direct act's outcome is the contract's, its id (the
    /// longest skill's, with a start tag and a count) as ask and cause.
    #[test]
    fn a_direct_act_not_made_is_told_in_the_contracts_shape() {
        let id = format!("{WATCH_YOU_LEAVE}-18f2a3b4c5d-1f2-4294967295");
        let held = dropped_outcome(&id, "move", "gate_holds", Some("pai-gate"), 5);
        assert_eq!(held.check(), Ok(()));
        assert_eq!(held.cause.as_deref(), Some(id.as_str()));
        assert_eq!(held.outcome, pai_msgs::Went::Dropped);
        let doubled = dropped_outcome(&id, "move", "under_way", None, 5);
        assert_eq!(doubled.check(), Ok(()));
    }

    #[test]
    fn a_runs_end_is_told_from_its_steps_as_facts() {
        let undone = |what: &str, outcome: Went, why: &str| Undone {
            what: what.into(),
            outcome,
            why: why.into(),
            by: None,
        };
        let light = undone("light", Went::Failed, "not_reached");
        // A run that hides itself names the verb alone.
        let hid = RunWent {
            undone: vec![undone("move.dance_chill", Went::Cut, "stop"), light.clone()],
            ..RunWent::default()
        };
        let named = hid.hidden().undone;
        assert_eq!((&*named[0].what, &*named[1].what), ("move", "light"));
        let cases = [
            // Every step done, with a say and without.
            (
                RunWent {
                    spoken: Some(true),
                    begun: true,
                    ..RunWent::default()
                },
                "did",
                None,
            ),
            (RunWent::default(), "did", None),
            // Danced, without the light: done, and the light is told as undone.
            (
                RunWent {
                    undone: vec![light.clone()],
                    begun: true,
                    ..RunWent::default()
                },
                "did",
                None,
            ),
            // Nothing of it was made.
            (
                RunWent {
                    undone: vec![light.clone()],
                    ..RunWent::default()
                },
                "failed",
                Some("not_reached"),
            ),
            // A say that wasn't spoken is the run's end, whatever else was made.
            (
                RunWent {
                    undone: vec![light, undone("say", Went::Cut, "user_interrupted")],
                    begun: true,
                    spoken: Some(false),
                    ..RunWent::default()
                },
                "cut",
                Some("user_interrupted"),
            ),
            (
                RunWent {
                    spoken: Some(false),
                    ..RunWent::default()
                },
                "failed",
                Some("unsaid"),
            ),
            (RunWent::not_made("refused"), "dropped", Some("refused")),
            (
                RunWent {
                    begun: true,
                    ..RunWent::not_made("hand")
                },
                "cut",
                Some("hand"),
            ),
        ];
        for (n, (went, outcome, why)) in cases.into_iter().enumerate() {
            let (told, code, _) = went.ended();
            assert_eq!((json!(told), code), (json!(outcome), why), "case {n}");
        }
    }
}
