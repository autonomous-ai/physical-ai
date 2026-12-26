//! What a part of the lamp has to say by itself, set-up of a new Wi-Fi: a line as it is written, or a recording. It asks
//! `pai-act`, the one door to the lamp's voice, which has `pai-speak` say it once its turn comes. Its start comes on
//! `act/progress` and its end on `robot/outcome`, under the ask's own id.
use pai_bus::{Bus, service::Client};
use pai_msgs::{
    ActAskReply, ActFrom, ActProgress, ActRequest, ActStatus, ActionKind, AnswerEnd, Priority,
    RobotOutcome, StepAction, TalkPiece, Went,
};
use serde_json::json;
use std::{
    fmt, io,
    path::Path,
    time::{Duration, Instant},
};

/// How long `pai-act` may take to say what becomes of an ask, the voice's own answer in it.
const ANSWERS_WITHIN: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_millis(20);

pub enum Says<'a> {
    Words(&'a str),
    Recording(&'a Path),
}

/// What `part` (`wifi`, `reset`) has to say.
pub struct Line<'a> {
    pub part: &'a str,
    pub says: Says<'a>,
    /// It begins within this long, or not at all.
    pub waits: Duration,
    /// Before every other line that waits: the lamp's last words.
    pub first: bool,
}

/// What a developer's program has to say (`voice/say`).
pub struct ProgramsLine<'a> {
    pub program: &'a str,
    pub words: &'a str,
    /// It begins within this long, or not at all.
    pub waits: Duration,
}

/// Whose words an ask has said, and by when they begin.
fn asked(
    id: &str,
    (from, source): (ActFrom, String),
    (kind, what): (ActionKind, &str),
    waits: Duration,
) -> ActRequest {
    let now_us = crate::monotonic_us();
    let waits_us = u64::try_from(waits.as_micros()).unwrap_or(u64::MAX);
    ActRequest {
        id: id.to_owned(),
        at_us: now_us.max(1),
        cause: None,
        asked_by: None,
        from,
        action: StepAction {
            kind,
            what: what.to_owned(),
            answers: None,
            args: std::collections::BTreeMap::from([
                (ActRequest::SOURCE.to_owned(), json!(source)),
                (
                    ActRequest::BEGINS_BY.to_owned(),
                    json!(now_us.saturating_add(waits_us)),
                ),
            ]),
        },
        when: None,
        forgot_us: None,
        drawn: None,
        work: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
        withheld: None,
    }
}

/// `words`, all of them, as the talk `id`.
fn whole(id: &str, words: &str) -> TalkPiece {
    TalkPiece {
        talk: id.to_owned(),
        n: 1,
        text: words.to_owned(),
        marks: Vec::new(),
        ended: Some(AnswerEnd::Whole),
        why: None,
        back_at: None,
        withheld: None,
    }
}

/// `request` asked by the program `asker`: why `pai-act` or the voice doesn't take it, if they don't.
fn sent(
    bus: &Bus,
    asker: &str,
    request: &ActRequest,
    within: Duration,
) -> io::Result<Result<(), String>> {
    let bad = |invalid: pai_msgs::Invalid| io::Error::new(io::ErrorKind::InvalidInput, invalid.0);
    request.check().map_err(bad)?;
    let mut act = Client::new_private(bus, ActAskReply::SERVICE, ActAskReply::STEM, asker)?;
    let answer = act.call(&request.id, &json!(request), within)?;
    let answer: ActAskReply = serde_json::from_value(answer)?;
    Ok(match answer.turn.as_str() {
        "refused" => Err(answer.why.unwrap_or_default()),
        _ => Ok(()),
    })
}

/// How an ask ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ended {
    /// Whether any of it sounded.
    pub begun: bool,
    pub outcome: &'static str,
    pub why: Option<String>,
}

impl Ended {
    /// It wasn't over yet as the asker stopped waiting.
    pub const NOT_YET: &str = "not_over";
    pub const SPOKEN: &str = "spoken";

