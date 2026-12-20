//! `pai-actions`'s integration tests, one module a file, built as one binary so
//! the crate is linked once for them, not once a file (#1806).
mod caps;
mod gate;
mod schedule;
mod server;

mod outcome;
mod volume_evidence;
