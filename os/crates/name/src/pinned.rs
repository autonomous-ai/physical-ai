//! Which files the pair is, by name, size and SHA-256: this program loads those and no others.

/// A file: its name, size and SHA-256.
pub type Pinned = (&'static str, u64, &'static str);

/// The small model, the larger one and their marks. None: this build has no pair, and the ear hears alone.
pub const FILES: Option<[Pinned; 3]> = None;
