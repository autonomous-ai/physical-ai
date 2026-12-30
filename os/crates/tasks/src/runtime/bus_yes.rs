//! A person's yes, checked here for the action layer (Reviewer 4's and Reviewer 1's HOLD on
//! #12545).
//!
//! Work needs none beside its asking (`TasksRequest::check`). Signing their computer in asks them
//! something ("Sign in as …?"), so its answer is a later line:
//!
//! - one `pai-mind` settled as for the lamp on `call/verdict`, its one writer, and that *began* after
//!   the question was given (`not_called`): a verdict comes late by design (`waited_ms`, up to the
//!   stream's `for me:`), so a line begun before the question is no answer to it;
//! - within [`crate::engine::CONFIRM_MS`] of it (`lapsed`);
//! - to that sign-in's question (`not_offered`), and named at all (`no_yes`).
//!
//! The voice keeps its own check, as before.
use super::*;
use pai_bus::{Subscriber, Writer};
use pai_msgs::{CallKind, CallVerdict};

/// The bus name the verdicts are read under.
const NAME: &str = "tasks";
/// How many lines keep their settled verdict.
const CALLED_MOST: usize = 32;
/// A question waits this long for its answer.
const ASKED_FOR: Duration = Duration::from_millis(crate::engine::CONFIRM_MS);

/// Keep a no as well so an older delivery cannot turn it back into a yes.
struct Verdict {
    line: String,
    at_us: u64,
    yes: Option<Instant>,
}

pub(super) struct Yeses {
    verdicts: Option<Subscriber>,
    called: VecDeque<Verdict>,
    /// The sign-in whose question the action layer was given, and when.
    sign_in: Option<(u64, Instant)>,
}

#[cfg(all(target_os = "linux", not(test)))]
pub(super) fn subscribe(
    bus: &Bus,
    topic: &str,
    name: &str,
    kind: &str,
    writers: &'static [Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_from(topic, name, kind, writers)
}

/// Off Linux the kernel names no sender, so a writer list would take nothing on a developer's
/// machine: read typed, as `pai-memory` reads the steps there. A lamp is Linux. A test on Linux is
/// no `pai-call.service`, so it is read typed there too, as `pai-mind` reads this topic.
#[cfg(not(all(target_os = "linux", not(test))))]
pub(super) fn subscribe(
    bus: &Bus,
    topic: &str,
    name: &str,
    kind: &str,
    _writers: &'static [Writer],
) -> io::Result<Subscriber> {
    bus.subscribe_typed(topic, name, kind)
}

/// Whether a verdict can be a yes: a line settled as called for the lamp (contract 0.114) as a start (or
/// with no kind, as before `kind`), never a stop or a pause, and never one with no line. An early one
/// goes by the sound alone, and may be somebody else's words: `pai-mind` answers no line before it is
/// settled, so none has to be taken sooner.
pub(super) fn is_a_yes(verdict: &CallVerdict) -> bool {
    verdict.settled
        && verdict.called.open
        && !verdict.line.is_empty()
        && matches!(verdict.kind, None | Some(CallKind::Start))
}

/// Why a line is no answer to a question put at `at`, or `None` when it is one.
fn refusal(
    at: Option<Instant>,
    cause: Option<&str>,
    called: &VecDeque<Verdict>,
    now: Instant,
) -> Option<&'static str> {
    let Some(at) = at else {
        return Some("not_offered");
    };
    let Some(line) = cause.filter(|line| !line.is_empty()) else {
        return Some("no_yes");
    };
    if now.saturating_duration_since(at) > ASKED_FOR {
        return Some("lapsed");
    }
    if !called
        .iter()
        .any(|v| v.line == line && v.yes.is_some_and(|began| began > at))
    {
        return Some("not_called");
    }
    None
}

impl Yeses {
    pub(super) fn bind(bus: &Bus) -> Self {
        Self {
            verdicts: subscribe(
                bus,
                CallVerdict::TOPIC,
                NAME,
                CallVerdict::TYPE,
                CallVerdict::WRITERS,
            )
            .inspect_err(|error| eprintln!("pai-tasks: call/verdict: {error}"))
            .ok(),
            called: VecDeque::new(),
            sign_in: None,
        }
    }