    fn of(begun: bool, outcome: &'static str, why: Option<String>) -> Self {
        Self {
            begun,
            outcome,
            why,
        }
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

impl Line<'_> {
    fn asked(&self, id: &str) -> ActRequest {
        let whose = (ActFrom::Part, format!("part:{}", self.part));
        let mut request = asked(id, whose, (ActionKind::Talk, "say"), self.waits);
        let args = &mut request.action.args;
        if self.first {
            args.insert(ActRequest::PRIORITY.to_owned(), json!(Priority::Safety));
        }
        match self.says {
            Says::Words(words) => request.piece = Some(whole(id, words)),
            Says::Recording(file) => {
                args.insert(ActRequest::FILE.to_owned(), json!(file));
            }
        }
        request
    }
}

/// `line`, asked by the program `asker`, and its end. Whoever stops waiting at `until` ends nothing: what was taken is
/// said all the same. An error: nobody is known to have it.
pub fn ask(bus: &Bus, asker: &str, line: &Line, until: Instant) -> io::Result<Ended> {
    let id = crate::actions_call::call_id(asker);
    said(bus, asker, &line.asked(&id), until, &|| false)
}

/// A program's `line`, asked by the program `asker`, and its end. Once `left` says that whoever asked is gone, it is
/// taken back.
pub fn ask_for_a_program(
    bus: &Bus,
    asker: &str,
    line: &ProgramsLine,
    until: Instant,
    left: &dyn Fn() -> bool,
) -> io::Result<Ended> {
    let id = crate::actions_call::call_id(asker);
    let whose = (ActFrom::Program, format!("program:{}", line.program));
    let request = ActRequest {
        piece: Some(whole(&id, line.words)),
        ..asked(&id, whose, (ActionKind::Talk, "say"), line.waits)
    };
    said(bus, asker, &request, until, left)
}

fn said(
    bus: &Bus,
    asker: &str,
    request: &ActRequest,
    until: Instant,
    left: &dyn Fn() -> bool,
) -> io::Result<Ended> {
    // Both are read from before the ask: neither can come unheard.
    let mut ends = bus.subscribe_typed(RobotOutcome::TOPIC, asker, RobotOutcome::TYPE)?;
    let mut goes = bus.subscribe_typed(ActProgress::TOPIC, asker, ActProgress::TYPE)?;
    let id = &request.id;
    let within = ANSWERS_WITHIN.min(until.saturating_duration_since(Instant::now()));
    if within.is_zero() {
        return Ok(Ended::of(false, "expired", None));
    }
    if let Err(why) = sent(bus, asker, request, within)? {
        return Ok(Ended::of(false, "refused", Some(why)));
    }
    let mut begun = false;
    loop {
        // Its end is looked at first: a start told before it is read below all the same.
        let end = ends
            .recv(LOOK)?
            .and_then(|end| end.parse::<RobotOutcome>().ok());
        while let Some(told) = goes.recv(Duration::ZERO)? {
            begun |= (told.parse::<ActProgress>())
                .is_ok_and(|told| told.id == *id && told.status == ActStatus::Started);
        }
        if let Some(end) = end.filter(|end| end.ask == *id) {
            return Ok(match (end.outcome, end.why.as_deref()) {
                (Went::Did, _) => Ended::of(true, Ended::SPOKEN, None),
                (Went::Cut, _) => Ended::of(true, "dropped", end.why),
                (_, Some("late" | "expired")) => Ended::of(begun, "expired", None),
                _ => Ended::of(begun, "dropped", end.why),
            });
        }
        if left() {
            let whose = (
                request.from,
                request.source().unwrap_or_default().to_owned(),
            );
            let back = crate::actions_call::call_id(asker);
            let back = asked(&back, whose, (ActionKind::Withdraw, id), Duration::ZERO);
            let _ = sent(bus, asker, &back, ANSWERS_WITHIN)?;
            return Ok(Ended::of(begun, "dropped", Some("withdrawn".to_owned())));
        }
        if Instant::now() >= until {
            return Ok(Ended::of(begun, Ended::NOT_YET, None));
        }
    }
}

/// [`ask`] by one that doesn't wait to hear how it goes: whether it is taken, or why not.
pub fn leave(bus: &Bus, asker: &str, line: &Line) -> io::Result<Result<(), String>> {
    let id = crate::actions_call::call_id(asker);
    sent(bus, asker, &line.asked(&id), ANSWERS_WITHIN)
}

/// For tests of the programs that ask: a `pai-act` on `bus`, each ask as from `unit`, that has it said, or ends it as
/// `answer` makes of it: `spoken`, or the reason why nothing was said, or `refused:<why>`, or `held` until it is taken
/// back.
#[cfg(any(test, feature = "test-seam"))]
pub fn fake_act(
    bus: &Bus,
    unit: &'static str,
    mut answer: impl FnMut(&ActRequest) -> &'static str + Send + 'static,
) -> std::sync::mpsc::Receiver<ActRequest> {
    use pai_bus::service::{Caller, Server, Writer};
    /// No test lasts longer.
    const SERVES_FOR: Duration = Duration::from_secs(60);
    const NEXT_WITHIN: Duration = Duration::from_millis(5);
    let caller = Caller {
        pid: 1,
        uid: 0,
        unit: Some(unit.to_owned()),
    };
    let (service, stem, allowed) = (
        ActAskReply::SERVICE,
        ActAskReply::STEM,
        [Writer::new(unit, "root")],
    );
    let mut server = Server::bind_private_for_test(bus, service, stem, "act", &allowed, caller)
        .expect("a test's pai-act");
    let (tell, asked) = std::sync::mpsc::channel();
    let over = Instant::now() + SERVES_FOR;
    let declared = RobotOutcome::declaration();
    let mut ends = bus
        .publisher_declared(RobotOutcome::TOPIC, &declared, "speak")
        .expect("ends");
    let mut end = move |ask: &str, how: &str| {
        let now_us = crate::monotonic_us();
        let (outcome, why) = match how {
            Ended::SPOKEN => ("did", None),
            why => ("dropped", Some(why)),
        };
        let end = json!({"ask": ask, "cause": null, "who": "voice", "what": "say", "outcome": outcome,
            "why": why, "at_us": now_us, "took_ms": 1});
        let _ = ends.publish_json(now_us, &end);
    };
    std::thread::spawn(move || {
        while Instant::now() < over {
            let Ok(Some(mut call)) = server.recv(NEXT_WITHIN) else {
                continue;
            };
            let ask: ActRequest = serde_json::from_value(call.body.take()).expect("an ask");
            ask.check().expect("a right ask");
            assert!(ActAskReply::may_ask(Some(unit), ask.from), "{unit}");
            let back = ask.action.kind == ActionKind::Withdraw;
            let how = if back { "withdrawn" } else { answer(&ask) };
            let refused = how.strip_prefix("refused:");
            let turn = if refused.is_some() {
                "refused"
            } else {
                "given"
            };
            let reply = ActAskReply {
                turn: turn.to_owned(),
                why: refused.map(str::to_owned),
                ..ActAskReply::default()
            };
            let _ = server.reply(call, Ok(json!(reply)));
            if refused.is_none() && how != "held" {
                end(if back { &ask.action.what } else { &ask.id }, how);
            }
            if !back {
                let _ = tell.send(ask);
            }
        }
    });
    asked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parts_line_is_asked_of_pai_act_and_its_end_is_told() {
        let root = std::path::PathBuf::from(format!("/tmp/spk-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let line = |says, first| Line {
            part: "wifi",
            says,
            waits: Duration::from_secs(9),
            first,
        };
        let words = line(Says::Words("Hi."), true);
        let asks = |line: &Line| ask(&bus, "setup", line, Instant::now() + Duration::from_secs(5));
        let soon = Instant::now() + Duration::from_secs(2);
        assert!(ask(&bus, "setup", &words, soon).is_err(), "nobody is there");
        let mut ends = [
            "spoken",
            "late",
            "refused:busy",
            "user_interrupted",
            "spoken",
        ]
        .into_iter();
        let asked = fake_act(&bus, "pai-setup-wifi@.service", move |_| {
            ends.next().unwrap()
        });
        assert_eq!(asks(&words).unwrap(), Ended::of(true, "spoken", None));
        let said = asked.recv().unwrap();
        assert_eq!(said.source(), Some("part:wifi"));
        assert_eq!(said.piece.as_ref().unwrap().text, "Hi.");
        assert!(said.goes_first());
        let recording = line(Says::Recording(Path::new("/notices/lost.wav")), false);
        assert_eq!(asks(&recording).unwrap(), Ended::of(false, "expired", None));
        let played = asked.recv().unwrap();
        assert_eq!(
            (played.file(), played.goes_first()),
            (Some("/notices/lost.wav"), false)
        );
        assert_eq!(asks(&words).unwrap().to_string(), "refused (busy)");
        assert_eq!(
            asks(&words).unwrap().to_string(),
            "dropped (user_interrupted)"
        );
        assert_eq!(leave(&bus, "setup", &words).unwrap(), Ok(()));
        let _ = std::fs::remove_dir_all(root);
    }
}
