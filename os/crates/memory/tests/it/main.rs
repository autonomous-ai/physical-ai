//! `pai-memory`'s integration tests, one module a file, built as one binary so
//! the crate is linked once for them, not once a file (#1806).
//! `tests/health_control.rs` stays a binary of its own: it runs itself again by a test's name, and its
//! children share no process with other tests.
/// The health control fixture (which loads the child protocol from `src` as
/// its `protocol`) and the child schedule, each loaded once for every module
/// that uses them; `tests/health_control.rs` includes the same fixture.
#[path = "../support/health_control.rs"]
pub mod health_control;
pub use health_control::protocol as fixture_protocol;
mod binary;
mod days;
mod days_recall;
mod days_speakers;
mod days_strength;
mod days_timing;
mod fixture_child;
#[path = "../../src/fixture_schedule.rs"]
pub mod fixture_schedule;
mod health;
mod health_timing;
mod kept;
mod retrieval;
mod server;
mod timing;
mod voice_submit;
