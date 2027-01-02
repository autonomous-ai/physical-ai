//! A person's stop (`act/request`, from `pai-gate`). The gate holds the lamp's own acts for three seconds
//! after it, and then the stream alone judges when the lamp does something of its own again
//! (`docs/contract/0.283.md`). So it is told of the stop, and a step that began without knowing of it is
//! let go: its answer, seconds later, would be asked after the stop, by a thought from before it.
use crate::stream::{Fresh, Out, Stream};
use pai_bus::{Bus, Subscriber};
use pai_msgs::{ActRequest, GateStop, StopBy};
use std::time::Duration;

/// `act/request`'s reader for stops: on Linux from `pai-gate` alone.
#[cfg(target_os = "linux")]
pub fn listen(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_from(ActRequest::TOPIC, name, ActRequest::TYPE, GateStop::WRITERS)
}

/// Off Linux no sender is named, so a writer list would take nothing.
#[cfg(not(target_os = "linux"))]
pub fn listen(bus: &Bus, name: &str) -> std::io::Result<Subscriber> {
    bus.subscribe_typed(ActRequest::TOPIC, name, ActRequest::TYPE)
}

/// Each stop said since the last look goes into `fresh`, among what has happened, and the step under way
/// is let go. Says the step let go.
pub fn take(stops: &mut Subscriber, stream: &mut Stream, fresh: &mut Fresh) -> Option<Out> {
    let before = fresh.own.len();
    while let Ok(Some(message)) = stops.recv(Duration::ZERO) {
        if let Some(stop) = GateStop::read(&message) {
            fresh.own.push(told(stop.by).to_owned());
            fresh.stirred = true;
            // What it keeps to say was chosen before it.
            fresh.is_hushed(stop.said(), "they stopped you");
        }
    }
    if fresh.own.len() == before {
        return None;
    }
    stream.stopped()
}

fn told(by: StopBy) -> &'static str {
    match by {
        StopBy::Said => "a person told you to stop, and all you were doing ended",
        StopBy::Touch => "a person stopped you by hand, and all you were doing ended",
        StopBy::Wait => "a person told you to wait, and what you were doing was cut short",
    }
}
