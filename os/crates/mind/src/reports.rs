//! Health and crash reports, when a person asks about them (`docs/cloud.md`, "Health and crash
//! reports"): whether they are sent, and stopping them. `pai-cloud` sends them and keeps the
//! person's no. The mind asks it on `reports/request` and tells the model what `pai-cloud` then
//! says on `reports/state`. It can only stop them: turning them on is the app's, by the person's
//! own tap.
use crate::acts::Actors;
use pai_msgs::{ReportsBy, ReportsState};
use serde_json::{Value, json};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The function the model calls.
pub const NAME: &str = "reports";
/// How long `pai-cloud` has to say they stopped, as the voice gave it.
pub const STOPPED_WITHIN: Duration = Duration::from_secs(2);
/// How often its state is looked at meanwhile.
const LOOK_EVERY: Duration = Duration::from_millis(20);

pub fn description() -> &'static str {
    "The health and crash reports you send to Autonomous, only when the person asks about them. \
     \"tell\" says whether you send them, and who stopped them and when. \"stop\" stops them and \
     deletes what was waiting to be sent, when the person asks for that. You can't turn them on: \
     that is done in the app."
}

pub fn parameters() -> Value {
    json!({"type": "object", "properties": {"do": {"type": "string", "enum": ["tell", "stop"]}},
           "required": ["do"]})
}

/// One call, as the model is told it. Blocking, as every ask of an actor is.
pub fn run(actors: &dyn Actors, given: &Value, within: Duration) -> Value {
    match given["do"].as_str() {
        Some("tell") => match actors.reports() {
            Some(state) => state_told(&state, now_s()),
            None => json!({"ok": false, "why": "not_there"}),
        },
        Some("stop") => stop(actors, within),
        _ => json!({"ok": false, "why": "unknown_ask"}),
    }
}

/// Stopped only once `pai-cloud` says so.
fn stop(actors: &dyn Actors, within: Duration) -> Value {
    let before = actors.reports();
    if let Err(why) = actors.stop_reports() {
        return json!({"ok": false, "why": why});
    }
    let asked = Instant::now();
    loop {
        if actors.reports().is_some_and(|state| !state.share) {
            let already = before.is_some_and(|state| !state.share);
            return json!({"ok": true, "sending": false, "already_off": already});
        }
        if asked.elapsed() >= within {
            return json!({"ok": false, "why": "no_answer"});
        }
        std::thread::sleep(LOOK_EVERY);
    }
}

fn state_told(state: &ReportsState, now_s: u64) -> Value {
    let mut told = json!({"ok": true, "sending": state.share});
    if state.share {
        return told;
    }
    if let Some(by) = state.by {
        told["stopped"] = json!(match by {
            ReportsBy::Voice => "someone asked you to",
            ReportsBy::App => "in the app",
            ReportsBy::Setup => "left off at setup",
        });
    }
    // None from a clock that was not set yet.
    if let Some(since) = state.at_s.and_then(|at| now_s.checked_sub(at)) {
        told["when"] = json!(crate::ago(Duration::from_secs(since)));
    }
    told
}

fn now_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::acts::Service;
    use std::sync::Mutex;

    /// `pai-cloud`, played: what it says now, and what it says once asked to stop.
    struct Cloud {
        says: Mutex<Option<ReportsState>>,
        once_asked: Option<ReportsState>,
        there: bool,
        asked: Mutex<usize>,
    }

    impl Cloud {
        fn saying(now: Option<ReportsState>, once_asked: Option<ReportsState>) -> Self {
            Self {
                says: Mutex::new(now),
                once_asked,
                there: true,
                asked: Mutex::new(0),
            }
        }
    }

    impl Actors for Cloud {
        fn ask(&self, _: Service, _: &str, _: &Value) -> Result<Value, String> {
            Err("not_there".to_owned())
        }
        fn act(&self, _: &pai_msgs::ActRequest) -> Result<pai_msgs::ActAskReply, String> {
            Err("not_there".to_owned())
        }
        fn settings(&self) -> Vec<Value> {
            Vec::new()
        }
        fn reports(&self) -> Option<ReportsState> {
            *self.says.lock().unwrap()
        }
        fn stop_reports(&self) -> Result<(), String> {
            if !self.there {
                return Err("not_there".to_owned());
            }
            *self.asked.lock().unwrap() += 1;
            *self.says.lock().unwrap() = self.once_asked;
            Ok(())
        }
    }

    fn sending(share: bool) -> Option<ReportsState> {
        Some(ReportsState {
            share,
            ..ReportsState::default()
        })
    }

    const SOON: Duration = Duration::from_millis(60);

    #[test]
    fn they_are_stopped_only_once_the_cloud_says_so() {
        let stop = json!({"do": "stop"});
        let cloud = Cloud::saying(sending(true), sending(false));
        assert_eq!(
            run(&cloud, &stop, SOON),
            json!({"ok": true, "sending": false, "already_off": false})
        );
        assert_eq!(*cloud.asked.lock().unwrap(), 1);
        // Off already: said so.
        let cloud = Cloud::saying(sending(false), sending(false));
        assert_eq!(run(&cloud, &stop, SOON)["already_off"], true);
        // It took the ask and still sends, or says nothing: never told as stopped.
        for after in [sending(true), None] {
            let cloud = Cloud::saying(sending(true), after);
            assert_eq!(
                run(&cloud, &stop, SOON),
                json!({"ok": false, "why": "no_answer"})
            );
        }
        // Nobody took it.
        let mut cloud = Cloud::saying(None, None);
        cloud.there = false;
        assert_eq!(
            run(&cloud, &stop, SOON),
            json!({"ok": false, "why": "not_there"})
        );
    }

    #[test]
    fn asked_about_them_it_tells_and_stops_nothing() {
        let tell = json!({"do": "tell"});
        let cloud = Cloud::saying(sending(true), None);
        assert_eq!(
            run(&cloud, &tell, SOON),
            json!({"ok": true, "sending": true})
        );
        let cloud = Cloud::saying(None, None);
        assert_eq!(run(&cloud, &tell, SOON)["why"], "not_there");
        // Nor does an ask for anything else, such as turning them on.
        let cloud = Cloud::saying(sending(false), None);
        assert_eq!(run(&cloud, &json!({"do": "start"}), SOON)["ok"], false);
        assert_eq!(*cloud.asked.lock().unwrap(), 0);
    }

    #[test]
    fn who_stopped_them_and_when_is_told() {
        let stopped = |by, at_s| ReportsState {
            share: false,
            by,
            at_s,
            ..ReportsState::default()
        };
        assert_eq!(
            state_told(&stopped(Some(ReportsBy::Voice), Some(1_000)), 1_000 + 7_200),
            json!({"ok": true, "sending": false, "stopped": "someone asked you to",
                   "when": "2 h ago"})
        );
        // A time still to come is a clock that was not set: no time told.
        assert_eq!(
            state_told(&stopped(Some(ReportsBy::App), Some(9_000)), 1_000),
            json!({"ok": true, "sending": false, "stopped": "in the app"})
        );
        assert_eq!(
            state_told(&stopped(None, None), 1_000),
            json!({"ok": true, "sending": false})
        );
    }
}
