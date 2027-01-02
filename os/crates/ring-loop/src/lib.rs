//! The ring of light: the faces it shows for a turn, the light at rest, and
//! the loop that draws them (`docs/ring-choreography.md`).
//!
//! `pai-light` runs [`ring_worker`]'s loop as its ring worker and tells it the
//! turn over [`ring_worker::RingLink`]. Nothing here names the voice's own
//! code: a loop gets its authority, its frames and its stop from the link
//! alone, so another program can run it.
mod asleep_beside;
pub mod ring_asleep;
pub mod ring_caps;
pub mod ring_face;
pub mod ring_head;
pub mod ring_light;
pub mod ring_mood;
pub mod ring_night;
pub mod ring_sight;
pub mod ring_sign;
pub mod ring_unplug;
pub mod ring_update;
pub mod ring_way;
pub mod ring_wire;
pub mod ring_worker;
#[cfg(test)]
mod test_rig;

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
                eprintln!("pai-light: {topic} is published on the bus again");
            }
        }
        Err(error) => {
            if failing.insert(topic.to_owned()) {
                eprintln!("pai-light: {topic} is not published on the bus: {error}");
            }
        }
    }
}
