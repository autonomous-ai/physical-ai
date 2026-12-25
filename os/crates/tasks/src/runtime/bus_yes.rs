//! The person's yes, checked here for the action layer (Reviewer 4's and Reviewer 1's HOLD on
//! #12545). `pai-act` carries the stream's actions, and `pai-thought` steps nonstop on everything
//! it hears and sees, so its model could confirm work in a step where nobody said yes. A confirm
//! from `pai-act.service` therefore starts work only when its `cause` is a person's line that:
//!
//! - is not the line the offer was prepared on (`same_line`), as the mind's `SAME_LINE`;
//! - `pai-call` said was for the lamp on `call/verdict`, its one writer, and that *began* after
//!   the offer was prepared (`not_called`): a verdict comes late by design (`waited_ms`, up to
//!   the stream's `for me:`), so the line the person asked on, called after the offer it led to,
//!   is no yes to it (Reviewer 1's and Reviewer 4's HOLD);
//! - came within [`crate::engine::CONFIRM_MS`] of the offer (`lapsed`), as the mind's `LAPSED`;
//!
//! and the offer is one `pai-act` prepared here (`not_offered`), and the confirm names a line
//! at all (`no_yes`). The voice keeps its own check, as before.
//!
//! A good yes doesn't use the offer up by itself: the owner can still refuse the confirm before
//! anything began (the store moved, `conflict`), and a later yes must then work. The offer is spent
//! once the owner took the confirm, or may have ([`Yeses::spent`]).
use super::*;
use pai_bus::{Subscriber, Writer};
use pai_msgs::{CallKind, CallVerdict};

/// The bus name the verdicts are read under.
const NAME: &str = "tasks";
/// The lines called for the lamp, newest kept.
const CALLED_MOST: usize = 32;
/// The action layer's offers kept, newest kept.
const OFFERS_MOST: usize = 16;
/// An offer counts this long, as the owner holds a prepared task.
const OFFER_FOR: Duration = Duration::from_millis(crate::engine::CONFIRM_MS);

/// A prepared offer of the action layer's: the line it was prepared on, and when.
#[derive(Clone, Debug)]
pub(super) struct Offer {
    pub(super) cause: Option<String>,
    pub(super) at: Instant,
}

