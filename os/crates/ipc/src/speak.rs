//! What a part of the lamp has to say by itself, set-up of a new Wi-Fi: a line as it is written, or a recording. It asks
//! `pai-act`, the one door to the lamp's voice, which has `pai-speak` say it once its turn comes. Its start comes on
//! `act/progress` and its end on `robot/outcome`, under the ask's own id.
use pai_bus::{Bus, Subscriber, service::Client};
use pai_msgs::{
    ActAskReply, ActFrom, ActNow, ActProgress, ActRequest, ActStatus, ActionKind, AnswerEnd,
    Priority, RobotOutcome, StepAction, TalkPiece, Went,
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

type Args = std::collections::BTreeMap<String, serde_json::Value>;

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
    /// Said in this voice (`chosen_voice`), in place of the lamp's own: somebody listens to one before they choose it.
    pub voice: Option<&'a str>,
    /// For whoever is there: with nobody there it isn't said.
    pub only_if_here: bool,
}

/// What a developer's program has to say (`voice/say`).
pub struct ProgramsLine<'a> {
    pub program: &'a str,
    pub words: &'a str,
    /// It begins within this long, or not at all.
    pub waits: Duration,
}

/// Whose an ask is, and by when it begins.
fn whose(source: String, waits: Duration) -> Args {
    let waits_us = u64::try_from(waits.as_micros()).unwrap_or(u64::MAX);
    let begins_by = crate::monotonic_us().saturating_add(waits_us);
    Args::from([
        (ActRequest::SOURCE.to_owned(), json!(source)),
        (ActRequest::BEGINS_BY.to_owned(), json!(begins_by)),
    ])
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

/// What an asker makes of its line meanwhile ([`follow`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    /// It goes on.
    Goes,
    /// It is taken back. Its end comes all the same.
    Back,
    /// How it ends isn't needed any more.
    Enough,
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
    fn asked(&self, id: &str) -> io::Result<ActRequest> {
        let mut args = whose(format!("part:{}", self.part), self.waits);
        if self.first {
            args.insert(ActRequest::PRIORITY.to_owned(), json!(Priority::Safety));
        }
        if let Some(voice) = self.voice {
            args.insert(ActRequest::VOICE.to_owned(), json!(voice));
        }
        if self.only_if_here {
            args.insert(ActRequest::ONLY_IF_HERE.to_owned(), json!(true));
        }
        let piece = match self.says {
            Says::Words(words) => Some(whole(id, words)),
            Says::Recording(file) => {
                args.insert(ActRequest::FILE.to_owned(), json!(file));
                None
            }
        };
        request(ActFrom::Part, id, (ActionKind::Talk, "say"), args, piece)
    }
}

/// Takes the ask `of` back.
fn back(bus: &Bus, asker: &str, of: &ActRequest) -> io::Result<Result<(), String>> {
    let source = of.source().unwrap_or_default();
    let args = Args::from([(ActRequest::SOURCE.to_owned(), json!(source))]);
    let id = crate::call_id::call_id(asker);
    let back = request(of.from, &id, (ActionKind::Withdraw, &of.id), args, None)?;
    asked_of_act(bus, asker, &back, ANSWERS_WITHIN)
}

fn request(
    from: ActFrom,
    id: &str,
    (kind, what): (ActionKind, &str),
    args: Args,
    piece: Option<TalkPiece>,
) -> io::Result<ActRequest> {
    let request = ActRequest {
        id: id.to_owned(),
        at_us: crate::monotonic_us().max(1),
        cause: None,
        asked_by: None,
        from,
        action: StepAction {
            kind,
            what: what.to_owned(),
            answers: None,
            args,
        },
        when: None,
        forgot_us: None,
        drawn: None,
        work: None,
        piece,
        said_us: None,
        caller: None,
        task: None,
        withheld: None,
    };
    let bad = |invalid: pai_msgs::Invalid| io::Error::new(io::ErrorKind::InvalidInput, invalid.0);
    request.check().map_err(bad)?;
    Ok(request)
}

