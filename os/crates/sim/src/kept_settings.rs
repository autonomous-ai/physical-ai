//! The keepers of a lamp's settings, played (`--settings`): the voice's `voice/set` with the yes it says on `consent/state`, and
//! `pai-cloud`'s end of `reports/request` with its `reports/state`. `pai-act` asks them as it does on a lamp (`docs/act.md`, contract
//! 0.167) and the mind reads from them which settings are on. What is asked for is kept here and said, for the run alone.
//!
//! A language or a voice is refused as `not_kept`, as the voice does when root's helper isn't there: it would start the voice again,
//! and there is none here. So a scene also shows a setting that could not be changed.
//!
//! They stand on the host's clock, where `pai-act` asks. A scene's mind reads on the scene's, so what is kept is said with no
//! lifespan: a reader on either clock has it.
use pai_bus::{Bus, Declaration, Kind, Publisher, service::Server};
use pai_msgs::{
    Consent, ConsentState, ReportsBy, ReportsRequest, ReportsState, VoiceSetReply, VoiceSetRequest,
};
use serde_json::{Value, json};
use std::{io, time::Duration};

/// The flag that starts them.
pub const FLAG: &str = "--settings";
/// How often what is kept is said again, as the voice does.
const SAY_EVERY: Duration = ConsentState::EVERY;

/// The settings as they are, both on at first, as on a lamp nobody has said no to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kept {
    watching: bool,
    reports: bool,
}

impl Kept {
    const FIRST: Self = Self {
        watching: true,
        reports: true,
    };

    /// One ask of `voice/set`: what is kept then, or why it isn't.
    fn set(&mut self, body: &Value) -> Result<Value, String> {
        let ask = serde_json::from_value::<VoiceSetRequest>(body.clone())
            .ok()
            .filter(|ask| ask.check().is_ok())
            .ok_or("bad_request")?;
        if ask.name != pai_msgs::WATCHING_DESK {
            return Err("not_kept".into());
        }
        let on = ask.value == "on";
        let changed = std::mem::replace(&mut self.watching, on) != on;
        Ok(json!(VoiceSetReply {
            value: ask.value,
            changed,
            note: None,
        }))
    }

    /// An ask of `pai-cloud`: the bus can stop the reports, never start them.
    fn asked(&mut self, ask: &ReportsRequest) {
        self.reports &= ask.share;
    }

    fn consents(self) -> ConsentState {
        let seen_activity = Consent {
            allowed: self.watching,
            no: !self.watching,
            by: Some(if self.watching { "app" } else { "voice" }.into()),
            ..Consent::default()
        };
        ConsentState {
            seen_activity,
            ..ConsentState::default()
        }
    }

    fn sends(self) -> ReportsState {
        ReportsState {
            share: self.reports,
            by: Some(if self.reports {
                ReportsBy::Setup
            } else {
                ReportsBy::Voice
            }),
            ..ReportsState::default()
        }
    }
}

/// Keeps the settings on `bus` until the bus ends.
pub fn serve(bus: &Bus) -> io::Result<()> {
    crate::units::standing_in("pai-voice.service", "root");
    let mut asks = Server::bind_private(
        bus,
        VoiceSetRequest::SERVICE,
        VoiceSetRequest::STEM,
        "voice",
        &callers(),
    )?;
    let mut stops = bus.subscribe_typed(ReportsRequest::TOPIC, "cloud", ReportsRequest::TYPE)?;
    let latest = |topic, kind, version, source| {
        bus.publisher_declared(
            topic,
            &Declaration::new(kind, version, Kind::Latest).every(SAY_EVERY),
            source,
        )
    };
    let mut consents: Publisher = latest(
        ConsentState::TOPIC,
        ConsentState::TYPE,
        ConsentState::VERSION,
        "voice",
    )?;
    let mut reports: Publisher = latest(
        ReportsState::TOPIC,
        ReportsState::TYPE,
        ReportsState::VERSION,
        "cloud",
    )?;
    let mut kept = Kept::FIRST;
    let mut said: Option<(std::time::Instant, Kept)> = None;
    loop {
        if said.is_none_or(|(at, was)| was != kept || at.elapsed() >= SAY_EVERY) {
            let now_us = pai_ipc::monotonic_us();
            consents.publish_json(now_us, &kept.consents())?;
            reports.publish_json(now_us, &kept.sends())?;
            said = Some((std::time::Instant::now(), kept));
        }
        // Short, so that a stop of the reports is said well inside the 2 s that pai-act waits for it.
        if let Some(call) = asks.recv(Duration::from_millis(50))? {
            let answer = kept.set(&call.body);
            asks.reply(call, answer)?;
        }
        while let Some(message) = stops.recv(Duration::ZERO)? {
            if let Ok(ask) = message.parse::<ReportsRequest>() {
                kept.asked(&ask);
            }
        }
    }
}

/// `pai-act` alone, and this process's own user where no unit names a caller, as the voice has it.
fn callers() -> Vec<pai_bus::Writer> {
    let mut callers = VoiceSetRequest::CALLERS.to_vec();
    callers.push(pai_bus::Writer::same_user());
    callers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(name: &str, value: &str) -> Value {
        json!({"line": "l-1", "name": name, "value": value})
    }

    #[test]
    fn what_is_asked_for_is_kept_and_said() {
        let mut kept = Kept::FIRST;
        assert!(kept.consents().seen_activity.allowed && kept.sends().share);
        let off = ask(pai_msgs::WATCHING_DESK, "off");
        assert_eq!(kept.set(&off), Ok(json!({"value": "off", "changed": true})));
        assert_eq!(
            kept.set(&off),
            Ok(json!({"value": "off", "changed": false}))
        );
        let consents = kept.consents();
        assert!(!consents.seen_activity.allowed && consents.seen_activity.no);
        consents.check().unwrap();
        kept.asked(&ReportsRequest::default());
        assert!(!kept.sends().share);
        // The bus never starts them again.
        kept.asked(&ReportsRequest {
            share: true,
            held: false,
        });
        assert!(!kept.sends().share);
    }

    #[test]
    fn one_that_can_not_be_kept_is_refused_and_changes_nothing() {
        let mut kept = Kept::FIRST;
        assert_eq!(
            kept.set(&ask(pai_msgs::LANGUAGE, "es")),
            Err("not_kept".into())
        );
        assert_eq!(
            kept.set(&ask(pai_msgs::REPORTS, "off")),
            Err("bad_request".into())
        );
        assert_eq!(kept, Kept::FIRST);
    }
}
