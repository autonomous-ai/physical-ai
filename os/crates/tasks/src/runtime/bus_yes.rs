//! A person's yes, checked here for the action layer (Reviewer 4's and Reviewer 1's HOLD on
//! #12545).
//!
//! Work it starts names the person's line that asked for it: the asking is the yes ([`asked`]).
//! `pai-act` takes work from the talk alone, for a person's line (`ActRequest::check`), and the talk
//! is given only lines `pai-call` said were for the lamp.
//!
//! Signing their computer in asks them something ("Sign in as …?"), so its answer is a later line:
//!
//! - one `pai-call` said was for the lamp on `call/verdict`, its one writer, and that *began* after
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
/// The lines called for the lamp, newest kept.
const CALLED_MOST: usize = 32;
/// A question waits this long for its answer.
const ASKED_FOR: Duration = Duration::from_millis(crate::engine::CONFIRM_MS);

/// The yes to work the action layer starts: the line that asked for it, which it names.
pub(super) fn asked(cause: Option<&str>) -> Result<(), &'static str> {
    cause
        .filter(|line| !line.is_empty())
        .map_or(Err("no_yes"), |_| Ok(()))
}

pub(super) struct Yeses {
    verdicts: Option<Subscriber>,
    called: VecDeque<(String, Instant)>,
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

/// Whether a verdict can be a yes: a line called for the lamp as a start (or with no kind, as
/// before `kind`), never a stop or a pause, and never one with no line.
pub(super) fn is_a_yes(verdict: &CallVerdict) -> bool {
    verdict.called.open
        && !verdict.line.is_empty()
        && matches!(verdict.kind, None | Some(CallKind::Start))
}

/// Why a line is no answer to a question put at `at`, or `None` when it is one.
fn refusal(
    at: Option<Instant>,
    cause: Option<&str>,
    called: &VecDeque<(String, Instant)>,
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
        .any(|(called, began)| called == line && *began > at)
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

    /// The verdicts since the last look: each line called for the lamp, and when it began, the
    /// verdict's own wait (`waited_ms`, from the line's start) before it was read.
    pub(super) fn read(&mut self) {
        let Some(mut verdicts) = self.verdicts.take() else {
            return;
        };
        while let Ok(Some(message)) = verdicts.recv(Duration::ZERO) {
            // Only a start is a yes: a person's "stop" or "wait" is a call too (contract 0.56),
            // and one with no line names nothing an answer could (Reviewer 4's HOLD).
            // One said again for the line's second reading is no news of when it was said.
            if let Ok(verdict) = message.parse::<CallVerdict>()
                && verdict.again.is_none()
                && is_a_yes(&verdict)
            {
                let now = Instant::now();
                let waited = Duration::from_millis(u64::from(verdict.waited_ms));
                let began = now.checked_sub(waited).unwrap_or(now);
                self.called(verdict.line, verdict.called.open, began);
            }
        }
        self.verdicts = Some(verdicts);
    }

    /// A line called for the lamp (`open`), with when it began.
    pub(super) fn called(&mut self, line: String, open: bool, began: Instant) {
        if !open {
            return;
        }
        // Its settled verdict says again what an early one said (contract 0.114).
        self.called.retain(|(other, _)| *other != line);
        if self.called.len() == CALLED_MOST {
            self.called.pop_front();
        }
        self.called.push_back((line, began));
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

    /// Work names the line that asked for it, and one that names none is nobody's.
    #[test]
    fn the_line_that_asked_is_the_yes() {
        assert_eq!(asked(Some("line-7")), Ok(()));
        assert_eq!(asked(Some("")), Err("no_yes"));
        assert_eq!(asked(None), Err("no_yes"));
    }

    /// "Sign in as …?" is answered by a line called for the lamp that began after the question was given.
    #[test]
    fn a_sign_ins_answer_is_a_line_begun_after_its_question() {
        let t0 = Instant::now();
        let after = |s| t0 + Duration::from_secs(s);
        let mut yeses = Yeses::none();
        yeses.called("line-1".into(), true, t0);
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
        yeses.called("line-3".into(), true, after(3));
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
            settled: false,
            over: Vec::new(),
            stop_sound: false,
            ended_us: None,
            name_confirmed: false,
            again: None,
        };
        verdicts.publish_json(1, &verdict("line-7", 2_000)).unwrap();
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
        while yeses.called.len() < 2 && Instant::now() < end {
            yeses.read();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(yeses.called.len(), 2);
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
