//! The owner's yes to being seen, a part of `pai-eyes`, which runs [`serve`]
//! on a thread of its own (#6543, docs/seen.md).
//!
//! - [`opt_in`]: the yes, taken from `consent/state` and asked at every step,
//!   never written, and off again after a forget.
//! - [`said_back`]: it said back once each way, through the voice's say
//!   action, when it is turned on and when it is turned off.
//! - [`standing`]: whether it stands, for the part of the eyes that counts
//!   visits.
//! - [`serve`]: the loop itself, begun by `pai-eyes`.
//!
//! No picture is asked for here and nothing is sent: it was the program that
//! sent the camera's pictures to the perception service until 25 Dec 2026.
pub mod opt_in;
pub mod said_back;
pub mod serve;
pub mod standing;

/// This part's name on the bus: as a subscriber and a publisher (one token of `[a-z][a-z0-9_]{0,31}`, docs/bus.md).
pub const BUS_NAME: &str = "lamp_seen";

/// This part's name on `diagnostics`, as pai-health lists it.
pub const HEALTH_NAME: &str = "seen";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bus_name_is_one_token() {
        let mut bytes = BUS_NAME.bytes();
        assert!(bytes.next().is_some_and(|b| b.is_ascii_lowercase()));
        assert!(bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'));
        assert!(BUS_NAME.len() <= 32);
    }
}
