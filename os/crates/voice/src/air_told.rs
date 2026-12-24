//! How the air is, told to the voice.
//!
//! The lamp has an air sensor (`pai-air`, `air/state`). A stuffy room is
//! worth one short remark from a creature that lives on the desk, and never
//! a nag: the research in `docs/creature.md` (a CO2 bird that droops, opt-in
//! air announcements) says show it quietly first and speak only when the
//! person is already talking to it. So the model is told, beside something
//! a person is saying to the lamp, that the air has been stuffy for a while,
//! and may suggest a window once if it fits. Only after the air has been
//! stuffy for ten minutes, only in a room that is not busy, and not again
//! for three hours.
//!
//! Beside every request it is also told, in one short line, how the air is
//! now in V1's bands (#9608, `skills/environment/reference/room-comfort.md`:
//! carbon dioxide over 1,000 ppm stuffy, PM2.5 over 35 µg/m³ dusty), with no
//! numbers, so a person who asks "how's the air?" is answered from the
//! sensor and never a guess: with no fresh reading, V1's "can't feel the air
//! right now", and on a lamp with no air sensor, that it has none (the lead
//! on #9608, 15:37). Temperature and humidity are left out: the sensor sits
//! in the lamp's warm base (`docs/air.md`).
//!
//! Off unless the service's environment says `on`; the product's unit
//! says it (`deploy/product/pai-voice.service`, `PAI_AIR_FACTS=on`).

/// Where the coordinator reads whether the air is told. `on` only.
pub const ENVIRONMENT: &str = "PAI_AIR_FACTS";
/// The core skill whose own unasked line is about the air
/// (`skills/stuffy-air`, "maybe open a window"): said whole, it counts as
/// the note told (`wire::Control::AirSaid`, #8773), so the model is not told
/// the window again for [`AGAIN_AFTER`].
pub const SKILL: &str = "stuffy-air";

/// Whether [`ENVIRONMENT`] is `on` in this process's environment.
pub fn on() -> bool {
    pai_env::var(ENVIRONMENT).is_ok_and(|value| value == "on")
}