pub(super) struct Yeses {
    verdicts: Option<Subscriber>,
    called: VecDeque<(String, Instant)>,
    offers: BTreeMap<u64, Offer>,
    /// The sign-in whose question the action layer was given, and when.
    sign_in: Option<(u64, Offer)>,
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

/// Why a confirm from the action layer is refused, or `None` when its yes stands.
pub(super) fn refusal(
    offer: Option<&Offer>,
    cause: Option<&str>,
    called: &VecDeque<(String, Instant)>,
    now: Instant,
) -> Option<&'static str> {
    let Some(offer) = offer else {
        return Some("not_offered");
    };
    let Some(line) = cause.filter(|line| !line.is_empty()) else {
        return Some("no_yes");
    };
    if offer.cause.as_deref() == Some(line) {
        return Some("same_line");
    }
    if now.saturating_duration_since(offer.at) > OFFER_FOR {
        return Some("lapsed");
    }
    if !called
        .iter()
        .any(|(called, began)| called == line && *began > offer.at)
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
            offers: BTreeMap::new(),
            sign_in: None,
        }
    }

    #[cfg(test)]
    pub(super) fn none() -> Self {
        Self {
            verdicts: None,
            called: VecDeque::new(),
            offers: BTreeMap::new(),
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
            // and one with no line names nothing a confirm could (Reviewer 4's HOLD).
            if let Ok(verdict) = message.parse::<CallVerdict>()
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

    /// An offer the action layer prepared, by its task id, with the line it was prepared on.
    pub(super) fn prepared(&mut self, id: u64, cause: Option<String>, at: Instant) {
        self.offers
            .retain(|_, offer| at.saturating_duration_since(offer.at) <= OFFER_FOR);
        if self.offers.len() == OFFERS_MOST
            && let Some(oldest) = self
                .offers
                .iter()
                .min_by_key(|(_, o)| o.at)
                .map(|(id, _)| *id)
        {
            self.offers.remove(&oldest);
        }
        self.offers.insert(id, Offer { cause, at });
    }

    /// The action layer's confirm of `id` on `cause`: refused with a code, or good for the owner.
    pub(super) fn confirm(
        &self,
        id: u64,
        cause: Option<&str>,
        now: Instant,
    ) -> Result<(), &'static str> {
        refusal(self.offers.get(&id), cause, &self.called, now).map_or(Ok(()), Err)
    }

    /// The action layer was given sign-in `id`'s question ("Sign in as …?"). Read again while an answer
    /// to it still counts, it is the same question.
    pub(super) fn asking(&mut self, id: u64, at: Instant) {
        let stands = self.sign_in.as_ref().is_some_and(|(asked, offer)| {
            *asked == id && at.saturating_duration_since(offer.at) <= OFFER_FOR
        });
        if !stands {
            self.sign_in = Some((id, Offer { cause: None, at }));
        }
    }

    /// The answer in line `cause` to sign-in `id`'s question: checked as the yes to an offer is.
    pub(super) fn sign_in(
        &self,
        id: u64,
        cause: Option<&str>,
        now: Instant,
    ) -> Result<(), &'static str> {
        let asked = self.sign_in.as_ref().filter(|(asked, _)| *asked == id);
        refusal(asked.map(|(_, offer)| offer), cause, &self.called, now).map_or(Ok(()), Err)
    }

    /// The owner took the confirm of `id`, or may have: no later yes starts it again.
    pub(super) fn spent(&mut self, id: u64) {
        self.offers.remove(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_yes_is_a_new_line_called_for_the_lamp_in_time() {
        let t0 = Instant::now();
        let mut yeses = Yeses::none();
        // Only an offer the action layer prepared here.
        assert_eq!(yeses.confirm(4, Some("line-8"), t0), Err("not_offered"));
        yeses.prepared(4, Some("line-7".into()), t0);
        // A confirm that names no line: nobody said yes.
        assert_eq!(yeses.confirm(4, None, t0), Err("no_yes"));
        // The offer's own line is no yes to it.
        yeses.called("line-7".into(), true, t0);
        assert_eq!(yeses.confirm(4, Some("line-7"), t0), Err("same_line"));
        // A line pai-call didn't call for the lamp: a TV, a colleague.
        let t1 = t0 + Duration::from_secs(3);
        yeses.called("line-8".into(), false, t1);
        assert_eq!(yeses.confirm(4, Some("line-8"), t1), Err("not_called"));
        // A line called before the offer was prepared is no yes to it.
        let mut early = Yeses::none();
        early.called("line-6".into(), true, t0);
        early.prepared(5, Some("line-5".into()), t0 + Duration::from_secs(1));
        assert_eq!(early.confirm(5, Some("line-6"), t1), Err("not_called"));
        // Nor is one begun at the offer's very instant.
        let mut same = Yeses::none();
        same.prepared(6, None, t0);
        same.called("line-6".into(), true, t0);
        assert_eq!(same.confirm(6, Some("line-6"), t1), Err("not_called"));
        // Too late.
        yeses.called("line-9".into(), true, t1);
        let late = t0 + OFFER_FOR + Duration::from_secs(1);
        assert_eq!(yeses.confirm(4, Some("line-9"), late), Err("lapsed"));
        // A new line, called for the lamp, in time: good until the owner took it.
        assert_eq!(yeses.confirm(4, Some("line-9"), t1), Ok(()));
        assert_eq!(yeses.confirm(4, Some("line-9"), t1), Ok(()));
        yeses.spent(4);
        assert_eq!(yeses.confirm(4, Some("line-9"), t1), Err("not_offered"));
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
        // Another sign-in's question isn't this one's, and work offered is none.
        assert_eq!(
            yeses.sign_in(8, Some("line-3"), after(4)),
            Err("not_offered")
        );
        assert_eq!(
            yeses.confirm(7, Some("line-3"), after(4)),
            Err("not_offered")
        );
        // Read again meanwhile: the yes said since the first time still counts.
        yeses.asking(7, after(4));
        assert_eq!(yeses.sign_in(7, Some("line-3"), after(5)), Ok(()));
        // Nobody answered in time: the question asked again takes a new line.
        let late = t0 + OFFER_FOR + Duration::from_secs(10);
        assert_eq!(yeses.sign_in(7, Some("line-3"), late), Err("lapsed"));
        yeses.asking(7, late);
        assert_eq!(yeses.sign_in(7, Some("line-3"), late), Err("not_called"));
    }
}

#[cfg(test)]
mod late {
    use super::*;
    use pai_msgs::{Called, CalledWhy};

    /// The person's request, line 7, leads to the offer, and pai-call's verdict on line 7 comes
    /// after the prepare (it waits for the stream's `for me:`). Read late, it is stamped by when
    /// line 7 began, so it is no yes to the offer it led to; a line begun after the offer is.
    #[test]
    fn the_offers_own_line_called_late_is_no_yes() {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut yeses = Yeses::bind(&bus);
        let mut verdicts = bus
            .publisher_declared(CallVerdict::TOPIC, &CallVerdict::declaration(), "call")
            .unwrap();
        // Line 7 began 2 s ago; the offer was prepared from it 1 s ago, its cause the step.
        yeses.prepared(
            4,
            Some("s-1".into()),
            Instant::now() - Duration::from_secs(1),
        );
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
            unsure: false,
            settled: false,
            over: Vec::new(),
            stop_sound: false,
            ended_us: None,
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
        // The yes, line 8, begun just now and called at once.
        verdicts.publish_json(2, &verdict("line-8", 0)).unwrap();
        let end = Instant::now() + Duration::from_secs(3);
        while yeses.called.len() < 2 && Instant::now() < end {
            yeses.read();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(yeses.called.len(), 2);
        assert_eq!(
            yeses.confirm(4, Some("line-7"), Instant::now()),
            Err("not_called")
        );
        for stop in ["line-9", "line-10"] {
            assert_eq!(
                yeses.confirm(4, Some(stop), Instant::now()),
                Err("not_called")
            );
        }
        assert_eq!(yeses.confirm(4, Some(""), Instant::now()), Err("no_yes"));
        assert_eq!(yeses.confirm(4, Some("line-8"), Instant::now()), Ok(()));
    }
}
