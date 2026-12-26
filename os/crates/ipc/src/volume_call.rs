//! `volume/call`, the voice's private service for its speaker's volume: a change, asked by
//! `pai-act` alone (every other part asks it of `act/ask`, [`crate::act_ask`]); the level read, an
//! act of nobody's; and the night's limits (`caps_put`, `caps_remove`, `caps_get`), `pai-skills`'.
use pai_bus::{Bus, Writer, service::Calls};

pub const VOLUME_CALL: &str = "volume/call";
pub const TYPE: &str = "pai_msgs/VolumeCall";
/// The only server its answers are taken from.
pub const SERVER: &[Writer] = &[
    Writer::new("pai-voice.service", "root"),
    Writer::new("pai-sound.service", "pai"),
];
/// The one call that reads: `{"ok":true,"result":{"level":{"volume","raw","max_volume"}}}`.
pub const LEVEL: &str = "volume_level";

/// `volume/call`'s callers on `bus` as `source`; nothing is made until the first call.
pub fn calls(bus: &Bus, source: &str) -> Calls {
    Calls::new_private_from(bus, VOLUME_CALL, TYPE, source, SERVER)
}
