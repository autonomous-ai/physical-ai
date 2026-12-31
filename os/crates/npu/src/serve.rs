//! pai-npu's answers to `npu/app` (docs/npu.md, "Ops and answers"),
//! the private call pai-control asks on the bus (`crate::services`):
//!
//! - `{"op":"pose","client":"c_…"}`, the JPEG attached →
//!   `{"ok":true,"pose":{"score","keypoints":[{"x","y","score"}…17]}|null,
//!   "width","height","model","ms":{"decode","npu","post","total"}}`, or
//!   `{"ok":false,"code","why","retry_ms"?}` with `code` one of `private`,
//!   `rate`, `busy`, `preparing`, `unavailable`, `bad_request`.
//! - `{"op":"status"}` → what the service has (`Service::status`).
//!
//! Only pai-control.service as `pai` may ask (`NpuApp::CALLERS`, the
//! kernel naming each caller), so an app reaches `pose` only through
//! pai-control, whose grant check comes first.
use crate::service::{Conditions, Service};
use pai_msgs::{BoardHeat, HeatLevel};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc, time::Instant};

/// The longest client name taken.
pub(crate) const MOST_CLIENT: usize = 64;

/// The answer to one ask: its body, and the JPEG attached to it, if any.
pub fn answer(
    service: &Arc<Service>,
    asked: &Value,
    jpeg: Option<&[u8]>,
    now: Instant,
    conditions: &dyn Fn() -> Conditions,
) -> Value {
    let bad = |why: &str| json!({"ok": false, "code": "bad_request", "why": why});
    match asked["op"].as_str() {
        Some("status") => service.status(),
        Some(crate::service::POSE) => {
            let Some(client) = asked["client"]
                .as_str()
                .filter(|client| !client.is_empty() && client.len() <= MOST_CLIENT)
            else {
                return bad("client: the asker's id");
            };
            let Some(jpeg) = jpeg else {
                return bad("jpeg: a JPEG attached");
            };
            match service.pose(client, jpeg, now, conditions) {
                Ok(answer) => answer,
                Err(refused) => refused.json(),
            }
        }
        _ => bad("op: pose or status"),
    }
}

/// The lamp's privacy and the board's heat, from the bus under `root`:
/// private while the gate keeps the senses shut (as pai-control's watch
/// reads `gate/senses`), or when the bus can't be read; the heat
/// ok when none is said or it has run out (`BoardHeat`'s own rule).
pub fn conditions(root: &Path) -> Conditions {
    let Ok(bus) = pai_bus::Bus::new(root) else {
        return Conditions {
            private: true,
            heat: HeatLevel::Ok,
        };
    };
    let private = match bus.latest(pai_msgs::GateSenses::TOPIC) {
        Ok(None) => false,
        // A gate gone silent opens nothing: its last word counts only while it lasts.
        Ok(Some(message)) => {
            message.expired
                || serde_json::from_slice::<Value>(&message.payload)
                    .map_or(true, |payload| payload["open"] != true)
        }
        Err(_) => true,
    };
    let heat = match bus.latest(BoardHeat::TOPIC) {
        Ok(Some(message)) if !message.expired => {
            serde_json::from_slice::<BoardHeat>(&message.payload)
                .ok()
                .filter(|heat| heat.check().is_ok())
                .map_or(HeatLevel::Ok, |heat| heat.level)
        }
        _ => HeatLevel::Ok,
    };
    Conditions { private, heat }
}

/// A pose-using app installed under `apps`: the model is fetched now, not
/// at the app's first ask. A lamp with no such app fetches nothing. Whether
/// one is installed.
pub fn apps_tick(service: &Arc<Service>, apps: &Path, now: Instant) -> bool {
    let uses = crate::apps::any_uses(apps, crate::service::POSE);
    if uses {
        let _ = service.prepare(now);
    }
    uses
}

#[cfg(test)]
mod tests {
    use super::*;
    use pai_msgs::GateSenses;

    /// Private while the gate keeps the senses shut, and once its last word has run out: a gate that is gone
    /// with the slide open leaves nothing open.
    #[test]
    fn a_shut_gate_and_one_gone_silent_are_private() {
        let root = tempfile::Builder::new()
            .prefix("npu-")
            .tempdir_in("/tmp")
            .unwrap();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        assert!(
            !conditions(root.path()).private,
            "a machine with no gate has no slide"
        );
        let gate = |lasts: std::time::Duration| {
            bus.publisher_declared(
                GateSenses::TOPIC,
                &GateSenses::declaration().lasting(lasts),
                "gate",
            )
            .unwrap()
        };
        let said = |gate: &mut pai_bus::Publisher, open: bool, why: Option<&str>| {
            let why = why.map(str::to_owned);
            gate.publish_json(
                1,
                &GateSenses {
                    open,
                    why,
                    name: false,
                },
            )
            .unwrap();
        };
        let mut lasting = gate(GateSenses::LASTS);
        said(&mut lasting, false, Some("slide"));
        assert!(conditions(root.path()).private);
        said(&mut lasting, true, None);
        assert!(!conditions(root.path()).private);
        // The same word, its life and the bus's grace over.
        let short = std::time::Duration::from_millis(1);
        said(&mut gate(short), true, None);
        let grace = std::time::Duration::from_millis(pai_bus::EXPIRY_GRACE_MS);
        std::thread::sleep(short + 2 * grace);
        assert!(conditions(root.path()).private, "its last word has run out");
    }
}
