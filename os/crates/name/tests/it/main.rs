//! `pai-name`'s integration tests, one module a file, built as one binary so
//! the crate is linked once for them, not once a file (#1806).
mod quiet_models;
mod repository_model;
mod review_2026_10_14;
mod shared_models;
mod step_models;
