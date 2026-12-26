//! Asking `pai-speak` to say a line as it is written, or to play a recording, on its private action `speak/say`, and
//! how that ended, in the words the voice's socket (`/run/pai-say/say.sock`) had for it: `spoken`, `dropped`,
//! `expired`, `cancelled`, `refused` with why. One helper for every part that isn't the mind and has something to say.
use pai_bus::{Bus, action::Client};
use serde_json::Value;
use std::{
    fmt, io,
    time::{Duration, Instant},
};

/// How long `pai-speak` may take to say whether it takes an ask.
const ANSWERS_WITHIN: Duration = Duration::from_secs(2);
const LOOK: Duration = Duration::from_millis(20);

/// How an ask ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// Whether any of it sounded.
    pub begun: bool,
    pub outcome: String,
    pub why: Option<String>,
}

impl Ended {
    /// It wasn't over yet as the asker stopped waiting.
    pub const NOT_YET: &str = "not_over";

    fn of(begun: bool, outcome: &str, why: Option<&str>) -> Self {
        Self {
            begun,
            outcome: outcome.to_owned(),
            why: why.map(str::to_owned),
        }
    }

    pub fn spoken(&self) -> bool {
        self.outcome == "spoken"
    }
}

impl fmt::Display for Ended {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.why {
            Some(why) => write!(to, "{} ({why})", self.outcome),
            None => write!(to, "{}", self.outcome),
        }
    }
}

/// `ask` (`text` with `exact`, or `file`; `skill` and `expires_in_ms`) asked by the part `source`, and its end. `begun`
/// is called as it begins to sound, and it is taken back once `taken_back` says so. Whoever stops waiting at `until`
/// ends nothing: what was taken is said all the same. An error: nobody was asked.
pub fn ask(
    bus: &Bus,
    source: &str,
    ask: &Value,
    until: Instant,
    begun: &mut dyn FnMut(),
    taken_back: &dyn Fn() -> bool,
) -> io::Result<Ended> {
    // It hears how its goals go from here on, before it asks: neither can come unheard.
    let mut voice = Client::new_private(bus, pai_msgs::SAY_ACTION, pai_msgs::SAY_TYPE, source)?;
    let call = crate::actions_call::call_id(source);
    let within = ANSWERS_WITHIN.min(until.saturating_duration_since(Instant::now()));
    if within.is_zero() {
        return Ok(Ended::of(false, "expired", None));
    }
    let goal = match voice.goal(&call, ask, within)? {
        Ok(goal) => goal,
        Err(why) => return Ok(Ended::of(false, "refused", Some(&why))),
    };
    let (mut sounded, mut asked_back) = (false, false);
    loop {
        if !asked_back && taken_back() {
            asked_back = true;
            // Refused or lost, it ends as it would have.
            let _ = voice.cancel(&format!("{call}.back"), &goal, ANSWERS_WITHIN);
        }
        // Its end is looked at first: a beginning told before it is read below all the same.
        let end = voice.result(LOOK)?;
        while let Some(told) = voice.feedback(Duration::ZERO)? {
            if told.goal_id == goal && told.body["event"] == "begun" && !sounded {
                sounded = true;
                begun();
            }
        }
        if let Some(end) = end.filter(|end| end.goal_id == goal) {
            let outcome = end.body["outcome"].as_str().unwrap_or("dropped");
            let said = sounded || outcome == "spoken";
            if said && !sounded {
                begun();
            }
            return Ok(Ended::of(said, outcome, end.body["why"].as_str()));
        }
        if Instant::now() >= until {
            return Ok(Ended::of(sounded, Ended::NOT_YET, None));
        }
    }
}

/// [`ask`] by one that doesn't wait to hear how it goes: whether `pai-speak` takes it, or why not.
pub fn leave(bus: &Bus, source: &str, ask: &Value) -> io::Result<Result<(), String>> {
    let (action, of) = (pai_msgs::SAY_ACTION, pai_msgs::SAY_TYPE);
    let mut voice = Client::asking_private(bus, action, of, source)?;
    let call = crate::actions_call::call_id(source);
    Ok(voice.goal(&call, ask, ANSWERS_WITHIN)?.map(drop))
}

