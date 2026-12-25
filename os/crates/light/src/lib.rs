//! `pai-light` (`docs/light.md`): which light the lamp's ring shows at rest.
//!
//! It takes the person's own light (`light/command`) and every light asked
//! for that lapses (`light/request`), settles which one is shown
//! ([`requests`]), and says it on `light/show`. The voice draws that; the
//! faces of a turn, the mute light and the slide's light are the voice's and
//! never wait for this program.
//!
//! What a person asks of the light by name, and so what the model may ask,
//! comes on the private call `light/call` ([`calls`], [`jobs`]).
//!
//! It keeps nothing on disk: the person's light is kept across a restart by
//! the voice, beside the mute light's look, in a folder only root reads.
pub mod asks;
pub mod calls;
pub mod jobs;
pub mod requests;
pub mod scene;

pub use asks::Asks;
pub use calls::Calls;
pub use scene::SceneClock;

/// The name it publishes and subscribes under.
pub const SOURCE: &str = "light";
