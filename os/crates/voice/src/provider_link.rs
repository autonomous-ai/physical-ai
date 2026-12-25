//! Provider availability is control state, never PCM credit or output authority.
use crate::provider_worker::Fault;
use serde::{Deserialize, Serialize};
use std::io;

const MAX_SETUP_US: u64 = 120_000_000;
const MAX_ATTEMPTS: u32 = 16;
/// The existing authority watchdog is an upper bound, never an added wait.
const MAX_CORRELATION_US: u64 = 250_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceClockBounds {
    pub observed_upper_us: u64,
    pub outage_started_upper_us: Option<u64>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderLink {
    pub revision: u64,
    pub session: u64,
    /// Converted source observation; never the time a queued status was sent.
    pub observed_at_us: u64,
    /// None for host-native observations; else inclusive bounds, not an exact
    /// latency sample.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_clock: Option<SourceClockBounds>,
    pub state: ProviderLinkState,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProviderLinkState {
    Ready {
        /// This attempt's setup interval, not the entire recovered outage.
        setup_us: u64,
        attempts: u32,
        context: LinkContext,
        outage_started_at_us: Option<u64>,
        after: Option<Fault>,
    },
    Unavailable {
        reason: Fault,
    },
    Terminal {
        reason: LinkFailure,
        fault: Fault,
        attempts: u32,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkContext {
    Initial,
    Resumed,
    ResumedBeforeLatest,
    Fresh,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkFailure {
    Shutdown,
    InitialConnect,
    NotRecoverable,
    NoResumableContext,
    AttemptsExhausted,
    BudgetExhausted,
    Unstable,
    Lifecycle,
}

impl ProviderLink {
    /// Basic wire/time bounds. Receiver boot and revision history remain the
    /// control channel and coordinator's responsibility. Age is not freshness:
    /// a correctly retained source observation can be older than its envelope.
    pub fn validate(&self, now_us: u64) -> io::Result<()> {
        if self.revision == 0
            || self.session == 0
            || self.observed_at_us == 0
            || self.observed_at_us > now_us
        {
            return Err(invalid("invalid provider link identity or time"));
        }
        if let Some(bounds) = self.source_clock {
            check_interval(self.observed_at_us, bounds.observed_upper_us)?;
            if bounds.observed_upper_us > now_us {
                return Err(invalid("provider observation upper bound is future"));
            }
            match (self.state, bounds.outage_started_upper_us) {
                (
                    ProviderLinkState::Ready {
                        outage_started_at_us: Some(lower),
                        ..
                    },
                    Some(upper),
                ) => {
                    check_interval(lower, upper)?;
                    if upper > bounds.observed_upper_us {
                        return Err(invalid("provider outage upper bound follows readiness"));
                    }
                }
                (
                    ProviderLinkState::Ready {
                        outage_started_at_us: None,
                        ..
                    },
                    None,
                )
                | (
                    ProviderLinkState::Unavailable { .. } | ProviderLinkState::Terminal { .. },
                    None,
                ) => {}
                _ => return Err(invalid("provider outage correlation is incomplete")),
            }
        }
        match self.state {
            ProviderLinkState::Ready {
                setup_us,
                attempts,
                context,
                outage_started_at_us,
                after,
            } => {
                if attempts == 0
                    || attempts > MAX_ATTEMPTS
                    || setup_us > MAX_SETUP_US
                    || setup_us > self.observed_at_us
                {
                    return Err(invalid("invalid provider setup bounds"));
                }
                match context {
                    LinkContext::Initial
                        if self.session == 1
                            && attempts == 1
                            && outage_started_at_us.is_none()
                            && after.is_none() => {}
                    LinkContext::Initial => {
                        return Err(invalid("inconsistent initial provider link"));
                    }
                    _ if self.session > 1
                        && after.is_some()
                        && outage_started_at_us
                            .is_some_and(|at| at > 0 && at <= self.observed_at_us) => {}
                    _ => return Err(invalid("inconsistent recovered provider link")),
                }
            }
            ProviderLinkState::Terminal { attempts, .. } if attempts > MAX_ATTEMPTS => {
                return Err(invalid("invalid terminal attempt count"));
            }
            _ => {}
        }
        Ok(())
    }
}
fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Whether the host bounds around an original runtime observation are in
/// order and no wider than the authority watchdog.
fn check_interval(lower: u64, upper: u64) -> io::Result<()> {
    if lower == 0
        || upper
            .checked_sub(lower)
            .is_none_or(|width| width > MAX_CORRELATION_US)
    {
        return Err(invalid(
            "provider source correlation interval is invalid or too wide",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready(revision: u64, session: u64, at: u64) -> ProviderLink {
        ProviderLink {
            revision,
            session,
            observed_at_us: at,
            source_clock: None,
            state: ProviderLinkState::Ready {
                setup_us: 10,
                attempts: 1,
                context: if session == 1 {
                    LinkContext::Initial
                } else {
                    LinkContext::Resumed
                },
                outage_started_at_us: (session != 1).then_some(at - 10),
                after: (session != 1).then_some(Fault::Transport),
            },
        }
    }
    #[test]
    fn optional_source_bounds_are_checked_and_old_wire_stays_host_native() {
        let mut link = ready(1, 1, 100);
        let old_wire = serde_json::to_value(link).unwrap();
        assert!(old_wire.get("source_clock").is_none());
        assert_eq!(
            serde_json::from_value::<ProviderLink>(old_wire)
                .unwrap()
                .source_clock,
            None
        );
        link.source_clock = Some(SourceClockBounds {
            observed_upper_us: 110,
            outage_started_upper_us: None,
        });
        link.validate(1_000_000).unwrap();
        assert!(link.validate(109).is_err());
        for (upper, outage) in [
            (99, None),
            (100 + MAX_CORRELATION_US + 1, None),
            (110, Some(100)),
        ] {
            let mut bad = link;
            bad.source_clock = Some(SourceClockBounds {
                observed_upper_us: upper,
                outage_started_upper_us: outage,
            });
            assert!(bad.validate(1_000_000).is_err());
        }
        let mut encoded = serde_json::to_value(link).unwrap();
        encoded["source_clock"]["unknown"] = serde_json::json!(1);
        assert!(serde_json::from_value::<ProviderLink>(encoded).is_err());
        let mut recovered = ready(3, 2, 200);
        recovered.source_clock = Some(SourceClockBounds {
            observed_upper_us: 205,
            outage_started_upper_us: Some(192),
        });
        recovered.validate(1_000_000).unwrap();
        recovered
            .source_clock
            .as_mut()
            .unwrap()
            .outage_started_upper_us = None;
        assert!(recovered.validate(1_000_000).is_err());
    }

    #[test]
    fn wire_rejects_extra_fields_and_invalid_bounds_without_rejecting_old_source_age() {
        let valid = ready(1, 1, 100);
        valid.validate(100_000_000).unwrap();
        let encoded = serde_json::to_value(valid).unwrap();
        assert_eq!(
            serde_json::from_value::<ProviderLink>(encoded.clone()).unwrap(),
            valid
        );
        let mut extra = encoded.clone();
        extra["secret"] = serde_json::json!("not accepted");
        assert!(serde_json::from_value::<ProviderLink>(extra).is_err());
        let mut extra = encoded;
        extra["state"]["secret"] = serde_json::json!(1);
        assert!(serde_json::from_value::<ProviderLink>(extra).is_err());
        assert!(
            ProviderLink {
                revision: 0,
                ..valid
            }
            .validate(100)
            .is_err()
        );
        assert!(
            ProviderLink {
                session: 0,
                ..valid
            }
            .validate(100)
            .is_err()
        );
        assert!(valid.validate(99).is_err());
        let mut invalid = valid;
        if let ProviderLinkState::Ready { attempts, .. } = &mut invalid.state {
            *attempts = 17;
        }
        assert!(invalid.validate(100).is_err());
    }
}