/// For tests of the parts that ask: a `pai-speak` on `bus`, each ask as from `unit`, that begins and says what it is
/// asked, or ends as `answer` makes of it: `spoken`, or another end before it began, or `refused:<why>`, or `held`
/// until it is taken back.
#[cfg(any(test, feature = "test-seam"))]
pub fn fake_speak(
    bus: &Bus,
    unit: &'static str,
    mut answer: impl FnMut(&Value) -> &'static str + Send + 'static,
) -> std::sync::mpsc::Receiver<Value> {
    use pai_bus::action::{Outcome, Server};
    use pai_bus::service::{Caller, Writer};
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some(unit.to_owned()),
    };
    let (action, of) = (pai_msgs::SAY_ACTION, pai_msgs::SAY_TYPE);
    let allowed = [Writer::new(unit, "root")];
    let mut server = Server::bind_private_for_test(bus, action, of, "speak", &allowed, caller)
        .expect("a test's voice");
    let (tell, asked) = std::sync::mpsc::channel();
    let over = Instant::now() + Duration::from_secs(60);
    std::thread::spawn(move || {
        while Instant::now() < over {
            if let Ok(Some(back)) = server.recv_cancel(Duration::ZERO) {
                let end = serde_json::json!({"outcome": "cancelled"});
                let _ = server.finish(&back.goal_id, Outcome::Cancelled, &end);
            }
            let Ok(Some(goal)) = server.recv_goal(Duration::from_millis(5)) else {
                continue;
            };
            let end = answer(&goal.body);
            let body = goal.body.clone();
            if let Some(why) = end.strip_prefix("refused:") {
                let _ = server.refuse(goal, why);
            } else if let Ok(id) = server.accept(goal)
                && end != "held"
            {
                let said = end == "spoken";
                if said {
                    let _ = server.feedback(&id, &serde_json::json!({"event": "begun"}));
                }
                let how = match said {
                    true => Outcome::Succeeded,
                    false => Outcome::Failed,
                };
                let _ = server.finish(&id, how, &serde_json::json!({"outcome": end}));
            }
            let _ = tell.send(body);
        }
    });
    asked
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn bus(name: &str) -> (Bus, std::path::PathBuf) {
        let root = std::path::PathBuf::from(format!("/tmp/spk-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        (Bus::new(&root).unwrap(), root)
    }

    #[test]
    fn an_ask_ends_in_the_words_the_socket_had() {
        let (bus, root) = bus("ends");
        let asks = |body: &Value, back: bool| {
            let mut began = 0;
            let until = Instant::now() + Duration::from_secs(5);
            let end = ask(&bus, "setup", body, until, &mut || began += 1, &|| back);
            end.map(|end| (end, began))
        };
        let line = json!({"skill": "wifi", "text": "Hi.", "exact": true, "expires_in_ms": 900});
        assert!(asks(&line, false).is_err(), "nobody is there");
        let mut ends = ["spoken", "expired", "refused:busy", "held", "spoken"].into_iter();
        let unit = "pai-setup-wifi@.service";
        let asked = fake_speak(&bus, unit, move |_| ends.next().unwrap());
        let ended = |begun, outcome: &str, why| Ended::of(begun, outcome, why);
        let spoken = asks(&line, false).unwrap();
        assert_eq!(spoken, (ended(true, "spoken", None), 1));
        assert_eq!(asked.recv().unwrap(), line);
        let late = asks(&line, false).unwrap();
        assert_eq!(late, (ended(false, "expired", None), 0));
        let (refused, _) = asks(&line, false).unwrap();
        assert_eq!(refused.to_string(), "refused (busy)");
        let back = asks(&line, true).unwrap();
        assert_eq!(back, (ended(false, "cancelled", None), 0));
        assert_eq!(leave(&bus, "setup", &line).unwrap(), Ok(()));
        let _ = std::fs::remove_dir_all(root);
    }
}
