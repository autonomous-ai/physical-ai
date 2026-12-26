//! The body owns the episode. A report can refresh it or withdraw it
//! while the model is working. Only the mind supplies spoken words.
use super::{Of, Owed};
use crate::Mind;
use pai_msgs::{BodyHelp, BodyMotors, Diagnostic, HelpState};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

const PREFIX: &str = "body-help-";
pub(super) const WHAT: &str = "ask for the help the lamp needs to move again";
pub(super) const TERMS: &str = "Home means the lamp's resting position, which needs to be set up again. A power cycle means turning the whole lamp off and back on. A supported head needs a gentle hold without pushing down. Heat means waiting for cooling before any power change.";
pub(super) const ASK: &str = "Ask the person nearby for help in one brief natural sentence in their language. Speak as the desk lamp, in plain words, without gestures or stage directions. Name the part and ask for only the reported action, in order. Ask for a gentle touch when needed. Avoid force, guesses, codes and times.";

impl Mind {
    pub(super) fn body_report(&self, report: &Diagnostic) {
        if report.name != "body" {
            return;
        }
        let body = |of: &Of| matches!(of, Of::Body { .. });
        let Some(help) = BodyHelp::read(report).filter(|h| h.state == HelpState::Asking) else {
            self.owe(body, None);
            return;
        };
        let begins = format!("{PREFIX}{}-", help.since_us);
        let seen = Instant::now();
        let at_act = self.senses.voice_asks();
        let world = self.senses.world().unwrap_or_default();
        if self.owes(&begins) {
            if let Ok(mut owed) = self.owed.lock()
                && let Some(one) = owed.iter_mut().find(|one| one.begins == begins)
            {
                one.of = Of::Body { seen };
                let item = serde_json::json!(help);
                if item != one.item {
                    one.written = None;
                    one.item = item;
                }
            }
        } else {
            let one = Owed::new(Of::Body { seen }, begins.clone(), serde_json::json!(help));
            self.owe(body, Some(one.before(&world, &at_act)));
        }
        if !self.had_whole(&begins)
            && !crate::moment::on_a_call(&*self.senses)
            && !self.senses.voice_away()
        {
            self.press(&begins, &world, &at_act);
        }
    }

    pub(crate) fn body_turn(id: &str) -> bool {
        id.starts_with(PREFIX)
    }

    /// A late turn must not fall through to ordinary talk. Check again
    /// after wording, before sending either part to the voice.
    pub(crate) fn body_turn_current(&self, id: &str) -> bool {
        !Self::body_turn(id)
            || self.owed.lock().is_ok_and(|owed| {
                owed.iter().any(|one| {
                    one.request.id == id
                        && !one.said
                        && one.sent_with.first().is_none_or(|item| *item == one.item)
                        && matches!(one.of, Of::Body { seen } if seen.elapsed() < BodyMotors::LASTS)
                })
            }) && self.senses.open()
                && !self.senses.voice_away()
    }
}

/// The same diagnostics the body already sends. On the lamp, check the
/// writer of this shared topic before reading the body-specific fact.
pub fn serve_body(bus: &pai_bus::Bus, mind: &Mind, stop: &AtomicBool) -> std::io::Result<()> {
    #[cfg(all(target_os = "linux", not(test)))]
    let mut reports = bus.subscribe_from(
        Diagnostic::TOPIC,
        "mind_body",
        Diagnostic::TYPE,
        BodyMotors::WRITERS,
    )?;
    #[cfg(not(all(target_os = "linux", not(test))))]
    let mut reports = bus.subscribe_typed(Diagnostic::TOPIC, "mind_body", Diagnostic::TYPE)?;
    while !stop.load(Ordering::SeqCst) {
        match reports.recv(BodyMotors::EVERY) {
            Ok(Some(message)) if message.header.source == "body" => {
                if let Ok(report) = message.parse::<Diagnostic>() {
                    mind.body_report(&report);
                }
            }
            Ok(_) => {}
            Err(error) => {
                eprintln!("pai-mind: body diagnostics: {error}");
                std::thread::sleep(BodyMotors::EVERY);
            }
        }
    }
    Ok(())
}