    #[cfg(test)]
    pub(super) fn none() -> Self {
        Self {
            verdicts: None,
            called: VecDeque::new(),
            sign_in: None,
        }
    }

    /// Keep the settled verdict on each line. A yes dates from the start of the
    /// line, the verdict's own wait (`waited_ms`) before it was read.
    pub(super) fn read(&mut self) {
        let Some(mut verdicts) = self.verdicts.take() else {
            return;
        };
        while let Ok(Some(message)) = verdicts.recv(Duration::ZERO) {
            // An early call can be taken back when the words arrive (0.114).
            // A second reading's acknowledgement is no new answer (0.265).
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.settled
                && verdict.again.is_none()
            {
                let yes = is_a_yes(&verdict).then(|| {
                    let now = Instant::now();
                    let waited = Duration::from_millis(u64::from(verdict.waited_ms));
                    now.checked_sub(waited).unwrap_or(now)
                });
                self.called(verdict.line, verdict.at_us, yes);
            }
        }
        self.verdicts = Some(verdicts);
    }

    fn called(&mut self, line: String, at_us: u64, yes: Option<Instant>) {
        if let Some(kept) = self.called.iter_mut().find(|v| v.line == line) {
            if at_us > kept.at_us {
                kept.at_us = at_us;
                kept.yes = yes;
            }
            return;
        }
        if self.called.len() == CALLED_MOST {
            self.called.pop_front();
        }
        self.called.push_back(Verdict { line, at_us, yes });
    }

    /// The action layer was given sign-in `id`'s question ("Sign in as …?"). Read again while an answer
    /// to it still counts, it is the same question.
    pub(super) fn asking(&mut self, id: u64, at: Instant) {
        let stands = self.sign_in.as_ref().is_some_and(|(asked, since)| {
            *asked == id && at.saturating_duration_since(*since) <= ASKED_FOR
        });
        if !stands {
            self.sign_in = Some((id, at));
        }
    }

    /// The answer in line `cause` to sign-in `id`'s question.
    pub(super) fn sign_in(
        &self,
        id: u64,
        cause: Option<&str>,
        now: Instant,
    ) -> Result<(), &'static str> {
        let asked = self.sign_in.as_ref().filter(|(asked, _)| *asked == id);
        refusal(asked.map(|(_, at)| *at), cause, &self.called, now).map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// "Sign in as …?" is answered by a line called for the lamp that began after the question was given.
    #[test]
    fn a_sign_ins_answer_is_a_line_begun_after_its_question() {
        let t0 = Instant::now();
        let after = |s| t0 + Duration::from_secs(s);
        let mut yeses = Yeses::none();
        yeses.called("line-1".into(), 1, Some(t0));
        assert_eq!(yeses.sign_in(7, Some("line-1"), t0), Err("not_offered"));
        yeses.asking(7, after(1));
        assert_eq!(yeses.sign_in(7, None, after(2)), Err("no_yes"));
        // Said before the question; not said to the lamp.
        assert_eq!(
            yeses.sign_in(7, Some("line-1"), after(2)),
            Err("not_called")
        );
        assert_eq!(
            yeses.sign_in(7, Some("line-2"), after(2)),
            Err("not_called")
        );
        yeses.called("line-3".into(), 3, Some(after(3)));
        // Another sign-in's question isn't this one's.
        assert_eq!(
            yeses.sign_in(8, Some("line-3"), after(4)),
            Err("not_offered")
        );
        // Read again meanwhile: the yes said since the first time still counts.
        yeses.asking(7, after(4));
        assert_eq!(yeses.sign_in(7, Some("line-3"), after(5)), Ok(()));
        // Nobody answered in time: the question asked again takes a new line.
        let late = t0 + ASKED_FOR + Duration::from_secs(10);
        assert_eq!(yeses.sign_in(7, Some("line-3"), late), Err("lapsed"));
        yeses.asking(7, late);
        assert_eq!(yeses.sign_in(7, Some("line-3"), late), Err("not_called"));
    }
}

#[cfg(test)]
mod late {
    use super::*;
    use pai_msgs::{Called, CalledWhy};