/// Whether `pai-act` takes it, or why not.
fn asked_of_act(
    bus: &Bus,
    asker: &str,
    request: &ActRequest,
    within: Duration,
) -> io::Result<Result<(), String>> {
    let mut act = Client::new_private(bus, ActAskReply::SERVICE, ActAskReply::STEM, asker)?;
    let answer = act.call(&request.id, &json!(request), within)?;
    let answer: ActAskReply = serde_json::from_value(answer)?;
    Ok(match answer.turn.as_str() {
        "refused" => Err(answer.why.unwrap_or_default()),
        _ => Ok(()),
    })
}

/// `line`, asked by the program `asker`, and its end. Whoever stops waiting at `until` ends nothing: what was taken is
/// said all the same. An error: nobody is known to have it.
pub fn ask(bus: &Bus, asker: &str, line: &Line, until: Instant) -> io::Result<Ended> {
    follow(bus, asker, line, until, |_| Look::Goes)
}

/// [`ask`] by one that looks after its line: `look` is asked again and again what becomes of it, and is told whether it
/// has begun.
pub fn follow(
    bus: &Bus,
    asker: &str,
    line: &Line,
    until: Instant,
    look: impl FnMut(bool) -> Look,
) -> io::Result<Ended> {
    let asked = line.asked(&crate::call_id::call_id(asker))?;
    said(bus, asker, &asked, until, look)
}

/// A program's `line`, asked by the program `asker`, and its end. Once `left` says that whoever asked is gone, it is
/// taken back; one that has begun is said to its end.
pub fn ask_for_a_program(
    bus: &Bus,
    asker: &str,
    line: &ProgramsLine,
    until: Instant,
    left: &dyn Fn() -> bool,
) -> io::Result<Ended> {
    let id = crate::call_id::call_id(asker);
    let args = whose(format!("program:{}", line.program), line.waits);
    let piece = Some(whole(&id, line.words));
    let says = (ActionKind::Talk, "say");
    let asked = request(ActFrom::Program, &id, says, args, piece)?;
    said(bus, asker, &asked, until, |begun| match (left(), begun) {
        (false, _) => Look::Goes,
        (true, false) => Look::Back,
        (true, true) => Look::Enough,
    })
}

/// The `pai-act` that has the line, by its own `act/now`: one that ends, or starts anew without it, has it no longer.
/// Where none says `act/now`, nothing is known.
struct There {
    now: Subscriber,
    has_it: Option<(String, Instant)>,
}

impl There {
    fn on(bus: &Bus, asker: &str) -> io::Result<Self> {
        let mut now = bus.subscribe_typed(ActNow::TOPIC, asker, ActNow::TYPE)?;
        let kept = now.latest()?.filter(|kept| !kept.expired);
        let has_it = kept.map(|kept| (kept.header.boot, Instant::now()));
        Ok(Self { now, has_it })
    }

    /// Whether the line `id` is gone, whose ask was answered at `answered_us`.
    fn is_gone(&mut self, id: &str, answered_us: u64) -> io::Result<bool> {
        while let Some(said) = self.now.recv(Duration::ZERO)? {
            let boot = &said.header.boot;
            if (self.has_it.as_ref()).is_some_and(|(whose, _)| whose != boot) {
                // The one that answered may have started just before it: then it names the line.
                let names_it = said.parse::<ActNow>().is_ok_and(|now| {
                    let first = now.voice.now.iter();
                    first.chain(&now.voice.waiting).any(|held| held.id == id)
                });
                match names_it {
                    true => {}
                    false if said.header.at_us > answered_us => return Ok(true),
                    false => continue,
                }
            }
            self.has_it = Some((boot.clone(), Instant::now()));
        }
        Ok((self.has_it.as_ref()).is_some_and(|(_, at)| at.elapsed() > ActNow::LASTS))
    }
}

