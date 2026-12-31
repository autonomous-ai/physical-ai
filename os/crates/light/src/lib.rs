//! `pai-light` (`docs/light.md`): which light the lamp's ring shows at rest.
//!
//! It takes the person's own light (`light/command`) and every light asked
//! for that lapses (`light/request`), settles which one is shown
//! ([`requests`]), and says it on `light/show`. The voice draws that, with the
//! faces of a turn, the mute light and the slide's light; or this program does,
//! where its unit says so ([`ring`]), once the voice that did is gone.
//!
//! What a person asks of the light by name, and so what the model may ask,
//! comes on the private call `light/call` ([`calls`], [`jobs`]).
//!
//! The person's light is kept across a restart by whichever draws the ring,
//! beside the mute light's look.
pub mod asks;
pub mod calls;
pub mod jobs;
pub mod looks;
pub mod requests;
pub mod ring;
pub mod scene;

pub use asks::Asks;
pub use calls::Calls;
pub use scene::SceneClock;

/// The name it publishes and subscribes under.
pub const SOURCE: &str = pai_msgs::LightRequest::OWN;
