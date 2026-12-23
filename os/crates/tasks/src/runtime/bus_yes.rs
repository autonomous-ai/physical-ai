//! The person's yes, checked here for the action layer (Reviewer 4's and Reviewer 1's HOLD on
//! #12545). `pai-act` carries the stream's actions, and `pai-thought` steps nonstop on everything
//! it hears and sees, so its model could confirm work in a step where nobody said yes. A confirm
//! from `pai-act.service` therefore starts work only when its `cause` is a person's line that:
//!
//! - is not the line the offer was prepared on (`same_line`), as the mind's `SAME_LINE`;
//! - `pai-call` said was for the lamp on `call/verdict`, its one writer, after the offer was
//!   prepared (`not_called`);
//! - came within [`crate::engine::CONFIRM_MS`] of the offer (`lapsed`), as the mind's `LAPSED`;
//!
//! and the offer is one `pai-act` prepared here (`not_offered`), and the confirm names a line
//! at all (`no_yes`). The voice and the mind keep their own checks, as before.
use super::*;
use pai_bus::Subscriber;
use pai_msgs::CallVerdict;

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
}

#[cfg(target_os = "linux")]
fn subscribe(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_from(
        CallVerdict::TOPIC,
        NAME,
        CallVerdict::TYPE,
        CallVerdict::WRITERS,
    )
}

/// Off Linux the kernel names no sender, so a writer list would take nothing on a developer's
/// machine: read typed, as `pai-memory` reads the steps there. A lamp is Linux.
#[cfg(not(target_os = "linux"))]
fn subscribe(bus: &Bus) -> io::Result<Subscriber> {
    bus.subscribe_typed(CallVerdict::TOPIC, NAME, CallVerdict::TYPE)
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
    let Some(line) = cause else {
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
        .any(|(called, at)| called == line && *at >= offer.at)
    {
        return Some("not_called");
    }
    None
}

impl Yeses {
    pub(super) fn bind(bus: &Bus) -> Self {
        Self {
            verdicts: subscribe(bus)
                .inspect_err(|error| eprintln!("pai-tasks: call/verdict: {error}"))
                .ok(),
            called: VecDeque::new(),
            offers: BTreeMap::new(),
        }
    }

    #[cfg(test)]
    pub(super) fn none() -> Self {
        Self {
            verdicts: None,
            called: VecDeque::new(),
            offers: BTreeMap::new(),
        }
    }

    /// The verdicts since the last look: each line called for the lamp, when it came.
    pub(super) fn read(&mut self) {
        let Some(mut verdicts) = self.verdicts.take() else {
            return;
        };
        while let Ok(Some(message)) = verdicts.recv(Duration::ZERO) {
            if let Ok(verdict) = message.parse::<CallVerdict>() {
                self.called(verdict.line, verdict.called.open, Instant::now());
            }
        }
        self.verdicts = Some(verdicts);
    }

    pub(super) fn called(&mut self, line: String, open: bool, at: Instant) {
        if !open {
            return;
        }
        if self.called.len() == CALLED_MOST {
            self.called.pop_front();
        }
        self.called.push_back((line, at));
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

    /// The action layer's confirm of `id` on `cause`: refused with a code, or taken, and then the
    /// offer is used up, so one yes starts it once.
    pub(super) fn confirm(
        &mut self,
        id: u64,
        cause: Option<&str>,
        now: Instant,
    ) -> Result<(), &'static str> {
        if let Some(why) = refusal(self.offers.get(&id), cause, &self.called, now) {
            return Err(why);
        }
        self.offers.remove(&id);
        Ok(())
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
        // Too late.
        yeses.called("line-9".into(), true, t1);
        let late = t0 + OFFER_FOR + Duration::from_secs(1);
        assert_eq!(yeses.confirm(4, Some("line-9"), late), Err("lapsed"));
        // A new line, called for the lamp, in time: taken once.
        assert_eq!(yeses.confirm(4, Some("line-9"), t1), Ok(()));
        assert_eq!(yeses.confirm(4, Some("line-9"), t1), Err("not_offered"));
    }
}