fn said(
    bus: &Bus,
    asker: &str,
    request: &ActRequest,
    until: Instant,
    mut look: impl FnMut(bool) -> Look,
) -> io::Result<Ended> {
    // Both are read from before the ask: neither can come unheard.
    let mut ends = bus.subscribe_typed(RobotOutcome::TOPIC, asker, RobotOutcome::TYPE)?;
    let mut goes = bus.subscribe_typed(ActProgress::TOPIC, asker, ActProgress::TYPE)?;
    let mut there = There::on(bus, asker)?;
    let id = request.id.as_str();
    let within = ANSWERS_WITHIN.min(until.saturating_duration_since(Instant::now()));
    if within.is_zero() {
        return Ok(Ended::of(false, "expired", None));
    }
    if let Err(why) = asked_of_act(bus, asker, request, within)? {
        return Ok(Ended::of(false, "refused", Some(why)));
    }
    let answered_us = crate::monotonic_us();
    let (mut begun, mut taken_back) = (false, false);
    loop {
        // Its end is looked at first: a start told before it is read below all the same.
        let end = ends.recv(LOOK)?;
        let no_more_ends = end.is_none();
        let end = end.and_then(|end| end.parse::<RobotOutcome>().ok());
        while let Some(told) = goes.recv(Duration::ZERO)? {
            begun |= (told.parse::<ActProgress>())
                .is_ok_and(|told| told.id == id && told.status == ActStatus::Started);
        }
        if let Some(end) = end.filter(|end| end.ask == id) {
            return Ok(match (end.outcome, end.why.as_deref()) {
                (Went::Did, _) => Ended::of(true, Ended::SPOKEN, None),
                (Went::Cut, _) => Ended::of(true, "dropped", end.why),
                (_, Some("late" | "expired")) => Ended::of(begun, "expired", None),
                _ => Ended::of(begun, "dropped", end.why),
            });
        }
        if no_more_ends && there.is_gone(id, answered_us)? {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "pai-act went away with the line",
            ));
        }
        match look(begun) {
            Look::Enough => return Ok(Ended::of(begun, Ended::NOT_YET, None)),
            Look::Back if !std::mem::replace(&mut taken_back, true) => {
                if let Err(why) = back(bus, asker, request)? {
                    eprintln!("{asker}: its line isn't taken back: {why}");
                }
            }
            Look::Goes | Look::Back => {}
        }
        if Instant::now() >= until {
            return Ok(Ended::of(begun, Ended::NOT_YET, None));
        }
    }
}