    /// A settled no supersedes an early call, even if its older message arrives last.
    #[test]
    fn a_call_taken_back_is_no_yes_in_either_order() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut yeses = Yeses::bind(&bus);
        let mut calls = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        yeses.asking(7, Instant::now() - Duration::from_secs(1));
        let mut send = |line: &str, open: bool, settled: bool, at: u64| {
            let verdict = json!({"line": line, "at_us": at, "waited_ms": 0,
                "called":{"open":open, "why":open.then_some("name")}, "settled":settled});
            calls.publish_json(at, &verdict).unwrap();
        };
        send("early", true, false, 1);
        send("withdrawn", true, false, 1);
        send("withdrawn", false, true, 2);
        send("reversed", false, true, 2);
        send("reversed", true, false, 1);
        send("corrected", true, true, 1);
        send("corrected", false, true, 2);
        send("older", false, true, 2);
        send("older", true, true, 1);
        send("other", true, true, 3);
        let until = Instant::now() + Duration::from_secs(3);
        loop {
            yeses.read();
            if yeses.sign_in(7, Some("other"), Instant::now()).is_ok() {
                break;
            }
            assert!(Instant::now() < until);
            std::thread::yield_now();
        }
        for line in ["early", "withdrawn", "reversed", "corrected", "older"] {
            assert_eq!(
                yeses.sign_in(7, Some(line), Instant::now()),
                Err("not_called"),
                "{line}"
            );
        }
    }

    /// Line 7 leads to the question, and pai-call's verdict on line 7 comes after it (it waits for the
    /// stream's `for me:`). Read late, it is stamped by when line 7 began, so it is no answer; a line
    /// begun after the question is.
    #[test]
    fn a_line_begun_before_the_question_and_called_late_is_no_answer() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut yeses = Yeses::bind(&bus);
        let mut verdicts = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        // Line 7 began 2 s ago; the question was given 1 s ago.
        yeses.asking(4, Instant::now() - Duration::from_secs(1));
        let verdict = |line: &str, waited_ms: u32| CallVerdict {
            line: line.into(),
            called: Called {
                open: true,
                why: Some(CalledWhy::Name),
            },
            score: None,
            waited_ms,
            at_us: 1,
            kind: None,
            settled: true,
            over: Vec::new(),
            stop_sound: false,
            ended_us: None,
            said_to: None,
            name_confirmed: false,
            seems_for_it: false,
            name_read: false,
            again: None,
            care: false,
        };
        verdicts.publish_json(1, &verdict("line-7", 2_000)).unwrap();
        // Early, a line is no yes yet, and settled as somebody else's words it is none at all.
        for (n, settled, open) in [(6, false, true), (7, true, false)] {
            let mut other = verdict("line-11", 0);
            other.settled = settled;
            other.called.open = open;
            verdicts.publish_json(n, &other).unwrap();
            yeses.read();
            let answered = yeses.sign_in(4, Some("line-11"), Instant::now());
            assert_eq!(answered, Err("not_called"), "settled: {settled}");
        }
        // A "stop" and a "wait" on later lines, and a lineless stop: none is a yes.
        for (n, line, kind) in [
            (3, "line-9", CallKind::Stop),
            (4, "line-10", CallKind::Pause),
            (5, "", CallKind::Stop),
        ] {
            let mut stop = verdict(line, 0);
            stop.kind = Some(kind);
            verdicts.publish_json(n, &stop).unwrap();
        }
        // Line 7 was read again, and its verdict says so 2 s later: it began no later for that.
        let mut had = verdict("line-7", 0);
        (had.settled, had.again) = (true, Some(pai_msgs::AgainHad::Had));
        verdicts.publish_json(6, &had).unwrap();
        // The yes, line 8, begun just now and called at once.
        verdicts.publish_json(2, &verdict("line-8", 0)).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        while yeses.sign_in(4, Some("line-8"), Instant::now()).is_err() && Instant::now() < end {
            yeses.read();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            yeses.sign_in(4, Some("line-7"), Instant::now()),
            Err("not_called")
        );
        for stop in ["line-9", "line-10"] {
            assert_eq!(
                yeses.sign_in(4, Some(stop), Instant::now()),
                Err("not_called")
            );
        }
        assert_eq!(yeses.sign_in(4, Some(""), Instant::now()), Err("no_yes"));
        assert_eq!(yeses.sign_in(4, Some("line-8"), Instant::now()), Ok(()));
    }
}
