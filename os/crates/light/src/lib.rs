//! `pai-light` (`docs/light.md`): which light the lamp's ring shows at rest.
//!
//! It takes the person's own light (`light/command`) and every light asked
//! for that lapses (`light/request`), settles which one is shown
//! ([`requests`]), and says it on `light/show`. The voice draws that; the
//! faces of a turn, the mute light and the slide's light are the voice's and
//! never wait for this program.
//!
//! It keeps nothing on disk: the person's light is kept across a restart by
//! the voice, beside the mute light's look, in a folder only root reads.
//!
//! The ring itself lives here too: its faces and the loop that draws them
//! (`ring_*`, `docs/ring-choreography.md`). `pai-voice` still runs that loop
//! as its ring worker and tells it the turn over [`ring_worker::RingLink`];
//! this program doesn't yet. Nothing in it names the voice's own code: a loop
//! gets its authority, its frames and its stop from the link alone.
pub mod asks;
pub mod requests;
pub mod ring_asleep;
pub mod ring_caps;
pub mod ring_face;
pub mod ring_head;
pub mod ring_light;
pub mod ring_mark;
pub mod ring_mood;
pub mod ring_night;
pub mod ring_sight;
pub mod ring_unplug;
pub mod ring_update;
pub mod ring_wire;
pub mod ring_worker;
#[cfg(test)]
mod test_rig;

pub use asks::Asks;

/// The name it publishes and subscribes under.
pub const SOURCE: &str = "light";

/// Say a publish's failure once per topic, and once more when that topic is
/// published again, as the voice says its own (`bus_out::loud`, #9961). The
/// ring's loop runs in the voice's program, so its lines carry its name.
pub(crate) fn loud(published: std::io::Result<pai_bus::Published>, topic: &str) {
    static FAILING: std::sync::Mutex<std::collections::BTreeSet<String>> =
        std::sync::Mutex::new(std::collections::BTreeSet::new());
    let Ok(mut failing) = FAILING.lock() else {
        return;
    };
    match published {
        Ok(_) => {
            if !failing.is_empty() && failing.remove(topic) {
                eprintln!("pai-voice: {topic} is published on the bus again");
            }
        }
        Err(error) => {
            if failing.insert(topic.to_owned()) {
                eprintln!("pai-voice: {topic} is not published on the bus: {error}");
            }
        }
    }
}