/// [`ask`] by one that doesn't wait to hear how it goes: whether it is taken, or why not.
pub fn leave(bus: &Bus, asker: &str, line: &Line) -> io::Result<Result<(), String>> {
    let asked = line.asked(&crate::call_id::call_id(asker))?;
    asked_of_act(bus, asker, &asked, ANSWERS_WITHIN)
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
            voice: None,
            only_if_here: false,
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
            "held",
            "held",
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
        // The refused one, the one cut and the one left: in the lamp's own voice.
        for _ in 0..3 {
            assert_eq!(asked.recv().unwrap().voice(), None);
        }
        // Taken back while it waits, and one whose end nobody waits for.
        let until = Instant::now() + Duration::from_secs(5);
        let in_hers = Line {
            voice: Some("Sarah"),
            only_if_here: true,
            ..line(Says::Words("Hi."), false)
        };
        let back = follow(&bus, "setup", &in_hers, until, |_| Look::Back);
        assert_eq!(back.unwrap().to_string(), "dropped (withdrawn)");
        let hers = asked.recv().unwrap();
        assert_eq!((hers.voice(), hers.only_if_here()), (Some("Sarah"), true));
        let enough = follow(&bus, "setup", &in_hers, until, |_| Look::Enough);
        assert_eq!(enough.unwrap(), Ended::of(false, Ended::NOT_YET, None));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_program_that_leaves_has_its_line_taken_back_only_before_it_begins() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let root = std::path::PathBuf::from(format!("/tmp/spp-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let asks = fake_act(&bus, "pai-bridge.service", |_| "held");
        let line = ProgramsLine {
            program: "x",
            words: "Hi.",
            waits: Duration::from_secs(9),
        };
        let until = Instant::now() + Duration::from_secs(5);
        let waited = ask_for_a_program(&bus, "bridge", &line, until, &|| true);
        assert_eq!(waited.unwrap().to_string(), "dropped (withdrawn)");
        assert_eq!(asks.recv().unwrap().source(), Some("program:x"));
        let left = AtomicBool::new(false);
        let told = ActProgress::declaration();
        let mut starts = (bus.publisher_declared(ActProgress::TOPIC, &told, "act")).unwrap();
        let begun = std::thread::scope(|scope| {
            let said = scope.spawn(|| {
                ask_for_a_program(&bus, "bridge", &line, until, &|| {
                    left.load(Ordering::Acquire)
                })
            });
            let ask = asks.recv().unwrap();
            let now_us = crate::monotonic_us();
            let what = "say".to_owned();
            let started =
                ActProgress::started((&ask.id, None), pai_msgs::Actor::Voice, what, now_us, 1);
            starts.publish_json(now_us, &json!(started)).unwrap();
            std::thread::sleep(LOOK * 10);
            left.store(true, Ordering::Release);
            said.join().unwrap()
        });
        assert_eq!(begun.unwrap(), Ended::of(true, Ended::NOT_YET, None));
        let _ = std::fs::remove_dir_all(root);
    }

    /// What the last `pai-act` said still stands as a new one takes the line: the new one has it.
    #[test]
    fn a_line_taken_by_a_pai_act_that_just_started_is_not_gone() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let root = std::path::PathBuf::from(format!("/tmp/spn-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let asks = fake_act(&bus, "pai-bridge.service", |_| "held");
        let line = ProgramsLine {
            program: "x",
            words: "Hi.",
            waits: Duration::from_secs(9),
        };
        let says = |held: Option<&str>, at_us: u64| {
            let declared = ActNow::declaration();
            let mut act = (bus.publisher_declared(ActNow::TOPIC, &declared, "act")).unwrap();
            let mut now = json!({"head": {"waiting": []}, "voice": {"waiting": []}, "skills": {"waiting": []}});
            if let Some(id) = held {
                now["voice"]["now"] = json!({"id": id, "from": "program", "since_us": at_us});
            }
            act.publish_json(at_us, &now).unwrap();
            act
        };
        drop(says(None, crate::monotonic_us()));
        let until = Instant::now() + Duration::from_secs(60);
        let left = AtomicBool::new(false);
        let waited = std::thread::scope(|scope| {
            let waits = scope.spawn(|| {
                ask_for_a_program(&bus, "bridge", &line, until, &|| {
                    left.load(Ordering::Acquire)
                })
            });
            let started_us = crate::monotonic_us();
            let ask = asks.recv().unwrap();
            std::thread::sleep(LOOK * 5);
            // Said as it started, before it took the line, and read after.
            let _anew = says(None, started_us);
            std::thread::sleep(LOOK * 5);
            let _has_it = says(Some(&ask.id), crate::monotonic_us());
            std::thread::sleep(LOOK * 5);
            assert!(!waits.is_finished(), "the new one has it");
            left.store(true, Ordering::Release);
            waits.join().unwrap()
        });
        assert_eq!(waited.unwrap().to_string(), "dropped (withdrawn)");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn who_waits_for_a_line_is_told_when_pai_act_goes_away_with_it() {
        let root = std::path::PathBuf::from(format!("/tmp/spg-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let bus = Bus::new(&root).unwrap();
        let _asks = fake_act(&bus, "pai-bridge.service", |_| "held");
        let line = ProgramsLine {
            program: "x",
            words: "Hi.",
            waits: Duration::from_secs(9),
        };
        let until = Instant::now() + Duration::from_secs(60);
        let act = || {
            bus.publisher_declared(ActNow::TOPIC, &ActNow::declaration(), "act")
                .unwrap()
        };
        let says = |act: &mut pai_bus::Publisher| {
            let idle = json!({"head": {"waiting": []}, "voice": {"waiting": []}, "skills": {"waiting": []}});
            act.publish_json(crate::monotonic_us(), &idle).unwrap();
        };
        // It starts anew, and then it only ends.
        for anew in [true, false] {
            let mut first = act();
            says(&mut first);
            let asked = Instant::now();
            let waited = std::thread::scope(|scope| {
                let waits =
                    scope.spawn(|| ask_for_a_program(&bus, "bridge", &line, until, &|| false));
                for _ in 0..4 {
                    std::thread::sleep(ActNow::EVERY / 4);
                    says(&mut first);
                }
                assert!(!waits.is_finished(), "it is there");
                drop(first);
                if anew {
                    says(&mut act());
                }
                waits.join().unwrap()
            });
            assert_eq!(waited.unwrap_err().kind(), io::ErrorKind::NotConnected);
            assert!(
                asked.elapsed() < ActNow::EVERY + ActNow::LASTS * 2,
                "{anew}"
            );
        }
        let _ = std::fs::remove_dir_all(root);
    }
}
